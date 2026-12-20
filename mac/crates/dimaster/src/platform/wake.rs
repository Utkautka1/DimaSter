//! Кроссплатформенный неблокирующий канал пробуждения (self-pipe).
//!
//! Нужен циклу событий, чтобы безопасно будить поток UI из фоновых потоков
//! (вывод PTY, события конфигурации, IPC, доступность) без потери сигналов.
//! На Linux используется атомарный `pipe2(O_NONBLOCK | O_CLOEXEC)`,
//! на остальных Unix-системах (macOS) — связка `pipe` + `fcntl`.

use std::ffi::{c_int, c_void};
use std::io;

/// Неблокирующий pipe для межпоточного пробуждения цикла событий.
pub(crate) struct WakePipe {
    read_fd: c_int,
    write_fd: c_int,
}

impl WakePipe {
    /// Создаёт новый неблокирующий pipe с флагом `FD_CLOEXEC`.
    ///
    /// Возвращает ошибку ОС, если дескрипторы не удалось выделить или настроить.
    pub(crate) fn new() -> io::Result<Self> {
        let fds = create_raw_pipe()?;
        Ok(Self {
            read_fd: fds[0],
            write_fd: fds[1],
        })
    }

    /// Возвращает файловый дескриптор для ожидания событий (`poll`/`CFFileDescriptor`).
    #[cfg(any(target_os = "linux", test))]
    pub(crate) const fn read_fd(&self) -> c_int {
        self.read_fd
    }

    /// Возвращает файловый дескриптор для записи сигнала пробуждения.
    pub(crate) const fn write_fd(&self) -> c_int {
        self.write_fd
    }

    /// Отправляет один байт пробуждения без блокировки вызывающего потока.
    ///
    /// Переполнение буфера (`EAGAIN`) игнорируется: канал уже содержит сигнал.
    #[cfg(test)]
    pub(crate) fn wake(&self) {
        wake_raw_fd(self.write_fd);
    }

    /// Вычитывает все накопленные байты пробуждения, чтобы `poll` снова заснул.
    pub(crate) fn drain(&self) {
        drain_raw_fd(self.read_fd);
    }
}

impl Drop for WakePipe {
    fn drop(&mut self) {
        close_fd(self.read_fd);
        close_fd(self.write_fd);
    }
}

/// Пишет один байт в сырой `write_fd` без блокировки.
///
/// Используется прокси-объектами, которые хранят только дескриптор записи
/// и не владеют временем жизни самого `WakePipe`.
pub(crate) fn wake_raw_fd(fd: c_int) {
    if fd < 0 {
        return;
    }
    let byte = [1u8; 1];
    // SAFETY: валидная ссылка на буфер длиной 1 байт; write в неблокирующий fd безопасен.
    unsafe {
        let _ = libc::write(fd, byte.as_ptr().cast::<c_void>(), 1);
    }
}

/// Вычитывает все доступные байты из сырого `read_fd` до `EAGAIN`/ошибки.
pub(crate) fn drain_raw_fd(fd: c_int) {
    if fd < 0 {
        return;
    }
    let mut buffer = [0u8; 64];
    // SAFETY: пишем только в собственный стековый буфер указанного размера.
    unsafe { while libc::read(fd, buffer.as_mut_ptr().cast::<c_void>(), buffer.len()) > 0 {} }
}

#[cfg(target_os = "linux")]
fn create_raw_pipe() -> io::Result<[c_int; 2]> {
    let mut fds = [0 as c_int; 2];
    // SAFETY: `pipe2` инициализирует ровно 2 элемента массива `fds`.
    let rc = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(fds)
}

#[cfg(not(target_os = "linux"))]
fn create_raw_pipe() -> io::Result<[c_int; 2]> {
    let mut fds = [0 as c_int; 2];
    // SAFETY: `pipe` инициализирует ровно 2 элемента массива `fds`.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    if let Err(err) = configure_pipe_fds(fds) {
        close_fd(fds[0]);
        close_fd(fds[1]);
        return Err(err);
    }
    Ok(fds)
}

#[cfg(not(target_os = "linux"))]
fn configure_pipe_fds(fds: [c_int; 2]) -> io::Result<()> {
    for fd in fds {
        set_fd_flag(fd, libc::F_GETFL, libc::F_SETFL, libc::O_NONBLOCK)?;
        set_fd_flag(fd, libc::F_GETFD, libc::F_SETFD, libc::FD_CLOEXEC)?;
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn set_fd_flag(fd: c_int, get_cmd: c_int, set_cmd: c_int, flag: c_int) -> io::Result<()> {
    // SAFETY: стандартный вызов `fcntl` с целочисленным аргументом без указателей.
    let current = unsafe { libc::fcntl(fd, get_cmd) };
    if current < 0 {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::fcntl(fd, set_cmd, current | flag) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn close_fd(fd: c_int) {
    if fd >= 0 {
        // SAFETY: закрывается собственный дескриптор pipe один раз при `Drop` или откате.
        unsafe {
            let _ = libc::close(fd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_wake_and_drain_roundtrip() {
        let pipe = WakePipe::new().expect("wake pipe creation failed");
        assert!(pipe.read_fd() >= 0);
        assert!(pipe.write_fd() >= 0);
        assert_ne!(pipe.read_fd(), pipe.write_fd());

        pipe.wake();
        let mut pfd = libc::pollfd {
            fd: pipe.read_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, 50) };
        assert_eq!(ready, 1);
        assert_ne!(pfd.revents & libc::POLLIN, 0);

        pipe.drain();
        pfd.revents = 0;
        let after_drain = unsafe { libc::poll(&mut pfd, 1, 0) };
        assert_eq!(after_drain, 0);
    }

    #[test]
    fn multiple_wakes_and_idempotent_drain() {
        let pipe = WakePipe::new().expect("wake pipe creation failed");
        for _ in 0..8 {
            pipe.wake();
        }
        pipe.drain();
        // Повторный drain на пустом неблокирующем канале не должен блокироваться.
        pipe.drain();
        let mut pfd = libc::pollfd {
            fd: pipe.read_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, 0) };
        assert_eq!(ready, 0);
    }

    #[test]
    fn wake_raw_fd_signals_reader() {
        let pipe = WakePipe::new().expect("wake pipe creation failed");
        wake_raw_fd(pipe.write_fd());
        let mut pfd = libc::pollfd {
            fd: pipe.read_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, 50) };
        assert_eq!(ready, 1);
        pipe.drain();
    }
}
