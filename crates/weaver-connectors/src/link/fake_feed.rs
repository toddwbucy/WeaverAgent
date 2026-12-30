//! **The recorded exchanges of the trace's feed, and their replay** (Spec
//! 7.11). WeaverAgent's contract test recorded the weaver-admin service's
//! exchanges at version 11 as fixtures, one file per row, which this
//! repository carries under `tests/fixtures/trace-feed/` with the `SOURCE`
//! that names their commit, folder and transform. This module reads them by
//! the recorder's own rule, each line regenerated from its segments and
//! proven against its length and sha256, and hands the fake service a trace
//! connection's recorded answer to send. No test reaches a service.

use crate::link::admin_service::sha256_hex;
use std::path::PathBuf;

/// **The stub SPU's pattern**, whose runs a fixture keeps by length.
const PATTERN: &[u8; 16] = b"0123456789abcdef";

/// The fixtures' folder.
pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/trace-feed")
}

/// One step of a recorded row.
#[derive(Debug, Clone)]
pub struct Step {
    pub conn: Option<String>,
    /// `send` (the row's), `recv` (the service's), `connect`, `shut`,
    /// `eof`, `close` or `note`.
    pub dir: String,
    /// A `send`'s or a `recv`'s bytes, its newline included where it had one.
    pub bytes: Vec<u8>,
}

/// One recorded row: its header and its steps, every line proven.
pub struct Recorded {
    pub header: serde_json::Value,
    pub steps: Vec<Step>,
}

/// **Read a fixture by name**, every line regenerated and proven.
pub fn load(name: &str) -> Recorded {
    let text = std::fs::read_to_string(folder().join(name))
        .unwrap_or_else(|e| panic!("reading the fixture {name}: {e}"));
    read(&text).unwrap_or_else(|e| panic!("the fixture {name}: {e}"))
}

/// **A fixture's text, read by the recorder's rule**: line 1 the header,
/// every other line one step; a `send` or `recv` kept as segments, each
/// `{"b64":...}` kept whole or `{"pattern":<length>,"phase":<0 to 15>}` a
/// run of [`PATTERN`], the whole proven against `len` and `sha256`.
pub fn read(text: &str) -> Result<Recorded, String> {
    use base64::Engine as _;
    let mut lines = text.lines();
    let header: serde_json::Value = serde_json::from_str(lines.next().ok_or("no header")?)
        .map_err(|e| format!("the header: {e}"))?;
    let mut steps = Vec::new();
    for (i, line) in lines.enumerate() {
        let step: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("step {}: {e}", i + 1))?;
        let dir = step["dir"]
            .as_str()
            .ok_or("a step names no dir")?
            .to_owned();
        let conn = step["conn"].as_str().map(str::to_owned);
        let mut bytes = Vec::new();
        if dir == "send" || dir == "recv" {
            for segment in step["segments"]
                .as_array()
                .ok_or("a line with no segments")?
            {
                let segment = segment.as_object().ok_or("a segment not an object")?;
                let keys: Vec<&str> = segment.keys().map(String::as_str).collect();
                match keys.as_slice() {
                    ["b64"] => bytes.extend(
                        base64::engine::general_purpose::STANDARD
                            .decode(segment["b64"].as_str().ok_or("b64 not text")?)
                            .map_err(|e| format!("step {}: {e}", i + 1))?,
                    ),
                    ["pattern", "phase"] => {
                        let length = segment["pattern"].as_u64().ok_or("a pattern's length")?;
                        let phase = segment["phase"].as_u64().ok_or("a pattern's phase")?;
                        bytes.extend((0..length).map(|j| PATTERN[((phase + j) % 16) as usize]));
                    }
                    other => return Err(format!("a segment of members {other:?}")),
                }
            }
            if Some(bytes.len() as u64) != step["len"].as_u64() {
                return Err(format!("step {}: the bytes are not its len", i + 1));
            }
            let digest = sha256_hex(&bytes);
            if Some(digest.as_str()) != step["sha256"].as_str() {
                return Err(format!("step {}: the bytes are not its sha256", i + 1));
            }
        }
        steps.push(Step { conn, dir, bytes });
    }
    Ok(Recorded { header, steps })
}

impl Recorded {
    /// The connection whose opening asked `purpose` at `version`, in order.
    pub fn conns(&self, purpose: &str) -> Vec<String> {
        let mut found = Vec::new();
        for step in &self.steps {
            if step.dir != "send" {
                continue;
            }
            let Ok(opening) = serde_json::from_slice::<serde_json::Value>(&step.bytes) else {
                continue;
            };
            if opening["weaver_admin"]["purpose"] == purpose
                && let Some(conn) = &step.conn
                && !found.contains(conn)
            {
                found.push(conn.clone());
            }
        }
        found
    }

    /// **What the service sent on `conn`**, in order.
    pub fn received(&self, conn: &str) -> Vec<Vec<u8>> {
        self.steps
            .iter()
            .filter(|s| s.dir == "recv" && s.conn.as_deref() == Some(conn))
            .map(|s| s.bytes.clone())
            .collect()
    }

    /// **What the row sent on `conn`**, in order.
    pub fn sent(&self, conn: &str) -> Vec<Vec<u8>> {
        self.steps
            .iter()
            .filter(|s| s.dir == "send" && s.conn.as_deref() == Some(conn))
            .map(|s| s.bytes.clone())
            .collect()
    }

    /// **Whether the service closed `conn`**: the row read its end.
    pub fn service_closed(&self, conn: &str) -> bool {
        self.steps
            .iter()
            .any(|s| s.dir == "eof" && s.conn.as_deref() == Some(conn))
    }

    /// **A trace connection's recorded answer**, for the fake to serve.
    pub fn served(&self, conn: &str) -> Served {
        let mut received = self.received(conn).into_iter();
        Served {
            open: received.next().expect("the connection's open"),
            lines: received.collect(),
            closes: self.service_closed(conn),
        }
    }
}

/// **A trace connection as the service answered it**: its `open`, then
/// the lines it sent after `from`, and whether it closed after them.
#[derive(Debug, Clone)]
pub struct Served {
    pub open: Vec<u8>,
    pub lines: Vec<Vec<u8>>,
    pub closes: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every fixture is the one SOURCE names**: its bytes' sha256 is the
    /// row's derived digest, every row names a file present, and every file
    /// present has its row. The original's digest beside it is the record
    /// of the transform, which SOURCE states in one sentence.
    #[test]
    fn every_fixture_is_the_one_source_names() {
        let source = std::fs::read_to_string(folder().join("SOURCE.txt")).unwrap();
        let (head, rows) = source
            .split_once("\n\n")
            .expect("SOURCE's rows follow a blank line");
        assert!(
            head.contains("f802e21eb32de43817d83a0231843f6483cc0f96"),
            "{head}"
        );
        assert!(head.contains("tools/trace-catcher/fixtures"), "{head}");
        let mut named = Vec::new();
        for row in rows.lines() {
            let parts: Vec<&str> = row.split("  ").collect();
            let [derived, original, name] = parts.as_slice() else {
                panic!("a row of SOURCE is not three members: {row}");
            };
            assert_eq!(original.len(), 64, "{row}");
            let bytes = std::fs::read(folder().join(name)).unwrap();
            assert_eq!(sha256_hex(&bytes), *derived, "{name}");
            named.push((*name).to_owned());
        }
        let mut present: Vec<String> = std::fs::read_dir(folder())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.ends_with(".ndjson"))
            .collect();
        present.sort();
        named.sort();
        assert_eq!(present, named);
        assert_eq!(named.len(), 34);
    }

    /// **Every fixture reads by the recorder's rule**, each line regenerated
    /// and proven, its header naming no machine.
    #[test]
    fn every_fixture_regenerates_what_it_names() {
        let mut names: Vec<String> = std::fs::read_dir(folder())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.ends_with(".ndjson"))
            .collect();
        names.sort();
        for name in names {
            let recorded = load(&name);
            assert!(recorded.header.get("kernel").is_none(), "{name}");
            assert!(!recorded.steps.is_empty(), "{name}");
        }
    }

    /// **A pattern run regenerates from its phase**, and a line whose
    /// digest is not its bytes' is refused.
    #[test]
    fn a_pattern_regenerates_and_a_wrong_digest_is_refused() {
        let bytes: Vec<u8> = (0..20u64)
            .map(|j| PATTERN[((3 + j) % 16) as usize])
            .collect();
        let digest = sha256_hex(&bytes);
        let text = format!(
            "{{\"row\":\"X\"}}\n{{\"t_ms\":0,\"conn\":\"c1\",\"dir\":\"recv\",\"len\":20,\"sha256\":\"{digest}\",\"segments\":[{{\"pattern\":20,\"phase\":3}}]}}\n"
        );
        let recorded = read(&text).unwrap();
        assert_eq!(recorded.steps[0].bytes, bytes);
        assert!(read(&text.replace(&digest, &"0".repeat(64))).is_err());
    }
}
