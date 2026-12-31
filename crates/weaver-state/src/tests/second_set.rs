//! The second set, for a fork (`weaver-state-Spec` section 3.3), through the
//! member's own channel: the two asks, the lines and the asks between them.

use super::*;
use std::os::fd::{AsRawFd, OwnedFd};

const SCHEMA: &str = r#"
[election]
all-kinds = false
keys = []

[[table]]
name = "notes"
key = "id"
access = "open"
column = [
  { name = "id", type = "integer", required = true },
  { name = "note", type = "text", required = true },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[table]]
name = "facts"
key = "id"
access = "read"
column = [
  { name = "id", type = "integer", required = true },
  { name = "note", type = "text", required = true },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[write]]
name = "add_note"
does = "add"
table = "notes"
takes = ["note"]
"#;

fn laid() -> LaidSchema {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(SCHEMA.as_bytes());
    LaidSchema {
        sha256: digest.iter().map(|byte| format!("{byte:02x}")).collect(),
        bytes: SCHEMA.into(),
    }
}

fn store(laid: &LaidSchema) -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    stand_laid_schema(&mut store, laid).expect("the schema stands");
    store
}

/// A run that serves under that schema and keeps its changes file.
fn serving<'a>(
    store: &'a mut Sqlite,
    room: &'a Room,
    laid: &'a LaidSchema,
    election: &'a Election,
    restored: Restored,
) -> Custody<'a> {
    let mut run = custody(store, room, restored);
    run.schema_file = &laid.sha256;
    run.fork = fork::Forking::over(Some(laid), election);
    stand_changes(&mut run, SERVING);
    run
}

/// One turn in which a tool adds a row.
fn noting(run: &str, turn: u64, first: u64, note: &str) -> Vec<String> {
    vec![
        line(run, Some(turn), "turn.started", first, r#""pairs":{}"#),
        adding(run, turn, first + 1, "notes", note),
        line(run, Some(turn), "turn.closed", first + 2, r#""pairs":{}"#),
    ]
}

fn adding(run: &str, turn: u64, sequence: u64, table: &str, note: &str) -> String {
    let more = format!(
        r#""pairs":{{"table":"{table}","append":"add_note","values":{{"note":"{note}","turn":"{run}/t-{turn}","at":"T","origin":"model"}}}}"#
    );
    line(run, Some(turn), "state.append", sequence, &more)
}

/// Send the lines, a descriptor with the first where one is given, and answer
/// what came back.
fn exchange(
    custody: &mut Custody<'_>,
    lines: &[String],
    handed: Option<OwnedFd>,
) -> Vec<serde_json::Value> {
    use nix::sys::socket::{ControlMessage, MsgFlags, sendmsg};
    let (mut ours, theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("does not block");
    let bytes = lines.join("\n") + "\n";
    let number = handed.as_ref().map(|handed| [handed.as_raw_fd()]);
    let control: Vec<_> = number
        .iter()
        .map(|number| ControlMessage::ScmRights(number))
        .collect();
    let sent = sendmsg::<()>(
        theirs.as_raw_fd(),
        &[std::io::IoSlice::new(bytes.as_bytes())],
        &control,
        MsgFlags::empty(),
        None,
    );
    assert_eq!(sent, Ok(bytes.len()));
    let mut reader = LineReader::new(&mut ours);
    assert!(reader.fill(), "the channel stands");
    assert!(
        drain_harness_lines(&mut reader, custody, &mut ReplayParking::new(false)).is_none(),
        "every answer was sent"
    );
    drop(ours);
    std::io::read_to_string(theirs)
        .expect("reads")
        .lines()
        .map(|line| serde_json::from_str(line).expect("an answer"))
        .collect()
}

fn from_member(turn: u64, point: Option<&str>) -> String {
    ask_of(turn, point, r#""from":"member""#)
}

fn ask_of(turn: u64, point: Option<&str>, from: &str) -> String {
    let point = serde_json::json!(point);
    format!(
        r#"{{"ask":"fork","run":"r-side","session":"s-1","cut":{{"run":"r-1","turn":{turn}}},"save-point":{point},{from}}}"#
    )
}

fn end() -> String {
    r#"{"ask":"end_fork","run":"r-side"}"#.into()
}

fn forked(sequence: u64, changes: u64) -> serde_json::Value {
    serde_json::json!({"answer": {"fork": {"forked":
        {"run": "r-1", "sequence": sequence, "changes": changes}}}})
}

fn refused(why: &str) -> serde_json::Value {
    serde_json::json!({"answer": {"fork": {"refused": why}}})
}

/// The notes that an ask finds, by the `replay` answer.
fn notes(custody: &mut Custody<'_>) -> Vec<String> {
    let answers = exchange(custody, &[r#"{"ask":{"replay":{}}}"#.into()], None);
    let events = answers[0]["answer"]["replay"].to_string();
    ["one", "two", "three", "four", "aside"]
        .iter()
        .filter(|note| {
            events.contains(&format!("\"{note}\"")) || events.contains(&format!("\\\"{note}\\\""))
        })
        .map(ToString::to_string)
        .collect()
}

fn descriptor(point: &SavePoint, scratch: &Scratch) -> OwnedFd {
    let at = scratch.0.join("handed");
    std::fs::write(&at, point.bytes()).expect("writes");
    let file = std::fs::File::open(&at).expect("opens");
    std::fs::remove_file(&at).expect("goes");
    file.into()
}

/// **A fork holds the talk up to its cut, serves alone, and leaves nothing**
/// (`weaver-state-Spec` section 3.3). What is said in it reaches neither the
/// first set nor its file, a `snapshot` is refused, and after the end the first
/// set serves on as it stood and takes its next save point.
///
/// Perturbations: read the file to its end, and the later turn is in the fork;
/// land the side run's lines in the first set, and it holds the note; answer a
/// `snapshot` in the fork, and a save point stands in the room.
#[test]
fn a_fork_serves_alone_and_leaves_nothing() {
    let (scratch, laid, election) = (scratch("fork"), laid(), election());
    let room = Room::open(&scratch.0).expect("opens");
    let mut held_store = store(&laid);
    let mut run = serving(&mut held_store, &room, &laid, &election, Restored::Empty);
    drain(&mut run, &noting("r-1", 1, 1, "one"));
    let digest = save(&mut run, 1);
    let point = held(&scratch, &digest);
    drain(&mut run, &noting("r-1", 2, 4, "two"));
    drain(&mut run, &noting("r-1", 3, 7, "three"));
    let before = holdings(run.store);
    let in_room = files(&scratch);
    let changes = in_room.iter().find(|name| name.starts_with("changes-"));
    let changes = changes.expect("the file").clone();
    let on_drive = || std::fs::read(scratch.0.join(&changes)).expect("the file");
    assert_eq!(
        exchange(
            &mut run,
            &[from_member(2, Some(&digest))],
            Some(descriptor(&point, &scratch))
        ),
        [forked(6, 3)]
    );
    let file = on_drive();
    assert_eq!(notes(&mut run), ["one", "two"]);

    let mut said = noting("r-side", 3, 1, "aside");
    said.push(r#"{"ask":{"snapshot":{"ask":2,"files":null}}}"#.into());
    assert!(exchange(&mut run, &said, None).is_empty(), "no save point");
    assert_eq!(notes(&mut run), ["one", "two", "aside"]);
    assert_eq!(holdings(run.store), before, "the first set is untouched");
    assert_eq!(on_drive(), file, "and so is its file");
    assert_eq!(files(&scratch), in_room);

    let ended = serde_json::json!({"answer": {"end_fork": {"ended": "r-side"}}});
    assert_eq!(exchange(&mut run, &[end()], None), [ended]);
    assert_eq!(notes(&mut run), ["one", "two", "three"]);
    drain(&mut run, &noting("r-1", 4, 10, "four"));
    assert_eq!(notes(&mut run), ["one", "two", "three", "four"]);
    save(&mut run, 2);
    crash(run);
}

/// **A line lands in the set of its own run or nowhere** (`weaver-state-Spec`
/// section 3.3). One of the first run's during a fork leaves a hole, so no save
/// point is taken after it, and one of the side run's after its end costs the
/// first run nothing. Perturbations: land every line in the set that stands;
/// say nothing of the hole.
#[test]
fn a_line_lands_in_its_own_runs_set_or_nowhere() {
    let (scratch, laid, election) = (scratch("fork-lines"), laid(), election());
    let room = Room::open(&scratch.0).expect("opens");
    let mut held_store = store(&laid);
    let mut run = serving(&mut held_store, &room, &laid, &election, Restored::Empty);
    drain(&mut run, &noting("r-1", 1, 1, "one"));
    let digest = save(&mut run, 1);
    let point = held(&scratch, &digest);
    let given = || Some(descriptor(&point, &scratch));
    let ask = [from_member(1, Some(&digest))];
    assert_eq!(exchange(&mut run, &ask, given()), [forked(3, 0)]);
    exchange(&mut run, &[end()], None);
    drain(&mut run, &noting("r-side", 2, 1, "aside"));
    assert_eq!(notes(&mut run), ["one"], "a late line of the fork's");
    assert_eq!(run.unlanded, None);

    assert_eq!(exchange(&mut run, &ask, given()), [forked(3, 0)]);
    drain(&mut run, &noting("r-1", 2, 4, "two"));
    assert_eq!(notes(&mut run), ["one"]);
    exchange(&mut run, &[end()], None);
    assert_eq!(notes(&mut run), ["one"]);
    let snapshot = Ask::Snapshot {
        ordinal: 2,
        files: None,
    };
    answer_frame(&snapshot, &mut run).expect_err("the first set has a hole");
    let behind = behind(&mut run, 9);
    assert!(
        behind["answer"]["behind"]["changes"]["stopped"].is_string(),
        "{behind}"
    );
    crash(run);
}

/// **A fork over a save point is the same by both ways**: the member's own
/// file, and the lines that the coordinator loop sends. The descriptor crosses
/// with the ask. A cut that the save point ends at needs no change.
/// Perturbation: begin the second set empty, and the first note is not there.
#[test]
fn a_fork_over_a_save_point_is_the_same_by_both_ways() {
    let (scratch, laid, election) = (scratch("fork-point"), laid(), election());
    let room = Room::open(&scratch.0).expect("opens");
    let mut held_store = store(&laid);
    let mut run = serving(&mut held_store, &room, &laid, &election, Restored::Empty);
    drain(&mut run, &noting("r-1", 1, 1, "one"));
    let digest = save(&mut run, 1);
    let point = held(&scratch, &digest);
    drain(&mut run, &noting("r-1", 2, 4, "two"));
    drain(&mut run, &noting("r-1", 3, 7, "three"));
    let given = || Some(descriptor(&point, &scratch));

    let ask = from_member(2, Some(&digest));
    assert_eq!(exchange(&mut run, &[ask], given()), [forked(6, 3)]);
    assert_eq!(notes(&mut run), ["one", "two"]);
    exchange(&mut run, &[end()], None);

    let mut lines = vec![ask_of(2, Some(&digest), r#""from":"lines","count":3"#)];
    lines.extend(noting("r-1", 2, 4, "two"));
    assert_eq!(exchange(&mut run, &lines, given()), [forked(6, 3)]);
    assert_eq!(notes(&mut run), ["one", "two"]);
    exchange(&mut run, &[end()], None);

    let ask = from_member(1, Some(&digest));
    assert_eq!(exchange(&mut run, &[ask], given()), [forked(3, 0)]);
    assert_eq!(notes(&mut run), ["one"]);
    exchange(&mut run, &[end()], None);
    assert_eq!(notes(&mut run), ["one", "two", "three"]);
    crash(run);
}

/// **A fork that can not be made leaves the first set serving**, each reason by
/// its word (`weaver-coordinator-state-contract` section 2), and the lines it
/// announced land nowhere. Perturbation: keep the set of a refused fork.
#[test]
fn a_fork_that_can_not_be_made_leaves_the_first_set_serving() {
    let (scratch, laid, election) = (scratch("fork-refused"), laid(), election());
    let room = Room::open(&scratch.0).expect("opens");
    let mut held_store = store(&laid);
    let mut run = serving(&mut held_store, &room, &laid, &election, Restored::Empty);
    drain(&mut run, &noting("r-1", 1, 1, "one"));
    let digest = save(&mut run, 1);
    let point = held(&scratch, &digest);
    drain(&mut run, &noting("r-1", 2, 4, "two"));
    let before = holdings(run.store);
    let given = || Some(descriptor(&point, &scratch));
    let other = "0".repeat(64);

    for (ask, handed, why) in [
        (from_member(9, Some(&digest)), given(), "cut"),
        (from_member(2, None), None, "save-point"),
        (from_member(2, Some(&digest)), None, "save-point"),
        (from_member(2, None), given(), "save-point"),
        (from_member(2, Some(&other)), given(), "save-point"),
    ] {
        assert_eq!(
            exchange(&mut run, std::slice::from_ref(&ask), handed),
            [refused(why)],
            "{ask}"
        );
    }
    let mut short = vec![ask_of(2, Some(&digest), r#""from":"lines","count":2"#)];
    short.extend(noting("r-1", 2, 4, "two").into_iter().take(2));
    assert_eq!(exchange(&mut run, &short, given()), [refused("cut")]);
    let mut broken = vec![ask_of(2, Some(&digest), r#""from":"lines","count":4"#)];
    broken.push("no line of the tee's".into());
    broken.extend(noting("r-1", 2, 4, "two"));
    assert_eq!(exchange(&mut run, &broken, given()), [refused("landing")]);

    assert_eq!(notes(&mut run), ["one", "two"]);
    assert_eq!(holdings(run.store), before);
    run.keeping
        .as_mut()
        .expect("kept")
        .stop("a full drive".into());
    let ask = from_member(2, Some(&digest));
    assert_eq!(exchange(&mut run, &[ask], given()), [refused("changes")]);
    crash(run);
}

/// **Both sets stand on one laid schema** (`weaver-state-Spec` section 3.3): a
/// write to a table marked `read`, asked in a fork, is refused as in the real
/// run, and one to an open table lands. Perturbation: stand the second set
/// without the laid schema, and the open table's write is refused too.
#[test]
fn a_table_marked_read_takes_no_row_in_a_fork_either() {
    let (scratch, laid, election) = (scratch("fork-access"), laid(), election());
    let room = Room::open(&scratch.0).expect("opens");
    let mut held = store(&laid);
    let mut run = serving(&mut held, &room, &laid, &election, Restored::Empty);
    let outcome = |run: &mut Custody<'_>, name: &str, sequence: u64, table: &str| {
        let asked = format!(r#"{{"ask":"append","run":"{name}","sequence":{sequence}}}"#);
        let lines = [adding(name, 1, sequence, table, "x"), asked];
        exchange(run, &lines, None)[0]["answer"]["append"].clone()
    };
    drain(&mut run, &noting("r-1", 1, 1, "one"));
    let open = outcome(&mut run, "r-1", 4, "notes");
    let read = outcome(&mut run, "r-1", 5, "facts");
    assert_ne!(open, read);
    assert!(read.get("refused").is_some(), "{read}");

    exchange(&mut run, &[from_member(1, None)], None);
    assert_eq!(outcome(&mut run, "r-side", 1, "notes"), open);
    assert_eq!(outcome(&mut run, "r-side", 2, "facts"), read);
    crash(run);
}
