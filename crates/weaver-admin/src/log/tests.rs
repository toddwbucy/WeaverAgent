use super::*;

fn act(verb: &'static str, outcome: &str, spu: Option<&str>) -> Act {
    Act {
        verb,
        agent: "karl".into(),
        command: format!("weaver-admin {verb} karl"),
        uid: 1000,
        outcome: outcome.into(),
        spu: spu.map(str::to_string),
        laid: None,
        timed: None,
        queued: None,
        entries: None,
        after: Vec::new(),
        schema: None,
        emptied: false,
        held: None,
        setting: None,
        named: None,
    }
}

/// **Each line carries Spec section 8's fields, and a load's line names
/// the agent's SPU**: the wall time, the command line, the caller's uid,
/// the verb and the outcome, and no boundary digest, the boundary file
/// having retired with the trace door (Spec section 9). Perturbation: drop
/// the uid from the rendering and the matching assertion fails.
#[test]
fn a_line_carries_who_asked_what() {
    let path = std::env::temp_dir().join(format!("weaver-admin-log-{}.ndjson", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut log = OperationsLog::open(&path, None).unwrap();
    log.record(&act("load", "ready", Some("/opt/weaver/bin/weaver-spu")))
        .unwrap();
    log.record(&act("show", "unloaded", None)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["spu"], "/opt/weaver/bin/weaver-spu");
    assert_eq!(lines[0]["command"], "weaver-admin load karl");
    assert_eq!(lines[0]["uid"], 1000);
    assert!(lines[0].get("boundary").is_none(), "{:?}", lines[0]);
    assert!(lines[0]["wall_ms"].as_u64().unwrap() > 0);
    assert!(lines[1].get("spu").is_none(), "{:?}", lines[1]);
    assert!(lines[1].get("sha256").is_none(), "{:?}", lines[1]);
    let _ = std::fs::remove_file(&path);
}

/// **An install's line names the sha256 and the byte count laid**, per Spec
/// section 4, step 5. Perturbation: leave `laid` out of the rendering and
/// this fails.
#[test]
fn an_install_line_names_what_was_laid() {
    // A folder of the test's own, removed when the test ends, panicking
    // included, so a failed assertion leaves nothing behind.
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-laid-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut laid = act("install-loop", "{\"kind\":\"boundary_unverified\"}", None);
    laid.laid = Some(("ab".repeat(32), 5120));
    log.record(&laid).unwrap();
    let line: serde_json::Value =
        serde_json::from_str(std::fs::read_to_string(&path).unwrap().trim()).unwrap();
    assert_eq!(line["sha256"], "ab".repeat(32));
    assert_eq!(line["bytes"], 5120);
    assert!(line.get("after").is_none(), "{line:?}");
    assert!(line.get("entries").is_none(), "{line:?}");
}

/// **An install's and a read's lines name the loop, and an install's its
/// cap** (Spec section 4, several loops, by name): `"loop"` and
/// `"max_decodes"` where named, a read's line carrying no cap, and neither
/// where the input did not read. Perturbation: leave `named` out of the
/// rendering, and this fails.
#[test]
fn a_loop_line_names_its_loop() {
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-named-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut installed = act("install-loop", "{\"kind\":\"loop_installed\"}", None);
    installed.named = Some(("triage".into(), Some(3)));
    log.record(&installed).unwrap();
    let mut read = act("read-loop", "{\"kind\":\"no_loop\"}", None);
    read.named = Some(("triage".into(), None));
    log.record(&read).unwrap();
    log.record(&act("read-loop", "{\"kind\":\"loop_refused\"}", None))
        .unwrap();
    let lines: Vec<serde_json::Value> = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        (&lines[0]["loop"], &lines[0]["max_decodes"]),
        (&"triage".into(), &3.into())
    );
    assert_eq!(lines[1]["loop"], "triage");
    assert!(lines[1].get("max_decodes").is_none(), "{:?}", lines[1]);
    assert!(lines[2].get("loop").is_none(), "{:?}", lines[2]);
}

/// **A removal's line names the loop and the removed file's digest** (Spec
/// section 8): `"loop"` with no cap, and the removed wire file's `"sha256"`
/// and `"bytes"`. Perturbation: leave `laid` out of the rendering, and this
/// fails.
#[test]
fn a_removals_line_names_the_loop_and_the_removed_digest() {
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-removed-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut removed = act(
        "remove-loop",
        "{\"kind\":\"loop_removed\",\"name\":\"triage\"}",
        None,
    );
    removed.named = Some(("triage".into(), None));
    removed.laid = Some(("cd".repeat(32), 45));
    log.record(&removed).unwrap();
    let line: serde_json::Value =
        serde_json::from_str(std::fs::read_to_string(&path).unwrap().trim()).unwrap();
    assert_eq!(line["verb"], "remove-loop");
    assert_eq!(line["loop"], "triage");
    assert!(line.get("max_decodes").is_none(), "{line:?}");
    assert_eq!(
        (&line["sha256"], &line["bytes"]),
        (&"cd".repeat(32).into(), &45.into())
    );
}

/// **A state-form `install-state`'s line names the entries' count and
/// digest**, per Spec section 4, step 7, beside the prompt's sha256 and
/// byte count, count then sha256. Perturbation: leave `entries` out of the
/// rendering and this fails.
#[test]
fn a_state_seed_line_names_the_entries() {
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-entries-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut seeded = act("seed", "{\"kind\":\"state_seeded\"}", None);
    seeded.laid = Some(("ab".repeat(32), 12));
    seeded.entries = Some(weaver_types::SeedEntries {
        sha256: "cd".repeat(32),
        count: 2,
    });
    log.record(&seeded).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains(&format!(
            r#""entries":{{"count":2,"sha256":"{}"}}"#,
            "cd".repeat(32)
        )),
        "{text}"
    );
    let line: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(line["sha256"], "ab".repeat(32));
    assert_eq!(line["bytes"], 12);
}

/// **An act that emptied `conversations` names it on its line**, per
/// `weaver-admin-Spec` section 4 (a channel's conversation), spelled
/// `"conversations":"emptied"`, and a line that did not empty it carries no
/// such member. Perturbation: leave `emptied` out of the rendering and this
/// fails.
#[test]
fn an_emptying_line_names_the_conversations_emptied() {
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-emptied-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut restored = act("restore", "{\"kind\":\"restore_named\"}", None);
    restored.emptied = true;
    log.record(&restored).unwrap();
    log.record(&act("show", "{\"kind\":\"state\"}", None))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines[0]["conversations"], "emptied", "{text}");
    assert!(lines[1].get("conversations").is_none(), "{text}");
}

/// **A held turn's answer and a setting name what they acted on**
/// (`weaver-admin-operator-contract` sections 8.17 and 8.19, the record):
/// the run and the turn as JSON strings, the channel and the conversation, a
/// cleared one `null`. Perturbation: leave either out of the rendering and
/// this fails.
#[test]
fn a_held_answer_and_a_setting_name_what_they_acted_on() {
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-held-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut released = act("release-turn", "{\"kind\":\"not_held\"}", None);
    released.held = Some(("r-1".into(), "7".into()));
    log.record(&released).unwrap();
    let mut set = act("set-conversation", "{\"kind\":\"conversation_kept\"}", None);
    set.setting = Some((3, None));
    log.record(&set).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        (&lines[0]["run"], &lines[0]["turn"]),
        (&"r-1".into(), &"7".into())
    );
    assert_eq!(lines[1]["channel"], 3, "{text}");
    assert_eq!(
        lines[1].get("conversation"),
        Some(&serde_json::Value::Null),
        "a clear spells its null: {text}"
    );
    assert!(lines[1].get("run").is_none(), "{text}");
}

/// **A `gate-adopt`'s line names what failed after its commit**, per Spec
/// section 4, steps 5 and 6: the config's digest, and each failure that
/// refused nothing. Perturbation: leave `after` out of the rendering and
/// this fails.
#[test]
fn an_adopt_line_names_what_failed_after_its_commit() {
    let folder = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-log-after-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&*folder).unwrap();
    let path = folder.join("admin.log");
    let mut log = OperationsLog::open(&path, None).unwrap();
    let mut adopted = act("gate-adopt", "{\"kind\":\"gate_adopted\"}", None);
    adopted.laid = Some(("cd".repeat(32), 412));
    adopted.after = vec!["the folder /x did not sync (EIO)".into()];
    log.record(&adopted).unwrap();
    let line: serde_json::Value =
        serde_json::from_str(std::fs::read_to_string(&path).unwrap().trim()).unwrap();
    assert_eq!(line["sha256"], "cd".repeat(32));
    assert_eq!(line["after"][0], "the folder /x did not sync (EIO)");
}

/// **A link planted at the log's name is refused, never followed**, per
/// Spec section 8. Perturbation: drop `O_NOFOLLOW` and the open writes
/// through the link.
#[test]
fn a_link_at_the_logs_name_is_refused() {
    let dir = std::env::temp_dir().join(format!("weaver-admin-log-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("elsewhere");
    std::fs::write(&target, "").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("admin.log")).unwrap();
    assert!(OperationsLog::open(&dir.join("admin.log"), None).is_err());
    // A FIFO planted at the name neither holds the open nor takes a line.
    std::fs::remove_file(dir.join("admin.log")).unwrap();
    nix::unistd::mkfifo(&dir.join("admin.log"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    assert!(OperationsLog::open(&dir.join("admin.log"), None).is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **The operator's logs are the operator's to read**, per Spec section 8:
/// a log opened with an owner is set to that uid and gid and `0640`
/// through the descriptor, whatever mode it stood at. Run as the test's own
/// uid, the one chown an unprivileged suite may make. Perturbation: drop
/// the `fchmod` and the world-readable file stays `0666`.
#[test]
fn a_log_is_set_to_its_owner_and_0640() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let path = std::env::temp_dir().join(format!("weaver-admin-log-owner-{}", std::process::id()));
    // Made exclusively after the leftover is removed, so a path planted in
    // between, a link included, refuses rather than being written through.
    let _ = std::fs::remove_file(&path);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
    let (uid, gid) = (
        nix::unistd::getuid().as_raw(),
        nix::unistd::getgid().as_raw(),
    );
    drop(OperationsLog::open(&path, Some((uid, gid))).unwrap());
    let meta = std::fs::metadata(&path).unwrap();
    assert_eq!(meta.mode() & 0o7777, 0o640);
    assert_eq!((meta.uid(), meta.gid()), (uid, gid));
    let _ = std::fs::remove_file(&path);
}

/// **A log name hard-linked to another file is refused** (#98; the custody
/// audit's G4): `O_NOFOLLOW` refuses a symbolic link and not a hard one, so
/// the open judges the link count on its descriptor. A file with one link
/// opens; the same file with a second link refuses, and nothing is written
/// to it. Perturbation: drop the link count from `log_standing`, and the
/// linked file opens.
#[test]
fn a_hard_linked_log_is_refused() {
    let dir = std::env::temp_dir().join(format!(
        "weaver-admin-log-link-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("trace.ndjson");
    std::fs::write(&target, "kept\n").unwrap();
    let log = dir.join("state.log");
    std::fs::write(&log, "").unwrap();
    assert!(open_append(&log, None).is_ok(), "one link opens");
    std::fs::remove_file(&log).unwrap();
    std::fs::hard_link(&target, &log).unwrap();
    assert!(open_append(&log, None).is_err(), "a second link refuses");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A log owned by another principal is refused** (#98): one this open
/// made is the creator's, and one standing is the creator's or the owner's
/// asked for. Judged as a function, since the suite's uid cannot make a file
/// another uid owns. Perturbation: drop the owner comparison, and the
/// stranger's file stands.
#[test]
fn a_log_owned_by_a_stranger_is_refused() {
    assert_eq!(log_standing(1, 0, 0, None), Ok(()));
    assert_eq!(log_standing(1, 0, 0, Some(0)), Ok(()));
    assert_eq!(log_standing(1, 1000, 0, Some(1000)), Ok(()));
    assert!(log_standing(1, 1234, 0, None).is_err(), "a stranger's file");
    assert!(
        log_standing(1, 1234, 0, Some(0)).is_err(),
        "not the owner asked for"
    );
    assert!(log_standing(2, 0, 0, None).is_err(), "two links");
}

/// **A timed line's `wall_ms` is the act's end reading, never a second
/// reading** (Spec section 8, the two clocks): the end reading handed in is
/// far from the wall clock now, so a line that read the clock again
/// differs. A duration that was not measured is left out rather than
/// written as zero. Perturbations, each watched to fail: take `wall_ms`
/// from a fresh reading and the first line reads today's clock; write an
/// unmeasured duration as zero and the second line carries `elapsed_ms`.
#[test]
fn a_timed_line_carries_its_end_reading_and_omits_an_unmeasured_duration() {
    let path = std::env::temp_dir().join(format!(
        "weaver-admin-log-timed-{}.ndjson",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut log = OperationsLog::open(&path, None).unwrap();
    for elapsed_ms in [Some(4), None] {
        let mut timed = act("validate", "validated", None);
        timed.timed = Some(Timed {
            act: Some("00112233aabbccdd".into()),
            started_ms: 3,
            elapsed_ms,
            ended_wall_ms: 7,
        });
        log.record(&timed).unwrap();
    }
    let text = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["wall_ms"], 7, "{}", lines[0]);
    assert_eq!(lines[0]["started_ms"], 3);
    assert_eq!(lines[0]["elapsed_ms"], 4);
    assert_eq!(lines[0]["act"], "00112233aabbccdd");
    assert_eq!(lines[1]["wall_ms"], 7);
    assert!(lines[1].get("elapsed_ms").is_none(), "{}", lines[1]);
}

/// A folder of this test's own for a log that turns over.
fn turning(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("weaver-admin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A log of `bytes` bytes that begins with `first`.
fn standing(path: &Path, first: &str, bytes: u64) {
    std::fs::write(path, first).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .unwrap()
        .set_len(bytes)
        .unwrap();
}

fn begins(path: &Path, first: &str) -> bool {
    std::fs::read(path).unwrap().starts_with(first.as_bytes())
}

/// **A process's log turns over at the size, and one older file is kept**
/// (#1005; Spec section 8): one byte short it is appended to, and at the size
/// it becomes `.1`, which replaces the older one, and the new log begins
/// empty with the log's mode. Perturbations, each watched to fail: turn over
/// past the size alone; open the log without the rename.
#[test]
fn a_processs_log_turns_over_at_its_size() {
    use std::os::unix::fs::MetadataExt;
    let dir = turning("turn");
    let (log, older) = (dir.join("worker.log"), dir.join("worker.log.1"));
    let me = Some((
        nix::unistd::getuid().as_raw(),
        nix::unistd::getgid().as_raw(),
    ));
    standing(&log, "first", TURNOVER - 1);
    let (mut file, said) = open_turning(&log, me).unwrap();
    assert_eq!(said, None);
    assert!(!older.exists(), "one byte short turns nothing over");
    file.write_all(b"x").unwrap();
    drop(file);
    assert_eq!(std::fs::metadata(&log).unwrap().len(), TURNOVER);

    std::fs::write(&older, "older").unwrap();
    let (mut file, said) = open_turning(&log, me).unwrap();
    assert_eq!(said, None);
    file.write_all(b"second").unwrap();
    assert_eq!(std::fs::metadata(&log).unwrap().len(), 6);
    assert!(begins(&log, "second"));
    assert!(begins(&older, "first"), "the older file is replaced");
    for path in [&log, &older] {
        assert_eq!(std::fs::metadata(path).unwrap().mode() & 0o7777, 0o640);
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A turnover that fails hands over the log as it stands, and says why**
/// (#1005): a folder at the name with `.1` refuses the rename, the log takes
/// the next line, and nothing is lost. Perturbation: answer the rename's
/// error as a refusal, and the open fails.
#[test]
fn a_turnover_that_fails_keeps_the_log() {
    let dir = turning("turn-fails");
    let log = dir.join("state.log");
    standing(&log, "first", TURNOVER);
    std::fs::create_dir(dir.join("state.log.1")).unwrap();
    let (mut file, said) = open_turning(&log, None).unwrap();
    let said = said.expect("the reason is answered");
    assert!(said.contains("state.log"), "{said}");
    file.write_all(b"next").unwrap();
    assert_eq!(std::fs::metadata(&log).unwrap().len(), TURNOVER + 4);
    assert!(begins(&log, "first"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A new log that can not be opened gives the standing one its name back**, so
/// that the process writes to the log at the name and not to `.1`. Perturbation:
/// answer the standing log without the second rename.
#[test]
fn a_new_log_that_does_not_open_leaves_the_standing_one_at_its_name() {
    let dir = turning("turn-unopened");
    let (log, older) = (dir.join("state.log"), dir.join("state.log.1"));
    std::fs::write(&log, "first").unwrap();
    let held = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    let (mut file, said) = turn_over(&log, &older, held, || {
        assert!(older.exists(), "the rename went before");
        Err(std::io::Error::other("no descriptor is left"))
    });
    let said = said.expect("the reason is answered");
    assert!(said.contains("no descriptor is left"), "{said}");
    file.write_all(b" and next").unwrap();
    assert_eq!(std::fs::read(&log).unwrap(), b"first and next");
    assert!(!older.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// **`admin.log` stays whole** (#1005): past the size it is appended to, and
/// no second file is made. Perturbation: open it through `open_turning`.
#[test]
fn the_operations_log_never_turns_over() {
    let dir = turning("whole");
    let log = dir.join("admin.log");
    standing(&log, "first", TURNOVER + 1);
    drop(OperationsLog::open(&log, None).unwrap());
    assert!(begins(&log, "first"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A line that the log takes in part is not written on** (#81, Spec section
/// 8): a pipe with room for a part of it stands for a disk that fills.
/// Perturbation: write all of it, and the second write is refused as one that
/// would block.
#[test]
fn a_line_taken_in_part_fails_and_is_written_no_further() {
    use std::io::Read;
    let (mut reads, writes) = std::io::pipe().unwrap();
    let writes = OwnedFd::from(writes);
    nix::fcntl::fcntl(&writes, nix::fcntl::FcntlArg::F_SETPIPE_SZ(4096)).unwrap();
    nix::fcntl::fcntl(
        &writes,
        nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK),
    )
    .unwrap();
    let mut log = OperationsLog {
        file: std::fs::File::from(writes),
    };
    let said = log
        .record(&act("load", &"x".repeat(6000), None))
        .expect_err("not whole");
    assert!(
        said.to_string()
            .starts_with("the log took 4096 of a line's "),
        "{said}"
    );
    drop(log);
    let mut took = Vec::new();
    reads.read_to_end(&mut took).unwrap();
    assert_eq!(took.len(), 4096);
}
