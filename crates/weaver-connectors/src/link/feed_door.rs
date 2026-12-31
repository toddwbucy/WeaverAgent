//! conforms: web-admin-con-sends-taken-only-for-what-the-server-stored
//! conforms: web-admin-con-holds-taken-until-the-connection-carries-it
//! conforms: web-admin-con-drains-the-feed-to-its-idle-before-a-verb
//!
//! **admin-con's trace door at version 11** (Spec 7.11): the feed's one
//! trace connection, opened only once the server has named the instance and
//! the next number, its lines relayed whole in parts, `taken` sent only for
//! what the server stored, and the drain before a verb waiting for the
//! service's `idle`.
//!
//! admin-con holds one trace connection at a time: a reopening follows the
//! end of the one before, so an overlap the contract allows (section 8.5.3)
//! is the service's alone, with a connection admin-con has already let go.
//! Every frame still names the connection it came by, as section 7.11 has
//! it, and `taken` goes on the connection standing.

use crate::link::client::Backoff;
use crate::link::feed::{self, Dial, Feed, Got, Untaken};
use crate::link::frames::{FEED_PART_BYTES, FromClient, WireBytes};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// **What the drain before a verb asks of the feed** (Spec 7.11). The door
/// is the one source that runs. A test gives the drain another, to hold its
/// bound against a read that is always ready, which no socket holds to.
pub(crate) trait FeedSource {
    fn is_open(&self) -> bool;
    fn settle_due(&self) -> bool;
    async fn settle(&mut self) -> Vec<FromClient>;
    /// Cancel-safe: the drain drops it at its bound.
    async fn read(&mut self) -> Vec<FromClient>;
    fn caught(&self) -> bool;
    fn drain_note(&self, bound: Duration) -> String;
}

impl FeedSource for FeedDoor {
    fn is_open(&self) -> bool {
        FeedDoor::is_open(self)
    }

    fn settle_due(&self) -> bool {
        FeedDoor::settle_due(self)
    }

    async fn settle(&mut self) -> Vec<FromClient> {
        FeedDoor::settle(self).await
    }

    async fn read(&mut self) -> Vec<FromClient> {
        FeedDoor::read(self).await
    }

    fn caught(&self) -> bool {
        FeedDoor::caught(self)
    }

    fn drain_note(&self, bound: Duration) -> String {
        FeedDoor::drain_note(self, bound)
    }
}

/// **One trace connection's state, and the server's word on the feed.**
pub(crate) struct FeedDoor {
    path: PathBuf,
    agent: String,
    backoff: Backoff,
    /// **The feed of the agent's forks** (contract section 8.5.6), in place
    /// of the agent's own. It reports no `door`: that word is the agent's
    /// own trace's.
    side: bool,
    /// The connection standing, if any.
    conn: Option<Feed>,
    /// This door's newest trace connection's number, in its frames.
    count: u64,
    /// Trace connections opened on this link connection, both doors' in one
    /// count, so a number names one connection.
    opened: Arc<AtomicU64>,
    /// **The server's `feed_next`**, taken by the next opening and then
    /// asked again: each opening takes its `from` from the server's word.
    named: Option<(Option<String>, u64)>,
    /// A `feed_ask` is out, or the plane's own `feed_next` is still owed.
    asked: bool,
    /// **The highest line the server stored**, of its instance, sent as
    /// `taken` once the connection of that instance has carried it. Kept
    /// between connections where it names the last instance carried.
    stored: Option<(String, u64)>,
    /// The instance the last trace connection carried, kept after it ends.
    last_instance: Option<String>,
    /// The highest `taken` sent on the connection standing.
    taken: u64,
    /// **The highest `taken` sent of an instance**, kept across its
    /// connections: a line it names is freed, so an opening asks no `from`
    /// at or below it on the stored line's account.
    freed: Option<(String, u64)>,
    /// **The server's `feed_from`**, sent on the connection of its instance.
    again: Option<(String, u64)>,
    /// **A `from` sent again, its answer not yet read**: the highest line
    /// its answer may start at. The service goes on from the number named
    /// at once, those it holds first, or a `gone` (contract section
    /// 8.5.3), so its answer starts with a line at or below the highest
    /// read when the `from` went, or a `gone`. An `idle` read before that
    /// was written before the `from` and says nothing of it: it is not
    /// relayed, so the server never lets a skip stand on it.
    answering: Option<u64>,
    /// The next line the feed will send on this connection, by what it
    /// carried: the `from` sent, a `gone`'s `oldest`, a line's number and one.
    expect: u64,
    /// **The last thing the feed carried was an `idle` naming [`expect`]**:
    /// every line the service holds has been relayed, so a drain is done.
    caught: bool,
    /// The door was reported open to the server, and its close is owed.
    reported: bool,
    failures: u32,
    pub(crate) next_try: tokio::time::Instant,
}

impl FeedDoor {
    /// A closed door, waiting for the plane's own `feed_next`.
    pub(crate) fn new(path: PathBuf, agent: &str, backoff: Backoff) -> Self {
        Self {
            path,
            agent: agent.to_owned(),
            backoff,
            side: false,
            conn: None,
            count: 0,
            opened: Arc::new(AtomicU64::new(0)),
            named: None,
            asked: true,
            stored: None,
            last_instance: None,
            taken: 0,
            freed: None,
            answering: None,
            again: None,
            expect: 1,
            caught: false,
            reported: false,
            failures: 0,
            next_try: tokio::time::Instant::now(),
        }
    }

    /// The door of the agent's forks beside this one, with one count of
    /// connections between them. It opens nothing until the server has sent
    /// the `feed_next` that names it, which a server without side feeds
    /// never does.
    pub(crate) fn beside(&self) -> Self {
        Self {
            side: true,
            opened: Arc::clone(&self.opened),
            ..Self::new(self.path.clone(), &self.agent, self.backoff)
        }
    }

    /// Whether the instance is this door's: the one its connection carries,
    /// or the last it carried.
    fn carries(&self, instance: &str) -> bool {
        self.last_instance.as_deref() == Some(instance)
    }

    /// Whether a trace connection stands.
    pub(crate) fn is_open(&self) -> bool {
        self.conn.is_some()
    }

    /// **The server's `feed_next`.**
    pub(crate) fn name(&mut self, instance: Option<String>, next: u64) {
        self.named = Some((instance, next));
        self.asked = false;
    }

    /// **A `feed_ask` is owed**: no connection stands, no number is named,
    /// and none is asked.
    pub(crate) fn ask_due(&self) -> bool {
        self.conn.is_none() && self.named.is_none() && !self.asked
    }

    /// The `feed_ask`, marking it sent.
    pub(crate) fn ask(&mut self) -> FromClient {
        self.asked = true;
        FromClient::FeedAsk { side: self.side }
    }

    /// **An opening is due** once the server has named the next number.
    pub(crate) fn opening_due(&self) -> bool {
        self.conn.is_none() && self.named.is_some()
    }

    /// **The server's `feed_stored`**: kept for the connection of its
    /// instance, or between connections for the last instance carried, so
    /// the next opening of that instance reports it. One of another
    /// instance is dropped, never sent, since numbers start at 1 for each
    /// instance.
    pub(crate) fn stored(&mut self, instance: String, n: u64) {
        let carried = match &self.conn {
            Some(conn) => conn.instance == instance,
            None => self.last_instance.as_deref() == Some(instance.as_str()),
        };
        match carried {
            true => {
                if self
                    .stored
                    .as_ref()
                    .is_none_or(|(held_of, held)| *held_of != instance || n > *held)
                {
                    self.stored = Some((instance, n));
                }
            }
            false => tracing::info!(
                "{}: the server stored line {n} of instance {instance}, which no trace connection carries now; dropped",
                self.agent
            ),
        }
    }

    /// **The server's `feed_from`**: sent on the connection of its instance
    /// alone, and dropped otherwise, since the next opening takes the
    /// server's number anyway.
    pub(crate) fn ask_again(&mut self, instance: String, n: u64) {
        match &self.conn {
            Some(conn) if conn.instance == instance => self.again = Some((instance, n)),
            _ => tracing::info!(
                "{}: the server asked again from line {n} of instance {instance}, which no trace connection carries now; dropped",
                self.agent
            ),
        }
    }

    /// **Open a trace connection** at the server's word, `from` sent at
    /// once: the number named where the instance is the one named, and 1
    /// where it is not. Answers the frames that report it, none where it
    /// did not open, the door then closed on the backoff.
    pub(crate) async fn open(&mut self) -> Vec<FromClient> {
        let Some((named, next)) = self.named.take() else {
            return Vec::new();
        };
        if self.path.as_os_str().is_empty() {
            return self.failed(crate::link::admin_con::NO_AGENT_LAID.to_owned());
        }
        let dialed = match self.side {
            true => feed::dial_side(&self.path, &self.agent).await,
            false => feed::dial(&self.path, &self.agent).await,
        };
        let mut conn = match dialed {
            Dial::Open(conn) => conn,
            Dial::Shut { why, .. } | Dial::Closed(why) => return self.failed(why),
        };
        // **A line stored and not yet taken is carried again** (Spec 7.11):
        // the service refuses a `taken` above the highest line sent on the
        // connection, so the opening's `from` is at most the highest line
        // the server stored of this instance, which then goes as `taken`
        // once it is read again.
        let from = if named.as_deref() == Some(conn.instance.as_str()) {
            match &self.stored {
                Some((of, n))
                    if *of == conn.instance
                        && self
                            .freed
                            .as_ref()
                            .is_none_or(|(freed_of, freed)| freed_of != of || n > freed) =>
                {
                    next.min(*n)
                }
                _ => next,
            }
        } else {
            1
        };
        if let Err(e) = conn.from(from).await {
            return self.failed(format!("sending from {from}: {e}"));
        }
        self.count = self.opened.fetch_add(1, Ordering::Relaxed) + 1;
        self.expect = from;
        self.caught = false;
        self.taken = 0;
        if self
            .stored
            .as_ref()
            .is_some_and(|(instance, _)| *instance != conn.instance)
        {
            self.stored = None;
        }
        self.again = None;
        self.answering = None;
        let instance = conn.instance.clone();
        let beside = conn.beside.clone();
        self.last_instance = Some(instance.clone());
        tracing::info!(
            "{}: the {} opened, instance {instance}, from line {from}",
            self.agent,
            self.what()
        );
        self.conn = Some(*conn);
        self.reported = !self.side;
        let named = FromClient::FeedInstance { instance, beside };
        if self.side {
            return vec![named];
        }
        vec![
            FromClient::Door {
                open: true,
                wall_ms: wall_ms(),
                tail: None,
            },
            named,
        ]
    }

    /// The feed's name in this door's own log.
    fn what(&self) -> &'static str {
        match self.side {
            true => "feed of its forks",
            false => "trace's feed",
        }
    }

    fn failed(&mut self, why: String) -> Vec<FromClient> {
        tracing::info!("{}: the {} is closed: {why}", self.agent, self.what());
        self.failures = self.failures.saturating_add(1);
        self.next_try = tokio::time::Instant::now() + self.backoff.delay(self.failures);
        Vec::new()
    }

    /// **The connection ended**: the door's close where it was reported
    /// open, and the next opening asked of the server, at once where the
    /// connection carried something and on the backoff where it did not.
    fn ended(&mut self, why: &str, carried: bool) -> Vec<FromClient> {
        tracing::info!(
            "{}: the connection of the {} ended: {why}",
            self.agent,
            self.what()
        );
        self.conn = None;
        self.caught = false;
        self.again = None;
        if carried {
            self.failures = 0;
            self.next_try = tokio::time::Instant::now();
        } else {
            self.failures = self.failures.saturating_add(1);
            self.next_try = tokio::time::Instant::now() + self.backoff.delay(self.failures);
        }
        if std::mem::take(&mut self.reported) {
            vec![FromClient::Door {
                open: false,
                wall_ms: wall_ms(),
                tail: None,
            }]
        } else {
            Vec::new()
        }
    }

    /// **One read of the feed**, cancel-safe: [`Feed::next`] keeps a partial
    /// line for the next call, and nothing here awaits after it. Answers
    /// the frames it owes the server, in order.
    pub(crate) async fn read(&mut self) -> Vec<FromClient> {
        let Some(conn) = &mut self.conn else {
            return Vec::new();
        };
        let got = conn.next().await;
        let instance = conn.instance.clone();
        let carried = conn.highest().is_some();
        match got {
            Got::Line { n, bytes, .. } => {
                if self.answering.is_some_and(|at| n <= at) {
                    self.answering = None;
                }
                self.expect = n.saturating_add(1);
                self.caught = false;
                parts(&instance, n, self.count, &bytes)
            }
            // Lines are numbered from 1: an `idle` naming 0 is the
            // service's defect, never relayed.
            Got::Idle { next: 0 } => {
                tracing::warn!(
                    "{}: an idle naming line 0, the service's defect, dropped",
                    self.agent
                );
                Vec::new()
            }
            // An `idle` at or below the mark is the answer itself, of a
            // service holding nothing from the number named: one written
            // before names a line past the highest read.
            Got::Idle { next } if self.answering.is_some_and(|at| next > at) => {
                tracing::debug!(
                    "{}: an idle naming line {next}, written before the from sent again, not relayed",
                    self.agent
                );
                Vec::new()
            }
            Got::Idle { next } => {
                self.answering = None;
                self.caught = next == self.expect;
                vec![FromClient::FeedIdle {
                    instance,
                    conn: self.count,
                    next,
                }]
            }
            Got::Gone { oldest } => {
                self.answering = None;
                self.expect = oldest;
                self.caught = false;
                vec![FromClient::FeedGone {
                    instance,
                    conn: self.count,
                    oldest,
                }]
            }
            Got::Refused { word, detail } => self.ended(
                &format!("the service refused a line admin-con sent: {word}: {detail}"),
                carried,
            ),
            Got::Ended(why) => self.ended(&why, carried),
        }
    }

    /// **Send what the server's word owes the connection**: its `from`,
    /// then a `taken` of what it stored, once the connection has carried
    /// that line. Answers the door's close where a write failed.
    pub(crate) async fn settle(&mut self) -> Vec<FromClient> {
        let Some(conn) = &mut self.conn else {
            return Vec::new();
        };
        if let Some((_, n)) = self.again.take() {
            if let Err(e) = conn.from(n).await {
                let carried = conn.highest().is_some();
                return self.ended(&format!("sending from {n}: {e}"), carried);
            }
            // **A rewind makes the last `idle` stale**: the service sends
            // from `n` again, and a drain waits for the `idle` after it.
            self.answering = Some(conn.highest().unwrap_or(0).max(n));
            self.expect = n;
            self.caught = false;
        }
        self.settle_taken().await
    }

    /// **The `taken` the server's word owes the connection**, alone: sent
    /// while a verb runs too, since it relays nothing.
    pub(crate) async fn settle_taken(&mut self) -> Vec<FromClient> {
        let Some(conn) = &mut self.conn else {
            return Vec::new();
        };
        let Some((of, n)) = &self.stored else {
            return Vec::new();
        };
        if *of != conn.instance {
            return Vec::new();
        }
        let n = *n;
        if n <= self.taken {
            return Vec::new();
        }
        match conn.taken(n).await {
            Ok(()) => {
                self.taken = n;
                self.freed = Some((conn.instance.clone(), n));
                Vec::new()
            }
            // **After a reconnection admin-con waits** until this connection
            // has carried the line (Spec 7.11).
            Err(Untaken::NotCarried) => Vec::new(),
            Err(Untaken::Failed(e)) => {
                let carried = conn.highest().is_some();
                self.ended(&format!("sending taken {n}: {e}"), carried)
            }
        }
    }

    /// **Whether a `from` or a `taken` waits on the connection standing**
    /// that it could now carry, so the loop settles before it reads again.
    pub(crate) fn settle_due(&self) -> bool {
        self.conn.is_some() && self.again.is_some() || self.taken_due()
    }

    /// **Whether a `taken` waits on the connection standing** that it could
    /// now carry: of its instance, above the last sent, and carried.
    pub(crate) fn taken_due(&self) -> bool {
        let Some(conn) = &self.conn else {
            return false;
        };
        self.stored.as_ref().is_some_and(|(of, n)| {
            *of == conn.instance && *n > self.taken && conn.highest().is_some_and(|h| h >= *n)
        })
    }

    /// **Every line the service holds has been relayed**: the drain is done.
    pub(crate) fn caught(&self) -> bool {
        self.conn.is_none() || self.caught
    }

    /// The bound a drain waits for the `idle`, for its log line.
    pub(crate) fn drain_note(&self, bound: Duration) -> String {
        format!(
            "{}: no idle naming line {} within {bound:?} of the drain's start; the verb is invoked with what was relayed",
            self.agent, self.expect
        )
    }
}

/// **The feeds of one link connection**: the agent's own door, and the door of
/// its forks where the hello stated `side_feed`. Each door keeps its own state,
/// and only the order between them is decided here: **the agent's own goes
/// first**, so a side run never holds up the real one.
pub(crate) struct Feeds {
    pub(crate) own: FeedDoor,
    side: Option<FeedDoor>,
}

impl Feeds {
    pub(crate) fn new(own: FeedDoor, side: bool) -> Self {
        let side = side.then(|| own.beside());
        Self { own, side }
    }

    fn doors(&self) -> impl Iterator<Item = &FeedDoor> {
        std::iter::once(&self.own).chain(&self.side)
    }

    fn doors_mut(&mut self) -> impl Iterator<Item = &mut FeedDoor> {
        std::iter::once(&mut self.own).chain(&mut self.side)
    }

    /// The door of the server's `feed_next`: none where it names the side
    /// feed and no such door stands.
    pub(crate) fn named(&mut self, side: bool) -> Option<&mut FeedDoor> {
        match side {
            true => self.side.as_mut(),
            false => Some(&mut self.own),
        }
    }

    /// The door that carries the instance, or the agent's own, which logs
    /// one that it does not know.
    pub(crate) fn of(&mut self, instance: &str) -> &mut FeedDoor {
        match &mut self.side {
            Some(side) if side.carries(instance) => side,
            _ => &mut self.own,
        }
    }

    /// Every `feed_ask` owed.
    pub(crate) fn asks(&mut self) -> Vec<FromClient> {
        self.doors_mut()
            .filter(|door| door.ask_due())
            .map(FeedDoor::ask)
            .collect()
    }

    pub(crate) fn settle_due(&self) -> bool {
        self.doors().any(FeedDoor::settle_due)
    }

    pub(crate) async fn settle(&mut self) -> Vec<FromClient> {
        let mut frames = Vec::new();
        for door in self.doors_mut().filter(|door| door.settle_due()) {
            frames.extend(door.settle().await);
        }
        frames
    }

    pub(crate) fn taken_due(&self) -> bool {
        self.doors().any(FeedDoor::taken_due)
    }

    pub(crate) async fn settle_taken(&mut self) -> Vec<FromClient> {
        let mut frames = Vec::new();
        for door in self.doors_mut().filter(|door| door.taken_due()) {
            frames.extend(door.settle_taken().await);
        }
        frames
    }

    pub(crate) fn is_open(&self) -> bool {
        self.doors().any(FeedDoor::is_open)
    }

    /// **One read, the agent's own first** where both have something.
    /// Cancel-safe, as each door's read is.
    pub(crate) async fn read(&mut self) -> Vec<FromClient> {
        let Some(side) = self.side.as_mut().filter(|side| side.is_open()) else {
            return self.own.read().await;
        };
        tokio::select! {
            biased;
            frames = self.own.read(), if self.own.is_open() => frames,
            frames = side.read() => frames,
        }
    }

    /// When the next opening owed is due, none where none is owed.
    pub(crate) fn next_try(&self) -> Option<tokio::time::Instant> {
        self.doors()
            .filter(|door| door.opening_due())
            .map(|door| door.next_try)
            .min()
    }

    /// Opens the first door whose opening is due.
    pub(crate) async fn open(&mut self) -> Vec<FromClient> {
        let now = tokio::time::Instant::now();
        let due = self
            .doors_mut()
            .find(|door| door.opening_due() && door.next_try <= now);
        match due {
            Some(door) => door.open().await,
            None => Vec::new(),
        }
    }
}

/// **A line in parts** of at most [`FEED_PART_BYTES`] each, its bytes as
/// the service sent them.
pub fn parts(instance: &str, n: u64, conn: u64, bytes: &[u8]) -> Vec<FromClient> {
    let chunks: Vec<&[u8]> = if bytes.is_empty() {
        vec![bytes]
    } else {
        bytes.chunks(FEED_PART_BYTES).collect()
    };
    let count = chunks.len() as u32;
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, chunk)| FromClient::Feed {
            instance: instance.to_owned(),
            n,
            part: i as u32,
            parts: count,
            conn,
            bytes: WireBytes::of(chunk),
        })
        .collect()
}

fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
