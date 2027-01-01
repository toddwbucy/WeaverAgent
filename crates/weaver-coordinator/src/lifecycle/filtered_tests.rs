//! Test-only: when the harness asks what the operator's rules landed, per
//! `weaver-coordinator-Spec` section 4 (`state-management-spec-16` TF-RECORD):
//! after a serving turn's close is sent and before the next frame is taken,
//! and in every leave before its `snapshot` ask. The last test is an
//! instrument that runs the whole path through the state member's own binary.

use super::seated::{Entered, RECALL, SHAPE, Seating, enter_over};
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsFd;

/// What a rule on `turn.started` has the enter carry.
fn carried() -> Vec<weaver_types::ElectedKindConfig> {
    vec![weaver_types::ElectedKindConfig {
        kind: "turn.started".into(),
        paths: vec!["request".into()],
    }]
}

/// The members of an answer naming one landed row.
const ONE_ROW: &str =
    r#""through":4,"outcomes":[{"n":1,"sequence":4,"rule":"chat_turns","row":7}]"#;

/// Each event's kind, in the record's order.
fn kinds(events: &[serde_json::Value]) -> Vec<&str> {
    events
        .iter()
        .map(|event| event["kind"].as_str().expect("a kind"))
        .collect()
}

/// A gate peer's second handle, set once the run stands.
type Dialer = std::sync::Arc<std::sync::Mutex<Option<OwnedFd>>>;

/// The seated run against a member that answers each `filtered` ask with
/// [`ONE_ROW`], logging every ask it heard with the kind of the last
/// distillate before it and whether the dialer's answer stood sent.
type Heard = std::sync::Arc<std::sync::Mutex<Vec<(String, bool)>>>;

fn seated_with_rules(carried: Vec<weaver_types::ElectedKindConfig>) -> (Entered, Heard) {
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let heard: Heard = Default::default();
    let dialer: Dialer = Default::default();
    let (log, gate) = (heard.clone(), dialer.clone());
    std::thread::spawn(move || {
        let mut answers = far.try_clone().expect("clone");
        let mut last = String::new();
        for line in BufReader::new(far).lines().map_while(Result::ok) {
            let answer = if line.starts_with(r#"{"envelope""#) {
                let frame: serde_json::Value = serde_json::from_str(&line).expect("a distillate");
                last = frame["envelope"]["kind"]
                    .as_str()
                    .expect("a kind")
                    .to_string();
                continue;
            } else if let Some(answer) = filtered_answer(&line, ONE_ROW) {
                let answered = gate
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|gate| readable(gate.as_fd()));
                log.lock().unwrap().push((last.clone(), answered));
                answer
            } else if line.starts_with(r#"{"ask":{"grants""#) {
                r#"{"answer":{"grants":{"surface":[]}}}"#.to_string()
            } else if line.starts_with(r#"{"ask":{"identity""#) {
                KARL_IDENTITY.to_string()
            } else if line.starts_with(r#"{"ask":{"restored""#) {
                EMPTY_RESTORED.to_string()
            } else if line.starts_with(r#"{"ask":{"shape""#) {
                SHAPE.to_string()
            } else if line.starts_with(r#"{"ask":{"recall""#) {
                RECALL.to_string()
            } else {
                continue;
            };
            if writeln!(
                answers,
                "{}",
                crate::replay::tests::numbered(&line, &answer)
            )
            .is_err()
            {
                break;
            }
        }
    });
    let entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        all_kinds: true,
        carried,
        ..Seating::default()
    });
    *dialer.lock().unwrap() = Some(
        entered
            .gate
            .as_fd()
            .try_clone_to_owned()
            .expect("a second handle on the gate's end"),
    );
    (entered, heard)
}

/// Whether something waits to be read, now.
fn readable(fd: std::os::fd::BorrowedFd<'_>) -> bool {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    let mut fds = [PollFd::new(fd, PollFlags::POLLIN)];
    poll(&mut fds, PollTimeout::ZERO).is_ok_and(|ready| ready > 0)
}

/// **A serving turn's outcomes are asked for once its close is authored and
/// sent, and recorded before the next frame is taken** (TF-RECORD): the
/// member hears one ask a turn, behind the turn's `turn.closed` distillate and
/// with the dialer's answer standing, and the record holds one
/// `state.filtered` after the first turn's close and before the second turn's
/// start, turnless. A frame refused before a turn opened asks nothing.
///
/// Perturbations: ask before the close is sent, and the answer does not
/// stand; drop the ask after a turn, and no record holds one; ask after every
/// frame, and the refused one is heard.
#[test]
fn a_turns_outcomes_are_recorded_before_the_next_frame_is_served() {
    let (mut entered, heard) = seated_with_rules(carried());
    entered.turn(1, "one");
    entered.turn(2, "two");
    let after_two_turns = vec![("turn.closed".to_string(), true); 2];
    assert_eq!(*heard.lock().unwrap(), after_two_turns);

    // A line that is no request is refused, no turn opened.
    entered
        .gate
        .send(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Gate,
                ordinal: 3,
            },
            position: Position::Open,
            payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(b"{}")),
        })
        .expect("the frame sends");
    entered
        .harness
        .serve_gate_wake(&mut None)
        .expect("the wake serves");
    entered.gate.recv().expect("the refusal returns");
    assert_eq!(*heard.lock().unwrap(), after_two_turns);

    let events = entered.events();
    let bracketed: Vec<&str> = kinds(&events)
        .into_iter()
        .filter(|kind| ["turn.started", "turn.closed", "state.filtered"].contains(kind))
        .collect();
    assert_eq!(
        bracketed,
        [
            "turn.started",
            "turn.closed",
            "state.filtered",
            "turn.started",
            "turn.closed"
        ],
        "the second answer holds nothing new"
    );
    let filtered = events
        .iter()
        .find(|event| event["kind"] == "state.filtered")
        .expect("one stands");
    assert!(filtered.get("turn").is_none(), "{filtered}");
    assert_eq!(
        filtered["payload"],
        serde_json::json!({"through":"4","outcomes":[
            {"n":1,"sequence":"4","rule":"chat_turns","row":7}]})
    );
}

/// **An agent with no filter rule laid is asked nothing and writes no
/// `state.filtered`** (TF-RECORD, on the operator's approval of 2026-12-24),
/// over several turns and in the leave that ends the run.
///
/// Perturbation: ask whatever the election carries, and the member hears one
/// ask a turn and one in the leave, and the record holds the kind.
#[test]
fn an_agent_with_no_rule_records_no_outcomes_over_turns_or_in_a_leave() {
    let (mut entered, heard) = seated_with_rules(Vec::new());
    for ordinal in 1..=4 {
        entered.turn(ordinal, "again");
    }
    assert!(heard.lock().unwrap().is_empty());
    let events = entered.events();
    let kinds_seen = kinds(&events);
    let closed = kinds_seen.iter().filter(|kind| **kind == "turn.closed");
    assert_eq!(closed.count(), 4, "{kinds_seen:?}");
    assert!(!kinds_seen.contains(&"state.filtered"), "{kinds_seen:?}");

    let (events, _, read, _, _) = enter_against_a_member_filtering(
        None,
        false,
        EMPTY_RESTORED,
        KARL_IDENTITY,
        LeaveMode::Directive {
            forced: false,
            finished: true,
        },
        None,
    );
    let asked = |ask: &str| read.iter().any(|line| line.starts_with(ask));
    assert!(asked(r#"{"ask":{"snapshot""#), "the leave ran: {read:?}");
    assert!(!asked(r#"{"ask":"filtered""#), "{read:?}");
    assert!(kinds(&events).contains(&"unload"));
    assert!(!kinds(&events).contains(&"state.filtered"));
}

/// **Every leave asks, after its gate is lowered and before its `snapshot`
/// ask** (TF-RECORD, `weaver-coordinator-Spec` section 4): a graceful leave, a
/// forced one and a load's rollback, which takes no save point, each send one
/// ask, and its record stands before `save_point` and `unload`. A diagnostic
/// run records no trace and asks nothing.
///
/// Perturbations: drop the leave's ask, and no row hears it; ask after the
/// save point, and the order fails; skip it under a rollback, and its row
/// fails.
#[test]
fn every_leave_records_what_the_rules_landed_before_its_save_point() {
    let left = |diagnostic, mode| {
        let (events, _, read, _, _) = enter_against_a_member_filtering(
            None,
            diagnostic,
            EMPTY_RESTORED,
            KARL_IDENTITY,
            mode,
            Some(ONE_ROW),
        );
        (events, read)
    };
    for (row, mode, saves) in [
        (
            "graceful",
            LeaveMode::Directive {
                forced: false,
                finished: true,
            },
            true,
        ),
        (
            "forced",
            LeaveMode::Directive {
                forced: true,
                finished: true,
            },
            true,
        ),
        ("rollback", LeaveMode::Rollback, false),
    ] {
        let (events, read) = left(false, mode);
        let at = |needle: &str| read.iter().position(|line| line.contains(needle));
        let asks = read
            .iter()
            .filter(|line| line.starts_with(r#"{"ask":"filtered""#))
            .count();
        assert_eq!(asks, 1, "{row}: {read:?}");
        let asked = at(r#"{"ask":"filtered""#).expect("asked");
        assert!(at("<gate lowered>").expect("lowered") < asked, "{row}");
        assert_eq!(at(r#"{"ask":{"snapshot""#).is_some(), saves, "{row}");
        if let Some(snapshot) = at(r#"{"ask":{"snapshot""#) {
            assert!(asked < snapshot, "{row}: {read:?}");
        }
        let kinds = kinds(&events);
        let filtered = kinds
            .iter()
            .position(|kind| *kind == "state.filtered")
            .unwrap_or_else(|| panic!("{row}: {kinds:?}"));
        assert_eq!(events[filtered]["payload"]["outcomes"][0]["row"], 7);
        for later in ["save_point", "unload"] {
            if let Some(later) = kinds.iter().position(|kind| *kind == later) {
                assert!(filtered < later, "{row}: {kinds:?}");
            }
        }
    }
    let (_, read) = left(
        true,
        LeaveMode::Directive {
            forced: true,
            finished: true,
        },
    );
    assert!(
        !read
            .iter()
            .any(|line| line.starts_with(r#"{"ask":"filtered""#)),
        "{read:?}"
    );
}

/// One turn served while a graceful leave is held.
fn turn_under_a_leave(entered: &mut Entered) {
    use crate::lifecycle_table::{Leave, LeaveProgress, LeaveStep};
    let (connection, _admin) = OrganChannel::pair().expect("leave pair");
    let ChannelState::Entered(run) = &mut entered.harness.state else {
        panic!("the run stands");
    };
    run.leave = Some(PendingLeave {
        connection,
        exchange: test_exchange(),
        cause: weaver_types::Cause { uid: 1000 },
        rollback: false,
        forced_by: None,
        progress: LeaveProgress {
            directed: Leave::Graceful,
            leave: Leave::Graceful,
            step: LeaveStep::Draining,
        },
        drain_deadline: None,
        joins: Vec::new(),
    });
    entered
        .harness
        .serve_turn(
            ExchangeId {
                opener: Opener::Gate,
                ordinal: 1,
            },
            weaver_types::TurnFrame::carry(b"{\"text\":\"one\"}"),
            &mut None,
        )
        .expect("the turn serves");
}

/// **A turn that holds a leave leaves its ask to that leave**
/// (`weaver-coordinator-Spec` section 4): the turn runs and closes and the member
/// hears no ask after it, the leave that follows asking for its lines.
///
/// Perturbation: ask after such a turn too, and the member hears it, a silent
/// one costing the leave two waits.
#[test]
fn a_turn_that_holds_a_leave_asks_nothing_itself() {
    let (mut entered, heard) = seated_with_rules(carried());
    turn_under_a_leave(&mut entered);
    assert!(kinds(&entered.events()).contains(&"turn.closed"));
    assert!(heard.lock().unwrap().is_empty());
}

/// The schema the instrument lays: a rule on each turn's start and one on a
/// turnless `fault`, each into its own table, and the named query that reads
/// the first back.
fn instrument_schema() -> String {
    let table = |name: &str, columns: &str| {
        format!(
            "[[table]]\nname = \"{name}\"\nkey = \"id\"\ncolumn = [\n\
             {{ name = \"id\", type = \"integer\", required = true }},\n\
             {{ name = \"event_run\", type = \"text\", required = true }},\n\
             {{ name = \"event_sequence\", type = \"text\", required = true }},\n\
             {{ name = \"origin\", type = \"text\", required = true }},\n{columns}]\n"
        )
    };
    [
        "[election]\nall-kinds = false\nkeys = []\n".to_string(),
        table(
            "turns",
            "{ name = \"request\", type = \"text\", required = true },\n\
             { name = \"turn\", type = \"text\", required = false },\n",
        ),
        table(
            "faults",
            "{ name = \"turn\", type = \"text\", required = false },\n",
        ),
        "[[rule]]\nname = \"seen_turns\"\nkind = \"turn.started\"\ntable = \"turns\"\nmatch = []\n\
         copy = [{ column = \"request\", path = \"request\" }, \
         { column = \"turn\", path = \"envelope.turn\" }]\n"
            .to_string(),
        "[[rule]]\nname = \"seen_faults\"\nkind = \"fault\"\ntable = \"faults\"\nmatch = []\n\
         copy = [{ column = \"turn\", path = \"envelope.turn\" }]\n"
            .to_string(),
        "[[query]]\nname = \"turns\"\nsql = \"SELECT id, request, event_run, event_sequence, \
         origin FROM turns ORDER BY id\"\n"
            .to_string(),
    ]
    .concat()
}

/// The instrument's loop: it reads the rule's table by its named query, then
/// answers the request.
const QUERYING: &str = "def on_turn(board, text):\n    \
     board.query(\"turns\", {})\n    \
     board.turn([{\"role\": \"user\", \"content\": [{\"type\": \"text\", \"text\": text}]}])\n";

/// The state member's own binary, over `territory`, its end of the seam at
/// descriptor 3 as admin's start step places it.
pub(super) fn start_member(territory: &std::path::Path, end: OwnedFd) -> std::process::Child {
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    let binary = std::env::var_os("WEAVER_STATE_BIN").map_or_else(
        || {
            // target/<profile>/deps/<test> -> target/<profile>/weaver-state
            let exe = std::env::current_exe().expect("the test names itself");
            exe.parent()
                .and_then(std::path::Path::parent)
                .expect("a target directory")
                .join("weaver-state")
        },
        std::path::PathBuf::from,
    );
    let raw = end.as_raw_fd();
    let mut command = std::process::Command::new(binary);
    command
        .arg(territory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null());
    // SAFETY: dup2 and fcntl are async-signal-safe, run between fork and exec,
    // and `end` outlives the spawn.
    unsafe {
        command.pre_exec(move || {
            let placed = if raw == 3 {
                nix::libc::fcntl(3, nix::libc::F_SETFD, 0)
            } else {
                nix::libc::dup2(raw, 3)
            };
            if placed == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn().expect("the member starts")
}

/// **The trace filter end to end, through the state member's own binary and
/// the recorder's own tee** (`state-management-spec-16` sections 2 to 6): the
/// enter hands the member a laid schema and names what its rules read; each
/// turn's `turn.started` lands one row; `state.filtered` names that row by its
/// key and its event by sequence after the turn's close; the loop's named
/// query reads the row back holding `origin` `filter`, and its `loop.ask` is
/// recorded `external`. Then a turnless `fault` stands after the last turn,
/// and a forced leave records its outcome before its save point. Every outcome
/// is recorded once, numbered from 1.
///
/// It prints one ask's round trip and each `state.filtered` line, for what
/// they cost.
///
/// **An instrument, not a gate**: it needs the member's binary beside this
/// test's target directory (`cargo build -p weaver-state --locked`, the
/// default `sqlite` engine; the no-engine gate overwrites that binary), or
/// named by `WEAVER_STATE_BIN`. Run it with `cargo test -p weaver-coordinator
/// --lib --locked -- --ignored the_rules_run`.
#[test]
#[ignore = "an instrument: needs the weaver-state binary built beside it"]
fn the_rules_run_through_the_real_member() {
    let tag = format!("weaver-filter-instrument-{}", std::process::id());
    let scratch = crate::scratch::dir(tag);
    let territory = scratch.0.join("territory");
    std::fs::create_dir_all(&territory).expect("a territory");
    let wires = scratch.0.join("querying.py");
    std::fs::write(&wires, QUERYING).expect("the wires");
    let schema = instrument_schema();
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut member = start_member(&territory, OwnedFd::from(far));
    let election = |kind: &str, paths: &[&str]| weaver_types::ElectedKindConfig {
        kind: kind.into(),
        paths: paths.iter().map(|path| path.to_string()).collect(),
    };
    let mut entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        wires: Some(&wires),
        // What `SchemaFile::carried` resolves of the schema above, which this
        // crate does not parse.
        carried: vec![
            election("turn.started", &["request"]),
            election("fault", &[]),
        ],
        schema: Some(schema.as_bytes()),
        ..Seating::default()
    });
    entered.turn(1, "one");
    entered.turn(2, "two");

    // A turnless line of a kind a rule names, after the last turn.
    if let ChannelState::Entered(run) = &mut entered.harness.state {
        let asked = std::time::Instant::now();
        run.state
            .as_mut()
            .expect("a member stands")
            .ask_filtered("r-1", 90, 0)
            .expect("the member answers");
        eprintln!("one filtered ask took {:?}", asked.elapsed());
        run.author
            .author_fault(
                &mut run.recorder,
                Subsystem::Coordinator,
                None,
                &crate::authorship::harness_report(
                    weaver_types::FaultCase::OrganDeathObserved,
                    "{\"organ\":\"test\"}",
                ),
            )
            .expect("the fault is recorded");
        run.gate = None;
    }
    let (connection, admin) = OrganChannel::pair().expect("leave pair");
    let admin = admin.into_channel();
    entered
        .harness
        .dispatch_on(
            &connection,
            test_exchange(),
            LifecycleDirective::Leave {
                cause: weaver_types::Cause { uid: 1000 },
                forced: true,
                rollback: false,
            },
            None,
            None,
        )
        .expect("the leave dispatches");
    let left = admin.recv().expect("the leave answers").payload;
    assert!(
        matches!(
            left,
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: Some(_),
                ..
            })
        ),
        "{left:?}"
    );
    let events = entered.events();
    drop(entered);
    member.wait().expect("the member ends with the seam");

    let of = |kind: &str| -> Vec<&serde_json::Value> {
        events
            .iter()
            .filter(|event| event["kind"] == kind)
            .collect()
    };
    let started: Vec<&serde_json::Value> =
        of("turn.started").iter().map(|e| &e["sequence"]).collect();
    for event in of("state.filtered") {
        eprintln!("{} bytes: {event}", event.to_string().len() + 1);
    }
    let fault = of("fault")
        .into_iter()
        .find(|event| event["payload"].to_string().contains("test"))
        .expect("the fault stands");
    let outcomes: Vec<serde_json::Value> = of("state.filtered")
        .iter()
        .flat_map(|event| {
            event["payload"]["outcomes"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        outcomes,
        [
            serde_json::json!({"n":1,"sequence":started[0],"rule":"seen_turns","row":1}),
            serde_json::json!({"n":2,"sequence":started[1],"rule":"seen_turns","row":2}),
            serde_json::json!({"n":3,"sequence":fault["sequence"],"rule":"seen_faults","row":1}),
        ]
    );
    let kinds = kinds(&events);
    let last = |kind: &str| kinds.iter().rposition(|k| *k == kind).expect("stands");
    assert!(last("state.filtered") < last("save_point"), "{kinds:?}");

    let query = of("loop.ask")
        .into_iter()
        .rfind(|event| event["payload"]["ask"] == "query")
        .expect("the loop asked its query");
    assert_eq!(query["payload"]["origin"], "external");
    assert_eq!(
        query["payload"]["value"]["rows"],
        serde_json::json!([
            [1, "one", "r-1", started[0], "filter"],
            [2, "two", "r-1", started[1], "filter"]
        ]),
        "each row names its event"
    );
}

/// **The tee and the member's own binary part a frame by one byte alike**
/// (`state-management-spec-16` TF-CARRY and TF-BOUND): over the real tee and
/// a socket of the default buffer, a line whose envelope and elected pairs are
/// 196,608 bytes with the newline carries the rule's copy, and its row lands. A
/// byte longer the tee adds and names nothing, the member refuses the row
/// `row-too-large`, and the tee stands after both. The copy's column is
/// required, so a row lands only where the copy crossed.
///
/// Perturbation: let the tee add nothing at the bound itself, and the first row
/// is refused `missing-member`.
///
/// **An instrument, not a gate**, run as [`the_rules_run_through_the_real_member`]
/// is, by `--ignored the_real_member_tells`.
#[test]
#[ignore = "an instrument: needs the weaver-state binary built beside it"]
fn the_real_member_tells_a_frame_past_the_bound_by_its_length() {
    let tag = format!("weaver-filter-bound-{}", std::process::id());
    let scratch = crate::scratch::dir(tag);
    let territory = scratch.0.join("territory");
    std::fs::create_dir_all(&territory).expect("a territory");
    let schema = [
        "[election]\nall-kinds = false\n\
         keys = [{ kind = \"message.user\", paths = [\"big\"] }]\n",
        "[[table]]\nname = \"tags\"\nkey = \"id\"\ncolumn = [\n\
         { name = \"id\", type = \"integer\", required = true },\n\
         { name = \"event_run\", type = \"text\", required = true },\n\
         { name = \"event_sequence\", type = \"text\", required = true },\n\
         { name = \"origin\", type = \"text\", required = true },\n\
         { name = \"tag\", type = \"text\", required = true },\n]\n",
        "[[rule]]\nname = \"tags\"\nkind = \"message.user\"\ntable = \"tags\"\nmatch = []\n\
         copy = [{ column = \"tag\", path = \"tag\" }]\n",
    ]
    .concat();
    let kind = |path: &str| {
        vec![weaver_trace::ElectedKind {
            kind: "message.user".into(),
            paths: vec![path.into()],
        }]
    };
    let own = weaver_trace::Election {
        all_kinds: false,
        keys: kind("big"),
        carried: Vec::new(),
    };
    let election = weaver_trace::Election {
        carried: kind("tag"),
        ..own.clone()
    };
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut member = start_member(&territory, OwnedFd::from(far));
    let mut asks = near.try_clone().expect("clone");
    let mut answers = BufReader::new(near.try_clone().expect("clone"));
    let mut tee = weaver_trace::Tee::open(
        near,
        "s-1".into(),
        election,
        Some(weaver_trace::LaidSchema {
            sha256: {
                use sha2::Digest;
                format!("{:x}", sha2::Sha256::digest(schema.as_bytes()))
            },
            bytes: schema,
        }),
    )
    .expect("the opener is sent");
    let bound = weaver_trace::CARRYING_ELECTED_BOUND;
    for (n, length, told) in [
        (1, bound, r#"{"n":1,"sequence":1,"rule":"tags","row":1}"#),
        (
            2,
            bound + 1,
            r#"{"n":2,"sequence":2,"rule":"tags","refused":"row-too-large"}"#,
        ),
    ] {
        let line = |big: usize| {
            format!(
                concat!(
                    r#"{{"session":"s-1","run":"r-1","turn":"t-1","kind":"message.user","#,
                    r#""sequence":"{}","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"1","#,
                    r#""payload":{{"big":"{}","tag":"t"}}}}"#
                ),
                n,
                "x".repeat(big)
            )
        };
        let bare = weaver_trace::distill(&line(0), &own)
            .expect("crosses")
            .len();
        let line = line(length - bare);
        assert_eq!(
            weaver_trace::distill(&line, &own).expect("crosses").len(),
            length
        );
        assert!(tee.feed(&line), "the tee stands after {length} bytes");
        writeln!(
            asks,
            "{{\"ask\":\"filtered\",\"run\":\"r-1\",\"ordinal\":{n},\"acknowledged\":{}}}",
            n - 1
        )
        .expect("the ask is sent");
        // The seam's handles share the nonblocking mode the tee set.
        let waited = std::time::Instant::now();
        let mut answer = Vec::new();
        while let Err(error) = answers.read_until(b'\n', &mut answer) {
            assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
            assert!(
                waited.elapsed().as_secs() < 10,
                "the member does not answer"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let answer = String::from_utf8(answer).expect("text");
        assert_eq!(
            answer.trim_end(),
            format!(
                r#"{{"answer":{{"filtered":{{"ordinal":{n},"through":{n},"outcomes":[{told}]}}}}}}"#
            )
        );
    }
    drop((tee, asks, answers));
    member.wait().expect("the member ends with the seam");
}

/// The `state_lost` faults on a record, each its whole payload.
fn state_lost(events: &[serde_json::Value]) -> Vec<&serde_json::Value> {
    events
        .iter()
        .filter(|event| event["kind"] == "fault" && event["payload"]["case"] == "state_lost")
        .collect()
}

/// A member that answers what an enter and a chat turn ask of it: the harness's
/// end of its seam, and a handle that ends it.
fn answering_member() -> (
    std::os::unix::net::UnixStream,
    std::os::unix::net::UnixStream,
) {
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let alive = far.try_clone().expect("clone");
    std::thread::spawn(move || {
        let mut answers = far.try_clone().expect("clone");
        for line in BufReader::new(far).lines().map_while(Result::ok) {
            let answer = if line.starts_with(r#"{"ask":{"grants""#) {
                r#"{"answer":{"grants":{"surface":[]}}}"#
            } else if line.starts_with(r#"{"ask":{"identity""#) {
                KARL_IDENTITY
            } else if line.starts_with(r#"{"ask":{"restored""#) {
                EMPTY_RESTORED
            } else if line.starts_with(r#"{"ask":{"shape""#) {
                SHAPE
            } else if line.starts_with(r#"{"ask":{"recall""#) {
                RECALL
            } else {
                continue;
            };
            if writeln!(answers, "{}", crate::replay::tests::numbered(&line, answer)).is_err() {
                break;
            }
        }
    });
    (near, alive)
}

/// **A state that stopped growing is said once a run, after a turn's close**
/// (`weaver-coordinator-Spec` section 4, on the operator's approval of
/// 2026-12-28), by an agent with no filter rule laid: the member's end closes,
/// the next turn's first distillate loses the tee, and that turn's close is
/// followed by one turnless fault naming the first event that did not cross.
/// The dialer is answered as before, later turns say nothing more, and no save
/// point is taken for the rest of the run.
///
/// Perturbations: drop the report after a turn, and no fault stands; forget
/// that it was said, and a second stands.
#[test]
fn a_lost_tee_is_said_once_after_the_turn_that_met_it() {
    let (near, alive) = answering_member();
    let mut entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        all_kinds: true,
        ..Seating::default()
    });
    entered.turn(1, "one");
    assert!(state_lost(&entered.events()).is_empty(), "a healthy member");

    alive
        .shutdown(std::net::Shutdown::Both)
        .expect("the member goes");
    entered.turn(2, "two");
    entered.turn(3, "three");
    let ChannelState::Entered(run) = &mut entered.harness.state else {
        panic!("the run stands");
    };
    assert_eq!(
        take_save_point(run, None),
        Err(weaver_types::SavePointLeg::MemberDead),
        "no later run is restored from the short state"
    );
    let events = entered.events();
    assert!(!kinds(&events).contains(&"save_point"));
    let said = state_lost(&events);
    assert_eq!(said.len(), 1, "{:?}", kinds(&events));
    assert!(said[0].get("turn").is_none(), "{}", said[0]);
    let second = events
        .iter()
        .filter(|event| event["kind"] == "turn.started")
        .nth(1)
        .expect("the second turn");
    assert_eq!(
        said[0]["payload"],
        serde_json::json!({"case": "state_lost", "account": {
            "organ": "state", "lost": "tee", "first_missing": second["sequence"]}})
    );
    let at = |event: &serde_json::Value| {
        event["sequence"]
            .as_str()
            .and_then(|n| n.parse::<u64>().ok())
    };
    let closes: Vec<_> = events
        .iter()
        .filter(|event| event["kind"] == "turn.closed")
        .map(at)
        .collect();
    assert_eq!(closes.len(), 3, "every turn is served");
    assert!(closes[1] < at(said[0]) && at(said[0]) < closes[2]);
}

/// **A turn that holds a leave says its loss itself** (`weaver-coordinator-Spec`
/// section 4), so the fault follows the turn that met it and not the wind-down
/// turn the leave runs next.
///
/// Perturbation: leave it to the leave, and no fault stands after the turn.
#[test]
fn a_turn_that_holds_a_leave_says_the_loss_it_met() {
    let (near, alive) = answering_member();
    let mut entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        all_kinds: true,
        ..Seating::default()
    });
    alive
        .shutdown(std::net::Shutdown::Both)
        .expect("the member goes");
    turn_under_a_leave(&mut entered);
    let events = entered.events();
    assert_eq!(state_lost(&events).len(), 1, "{:?}", kinds(&events));
    let kinds = kinds(&events);
    assert_eq!(kinds[kinds.len() - 2..], ["turn.closed", "fault"]);
}

/// **A seam that died beside a standing tee is said too**, naming no first
/// event, and in a leave where no turn came after it; a healthy run and one
/// that stood no member say nothing.
///
/// Perturbations: read the tee alone, and the dead seam is silent; say it for
/// a run with no member, and the last part fails.
#[test]
fn a_dead_seam_is_said_and_a_run_without_a_member_says_nothing() {
    let (mut run, _spare, sink) = entered_run(None);
    report_state_lost(&mut run, |_| true);
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    near.set_nonblocking(true).expect("nonblocking");
    run.state = Some(crate::state::StateSeam::new(near));
    report_state_lost(&mut run, |_| true);
    drop(far);
    let seam = run.state.as_mut().expect("the seam");
    assert!(seam.ask_recall(None).is_none(), "nobody answers");
    report_state_lost(&mut run, |_| false);
    assert!(!run.state_lost_said, "no room, so it is said later");
    report_state_lost(&mut run, |_| true);
    report_state_lost(&mut run, |_| true);
    assert_eq!(
        take_save_point(&mut run, None),
        Err(weaver_types::SavePointLeg::MemberDead)
    );
    run.recorder.drain().expect("the record drains");
    let events: Vec<serde_json::Value> = crate::scratch::read_sink(&sink.0)
        .expect("the sink reads back")
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line parses"))
        .collect();
    let said = state_lost(&events);
    assert_eq!(said.len(), 1, "{:?}", kinds(&events));
    assert_eq!(
        said[0]["payload"]["account"],
        serde_json::json!({"organ": "state", "lost": "seam", "first_missing": null})
    );
}

/// **A leave says the loss no turn's close did** (`weaver-coordinator-Spec` section
/// 4), once and before its save point's refusal: a seam already dead, and a
/// member found dead by the save point's own ask. A rollback, whose run never
/// served, says nothing.
///
/// Perturbations: drop the report in the leave, and the first two are silent;
/// make it before the save point and on every leave, and the last two fail.
#[test]
fn a_leave_says_the_loss_no_turn_did() {
    for (dead_before, rollback, expected) in [(true, false, 1), (false, false, 1), (true, true, 0)]
    {
        let (near, alive) = answering_member();
        let mut entered = enter_over(Seating {
            state_end: Some(OwnedFd::from(near)),
            all_kinds: true,
            ..Seating::default()
        });
        entered.turn(1, "one");
        alive
            .shutdown(std::net::Shutdown::Both)
            .expect("the member goes");
        let ChannelState::Entered(run) = &mut entered.harness.state else {
            panic!("the run stands");
        };
        if dead_before {
            let seam = run.state.as_mut().expect("the seam");
            assert!(seam.ask_recall(None).is_none(), "nobody answers");
        }
        run.gate = None;
        let (connection, admin) = OrganChannel::pair().expect("leave pair");
        let admin = admin.into_channel();
        entered
            .harness
            .dispatch_on(
                &connection,
                test_exchange(),
                LifecycleDirective::Leave {
                    cause: weaver_types::Cause { uid: 1000 },
                    forced: true,
                    rollback,
                },
                None,
                None,
            )
            .expect("the leave dispatches");
        assert!(matches!(
            admin.recv().expect("the leave answers").payload,
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: None,
                ..
            })
        ));
        let events = entered.events();
        let said = state_lost(&events);
        let kinds = kinds(&events);
        let case = format!("{dead_before} {rollback}: {kinds:?}");
        assert_eq!(said.len(), expected, "{case}");
        if expected == 1 {
            assert_eq!(said[0]["payload"]["account"]["lost"], "seam", "{case}");
            let at = |wanted: &dyn Fn(&serde_json::Value) -> bool| {
                events.iter().position(wanted).expect("stands")
            };
            let said = at(&|event| event["payload"]["case"] == "state_lost");
            let refused = at(&|event| event["kind"] == "refusal");
            assert!(said < refused, "{case}");
        }
    }
}
