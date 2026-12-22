//! Удалённое управление: открытый просмотрщик слушает сокет, а
//! `dimaster view --send "команда"` выполняет в нём команду.
//!
//! Включается только явно. Сокет лежит в `XDG_RUNTIME_DIR`, закрытом для
//! других пользователей; без этого каталога управления нет.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

const PREFIX: &str = "dimaster-view-";
/// Присланная команда и куда ответить.
pub(crate) struct Request {
    pub(crate) line: String,
    reply: UnixStream,
}

impl Request {
    pub(crate) fn answer(mut self, text: &str) {
        // отправитель мог уже уйти — это не ошибка просмотрщика
        let _ = writeln!(self.reply, "{text}");
    }
}

/// Слушающий сокет; файл удаляется вместе с ним, а accept-поток останавливается.
pub(crate) struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    pub(crate) requests: Receiver<Request>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = UnixStream::connect(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

fn runtime() -> io::Result<PathBuf> {
    if let Some(directory) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
        return Ok(directory);
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: getuid() не принимает указателей и всегда безопасен.
        let uid = unsafe { libc::getuid() };
        let dir = std::env::temp_dir().join(format!("dimaster-run-{uid}"));
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    #[cfg(not(target_os = "macos"))]
    Err(io::Error::other("XDG_RUNTIME_DIR"))
}

fn receive(stream: UnixStream, requests: &Sender<Request>) -> Result<bool, ()> {
    // молчащий клиент не должен останавливать остальных
    let _ = stream.set_read_timeout(Some(dimaster_limits::VIEW_CONNECT_SECS.secs()));
    let limit = dimaster_limits::VIEW_COMMAND_BYTES.get();
    let mut line = String::new();
    let Ok(_) = BufReader::new((&stream).take(limit + 1)).read_line(&mut line) else {
        return Ok(true);
    };
    if line.len() as u64 > limit {
        return Ok(true);
    }
    let request = Request {
        line: line.trim_end().to_owned(),
        reply: stream,
    };
    requests.send(request).map(|()| true).map_err(|_| ())
}

fn listen_at(path: PathBuf) -> io::Result<Server> {
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    let (sender, requests) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if flag.load(Ordering::Acquire) || receive(stream, &sender).is_err() {
                break;
            }
        }
    });
    Ok(Server {
        path,
        stop,
        requests,
    })
}

pub(crate) fn listen() -> io::Result<Server> {
    let name = format!("{PREFIX}{}.sock", std::process::id());
    listen_at(runtime()?.join(name))
}

// сокеты в каталоге, новые первыми
fn sockets(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let ours = |path: &PathBuf| {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        name.starts_with(PREFIX) && name.ends_with(".sock")
    };
    let entries = std::fs::read_dir(directory)?.flatten().map(|e| e.path());
    let mut found: Vec<_> = entries.filter(ours).collect();
    found.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    found.reverse();
    Ok(found)
}

fn send_to(directory: &Path, line: &str) -> io::Result<String> {
    // от упавшего просмотрщика остаётся файл, к нему не подключиться
    let mut stream = sockets(directory)?
        .iter()
        .find_map(|p| UnixStream::connect(p).ok())
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    stream.set_read_timeout(Some(dimaster_limits::VIEW_REPLY_SECS.secs()))?;
    writeln!(stream, "{line}")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer.trim_end().to_owned())
}

/// Выполняет команду в последнем открытом просмотрщике.
pub fn send(line: &str) -> io::Result<String> {
    send_to(&runtime()?, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_goes_there_and_answer_back() {
        let directory =
            std::env::temp_dir().join(format!("dimaster-remote-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("каталог");
        let server = listen_at(directory.join(format!("{PREFIX}1.sock"))).expect("сокет");
        let from = directory.clone();
        let client = std::thread::spawn(move || send_to(&from, "o age"));
        let request = server.requests.recv().expect("команда");
        assert_eq!(request.line, "o age");
        request.answer("ok");
        assert_eq!(client.join().expect("клиент").expect("ответ"), "ok");
        drop(server);
        assert!(send_to(&directory, "x").is_err());
        std::fs::remove_dir_all(&directory).expect("уборка");
    }
}
