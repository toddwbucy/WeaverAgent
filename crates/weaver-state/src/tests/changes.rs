//! The changes file through the member's own paths: lines drained from the
//! channel, a save point asked and acknowledged, a crash, and the load after it.

use super::*;
use weaver_state::Store;
use weaver_state::changes::{Landed, Wanted};
use weaver_state::engine::sqlite::Sqlite;

const SERVING: Wanted = Wanted {
    land: true,
    keep: true,
};

fn scratch(name: &str) -> Scratch {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-behind-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    scratch
}

fn custody<'a>(store: &'a mut dyn Store, room: &'a Room, restored: Restored) -> Custody<'a> {
    Custody {
        store,
        room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    }
}

/// One line of the tee's, `more` its members beside the envelope.
fn line(run: &str, turn: Option<u64>, kind: &str, sequence: u64, more: &str) -> String {
    let turn = turn.map_or(String::new(), |turn| format!(r#""turn":"t-{turn}","#));
    format!(
        r#"{{"envelope":{{"session":"s-1","run":"{run}",{turn}"kind":"{kind}","sequence":"{sequence}"}},{more}}}"#
    )
}

/// A whole turn's lines, from `first` on: its start, a call the rule copies, and
/// its close.
fn turn(run: &str, turn: u64, first: u64) -> Vec<String> {
    vec![
        line(run, Some(turn), "turn.started", first, r#""pairs":{}"#),
        line(
            run,
            Some(turn),
            "tool.call.completed",
            first + 1,
            r#""pairs":{},"carried":{"v":7}"#,
        ),
        line(run, Some(turn), "turn.closed", first + 2, r#""pairs":{}"#),
    ]
}

/// Drain the lines through the member's own door.
fn drain(custody: &mut Custody<'_>, lines: &[String]) {
    let (mut ours, _theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut reader = LineReader::new(&mut ours);
    for line in lines {
        reader.buffer.extend_from_slice(line.as_bytes());
        reader.buffer.push(b'\n');
    }
    assert!(
        drain_harness_lines(&mut reader, custody, &mut ReplayParking::new(false)).is_none(),
        "the channel stands"
    );
}

/// The member dies: nothing of it runs on but what the drive already has.
fn crash(mut custody: Custody<'_>) {
    let keeping = custody.keeping.take().expect("a file is kept");
    let soon = std::time::Instant::now() + std::time::Duration::from_secs(20);
    assert!(keeping.drain(soon), "{:?}", keeping.behind());
    // Its end is never run, as a killed process's is not.
    std::mem::forget(keeping);
}

/// What the member answers the `behind` ask, one line.
fn behind(custody: &mut Custody<'_>, ordinal: u64) -> serde_json::Value {
    let answer = answer_frame(&Ask::Behind { ordinal }, custody).expect("answers");
    assert_eq!(answer.find('\n'), Some(answer.len() - 1));
    serde_json::from_str(&answer).expect("reads")
}

/// **The member says how far behind the drive is** (`weaver-state-Spec` section
/// 3.1): no figure where it keeps no file, and nothing waiting once the drive has
/// all.
///
/// Perturbations: answer another ask's number; leave the figure out where a file
/// is kept.
#[test]
fn the_member_says_how_far_behind_the_drive_is() {
    let scratch = scratch("behind-ask");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    assert_eq!(
        behind(&mut run, 1),
        serde_json::json!({"answer": {"behind": {"ordinal": 1}}})
    );
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    let soon = std::time::Instant::now() + std::time::Duration::from_secs(20);
    assert!(run.keeping.as_ref().expect("kept").drain(soon));
    assert_eq!(
        behind(&mut run, 7),
        serde_json::json!({"answer": {"behind": {
            "ordinal": 7, "changes": {"bytes": 0, "count": 0}
        }}})
    );
    crash(run);
}

/// A figure crosses whole: each of its members from its own fact.
/// Perturbation: say the age in seconds, or the bytes as the count.
#[test]
fn the_figure_is_the_writers() {
    let said = waiting(&weaver_state::changes::Behind {
        bytes: 900,
        changes: 3,
        oldest: Some(std::time::Duration::from_millis(1500)),
        stopped: Some("why".into()),
    });
    assert_eq!(
        serde_json::json!(said),
        serde_json::json!({"bytes": 900, "count": 3, "oldest_ms": 1500, "stopped": "why"})
    );
}

/// Every table's rows, by the store's own spelling, `SQLite`'s counters and
/// pages left out.
fn holdings(store: &dyn Store) -> Vec<String> {
    let image = store.image().expect("an image");
    let mut held = rusqlite::Connection::open_in_memory().expect("opens");
    held.deserialize_read_exact(rusqlite::MAIN_DB, &image[..], image.len(), true)
        .expect("reads");
    let tables: Vec<String> = held
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .and_then(|mut all| all.query_map([], |row| row.get(0))?.collect())
        .expect("tables");
    let mut rows = Vec::new();
    for table in tables {
        let mut all = held
            .prepare(&format!("SELECT * FROM \"{table}\""))
            .expect("prepares");
        let columns = all.column_count();
        let held: Vec<String> = all
            .query_map([], |row| {
                let values: Result<Vec<rusqlite::types::Value>, _> =
                    (0..columns).map(|at| row.get(at)).collect();
                Ok(format!("{table} {:?}", values?))
            })
            .and_then(Iterator::collect)
            .expect("rows");
        rows.extend(held);
    }
    rows.sort();
    rows
}

/// A store with one table that a tool may add to, change and remove from.
fn tool_store() -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    let schema = r#"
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

[[write]]
name = "add_note"
does = "add"
table = "notes"
takes = ["note"]

[[write]]
name = "change_note"
does = "change"
table = "notes"
takes = ["id", "note"]

[[write]]
name = "remove_note"
does = "remove"
table = "notes"
takes = ["id"]
"#;
    let schema = weaver_types::parse_schema(schema.as_bytes()).expect("parses");
    store.stand_schema(&schema).expect("stands");
    store
}

/// One turn in which a tool adds two rows, changes one and removes the other,
/// with one change the store refuses.
fn tool_lines() -> Vec<String> {
    let filled = r#""turn":"r-1/t-1","at":"T","origin":"model""#;
    let write = |sequence: u64, kind: &str, naming: &str, name: &str, values: &str, more: &str| {
        line(
            "r-1",
            Some(1),
            kind,
            sequence,
            &format!(
                r#""pairs":{{"table":"notes","{naming}":"{name}","values":{{{values}{filled}}}{more}}}"#
            ),
        )
    };
    let row = |id: u64, note: &str| {
        format!(
            r#","before":{{"id":{id},"note":"{note}","turn":"r-1/t-1","at":"T","origin":"model"}}"#
        )
    };
    vec![
        line("r-1", Some(1), "turn.started", 1, r#""pairs":{}"#),
        write(
            2,
            "state.append",
            "append",
            "add_note",
            r#""note":"a","#,
            "",
        ),
        write(
            3,
            "state.append",
            "append",
            "add_note",
            r#""note":"b","#,
            "",
        ),
        write(
            4,
            "state.change",
            "write",
            "change_note",
            r#""id":1,"note":"A","#,
            &row(1, "a"),
        ),
        write(
            5,
            "state.change",
            "write",
            "change_note",
            r#""id":1,"note":"X","#,
            &row(1, "a"),
        ),
        line(
            "r-1",
            Some(1),
            "state.remove",
            6,
            &format!(
                r#""pairs":{{"table":"notes","write":"remove_note","values":{{"id":2}}{}}}"#,
                row(2, "b")
            ),
        ),
        line("r-1", Some(1), "turn.closed", 7, r#""pairs":{}"#),
    ]
}

/// Takes a save point, acknowledges it and answers its digest.
fn save(custody: &mut Custody<'_>, ordinal: u64) -> String {
    answer_frame(
        &Ask::Snapshot {
            ordinal,
            files: None,
        },
        custody,
    )
    .expect("a snapshot");
    acknowledge(custody, ordinal)
}

fn acknowledge(custody: &mut Custody<'_>, ordinal: u64) -> String {
    let digest = custody.pending.as_ref().expect("a part").digest.clone();
    let ask = Ask::Acknowledge {
        ordinal,
        digest: digest.clone(),
    };
    answer_frame(&ask, custody).expect("finished");
    digest
}

/// The one save point of that digest in the room, as a load is handed it.
fn held(scratch: &Scratch, digest: &str) -> SavePoint {
    std::fs::read_dir(&scratch.0)
        .expect("lists")
        .filter_map(|entry| std::fs::read(entry.expect("entry").path()).ok())
        .filter_map(|bytes| SavePoint::parse(&bytes).ok())
        .find(|held| held.digest() == digest)
        .expect("the save point stands")
}

fn lineage(held: &SavePoint) -> Restored {
    Restored::Lineage {
        digest: held.digest(),
        stamp: held.stamp.clone(),
        files: held.files.clone(),
    }
}

fn election() -> Election {
    Election {
        all_kinds: true,
        keys: Vec::new(),
    }
}

fn files(scratch: &Scratch) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(&scratch.0)
        .expect("lists")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("utf8")
        })
        .filter(|name| name.contains("changes-"))
        .collect();
    names.sort();
    names
}

/// The changes files once the threads behind a save point are done: none of
/// them is waited for by the answer.
fn settles(scratch: &Scratch, expected: &[&str], what: &str) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while files(scratch) != expected && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(files(scratch), expected, "{what}");
}

/// **After a crash the state is the one of the last finished turn**
/// (`weaver-state-Spec` section 3.1): a run that began with no save point ends
/// in the middle of its third turn, and the next load holds the first two
/// turns whole, with what an operator's rule copied and what a tool wrote, and
/// nothing of the third. The answer to `restored` names the run, the count and
/// the last number, and no outcome of the ended run is held to be recorded
/// again. The run goes on in the same file, and a second crash lands both
/// runs' turns. Perturbations: land to the file's end, and the half turn is
/// there; leave the outcomes held, and `filtered` answers them again.
#[test]
fn a_crash_leaves_the_state_of_the_last_finished_turn() {
    let scratch = scratch("crash");
    let room = Room::open(&scratch.0).expect("opens");
    // The store as it stood after the second turn, from a run that never fell.
    let mut whole = one_rule_store();
    let mut lines = turn("r-1", 1, 1);
    lines.extend(turn("r-1", 2, 4));
    let mut never_fell = custody(&mut whole, &room, Restored::Empty);
    drain(&mut never_fell, &lines);
    let expected = holdings(never_fell.store);

    let mut store = one_rule_store();
    let mut first = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut first, SERVING);
    // The file stands before the load is answered, so no question waits on it.
    assert_eq!(files(&scratch), ["changes-1"]);
    lines.extend(turn("r-1", 3, 7).into_iter().take(2));
    drain(&mut first, &lines);
    crash(first);
    assert_eq!(files(&scratch), ["changes-1"]);

    let mut store = one_rule_store();
    let mut second = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut second, SERVING);
    assert_eq!(second.restored, Restored::Empty);
    assert_eq!(holdings(second.store), expected, "two whole turns alone");
    assert_eq!(
        second.landed,
        Some(Landed {
            run: "r-1".into(),
            changes: 6,
            sequence: 6,
        })
    );
    assert_eq!(
        answer_frame(&Ask::Restored, &mut second).expect("answers"),
        "{\"answer\":{\"restored\":{\"changes\":{\"count\":6,\"run\":\"r-1\",\"sequence\":6}}}}\n"
    );
    assert_eq!(
        second.filter.answer("r-1", 1, 0),
        r#"{"answer":{"filtered":{"ordinal":1,"outcomes":[]}}}"#,
        "the ended run recorded its own"
    );
    drain(&mut second, &turn("r-2", 1, 1));
    let expected = holdings(second.store);
    crash(second);
    assert_eq!(files(&scratch), ["changes-1"], "the same file goes on");

    let mut store = one_rule_store();
    let mut third = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut third, SERVING);
    assert_eq!(holdings(third.store), expected, "both runs' turns");
    assert_eq!(third.landed.as_ref().map(|landed| landed.changes), Some(9));
}

/// **A tool's change of a row lands again as it landed** (`weaver-state-Spec`
/// section 3.1): a row added, changed and removed by the laid writes stands
/// after the crash's load as in a run that never fell, one that the store had
/// refused included, which joined no file. Perturbation: queue every line,
/// landed or not, and the load is refused at the row the store refuses again.
#[test]
fn a_change_by_a_tool_lands_again_as_it_landed() {
    let scratch = scratch("tool");
    let room = Room::open(&scratch.0).expect("opens");
    let lines = tool_lines();
    let mut whole = tool_store();
    let mut never_fell = custody(&mut whole, &room, Restored::Empty);
    drain(&mut never_fell, &lines);
    let expected = holdings(never_fell.store);
    let notes: Vec<_> = expected
        .iter()
        .filter(|row| row.starts_with("notes "))
        .collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains(r#"Text("A")"#), "{notes:?}");

    let mut store = tool_store();
    let mut first = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut first, SERVING);
    drain(&mut first, &lines);
    crash(first);

    let mut store = tool_store();
    let mut second = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut second, SERVING);
    assert_eq!(second.restored, Restored::Empty, "the load stands");
    assert_eq!(holdings(second.store), expected);
    assert!(second.append.is_none(), "no outcome of the ended run");
}

/// **A save point taken while the agent runs begins a new file that follows
/// it** (`weaver-state-Spec` section 3.1), with what landed between its taking
/// and its acknowledgement, and the older file goes. After a crash the save
/// point and the file together are the run's state. **An unload's save point
/// leaves no file**, and one that was never finished leaves the file as it
/// was. Perturbations: drop what landed in between, and the load lacks a turn;
/// remove the file at the taking, and an unfinished save point has lost it.
#[test]
fn a_save_point_begins_a_new_file_and_an_unload_leaves_none() {
    let scratch = scratch("save");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut run,
    )
    .expect("a snapshot");
    assert_eq!(files(&scratch), ["changes-1"], "not before it is proved");
    let wrong = Ask::Acknowledge {
        ordinal: 1,
        digest: "0".repeat(64),
    };
    answer_frame(&wrong, &mut run).expect_err("refused");
    assert_eq!(
        files(&scratch),
        ["changes-1"],
        "an unfinished one costs nothing"
    );

    answer_frame(
        &Ask::Snapshot {
            ordinal: 2,
            files: None,
        },
        &mut run,
    )
    .expect("a snapshot");
    drain(&mut run, &turn("r-1", 2, 4));
    let digest = acknowledge(&mut run, 2);
    settles(&scratch, &["changes-2"], "the older file went");
    let expected = holdings(run.store);
    crash(run);

    let point = held(&scratch, &digest);
    let mut store = one_rule_store();
    store.adopt(point.image(), &election()).expect("adopts");
    let mut next = custody(&mut store, &room, lineage(&point));
    stand_changes(&mut next, SERVING);
    assert_eq!(
        holdings(next.store),
        expected,
        "the save point and the file"
    );
    assert_eq!(next.landed.as_ref().map(|landed| landed.changes), Some(3));

    save(&mut next, 3);
    next.keeping.take().expect("kept").leave();
    assert!(files(&scratch).is_empty(), "an unload leaves none");
}

/// **A save point the operator names is loaded without the file, whose turns
/// never come back** (`weaver-state-Spec` section 3.1): the file stands beside
/// the new one until a save point is proved, and a crash before that lands the
/// new one alone. Perturbation: look for the newest file that follows the save
/// point in place of the newest file, or land the older one, and the turns
/// given up are there again.
#[test]
fn a_named_save_point_gives_the_turns_after_it_up() {
    let scratch = scratch("named");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    let digest = save(&mut run, 1);
    drain(&mut run, &turn("r-1", 2, 4));
    crash(run);
    let point = held(&scratch, &digest);
    let named = Wanted {
        land: false,
        keep: true,
    };

    let mut store = one_rule_store();
    store.adopt(point.image(), &election()).expect("adopts");
    let before = holdings(&store);
    let mut second = custody(&mut store, &room, lineage(&point));
    stand_changes(&mut second, named);
    assert_eq!(second.landed, None);
    assert_eq!(holdings(second.store), before, "the save point alone");
    drain(&mut second, &turn("r-2", 1, 1));
    let expected = holdings(second.store);
    crash(second);
    assert_eq!(files(&scratch), ["changes-2", "changes-3"]);

    let mut store = one_rule_store();
    store.adopt(point.image(), &election()).expect("adopts");
    let mut third = custody(&mut store, &room, lineage(&point));
    stand_changes(&mut third, SERVING);
    assert_eq!(
        holdings(third.store),
        expected,
        "the given-up turn stays away"
    );
    save(&mut third, 9);
    third.keeping.take().expect("kept").leave();
    assert!(files(&scratch).is_empty(), "both went");
}

/// **A file that follows another save point lands nothing and stands**, and
/// an install lands what a crash left and writes no file of its own
/// (`weaver-state-Spec` section 3.1). Perturbation: skip the comparison of what
/// the file follows, and a stranger's turns land.
#[test]
fn a_file_that_follows_another_lands_nothing_and_an_install_writes_none() {
    let scratch = scratch("other");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    let expected = holdings(run.store);
    crash(run);

    let mut store = one_rule_store();
    let before = holdings(&store);
    let other = Restored::Lineage {
        digest: "ab".repeat(32),
        stamp: weaver_state::save_point::Stamp {
            run: "r-0".into(),
            sequence: 1,
            turn: 1,
        },
        files: None,
    };
    let mut stranger = custody(&mut store, &room, other);
    stand_changes(&mut stranger, SERVING);
    assert_eq!(holdings(stranger.store), before);
    stranger.keeping.take().expect("kept").leave();
    assert_eq!(files(&scratch), ["changes-1"]);

    let mut store = one_rule_store();
    let mut install = custody(&mut store, &room, Restored::Empty);
    let seeding = Wanted {
        land: true,
        keep: false,
    };
    stand_changes(&mut install, seeding);
    assert_eq!(holdings(install.store), expected, "the crash's turn");
    drain(&mut install, &turn("r-2", 1, 1));
    assert_eq!(files(&scratch), ["changes-1"], "no file of its own");
    save(&mut install, 1);
    settles(&scratch, &[], "its save point holds it all");
}

/// **A damaged file, and a change that does not land again, refuse the load**
/// (`weaver-state-Spec` section 3.1), the answer to `restored` naming the file
/// and why, no save point is taken from what landed, and the file is left as it
/// was. Perturbation: go on without the file, and `restored` answers a load.
#[test]
fn a_file_that_cannot_be_landed_refuses_the_load() {
    let scratch = scratch("damaged");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    crash(run);
    let path = scratch.0.join("changes-1");
    let whole = std::fs::read(&path).expect("reads");
    let mut damaged = whole.clone();
    damaged[200] ^= 1;
    std::fs::write(&path, &damaged).expect("writes");
    let refused = |store: &mut dyn Store, why: &str| {
        let mut load = custody(store, &room, Restored::Empty);
        stand_changes(&mut load, SERVING);
        let answer = answer_frame(&Ask::Restored, &mut load).expect("answers");
        assert!(
            answer.contains(r#""refused":"changes-refused: changes file changes-1: "#)
                && answer.contains(why),
            "{answer}"
        );
        answer_frame(
            &Ask::Snapshot {
                ordinal: 1,
                files: None,
            },
            &mut load,
        )
        .expect_err("no save point");
        assert!(load.keeping.is_none());
    };
    refused(&mut one_rule_store(), "damaged");
    assert_eq!(std::fs::read(&path).expect("reads"), damaged);

    std::fs::write(&path, &whole).expect("writes");
    let mut failing = RefusingLand(
        one_rule_store(),
        || weaver_state::CustodyFault::LandingFailed("database or disk is full".into()),
        None,
    );
    refused(&mut failing, "does not land");
    assert_eq!(std::fs::read(&path).expect("reads"), whole);
}

/// **A landing that failed ends the file there** (`weaver-state-Spec` section
/// 3.1), since what follows it stands over a gap, and what was written before
/// it still lands. Perturbation: go on writing, and the next load holds the
/// turn after the gap without the line that was lost.
#[test]
fn a_failed_landing_ends_the_file() {
    let scratch = scratch("gap");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    let expected = holdings(run.store);
    let keeping = run.keeping.take();
    let mut failing = RefusingLand(
        one_rule_store(),
        || weaver_state::CustodyFault::LandingFailed("database or disk is full".into()),
        None,
    );
    let mut fails = custody(&mut failing, &room, Restored::Empty);
    fails.keeping = keeping;
    drain(&mut fails, &turn("r-1", 2, 4)[..1]);
    let keeping = fails.keeping.take();
    let mut after = one_rule_store();
    let mut goes_on = custody(&mut after, &room, Restored::Empty);
    goes_on.keeping = keeping;
    drain(&mut goes_on, &turn("r-1", 2, 4)[1..]);
    let asked = behind(&mut goes_on, 1);
    let keeping = goes_on.keeping.take().expect("kept");
    let said = keeping.behind().stopped.expect("it stopped");
    assert!(said.contains("disk is full"), "{said}");
    assert_eq!(asked["answer"]["behind"]["changes"]["stopped"], said);
    let soon = std::time::Instant::now() + std::time::Duration::from_secs(20);
    assert!(keeping.drain(soon), "what landed before is written");
    std::mem::forget(keeping);

    let mut store = one_rule_store();
    let mut next = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut next, SERVING);
    assert_eq!(holdings(next.store), expected);
}

/// **The opener asks for the changes file in one spelling**: `land` and `keep`,
/// each true or false. An opener without the member asks for neither, and
/// anything else refuses it. Perturbation: read a missing `keep` as false, and
/// a run would keep nothing without a word.
#[test]
fn the_opener_says_whether_to_land_and_keep() {
    let parse = |changes: &str| parse_changes(&format!(r#"{{"session":"s-1"{changes}}}"#));
    assert_eq!(parse(""), Ok(None));
    assert_eq!(
        parse(r#","changes":{"land":true,"keep":false}"#),
        Ok(Some(Wanted {
            land: true,
            keep: false,
        }))
    );
    for bad in [
        r#","changes":null"#,
        r#","changes":{}"#,
        r#","changes":{"land":true}"#,
        r#","changes":{"land":true,"keep":"yes"}"#,
        r#","changes":{"land":true,"keep":true,"more":1}"#,
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

/// **A save point that the drive holds otherwise than memory is not
/// finished** (`weaver-state-Spec` section 3.1): the acknowledgement answers
/// nothing, no finished name stands, and the changes file stays. Perturbation:
/// leave the comparison out, and the damaged file is published.
#[test]
fn a_save_point_that_reads_back_differently_is_not_finished() {
    let scratch = scratch("readback");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut run = custody(&mut store, &room, Restored::Empty);
    stand_changes(&mut run, SERVING);
    drain(&mut run, &turn("r-1", 1, 1));
    answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut run,
    )
    .expect("a snapshot");
    let pending = run.pending.as_ref().expect("a part");
    let (name, digest) = (pending.name.clone(), pending.digest.clone());
    let part = scratch.0.join(format!(".part-{name}"));
    let mut bytes = std::fs::read(&part).expect("reads");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&part, bytes).expect("writes");
    let fault =
        answer_frame(&Ask::Acknowledge { ordinal: 1, digest }, &mut run).expect_err("not finished");
    assert!(format!("{fault:?}").contains("read back") || format!("{fault:?}").contains("differs"));
    assert!(!scratch.0.join(name).exists());
    assert_eq!(files(&scratch), ["changes-1"]);
}

/// The announcement, then the lines.
fn handed(lines: &[String]) -> Vec<String> {
    let mut all = vec![format!(r#"{{"landing":{{"count":{}}}}}"#, lines.len())];
    all.extend_from_slice(lines);
    all
}

/// A save point of one turn, and the store that a run which never fell held
/// after `more`.
fn saved_and_whole(scratch: &Scratch, room: &Room, more: &[String]) -> (SavePoint, Vec<String>) {
    let mut store = tool_store();
    let mut run = custody(&mut store, room, Restored::Empty);
    drain(&mut run, &tool_lines());
    let digest = save(&mut run, 1);
    drain(&mut run, more);
    (held(scratch, &digest), holdings(run.store))
}

/// **An earlier run's lines land over the save point as they landed the first
/// time** (`weaver-state-Spec` section 3.2): rows a rule copied and rows a tool
/// wrote, the same rows as in the run that never fell. `restored` names the
/// last one landed and the count, and a line that the schema refuses is passed
/// over and not counted. What follows the announced lines is this run's own.
/// Perturbations: hold the outcomes of the landed lines, and `filtered` answers
/// them; count a refused line, and the count is one more.
#[test]
fn an_earlier_runs_lines_land_over_the_save_point() {
    let scratch = scratch("handed");
    let room = Room::open(&scratch.0).expect("opens");
    let more: Vec<String> = [turn("r-1", 2, 8), turn("r-1", 3, 11)].concat();
    let (held, expected) = saved_and_whole(&scratch, &room, &more);

    let mut store = tool_store();
    commit_save_point(&mut store, &election(), &held).expect("adopts");
    let mut load = custody(&mut store, &room, lineage(&held));
    drain(&mut load, &handed(&more));
    assert_eq!(holdings(load.store), expected);
    assert_eq!(load.landing, 0);
    let answer = answer_frame(&Ask::Restored, &mut load).expect("answers");
    assert!(
        answer.contains(r#""changes":{"count":6,"run":"r-1","sequence":13}"#),
        "{answer}"
    );
    assert_eq!(
        load.filter.answer("r-1", 1, 0),
        r#"{"answer":{"filtered":{"ordinal":1,"outcomes":[]}}}"#,
        "the earlier run recorded its own"
    );
    drain(&mut load, &turn("r-2", 4, 1));
    assert_eq!(load.landed.as_ref().map(|landed| landed.changes), Some(6));
    assert_ne!(holdings(load.store), expected, "this run's own lines land");
}

/// **Announced lines that cannot stand refuse the load**, by `restored`, and
/// no save point is taken from what landed. Perturbation: pass over the fault,
/// and `restored` answers a load.
#[test]
fn an_earlier_runs_lines_that_cannot_stand_refuse_the_load() {
    let scratch = scratch("handed-refused");
    let room = Room::open(&scratch.0).expect("opens");
    let more = turn("r-1", 2, 8);
    let (held, _) = saved_and_whole(&scratch, &room, &more);
    let refused = |load: &mut Custody<'_>, why: &str| {
        let answer = answer_frame(&Ask::Restored, load).expect("answers");
        assert!(
            answer.contains(r#""refused":"changes-refused: an earlier run's lines: "#)
                && answer.contains(why),
            "{answer}"
        );
        answer_frame(
            &Ask::Snapshot {
                ordinal: 1,
                files: None,
            },
            load,
        )
        .expect_err("no save point");
    };

    let mut store = tool_store();
    let mut empty = custody(&mut store, &room, Restored::Empty);
    drain(&mut empty, &handed(&more));
    refused(&mut empty, "no save point stands");

    let stood = |store: &mut dyn Store| commit_save_point(store, &election(), &held).unwrap();
    let mut store = tool_store();
    stood(&mut store);
    let mut late = custody(&mut store, &room, lineage(&held));
    drain(&mut late, &turn("r-2", 1, 1));
    drain(&mut late, &handed(&more));
    refused(&mut late, "something landed before them");

    let mut store = tool_store();
    stood(&mut store);
    let mut bad = custody(&mut store, &room, lineage(&held));
    let before = holdings(bad.store);
    drain(&mut bad, &handed(&["{}".into(), more[0].clone()]));
    refused(&mut bad, "no line of the tee's");
    assert_eq!(bad.landing, 0, "the rest is read and not landed");
    assert!(bad.landed.is_none());
    assert_eq!(holdings(bad.store), before, "the rest changes nothing");

    let mut inner = tool_store();
    stood(&mut inner);
    let mut failing = RefusingLand(
        inner,
        || weaver_state::CustodyFault::LandingFailed("database or disk is full".into()),
        None,
    );
    let mut full = custody(&mut failing, &room, lineage(&held));
    drain(&mut full, &handed(&more));
    refused(&mut full, "does not land");
}

/// **A line that the schema refuses is passed over and not counted**, as it
/// landed nowhere when the tee brought it. Perturbation: refuse the load on it,
/// or count it, and `restored` says so.
#[test]
fn an_earlier_line_that_the_schema_refuses_is_passed_over() {
    let scratch = scratch("handed-passed");
    let room = Room::open(&scratch.0).expect("opens");
    let more = turn("r-1", 2, 8);
    let (held, _) = saved_and_whole(&scratch, &room, &more);
    let mut inner = tool_store();
    commit_save_point(&mut inner, &election(), &held).expect("adopts");
    let mut refusing = RefusingLand(
        inner,
        || weaver_state::CustodyFault::LandingRefused("not admitted".into()),
        None,
    );
    let mut load = custody(&mut refusing, &room, lineage(&held));
    drain(&mut load, &handed(&more));
    assert_eq!(load.landed, None);
    let answer = answer_frame(&Ask::Restored, &mut load).expect("answers");
    assert!(
        !answer.contains("refused") && !answer.contains("changes"),
        "{answer}"
    );
}

/// The announcement is one member with one count from 1, and nothing else.
#[test]
fn the_announcement_is_one_shape() {
    assert_eq!(parse_landing(r#"{"landing":{"count":3}}"#), Some(3));
    for other in [
        r#"{"landing":{"count":0}}"#,
        r#"{"landing":{}}"#,
        r#"{"landing":{"count":1,"run":"r"}}"#,
        r#"{"landing":{"count":1},"ask":{}}"#,
        r#"{"landing":1}"#,
    ] {
        assert_eq!(parse_landing(other), None, "{other}");
    }
}
