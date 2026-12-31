//! **The trace's feed, admin-con's client of it** (Spec 7.11;
//! `weaver-admin-operator-contract` section 8.5 at version 11). admin-con
//! opens a `trace` connection on the service's socket at version 11, the
//! service answers `open` naming its instance, admin-con sends `from`, and
//! the service sends the agent's feed: numbered, chained lines, a `gone`
//! where the number asked is below the oldest it holds, and an `idle` while
//! nothing is sent for 5 seconds. admin-con reports `taken` for lines the
//! server has stored.
//!
//! **The bytes are the record** (contract section 8.5.1): a line is handed
//! on as the bytes the service sent, without its newline, never parsed and
//! written again. Its `n` and `prev` are read for the catch's checks alone.
//!
//! **The shapes are re-declared here, never linked**: this crate links none
//! of the agent's crates.

use crate::link::admin_service::{self, ANSWER_WAIT, FEED_VERSION, Opened, Purpose, SIDE_VERSION};
use crate::link::frames::FEED_LINE_BOUND;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// **`from` goes within this of `open`** (contract section 8.5.3).
pub const FROM_WITHIN: Duration = Duration::from_secs(10);

/// The longest line read from the service, its newline included: a
/// worker's line past its bound is sent as `malformed` (contract section
/// 8.5.1), so no line the service sends passes [`FEED_LINE_BOUND`].
pub const READ_BOUND: usize = FEED_LINE_BOUND + 1;

/// **A line from the connector is at most this**, its newline included
/// (contract section 8.5.3).
pub const ASK_BOUND: usize = 4096;

/// A line the service sends that is none of the feed's: its own prefix.
const CONTROL_BOUND: usize = 4096;

/// What an opening came to.
pub enum Dial {
    /// The service answered `open` at version 11: the feed follows `from`.
    Open(Box<Feed>),
    /// **The service refused the opening** with one of its words (contract
    /// section 8.2): the door is closed.
    Shut { word: String, why: String },
    /// No service answered, or it said nothing usable: the door is closed.
    Closed(String),
}

/// **Open a trace connection naming `agent` at version 11.**
pub async fn dial(socket: &Path, agent: &str) -> Dial {
    dial_for(socket, agent, Purpose::Trace, FEED_VERSION).await
}

/// **Open a side connection** (contract section 8.5.6), at version 15: the
/// feed of the agent's forks, and the same client from there on.
pub async fn dial_side(socket: &Path, agent: &str) -> Dial {
    dial_for(socket, agent, Purpose::SideTrace, SIDE_VERSION).await
}

async fn dial_for(socket: &Path, agent: &str, purpose: Purpose, version: u64) -> Dial {
    match admin_service::open(socket, purpose, agent, version, ANSWER_WAIT).await {
        Ok(Opened::Open(connection)) => {
            let instance = connection.instance.clone();
            let beside = connection.beside.clone();
            Dial::Open(Box::new(Feed {
                reader: connection.into_inner(),
                instance,
                beside,
                highest: None,
                line: Vec::new(),
            }))
        }
        Ok(Opened::Refused(refusal)) => Dial::Shut {
            why: format!(
                "the weaver-admin service refused the trace opening: {}: {}",
                refusal.word, refusal.detail
            ),
            word: refusal.word,
        },
        Err(e) => Dial::Closed(format!("opening the trace on the service's socket: {e}")),
    }
}

#[derive(Serialize)]
struct Numbered {
    n: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Ask {
    From(Numbered),
    Taken(Numbered),
}

/// A feed line's two leading members, read from its bytes.
#[derive(Deserialize)]
struct Head {
    n: u64,
    prev: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Control {
    Idle { next: u64 },
    Gone { oldest: u64 },
    Refused(admin_service::Refused),
}

/// One thing the feed carried.
#[derive(Debug)]
pub enum Got {
    /// **A line of the feed**: its number, its `prev`, and its bytes as
    /// sent, without the newline.
    Line {
        n: u64,
        prev: String,
        bytes: Vec<u8>,
    },
    /// The service's `idle`: the number its next line will take.
    Idle { next: u64 },
    /// The service's `gone`: the lines below `oldest` were taken already.
    Gone { oldest: u64 },
    /// The service refused a line admin-con sent, and closes.
    Refused { word: String, detail: String },
    /// The connection ended, or broke the wire's shape.
    Ended(String),
}

/// **A trace connection after `open`.**
pub struct Feed {
    reader: BufReader<tokio::net::UnixStream>,
    /// The service's instance, as `open` named it.
    pub instance: String,
    /// The agent's own feed's instance, on a side connection alone.
    pub beside: Option<String>,
    /// The highest line this connection carried, for `taken`'s rule.
    highest: Option<u64>,
    /// A line read so far, kept across a cancelled read.
    line: Vec<u8>,
}

impl Feed {
    /// The highest line this connection has carried.
    pub fn highest(&self) -> Option<u64> {
        self.highest
    }

    /// **Send `from`**, naming the first line wanted.
    pub async fn from(&mut self, n: u64) -> std::io::Result<()> {
        self.send(&Ask::From(Numbered { n })).await
    }

    /// **Send `taken`**: never above the highest line this connection
    /// carried, which the service refuses `ask_malformed` whatever an older
    /// connection was sent (contract section 8.5.3). Such a `taken` is not
    /// sent and is answered here instead, so a caller holds it for later.
    pub async fn taken(&mut self, n: u64) -> Result<(), Untaken> {
        match self.highest {
            Some(h) if n <= h => self
                .send(&Ask::Taken(Numbered { n }))
                .await
                .map_err(|e| Untaken::Failed(e.to_string())),
            _ => Err(Untaken::NotCarried),
        }
    }

    async fn send(&mut self, ask: &Ask) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(ask).expect("an ask serializes");
        line.push(b'\n');
        debug_assert!(line.len() <= ASK_BOUND);
        let stream = self.reader.get_mut();
        // **Bounded**: a service that stops reading must not hold up the
        // drain or a stop. A write cut short ends the connection, as a failed
        // one does.
        let written = async {
            stream.write_all(&line).await?;
            stream.flush().await
        };
        match tokio::time::timeout(ANSWER_WAIT, written).await {
            Ok(written) => written,
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("the service took no line within {ANSWER_WAIT:?}"),
            )),
        }
    }

    /// **The next thing the feed carries.** Cancel-safe: the only await is
    /// the buffer's fill, and a chunk is taken and consumed with no await
    /// between, so a read dropped inside a `select!` leaves a partial line
    /// in place for the next call.
    pub async fn next(&mut self) -> Got {
        let bytes = loop {
            let chunk = match self.reader.fill_buf().await {
                Ok(chunk) => chunk,
                Err(e) => return Got::Ended(format!("reading the feed: {e}")),
            };
            if chunk.is_empty() {
                return Got::Ended(if self.line.is_empty() {
                    "the feed's connection ended".to_owned()
                } else {
                    format!(
                        "the feed's connection ended inside a line, {} bytes in",
                        self.line.len()
                    )
                });
            }
            let newline = chunk.iter().position(|&b| b == b'\n');
            let take = newline.map_or(chunk.len(), |i| i + 1);
            if self.line.len() + take > READ_BOUND {
                return Got::Ended(format!("a feed line passed its {READ_BOUND} byte bound"));
            }
            self.line.extend_from_slice(&chunk[..take]);
            self.reader.consume(take);
            if newline.is_some() {
                let mut line = std::mem::take(&mut self.line);
                line.pop();
                break line;
            }
        };
        if bytes.starts_with(b"{\"n\":") {
            return match serde_json::from_slice::<Head>(&bytes) {
                Ok(Head { n, prev }) => {
                    self.highest = Some(self.highest.map_or(n, |h| h.max(n)));
                    Got::Line { n, prev, bytes }
                }
                Err(e) => Got::Ended(format!("a feed line does not parse: {e}")),
            };
        }
        if bytes.len() > CONTROL_BOUND {
            return Got::Ended("a line of the service's own passed its bound".to_owned());
        }
        match serde_json::from_slice::<Control>(&bytes) {
            Ok(Control::Idle { next }) => Got::Idle { next },
            Ok(Control::Gone { oldest }) => Got::Gone { oldest },
            Ok(Control::Refused(r)) => Got::Refused {
                word: r.word,
                detail: r.detail,
            },
            Err(e) => Got::Ended(format!("a line of the service's own does not parse: {e}")),
        }
    }
}

/// Why a `taken` was not sent.
#[derive(Debug, PartialEq, Eq)]
pub enum Untaken {
    /// The connection has carried no line at or past it yet.
    NotCarried,
    /// The write failed: the connection is gone.
    Failed(String),
}
