//! **What gate-con's tests stand on**: a fake gate, a running gate-con, a
//! backoff fast enough for a test, and a key file as the install lays it.

use super::client::{Backoff, LinkConfig, LinkStatus, Source, Trust};
pub use super::fake_server::{FakeServer, ServerStream};
use super::gate_con::{self, GateConConfig};
use super::tests::SOON;
use crate::adapters::gate::CLOSE_BOUND;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// A backoff fast enough for a test: the cap is what a credential refusal
/// waits, so it is short and still distinguishable from the base.
pub const FAST: Backoff = Backoff {
    base: Duration::from_millis(20),
    cap: Duration::from_millis(400),
};

/// What the fake gate saw.
pub struct GateSeen {
    /// Exchanges open now, and the most at once.
    pub now: AtomicUsize,
    pub max: AtomicUsize,
    /// Request texts in the order their exchanges reached the gate.
    pub started: Mutex<Vec<String>>,
    /// The request lines whole, in the same order.
    pub lines: Mutex<Vec<String>>,
    /// Held exchanges whose client closed before the answer.
    pub abandoned: AtomicUsize,
    /// What a `wait:` exchange waits on: one permit answers one, in the
    /// order they reached the gate, since the semaphore is fair.
    pub answers: tokio::sync::Semaphore,
}

impl Default for GateSeen {
    fn default() -> Self {
        Self {
            now: AtomicUsize::new(0),
            max: AtomicUsize::new(0),
            started: Mutex::new(Vec::new()),
            lines: Mutex::new(Vec::new()),
            abandoned: AtomicUsize::new(0),
            answers: tokio::sync::Semaphore::new(0),
        }
    }
}

/// A fake gate: one request line in, one close line out, the shape chosen
/// by the request's text.
pub struct FakeGate {
    pub _dir: tempfile::TempDir,
    pub path: PathBuf,
    pub seen: Arc<GateSeen>,
    pub task: JoinHandle<()>,
}

impl Drop for FakeGate {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub fn close_line(text: &str) -> Vec<u8> {
    let mut line = serde_json::to_vec(
        &json!({"kind": "answered", "run": "run-1", "turn": "turn-1", "text": text}),
    )
    .unwrap();
    line.push(b'\n');
    line
}

impl FakeGate {
    pub fn start() -> Self {
        let dir = crate::test_dir::socket_dir().unwrap();
        let path = dir.path().join(crate::test_dir::SOCKET);
        let listener = UnixListener::bind(&path).unwrap();
        let seen = Arc::new(GateSeen::default());
        let state = seen.clone();
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let state = state.clone();
                tokio::spawn(async move {
                    let (read, mut write) = stream.into_split();
                    let mut reader = BufReader::new(read);
                    let mut line = String::new();
                    if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let request: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
                    let text = request["text"].as_str().unwrap().to_owned();
                    state.lines.lock().unwrap().push(line.trim_end().to_owned());
                    state.started.lock().unwrap().push(text.clone());
                    let n = state.now.fetch_add(1, Ordering::SeqCst) + 1;
                    state.max.fetch_max(n, Ordering::SeqCst);
                    let reply: Option<Vec<u8>> = match text.as_str() {
                        "length" => {
                            let mut l = serde_json::to_vec(&json!({
                                "kind": "answered", "run": "run-1", "turn": "turn-2",
                                "text": "cut", "finish": "length"
                            }))
                            .unwrap();
                            l.push(b'\n');
                            Some(l)
                        }
                        "stopped" => {
                            let mut l = serde_json::to_vec(&json!({
                                "kind": "stopped",
                                "reason": "the working structure holds a hole"
                            }))
                            .unwrap();
                            l.push(b'\n');
                            Some(l)
                        }
                        "malformed" => Some(b"not json\n".to_vec()),
                        "nonutf8" => Some(b"\xff\xfe{}\n".to_vec()),
                        "cut" => Some(
                            br#"{"kind":"answered","run":"run-1","turn":"turn-1","text":"cut"}"#
                                .to_vec(),
                        ),
                        "hangup" => None,
                        "toolong" => Some(vec![b'x'; CLOSE_BOUND + 16]),
                        "big" => Some(close_line(&"y".repeat(900 * 1024))),
                        t if t.starts_with("wait:") => {
                            let permit = state.answers.acquire().await.unwrap();
                            permit.forget();
                            Some(close_line(t))
                        }
                        t if t.starts_with("hold:") => {
                            let ms: u64 = t.split(':').nth(1).unwrap().parse().unwrap();
                            let mut probe = [0u8; 1];
                            tokio::select! {
                                _ = tokio::time::sleep(Duration::from_millis(ms)) => Some(close_line(t)),
                                _ = reader.read(&mut probe) => {
                                    state.abandoned.fetch_add(1, Ordering::SeqCst);
                                    None
                                }
                            }
                        }
                        other => Some(close_line(other)),
                    };
                    if let Some(bytes) = reply {
                        let _ = write.write_all(&bytes).await;
                    }
                    state.now.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Self {
            _dir: dir,
            path,
            seen,
            task,
        }
    }

    pub fn now(&self) -> usize {
        self.seen.now.load(Ordering::SeqCst)
    }
}

/// gate-con run in-process.
pub struct Running {
    pub stop: watch::Sender<bool>,
    pub status: watch::Receiver<LinkStatus>,
    pub task: JoinHandle<anyhow::Result<()>>,
}

impl Running {
    pub fn start(cfg: GateConConfig, source: Option<Source>, backoff: Backoff) -> Self {
        let (stop, shutdown) = watch::channel(false);
        let (status_tx, status) = watch::channel(LinkStatus::default());
        let task =
            tokio::spawn(
                async move { gate_con::run(cfg, source, backoff, shutdown, &status_tx).await },
            );
        Self { stop, status, task }
    }

    /// From the config at its path, re-read at a capped retry. A test's files
    /// are its own account's, so both reads are under `Trust::invoking`.
    pub fn from_file(path: &Path, backoff: Backoff) -> Self {
        Self::start(
            GateConConfig::load_by(path, &Trust::invoking()).unwrap(),
            Some(Source {
                path: path.to_owned(),
                trust: Trust::invoking(),
            }),
            backoff,
        )
    }

    pub async fn wait(&mut self, what: &str, cond: impl Fn(&LinkStatus) -> bool) -> LinkStatus {
        let reached = tokio::time::timeout(SOON, self.status.wait_for(|s| cond(s)))
            .await
            .ok()
            .and_then(|r| r.ok().map(|s| s.clone()));
        match reached {
            Some(s) => s,
            None => panic!("gate-con never reached {what}: {:?}", self.status()),
        }
    }

    pub fn status(&self) -> LinkStatus {
        self.status.borrow().clone()
    }

    pub async fn stop(self) {
        let _ = self.stop.send(true);
        tokio::time::timeout(SOON * 2, self.task)
            .await
            .expect("gate-con stops on shutdown")
            .unwrap()
            .unwrap();
    }
}

/// **The key `link` carries, laid in `dir` as a connector's key file is
/// laid** (the brief of 2026-11-27, child 6): a file of its own at 0640,
/// the test's own uid and group standing for root and the connector's
/// group (`Trust::connector` in a test build), under a name of its own.
/// Answers its path, the config's `key_file`.
pub fn key_file_in(dir: &Path, link: &LinkConfig) -> String {
    let path = dir.join(format!(
        "{}-{}-{}.key",
        link.agent,
        link.plane.as_str(),
        uuid::Uuid::new_v4().simple()
    ));
    write_mode(&path, &link.key, 0o640);
    path.display().to_string()
}

pub fn write_mode(path: &Path, content: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, content).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
