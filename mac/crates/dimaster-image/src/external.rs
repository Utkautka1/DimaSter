//! Форматы без своего декодера: первый кадр через `ffmpeg`.
//!
//! Данные приходят от программ, поэтому ffmpeg разрешён только протокол
//! `pipe`: подсунутый плейлист не сможет прочитать файлы или открыть сеть.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{OnceLock, RwLock};
use std::thread;
use std::time::Instant;

use crate::{Animation, decode_png};

static FFMPEG_BIN: OnceLock<RwLock<String>> = OnceLock::new();

fn ffmpeg_lock() -> &'static RwLock<String> {
    FFMPEG_BIN.get_or_init(|| RwLock::new("ffmpeg".to_owned()))
}

/// Задаёт путь или имя исполняемого файла `ffmpeg` для внешних форматов.
///
/// Пустая строка возвращает значение по умолчанию (`"ffmpeg"`).
pub fn set_ffmpeg_bin(path: &str) {
    let trimmed = path.trim();
    let value = if trimmed.is_empty() {
        "ffmpeg"
    } else {
        trimmed
    };
    let mut guard = ffmpeg_lock().write().unwrap_or_else(|e| e.into_inner());
    guard.clear();
    guard.push_str(value);
}

/// Возвращает текущий путь или имя исполняемого файла `ffmpeg`.
pub fn ffmpeg_bin() -> String {
    let guard = ffmpeg_lock().read().unwrap_or_else(|e| e.into_inner());
    if guard.is_empty() {
        "ffmpeg".to_owned()
    } else {
        guard.clone()
    }
}

pub(crate) fn decode(data: &[u8]) -> Option<Animation> {
    let mut child = spawn_ffmpeg()?;
    let mut input = child.stdin.take()?;
    let mut output = child.stdout.take()?;
    let owned = data.to_vec();
    // пишем и читаем из других потоков: иначе оба процесса встанут на каналах
    let writer = thread::spawn(move || input.write_all(&owned));
    let reader = thread::spawn(move || {
        let mut png = Vec::new();
        output
            .by_ref()
            .take(dimaster_limits::DECODER_OUTPUT_BYTES.get())
            .read_to_end(&mut png)
            .map(|_| png)
    });
    wait_or_kill(&mut child);
    let _ = writer.join();
    let image = decode_png(&reader.join().ok()?.ok()?)?;
    Some(Animation::still(image.width, image.height, image.pixels))
}

fn resolve_ffmpeg() -> String {
    let configured = ffmpeg_bin();
    if configured != "ffmpeg" {
        return configured;
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("ffmpeg");
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for path in [
            "/opt/homebrew/bin/ffmpeg",
            "/usr/local/bin/ffmpeg",
            "/opt/local/bin/ffmpeg",
        ] {
            if std::path::Path::new(path).is_file() {
                return path.to_owned();
            }
        }
    }
    configured
}

fn spawn_ffmpeg() -> Option<Child> {
    Command::new(resolve_ffmpeg())
        .args(["-v", "error", "-protocol_whitelist", "pipe", "-i", "pipe:0"])
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale='min(4096,iw)':-1",
            "-pix_fmt",
            "rgba",
        ])
        .args(["-f", "image2pipe", "-c:v", "png", "pipe:1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

// вызывающий поток ждёт результата: подвисший ffmpeg нельзя ждать бесконечно
fn wait_or_kill(child: &mut Child) {
    let deadline = Instant::now() + dimaster_limits::DECODER_TIMEOUT.secs();
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        thread::sleep(dimaster_limits::DECODER_POLL_MS.millis());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_bin_defaults_updates_and_resets() {
        assert_eq!(ffmpeg_bin(), "ffmpeg");
        set_ffmpeg_bin("/custom/ffmpeg");
        assert_eq!(ffmpeg_bin(), "/custom/ffmpeg");
        set_ffmpeg_bin("   ");
        assert_eq!(ffmpeg_bin(), "ffmpeg");
    }
}
