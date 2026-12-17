//! `lay-schema`, per `weaver-admin-Spec` section 4 (the schema, laid), and
//! the inventory's judgment of the laid file. Each test names the
//! perturbation it was watched to fail under.

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

use weaver_types::{FieldName, LifecycleAnswer, LifecycleRefusal, SchemaInput, StateSchema};

use super::*;
use crate::ServiceConfig;
use crate::tests::log_config;

/// A serving declaration the floor's parse takes, naming no schema.
const DECLARATION_TEXT: &str = concat!(
    "session = \"s-1\"\n",
    "tool-set = []\n",
    "\n",
    "[spu-instruction.decoder]\n",
    "residual-readout-election = false\n",
    "tunable-values = {}\n",
    "\n",
    "[spu-instruction.decoder.model-binding]\n",
    "artifact = \"qwen3-4b-instruct\"\n",
    "devices = [0]\n",
    "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
    "file-type = \"bf16\"\n",
    "\n",
    "[gate-instruction.access-rule]\n",
    "allowed-uids = [1000]\n",
    "allowed-gids = []\n",
    "denied-uids = []\n",
    "\n",
    "[trace-sink]\n",
    "kind = \"file\"\n",
    "path = \"/var/lib/weaver/alpha/trace.ndjson\"\n",
    "create = true\n",
);

/// Template 1, the floor's fixture.
const TEMPLATE_1: &[u8] =
    include_bytes!("../../../weaver-types/tests/fixtures/schema-template-1.toml");

struct Fixture {
    config: ServiceConfig,
    _base: crate::scratch::Scratch,
}

impl Fixture {
    fn new(tag: &str, declaration: &str) -> Fixture {
        let (mut config, base) = log_config(tag);
        std::fs::create_dir_all(config.territory.join("save-points")).unwrap();
        config.territory_fd = Some(crate::save_points::open_directory(&config.territory).unwrap());
        let fixture = Fixture {
            config,
            _base: base,
        };
        fixture.put("agent.toml", declaration.as_bytes());
        fixture
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.config.territory.join(name)
    }

    /// A file of the territory as the lay would leave one: 0640, the
    /// access group's.
    fn put(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.path(name), bytes).unwrap();
        std::fs::set_permissions(self.path(name), std::fs::Permissions::from_mode(0o640)).unwrap();
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(name)).ok()
    }

    fn lay(
        &self,
        input: &[u8],
    ) -> (
        Result<LifecycleAnswer, LifecycleRefusal>,
        Option<SchemaLogged>,
    ) {
        assert!(
            self.settle(),
            "the fixture's run lock was still held after 2 seconds: a forked child of another test \
             has not exec'd, or a lock leaked"
        );
        self.lay_now(input)
    }

    /// The lay at once, the run lock not settled: for the test that holds
    /// the lock on purpose.
    fn lay_now(
        &self,
        input: &[u8],
    ) -> (
        Result<LifecycleAnswer, LifecycleRefusal>,
        Option<SchemaLogged>,
    ) {
        let mut laid = None;
        let mut wrote = None;
        let answer = lay(&self.config, input, &mut laid, &mut wrote);
        (answer, wrote)
    }

    /// **The run lock settled before a lay**: another test's thread that
    /// forks while a lay holds this fixture's run lock carries the lock's
    /// open description into its child until that child execs, so a second
    /// lay at once meets a holder no run is. Waits, at most 2 seconds, for
    /// no description to hold it, and answers whether none does, so a wait
    /// that gives up names itself rather than failing as `AgentRunning`.
    fn settle(&self) -> bool {
        let run_directory = self.config.run_directory();
        for _ in 0..200 {
            if !crate::start::run_lock_held(&run_directory).unwrap_or(true) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    fn lock_files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.config.run_directory())
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

fn sha(bytes: &[u8]) -> String {
    loop_folder::hex_digest(bytes)
}

/// The service's frame: the line exactly as it writes one, then the bytes.
fn framed(bytes: &[u8], version: u64, origin: &str) -> Vec<u8> {
    framed_as(bytes, &sha(bytes), version, origin)
}

fn framed_as(bytes: &[u8], sha256: &str, version: u64, origin: &str) -> Vec<u8> {
    let mut input = format!(
        "{{\"length\":{},\"sha256\":\"{sha256}\",\"form\":\"schema\",\"version\":{version},\"origin\":{}}}\n",
        bytes.len(),
        serde_json::to_string(origin).unwrap()
    )
    .into_bytes();
    input.extend_from_slice(bytes);
    input
}

/// A frame whose line is `line` and whose bytes are template 1.
fn with_line(line: &str) -> Vec<u8> {
    let mut input = line.as_bytes().to_vec();
    input.push(b'\n');
    input.extend_from_slice(TEMPLATE_1);
    input
}

fn named(bytes: &[u8], version: u64, origin: &str) -> StateSchema {
    StateSchema {
        sha256: sha(bytes),
        version,
        origin: origin.into(),
    }
}

fn refused_laid() -> Result<LifecycleAnswer, LifecycleRefusal> {
    Err(LifecycleRefusal::SchemaRefused {
        cause: SchemaInput::Laid,
        field: None,
    })
}

fn state_schema() -> LifecycleRefusal {
    LifecycleRefusal::ConfigInvalid {
        field: Some(FieldName("state-schema".into())),
    }
}

/// **The input is judged before any lock**, step 1: a line out of its form,
/// a member added, bytes short of the count, a digest that disagrees, bytes
/// holding a NUL, a `version` or an `origin` outside its rule, an `origin`
/// spelled other than the service spells it, and a count past the file's
/// bound each refuse naming the cause, and no lock file is made.
/// Perturbation: take the invocation lock before the frame, and a lock file
/// stands; drop the version's rule from the frame's line, and its rows pass
/// step 1.
#[test]
fn the_input_is_judged_before_any_lock() {
    let fx = Fixture::new("lay-input", DECLARATION_TEXT);
    let before = fx.lock_files();
    let refused = |input: Vec<u8>, cause: SchemaInput, what: &str| {
        let (answer, wrote) = fx.lay(&input);
        assert_eq!(
            answer,
            Err(LifecycleRefusal::SchemaRefused { cause, field: None }),
            "{what}"
        );
        assert_eq!(wrote, None, "{what}: nothing logged as written");
    };
    let good = framed(TEMPLATE_1, 1, "sv-1");
    let line_end = good.iter().position(|b| *b == b'\n').unwrap();
    let line = std::str::from_utf8(&good[..line_end]).unwrap();
    refused(b"not a frame\n".to_vec(), SchemaInput::Frame, "out of form");
    refused(
        with_line(&line.replace("\"sv-1\"}", "\"sv-1\",\"more\":1}")),
        SchemaInput::Frame,
        "a member added",
    );
    refused(
        with_line(&line.replace(",\"form\":\"schema\"", "")),
        SchemaInput::Frame,
        "no form",
    );
    let mut short = good.clone();
    short.pop();
    refused(short, SchemaInput::Frame, "bytes short of the count");
    refused(
        framed_as(TEMPLATE_1, &sha(b"other"), 1, "sv-1"),
        SchemaInput::Digest,
        "a digest that disagrees",
    );
    let nul = b"about = \"a\0\"\n";
    refused(framed(nul, 1, "sv-1"), SchemaInput::Encoding, "a NUL");
    refused(
        framed(TEMPLATE_1, 0, "sv-1"),
        SchemaInput::Frame,
        "version 0",
    );
    refused(
        framed(TEMPLATE_1, i64::MAX as u64 + 1, "sv-1"),
        SchemaInput::Frame,
        "a version past 2^63 - 1",
    );
    refused(
        with_line(&line.replace("\"version\":1", "\"version\":01")),
        SchemaInput::Frame,
        "a leading zero",
    );
    refused(
        framed(TEMPLATE_1, 1, ""),
        SchemaInput::Frame,
        "an empty origin",
    );
    refused(
        framed(TEMPLATE_1, 1, "a\tb"),
        SchemaInput::Frame,
        "a tab in the origin",
    );
    refused(
        framed(TEMPLATE_1, 1, &"o".repeat(256)),
        SchemaInput::Frame,
        "an origin past 255 bytes",
    );
    refused(
        with_line(&line.replace("\"sv-1\"", "\"\\u0073v-1\"")),
        SchemaInput::Frame,
        "an origin spelled otherwise",
    );
    let past = vec![b'#'; weaver_types::SCHEMA_FILE_BOUND + 1];
    refused(
        framed(&past, 1, "sv-1"),
        SchemaInput::Frame,
        "a count past 65536",
    );
    assert_eq!(fx.lock_files(), before, "no lock file is made");
    assert_eq!(fx.read(SCHEMA_FILE), None);
}

/// **A version at 2^63 - 1 and an origin of 255 printable bytes pass the
/// frame**, so the rules' tops are admitted. Perturbation: bound the
/// version's digits at 18, and the top refuses `frame`.
#[test]
fn the_frames_tops_are_admitted() {
    let fx = Fixture::new("lay-tops", DECLARATION_TEXT);
    let origin = "~".repeat(255);
    let (answer, _) = fx.lay(&framed(TEMPLATE_1, i64::MAX as u64, &origin));
    assert!(
        matches!(answer, Ok(LifecycleAnswer::SchemaLaid { version, .. }) if version == i64::MAX as u64),
        "{answer:?}"
    );
}

/// **A new agent's lay writes the file, then the key**: the file the access
/// group's, `0640`, holding the frame's bytes; the declaration its bytes as
/// they stood with `[state-schema]` appended, which parses to the frame's
/// three; and the answer `again` false, logged as `both`. Perturbation:
/// drop step 6, and the re-judgment refuses `state-schema`.
#[test]
fn a_new_agents_lay_writes_the_file_then_the_key() {
    let fx = Fixture::new("lay-new", DECLARATION_TEXT);
    let origin = "sv-\"quoted\"\\slash";
    let (answer, wrote) = fx.lay(&framed(TEMPLATE_1, 3, origin));
    assert_eq!(
        answer,
        Ok(LifecycleAnswer::SchemaLaid {
            sha256: sha(TEMPLATE_1),
            bytes: TEMPLATE_1.len() as u64,
            version: 3,
            origin: origin.into(),
            again: false,
        })
    );
    assert_eq!(wrote.map(|logged| logged.wrote), Some("both"));
    assert_eq!(fx.read(SCHEMA_FILE).as_deref(), Some(TEMPLATE_1));
    let metadata = std::fs::metadata(fx.path(SCHEMA_FILE)).unwrap();
    assert_eq!(metadata.mode() & 0o7777, 0o640);
    assert_eq!(metadata.gid(), fx.config.access_gid);
    let declaration = String::from_utf8(fx.read("agent.toml").unwrap()).unwrap();
    assert!(
        declaration.starts_with(DECLARATION_TEXT),
        "the rest is kept"
    );
    let parsed = weaver_types::parse(&declaration).unwrap();
    assert_eq!(parsed.state_schema, Some(named(TEMPLATE_1, 3, origin)));
    let metadata = std::fs::metadata(fx.path("agent.toml")).unwrap();
    assert_eq!(metadata.mode() & 0o7777, 0o640);
    assert_eq!(metadata.gid(), fx.config.access_gid);
    assert_eq!(fx.read(SCHEMA_PARTIAL), None);
    assert_eq!(fx.read(DECLARATION_PARTIAL), None);
}

/// **A declaration with no final line feed gains one before the table**, so
/// its last line is never joined to `[state-schema]`. Perturbation: drop the
/// line feed, and the parse refuses the joined line.
#[test]
fn a_declaration_without_a_final_line_feed_gains_one() {
    let unterminated = DECLARATION_TEXT.trim_end_matches('\n');
    let fx = Fixture::new("lay-unterminated", unterminated);
    let (answer, _) = fx.lay(&framed(TEMPLATE_1, 1, "sv-1"));
    assert!(
        matches!(answer, Ok(LifecycleAnswer::SchemaLaid { .. })),
        "{answer:?}"
    );
    let declaration = String::from_utf8(fx.read("agent.toml").unwrap()).unwrap();
    assert!(declaration.starts_with(&format!("{unterminated}\n[state-schema]\n")));
}

/// **The same lay asked again writes nothing and answers `again`**: the
/// file and the declaration stand byte for byte as the first lay left them.
/// Perturbation: drop the `Neither` case, and the second lay refuses `laid`.
#[test]
fn the_same_lay_again_writes_nothing() {
    let fx = Fixture::new("lay-again", DECLARATION_TEXT);
    let input = framed(TEMPLATE_1, 1, "sv-1");
    assert!(fx.lay(&input).0.is_ok());
    let (file, declaration) = (fx.read(SCHEMA_FILE), fx.read("agent.toml"));
    let (answer, wrote) = fx.lay(&input);
    assert!(
        matches!(answer, Ok(LifecycleAnswer::SchemaLaid { again: true, .. })),
        "{answer:?}"
    );
    assert_eq!(wrote.map(|logged| logged.wrote), Some("neither"));
    assert_eq!(fx.read(SCHEMA_FILE), file);
    assert_eq!(fx.read("agent.toml"), declaration);
}

/// **Nothing laid is ever replaced**: other bytes, another `version` and
/// another `origin` each refuse `laid` with the file and the declaration as
/// they stood. Perturbation: drop the comparison of the declaration's
/// members, and the other version's row answers `again`.
#[test]
fn a_laid_schema_is_never_replaced() {
    let fx = Fixture::new("lay-replace", DECLARATION_TEXT);
    assert!(fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0.is_ok());
    let (file, declaration) = (fx.read(SCHEMA_FILE), fx.read("agent.toml"));
    let other = b"[[query]]\nname = \"one\"\nsql = \"SELECT 1\"\n";
    for (input, what) in [
        (framed(other, 1, "sv-1"), "other bytes"),
        (framed(TEMPLATE_1, 2, "sv-1"), "another version"),
        (framed(TEMPLATE_1, 1, "sv-2"), "another origin"),
    ] {
        let (answer, wrote) = fx.lay(&input);
        assert_eq!(answer, refused_laid(), "{what}");
        assert_eq!(wrote.map(|logged| logged.wrote), Some("neither"), "{what}");
        assert_eq!(fx.read(SCHEMA_FILE), file, "{what}: the file stands");
        assert_eq!(
            fx.read("agent.toml"),
            declaration,
            "{what}: so does the key"
        );
    }
}

/// **A lay stopped between its two writes is completed by the same lay**:
/// the file stands with these bytes and the declaration names no schema, so
/// the key alone is written. A key naming a schema with no file, and a file
/// of other bytes with no key, each refuse `laid`. Perturbation: drop the
/// `Key` case, and the stopped lay refuses `laid`.
#[test]
fn a_lay_stopped_between_its_writes_is_completed() {
    let fx = Fixture::new("lay-stopped", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, TEMPLATE_1);
    let (answer, wrote) = fx.lay(&framed(TEMPLATE_1, 1, "sv-1"));
    assert!(
        matches!(answer, Ok(LifecycleAnswer::SchemaLaid { again: false, .. })),
        "{answer:?}"
    );
    assert_eq!(wrote.map(|logged| logged.wrote), Some("key"));
    assert_eq!(
        weaver_types::parse(&String::from_utf8(fx.read("agent.toml").unwrap()).unwrap())
            .unwrap()
            .state_schema,
        Some(named(TEMPLATE_1, 1, "sv-1"))
    );

    let keyed = with_key(DECLARATION_TEXT, &named(TEMPLATE_1, 1, "sv-1"));
    let fx = Fixture::new("lay-key-no-file", &keyed);
    assert_eq!(fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0, refused_laid());
    assert_eq!(fx.read(SCHEMA_FILE), None, "no file is laid under a key");

    let fx = Fixture::new("lay-other-file", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, b"# another\n");
    assert_eq!(fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0, refused_laid());
    assert_eq!(fx.read(SCHEMA_FILE).as_deref(), Some(&b"# another\n"[..]));
}

/// **A file that stands and does not judge refuses `BoundaryUnverified`**,
/// never read as no file: open to the world, or a link. Perturbation: drop
/// the mode's judgment, and the open file is read and the lay completes.
#[test]
fn a_standing_file_that_does_not_judge_refuses() {
    let fx = Fixture::new("lay-open-file", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, TEMPLATE_1);
    std::fs::set_permissions(fx.path(SCHEMA_FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    let fx = Fixture::new("lay-link", DECLARATION_TEXT);
    fx.put("elsewhere", TEMPLATE_1);
    std::os::unix::fs::symlink(fx.path("elsewhere"), fx.path(SCHEMA_FILE)).unwrap();
    assert_eq!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    // **Of one link** (Spec section 9): a second name refuses, at the lay
    // and at the inventory alike, though the bytes are the frame's.
    // Perturbation: drop the link count, and both pass.
    let fx = Fixture::new("lay-two-names", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, TEMPLATE_1);
    std::fs::hard_link(fx.path(SCHEMA_FILE), fx.path("second-name")).unwrap();
    assert_eq!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert_eq!(
        read_laid(fx.config.territory_fd().unwrap(), fx.config.access_gid).err(),
        Some(LifecycleRefusal::BoundaryUnverified)
    );
}

/// **`laid` names only bytes laid or found laid** (Spec section 8): a lay
/// refused before its file was laid or found, by the grammar, by another
/// schema standing or by a run holding the lock, leaves `laid` `None`; a
/// new lay, a repeat and a completion name the frame's. Perturbation: set
/// `laid` once the frame is read, and the refusals name it.
#[test]
fn laid_names_only_bytes_laid_or_found_laid() {
    let run = |fx: &Fixture, input: &[u8], settle: bool| {
        if settle {
            assert!(fx.settle(), "the run lock settled");
        }
        let (mut laid, mut wrote) = (None, None);
        let answer = lay(&fx.config, input, &mut laid, &mut wrote);
        (answer.is_ok(), laid)
    };
    let frame = framed(TEMPLATE_1, 1, "sv-1");
    let named_laid = Some((sha(TEMPLATE_1), TEMPLATE_1.len() as u64));
    let fx = Fixture::new("laid-grammar", DECLARATION_TEXT);
    let ungrammatical = b"[[table]]\nname = \"Event\"\n";
    assert_eq!(
        run(&fx, &framed(ungrammatical, 1, "sv-1"), true),
        (false, None)
    );
    let fx = Fixture::new("laid-other", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, b"# another schema\n");
    assert_eq!(run(&fx, &frame, true), (false, None));
    let fx = Fixture::new("laid-running", DECLARATION_TEXT);
    {
        let _held = crate::start::take_run_lock(&fx.config.run_directory())
            .unwrap()
            .expect("free");
        assert_eq!(run(&fx, &frame, false), (false, None));
    }
    let fx = Fixture::new("laid-new", DECLARATION_TEXT);
    assert_eq!(run(&fx, &frame, true), (true, named_laid.clone()), "laid");
    assert_eq!(
        run(&fx, &frame, true),
        (true, named_laid.clone()),
        "found laid"
    );
    let fx = Fixture::new("laid-key", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, TEMPLATE_1);
    assert_eq!(
        run(&fx, &frame, true),
        (true, named_laid),
        "found, the key written"
    );
}

/// **The declaration and the bytes are judged under the locks**, step 3: a
/// diagnostic binding refuses `ConfigInvalid` naming `state-schema`, a
/// declaration that does not parse refuses as the parse names it, and bytes
/// the grammar refuses refuse `grammar` naming the parse's member. Nothing is
/// written. Perturbation: drop the kind's judgment, and the diagnostic
/// declaration lays a file.
#[test]
fn the_declaration_and_the_bytes_are_judged() {
    let diagnostic = format!("binding-kind = \"diagnostic\"\n{DECLARATION_TEXT}").replace(
        "[gate-instruction.access-rule]\nallowed-uids = [1000]\nallowed-gids = []\ndenied-uids = []\n",
        "",
    );
    weaver_types::parse(&diagnostic).expect("the diagnostic fixture parses");
    let fx = Fixture::new("lay-diagnostic", &diagnostic);
    assert_eq!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(state_schema())
    );
    assert_eq!(fx.read(SCHEMA_FILE), None);

    let fx = Fixture::new("lay-unparsed", &format!("extra = 1\n{DECLARATION_TEXT}"));
    assert_eq!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(FieldName("extra".into()))
        })
    );

    let fx = Fixture::new("lay-grammar", DECLARATION_TEXT);
    let ungrammatical = b"[[table]]\nname = \"event\"\nkey = \"k\"\n[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n";
    assert_eq!(
        fx.lay(&framed(ungrammatical, 1, "sv-1")).0,
        Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Grammar,
            field: Some(FieldName("table.0.name".into())),
        })
    );
    assert_eq!(fx.read(SCHEMA_FILE), None);
    assert_eq!(
        fx.read("agent.toml").as_deref(),
        Some(DECLARATION_TEXT.as_bytes())
    );
}

/// **A run lock held refuses `AgentRunning`**, step 2, nothing written.
/// Perturbation: let the lay go on where the run lock is held, and it lays.
#[test]
fn a_held_run_lock_refuses_agent_running() {
    let fx = Fixture::new("lay-running", DECLARATION_TEXT);
    let _held = crate::start::take_run_lock(&fx.config.run_directory())
        .unwrap()
        .expect("free");
    assert_eq!(
        fx.lay_now(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(LifecycleRefusal::AgentRunning)
    );
    assert_eq!(fx.read(SCHEMA_FILE), None);
}

/// **The ladder's whole Unloaded judgment is asked under the locks**,
/// step 2, as `install-state` asks it: a cgroup record standing in the run
/// directory that does not read refuses `BoundaryUnverified`, nothing
/// written, though the run lock is free. Perturbation: drop
/// `require_unloaded`, and the lay writes both.
#[test]
fn the_ladder_judges_the_agent_unloaded() {
    let fx = Fixture::new("lay-ladder", DECLARATION_TEXT);
    std::fs::create_dir_all(fx.config.run_directory()).unwrap();
    std::fs::write(
        fx.config.run_directory().join(crate::containment::RECORD),
        b"not a record",
    )
    .unwrap();
    assert_eq!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert_eq!(fx.read(SCHEMA_FILE), None);
    assert_eq!(
        fx.read("agent.toml").as_deref(),
        Some(DECLARATION_TEXT.as_bytes())
    );
}

/// **The file is laid by `RENAME_NOREPLACE`**, step 5: a `schema.toml` that
/// appears at the name between step 4's read and the rename is never
/// replaced, the lay refusing `laid` with its temporary removed.
/// Perturbation: rename with no flag, and the standing bytes are replaced.
#[test]
fn a_file_appearing_at_the_name_is_never_replaced() {
    let fx = Fixture::new("lay-noreplace", DECLARATION_TEXT);
    fx.put(SCHEMA_FILE, b"# laid by another\n");
    let territory = fx.config.territory_fd().unwrap();
    assert_eq!(
        lay_file(territory, fx.config.file_owner(), TEMPLATE_1),
        Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Laid,
            field: None,
        })
    );
    assert_eq!(
        fx.read(SCHEMA_FILE).as_deref(),
        Some(&b"# laid by another\n"[..])
    );
    assert_eq!(fx.read(SCHEMA_PARTIAL), None);
}

/// **An edit of the declaration while the lay held its locks refuses
/// `BoundaryUnverified`, never `laid`**, step 6: the temporary is removed,
/// the declaration is not renamed, and the edit stands; the file step 5 laid
/// stands, and the same lay asked again completes it. Perturbations: drop
/// the second read's comparison, and the edit is lost under the appended
/// key; answer `laid` again, and the refusal's row fails.
#[test]
fn an_edit_under_the_locks_is_never_lost() {
    let fx = Fixture::new("lay-edited", DECLARATION_TEXT);
    let edited = format!("{DECLARATION_TEXT}# the operator's edit\n");
    fx.put("agent.toml", edited.as_bytes());
    let territory = fx.config.territory_fd().unwrap();
    assert_eq!(
        write_key(
            &fx.config,
            territory,
            DECLARATION_TEXT,
            &named(TEMPLATE_1, 1, "sv-1")
        ),
        Err(LifecycleRefusal::BoundaryUnverified),
        "never laid, which answers another schema"
    );
    assert_eq!(fx.read("agent.toml").as_deref(), Some(edited.as_bytes()));
    assert_eq!(fx.read(DECLARATION_PARTIAL), None);
    // Step 5 had laid the file in this same lay: the same lay asked again
    // reads the edit, finds the file and no key, and completes it.
    fx.put(SCHEMA_FILE, TEMPLATE_1);
    let (answer, wrote) = fx.lay(&framed(TEMPLATE_1, 1, "sv-1"));
    assert!(
        matches!(answer, Ok(LifecycleAnswer::SchemaLaid { again: false, .. })),
        "{answer:?}"
    );
    assert_eq!(wrote.map(|logged| logged.wrote), Some("key"));
    let after = String::from_utf8(fx.read("agent.toml").unwrap()).unwrap();
    assert!(after.starts_with(&edited), "the edit is kept");
    assert!(after.contains("[state-schema]"), "the key is written");
}

/// **Stale temporaries a killed lay left are removed first**, so a lay is
/// never stopped by its own leftovers. Perturbation: drop the removal, and
/// `O_EXCL` refuses the temporary.
#[test]
fn stale_temporaries_are_removed() {
    let fx = Fixture::new("lay-stale", DECLARATION_TEXT);
    fx.put(SCHEMA_PARTIAL, b"stale");
    fx.put(DECLARATION_PARTIAL, b"stale");
    assert!(fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0.is_ok());
    assert_eq!(fx.read(SCHEMA_PARTIAL), None);
    assert_eq!(fx.read(DECLARATION_PARTIAL), None);
}

/// **The inventory's judgment of the schema**: no key, a key with no file,
/// a file of other bytes and a file the grammar refuses each refuse
/// `ConfigInvalid` naming `state-schema`, and a laid file whose digest is
/// the key's answers its bytes. Perturbation: drop the digest comparison,
/// and the other bytes' row answers.
#[test]
fn the_inventory_judges_the_laid_file_against_the_key() {
    let fx = Fixture::new("judge-schema", DECLARATION_TEXT);
    let territory = fx.config.territory_fd().unwrap();
    let gid = fx.config.access_gid;
    let key = named(TEMPLATE_1, 1, "sv-1");
    assert_eq!(
        judge_schema(territory, gid, None).err(),
        Some(state_schema())
    );
    assert_eq!(
        judge_schema(territory, gid, Some(&key)).err(),
        Some(state_schema()),
        "no file stands"
    );
    fx.put(SCHEMA_FILE, b"# other\n");
    assert_eq!(
        judge_schema(territory, gid, Some(&key)).err(),
        Some(state_schema()),
        "other bytes"
    );
    let ungrammatical = b"[[table]]\nname = \"Event\"\n";
    fx.put(SCHEMA_FILE, ungrammatical);
    assert_eq!(
        judge_schema(territory, gid, Some(&named(ungrammatical, 1, "sv-1"))).err(),
        Some(state_schema()),
        "the grammar refuses"
    );
    fx.put(SCHEMA_FILE, TEMPLATE_1);
    let (bytes, file) = judge_schema(territory, gid, Some(&key)).unwrap();
    assert_eq!(bytes, TEMPLATE_1);
    assert_eq!(file.table[0].name, "entries");
}

/// **The key's table escapes `origin` as a TOML basic string**, so every
/// origin the rule admits reads back from the declaration unchanged.
/// Perturbation: drop the backslash's escape, and the origin ending in one
/// does not parse.
#[test]
fn the_key_reads_back_every_admitted_origin() {
    for origin in [
        "sv-1",
        "a \"b\" c",
        "ends\\",
        "~ !#$%&'()*+,-./:;<=>?@[]^_`{|}",
    ] {
        let key = named(TEMPLATE_1, 7, origin);
        let declaration = with_key(DECLARATION_TEXT, &key);
        assert_eq!(
            weaver_types::parse(&declaration).unwrap().state_schema,
            Some(key),
            "{origin}"
        );
    }
}

/// **The lay's `admin.log` line names the sha256, the byte count, the
/// frame's `version` and `origin` and what it wrote**, and its act record is
/// queued, step 8. Perturbations: drop `schema` from the line's rendering,
/// and the member is gone; leave `lay-schema` out of the admin verbs, and the
/// line names `unqueued`.
#[test]
fn the_lays_line_names_what_it_wrote() {
    let fx = Fixture::new("lay-logged", DECLARATION_TEXT);
    let start = crate::acts::ActStart::draw();
    crate::record_final(
        &fx.config,
        "lay-schema",
        &Ok(LifecycleAnswer::SchemaLaid {
            sha256: sha(TEMPLATE_1),
            bytes: TEMPLATE_1.len() as u64,
            version: 4,
            origin: "sv-9".into(),
            again: false,
        }),
        crate::Final {
            laid: Some((sha(TEMPLATE_1), TEMPLATE_1.len() as u64)),
            schema: Some(SchemaLogged {
                version: 4,
                origin: "sv-9".into(),
                wrote: "both",
            }),
            entries: None,
            after: Vec::new(),
            start: &start,
            stdin: None,
        },
    );
    let log = std::fs::read_to_string(fx.config.admin_log()).unwrap();
    let line: serde_json::Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(line["verb"], "lay-schema");
    assert!(
        line.get("unqueued").is_none(),
        "the lay's act record is queued, as every verb's but the four reads': {line}"
    );
    assert_eq!(line["sha256"], sha(TEMPLATE_1));
    assert_eq!(line["bytes"], TEMPLATE_1.len() as u64);
    assert_eq!(
        line["schema"],
        serde_json::json!({"version": 4, "origin": "sv-9", "wrote": "both"})
    );
}

/// **Each word of the install pair names its own line**, the same verb:
/// `install-state` and its alias `seed` parse to their requests, are spelled
/// as typed in the records, and hold the invocation lock under their own
/// word. Perturbation: spell the alias's word `install-state`, and the
/// `seed` rows fail.
#[test]
fn each_install_word_names_its_own_line() {
    use crate::prompt_seed::InstallWord;
    use crate::verb_table::HolderVerb;
    for (word, install, holder) in [
        (
            "install-state",
            InstallWord::InstallState,
            HolderVerb::InstallState,
        ),
        ("seed", InstallWord::Seed, HolderVerb::Seed),
    ] {
        let request =
            crate::surface::parse_arguments([word.to_string(), "alpha".to_string()]).unwrap();
        assert_eq!(request.verb(), word);
        assert_eq!(install.spelled(), word);
        assert_eq!(install.holder(), holder);
        assert_eq!(holder.spelled(), word);
    }
    let request =
        crate::surface::parse_arguments(["lay-schema".to_string(), "alpha".to_string()]).unwrap();
    assert_eq!(
        request,
        crate::surface::Request::LaySchema(weaver_types::AgentName("alpha".into()))
    );
    assert_eq!(HolderVerb::LaySchema.spelled(), "lay-schema");
}

/// A schema whose `ledger` takes appends, then its named queries.
fn ledger_with(queries: &[&str]) -> Vec<u8> {
    let mut source = concat!(
        "[[table]]\nname = \"ledger\"\nkey = \"id\"\n",
        "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = true\n",
        "[[table]]\nname = \"other\"\nkey = \"k\"\n",
        "[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n",
        "[[append]]\nname = \"note_it\"\ntable = \"ledger\"\n",
        "binding = [{ column = \"origin\", input = \"origin\" }, { column = \"body\", input = \"received\" }]\n",
    )
    .to_string();
    for (index, sql) in queries.iter().enumerate() {
        source.push_str(&format!(
            "[[query]]\nname = \"q{index}\"\nsql = {}\n",
            toml::Value::String((*sql).into())
        ));
    }
    source.into_bytes()
}

/// **A named query that reads a table some named append names selects its
/// `origin`** (`state-management-spec-15` VB-APPEND, `weaver-admin-Spec`
/// section 4): admin's reading of the statement's text finds the table in a
/// `FROM` list or after a `JOIN`, and refuses where no select list holds
/// `origin`, `*` or `t.*`. A table no append names, a string literal and a
/// comment are not reads. Perturbations: read no `JOIN`, take `count(*)` for
/// a star item, or read inside a literal, and its case answers wrong.
#[test]
fn a_query_reading_an_appended_table_selects_its_origin() {
    let hides = |sql: &str| {
        super::query_hiding_origin(
            &weaver_types::parse_schema(&ledger_with(&[sql])).expect("the schema parses"),
        )
        .is_some()
    };
    for sql in [
        "SELECT body FROM ledger",
        "SELECT count(*) FROM ledger",
        "SELECT o.k FROM other o JOIN ledger l ON l.body = o.k",
        "SELECT o.k FROM other o LEFT JOIN main.ledger l ON 1",
        "SELECT body FROM \"Ledger\"",
        "SELECT body FROM other, ledger",
        "SELECT k FROM other WHERE k IN (SELECT body FROM ledger)",
    ] {
        assert!(hides(sql), "refused: {sql}");
    }
    for sql in [
        "SELECT origin, body FROM ledger",
        "SELECT * FROM ledger",
        "SELECT l.* FROM ledger l",
        "SELECT DISTINCT * FROM ledger",
        "SELECT body AS b, l.origin FROM ledger l",
        "SELECT k FROM other",
        "SELECT 'from ledger' AS t",
        "-- FROM ledger\nSELECT k FROM other",
        "/* JOIN ledger */ SELECT k FROM other",
    ] {
        assert!(!hides(sql), "admitted: {sql}");
    }
}

/// **The lay refuses such a query as the grammar refuses a member**, naming
/// the query's place, nothing written (the planning seat's answer of
/// 2026-12-17: no new cause). The member's proof at open stays the backstop.
/// Perturbation: drop the reading from the lay and the schema is laid.
#[test]
fn a_lay_refuses_a_query_hiding_the_origin_naming_it() {
    let fx = Fixture::new("lay-origin-hidden", DECLARATION_TEXT);
    let bytes = ledger_with(&["SELECT origin FROM ledger", "SELECT body FROM ledger"]);
    assert_eq!(
        fx.lay(&framed(&bytes, 1, "sv-1")).0,
        Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Grammar,
            field: Some(FieldName("query.1".into())),
        })
    );
    assert_eq!(fx.read(SCHEMA_FILE), None);
    let bytes = ledger_with(&["SELECT origin FROM ledger"]);
    assert!(matches!(
        fx.lay(&framed(&bytes, 1, "sv-1")).0,
        Ok(LifecycleAnswer::SchemaLaid { again: false, .. })
    ));
}

/// The frame of `bytes` with the version 9 member.
fn framed_asking_routes(bytes: &[u8]) -> Vec<u8> {
    let plain = framed(bytes, 1, "sv-1");
    let end = plain.iter().position(|b| *b == b'\n').unwrap();
    let line = std::str::from_utf8(&plain[..end]).unwrap();
    let mut input = format!("{},\"routes\":\"required\"}}\n", &line[..line.len() - 1]).into_bytes();
    input.extend_from_slice(bytes);
    input
}

/// **A frame that asks for `routes` refuses a schema with none**
/// (`weaver-admin-operator-contract` section 8.16, the planning seat's
/// answer of 2026-12-17): `,"routes":"required"` ends the line the service
/// writes on a version 9 connection, and under it a schema declaring no
/// `routes` refuses `SchemaRefused` naming `routes`, nothing written. A frame
/// without it lays template 1 as version 8 does, and a frame with it lays
/// the nine tables. The member spelled any other way, or out of its place, is
/// out of form. Perturbations: refuse with no regard to the member, and
/// template 1 refuses under the plain frame; ignore the member, and template
/// 1 is laid under it.
#[test]
fn a_frame_asking_for_routes_refuses_a_schema_with_none() {
    let nine = include_bytes!("../../../weaver-types/tests/fixtures/schema-nine-tables.toml");
    let fx = Fixture::new("lay-routes-asked", DECLARATION_TEXT);
    assert_eq!(
        fx.lay(&framed_asking_routes(TEMPLATE_1)).0,
        Err(LifecycleRefusal::SchemaRefused {
            cause: SchemaInput::Routes,
            field: None,
        })
    );
    assert_eq!(fx.read(SCHEMA_FILE), None);
    assert!(matches!(
        fx.lay(&framed(TEMPLATE_1, 1, "sv-1")).0,
        Ok(LifecycleAnswer::SchemaLaid { again: false, .. })
    ));
    let fx = Fixture::new("lay-routes-given", DECLARATION_TEXT);
    assert!(matches!(
        fx.lay(&framed_asking_routes(nine)).0,
        Ok(LifecycleAnswer::SchemaLaid { again: false, .. })
    ));
    let fx = Fixture::new("lay-routes-spelled", DECLARATION_TEXT);
    let asked = framed_asking_routes(TEMPLATE_1);
    let end = asked.iter().position(|b| *b == b'\n').unwrap();
    let line = std::str::from_utf8(&asked[..end]).unwrap();
    for (spelled, what) in [
        (
            line.replace("\"required\"", "\"optional\""),
            "another value",
        ),
        (line.replace("\"required\"", "true"), "a boolean"),
        (
            line.replace(",\"routes\":\"required\"", ",\"routes\":\"required\" "),
            "a space",
        ),
        (
            line.replace(
                "\"version\":1,\"origin\":\"sv-1\",\"routes\":\"required\"",
                "\"version\":1,\"routes\":\"required\",\"origin\":\"sv-1\"",
            ),
            "out of its place",
        ),
    ] {
        assert_eq!(
            fx.lay(&with_line(&spelled)).0,
            Err(LifecycleRefusal::SchemaRefused {
                cause: SchemaInput::Frame,
                field: None,
            }),
            "{what}"
        );
    }
}
