//! Графический протокол Kitty (APC `G`): вывод, анимация (`a=f`/`a=a`), `t=s` и `U=1`.

use std::collections::HashMap;
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use dimaster_image::{Animation, Frame, decode_base64, inflate_zlib};

use super::{Picture, Then, VirtualPlacement};
use crate::terminal::State;

/// Ключи команды и накопленные base64-данные.
#[derive(Debug, Default)]
pub(crate) struct Pending {
    keys: HashMap<u8, String>,
    data: Vec<u8>,
    overflowed: bool,
}

impl Pending {
    fn number(&self, key: u8) -> u32 {
        self.keys
            .get(&key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }

    fn signed(&self, key: u8) -> Option<i32> {
        self.keys.get(&key).and_then(|v| v.parse().ok())
    }

    fn letter(&self, key: u8, default: u8) -> u8 {
        self.keys
            .get(&key)
            .and_then(|v| v.bytes().next())
            .unwrap_or(default)
    }
}

fn parse(data: &[u8]) -> Pending {
    let split = data.iter().position(|&b| b == b';').unwrap_or(data.len());
    let header = String::from_utf8_lossy(&data[..split]);
    let keys = header
        .split(',')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(k, _)| k.len() == 1)
        .map(|(k, v)| (k.as_bytes()[0], v.to_owned()))
        .collect();
    Pending {
        keys,
        data: data.get(split + 1..).unwrap_or_default().to_vec(),
        overflowed: false,
    }
}

// удалять можно только то, что создано для протокола во временном каталоге;
// ссылки разрешаются, чтобы путь не вывел наружу
fn is_temporary(path: &Path) -> bool {
    let marked = path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().contains("tty-graphics-protocol"));
    let regular = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
    let Ok(real) = path.canonicalize() else {
        return false;
    };
    let roots = [std::env::temp_dir(), "/tmp".into(), "/dev/shm".into()];
    let inside = roots
        .iter()
        .filter_map(|r| r.canonicalize().ok())
        .any(|r| real.starts_with(r));
    marked && regular && inside
}

// файлы ядра и устройства: даже открытие может иметь побочный эффект, а ответ
// терминала выдаёт удалённой программе, существует ли файл
fn is_readable_location(path: &Path) -> bool {
    let Ok(real) = path.canonicalize() else {
        return false;
    };
    let system = ["/proc", "/sys", "/dev"]
        .iter()
        .any(|root| real.starts_with(root));
    !system || real.starts_with("/dev/shm")
}

#[cfg(target_os = "macos")]
fn fd_real_path(file: &File) -> Option<std::path::PathBuf> {
    let mut buf = [0u8; libc::PATH_MAX as usize];
    // SAFETY: буфер выделен на PATH_MAX байт, как требует F_GETPATH на macOS.
    let rc = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, buf.as_mut_ptr()) };
    if rc == -1 {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let text = std::str::from_utf8(&buf[..end]).ok()?;
    Some(std::path::PathBuf::from(text))
}

#[cfg(not(target_os = "macos"))]
fn fd_real_path(file: &File) -> Option<std::path::PathBuf> {
    let opened = format!("/proc/self/fd/{}", file.as_raw_fd());
    std::fs::read_link(opened).ok()
}

// путь проверяется до открытия и ещё раз по открытому дескриптору: между ними
// его могли подменить ссылкой
fn open_checked(path: &Path) -> Option<File> {
    let regular = std::fs::metadata(path).is_ok_and(|m| m.is_file());
    if !regular || !is_readable_location(path) {
        return None;
    }
    let file = File::open(path).ok()?;
    let real = fd_real_path(&file)?;
    let meta = file.metadata().ok()?;
    let fits = meta.is_file() && meta.len() <= dimaster_limits::KITTY_PAYLOAD_BYTES.size() as u64;
    (fits && is_readable_location(&real)).then_some(file)
}

// программа вне нашей машины может прислать путь, поэтому только обычные файлы
fn read_file(path: &[u8], temporary: bool) -> Option<Vec<u8>> {
    let path = Path::new(std::str::from_utf8(path).ok()?);
    let mut data = Vec::new();
    open_checked(path)?
        .take(dimaster_limits::KITTY_PAYLOAD_BYTES.size() as u64)
        .read_to_end(&mut data)
        .ok()?;
    if temporary && is_temporary(path) {
        let _ = std::fs::remove_file(path);
    }
    Some(data)
}

#[cfg(unix)]
fn read_shm(name: &[u8]) -> Option<Vec<u8>> {
    let raw = std::str::from_utf8(name).ok()?;
    let clean = raw.strip_prefix('/').unwrap_or(raw);
    if clean.is_empty() || clean.contains('/') || clean.contains('\0') {
        return None;
    }
    let c_name = CString::new(format!("/{clean}")).ok()?;
    // SAFETY: `c_name` — валидная C-строка без внутренних NUL-байтов;
    // дескриптор сразу оборачивается в `File`, а имя удаляется через `shm_unlink`.
    let fd = unsafe { libc::shm_open(c_name.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC, 0) };
    if fd < 0 {
        return None;
    }
    let file = unsafe { File::from_raw_fd(fd) };
    let data = read_bounded(file);
    unsafe { libc::shm_unlink(c_name.as_ptr()) };
    data
}

#[cfg(not(unix))]
fn read_shm(_: &[u8]) -> Option<Vec<u8>> {
    None
}

fn read_bounded(file: File) -> Option<Vec<u8>> {
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > dimaster_limits::KITTY_PAYLOAD_BYTES.size() as u64 {
        return None;
    }
    let mut data = Vec::new();
    file.take(dimaster_limits::KITTY_PAYLOAD_BYTES.size() as u64)
        .read_to_end(&mut data)
        .ok()?;
    Some(data)
}

fn raw_pixels(command: &Pending, data: Vec<u8>, depth: usize) -> Option<Animation> {
    let (width, height) = (command.number(b's') as usize, command.number(b'v') as usize);
    let sizes = (1..=dimaster_limits::KITTY_IMAGE_SIDE.size()).contains(&width)
        && (1..=dimaster_limits::KITTY_IMAGE_SIDE.size()).contains(&height);
    let needed = width.checked_mul(height)?.checked_mul(depth)?;
    let rgba_bytes = width.checked_mul(height)?.checked_mul(4)?;
    if !sizes || rgba_bytes > dimaster_limits::IMAGE_DECODE_BYTES.size() || data.len() < needed {
        return None;
    }
    let pixels = data[..needed]
        .chunks(depth)
        .flat_map(|p| [p[0], p[1], p[2], p.get(3).copied().unwrap_or(255)])
        .collect();
    Some(Animation::still(width, height, pixels))
}

/// Содержимое передачи: готовые пиксели или файл картинки.
enum Loaded {
    Pixels(Option<Animation>),
    File(Vec<u8>),
}

fn load(command: &Pending) -> Option<Loaded> {
    let mut data = decode_base64(&command.data)?;
    match command.letter(b't', b'd') {
        b'd' => {}
        medium @ (b'f' | b't') => data = read_file(&data, medium == b't')?,
        b's' => data = read_shm(&data)?,
        _ => return None,
    }
    if command.letter(b'o', 0) == b'z' {
        data = inflate_zlib(&data, dimaster_limits::KITTY_PAYLOAD_BYTES.size() * 4)?;
    }
    match command.number(b'f') {
        100 => Some(Loaded::File(data)),
        24 => Some(Loaded::Pixels(raw_pixels(command, data, 3))),
        0 | 32 => Some(Loaded::Pixels(raw_pixels(command, data, 4))),
        _ => None,
    }
}

fn crop_rect(command: &Pending, picture: &Picture) -> Option<[u32; 4]> {
    let (x, y) = (command.number(b'x'), command.number(b'y'));
    let (w, h) = (command.number(b'w'), command.number(b'h'));
    if x == 0 && y == 0 && w == 0 && h == 0 {
        return None;
    }
    let (pw, ph) = picture.dimensions();
    let (pw, ph) = (pw as u32, ph as u32);
    if x >= pw || y >= ph {
        return None;
    }
    let cw = if w == 0 { pw - x } else { w.min(pw - x) };
    let ch = if h == 0 { ph - y } else { h.min(ph - y) };
    (cw > 0 && ch > 0).then_some([x, y, cw, ch])
}

fn blit_frame(
    canvas: &mut [u8],
    cw: usize,
    ch: usize,
    src: &Animation,
    at: (usize, usize),
    replace: bool,
) {
    let pixels = &src.frames[0].pixels;
    for row in 0..src.height.min(ch.saturating_sub(at.1)) {
        for col in 0..src.width.min(cw.saturating_sub(at.0)) {
            let si = (row * src.width + col) * 4;
            let di = ((at.1 + row) * cw + at.0 + col) * 4;
            if replace {
                canvas[di..di + 4].copy_from_slice(&pixels[si..si + 4]);
            } else {
                blend_pixel(&mut canvas[di..di + 4], &pixels[si..si + 4]);
            }
        }
    }
}

fn blend_pixel(dst: &mut [u8], src: &[u8]) {
    let a = u16::from(src[3]);
    let inv = 255 - a;
    for i in 0..3 {
        dst[i] = ((u16::from(src[i]) * a + u16::from(dst[i]) * inv) / 255) as u8;
    }
    dst[3] = dst[3].saturating_add(((a * u16::from(255 - dst[3])) / 255) as u8);
}

fn frame_delay(command: &Pending) -> u32 {
    match command.signed(b'z') {
        Some(z) if z < 0 => 1,
        Some(z) if z > 0 => z as u32,
        _ => 40,
    }
}

// кадр поверх базового заменяет номер `r` или добавляется в конец
fn add_frame(command: &Pending, anim: &mut Animation, source: &Animation) -> bool {
    let (width, height) = (anim.width, anim.height);
    let index = command.number(b'r').checked_sub(1).map(|i| i as usize);
    let replaced = index.filter(|&i| i < anim.frames.len());
    // крошечная команда создаёт полный кадр: без предела память кончится
    if replaced.is_none()
        && anim.bytes() + width * height * 4 > dimaster_limits::IMAGE_MEMORY_BYTES.size()
    {
        return false;
    }
    let base = command.number(b'c').checked_sub(1);
    let base = base.and_then(|i| anim.frames.get(i as usize));
    let mut pixels = base.map_or_else(|| vec![0; width * height * 4], |f| f.pixels.clone());
    let at = (command.number(b'x') as usize, command.number(b'y') as usize);
    let replace = command.number(b'X') == 1;
    blit_frame(&mut pixels, width, height, source, at, replace);
    let frame = Frame {
        pixels,
        delay: frame_delay(command),
    };
    match replaced {
        Some(i) => anim.frames[i] = frame,
        None => anim.frames.push(frame),
    }
    true
}

impl State {
    pub(crate) fn kitty(&mut self, data: &[u8]) {
        let part = parse(data);
        let more = part.number(b'm') == 1;
        // у продолжений есть только m, ключи берутся из первой части
        let mut command = match self.graphics.pending.take() {
            Some(mut first) => {
                if !first.overflowed {
                    first.data.extend_from_slice(&part.data);
                }
                first
            }
            None => part,
        };
        if command.data.len() > dimaster_limits::KITTY_PAYLOAD_BYTES.size() {
            command.overflowed = true;
            command.data = Vec::new();
        }
        if more {
            self.graphics.pending = Some(command);
            return;
        }
        if command.overflowed {
            self.kitty_reply(&command, false);
            return;
        }
        command.keys.remove(&b'm');
        self.kitty_command(command);
    }

    fn kitty_command(&mut self, command: Pending) {
        let ok = match command.letter(b'a', b't') {
            b't' | b'T' | b'q' | b'f' => return self.kitty_load(command),
            b'p' => self.kitty_put(&command),
            b'a' => self.kitty_animate(&command),
            b'd' => return self.kitty_delete(&command),
            _ => false,
        };
        self.kitty_reply(&command, ok);
    }

    // команды с данными: ответ уходит после декодирования
    fn kitty_load(&mut self, mut command: Pending) {
        let loaded = load(&command);
        // исходный base64 больше не нужен и не должен ждать декодера
        command.data = Vec::new();
        match loaded {
            Some(Loaded::File(file)) => self.decode_or_defer(file, Then::Kitty(command)),
            Some(Loaded::Pixels(animation)) => self.kitty_finish(&command, animation),
            None => self.kitty_finish(&command, None),
        }
    }

    pub(super) fn kitty_finish(&mut self, command: &Pending, animation: Option<Animation>) {
        let action = command.letter(b'a', b't');
        let ok = animation.is_some_and(|animation| match action {
            b'f' => self.kitty_frame(command, &animation),
            _ => self.kitty_transmit(command, action, animation),
        });
        self.kitty_reply(command, ok);
    }

    fn kitty_transmit(&mut self, command: &Pending, action: u8, animation: Animation) -> bool {
        if action == b'q' {
            return true;
        }
        let picture = self.graphics.picture(animation);
        let id = command.number(b'i');
        if id != 0 {
            self.graphics.keep(id, picture.clone());
        }
        if action == b'T' {
            self.kitty_show(command, picture);
        }
        true
    }

    fn kitty_put(&mut self, command: &Pending) -> bool {
        let Some(picture) = self.graphics.get(command.number(b'i')) else {
            return false;
        };
        self.kitty_show(command, picture);
        true
    }

    fn kitty_show(&mut self, command: &Pending, picture: Arc<Picture>) {
        let id = (command.number(b'i'), command.number(b'p'));
        let crop = crop_rect(command, &picture);
        let size = |key| Some(command.number(key) as usize);
        if command.number(b'U') == 1 {
            if id.0 == 0 {
                return;
            }
            let (pw, ph) = picture.dimensions();
            let (cols, rows) = self.raw_image_cells(pw.max(1), ph.max(1), size(b'c'), size(b'r'));
            let placement = VirtualPlacement {
                picture,
                cols: cols.clamp(1, dimaster_limits::IMAGE_ROWS.size()),
                rows: rows.clamp(1, dimaster_limits::IMAGE_ROWS.size()),
            };
            self.graphics.put_virtual(id, placement);
            return;
        }
        let cells = self.image_cells(&picture, size(b'c'), size(b'r'), crop);
        self.place(picture, cells, id, crop);
        self.keep_under_text();
        if command.number(b'C') != 1 {
            self.advance_past(cells);
        }
    }

    fn kitty_frame(&mut self, command: &Pending, source: &Animation) -> bool {
        let Some(picture) = self.graphics.get(command.number(b'i')) else {
            return false;
        };
        if !add_frame(command, &mut picture.animation.write(), source) {
            return false;
        }
        picture.generation.fetch_add(1, Ordering::Relaxed);
        // выросшая анимация может вытеснить другие картинки
        self.graphics.trim();
        self.enforce_image_budget();
        true
    }

    fn kitty_animate(&mut self, command: &Pending) -> bool {
        let Some(picture) = self.graphics.get(command.number(b'i')) else {
            return false;
        };
        self.apply_animation_state(command, &picture);
        self.apply_frame_seek(command, &picture);
        true
    }

    fn apply_animation_state(&self, command: &Pending, picture: &Picture) {
        let mut pb = picture.playback.write();
        match command.number(b's') {
            1 => {
                pb.paused_frame = picture.current_frame_unlocked(&pb);
                pb.running = false;
            }
            2 | 3 => {
                pb.running = true;
                *picture.started.write() = Instant::now();
            }
            _ => {}
        }
        match command.number(b'v') {
            1 => pb.loops = 0,
            n if n > 1 => pb.loops = n - 1,
            _ => {}
        }
    }

    fn apply_frame_seek(&self, command: &Pending, picture: &Picture) {
        let mut anim = picture.animation.write();
        if let Some(r) = command.number(b'r').checked_sub(1)
            && let Some(frame) = anim.frames.get_mut(r as usize)
            && let Some(z) = command.signed(b'z')
        {
            frame.delay = if z <= 0 { 1 } else { z as u32 };
        }
        if let Some(c) = command.number(b'c').checked_sub(1)
            && (c as usize) < anim.frames.len()
        {
            picture.playback.write().paused_frame = c as usize;
            let offset: u64 = anim.frames[..c as usize]
                .iter()
                .map(|f| u64::from(f.delay))
                .sum();
            *picture.started.write() = Instant::now()
                .checked_sub(Duration::from_millis(offset))
                .unwrap_or_else(Instant::now);
        }
    }

    // заглавная буква вдобавок освобождает данные картинки
    fn kitty_delete(&mut self, command: &Pending) {
        let target = command.letter(b'd', b'a');
        let id = (command.number(b'i'), command.number(b'p'));
        let by_id = target.eq_ignore_ascii_case(&b'i');
        if by_id {
            self.remove_images(|p| p.id.0 == id.0 && (id.1 == 0 || p.id.1 == id.1));
            self.graphics.remove_virtual(id.0, id.1);
        } else if target.eq_ignore_ascii_case(&b'a') {
            self.remove_images(|_| true);
            self.graphics.remove(None);
        }
        if target.is_ascii_uppercase() {
            self.graphics.remove(by_id.then_some(id.0));
        }
    }

    // q=1 подавляет успех, q=2 — и ошибки; без номера отвечать некому
    fn kitty_reply(&mut self, command: &Pending, ok: bool) {
        let (id, quiet) = (command.number(b'i'), command.number(b'q'));
        if id == 0 || quiet >= 2 || (ok && quiet == 1) {
            return;
        }
        let status = if ok { "OK" } else { "EINVAL:cannot process" };
        let placement = match command.number(b'p') {
            0 => String::new(),
            p => format!(",p={p}"),
        };
        self.answer(format!("\x1b_Gi={id}{placement};{status}\x1b\\"));
    }
}

impl Picture {
    fn current_frame_unlocked(&self, pb: &super::Playback) -> usize {
        if !pb.running {
            return pb.paused_frame;
        }
        self.animation
            .read()
            .frame_at_limit(self.started.read().elapsed(), pb.loops)
            .0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_and_device_files_are_never_opened() {
        for path in [
            "/proc/self/environ",
            "/sys/kernel/uevent_seqnum",
            "/dev/null",
        ] {
            assert!(open_checked(Path::new(path)).is_none(), "{path}");
        }
        let link = std::env::temp_dir().join(format!("dimaster-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("/proc/self/environ", &link).unwrap();
        assert!(open_checked(&link).is_none(), "ссылка в /proc");
        std::fs::remove_file(link).unwrap();
        assert!(open_checked(Path::new("/etc/hosts")).is_some());
    }
}
