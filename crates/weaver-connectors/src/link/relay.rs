//! The trace relay's client (Spec 7.2): admin-con's reader of the agent's
//! record below the operator contract's version 11 (from it, the feed's,
//! `link::feed`), through the door the agent's start step opens, per
//! `weaver-types-Spec` section 3.1, reached through the weaver-admin
//! service's socket (`weaver-admin-operator-contract` section 8.5). admin-con
//! reads no file and dials no relay itself: it opens a `trace` connection on
//! the service's socket, and after the service's `open` the connection is
//! the relay's wire. It sends one `TraceRequest` line naming a position, and
//! reads a `TraceHeader` line naming the file's identity and, from a
//! current relay, its length, then the trace's own lines byte for byte, a
//! heartbeat while the relay is idle, and `truncated` before the stream
//! ends where the file shrank below it.
//!
//! **The shapes are re-declared here, never linked**: this crate links none
//! of the agent's crates, so the request and the stream's own lines are
//! this module's types, built to the wire the section names.
//!
//! **A position is the relay's**: the file's identity as the header names
//! it, a byte offset on a record boundary, and the sha256 hex of the whole
//! record ending there, from the start of its line through its newline,
//! empty at offset zero. A record of any length is hashed whole, in pieces,
//! so a position after a record past `RECORD_BOUND` is still one the relay
//! verifies.
//!
//! **A close before the header has three causes** (section 8.5): the
//! relay's refusal of the position, a relay that died after the dial, or a
//! request that reached the relay after its window. This module reads it as
//! `Dial::Refused`; admin-con confirms it once (`admin_con::dial_relay`).
//!
//! **admin-con does not check the relay's peer**: the service admits
//! admin-con on its socket and dials the relay itself, per the contract's
//! section 8, which names no identity for the reader to check.

use crate::link::admin_service::{self, ANSWER_WAIT, Opened, Purpose};
use crate::link::frames::{LINE_BOUND, Position};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// A record longer than this is not relayed: its event, re-encoded inside a
/// frame, could pass the link's line bound. It is read through, hashed whole
/// for the position after it, and marked instead.
pub const RECORD_BOUND: usize = LINE_BOUND / 2;

/// The request's bound, newline included, per the wire.
pub const REQUEST_BOUND: usize = 4096;

/// How long a dial waits for the header. The relay verifies a position in
/// bounded steps before it sends a byte, so a resume after a long record
/// takes several of its ticks; a relay that says nothing for this long is
/// taken as a closed door and redialed on the backoff.
pub const HEADER_BOUND: Duration = Duration::from_secs(30);

/// A stream line's own prefix: one JSON object whose one member is
/// `trace_stream`, which no trace event carries.
const CONTROL_PREFIX: &[u8] = b"{\"trace_stream\":";

/// A line longer than this is never one of the stream's own lines.
const CONTROL_BOUND: usize = 4096;

#[derive(Serialize)]
struct TraceRequest<'a> {
    offset: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_digest: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraceLine {
    trace_stream: TraceControl,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum TraceControl {
    Header(TraceHeader),
    Heartbeat { wall_ms: u64 },
    Truncated { size: u64 },
}

#[derive(Deserialize)]
struct TraceHeader {
    device: u64,
    inode: u64,
    /// **The end of the last record complete at the relay's size read for
    /// this request**, read once the position verified: a record boundary,
    /// and a lower bound, since a record completed after the size read is
    /// relayed past it. Optional because an older relay names none.
    #[serde(default)]
    length: Option<u64>,
    #[serde(default)]
    birth_ns: Option<i128>,
}

/// **The file's identity, as the header names it**: device, inode and birth
/// time, the birth time `-` where the filesystem reports none, never a zero
/// that would let a reused device and inode read as the same file.
fn identity(header: &TraceHeader) -> String {
    let birth = header
        .birth_ns
        .map_or_else(|| "-".to_owned(), |b| b.to_string());
    format!("{}:{}:{birth}", header.device, header.inode)
}

/// The sha256 hex of a record, its newline included.
pub fn digest(record: &[u8]) -> String {
    format!("{:x}", Sha256::digest(record))
}

/// Offset zero in a file of the given identity, which carries no digest.
pub fn zero(identity: &str) -> Position {
    Position {
        generation: identity.to_owned(),
        offset: 0,
        digest: String::new(),
    }
}

/// What a dial came to.
pub enum Dial {
    /// The relay admitted the request and named its file.
    Open(Box<Stream>),
    /// The relay closed before a header: it refused the position, which no
    /// longer names the record the reader read there.
    Refused,
    /// No relay stands at the socket, or it said nothing usable: the door
    /// is closed.
    Closed(String),
    /// **The service refused the trace opening** with one of its words
    /// (`weaver-admin-operator-contract` section 8.2): the door is closed,
    /// as by a failed dial, and never a refusal of the position.
    Shut { word: String, why: String },
}

/// **The trace request goes within this of reading `open`**
/// (`weaver-admin-operator-contract` sections 8.5 and 8.7).
pub const REQUEST_WITHIN: Duration = Duration::from_secs(1);

/// **Open a `trace` connection on the weaver-admin service's socket and
/// request the stream from `from`** (`weaver-admin-operator-contract`
/// section 8.5): the opening names the agent, the service answers `open`
/// or one refusal, and after `open` the connection is the relay's wire, one
/// request line sent within `REQUEST_WITHIN`, then the header within
/// `HEADER_BOUND`. The offset is sent with the position's digest, and
/// offset zero with none, as the relay requires.
pub async fn dial(socket: &Path, agent: &str, from: &Position) -> Dial {
    // **At version 1**, which every service speaks: version 2 leaves the
    // trace's purpose as it was (Spec 7.4).
    let opened = admin_service::open(
        socket,
        Purpose::Trace,
        agent,
        admin_service::FIRST_VERSION,
        ANSWER_WAIT,
    )
    .await;
    let mut stream = match opened {
        Ok(Opened::Open(connection)) => connection.into_inner(),
        Ok(Opened::Refused(refusal)) => {
            return Dial::Shut {
                why: format!(
                    "the weaver-admin service refused the trace opening: {}: {}",
                    refusal.word, refusal.detail
                ),
                word: refusal.word,
            };
        }
        Err(e) => return Dial::Closed(format!("opening the trace on the service's socket: {e}")),
    };
    let request = TraceRequest {
        offset: from.offset,
        prior_digest: (from.offset > 0).then_some(from.digest.as_str()),
    };
    let mut line = serde_json::to_vec(&request).expect("a request serializes");
    line.push(b'\n');
    if line.len() > REQUEST_BOUND {
        return Dial::Closed(format!(
            "a request of {} bytes, past the relay's {REQUEST_BOUND} byte bound",
            line.len()
        ));
    }
    match tokio::time::timeout(REQUEST_WITHIN, stream.get_mut().write_all(&line)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Dial::Closed(format!("sending the trace request: {e}")),
        Err(_) => {
            return Dial::Closed(format!(
                "the trace request was not sent within {REQUEST_WITHIN:?} of the service's open"
            ));
        }
    }
    let mut stream = Stream {
        reader: stream,
        identity: String::new(),
        length: None,
        line: Vec::new(),
        over: None,
    };
    match tokio::time::timeout(HEADER_BOUND, stream.line()).await {
        Err(_) => Dial::Closed(format!(
            "the trace relay sent no header within {HEADER_BOUND:?}"
        )),
        // **Only a clean end with no byte received is a refusal**: the
        // relay refuses by closing before a header. A partial header or a
        // read error is a broken door, not a verdict on the position.
        Ok(Raw::Ended { clean: true, .. }) => Dial::Refused,
        Ok(Raw::Ended { why, .. }) => Dial::Closed(why),
        Ok(Raw::Control(TraceControl::Header(header))) => {
            stream.identity = identity(&header);
            stream.length = header.length;
            Dial::Open(Box::new(stream))
        }
        Ok(_) => Dial::Closed("the trace relay's first line was not a header".to_owned()),
    }
}

/// One thing the stream carried after its header.
#[derive(Debug)]
pub enum Read {
    /// A whole record, its newline included, with its digest.
    Record { line: Vec<u8>, digest: String },
    /// A record past `RECORD_BOUND`, read through and hashed whole.
    Oversized { len: u64, digest: String },
    /// The relay is idle: everything the file held at `wall_ms` was sent.
    Heartbeat { wall_ms: u64 },
    /// The file shrank below the stream's position; the stream ends.
    Truncated { size: u64 },
    /// The stream ended, or broke the wire's shape.
    Ended(String),
}

enum Raw {
    Record(Vec<u8>),
    Oversized {
        len: u64,
        digest: String,
    },
    Control(TraceControl),
    /// The stream ended: `clean` where it closed with no byte pending and
    /// no read error.
    Ended {
        why: String,
        clean: bool,
    },
}

/// The relay's stream, after its header.
pub struct Stream {
    reader: BufReader<tokio::net::UnixStream>,
    /// The file's identity, from the header.
    pub identity: String,
    /// The header's length, where the relay names one: everything the file
    /// held, in whole records, when the relay read its size for this
    /// request (`weaver-types-Spec` section 3.1).
    pub length: Option<u64>,
    /// The record read so far, while it is within `RECORD_BOUND`.
    line: Vec<u8>,
    /// A record past the bound, being hashed through: its hash and length.
    over: Option<(Sha256, u64)>,
}

impl Stream {
    /// The next thing the stream carries. **Cancel-safe**, as the link's
    /// reader is: the only await is the buffer's fill, and a chunk is taken
    /// and consumed with no await between, so a read dropped inside a
    /// `select!` leaves a partial record in place for the next call.
    pub async fn next(&mut self) -> Read {
        match self.line().await {
            Raw::Record(line) => Read::Record {
                digest: digest(&line),
                line,
            },
            Raw::Oversized { len, digest } => Read::Oversized { len, digest },
            Raw::Control(TraceControl::Heartbeat { wall_ms }) => Read::Heartbeat { wall_ms },
            Raw::Control(TraceControl::Truncated { size }) => Read::Truncated { size },
            Raw::Control(TraceControl::Header(_)) => {
                Read::Ended("the trace relay sent a second header".to_owned())
            }
            Raw::Ended { why, .. } => Read::Ended(why),
        }
    }

    async fn line(&mut self) -> Raw {
        loop {
            let chunk = match self.reader.fill_buf().await {
                Ok(chunk) => chunk,
                Err(e) => {
                    return Raw::Ended {
                        why: format!("reading the trace relay: {e}"),
                        clean: false,
                    };
                }
            };
            if chunk.is_empty() {
                let partial = self.line.len() as u64 + self.over.as_ref().map_or(0, |o| o.1);
                return Raw::Ended {
                    why: if partial > 0 {
                        format!("the trace relay's stream ended inside a line, {partial} bytes in")
                    } else {
                        "the trace relay's stream ended".to_owned()
                    },
                    clean: partial == 0,
                };
            }
            let newline = chunk.iter().position(|&b| b == b'\n');
            let take = newline.map_or(chunk.len(), |i| i + 1);
            if let Some((hasher, len)) = &mut self.over {
                hasher.update(&chunk[..take]);
                *len += take as u64;
            } else {
                self.line.extend_from_slice(&chunk[..take]);
                if self.line.len() > RECORD_BOUND {
                    let mut hasher = Sha256::new();
                    hasher.update(&self.line);
                    self.over = Some((hasher, self.line.len() as u64));
                    self.line = Vec::new();
                }
            }
            self.reader.consume(take);
            if newline.is_none() {
                continue;
            }
            if let Some((hasher, len)) = self.over.take() {
                return Raw::Oversized {
                    len,
                    digest: format!("{:x}", hasher.finalize()),
                };
            }
            let line = std::mem::take(&mut self.line);
            if line.len() <= CONTROL_BOUND
                && line.starts_with(CONTROL_PREFIX)
                && let Ok(TraceLine { trace_stream }) = serde_json::from_slice(&line)
            {
                return Raw::Control(trace_stream);
            }
            return Raw::Record(line);
        }
    }
}
