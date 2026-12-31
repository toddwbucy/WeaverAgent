//! **An image is judged whole before it is adopted** (`weaver-state-Spec`
//! section 3): one in another text encoding refuses, and one whose index the
//! engine's `integrity_check` finds in disagreement with its table refuses.
//! Each refusal leaves the live store as it stood.

use std::time::{Duration, Instant};

use super::*;
use crate::store::{Election, QueryAnswer};
use rusqlite::{Connection, MAIN_DB};

const COUNT_OF: &str = "[[query]]\nname = \"count_of\"\n\
     sql = \"SELECT count FROM things WHERE name = :name\"\n\
     parameters = [{ name = \"name\", type = \"text\" }]";

fn election() -> Election {
    Election {
        all_kinds: true,
        keys: vec![("state.write".into(), vec!["key".into()])],
    }
}

fn event(kind: &str, turn: Option<&str>, sequence: i64, pairs: &[(&str, &str)]) -> Distillate {
    Distillate {
        session: "s-1".into(),
        run: "r-1".into(),
        turn: turn.map(Into::into),
        kind: kind.into(),
        sequence,
        pairs: pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
    }
}

/// A store holding an identity, two turns and two declared rows, so each
/// index under test holds two entries or more.
fn holding(first: &str, second: &str) -> Sqlite {
    let mut store = stood(COUNT_OF);
    store.index_election(&election()).expect("indexes");
    let turn = [
        ("conversation", "\"billing\""),
        ("loop", "\"gate\""),
        ("source", r#"{"dialer":1000,"groups":[1000],"route":2}"#),
    ];
    for landed in [
        event("message.system", None, 1, &[("content", "\"the prompt\"")]),
        event("turn.started", Some("t-1"), 2, &turn),
        event("turn.started", Some("t-2"), 3, &turn),
        install_write(
            "r-1",
            4,
            "things",
            &format!(r#"[{{"name":"{first}","count":1}}]"#),
        ),
        install_write(
            "r-1",
            5,
            "things",
            &format!(r#"[{{"name":"{second}","count":2}}]"#),
        ),
    ] {
        store.land(&landed).expect("lands");
    }
    store
}

fn count_of(store: &Sqlite, name: &str) -> String {
    let asked = store.query(
        "count_of",
        &[(
            "name".into(),
            weaver_types::write_grammar::Strict::Str(name.into()),
        )],
        Instant::now() + Duration::from_secs(60),
    );
    match asked {
        Ok(QueryAnswer::Answered(answer)) => answer,
        other => panic!("{name}: {other:?}"),
    }
}

/// The load's order: judge the image, and adopt it only once it is judged.
fn load(store: &mut Sqlite, image: &[u8]) -> Result<(), CustodyFault> {
    store.judge_image(image, "s-1")?;
    store.adopt(image, &election())
}

/// The image refuses for `why`, and the live store then answers its events,
/// a named query and its identity as before, and lands the next event.
fn refuses_and_stands(image: &[u8], why: &str, what: &str) {
    let mut live = holding("live-a", "live-b");
    let facts = |store: &Sqlite| {
        (
            store.replay("s-1").expect("replays"),
            store.identity("s-1").expect("the identity reads"),
            store.schema().expect("the catalog reads"),
            store.position().expect("the position reads"),
            count(store, "turn"),
            count_of(store, "live-a"),
        )
    };
    let before = facts(&live);
    assert_eq!(before.1.len(), 1, "an identity stands");
    assert!(before.5.contains("[[1]]"), "{}", before.5);
    match load(&mut live, image) {
        Err(CustodyFault::SavePoint(said)) => assert!(said.contains(why), "{what}: {said}"),
        other => panic!("{what}: {other:?}"),
    }
    assert_eq!(facts(&live), before, "{what}: the live store stands");
    live.land(&install_write(
        "r-1",
        6,
        "things",
        r#"[{"name":"next","count":3}]"#,
    ))
    .expect("the next event lands");
    assert_eq!(live.held().expect("held"), 6, "{what}");
    assert!(count_of(&live, "next").contains("[[3]]"), "{what}");
}

fn open(image: &[u8]) -> Connection {
    let mut connection = Connection::open_in_memory().expect("opens");
    connection
        .deserialize_read_exact(MAIN_DB, image, image.len(), false)
        .expect("deserializes");
    connection
}

fn bytes(connection: &Connection) -> Vec<u8> {
    connection.serialize(MAIN_DB).expect("serializes").to_vec()
}

/// The image's catalog and rows, written again in `encoding`.
fn encoded(image: &[u8], encoding: &str) -> Vec<u8> {
    let from = open(image);
    let into = Connection::open_in_memory().expect("opens");
    into.pragma_update(None, "encoding", encoding)
        .expect("the encoding is set");
    let objects: Vec<(String, String, String)> = from
        .prepare("SELECT type, name, sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY rowid")
        .expect("prepares")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("queries")
        .collect::<Result<_, _>>()
        .expect("reads");
    for (kind, name, sql) in objects {
        into.execute_batch(&sql).expect("the object stands");
        if kind != "table" {
            continue;
        }
        let mut read = from
            .prepare(&format!("SELECT * FROM \"{name}\""))
            .expect("prepares");
        let columns = read.column_count();
        let marks = vec!["?"; columns].join(", ");
        let mut rows = read.query([]).expect("queries");
        while let Some(row) = rows.next().expect("reads") {
            let values: Vec<rusqlite::types::Value> = (0..columns)
                .map(|at| row.get(at).expect("a value"))
                .collect();
            into.execute(
                &format!("INSERT INTO \"{name}\" VALUES ({marks})"),
                rusqlite::params_from_iter(values),
            )
            .expect("the row lands");
        }
    }
    bytes(&into)
}

/// **An image in another text encoding refuses before the live store is
/// touched.** A UTF-16 image of the store's own catalog and rows passes the
/// engine's whole check and reads the same catalog, since a scratch
/// connection takes the image's encoding. The same rows written again in
/// UTF-8 adopt, so the encoding alone refuses. Perturbation: leave the
/// encoding out of `judge_image`, and the UTF-16 image adopts.
#[test]
fn an_image_in_another_encoding_is_refused_and_the_store_stands() {
    let taken = holding("a", "b");
    let image = taken.image().expect("serializes");
    let catalog = taken.schema().expect("reads");
    for encoding in ["UTF-16le", "UTF-16be"] {
        let other = encoded(&image, encoding);
        let probe = open(&other);
        let verdict: String = probe
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .expect("checks");
        assert_eq!(verdict, "ok", "{encoding}");
        assert_eq!(
            crate::engine::sqlite::schema_of(&probe).expect("reads"),
            catalog,
            "{encoding}"
        );
        refuses_and_stands(&other, "does not name UTF-8", encoding);
    }
    let mut unnamed = image.clone();
    unnamed[56..60].copy_from_slice(&[0; 4]);
    refuses_and_stands(&unnamed, "does not name UTF-8", "no encoding");

    let mut live = holding("live-a", "live-b");
    load(&mut live, &encoded(&image, "UTF-8")).expect("the same rows in UTF-8 adopt");
    assert!(count_of(&live, "a").contains("[[1]]"));
}

/// The image with `damage` run over one index's own entries, its table left
/// alone: a table without row ids is named over the index's root page, its
/// columns the index's keys `a` and `b` and the row id `r`, and taken out of
/// the catalog again once it has written.
fn damaged(image: &[u8], index: &str, keys: &str, damage: &str) -> Vec<u8> {
    let connection = open(image);
    connection
        .execute_batch(&format!(
            "PRAGMA writable_schema = ON;
             INSERT INTO sqlite_master (type, name, tbl_name, rootpage, sql)
                 SELECT 'table', 'entries', 'entries', rootpage,
                     'CREATE TABLE entries ({keys}, r, PRIMARY KEY ({keys}, r)) WITHOUT ROWID'
                 FROM sqlite_master WHERE name = '{index}';
             PRAGMA writable_schema = RESET;"
        ))
        .expect("the index's entries are named");
    assert_eq!(connection.execute(damage, []).expect("damages"), 1);
    connection
        .execute_batch(
            "PRAGMA writable_schema = ON;
             DELETE FROM sqlite_master WHERE name = 'entries';
             PRAGMA writable_schema = RESET;",
        )
        .expect("the name is taken out");
    bytes(&connection)
}

/// Whether the image passes `check`, one of the engine's two.
fn passes(image: &[u8], check: &str) -> bool {
    let verdict: String = open(image)
        .query_row(&format!("PRAGMA {check}"), [], |row| row.get(0))
        .expect("checks");
    verdict == "ok"
}

/// **An index that disagrees with its table refuses the image.** Four
/// indexes: the store's own, the election's, and the two the engine makes for
/// a key, of one column and of two. Each is given an altered entry, a missing
/// one, one that names another row, and one more than its rows. `quick_check`
/// counts a whole index's entries and a partial index's not at all, so it
/// passes the altered entry and the one of another row in every index, and
/// every damage to the election's. The whole check passes one of the sixteen,
/// one entry more in the election's index, and there the adoption's own build
/// of that index leaves no such entry. Perturbation: judge by `quick_check`,
/// and the altered entry adopts; leave the drop of the election's indexes out
/// of the adoption, and the entry too many stands.
#[test]
fn an_index_that_disagrees_with_its_table_is_refused_and_the_store_stands() {
    let taken = holding("a", "b");
    let image = taken.image().expect("serializes");
    let catalog = taken.schema().expect("reads");
    let elected: String = taken
        .connection
        .query_row(
            "SELECT name FROM sqlite_master WHERE name LIKE 'field_elected_%'",
            [],
            |row| row.get(0),
        )
        .expect("the election's index stands");
    let last = "(SELECT max(r) FROM entries)";
    for (index, keys) in [
        ("event_kind_sequence", "a, b"),
        (elected.as_str(), "a, b"),
        ("sqlite_autoindex_things_1", "a"),
        ("sqlite_autoindex_turn_1", "a, b"),
    ] {
        let partial = index == elected;
        let refused = |what: &str, damage: String, counted: bool| {
            let what = format!("{index}: {what}");
            let altered = damaged(&image, index, keys, &damage);
            assert_eq!(
                crate::engine::sqlite::schema_of(&open(&altered)).expect("reads"),
                catalog,
                "{what}: the catalog is the store's"
            );
            assert_eq!(
                passes(&altered, "quick_check"),
                partial || !counted,
                "{what}"
            );
            refuses_and_stands(&altered, "integrity_check: ", &what);
        };
        refused(
            "an altered entry",
            format!("UPDATE entries SET a = 'zz' WHERE r = {last}"),
            false,
        );
        refused(
            "an entry of another row",
            format!("UPDATE entries SET r = 1 WHERE r = {last}"),
            false,
        );
        refused(
            "a missing entry",
            format!("DELETE FROM entries WHERE r = {last}"),
            true,
        );
        let more = format!(
            "INSERT INTO entries ({keys}, r) SELECT {keys}, 99 FROM entries WHERE r = {last}"
        );
        if !partial {
            refused("an entry too many", more, true);
            continue;
        }
        let altered = damaged(&image, index, keys, &more);
        assert!(passes(&altered, "integrity_check"), "a partial index's");
        let entries = |store: &Sqlite| -> i64 {
            store
                .connection
                .query_row(
                    &format!("SELECT count(*) FROM field INDEXED BY {index} WHERE key = 'key'"),
                    [],
                    |row| row.get(0),
                )
                .expect("counts the index's entries")
        };
        let mut live = holding("live-a", "live-b");
        load(&mut live, &altered).expect("adopts");
        assert_eq!(entries(&live), 2, "built from the rows");
    }
}
