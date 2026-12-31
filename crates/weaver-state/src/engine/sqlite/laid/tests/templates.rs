//! **The pieces of each template fit** (`templates/README.md`): every folder of
//! `templates/`, its digests, its schema and its queries in the store, its loop's
//! asks, and the rules admin lays its rows and its prompt by; and the Chat
//! template's searches, which answer as the /remember schema's do.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use weaver_types::{FIXED_TABLES, Occasion, QUERIES_TABLE, TableRow, TablesUnderCheck};

use super::remember::{append, ask, search, talk, talked};
use super::*;
use crate::store::RowQueries;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../templates");
const REMEMBER: &str =
    include_str!("../../../../../../../docs/crates/weaver-coordinator/Loops/remember-schema.toml");

/// **Each version and its list's sha256.** A new version adds a line. A line
/// is edited only until a release of Weaver Web carries its version
/// (`templates/README.md`), and never after.
const HELD: &[(&str, &str)] = &[(
    "chat/1",
    "38479a2abbc126666943b17410c94df8f5be39a101994bed5f58ba8164cf6df9",
)];

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct List {
    name: String,
    version: u64,
    about: String,
    starts: String,
    connector: String,
    files: BTreeMap<String, String>,
    #[serde(rename = "loop")]
    laid_loop: LaidLoop,
    settings: Settings,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct LaidLoop {
    name: String,
    max_decodes: u32,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Settings {
    context_capacity: u32,
    reply_tokens: u32,
}

pub(super) struct Template {
    folder: PathBuf,
    list: List,
}

impl Template {
    fn open(folder: &Path) -> Template {
        let list = std::fs::read_to_string(folder.join("template.toml")).expect("the list");
        Template {
            folder: folder.to_path_buf(),
            list: toml::from_str(&list).unwrap_or_else(|e| panic!("{folder:?}: {e}")),
        }
    }

    fn text(&self, file: &str) -> String {
        std::fs::read_to_string(self.folder.join(file)).expect("a file of the template")
    }

    pub(super) fn schema(&self) -> SchemaFile {
        weaver_types::parse_schema(self.text("schema.toml").as_bytes()).expect("the schema parses")
    }

    /// The rows of `queries` as an install carries them: each `[[query]]` with
    /// an approval added.
    pub(super) fn queries(&self) -> Vec<TableRow> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            query: Vec<TableRow>,
        }
        let file: File = toml::from_str(&self.text("queries.toml")).expect("the queries read");
        file.query
            .into_iter()
            .map(|mut row| {
                row.insert("approved_by".into(), json!("pe-1"));
                row.insert("approved_at".into(), json!("2026-12-28T00:00:00Z"));
                row
            })
            .collect()
    }

    /// A store standing the schema with the rows landed.
    pub(super) fn store(&self) -> Sqlite {
        let mut store = Sqlite::stand().expect("stands");
        store
            .stand_schema(&self.schema())
            .expect("every query and append of the schema proves");
        let rows = serde_json::to_string(&self.queries()).expect("spells");
        store
            .land(&install_write("r", 1, QUERIES_TABLE, &rows))
            .expect("the rows land");
        store
    }
}

/// The folders, `<name>/<version>`.
fn folders() -> BTreeSet<String> {
    let within = |path: &Path| -> Vec<String> {
        std::fs::read_dir(path)
            .expect("a directory")
            .map(|entry| entry.expect("an entry"))
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().into_string().expect("a name"))
            .collect()
    };
    let root = Path::new(ROOT);
    within(root)
        .into_iter()
        .flat_map(|name| {
            within(&root.join(&name))
                .into_iter()
                .map(move |version| format!("{name}/{version}"))
        })
        .collect()
}

fn templates() -> Vec<Template> {
    folders()
        .iter()
        .map(|folder| Template::open(&Path::new(ROOT).join(folder)))
        .collect()
}

pub(super) fn chat() -> Template {
    Template::open(&Path::new(ROOT).join("chat/1"))
}

/// **Every folder is the version held here, unchanged**: its list has the digest
/// held here, and names exactly the files beside it, each by its digest.
/// Perturbation: change one byte of any file.
#[test]
fn every_template_is_the_version_held() {
    let held: BTreeSet<String> = HELD.iter().map(|(at, _)| at.to_string()).collect();
    assert_eq!(folders(), held);
    for (at, digest) in HELD {
        let folder = Path::new(ROOT).join(at);
        let template = Template::open(&folder);
        let list = &template.list;
        assert_eq!(format!("{}/{}", list.name, list.version), *at);
        for said in [&list.about, &list.starts, &list.connector] {
            assert!(!said.is_empty(), "{at}");
        }
        let standing: BTreeMap<String, String> = std::fs::read_dir(&folder)
            .expect("a directory")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.file_name().is_some_and(|name| name != "template.toml"))
            .map(|path| {
                let name = path.file_name().unwrap().to_str().unwrap().to_string();
                (name, sha(&std::fs::read(&path).expect("a file")))
            })
            .collect();
        assert_eq!(list.files, standing, "{at}");
        let found = sha(&std::fs::read(folder.join("template.toml")).unwrap());
        assert_eq!(found, *digest, "{at}: not the version held");
    }
}

/// **An install of the template's rows passes admin's checks, the store proves
/// every query as a load does, and the loop asks only for what stands**, with
/// exactly its parameters, and changes rows only by the schema's writes and
/// appends, with exactly what each takes. Perturbations: rename a row; add a
/// parameter to one; route to a loop of another name; leave a column out of a
/// change.
#[test]
fn every_templates_rows_prove_and_its_loop_finds_them() {
    for template in templates() {
        let at = template.folder.display();
        let schema = template.schema();
        let mut rows: BTreeMap<String, Vec<TableRow>> = FIXED_TABLES
            .iter()
            .filter(|fixed| schema.table.iter().any(|table| table.name == fixed.name))
            .map(|fixed| (fixed.name.to_string(), Vec::new()))
            .collect();
        rows.insert(QUERIES_TABLE.into(), template.queries());
        let Value::Object(route) = json!({
            "position": 1, "caller_kind": "uid", "caller": 1000,
            "loop": template.list.laid_loop.name,
            "approved_by": "pe-1", "approved_at": "2026-12-28T00:00:00Z",
        }) else {
            unreachable!()
        };
        assert!(rows.contains_key("routes"), "{at}: a serving load needs it");
        rows.insert("routes".into(), vec![route]);
        weaver_types::check_tables(
            &TablesUnderCheck {
                schema: &schema,
                rows: &rows,
                agent_uid: 2000,
                agent_groups: &[2000],
                occasion: Occasion::Load {
                    laid_loops: std::slice::from_ref(&template.list.laid_loop.name),
                },
            },
            &sha,
        )
        .unwrap_or_else(|refused| panic!("{at}: {refused:?}"));

        let store = template.store();
        let RowQueries::Proved(proved) = store.row_queries() else {
            panic!("{at}: {:?}", store.row_queries())
        };
        assert_eq!(proved.len(), template.queries().len(), "{at}");

        let mut standing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for query in &schema.query {
            let names = query.parameters.iter().map(|p| p.name.clone()).collect();
            standing.insert(query.name.clone(), names);
        }
        for row in template.queries() {
            let names = row["parameters"].as_array().expect("a list").iter();
            let names = names.map(|p| p["name"].as_str().unwrap().to_string());
            standing.insert(row["name"].as_str().unwrap().into(), names.collect());
        }
        let source = template.text("loop.py");
        let asked = asks(&source, "board.query(");
        assert!(!asked.is_empty(), "{at}: the scan reads the loop's asks");
        for (name, parameters) in asked {
            assert_eq!(standing.get(&name), Some(&parameters), "{at}: {name}");
        }

        // What a change takes from the loop: a write's `takes`, and the columns
        // of an append that the harness does not fill.
        let mut taken: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for write in &schema.write {
            taken.insert(write.name.clone(), write.takes.iter().cloned().collect());
        }
        for append in &schema.append {
            use weaver_types::AppendInput::{Origin, Time, Turn};
            let bound = append.binding.iter();
            let bound = bound.filter(|b| !matches!(b.input, Turn | Time | Origin));
            taken.insert(
                append.name.clone(),
                bound.map(|b| b.column.clone()).collect(),
            );
        }
        for (name, columns) in asks(&source, "board.change_state(") {
            assert_eq!(taken.get(&name), Some(&columns), "{at}: {name}");
        }
    }
}

/// The loop's `board.query("NAME", {...})` or `board.change_state("NAME",
/// {...})` calls, as `call` says: each name and the members of its object. A call
/// in another form stops the test, so none goes unread.
fn asks(source: &str, call: &str) -> Vec<(String, BTreeSet<String>)> {
    source
        .split(call)
        .skip(1)
        .map(|call| {
            let (name, rest) = call
                .strip_prefix('"')
                .and_then(|rest| rest.split_once("\", {"))
                .expect("an ask is by its name and an object");
            let body = rest.split_once("})").expect("the object ends").0;
            let members = body.split('"').collect::<Vec<_>>();
            let names = members
                .windows(2)
                .filter(|pair| pair[1].starts_with(':'))
                .map(|pair| pair[0].to_string())
                .collect();
            (name.to_string(), names)
        })
        .collect()
}

/// **The prompt, the loop's name and the settings pass the rules an agent is
/// made by.** Perturbations: end the prompt in a line feed; give a reply the
/// whole context.
#[test]
fn every_templates_prompt_and_settings_are_admitted() {
    for template in templates() {
        let at = template.folder.display();
        let prompt = template.text("prompt.md");
        let spelled = serde_json::to_string(&prompt).expect("spells").len() - 2;
        assert!(
            !prompt.is_empty()
                && prompt.chars().all(weaver_types::prompt_admits)
                && spelled <= weaver_types::PROMPT_ESCAPED_BOUND
                && prompt.trim() == prompt,
            "{at}: the prompt"
        );
        let list = &template.list;
        assert!(weaver_types::loop_name_admitted(&list.laid_loop.name));
        assert!(list.laid_loop.max_decodes >= 1, "{at}");
        // The loop keeps a quarter of the context for what it brings back, so
        // a reply past that would crowd it out.
        assert!(
            list.settings.reply_tokens >= 1
                && list.settings.reply_tokens <= list.settings.context_capacity / 4,
            "{at}: the reply fits the context"
        );
    }
}

/// **The Chat template holds all of the /remember loop's schema**, so the loop
/// finds what it was written against: each table, append and the election as
/// they stand there, and each query in the schema or, the same text and
/// parameters, as a row. Perturbation: change a word of a query's text.
#[test]
fn the_chat_template_holds_the_remember_schema() {
    let base = weaver_types::parse_schema(REMEMBER.as_bytes()).expect("parses");
    let schema = chat().schema();
    for table in &base.table {
        assert!(schema.table.contains(table), "{}", table.name);
    }
    assert_eq!(schema.append, base.append);
    assert_eq!(schema.election, base.election);
    let rows = weaver_types::row_queries(&schema, &chat().queries()).expect("the rows read");
    for query in &base.query {
        let held = schema
            .query
            .iter()
            .chain(rows.iter().map(|row| &row.query))
            .find(|held| held.name == query.name)
            .unwrap_or_else(|| panic!("{} stands", query.name));
        assert_eq!(
            (&held.sql, &held.parameters, held.translate_returns),
            (&query.sql, &query.parameters, query.translate_returns),
            "{}",
            query.name
        );
    }
}

/// **The Chat template's search answers as the /remember schema's does**, held
/// as a row, and leaves out what its own loop writes. Its other rows answer
/// what an act will put in the empty tables.
#[test]
fn the_chat_templates_rows_answer() {
    let source = chat().text("loop.py");
    assert!(source.contains(r#"MARK = "[From the record]""#));
    let mut store = talk(chat().store());
    let before = talked();
    for words in [&["dog", "eat"][..], &["Rex"], &["zebra"], &["kettle"], &[]] {
        assert_eq!(
            search(&store, words, "", "~"),
            search(&before, words, "", "~"),
            "{words:?}"
        );
    }
    assert_eq!(search(&store, &["dog", "eat"], "", "~").len(), 2);

    // The row's own sentence comes with its rows, and the loop reads it.
    let asked = r#"{"words":"[\"dog\"]","since":"","until":"~","most":6,"caller":"operator"}"#;
    let frame = ask(&store, "search_said", asked)["frame"].clone();
    let frame = frame.as_str().expect("the row holds a frame");
    assert!(frame.contains("you remember"), "{frame}");
    assert!(source.contains(r#"found["frame"]"#));

    append(&mut store, "add_note", "notes", "note", "The dog is Rex.");
    let notes = r#"{"words":"[\"rex\"]","most":6,"caller":"agent"}"#;
    assert_eq!(
        ask(&store, "search_notes", notes)["rows"],
        json!([[1, "2026-12-20T09:01:00Z", "model", 1, "The dog is Rex."]])
    );
    let thing = |place: &str, name: &str, amount: Value| {
        json!({
            "place": place, "name": name, "value": "brass", "amount": amount,
            "turn": "t-1", "at": "2026-12-20T09:01:00Z", "origin": "operator",
        })
    };
    let held = json!([
        thing("inventory", "lamp", json!(1)),
        thing("inventory", "coin", json!(3)),
        thing("room", "door", Value::Null),
    ]);
    store
        .land(&install_write("r", 2, "working", &held.to_string()))
        .expect("the rows land");
    let within = r#"{"place":"inventory","most":9}"#;
    assert_eq!(
        ask(&store, "working_in", within)["rows"],
        json!([
            ["coin", "brass", 3, "2026-12-20T09:01:00Z", "operator"],
            ["lamp", "brass", 1, "2026-12-20T09:01:00Z", "operator"]
        ])
    );
}

/// **Every table of Chat's schema states its access**, on the operator's
/// approval of 2026-12-28: the notes and the working data are the agent's own,
/// a pair and a crossing of the gate are added and never changed, the rules and the
/// risky words are hidden, and every other table is read. Its five writes prove.
#[test]
fn every_table_of_chat_states_its_access() {
    use weaver_types::TableAccess::{Adds, Hidden, Open, Read};
    let source = include_str!("../../../../../../../templates/chat/1/schema.toml");
    let schema = weaver_types::parse_schema(source.as_bytes()).expect("it parses");
    for table in &schema.table {
        let stated = match table.name.as_str() {
            "notes" | "working" => Open,
            "ste_pairs" | "exchange" => Adds,
            "supervisory" | "risky_words" => Hidden,
            _ => Read,
        };
        assert_eq!(table.access, Some(stated), "{}", table.name);
    }
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the schema stands");
    let named: Vec<&str> = store.writes().iter().map(|w| w.name.as_str()).collect();
    assert_eq!(
        named,
        [
            "change_note",
            "remove_note",
            "add_working",
            "change_working",
            "remove_working"
        ]
    );
}
