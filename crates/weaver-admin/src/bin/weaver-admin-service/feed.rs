//! **The trace's feed**, `weaver-admin-operator-contract` section 8.5 and
//! `weaver-admin-Spec` section 5: the service is the trace's custodian. Admin's
//! start step opens a run's intake as root and hands the connected socket to
//! the worker, which writes its record into it. The service numbers each line
//! it takes, chains it to the line before by sha256, and holds it in RAM until
//! the connector reports that Weaver Web has stored it. It writes nothing to
//! the worker but `hold` and `go`.
//!
//! Every agent's feed, setting and buffer live in its entry of the service's
//! map, under the map's one lock, and every change to them wakes the
//! service's one condition variable: the intake that waits for room under
//! `hold`, and the trace connection that waits for a line to send.

use std::collections::VecDeque;
use std::sync::MutexGuard;

use super::*;

/// A line of the feed carries a worker's line of at most this many bytes
/// without its newline; a longer one is recorded `malformed` (section 8.5.1).
const LINE_LIMIT: usize = 16_777_216;
const MIB: u64 = 1024 * 1024;

/// **The buffer's numbers** (sections 8.5.2 and 8.5.4), fixed in production.
/// The test constructor shrinks them, so a test fills a buffer in kilobytes.
#[derive(Clone, Copy)]
pub(super) struct Sizes {
    /// The least buffer Weaver Web may set, and the least ceiling: 32 MiB.
    pub(super) floor: u64,
    /// The most ceiling the service's configuration may name: 1 GiB.
    pub(super) top: u64,
    /// The ceiling where the configuration names none: 64 MiB.
    pub(super) default_ceiling: u64,
    /// What `hold` leaves for the turn already running: 8 MiB.
    pub(super) reserve: u64,
    /// The longest worker's line carried: 16,777,216 bytes.
    pub(super) line: usize,
    /// The room for the service's own lines above the size: 64 KiB.
    pub(super) own: u64,
}

pub(super) const SIZES: Sizes = Sizes {
    floor: 32 * MIB,
    top: 1024 * MIB,
    default_ceiling: 64 * MIB,
    reserve: 8 * MIB,
    line: LINE_LIMIT,
    own: 64 * 1024,
};

/// **The ceiling the service's configuration names** (`weaver-admin-Spec`
/// section 1): no argument, or `--trace-buffer <bytes>` within the floor and
/// the top. Anything else refuses the start.
pub(super) fn ceiling_from(args: &[String], sizes: Sizes) -> Result<u64, String> {
    match args {
        [] => Ok(sizes.default_ceiling),
        [flag, value] if flag == "--trace-buffer" => value
            .parse::<u64>()
            .ok()
            .filter(|v| (sizes.floor..=sizes.top).contains(v))
            .ok_or_else(|| {
                format!(
                    "--trace-buffer is not an integer from {} to {}",
                    sizes.floor, sizes.top
                )
            }),
        _ => Err("the one argument taken is --trace-buffer <bytes>".into()),
    }
}

/// The full-buffer setting (section 8.5.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OnFull {
    Hold,
    MarkGap,
}

impl OnFull {
    pub(super) fn word(self) -> &'static str {
        match self {
            OnFull::Hold => "hold",
            OnFull::MarkGap => "mark_gap",
        }
    }
    pub(super) fn from_word(word: &str) -> Option<OnFull> {
        match word {
            "hold" => Some(OnFull::Hold),
            "mark_gap" => Some(OnFull::MarkGap),
            _ => None,
        }
    }
}

/// **Which of an agent's two feeds** (section 8.5.6): the agent's own, or the
/// one its forks write beside it. Every rule below holds for each alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Which {
    Own,
    Side,
}

/// A feed named: the agent, and which of its two.
#[derive(Clone, Copy)]
pub(super) struct At<'a> {
    pub(super) agent: &'a str,
    pub(super) which: Which,
}

impl Agent {
    fn feed(&self, which: Which) -> &Trace {
        match which {
            Which::Own => &self.trace,
            Which::Side => &self.side,
        }
    }

    fn feed_mut(&mut self, which: Which) -> &mut Trace {
        match which {
            Which::Own => &mut self.trace,
            Which::Side => &mut self.side,
        }
    }
}

/// **One agent's feed**, for the life of the service's instance (section
/// 8.5.1): the number the next line takes, the hash of the last line, and the
/// lines held, oldest first, each with its newline.
struct Feed {
    next: u64,
    prev: String,
    held: VecDeque<Arc<Vec<u8>>>,
    held_bytes: u64,
}

impl Feed {
    fn new() -> Feed {
        Feed {
            next: 1,
            prev: "0".repeat(64),
            held: VecDeque::new(),
            held_bytes: 0,
        }
    }

    /// The oldest line held, or the next line's number where none is.
    fn oldest(&self) -> u64 {
        self.next - self.held.len() as u64
    }

    /// The bytes a line with a body member of `member` bytes holds, its
    /// newline counted: `{"n":N,"prev":"<64 hex>",<member>}` and the newline.
    fn size_of(&self, member: usize) -> u64 {
        line_bytes(self.next.to_string().len(), member)
    }

    /// **The line numbered, chained and held**: its bytes written once, its
    /// hash the sha256 of those bytes without the newline.
    fn push(&mut self, member: &[u8]) {
        let mut line = Vec::with_capacity(self.size_of(member.len()) as usize);
        line.extend_from_slice(
            format!("{{\"n\":{},\"prev\":\"{}\",", self.next, self.prev).as_bytes(),
        );
        line.extend_from_slice(member);
        line.push(b'}');
        self.prev = format!("{:x}", Sha256::digest(&line));
        line.push(b'\n');
        self.held_bytes += line.len() as u64;
        self.held.push_back(Arc::new(line));
        self.next += 1;
    }

    /// Lets go of every line through `n`.
    fn free_through(&mut self, n: u64) {
        while self.oldest() <= n {
            match self.held.pop_front() {
                Some(line) => self.held_bytes -= line.len() as u64,
                None => break,
            }
        }
    }
}

fn line_bytes(digits: usize, member: usize) -> u64 {
    (5 + digits + 9 + 64 + 2 + member + 1 + 1) as u64
}

/// The most bytes a line with a body member of `member` bytes can hold, at
/// any number.
fn bound_of(member: &[u8]) -> u64 {
    line_bytes(u64::MAX.to_string().len(), member.len())
}

/// **A run's closing lines at most**: one `gap` of the widest counts and its
/// `end` of the longest reason, claimed while the run's intake stands.
fn closing_bound() -> u64 {
    let widest = u64::MAX.to_string();
    bound_of(&member(
        "gap",
        &object(&[("lines", widest.clone()), ("bytes", widest)]),
    )) + bound_of(&member("end", r#"{"reason":"stopping"}"#))
}

/// A run's intake standing (`weaver-admin-Spec` section 5).
struct Intake {
    id: u64,
    /// The buffer's size in force for the run, fixed as its intake opened.
    size: u64,
    /// Whether the worker was last sent `hold`.
    held: bool,
    /// The worker's lines dropped under `mark_gap` since the last kept, and
    /// their bytes without their newlines.
    dropped: (u64, u64),
    /// `hold` and `go` for the intake's own writer, which sends them in order
    /// outside the map's lock: a worker that stops reading holds that writer
    /// alone, never the service.
    flows: mpsc::Sender<&'static str>,
    /// Set by that writer where a flow line was not taken within its bound
    /// and it closed the intake, so a line waiting for room ends the run.
    gave_up: Arc<AtomicBool>,
    /// The service's side of the socket, to close it at the service's stop.
    worker: UnixStream,
}

/// **An agent's trace at the service**: its feed, its setting and size as
/// Weaver Web set them, the intake standing, and the trace connection
/// standing.
pub(super) struct Trace {
    feed: Option<Feed>,
    /// **A side feed's own instance number** (section 8.5.6), drawn as its
    /// first connection or intake opens and kept from then on. None in the
    /// agent's own feed, whose number is the service's.
    instance: Option<String>,
    on_full: OnFull,
    /// Weaver Web's size for the agent's next run, the ceiling where unset.
    buffer: Option<u64>,
    intake: Option<Intake>,
    intakes: u64,
    /// The trace connection standing: its generation and its socket, so a
    /// newer one closes it.
    reader: Option<(u64, UnixStream)>,
    generation: u64,
    /// The runs whose lines may still be held, oldest first: each run's size
    /// and the number of its `end`, none while it stands. The room for the
    /// service's own lines counts from the largest (section 8.5.2).
    runs: VecDeque<RunSpan>,
    /// The bytes claimed for the service's own lines yet to come: a run's
    /// closing lines while its intake stands, and its first lines as well
    /// while it opens.
    claimed: u64,
    /// An intake answering `open` outside the lock: the agent is `busy`.
    opening: bool,
    /// The intake openings judged while an intake of the agent stood, for
    /// the tests to wait on.
    #[cfg(test)]
    met_standing: u64,
}

impl Default for Trace {
    fn default() -> Trace {
        Trace {
            feed: None,
            instance: None,
            on_full: OnFull::Hold,
            buffer: None,
            intake: None,
            intakes: 0,
            reader: None,
            generation: 0,
            runs: VecDeque::new(),
            claimed: 0,
            opening: false,
            #[cfg(test)]
            met_standing: 0,
        }
    }
}

/// A run's size, and the number of its `end` once written.
struct RunSpan {
    size: u64,
    end: Option<u64>,
}

impl Trace {
    /// **Whether a side feed can take a fork's run** (section 8.23): a
    /// connection stands that hears it, and every line of the run before was
    /// taken, so a page never meets two side runs in one buffer. `busy` names
    /// no `run`, since what holds the fork back is no run of machine A.
    pub(super) fn admits_a_fork(&self) -> Result<(), Refusal> {
        if self.reader.is_none() {
            return Err(Refusal::new(
                "side_feed_closed",
                "no side connection of the agent stands, and a fork's trace has no other reader",
            ));
        }
        let held = self.feed.as_ref().is_some_and(|f| !f.held.is_empty());
        if held || self.intake.is_some() || self.opening {
            return Err(Refusal::new(
                "busy",
                "the last side run's lines are not all taken",
            ));
        }
        Ok(())
    }

    /// **The size the room for the service's own lines counts from**
    /// (section 8.5.2): the largest of the run standing's and the sizes of
    /// the runs whose lines are still held, 0 where there are none, so the
    /// room is then 64 KiB alone.
    fn span(&mut self) -> u64 {
        let oldest = self.feed.as_ref().map_or(1, Feed::oldest);
        self.runs
            .retain(|run| run.end.is_none_or(|end| end >= oldest));
        self.runs.iter().map(|run| run.size).max().unwrap_or(0)
    }

    /// The run's closing lines written: a `gap` counted, its `end`, the
    /// run's last number kept, and its claim let go.
    fn close_run(&mut self, intake: &mut Intake, reason: &str) {
        if let Some(feed) = self.feed.as_mut() {
            write_gap(intake, feed);
            feed.push(&member("end", &object(&[("reason", js(reason))])));
            let last = feed.next - 1;
            if let Some(run) = self.runs.back_mut() {
                run.end = Some(last);
            }
        }
        self.claimed = 0;
    }
}

/// The run line's wall time to the second, `YYYY-MM-DDTHH:MM:SSZ`.
fn utc(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // The civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn member(tag: &str, value: &str) -> Vec<u8> {
    format!("{}:{value}", js(tag)).into_bytes()
}

/// Hands the intake's writer one flow line: never a write under the lock.
fn flow(intake: &mut Intake, word: &'static str) {
    let _ = intake.flows.send(word);
}

/// **The intake's writer**: each flow line in order, blocking on the worker
/// alone and for no longer than the send's bound, until the intake ends or a
/// line is not taken within the bound. Giving up calls `wake`, so an intake
/// waiting for room sees it at once.
pub(super) fn write_flows(
    mut worker: UnixStream,
    words: mpsc::Receiver<&'static str>,
    bound: Duration,
    gave_up: &AtomicBool,
    wake: &dyn Fn(),
) {
    for word in words {
        // **A flow line not taken within the bound closes the intake**: the
        // service's read of the worker then ends, and the run's `end`
        // follows, so no run stands with its `hold` or `go` lost.
        // A write that fails otherwise is a worker whose end is gone: the
        // read of it ends the run, its written lines kept as they find room.
        let sent = worker
            .set_write_timeout(Some(bound))
            .and_then(|()| worker.write_all(format!("{{\"{word}\":{{}}}}\n").as_bytes()));
        match sent {
            Ok(()) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                gave_up.store(true, Ordering::SeqCst);
                let _ = worker.shutdown(std::net::Shutdown::Both);
                wake();
                return;
            }
            Err(_) => return,
        }
    }
}

/// **The gap counted, as one `gap` line** (sections 8.5.1 and 8.5.5):
/// before the next line kept, and before the run's `end`, so lines dropped at
/// a run's close are counted too.
fn write_gap(intake: &mut Intake, feed: &mut Feed) {
    if intake.dropped.0 > 0 {
        let (lines, dropped) = std::mem::take(&mut intake.dropped);
        feed.push(&member(
            "gap",
            &object(&[("lines", lines.to_string()), ("bytes", dropped.to_string())]),
        ));
    }
}

impl Service {
    fn lock_agents(&self) -> MutexGuard<'_, HashMap<String, Agent>> {
        self.agents.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn wait_changed<'a>(
        &self,
        guard: MutexGuard<'a, HashMap<String, Agent>>,
        timeout: Duration,
    ) -> MutexGuard<'a, HashMap<String, Agent>> {
        match self.changed.wait_timeout(guard, timeout) {
            Ok((guard, _)) => guard,
            Err(p) => p.into_inner().0,
        }
    }

    /// The size Weaver Web set for the agent's next run, or the ceiling.
    fn next_size(&self, trace: &Trace) -> u64 {
        trace.buffer.unwrap_or(self.ceiling)
    }

    /// **`hold` past the mark**: the buffer less the reserve, under `hold`.
    fn hold_if_past(&self, trace: &mut Trace) {
        let held = trace.feed.as_ref().map_or(0, |f| f.held_bytes);
        if trace.on_full != OnFull::Hold {
            return;
        }
        if let Some(intake) = trace.intake.as_mut()
            && !intake.held
            && held > intake.size.saturating_sub(self.sizes.reserve)
        {
            intake.held = true;
            flow(intake, "hold");
        }
    }

    /// **`go` at half**, or at once where the setting is `mark_gap`.
    fn go_if_room(trace: &mut Trace) {
        let held = trace.feed.as_ref().map_or(0, |f| f.held_bytes);
        let mark_gap = trace.on_full == OnFull::MarkGap;
        if let Some(intake) = trace.intake.as_mut()
            && intake.held
            && (mark_gap || held <= intake.size / 2)
        {
            intake.held = false;
            flow(intake, "go");
        }
    }

    /// **The `trace_full` ask** (section 8.5.4), its `buffer` already judged
    /// within the floor and the ceiling: the answer names the setting in
    /// force, the size held for the next run, and the ceiling.
    pub(super) fn trace_full(
        &self,
        agent: &str,
        on_full: Option<OnFull>,
        buffer: Option<u64>,
    ) -> String {
        let answer = self.with_agent(agent, |a| {
            let change = on_full.filter(|setting| *setting != a.trace.on_full);
            let line = change.map(|setting| member("on_full", &js(setting.word())));
            // **A change past the room is refused `buffer_full`** (section
            // 8.5.2) and changes nothing, `buffer` included, until lines are
            // taken. A setting already in force is no change and writes no
            // line; an agent with no feed yet writes none, since its first
            // run's `run` line names the setting in force. **The side feed
            // has the agent's setting** (section 8.5.6), so both are judged
            // before either changes.
            for which in [Which::Own, Which::Side] {
                let trace = a.feed_mut(which);
                let span = trace.span();
                if let (Some(line), Some(feed)) = (line.as_ref(), trace.feed.as_ref())
                    && feed.held_bytes + trace.claimed + feed.size_of(line.len())
                        > span + self.sizes.own
                {
                    return None;
                }
            }
            for which in [Which::Own, Which::Side] {
                let trace = a.feed_mut(which);
                if let Some(size) = buffer {
                    trace.buffer = Some(size);
                }
                if let (Some(setting), Some(line)) = (change, line.as_ref()) {
                    trace.on_full = setting;
                    if let Some(feed) = trace.feed.as_mut() {
                        feed.push(line);
                    }
                    match setting {
                        OnFull::MarkGap => Service::go_if_room(trace),
                        OnFull::Hold => self.hold_if_past(trace),
                    }
                }
            }
            Some((a.trace.on_full, self.next_size(&a.trace)))
        });
        let Some((on_full, buffer)) = answer else {
            return Refusal::new(
                "buffer_full",
                "the buffer has no room for the service's own line until lines are taken",
            )
            .line();
        };
        self.changed.notify_all();
        message(
            "trace_full",
            &[
                ("on_full", js(on_full.word())),
                ("buffer", buffer.to_string()),
                ("ceiling", self.ceiling.to_string()),
            ],
        )
    }

    /// **The service's stop** (`weaver-admin-Spec` section 5): `end`
    /// `stopping` written into every open intake's run, and every intake
    /// closed at once, so no line the worker writes after the `end` is read.
    pub(super) fn stop_intakes(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let mut agents = self.lock_agents();
        for trace in agents
            .values_mut()
            .flat_map(|a| [&mut a.trace, &mut a.side])
        {
            if let Some(mut intake) = trace.intake.take() {
                let _ = intake.worker.shutdown(std::net::Shutdown::Both);
                trace.close_run(&mut intake, "stopping");
            }
        }
        drop(agents);
        self.changed.notify_all();
    }

    /// **The stop's wait**: until every agent's lines are taken and no intake
    /// stands between its `open` and its run, or the stop's bound passes. True
    /// where every line was taken. **An intake answered `open` as the stop
    /// begins is waited for** (section 5): it publishes its run and its `end`
    /// `stopping` only when it takes the lock again, so a wait that read the
    /// held lines alone could end before either line stood (CodeRabbit on
    /// #844). **The agents lock comes back held**, so the stop can record its
    /// answer and end the process before an ask appends a line the answer did
    /// not cover: a `trace_full` that changes `on_full` writes one.
    pub(super) fn drain(&self, bound: Duration) -> (bool, MutexGuard<'_, HashMap<String, Agent>>) {
        let until = Instant::now() + bound;
        let mut agents = self.lock_agents();
        loop {
            let pending = agents
                .values()
                .flat_map(|a| [&a.trace, &a.side])
                .any(|t| t.opening || t.feed.as_ref().is_some_and(|f| !f.held.is_empty()));
            if !pending {
                return (true, agents);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return (false, agents);
            }
            agents = self.wait_changed(agents, left);
        }
    }

    /// The stop's wait, its lock let go: true where every line was taken.
    #[cfg(test)]
    pub(super) fn drained_by(&self, bound: Duration) -> bool {
        self.drain(bound).0
    }

    /// **The stop's end**: the wait, then the `stopped` record and the exit,
    /// both under the agents lock the wait hands back, so `all_taken` names
    /// every line the feeds will ever hold. An ask that arrives meanwhile
    /// waits on the lock and ends with the process.
    pub(super) fn finish_stop(&self, bound: Duration) -> ! {
        let (taken, _agents) = self.drain(bound);
        self.record("stopped", &[("all_taken", taken.to_string())]);
        std::process::exit(0)
    }
}

// ---------------------------------------------------------------------------
// The intake
// ---------------------------------------------------------------------------

/// A worker's line as read: whole, or past the limit, its bytes counted and
/// hashed and not kept.
enum Got {
    Line(Vec<u8>),
    Over { bytes: u64, sha256: String },
}

/// **The worker's lines**, read from the bytes after the opening line and
/// then the socket. A line past the limit is hashed as it arrives, so no more
/// than the limit is ever kept of it.
struct WorkerLines {
    stream: UnixStream,
    buf: Vec<u8>,
    at: usize,
    limit: usize,
    /// A read that failed after part of a line: that part is a line first,
    /// and the failure is the next call's.
    failed: Option<std::io::Error>,
}

/// What became of a worker's line (`Service::take_line`).
enum Took {
    /// Kept, or dropped and counted under `mark_gap`.
    Kept,
    /// The intake was stopped meanwhile; its `end` is written.
    Ended,
    /// The intake's writer closed it while the line waited for room; the
    /// line is counted, and the run's `end` is the intake's to write.
    GaveUp,
}

impl WorkerLines {
    /// The whole lines read and not yet taken, and their bytes without their
    /// newlines; a line not wholly read is not counted.
    fn whole_lines_read(&self) -> (u64, u64) {
        let rest = self.buf.get(self.at..).unwrap_or_default();
        let (mut counted, mut from) = ((0, 0), 0);
        for (at, byte) in rest.iter().enumerate() {
            if *byte == b'\n' {
                counted.0 += 1;
                counted.1 += (at - from) as u64;
                from = at + 1;
            }
        }
        counted
    }

    /// The next line, `None` at the worker's close. Bytes before a close that
    /// end in no newline are a line, which a cut write leaves `malformed`.
    fn next(&mut self) -> std::io::Result<Option<Got>> {
        if let Some(failed) = self.failed.take() {
            return Err(failed);
        }
        let mut line = Vec::new();
        let mut over: Option<(Sha256, u64)> = None;
        let mut any = false;
        loop {
            if self.at == self.buf.len() {
                self.buf.resize(64 * 1024, 0);
                self.at = 0;
                let n = loop {
                    match self.stream.read(&mut self.buf) {
                        Ok(n) => break n,
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(e) => {
                            self.buf.clear();
                            if !any {
                                return Err(e);
                            }
                            // **Bytes read before a failed read are a line**,
                            // as before a close (section 8.5.1): their length
                            // and digest stand, and the run's `end` follows.
                            self.failed = Some(e);
                            return Ok(Some(finish(line, over)));
                        }
                    }
                };
                self.buf.truncate(n);
                if n == 0 {
                    if !any {
                        return Ok(None);
                    }
                    return Ok(Some(finish(line, over)));
                }
            }
            any = true;
            let rest = &self.buf[self.at..];
            let (chunk, ends) = match rest.iter().position(|b| *b == b'\n') {
                Some(p) => (&rest[..p], true),
                None => (rest, false),
            };
            match over.as_mut() {
                Some((hash, count)) => {
                    hash.update(chunk);
                    *count += chunk.len() as u64;
                }
                None => {
                    line.extend_from_slice(chunk);
                    if line.len() > self.limit {
                        let mut hash = Sha256::new();
                        hash.update(&line);
                        over = Some((hash, line.len() as u64));
                        line = Vec::new();
                    }
                }
            }
            self.at += chunk.len() + usize::from(ends);
            if ends {
                return Ok(Some(finish(line, over)));
            }
        }
    }
}

fn finish(line: Vec<u8>, over: Option<(Sha256, u64)>) -> Got {
    match over {
        Some((hash, bytes)) => Got::Over {
            bytes,
            sha256: format!("{:x}", hash.finalize()),
        },
        None => Got::Line(line),
    }
}

/// **The line's body member** (section 8.5.1): `event` for one JSON object,
/// carried byte for byte, and `malformed` for anything else or a line past
/// the limit. Returns the member and the worker's bytes without the newline.
fn body_of(got: Got) -> (Vec<u8>, u64) {
    match got {
        Got::Line(line) => {
            let bytes = line.len() as u64;
            if serde_json::from_slice::<serde_json::Map<String, Value>>(&line).is_ok() {
                let mut body = b"\"event\":".to_vec();
                body.extend_from_slice(&line);
                (body, bytes)
            } else {
                let sha256 = format!("{:x}", Sha256::digest(&line));
                (malformed(bytes, &sha256), bytes)
            }
        }
        Got::Over { bytes, sha256 } => (malformed(bytes, &sha256), bytes),
    }
}

fn malformed(bytes: u64, sha256: &str) -> Vec<u8> {
    member(
        "malformed",
        &object(&[("bytes", bytes.to_string()), ("sha256", js(sha256))]),
    )
}

/// **A run's intake** (`weaver-admin-Spec` section 5), opened by root's
/// uid alone: `refused` `stopping` where the service stops, `busy` where an
/// intake of the agent stands, and `buffer_full` where the buffer has no room
/// for the run's own lines; else `open`, the run's `run` line, and the
/// worker's lines until its end closes.
///
/// **A side run's intake** (section 8.5.6) is the same, and stands only beside
/// the agent's own: `no_run` where that one does not stand.
pub(super) fn intake(
    service: &Arc<Service>,
    mut stream: UnixStream,
    at: At<'_>,
    version: u64,
    pending: Vec<u8>,
) {
    let bound = service.timing.send;
    // **Every step that can fail is taken before `open` is sent**: once the
    // worker reads `open`, its run's `run` line is written.
    let (Ok(worker), Ok(writer)) = (stream.try_clone(), stream.try_clone()) else {
        return;
    };
    if let Some(size) = service.intake_send_buffer {
        let _ = nix::sys::socket::setsockopt(&stream, nix::sys::socket::sockopt::SndBuf, &size);
    }
    let (flows, words) = mpsc::channel();
    let gave_up = Arc::new(AtomicBool::new(false));
    let giving_up = Arc::clone(&gave_up);
    // The writer holds the service weakly: the intake it serves is the
    // service's, and a strong hold would keep the service past its end.
    let waker = Arc::downgrade(service);
    let started = std::thread::Builder::new()
        .name("intake-flow".into())
        .spawn(move || {
            write_flows(writer, words, bound, &giving_up, &|| {
                if let Some(service) = waker.upgrade() {
                    // Taken under the lock, so an intake about to wait has
                    // either read the flag or is waiting already.
                    drop(service.lock_agents());
                    service.changed.notify_all();
                }
            })
        });
    if started.is_err() {
        return;
    }
    let At { agent, which } = at;
    // No number, no answer: the worker's side reads the close.
    let Some(numbers) = service.numbers(at) else {
        return;
    };
    let mut named = vec![("agent", js(agent)), ("instance", js(&numbers.instance))];
    if let Some(beside) = &numbers.beside {
        named.push(("beside", js(beside)));
    }
    let first = member("feed", &object(&named));
    // **Judged and claimed under the lock, answered outside it**: the run's
    // first lines and its closing lines are claimed before `open` is sent, so
    // they fit whatever the lock admits meanwhile (section 8.5.2).
    let claim = bound_of(&first)
        + bound_of(&run_member(service, OnFull::MarkGap, u64::MAX))
        + closing_bound();
    let judged = {
        let mut agents = service.lock_agents();
        // **A run whose worker has closed is waited for** (section 8.2),
        // within its bound: an unload's worker is gone before the service has
        // read its end, so the next load's intake meets that run ending,
        // not standing.
        #[cfg(test)]
        if let Some(standing) = agents.get_mut(agent)
            && standing.feed(which).intake.is_some()
        {
            standing.feed_mut(which).met_standing += 1;
        }
        let wait_until = Instant::now() + service.timing.intake_wait;
        loop {
            let closing = agents
                .get(agent)
                .and_then(|a| a.feed(which).intake.as_ref())
                .is_some_and(|intake| hung_up(&intake.worker));
            match wait_until.checked_duration_since(Instant::now()) {
                Some(left) if closing && !left.is_zero() => {
                    agents = service.wait_changed(agents, left);
                }
                _ => break,
            }
        }
        // **Root's intake keeps its agent's entry**, whether or not the
        // agent's root stands under the base: root's start step names a real
        // agent, and a record kept nowhere would be lost.
        let entry = agents.entry(agent.to_string()).or_default();
        let alone = which == Which::Side && entry.trace.intake.is_none();
        let trace = entry.feed_mut(which);
        let size = service.next_size(trace);
        let held = trace.feed.as_ref().map_or(0, |f| f.held_bytes);
        let span = size.max(trace.span());
        if service.stopping.load(Ordering::SeqCst) {
            Err(Refusal::new("stopping", "the service is stopping"))
        } else if alone {
            Err(Refusal::new(
                "no_run",
                "no intake of the agent's own stands for a side run to stand beside",
            ))
        } else if trace.intake.is_some() || trace.opening {
            Err(Refusal::new(
                "busy",
                "an intake of the agent already stands",
            ))
        } else if held + trace.claimed + claim > span + service.sizes.own {
            Err(Refusal::new(
                "buffer_full",
                "the buffer has no room for the run's own lines until lines are taken",
            ))
        } else {
            trace.opening = true;
            trace.claimed = claim;
            Ok(size)
        }
    };
    let size = match judged {
        Ok(size) => size,
        Err(refusal) => {
            service.record(
                which.event("intake_refused", "side_intake_refused"),
                &[("agent", js(agent)), ("word", js(refusal.word))],
            );
            return refuse_within(stream, refusal, bound);
        }
    };
    let sent = send_within(&mut stream, &numbers.open_line(version), bound).is_ok();
    let mut agents = service.lock_agents();
    let trace = agents.entry(agent.to_string()).or_default().feed_mut(which);
    trace.opening = false;
    if !sent {
        // No `open` reached the worker: no run, and no line.
        trace.claimed = 0;
        drop(agents);
        service.changed.notify_all();
        return;
    }
    trace.intakes += 1;
    let id = trace.intakes;
    let feed = trace.feed.get_or_insert_with(|| {
        let mut feed = Feed::new();
        feed.push(&first);
        feed
    });
    feed.push(&run_member(service, trace.on_full, size));
    trace.runs.push_back(RunSpan { size, end: None });
    trace.claimed = closing_bound();
    let mut intake = Intake {
        id,
        size,
        held: false,
        dropped: (0, 0),
        flows,
        gave_up,
        worker,
    };
    // **A stop while `open` was sent ends the run at once** (section 8.5.5):
    // its `run` and its `end` `stopping`, and the intake closed.
    if service.stopping.load(Ordering::SeqCst) {
        let _ = intake.worker.shutdown(std::net::Shutdown::Both);
        trace.close_run(&mut intake, "stopping");
        drop(agents);
        service.changed.notify_all();
        return;
    }
    trace.intake = Some(intake);
    // **A run whose agent's buffer is already past the mark is held from its
    // start** (section 8.5.2).
    service.hold_if_past(trace);
    drop(agents);
    service.changed.notify_all();
    service.record(
        which.event("intake_opened", "side_intake_opened"),
        &[("agent", js(agent))],
    );

    let mut lines = WorkerLines {
        stream,
        buf: pending,
        at: 0,
        limit: service.sizes.line,
        failed: None,
    };
    let (reason, unkept) = loop {
        let got = match lines.next() {
            Ok(Some(got)) => got,
            Ok(None) => break ("closed", (0, 0)),
            Err(_) => break ("broken", (0, 0)),
        };
        let (body, bytes) = body_of(got);
        match service.take_line(at, id, &body, bytes) {
            Took::Kept => {}
            // The service stopped this intake; its `end` is written.
            Took::Ended => return,
            // **An intake its writer closed** (section 8.5.2): every whole
            // line already read and not kept is counted in the `gap` before
            // the run's `end`, with the line in hand.
            Took::GaveUp => break ("closed", lines.whole_lines_read()),
        }
    };
    let mut agents = service.lock_agents();
    if let Some(trace) = agents.get_mut(agent).map(|a| a.feed_mut(which))
        && trace.intake.as_ref().is_some_and(|i| i.id == id)
        && let Some(mut intake) = trace.intake.take()
    {
        intake.dropped.0 += unkept.0;
        intake.dropped.1 += unkept.1;
        trace.close_run(&mut intake, reason);
    }
    drop(agents);
    service.changed.notify_all();
    service.record(
        which.event("intake_ended", "side_intake_ended"),
        &[("agent", js(agent)), ("reason", js(reason))],
    );
}

/// Whether the worker's end of an intake has closed, or the service's has:
/// a Unix stream socket reports `POLLHUP` once its peer is released or both
/// its ways are shut, lines still queued or not.
fn hung_up(worker: &UnixStream) -> bool {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    let mut fds = [PollFd::new(
        std::os::fd::AsFd::as_fd(worker),
        PollFlags::POLLIN,
    )];
    poll(&mut fds, PollTimeout::ZERO).is_ok_and(|_| {
        fds[0]
            .revents()
            .is_some_and(|revents| revents.contains(PollFlags::POLLHUP))
    })
}

/// The run's `run` member: its wall time, its setting and its size.
fn run_member(service: &Service, on_full: OnFull, size: u64) -> Vec<u8> {
    member(
        "run",
        &object(&[
            ("started", js(&utc((service.clock)()))),
            ("on_full", js(on_full.word())),
            ("buffer", size.to_string()),
        ]),
    )
}

impl Which {
    /// The word of the service's own log for this feed.
    fn event(self, own: &'static str, side: &'static str) -> &'static str {
        match self {
            Which::Own => own,
            Which::Side => side,
        }
    }
}

/// **The numbers an `open` names**: the feed's instance, and for a side feed
/// the agent's own beside it (section 8.5.6).
struct Numbers {
    instance: String,
    beside: Option<String>,
}

impl Numbers {
    fn open_line(&self, version: u64) -> String {
        let mut named = vec![
            ("version", version.to_string()),
            ("instance", js(&self.instance)),
        ];
        if let Some(beside) = &self.beside {
            named.push(("beside", js(beside)));
        }
        message("open", &named)
    }
}

impl Service {
    /// **The feed's numbers.** A side feed's is drawn the first time it is
    /// asked for and kept in the agent's entry, so a connection that opened
    /// before the first fork and that fork's intake name the same one. None
    /// where the kernel gave no random bytes: no feed goes without a number.
    fn numbers(&self, at: At<'_>) -> Option<Numbers> {
        if at.which == Which::Own {
            return Some(Numbers {
                instance: self.instance.clone(),
                beside: None,
            });
        }
        let mut agents = self.lock_agents();
        let side = agents
            .entry(at.agent.to_string())
            .or_default()
            .feed_mut(at.which);
        if side.instance.is_none() {
            side.instance = Some((self.ids)().ok()?);
        }
        Some(Numbers {
            instance: side.instance.clone()?,
            beside: Some(self.instance.clone()),
        })
    }

    /// **One worker's line into the feed** (section 8.5.2). Under `hold` it
    /// waits for room, so the worker's next line stays unread; under
    /// `mark_gap` a line that does not fit is dropped and counted, and the
    /// next line kept is preceded by one `gap` line. `Ended` where the
    /// intake was stopped meanwhile, its `end` written; `GaveUp` where its
    /// writer closed it while the line waited for room, the line counted.
    fn take_line(&self, at: At<'_>, id: u64, body: &[u8], bytes: u64) -> Took {
        let mut agents = self.lock_agents();
        loop {
            let Some(trace) = agents.get_mut(at.agent).map(|a| a.feed_mut(at.which)) else {
                return Took::Ended;
            };
            let (Some(intake), Some(feed)) = (trace.intake.as_mut(), trace.feed.as_mut()) else {
                return Took::Ended;
            };
            if intake.id != id {
                return Took::Ended;
            }
            // **The `gap` line a kept line brings with it is counted with
            // it, each at the number it takes**: the gap at the next number,
            // the line at the one after (CodeRabbit on #844). A bound of the
            // widest number would refuse a line that fits with its gap.
            let need = if intake.dropped.0 > 0 {
                let gap = member(
                    "gap",
                    &object(&[
                        ("lines", intake.dropped.0.to_string()),
                        ("bytes", intake.dropped.1.to_string()),
                    ]),
                );
                line_bytes(feed.next.to_string().len(), gap.len())
                    + line_bytes((feed.next + 1).to_string().len(), body.len())
            } else {
                feed.size_of(body.len())
            };
            // A line larger than the whole buffer fits an empty one, so no
            // size can wait forever.
            let fits = feed.held_bytes + need <= intake.size || feed.held_bytes == 0;
            match trace.on_full {
                OnFull::MarkGap if !fits => {
                    intake.dropped.0 += 1;
                    intake.dropped.1 += bytes;
                    return Took::Kept;
                }
                OnFull::Hold if !fits => {
                    // **An intake its writer closed ends now** (section
                    // 8.5.2): no worker reads the `go` this line waits for,
                    // so the line is counted for the `gap` before the run's
                    // `end`, which the intake writes.
                    if intake.gave_up.load(Ordering::SeqCst) {
                        intake.dropped.0 += 1;
                        intake.dropped.1 += bytes;
                        return Took::GaveUp;
                    }
                    if !intake.held {
                        intake.held = true;
                        flow(intake, "hold");
                    }
                    agents = self.wait_changed(agents, Duration::from_secs(1));
                    continue;
                }
                _ => {}
            }
            write_gap(intake, feed);
            feed.push(body);
            self.hold_if_past(trace);
            drop(agents);
            self.changed.notify_all();
            return Took::Kept;
        }
    }
}

// ---------------------------------------------------------------------------
// The trace connection
// ---------------------------------------------------------------------------

/// One trace connection's place: where it sends from, the highest line it
/// sent, whether its reader has ended, whether the last thing it sent was an
/// `idle` that still answers its reader, and the writer both sides share, so a
/// refusal never lands inside a line.
struct Place {
    cursor: u64,
    highest: u64,
    ended: bool,
    rested: bool,
}

struct Conn {
    place: Mutex<Place>,
    out: Mutex<UnixStream>,
}

enum Line {
    From(u64),
    Taken(u64),
}

/// **A connector's line on a trace connection** (section 8.5.3):
/// `{"from":{"n":N}}` or `{"taken":{"n":N}}`, N a positive integer, each
/// member once.
fn judge_trace_line(line: &[u8]) -> Option<Line> {
    if !members_once(line) {
        return None;
    }
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(line) else {
        return None;
    };
    let (tag, body) = match top.iter().next() {
        Some((tag, Value::Object(body))) if top.len() == 1 && body.len() == 1 => (tag, body),
        _ => return None,
    };
    let n = body.get("n").and_then(Value::as_u64).filter(|n| *n >= 1)?;
    match tag.as_str() {
        "from" => Some(Line::From(n)),
        "taken" => Some(Line::Taken(n)),
        _ => None,
    }
}

/// **The trace exchange** (section 8.5.3), at version 11 or later: `open` at
/// once, the newest connection replacing the older, `from` within its bound,
/// then the feed from the number named while the connector's `from` and
/// `taken` lines are read.
///
/// A side connection (section 8.5.6) is the same over the side feed, and the
/// two replace nothing of each other.
pub(super) fn trace(
    service: &Arc<Service>,
    mut stream: UnixStream,
    at: At<'_>,
    version: u64,
    mut pending: Vec<u8>,
) {
    let bound = service.timing.send;
    let Ok(keep) = stream.try_clone() else {
        return;
    };
    if let Some(size) = service.trace_send_buffer {
        let _ = nix::sys::socket::setsockopt(&stream, nix::sys::socket::sockopt::SndBuf, &size);
    }
    // **One trace connection stands for each name** (sections 8.1 and 8.7):
    // every trace connection keeps its name's entry while it stands, a name
    // of no agent's too, so the newest replaces the older and the feed an
    // intake opens later reaches it. The entry of a name of no agent goes
    // when its connection does (`Standing`).
    let Some(numbers) = service.numbers(at) else {
        return;
    };
    let generation = {
        let mut agents = service.lock_agents();
        let trace = agents
            .entry(at.agent.to_string())
            .or_default()
            .feed_mut(at.which);
        // The entry may have gone since the number was read, with the last
        // connection of a name of no agent: this one keeps the number it
        // names.
        if at.which == Which::Side {
            trace
                .instance
                .get_or_insert_with(|| numbers.instance.clone());
        }
        trace.generation += 1;
        // **The older closes after the line in hand** (section 8.5.3, every
        // line written whole): only its reading side is shut here, so its
        // reader ends, and its writer closes between lines.
        if let Some((_, older)) = trace.reader.replace((trace.generation, keep)) {
            let _ = older.shutdown(std::net::Shutdown::Read);
        }
        trace.generation
    };
    let _standing = Standing {
        service,
        at,
        generation,
    };
    service.changed.notify_all();
    if send_within(&mut stream, &numbers.open_line(version), bound).is_err() {
        return;
    }
    let opened = Instant::now();
    let malformed = |stream: UnixStream, detail: &str| {
        refuse_within(stream, Refusal::new("ask_malformed", detail), bound);
    };
    let first = match read_line(
        &mut stream,
        &mut pending,
        Some(opened + service.timing.trace_from),
    ) {
        Ok(line) => line,
        Err(LineError::Late) => return malformed(stream, "no from within 10 seconds of open"),
        Err(LineError::TooLong) => return malformed(stream, "the line is past 4096 bytes"),
        Err(LineError::Closed) => return,
    };
    let Some(Line::From(from)) = judge_trace_line(&first) else {
        return malformed(stream, "the first line is not a from");
    };
    if from > service.next_line(at) {
        return malformed(stream, "the from is above the next line's number");
    }
    let _ = stream.set_read_timeout(None);
    let Ok(out) = stream.try_clone() else {
        return;
    };
    let conn = Arc::new(Conn {
        place: Mutex::new(Place {
            cursor: from,
            highest: 0,
            ended: false,
            rested: false,
        }),
        out: Mutex::new(out),
    });
    let sender = {
        let (service, conn, agent) = (Arc::clone(service), Arc::clone(&conn), at.agent.to_string());
        let which = at.which;
        std::thread::Builder::new()
            .name("trace-sender".into())
            .spawn(move || {
                let at = At {
                    agent: &agent,
                    which,
                };
                send_feed(&service, &conn, at, generation);
            })
    };
    if sender.is_err() {
        return;
    }
    let refusal = loop {
        let line = match read_line(&mut stream, &mut pending, None) {
            Ok(line) => line,
            Err(LineError::TooLong) => break Some("the line is past 4096 bytes"),
            Err(_) => break None,
        };
        match judge_trace_line(&line) {
            Some(Line::From(n)) => {
                if n > service.next_line(at) {
                    break Some("the from is above the next line's number");
                }
                // **Under the agents lock** (CodeRabbit on #844): the sender
                // reads the cursor and waits under it, so a write between its
                // read and its wait would lose the wake below.
                let _agents = service.lock_agents();
                // A `from` that leaves nothing to send is answered by an
                // `idle`, and as soon as a line would be.
                let mut place = conn.place.lock().unwrap_or_else(|p| p.into_inner());
                place.cursor = n;
                place.rested = false;
            }
            Some(Line::Taken(n)) => {
                if !service.taken(at, &conn, n) {
                    break Some("the taken is above the highest line sent");
                }
            }
            None => break Some("the line is not a from or a taken"),
        }
        service.changed.notify_all();
    };
    // The writer taken first, so a line the sender has in hand finishes,
    // within the send's bound, before the refusal or the close.
    let mut out = conn.out.lock().unwrap_or_else(|p| p.into_inner());
    // Under the agents lock, as the cursor is. The sender takes the writer
    // only with the agents lock let go, so this order cannot deadlock.
    {
        let _agents = service.lock_agents();
        conn.place.lock().unwrap_or_else(|p| p.into_inner()).ended = true;
    }
    if let Some(detail) = refusal {
        let _ = send_within(
            &mut out,
            &Refusal::new("ask_malformed", detail).line(),
            bound,
        );
    }
    let _ = out.shutdown(std::net::Shutdown::Both);
    drop(out);
    service.changed.notify_all();
}

/// **A trace connection standing**: as it ends, its name's entry goes where
/// the connection was all the entry held (no newer connection, no feed, no
/// intake, no run, no control or log connection counted) and its name is no
/// agent's, as `with_agent` keeps none.
struct Standing<'a> {
    service: &'a Service,
    at: At<'a>,
    generation: u64,
}

impl Drop for Standing<'_> {
    fn drop(&mut self) {
        let mut agents = self.service.lock_agents();
        // **The connection's own socket is let go with it** (CodeRabbit on
        // #844): the clone kept to close it on a replacement would otherwise
        // hold its descriptor until the next connection or the service's
        // end. A newer connection's is not this one's to clear.
        let At { agent, which } = self.at;
        if let Some(t) = agents.get_mut(agent).map(|a| a.feed_mut(which))
            && t.reader
                .as_ref()
                .is_some_and(|(g, _)| *g == self.generation)
        {
            t.reader = None;
        }
        let last = agents.get(agent).is_some_and(|a| {
            a.feed(which).generation == self.generation
                && [&a.trace, &a.side].into_iter().all(|t| {
                    t.reader.is_none() && t.feed.is_none() && t.intake.is_none() && !t.opening
                })
                && a.standing.is_empty()
                && a.ended.is_none()
                && a.control == 0
                && a.log_generation == 0
        });
        if last && !self.service.agent_exists(agent) {
            agents.remove(agent);
        }
    }
}

impl Service {
    /// The number the agent's next line takes: 1 where it has no feed.
    fn next_line(&self, at: At<'_>) -> u64 {
        let agents = self.lock_agents();
        agents
            .get(at.agent)
            .and_then(|a| a.feed(at.which).feed.as_ref())
            .map_or(1, |f| f.next)
    }

    /// **A `taken`** (section 8.5.3): every line through `n` let go, the
    /// agent's and not the connection's. One at or below the last taken is
    /// ignored; one above the highest line sent on this connection is false.
    fn taken(&self, at: At<'_>, conn: &Conn, n: u64) -> bool {
        let mut agents = self.lock_agents();
        let highest = conn.place.lock().unwrap_or_else(|p| p.into_inner()).highest;
        if n > highest {
            return false;
        }
        if let Some(trace) = agents.get_mut(at.agent).map(|a| a.feed_mut(at.which))
            && let Some(feed) = trace.feed.as_mut()
        {
            feed.free_through(n);
            Service::go_if_room(trace);
        }
        true
    }
}

/// What the sender writes next.
enum Next {
    Line(Arc<Vec<u8>>),
    Said(String),
    Done,
}

/// **The feed sent** from the connection's place: each line held from there,
/// whole within the send's bound, `gone` first where the place is below the
/// oldest line held, and `idle` after [`EARLY_IDLE`] with nothing sent, then
/// every 5 seconds for as long as nothing is.
fn send_feed(service: &Service, conn: &Conn, at: At<'_>, generation: u64) {
    let bound = service.timing.send;
    let mut last = Instant::now();
    loop {
        let next = {
            let mut agents = service.lock_agents();
            loop {
                let trace = agents.get(at.agent).map(|a| a.feed(at.which));
                let mine = trace.is_some_and(|t| t.generation == generation);
                let mut place = conn.place.lock().unwrap_or_else(|p| p.into_inner());
                if !mine || place.ended {
                    break Next::Done;
                }
                let feed = trace.and_then(|t| t.feed.as_ref());
                let (oldest, next) = feed.map_or((1, 1), |f| (f.oldest(), f.next));
                if place.cursor < oldest {
                    place.cursor = oldest;
                    place.rested = false;
                    break Next::Said(message("gone", &[("oldest", oldest.to_string())]));
                }
                if place.cursor < next
                    && let Some(feed) = feed
                {
                    let n = place.cursor;
                    place.cursor += 1;
                    place.highest = place.highest.max(n);
                    place.rested = false;
                    break Next::Line(Arc::clone(&feed.held[(n - oldest) as usize]));
                }
                let quiet = if place.rested {
                    service.timing.idle
                } else {
                    service.timing.early_idle
                };
                let left = quiet.saturating_sub(last.elapsed());
                if left.is_zero() {
                    place.rested = true;
                    break Next::Said(message("idle", &[("next", next.to_string())]));
                }
                drop(place);
                agents = service.wait_changed(agents, left);
            }
        };
        let mut out = conn.out.lock().unwrap_or_else(|p| p.into_inner());
        let sent = match &next {
            // **A sender that ends closes its connection**, so the connector
            // reads the close rather than a silence.
            Next::Done => {
                let _ = out.shutdown(std::net::Shutdown::Both);
                return;
            }
            Next::Line(line) => write_within(&mut out, line, bound),
            Next::Said(line) => send_within(&mut out, line, bound),
        };
        drop(out);
        if sent.is_err() {
            conn.place.lock().unwrap_or_else(|p| p.into_inner()).ended = true;
            return;
        }
        last = Instant::now();
    }
}

/// What a test reads of an agent's feed: the next line's number, the bytes
/// held, and the worker's lines dropped since the last kept.
#[cfg(test)]
pub(super) struct Seen {
    pub(super) next: u64,
    pub(super) held_bytes: u64,
    pub(super) dropped: u64,
    pub(super) intake: bool,
    pub(super) met_standing: u64,
    /// The bytes of the `gap` line the next kept line brings, at the number
    /// it takes; 0 where none is owed.
    pub(super) gap_line: u64,
    /// Whether a trace connection's socket is kept for its replacement.
    pub(super) reader: bool,
}

#[cfg(test)]
impl Service {
    pub(super) fn seen(&self, agent: &str) -> Seen {
        self.seen_at(At {
            agent,
            which: Which::Own,
        })
    }

    pub(super) fn seen_at(&self, at: At<'_>) -> Seen {
        let agents = self.lock_agents();
        let trace = agents.get(at.agent).map(|a| a.feed(at.which));
        let feed = trace.and_then(|t| t.feed.as_ref());
        Seen {
            next: feed.map_or(1, |f| f.next),
            held_bytes: feed.map_or(0, |f| f.held_bytes),
            dropped: trace
                .and_then(|t| t.intake.as_ref())
                .map_or(0, |i| i.dropped.0),
            intake: trace.is_some_and(|t| t.intake.is_some()),
            met_standing: trace.map_or(0, |t| t.met_standing),
            gap_line: trace
                .and_then(|t| t.intake.as_ref())
                .filter(|i| i.dropped.0 > 0)
                .map_or(0, |i| {
                    let gap = member(
                        "gap",
                        &object(&[
                            ("lines", i.dropped.0.to_string()),
                            ("bytes", i.dropped.1.to_string()),
                        ]),
                    );
                    line_bytes(feed.map_or(1, |f| f.next).to_string().len(), gap.len())
                }),
            reader: trace.is_some_and(|t| t.reader.is_some()),
        }
    }

    /// Stands an intake of the agent between its `open` and its run, or ends
    /// that window, as the intake does under the lock.
    pub(super) fn set_opening(&self, agent: &str, opening: bool) {
        self.lock_agents()
            .entry(agent.to_string())
            .or_default()
            .trace
            .opening = opening;
        self.changed.notify_all();
    }
}

#[cfg(test)]
pub(super) fn utc_for_test(ms: u64) -> String {
    utc(ms)
}
