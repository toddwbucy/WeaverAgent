//! **The examples the agent's documents give**, each byte for byte as read:
//! what the tests of both ends parse, write and compare against.

/// WeaverAgent's fixtures at [`SCHEMA_FILE_READ_AT`](crate::schema_file::SCHEMA_FILE_READ_AT), under
/// `crates/weaver-types/tests/fixtures/`, and the probes that stand on the
/// third.
pub const SEARCH: &str = include_str!("../tests/fixtures/schema-search-example.toml");
pub const RULE: &str = include_str!("../tests/fixtures/schema-one-rule.toml");
pub const PROBES: &str = include_str!("../tests/fixtures/schema-query-probes.toml");
pub const ORIGIN_PROBES: &str = include_str!("../tests/fixtures/query-origin-probes.txt");

/// **A file of every mark**: `rules` hidden, `notes` open with a write that
/// changes it, `log` taking an append, and `plain` read only by no mark.
pub const MARKED: &str = r#"
[[table]]
name = "rules"
key = "id"
access = "hidden"
column = [
  { name = "id", type = "integer", required = true },
  { name = "rule", type = "text", required = true },
]

[[table]]
name = "notes"
key = "id"
access = "open"
column = [
  { name = "id", type = "integer", required = true },
  { name = "rule", type = "text", required = true },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[table]]
name = "log"
key = "id"
column = [
  { name = "id", type = "integer", required = true },
  { name = "body", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[table]]
name = "plain"
key = "id"
column = [
  { name = "id", type = "integer", required = true },
  { name = "rule", type = "text", required = true },
]

[[append]]
name = "log_it"
table = "log"
binding = [{ column = "body", input = "received" }, { column = "origin", input = "origin" }]

[[write]]
name = "change_note"
about = "Another text for one note."
does = "change"
table = "notes"
takes = ["id", "rule"]
"#;

/// The contract's example frame (section 8.14), 162 bytes, as the
/// service transcript's `install_state` line names it.
pub const EXAMPLE_FRAME: &str = r#"{"prompt":"You are a careful assistant.","entries":[{"key":"approved-verbs","value":{"verbs":["add","check"]}},{"key":"rules","value":"Answer in one sentence."}]}"#;

/// **The schema file the transcript's `lay_schema` carries**: WeaverAgent's
/// own example, 100 bytes of the digest its line names.
pub const SCHEMA_EXAMPLE: &[u8] = b"[[table]]\nname = \"entries\"\nkey = \"key\"\n\n[[table.column]]\nname = \"key\"\ntype = \"text\"\nrequired = true\n";

/// A schema of `routes` alone, in its fixed shape.
pub const ROUTED: &str = r#"
[[table]]
name = "routes"
key = "position"
[[table.column]]
name = "position"
type = "integer"
required = true
[[table.column]]
name = "caller_kind"
type = "text"
required = true
[[table.column]]
name = "caller"
type = "integer"
required = true
[[table.column]]
name = "loop"
type = "text"
required = true
[[table.column]]
name = "approved_by"
type = "text"
required = true
[[table.column]]
name = "approved_at"
type = "text"
required = true
"#;

/// A schema of `routes` and a table `note` its one named append names.
pub fn appended() -> String {
    format!(
        "{ROUTED}\n[[table]]\nname = \"note\"\nkey = \"id\"\n\
         [[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n\
         [[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n\
         [[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = true\n\
         [[append]]\nname = \"keep\"\ntable = \"note\"\n\
         binding = [{{ column = \"origin\", input = \"origin\" }}, {{ column = \"body\", input = \"received\" }}]\n"
    )
}
