//! **The contract's transcript**: the lines the weaver-admin service and its
//! client say, as WeaverAgent recorded them, read whole, and a server that
//! answers from it.

use super::admin_service;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

/// The transcript, as carried.
pub const TRANSCRIPT: &[u8] = include_bytes!("../../tests/fixtures/service-transcript.ndjson");

/// The instance the transcript's service names.
pub const INSTANCE: &str = "0123456789abcdef";

/// One line of the transcript.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    pub case: String,
    pub from: String,
    pub line: String,
}

pub fn said() -> Vec<Said> {
    TRANSCRIPT
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_slice(l).expect("a transcript line parses"))
        .collect()
}

/// **The wire file the transcript's loop asks carry**:
/// WeaverAgent's own example, 41 bytes of the digest their lines name.
pub const WIRES: &[u8] = b"{\"grants\":{}}\nRECALL_TURNS = 4\n# the end\n";

/// **A server that answers from the transcript alone**: each line a
/// connection sends is found among the transcript's connector lines and is
/// answered by the service lines that follow it there; a `loop` header is
/// followed by the bytes of the example of its digest, which the transcript
/// does not keep. A line naming
/// `length` has exactly that many bytes read after it, which must be of the
/// digest it names. A line the transcript does not hold, or bytes short or
/// of another digest, is recorded and the connection closed.
pub fn replay_server() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    Arc<Mutex<Vec<String>>>,
) {
    let mut table: Vec<(String, Vec<String>)> = Vec::new();
    let said = said();
    for (at, s) in said.iter().enumerate() {
        if s.from != "connector" {
            continue;
        }
        let answers = said[at + 1..]
            .iter()
            .take_while(|n| n.from == "service")
            .map(|n| n.line.clone())
            .collect();
        table.push((s.line.clone(), answers));
    }
    let dir = crate::test_dir::socket_dir().unwrap();
    let socket = dir.path().join(crate::test_dir::SOCKET);
    let listener = UnixListener::bind(&socket).unwrap();
    let strays = Arc::new(Mutex::new(Vec::new()));
    let unheard = strays.clone();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let table = table.clone();
            let strays = unheard.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stream);
                // **A line asked twice of one connection** is answered in
                // the transcript's order: the search starts past the last
                // line found, and from the first where none follows.
                let mut past = 0;
                loop {
                    let Ok(Some(line)) = admin_service::read_line(&mut reader, 4096).await else {
                        return;
                    };
                    let mut line = String::from_utf8(line).unwrap();
                    if line.ends_with('\n') {
                        line.pop();
                    }
                    // **A framed ask's bytes** (section 8.9): read to the
                    // count its line names and checked against its digest.
                    let framed = serde_json::from_str::<serde_json::Value>(&line)
                        .ok()
                        .and_then(|v| v.as_object().and_then(|o| o.values().next().cloned()))
                        .filter(|body| body.get("length").is_some());
                    if let Some(body) = framed {
                        let length = body["length"].as_u64().unwrap_or(0) as usize;
                        let mut bytes = vec![0u8; length];
                        let read = reader.read_exact(&mut bytes).await;
                        if read.is_err()
                            || body["sha256"].as_str() != Some(&admin_service::sha256_hex(&bytes))
                        {
                            strays.lock().unwrap().push(format!("{line}: its bytes"));
                            return;
                        }
                    }
                    let at = |from: usize| {
                        table[from..]
                            .iter()
                            .position(|(l, _)| *l == line)
                            .map(|i| from + i)
                    };
                    let found = at(past).or_else(|| at(0));
                    let Some(found) = found else {
                        strays.lock().unwrap().push(line);
                        return;
                    };
                    past = found + 1;
                    let answers = &table[found].1;
                    for answer in answers {
                        let stream = reader.get_mut();
                        let _ = stream.write_all(format!("{answer}\n").as_bytes()).await;
                        // **A read's frame follows its header** (section
                        // 8.9): the transcript keeps the header alone, so
                        // the example whose digest it names is sent after.
                        let named = serde_json::from_str::<serde_json::Value>(answer)
                            .ok()
                            .and_then(|v| v["loop"]["sha256"].as_str().map(str::to_owned));
                        if let Some(sha256) = named
                            && let Some(frame) = [WIRES]
                                .into_iter()
                                .find(|f| admin_service::sha256_hex(f) == sha256)
                        {
                            let _ = stream.write_all(frame).await;
                        }
                    }
                }
            });
        }
    });
    (dir, socket, strays)
}
