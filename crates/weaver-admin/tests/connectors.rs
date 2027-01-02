//! **The guards of the connectors' two packages** (`weaver-connectors-Spec`
//! section 3), `weaver-link` and `weaver-connectors`. They came with the
//! packages from Weaver Web, whose own tests hold the same rules there. They
//! stand outside both, so that the packages stay as they came, byte for byte.
//! No code of either is linked here: each guard reads their sources, or
//! cargo's own word on what a package is built with.
//!
//! The guard on time bounds is `connectors_time_bounds.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const PACKAGES: [&str; 2] = ["crates/weaver-link", "crates/weaver-connectors"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file beneath `at`, no symlink followed, by its path from `root`.
fn walk(root: &Path, at: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(at).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            walk(root, &entry.path(), found);
        } else if kind.is_file() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            found.insert(name, std::fs::read(&path).unwrap());
        }
    }
}

/// Every file of the two packages, their tests and fixtures included.
fn files() -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    for package in PACKAGES {
        walk(&root(), &root().join(package), &mut found);
    }
    for reached in [
        "crates/weaver-link/src/lib.rs",
        "crates/weaver-connectors/src/bin/gate-con.rs",
    ] {
        assert!(found.contains_key(reached), "{reached} was not read");
    }
    found
}

/// The lines of the Rust sources under `src/` that `named` picks, but for
/// `helper`, the one file where they may stand.
fn source_lines(
    files: &BTreeMap<String, Vec<u8>>,
    helper: &str,
    named: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut found = Vec::new();
    for (path, bytes) in files {
        if !path.contains("/src/") || !path.ends_with(".rs") || path == helper {
            continue;
        }
        for (at, line) in String::from_utf8_lossy(bytes).lines().enumerate() {
            if named(line) {
                found.push(format!("{path}:{}", at + 1));
            }
        }
    }
    found
}

// ------------------------------------------------ one helper for a test's files

fn names_a_socket(line: &str) -> bool {
    line.contains(".sock\")") && (line.contains("join(") || line.contains("with_file_name("))
}

fn makes_a_directory(line: &str) -> bool {
    ["tempfile::tempdir", "TempDir::new", "tempfile::Builder"]
        .iter()
        .any(|call| line.contains(call))
}

fn takes_the_log(line: &str) -> bool {
    ["set_default(", "set_global_default(", "with_default("]
        .iter()
        .any(|call| line.contains(call))
}

/// What a test may make in one file alone: its name, that file, and the lines
/// that make it.
type Rule = (&'static str, &'static str, fn(&str) -> bool);
const ONE_HELPER: [Rule; 3] = [
    (
        "a socket's name",
        "crates/weaver-link/src/test_dir.rs",
        names_a_socket,
    ),
    (
        "a folder",
        "crates/weaver-link/src/test_dir.rs",
        makes_a_directory,
    ),
    ("a log", "crates/weaver-link/src/test_log.rs", takes_the_log),
];

/// **A test's folder, socket and log are made through one helper alone**:
/// `weaver-link`'s `test_dir` and `test_log`. So no path passes the 107 bytes
/// that Linux holds a socket's name in, and no folder of a killed run stays.
/// Perturbation: name a socket or make a folder in any other source, or set
/// a log in `test_dir.rs`.
#[test]
fn a_tests_files_are_made_through_the_one_helper() {
    let files = files();
    for (what, helper, named) in ONE_HELPER {
        assert!(files.contains_key(helper), "{helper}");
        assert_eq!(source_lines(&files, helper, named), [""; 0], "{what}");
    }
    let planted = BTreeMap::from([(
        "x/src/a.rs".to_owned(),
        b"let s = d.join(\"a.sock\");\nlet d = tempfile::tempdir();\nset_default(s);\n".to_vec(),
    )]);
    for (at, (what, helper, named)) in ONE_HELPER.into_iter().enumerate() {
        let line = format!("x/src/a.rs:{}", at + 1);
        assert_eq!(source_lines(&planted, helper, named), [line], "{what}");
        assert_eq!(
            source_lines(&planted, "x/src/a.rs", named),
            [""; 0],
            "{what}"
        );
    }
}

/// Each line of a Rust file, under `src/` or `tests/`, that holds a program's
/// first line in its code.
fn programs_written(files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let first_line = ["#", "!/"].concat();
    let mut found = Vec::new();
    for (path, bytes) in files.iter().filter(|(path, _)| path.ends_with(".rs")) {
        for (at, line) in String::from_utf8_lossy(bytes).lines().enumerate() {
            if !line.trim_start().starts_with("//") && line.contains(&first_line) {
                found.push(format!("{path}:{}", at + 1));
            }
        }
    }
    found
}

/// **No test of the packages writes a program that it runs.** A file that one
/// thread holds open for writing is held by each child that another starts,
/// and the kernel refuses to run it ("Text file busy"). Weaver Web's server
/// has one helper for such a program. The packages have none and need none.
/// Perturbation: write a stand-in with its first line in any source or test.
#[test]
fn no_test_writes_a_program() {
    let files = files();
    assert!(files.contains_key("crates/weaver-connectors/tests/connectors_link.rs"));
    assert_eq!(programs_written(&files), [""; 0]);
    let line = ["#", "!/bin/sh"].concat();
    let planted = BTreeMap::from([(
        "x/tests/a.rs".to_owned(),
        format!("// {line}\nwrite(p, \"{line}\");\n").into_bytes(),
    )]);
    assert_eq!(programs_written(&planted), ["x/tests/a.rs:2"]);
}

// ------------------------------------------------------- no privileged program

/// The families a finding belongs to, so the self-test can plant one of each.
const PROGRAM: &str = "a privilege-escalating program";
const CALL: &str = "a setuid family call";
const CHILD_ID: &str = "a child's user or group set";
const MODE: &str = "a setuid or setgid mode bit";

/// The programs, each matched as a word. Assembled so the list does not
/// spell what it hunts.
fn programs() -> Vec<String> {
    [
        ["su", "do"].concat(),
        "su".to_owned(),
        ["run", "user"].concat(),
        ["run", "0"].concat(),
        ["systemd", "-run"].concat(),
        ["do", "as"].concat(),
        ["pk", "exec"].concat(),
        ["set", "cap"].concat(),
    ]
    .into()
}

/// The calls, each matched as a word followed by its parenthesis.
fn calls() -> Vec<String> {
    [
        "uid", "euid", "reuid", "resuid", "fsuid", "gid", "egid", "regid", "resgid", "fsgid",
        "groups",
    ]
    .iter()
    .map(|tail| ["set", tail].concat())
    .chain(std::iter::once(["cap", "set"].concat()))
    .collect()
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Every start of `needle` in `line` that stands as a whole word.
fn words<'a>(line: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    let bytes = line.as_bytes();
    line.match_indices(needle)
        .map(|(i, _)| i)
        .filter(move |&i| {
            let before = i == 0 || !is_word_byte(bytes[i - 1]);
            let end = i + needle.len();
            let after = end == bytes.len() || !is_word_byte(bytes[end]);
            before && after
        })
}

/// A word followed, past any spaces, by an opening parenthesis.
fn called(line: &str, name: &str) -> bool {
    words(line, name).any(|i| line[i + name.len()..].trim_start().starts_with('('))
}

/// `.uid(x)`, `.gid(x)` or `.groups(x)` with an argument: the child's
/// identity set on a command. A metadata read (`meta.uid()`) has none.
fn sets_child_id(line: &str) -> bool {
    ["uid", "gid", "groups"].iter().any(|m| {
        let needle = format!(".{m}(");
        line.match_indices(needle.as_str())
            .any(|(i, _)| !line[i + needle.len()..].trim_start().starts_with(')'))
    })
}

/// A four-digit octal mode with a setuid or setgid bit, unless it is a
/// mask read with `&`; the named constants; `chmod` granting either bit.
fn sets_mode_bit(line: &str) -> bool {
    let bytes = line.as_bytes();
    let literal = line.match_indices("0o").any(|(i, _)| {
        let digits: Vec<u8> = bytes[i + 2..]
            .iter()
            .copied()
            .take_while(|b| b.is_ascii_digit() || *b == b'_')
            .filter(|b| *b != b'_')
            .collect();
        let masked = line[..i].trim_end().ends_with('&') || line[..i].trim_end().ends_with("&=");
        digits.len() == 4 && (b'2'..=b'7').contains(&digits[0]) && !masked
    });
    let constant = ["S_IS", "UID"].concat();
    let gconstant = ["S_IS", "GID"].concat();
    let named = words(line, &constant).next().is_some() || words(line, &gconstant).next().is_some();
    let chmod = words(line, "chmod").any(|i| {
        let rest = &line[i + 5..];
        rest.contains("+s")
            || rest.split_whitespace().any(|arg| {
                arg.len() == 4
                    && arg.bytes().all(|b| (b'0'..=b'7').contains(&b))
                    && (b'2'..=b'7').contains(&arg.as_bytes()[0])
            })
    });
    literal || named || chmod
}

/// The family a code line's privileged invocation belongs to, if any.
fn family(line: &str) -> Option<&'static str> {
    if programs().iter().any(|p| words(line, p).next().is_some()) {
        return Some(PROGRAM);
    }
    if calls().iter().any(|c| called(line, c)) {
        return Some(CALL);
    }
    if sets_child_id(line) {
        return Some(CHILD_ID);
    }
    if sets_mode_bit(line) {
        return Some(MODE);
    }
    None
}

/// **Nothing in the packages runs a program with root's authority**, calls the
/// setuid family, gives a child another account or sets such a mode bit: a
/// connector asks the admin service on its socket. Every line but a Rust
/// comment is read, fixtures and tests too. Perturbation: plant any one of
/// the four in a source.
#[test]
fn no_file_takes_or_gives_a_privilege() {
    let mut found = Vec::new();
    for (path, bytes) in files() {
        for (at, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            let code = line.trim_start();
            if path.ends_with(".rs") && code.starts_with("//") {
                continue;
            }
            if let Some(family) = family(code) {
                found.push(format!("{family}: {path}:{}", at + 1));
            }
        }
    }
    assert_eq!(found, [""; 0]);
    let escalate = ["su", "do"].concat();
    let call = ["set", "resuid"].concat();
    for (line, want) in [
        (format!("Command::new(\"{escalate}\")"), Some(PROGRAM)),
        (format!("libc::{call}(0, 0, 0)"), Some(CALL)),
        ("c.uid(0);".to_owned(), Some(CHILD_ID)),
        ("p.set_mode(0o4755);".to_owned(), Some(MODE)),
        ("let _ = (m.uid(), m.mode() & 0o7777);".to_owned(), None),
    ] {
        assert_eq!(family(&line), want, "{line}");
    }
}

// -------------------------------------------------- no text shaped like a key

/// The key prefix, assembled.
fn prefix() -> String {
    ["sk", "-", "ant", "-"].concat()
}

/// The fewest key characters after the prefix that make a finding: enough
/// to be a key's body and not a word naming the prefix.
const BODY: usize = 8;

fn is_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// The byte offsets in `text` where the prefix stands followed by at least
/// `BODY` key characters.
fn findings(text: &[u8]) -> Vec<usize> {
    let prefix = prefix();
    let prefix = prefix.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at + prefix.len() <= text.len() {
        if &text[at..at + prefix.len()] == prefix {
            let body = text[at + prefix.len()..]
                .iter()
                .take_while(|&&b| is_key_byte(b))
                .count();
            if body >= BODY {
                found.push(at);
            }
        }
        at += 1;
    }
    found
}

/// **No file holds a text with the shape of a provider's key**, so no made-up
/// credential sets off a scanner. Perturbation: put one into a fixture.
#[test]
fn no_file_holds_a_key_shaped_string() {
    let named: Vec<String> = files()
        .into_iter()
        .filter(|(_, bytes)| !findings(bytes).is_empty())
        .map(|(path, _)| path)
        .collect();
    assert_eq!(named, [""; 0]);
    let planted = format!("let k = \"{}{}\";", prefix(), "AbCdEf0123456789_-xyz");
    assert_eq!(findings(planted.as_bytes()), [9]);
    assert!(findings(format!("{}{}", prefix(), "abc1234").as_bytes()).is_empty());
}

// ------------------------------------------------------- what a build brings in

/// `cargo tree` of a package, offline and by the lock.
fn tree(package: &str, edges: &str, more: &[&str]) -> String {
    let out = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--locked",
            "--offline",
            "--prefix",
            "none",
            "-p",
            package,
            "-e",
            edges,
        ])
        .args(more)
        .current_dir(root())
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "{package}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The libraries in a package's build, each as its name and the part of its
/// version that a compatible release keeps, the package itself left out.
fn libraries(package: &str, more: &[&str]) -> BTreeSet<String> {
    tree(package, "normal,build", more)
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            let name = words.next()?;
            let version = words.next()?.strip_prefix('v')?;
            let mut parts = version.split('.');
            let first = parts.next()?;
            let kept = if first == "0" {
                format!("0.{}", parts.next()?)
            } else {
                first.to_owned()
            };
            (name != package).then(|| format!("{name} {kept}"))
        })
        .collect()
}

/// **No program turns the packages' stand-ins on**, which the tests of both
/// ends share, **and they do not change whose files a connector reads**:
/// root's, but in the package's own unit tests. Perturbations: name the
/// feature in the `weaver-link` line of the connectors' `[dependencies]`; or
/// let the feature choose the owner.
#[test]
fn no_program_turns_the_stand_ins_on() {
    let on = |package, edges| tree(package, edges, &[]).contains("feature \"stand-ins\"");
    for package in ["weaver-link", "weaver-connectors"] {
        assert!(!on(package, "features,normal"), "{package}");
    }
    assert!(
        on("weaver-connectors", "features,normal,dev"),
        "the reading can find it"
    );
    let client =
        std::fs::read_to_string(root().join("crates/weaver-connectors/src/link/client.rs"))
            .unwrap();
    let rule = client.split_once("pub fn connector() -> Self {").unwrap().1;
    let rule = rule.split_once("\n    }\n").unwrap().0;
    assert!(
        rule.contains("#[cfg(not(test))]\n        let owner = 0;"),
        "{rule}"
    );
    assert!(!rule.contains("feature"), "{rule}");
}

/// The libraries that the agent's own packages used already when the
/// connectors came, and that the connectors use too.
const SHARED: &[&str] = &[
    "anyhow 1",
    "autocfg 1",
    "block-buffer 0.10",
    "cc 1",
    "cfg-if 1",
    "cpufeatures 0.2",
    "crypto-common 0.1",
    "digest 0.10",
    "find-msvc-tools 0.1",
    "generic-array 0.14",
    "getrandom 0.4",
    "itoa 1",
    "libc 0.2",
    "lock_api 0.4",
    "log 0.4",
    "memchr 2",
    "num-traits 0.2",
    "once_cell 1",
    "parking_lot 0.12",
    "parking_lot_core 0.9",
    "pin-project-lite 0.2",
    "proc-macro2 1",
    "quote 1",
    "regex-automata 0.4",
    "regex-syntax 0.8",
    "scopeguard 1",
    "serde 1",
    "serde_core 1",
    "serde_derive 1",
    "serde_json 1",
    "serde_spanned 1",
    "sha2 0.10",
    "shlex 2",
    "smallvec 1",
    "stable_deref_trait 1",
    "strsim 0.11",
    "syn 2",
    "syn 3",
    "synstructure 0.13",
    "toml_parser 1",
    "toml_writer 1",
    "tracing 0.1",
    "tracing-attributes 0.1",
    "tracing-core 0.1",
    "typenum 1",
    "unicode-ident 1",
    "version_check 0.9",
    "winnow 1",
    "yoke 0.8",
    "yoke-derive 0.8",
    "zerofrom 0.1",
    "zerofrom-derive 0.1",
    "zmij 1",
];

/// **The agent's own programs get none of the libraries that the connectors
/// brought** (`weaver-connectors-Spec` section 3): what both use is `SHARED`
/// alone, for every other package of the workspace, `weaver-spu` with both of
/// its engines. Perturbation: give any of them `tokio`, or `weaver-link`.
#[test]
fn no_agent_program_takes_a_library_of_the_connectors() {
    let brought = libraries("weaver-connectors", &[]);
    for heavy in ["tokio 1", "rustls 0.23", "ring 0.17", "weaver-link 0.1"] {
        assert!(brought.contains(heavy), "{heavy} is read in {brought:?}");
    }
    let mut read = 0;
    let mut both = BTreeSet::new();
    for entry in std::fs::read_dir(root().join("crates")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if PACKAGES.iter().any(|p| p.ends_with(&format!("/{name}"))) {
            continue;
        }
        read += 1;
        let more: &[&str] = if name == "weaver-spu" {
            &["--features", "cuda,gguf"]
        } else {
            &[]
        };
        let used = libraries(&name, more);
        assert!(
            !used.contains("weaver-connectors 0.1"),
            "{name} is built with the connectors"
        );
        for library in used.intersection(&brought) {
            assert!(
                SHARED.contains(&library.as_str()),
                "{name} takes {library} of the connectors"
            );
            both.insert(library.clone());
        }
    }
    assert!(read >= 10, "{read} packages were read");
    let kept: Vec<&str> = both.iter().map(String::as_str).collect();
    assert_eq!(
        kept, SHARED,
        "a library that is shared no more leaves the list"
    );
}
