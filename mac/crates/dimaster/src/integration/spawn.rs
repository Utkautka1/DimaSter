//! Асинхронный запуск дочерних процессов из Lua-плагинов (`dimaster.spawn`).
//!
//! Процессы работают в фоновых потоках с жёстким таймаутом, лимитом вывода
//! и возможностью отмены, возвращая результат на поток окна через `Wake`.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dimaster_config::{SpawnRequest, SpawnResult};
use dimaster_i18n::tr;

type Sink = Arc<Mutex<Option<Arc<dyn Fn(u64, SpawnResult) + Send + Sync>>>>;

/// Реестр активных фоновых процессов окна.
#[derive(Default)]
pub(crate) struct SpawnManager {
    active: HashMap<u64, Arc<AtomicBool>>,
    sink: Sink,
}

impl SpawnManager {
    pub(crate) fn set_sink(&mut self, f: impl Fn(u64, SpawnResult) + Send + Sync + 'static) {
        *self.sink.lock().expect("spawn sink poisoned") = Some(Arc::new(f));
    }

    pub(crate) fn finish(&mut self, id: u64) {
        self.active.remove(&id);
    }

    pub(crate) fn cancel(&mut self, id: u64) {
        if let Some(flag) = self.active.get(&id) {
            flag.store(true, Ordering::Release);
        }
    }

    pub(crate) fn spawn(&mut self, req: SpawnRequest) {
        if self.active.len() >= dimaster_limits::PLUGIN_SPAWN_MAX.size() {
            let res = fail_result(tr("слишком много фоновых процессов"));
            notify(&self.sink, req.id, res);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.active.insert(req.id, cancel.clone());
        let sink = self.sink.clone();
        thread::spawn(move || {
            let id = req.id;
            let res = run_task(req, &cancel);
            notify(&sink, id, res);
        });
    }
}

fn notify(sink: &Sink, id: u64, result: SpawnResult) {
    let cb = sink.lock().ok().and_then(|g| g.clone());
    if let Some(cb) = cb {
        cb(id, result);
    }
}

fn fail_result(stderr: String) -> SpawnResult {
    SpawnResult {
        ok: false,
        code: -1,
        stdout: String::new(),
        stderr,
        timed_out: false,
    }
}

fn run_task(req: SpawnRequest, cancel: &AtomicBool) -> SpawnResult {
    let mut cmd = build_command(&req);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return fail_result(e.to_string()),
    };
    write_stdin(&mut child, req.stdin);
    let out_reader = spawn_reader(child.stdout.take(), req.max_bytes);
    let err_reader = spawn_reader(child.stderr.take(), req.max_bytes);
    let (status, timed_out) = wait_child(&mut child, req.timeout_ms, cancel);
    let stdout = join_text(out_reader);
    let stderr = join_text(err_reader);
    finish_result(status, stdout, stderr, timed_out)
}

fn build_command(req: &SpawnRequest) -> Command {
    let mut cmd = Command::new(&req.program);
    cmd.args(&req.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.stdin(match req.stdin {
        Some(_) => Stdio::piped(),
        None => Stdio::null(),
    });
    if let Some(cwd) = &req.cwd {
        cmd.current_dir(cwd);
    }
    for (k, v) in &req.env {
        cmd.env(k, v);
    }
    cmd
}

fn write_stdin(child: &mut Child, input: Option<String>) {
    let Some(mut stdin) = child.stdin.take() else {
        return;
    };
    let Some(data) = input else { return };
    thread::spawn(move || {
        let _ = stdin.write_all(data.as_bytes());
    });
}

fn spawn_reader<R: Read + Send + 'static>(pipe: Option<R>, max: usize) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || pipe.map_or_else(Vec::new, |r| read_capped(r, max)))
}

fn read_capped(mut reader: impl Read, max: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    while let Ok(n) = reader.read(&mut buf) {
        if n == 0 {
            break;
        }
        let room = max.saturating_sub(out.len());
        out.extend_from_slice(&buf[..n.min(room)]);
        if out.len() >= max {
            let _ = io::copy(&mut reader, &mut io::sink());
            break;
        }
    }
    out
}

fn wait_child(
    child: &mut Child,
    timeout_ms: u64,
    cancel: &AtomicBool,
) -> (Option<ExitStatus>, bool) {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return (Some(status), false);
        }
        if cancel.load(Ordering::Acquire) || Instant::now() >= deadline {
            let timed_out = !cancel.load(Ordering::Acquire);
            let _ = child.kill();
            return (child.wait().ok(), timed_out);
        }
        thread::sleep(Duration::from_millis(15));
    }
}

fn join_text(handle: JoinHandle<Vec<u8>>) -> String {
    let bytes = handle.join().unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn finish_result(
    status: Option<ExitStatus>,
    stdout: String,
    stderr: String,
    timed_out: bool,
) -> SpawnResult {
    let code = status.and_then(|s| s.code()).unwrap_or(-1);
    let ok = !timed_out && status.is_some_and(|s| s.success());
    SpawnResult {
        ok,
        code,
        stdout,
        stderr,
        timed_out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn runs_process_and_reports_output() {
        let mut mgr = SpawnManager::default();
        let (tx, rx) = mpsc::channel();
        mgr.set_sink(move |id, res| {
            let _ = tx.send((id, res));
        });
        mgr.spawn(SpawnRequest {
            id: 7,
            program: "printf".into(),
            args: vec!["hi".into()],
            cwd: None,
            env: Vec::new(),
            stdin: None,
            timeout_ms: 5000,
            max_bytes: 1024,
        });
        let (id, res) = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(id, 7);
        assert!(res.ok);
        assert_eq!(res.stdout, "hi");
    }
}
