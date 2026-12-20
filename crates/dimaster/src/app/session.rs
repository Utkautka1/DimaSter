//! Процесс в PTY и потоки обмена с ним.
//!
//! Вывод разбирается в отдельном потоке прямо в общий терминал, а ввод пишется
//! из третьего: ни поток вывода, ни программа, переставшая читать ввод, не
//! замораживают окно.

use dimaster_i18n::t;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread;

use dimaster_pty::{Pty, WindowSize};

use crate::app::shared::{SharedTerminal, Signals};
use crate::integration;
use crate::storage::restore::RESTORE_ENV;

/// Что и как запускать в PTY.
#[derive(Debug)]
pub(crate) struct Launch<'a> {
    pub(crate) args: &'a [String],
    pub(crate) term_name: &'a str,
    pub(crate) directory: Option<&'a Path>,
    // сокет управления этим окном
    pub(crate) socket: Option<&'a Path>,
    /// Подключать ли интеграцию с shell.
    pub(crate) integrate: bool,
    /// Переменные из настроек.
    pub(crate) env: &'a [(String, String)],
}

// чужие значения от внешнего DimaSter не должны наследоваться до подстановки новых
fn reset_env(command: &mut Command, socket: Option<&Path>) {
    command
        .env_remove("DIMASTER_SOCKET")
        .env_remove(RESTORE_ENV)
        .env_remove("DIMASTER_STARTUP_FETCH")
        .env_remove("DIMASTER_FETCH_EARLY")
        .env_remove("DIMASTER_BIN")
        .env_remove("DIMASTER_COLOR_NANO")
        .env_remove("DIMASTER_COLOR_LS");
    if let Some(socket) = socket {
        command.env("DIMASTER_SOCKET", socket);
    }
}

/// Команда с окружением терминала.
pub(crate) fn command(launch: &Launch<'_>) -> Command {
    let mut command = Command::new(&launch.args[0]);
    let (term, terminfo) = crate::integration::terminfo::select(launch.term_name);
    if let Some(directory) = terminfo {
        command.env("TERMINFO", directory);
    }
    if let Some(directory) = launch.directory {
        command.current_dir(directory);
    }
    reset_env(&mut command, launch.socket);
    command.envs(launch.env.iter().cloned());
    if launch.integrate {
        let injection = integration::inject(launch.args);
        command.args(injection.args).envs(injection.env);
    }
    command
        .args(&launch.args[1..])
        .env("TERM", term)
        .env("COLORTERM", "truecolor")
        .env("TERM_PROGRAM", "dimaster");
    command
}

/// Куда попадает вывод shell и как об этом узнаёт окно.
pub(crate) struct Output {
    pub(crate) terminal: SharedTerminal,
    pub(crate) signals: Arc<Signals>,
    pub(crate) wake: Box<dyn Fn() + Send>,
}

/// Очередь к потоку записи и объём того, что в ней ждёт.
#[derive(Clone)]
struct Input {
    sender: Sender<Vec<u8>>,
    queued: Arc<AtomicUsize>,
}

impl Input {
    fn send(&self, bytes: Vec<u8>) -> bool {
        let len = bytes.len();
        self.queued.fetch_add(len, Ordering::Relaxed);
        if self.sender.send(bytes).is_ok() {
            return true;
        }
        self.queued.fetch_sub(len, Ordering::Relaxed);
        false
    }

    // программа, которая спрашивает, но не читает, не должна растить память
    fn reply(&self, bytes: Vec<u8>) -> bool {
        self.queued.load(Ordering::Relaxed) > dimaster_limits::REPLY_BACKLOG_BYTES.size()
            || self.send(bytes)
    }
}

/// Запущенный shell и потоки обмена с ним.
pub(crate) struct Session {
    pty: Pty,
    input: Input,
}

impl Session {
    /// Запускает shell и поток, который разбирает его вывод прямо в терминал.
    pub(crate) fn spawn(launch: &Launch<'_>, size: WindowSize, output: Output) -> io::Result<Self> {
        let pty = Pty::spawn(command(launch), size)?;
        let (sender, input_rx) = channel();
        let queued = Arc::default();
        let input = Input { sender, queued };
        let reader = pty.try_clone_master()?;
        let writer = pty.try_clone_master()?;
        let replies = input.clone();
        let queued = input.queued.clone();
        let (tx, rx) = sync_channel(READ_QUEUE_CHUNKS);
        thread::spawn(move || read_loop(reader, tx));
        thread::spawn(move || parse_loop(rx, &output, &replies));
        thread::spawn(move || write_loop(writer, &input_rx, &queued));
        Ok(Self { pty, input })
    }

    pub(crate) fn pid(&self) -> u32 {
        self.pty.id()
    }

    pub(crate) fn send(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() && !self.input.send(bytes) {
            log::debug!("{}", t!("shell уже закрыт, ввод отброшен"));
        }
    }

    pub(crate) fn resize(&self, size: WindowSize) {
        if let Err(e) = self.pty.resize(size) {
            log::error!(
                "{}",
                t!("Не удалось изменить размер PTY: {error}", error = e)
            );
        }
    }
}

// буфер 256 КБ снижает число syscall'ов на потоке чтения PTY
const READ_BUFFER_BYTES: usize = 256 * 1024;
// ограничение очереди между читателем и парсером (защита памяти при бесконечном выводе)
const READ_QUEUE_CHUNKS: usize = 64;
// верхний предел пачки до принудительного захвата блокировки терминала
const PENDING_LIMIT_BYTES: usize = 2 * 1024 * 1024;
// сколько байт парсить за один захват лока, чтобы окно не голодало при бесконечном потоке
const PARSE_SLICE_BYTES: usize = 512 * 1024;

// блокировка берётся на одну порцию и отдаётся на время работы ffmpeg
fn feed_guard(
    terminal: &SharedTerminal,
    mut guard: parking_lot::MutexGuard<'_, dimaster_grid::Terminal>,
    mut bytes: &[u8],
) -> Vec<u8> {
    let mut reply = Vec::new();
    let (used, slow) = guard.advance_part(bytes);
    if slow.is_none() && used == bytes.len() {
        reply.extend(guard.take_reply());
        return reply;
    }
    drop(guard);
    bytes = &bytes[used..];
    if let Some(slow) = slow {
        let image = slow.decode();
        let mut g = terminal.lock();
        g.finish_image(image);
        reply.extend(g.take_reply());
    }
    reply.extend(feed_rest(terminal, bytes));
    reply
}

fn feed_rest(terminal: &SharedTerminal, mut bytes: &[u8]) -> Vec<u8> {
    let mut reply = Vec::new();
    while !bytes.is_empty() {
        let chunk = bytes.len().min(PARSE_SLICE_BYTES);
        let (used, slow) = {
            let mut guard = terminal.lock();
            let step = guard.advance_part(&bytes[..chunk]);
            if step.1.is_none() && step.0 == bytes.len() {
                reply.extend(guard.take_reply());
            }
            step
        };
        bytes = &bytes[used..];
        if let Some(slow) = slow {
            let image = slow.decode();
            let mut g = terminal.lock();
            g.finish_image(image);
            reply.extend(g.take_reply());
        }
    }
    reply
}

fn try_flush(output: &Output, pending: &mut Vec<u8>, force: bool) -> Option<Vec<u8>> {
    if pending.is_empty() {
        return None;
    }
    let guard = if force {
        output.terminal.lock()
    } else {
        output.terminal.try_lock()?
    };
    let reply = feed_guard(&output.terminal, guard, pending);
    pending.clear();
    Some(reply)
}

fn handle_reply(output: &Output, replies: &Input, reply: Option<Vec<u8>>) -> bool {
    let Some(reply) = reply else { return true };
    if !reply.is_empty() && !replies.reply(reply) {
        output.signals.close();
        output.signals.raise();
        (output.wake)();
        return false;
    }
    if output.signals.raise() {
        (output.wake)();
    }
    true
}

// отдельный поток читает PTY без блокировки на Terminal, чтобы cat/сборки не ждали окно
fn read_loop(mut reader: impl Read, tx: SyncSender<Vec<u8>>) {
    let mut buf = vec![0; READ_BUFFER_BYTES];
    loop {
        // EIO после выхода shell — обычное завершение
        let read = reader.read(&mut buf).unwrap_or(0);
        if read == 0 || tx.send(buf[..read].to_vec()).is_err() {
            return;
        }
    }
}

fn drain_queue(rx: &Receiver<Vec<u8>>, pending: &mut Vec<u8>) -> bool {
    while pending.len() < PENDING_LIMIT_BYTES {
        match rx.try_recv() {
            Ok(chunk) => pending.extend_from_slice(&chunk),
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => return true,
        }
    }
    false
}

fn emit_paced_wake(
    output: &Output,
    replies: &Input,
    reply: Option<Vec<u8>>,
    due: bool,
    last_wake: &mut Option<std::time::Instant>,
) -> bool {
    let Some(reply) = reply else { return true };
    if !reply.is_empty() && !replies.reply(reply) {
        output.signals.close();
        output.signals.raise();
        (output.wake)();
        return false;
    }
    if due && output.signals.raise() {
        *last_wake = Some(std::time::Instant::now());
        (output.wake)();
    }
    true
}

fn parse_loop(rx: Receiver<Vec<u8>>, output: &Output, replies: &Input) {
    let mut pending = Vec::with_capacity(PENDING_LIMIT_BYTES);
    let mut last_wake: Option<std::time::Instant> = None;
    let wake_gap = std::time::Duration::from_millis(4);
    loop {
        let before = pending.len();
        let closed = recv_next(&rx, &mut pending, wake_gap);
        let timed_out = !closed && before > 0 && pending.len() == before;
        let force = closed || timed_out || pending.len() >= PENDING_LIMIT_BYTES;
        let reply = try_flush(output, &mut pending, force);
        let timed = last_wake.is_none_or(|t| t.elapsed() >= wake_gap);
        let due = closed || force || pending.is_empty() || timed;
        if !emit_paced_wake(output, replies, reply, due, &mut last_wake) {
            return;
        }
        if closed {
            break;
        }
    }
    let _ = handle_reply(output, replies, try_flush(output, &mut pending, true));
    output.signals.close();
    output.signals.raise();
    (output.wake)();
}

fn recv_next(rx: &Receiver<Vec<u8>>, pending: &mut Vec<u8>, wait: std::time::Duration) -> bool {
    let got = if pending.is_empty() {
        rx.recv().map_err(|_| true)
    } else {
        // не засыпаем навечно, если окно держало лок на интерактивном символе
        rx.recv_timeout(wait)
            .map_err(|e| matches!(e, std::sync::mpsc::RecvTimeoutError::Disconnected))
    };
    match got {
        Ok(chunk) => {
            pending.extend_from_slice(&chunk);
            drain_queue(rx, pending)
        }
        Err(disconnected) => disconnected,
    }
}

fn write_loop(mut writer: impl Write, input: &Receiver<Vec<u8>>, queued: &AtomicUsize) {
    for bytes in input {
        if let Err(e) = writer.write_all(&bytes) {
            log::debug!("{}", t!("запись в PTY прекращена: {error}", error = e));
            return;
        }
        queued.fetch_sub(bytes.len(), Ordering::Relaxed);
    }
}
