//! Test-only: the act records of `weaver-admin-Spec` section 8, composed,
//! queued, handed and replaced.

use super::*;
use crate::{AgentName, ServiceConfig, save_points, surface};

/// One record whose `act` is the caller's.
fn record(act: &str) -> AdminActRecord {
    AdminActRecord {
        act: act.into(),
        verb: "install-loop".into(),
        command: "weaver-admin install-loop alpha".into(),
        uid: 1000,
        inputs: Vec::new(),
        answer: Some("loop_installed".into()),
        refused: None,
        run: None,
        save_point: None,
        started_wall_ms: 1_795_651_200_000,
        ended_wall_ms: 1_795_651_200_040,
        started_monotonic_ns: "5000000".into(),
        ended_monotonic_ns: "45000000".into(),
        boot: "0123abcd-4567-89ab-cdef-0123456789ab".into(),
    }
}

/// The `act` of the `n`th record, 16 lowercase hex.
fn act(n: usize) -> String {
    format!("{n:016x}")
}

fn line(act_id: &str) -> String {
    record(act_id).render()
}

/// A judged territory and its descriptor, in a configuration whose verbs
/// write `admin.log` there.
fn territory(tag: &str) -> (ServiceConfig, crate::scratch::Scratch) {
    let (mut config, base) = crate::tests::log_config(tag);
    config.territory_fd = Some(save_points::open_directory(&config.territory).unwrap());
    (config, base)
}

fn queue_bytes(config: &ServiceConfig) -> Vec<u8> {
    std::fs::read(config.territory.join(QUEUE)).unwrap_or_default()
}

fn log_lines(config: &ServiceConfig) -> Vec<serde_json::Value> {
    std::fs::read_to_string(config.admin_log())
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a log line parses"))
        .collect()
}

fn fd(config: &ServiceConfig) -> BorrowedFd<'_> {
    config.territory_fd.as_ref().unwrap().as_fd()
}

/// **An act queues its record by the call that writes its final line**
/// (Spec section 8): one line in `acts.ndjson` the floor's judgment passes,
/// naming the verb, the command line and the outcome's word, and the final `admin.log` line carrying the same `act`,
/// the start's wall reading as `started_ms`, the duration as `elapsed_ms`
/// and the end's wall reading as its `wall_ms`. A refusal queues a record
/// too, its refusal's word in it.
///
/// Perturbations, each watched to fail: queue nothing from `record_final`
/// and the queue is empty; leave the line untimed and it carries no `act`.
/// The line's `wall_ms` taken from a second reading is caught by the log's
/// own test (`a_timed_line_carries_its_end_reading_and_omits_an_unmeasured_duration`),
/// whose end reading is set apart from the clock.
#[test]
fn an_act_queues_its_record_beside_its_final_line() {
    let (config, _base) = territory("acts-queued");
    for outcome in [
        Ok(weaver_types::LifecycleAnswer::Validated { tool_text: None }),
        Err(LifecycleRefusal::Malformed),
    ] {
        crate::record_final(
            &config,
            "validate",
            &outcome,
            crate::Final {
                laid: None,
                schema: None,
                entries: None,
                after: Vec::new(),
                start: &ActStart::draw(),
                stdin: None,
            },
        );
    }
    let queued = String::from_utf8(queue_bytes(&config)).unwrap();
    let records: Vec<AdminActRecord> = queued
        .lines()
        .map(|line| judge(line.as_bytes()).expect("each queued line judges"))
        .collect();
    assert_eq!(records.len(), 2, "{queued}");
    let lines = log_lines(&config);
    for (record, line) in records.iter().zip(&lines[lines.len() - 2..]) {
        assert_eq!(record.verb, "validate");
        assert_eq!(record.command, "weaver-admin validate alpha");
        assert_eq!(record.inputs, Vec::<ActInput>::new(), "it read neither");
        assert_eq!(line["act"], record.act.as_str(), "{line}");
        assert_eq!(line["started_ms"], record.started_wall_ms, "{line}");
        assert_eq!(line["wall_ms"], record.ended_wall_ms, "{line}");
        assert_eq!(
            line["elapsed_ms"],
            record.elapsed_ms().expect("monotonic"),
            "{line}"
        );
        assert!(line.get("unqueued").is_none(), "{line}");
    }
    assert_eq!(records[0].answer.as_deref(), Some("validated"));
    assert_eq!(records[1].refused.as_deref(), Some("malformed"));
    assert_ne!(records[0].act, records[1].act, "each act draws its own");
}

/// **A refusal after the root's admission is the act's, recorded as any
/// refusal is** (Spec section 8): a coordination root this crate does not
/// own refuses the run directory, and the act's final line and its queued
/// record name the verb and `boundary_unverified`.
///
/// Perturbation: return the run directory's refusal before `record_final`
/// and the queue is empty.
#[test]
fn a_refused_run_directory_is_the_acts_refusal_and_recorded() {
    let (config, _base) = territory("acts-run-directory");
    assert_eq!(
        crate::dispatch(
            &config,
            surface::Request::Validate(AgentName("alpha".into()))
        ),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    let queued = String::from_utf8(queue_bytes(&config)).unwrap();
    let record = judge(queued.trim_end().as_bytes()).expect("one record queued");
    assert_eq!(record.verb, "validate");
    assert_eq!(record.refused.as_deref(), Some("boundary_unverified"));
    let line = log_lines(&config).pop().expect("the final line");
    assert_eq!(line["act"], record.act.as_str(), "{line}");
    assert_eq!(line["verb"], "validate", "{line}");
}

/// **A read writes its timed line and queues nothing** (Spec section 8): the
/// four reads change nothing, so `read-prompt` leaves no record, while its
/// `admin.log` line carries `act`, `started_ms` and `elapsed_ms` as every
/// act's does.
///
/// Perturbation: drop the reads' exclusion and the queue holds a line.
#[test]
fn a_read_writes_its_timed_line_and_queues_nothing() {
    let (mut config, _base) = territory("acts-read");
    std::fs::remove_dir_all(config.run_directory()).unwrap();
    std::fs::create_dir_all(config.territory.join("save-points")).unwrap();
    config.save_points =
        Some(save_points::open_directory(&config.territory.join("save-points")).unwrap());
    assert_eq!(
        crate::dispatch(
            &config,
            surface::Request::ReadPrompt(AgentName("alpha".into()))
        ),
        Ok(weaver_types::LifecycleAnswer::NoPrompt)
    );
    assert!(queue_bytes(&config).is_empty(), "nothing queued");
    let line = log_lines(&config).pop().expect("the read's line");
    assert_eq!(line["verb"], "read-prompt");
    assert!(
        line["act"].as_str().is_some_and(|id| id.len() == 16),
        "{line}"
    );
    assert!(line["started_ms"].as_u64().is_some(), "{line}");
    assert!(line["elapsed_ms"].as_u64().is_some(), "{line}");
}

/// **A queue that is refused names `unqueued` and changes no answer** (Spec
/// section 8): a link planted at the queue's name, a queue with a second
/// link, and a FIFO each refuse the queue by their own wall, the act's answer
/// stands, and its final line names `unqueued` with the reason: the link at
/// the open, by `O_NOFOLLOW`, the second link by the link count, the FIFO by
/// the regular-file judgment.
///
/// Perturbations, each watched to fail: open the queue without
/// `O_NOFOLLOW` (the identity check then refuses the link by another
/// reason), drop the link count or the regular-file judgment.
#[test]
fn a_refused_queue_names_unqueued_and_changes_no_answer() {
    for (plant, reason) in [
        ("link", "the queue does not open"),
        ("second-link", "more than one link"),
        ("fifo", "not a regular file"),
    ] {
        let (config, _base) = territory(&format!("acts-refused-{plant}"));
        let path = config.territory.join(QUEUE);
        match plant {
            "link" => {
                std::os::unix::fs::symlink(config.territory.join("elsewhere"), &path).unwrap();
            }
            "second-link" => {
                std::fs::write(&path, b"").unwrap();
                std::fs::hard_link(&path, config.territory.join("other")).unwrap();
            }
            _ => {
                nix::unistd::mkfifo(&path, nix::sys::stat::Mode::from_bits_truncate(0o640)).unwrap()
            }
        }
        // The answer is the run directory's refusal, a coordination root this
        // crate does not own, which every act's path to its record passes.
        let answered = crate::dispatch(
            &config,
            surface::Request::Validate(AgentName("alpha".into())),
        );
        assert_eq!(
            answered,
            Err(LifecycleRefusal::BoundaryUnverified),
            "{plant}"
        );
        let line = log_lines(&config).pop().expect("the final line");
        assert!(
            line["unqueued"]
                .as_str()
                .is_some_and(|why| why.contains(reason)),
            "{plant}: {line}"
        );
        assert!(line["act"].as_str().is_some(), "{plant}: {line}");
    }
}

/// **An append writes its line feed first where the queue ends on a
/// fragment, in the record's one write** (Spec section 8), so the fragment
/// stands on its own line and never joins the record.
///
/// Perturbation: drop the fragment check and the record joins the fragment.
#[test]
fn an_append_after_a_fragment_starts_a_line_of_its_own() {
    let (config, _base) = territory("acts-fragment");
    std::fs::write(config.territory.join(QUEUE), b"{\"act\":\"0").unwrap();
    assert_eq!(
        queue(fd(&config), config.file_owner(), &line(&act(1))),
        Queuing::Queued
    );
    assert_eq!(
        queue(fd(&config), config.file_owner(), &line(&act(2))),
        Queuing::Queued
    );
    assert_eq!(
        String::from_utf8(queue_bytes(&config)).unwrap(),
        format!("{{\"act\":\"0\n{}\n{}\n", line(&act(1)), line(&act(2)))
    );
}

/// **A write that fails or writes short is truncated back, `unqueued`, and
/// one whose truncate fails too is `unrestored`** (Spec section 8): the queue
/// holds what it held before, and where it cannot be cut back both reasons
/// are named.
///
/// Perturbations, each watched to fail: skip the truncate and the short
/// write's bytes stay; answer `unqueued` where the truncate failed and the
/// third case reads `unqueued`.
#[test]
fn a_failed_write_is_undone_or_named_unrestored() {
    let (config, _base) = territory("acts-undone");
    let path = config.territory.join(QUEUE);
    std::fs::write(&path, format!("{}\n", line(&act(1)))).unwrap();
    let before = std::fs::read(&path).unwrap();
    let file = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .open(&path)
        .unwrap();
    let failed = queue_into(&file, &line(&act(2)), |_, _| Err(nix::Error::ENOSPC));
    assert!(
        matches!(failed, Queuing::Unqueued(ref why) if why.contains("write failed")),
        "{failed:?}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing of it stays");
    let short = queue_into(&file, &line(&act(2)), |file, bytes| {
        nix::unistd::write(file, &bytes[..10])
    });
    assert!(
        matches!(short, Queuing::Unqueued(ref why) if why.contains("took 10")),
        "{short:?}"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "the short write is cut back"
    );
    let read_only = std::fs::File::open(&path).unwrap();
    let unrestored = queue_into(&read_only, &line(&act(2)), |_, _| Err(nix::Error::EIO));
    assert!(
        matches!(unrestored, Queuing::Unrestored { ref write, ref truncate }
            if write.contains("write failed") && truncate.contains("not truncated back")),
        "{unrestored:?}"
    );
}

/// **An appender reopens a queue a replacement renamed away beneath it**
/// (Spec section 8): a replacement that lands after the appender judged the
/// old queue and before it took the lock is caught by the identity check,
/// and the record lands in the new queue, never in the one renamed away.
/// The replacement runs from the opening's hook, so the order is fixed.
///
/// Perturbation: drop the identity check from `locked_queue` and the
/// record lands in the unlinked queue, missing from the new one.
#[test]
fn an_appender_reopens_a_queue_replaced_beneath_it() {
    let (config, _base) = territory("acts-reopen");
    std::fs::write(config.territory.join(QUEUE), b"").unwrap();
    let (territory, owner) = (fd(&config), config.file_owner());
    let mut replaced = false;
    let file = locked_queue_with(territory, owner, Duration::from_secs(1), &mut |stage| {
        if stage == Opening::Judged && !replaced {
            replaced = true;
            lay_queue(territory, owner, b"").unwrap();
        }
    })
    .unwrap();
    assert!(
        replaced,
        "the replacement ran between the judgment and the lock"
    );
    let queued = queue_into(&file, &line(&act(7)), |file, bytes| {
        nix::unistd::write(file, bytes)
    });
    assert_eq!(queued, Queuing::Queued);
    drop(file);
    assert_eq!(
        String::from_utf8(queue_bytes(&config)).unwrap(),
        format!("{}\n", line(&act(7)))
    );
}

/// **An appender opens again where the queue lost its last link before its
/// judgment** (Spec section 8): a replacement that lands between the open and
/// the judgment leaves the descriptor with no link, which is a queue renamed
/// away, not one with more than one link, and the record lands in the new
/// queue.
///
/// Perturbation: judge a descriptor with no link as one with several and
/// the append is refused, naming more than one link.
#[test]
fn an_appender_opens_again_where_the_queue_lost_its_last_link() {
    let (config, _base) = territory("acts-unlinked");
    std::fs::write(config.territory.join(QUEUE), b"").unwrap();
    let (territory, owner) = (fd(&config), config.file_owner());
    let mut replaced = false;
    let file = locked_queue_with(territory, owner, Duration::from_secs(1), &mut |stage| {
        if stage == Opening::Opened && !replaced {
            replaced = true;
            lay_queue(territory, owner, b"").unwrap();
        }
    });
    assert!(
        replaced,
        "the replacement ran between the open and the judgment"
    );
    let file = file.expect("the queue opened again");
    let queued = queue_into(&file, &line(&act(8)), |file, bytes| {
        nix::unistd::write(file, bytes)
    });
    assert_eq!(queued, Queuing::Queued);
    drop(file);
    assert_eq!(
        String::from_utf8(queue_bytes(&config)).unwrap(),
        format!("{}\n", line(&act(8)))
    );
}

/// **A replacement renamed into place whose territory sync failed says so**
/// (Spec section 8, the handing): the new queue stands and is what the next
/// read finds, so the failure is `Unsynced`, never `Kept`, which would tell
/// the operator the handed records were still queued.
///
/// Perturbation: answer a failed sync `Kept` and the first assertion fails.
#[test]
fn a_replacement_whose_sync_failed_is_told_from_one_not_renamed() {
    let (config, _base) = territory("acts-unsynced");
    std::fs::write(config.territory.join(QUEUE), b"old\n").unwrap();
    let laid = lay_queue_with(fd(&config), config.file_owner(), b"new\n", |_| {
        Err(nix::Error::EIO)
    });
    assert!(
        matches!(laid, Err(Unreplaced::Unsynced(ref why)) if why.contains("not synced")),
        "{laid:?}"
    );
    assert_eq!(queue_bytes(&config), b"new\n", "the new queue stands");
}

/// **The handing judges each line and hands the oldest 256 that pass, in
/// the floor's own form** (Spec section 8): a line the judgment refuses is
/// set aside by digest and length, a record spelled otherwise is handed as
/// the floor renders it, the 257th passing record waits, and the enter
/// names the handed records' digest and count.
///
/// Perturbations, each watched to fail: hand the line as read and the
/// canonical form keeps its spacing; drop the cap and 300 are handed.
#[test]
fn the_handing_hands_the_oldest_256_that_judge() {
    let spaced = line(&act(0)).replacen(':', ": ", 1);
    let mut bytes = format!("{spaced}\nnot a record\n");
    for n in 1..300 {
        bytes.push_str(&line(&act(n)));
        bytes.push('\n');
    }
    let handing = hand_from(bytes.as_bytes());
    assert_eq!(handing.noted, bytes.len() as u64);
    assert_eq!(handing.handed.len(), 256);
    assert_eq!(handing.kept.len(), 300 - 256);
    assert_eq!(handing.kept[0], line(&act(256)).into_bytes());
    assert_eq!(
        handing.unhandled,
        vec![(digest(b"not a record"), b"not a record".len() as u64)]
    );
    assert!(
        handing
            .canonical
            .starts_with(&format!("{}\n", line(&act(0))))
    );
    let named = handing.named().expect("records are handed");
    assert_eq!(named.count, 256);
    assert_eq!(named.sha256, digest(handing.canonical.as_bytes()));
    assert!(!handing.fragment);
    assert!(
        hand_from(b"").named().is_none(),
        "an empty queue hands none"
    );
}

/// **The queue is replaced once `Ready` came by what was not handed and what
/// was appended since** (Spec section 8): the handed records and the lines
/// that failed are gone, the records past 256 stay ahead of the appended
/// ones, and an append that closed a fragment the read ended on leaves no
/// empty line. Reading the queue for a handing alone replaces nothing.
///
/// Perturbations, each watched to fail: write the appended bytes alone and
/// the kept records are lost; keep the fragment's closing line feed and the
/// new queue opens with an empty line.
#[test]
fn the_queue_is_replaced_by_what_was_not_handed_and_what_came_since() {
    let (config, _base) = territory("acts-replaced");
    let mut bytes = String::from("broken line\n");
    for n in 0..258 {
        bytes.push_str(&line(&act(n)));
        bytes.push('\n');
    }
    std::fs::write(config.territory.join(QUEUE), &bytes).unwrap();
    let handing = take_for_handing(fd(&config), config.file_owner()).unwrap();
    assert_eq!(
        queue_bytes(&config),
        bytes.as_bytes(),
        "the read replaces nothing"
    );
    assert_eq!(
        queue(fd(&config), config.file_owner(), &line(&act(900))),
        Queuing::Queued
    );
    replace_after_ready(fd(&config), config.file_owner(), &handing).unwrap();
    assert_eq!(
        String::from_utf8(queue_bytes(&config)).unwrap(),
        format!(
            "{}\n{}\n{}\n",
            line(&act(256)),
            line(&act(257)),
            line(&act(900))
        )
    );
    // A read that ended on a fragment, the next append closing it.
    std::fs::write(
        config.territory.join(QUEUE),
        format!("{}\n{}", line(&act(1)), line(&act(2))),
    )
    .unwrap();
    let handing = take_for_handing(fd(&config), config.file_owner()).unwrap();
    assert!(handing.fragment);
    assert_eq!(handing.handed.len(), 2);
    assert_eq!(
        queue(fd(&config), config.file_owner(), &line(&act(3))),
        Queuing::Queued
    );
    replace_after_ready(fd(&config), config.file_owner(), &handing).unwrap();
    assert_eq!(
        String::from_utf8(queue_bytes(&config)).unwrap(),
        format!("{}\n", line(&act(3)))
    );
}

/// **A line that fails the judgment is logged `unhandled` and dropped at the
/// replacement** (Spec section 8): the start step's handing writes one
/// `admin.log` line naming `unhandled` with the line's sha256 and length, and
/// a diagnostic start step hands nothing and logs nothing.
///
/// Perturbations, each watched to fail: skip the log line and none names
/// `unhandled`; hand under a diagnostic binding and it returns a handing.
#[test]
fn a_failing_line_is_logged_unhandled_and_dropped() {
    let (config, _base) = territory("acts-unhandled");
    std::fs::write(
        config.territory.join(QUEUE),
        format!("garbage\n{}\n", line(&act(1))),
    )
    .unwrap();
    let diagnostic = crate::hand_queue(&config, &weaver_types::EnterBinding::Diagnostic);
    assert!(
        diagnostic.is_none(),
        "a diagnostic start step hands nothing"
    );
    assert!(log_lines(&config).is_empty());
    let seeding = weaver_types::EnterBinding::Seeding {
        prompt: Some("You are Ada.".into()),
        entries: None,
    };
    let handing = crate::hand_queue(&config, &seeding).expect("a handing");
    assert_eq!(handing.handed.len(), 1);
    let logged = log_lines(&config).pop().expect("the unhandled line");
    assert_eq!(logged["outcome"], "unhandled", "{logged}");
    assert_eq!(logged["sha256"], digest(b"garbage"), "{logged}");
    assert_eq!(logged["bytes"], 7, "{logged}");
    crate::replace_handed(&config, &handing);
    assert!(queue_bytes(&config).is_empty(), "both lines left the queue");
    // **A queue of one empty line is judged as any line is**: it is
    // logged `unhandled` and dropped, as it would be with a record after
    // it. Perturbation: return early on a queue of one line feed and no
    // line names it, the line staying queued.
    std::fs::write(config.territory.join(QUEUE), b"\n").unwrap();
    let handing = crate::hand_queue(&config, &seeding).expect("a handing");
    assert!(handing.handed.is_empty());
    assert_eq!(handing.unhandled, vec![(digest(b""), 0)]);
    let logged = log_lines(&config).pop().expect("the empty line's line");
    assert_eq!(logged["outcome"], "unhandled", "{logged}");
    assert_eq!(logged["bytes"], 0, "{logged}");
    crate::replace_handed(&config, &handing);
    assert!(
        queue_bytes(&config).is_empty(),
        "the empty line left the queue"
    );
}

/// **A record of a verb that is gone costs itself alone** (Spec section 8): the
/// queue may hold one that an older admin wrote, here `plan-update`, which left
/// with its engine. It is logged `unhandled` and dropped, and the records before
/// and after it are handed.
///
/// Perturbation: end the handing at the first line that fails its judgment and
/// the record after it is not handed.
#[test]
fn a_record_of_a_gone_verb_costs_no_other_record() {
    let (config, _base) = territory("acts-gone-verb");
    let gone = line(&act(2)).replace("install-loop", "plan-update");
    std::fs::write(
        config.territory.join(QUEUE),
        format!("{}\n{gone}\n{}\n", line(&act(1)), line(&act(3))),
    )
    .unwrap();
    let seeding = weaver_types::EnterBinding::Seeding {
        prompt: Some("You are Ada.".into()),
        entries: None,
    };
    let handing = crate::hand_queue(&config, &seeding).expect("a handing");
    let handed: Vec<&str> = handing.handed.iter().map(|one| one.act.as_str()).collect();
    assert_eq!(handed, [act(1), act(3)]);
    let logged = log_lines(&config);
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert_eq!(logged[0]["outcome"], "unhandled");
    assert_eq!(logged[0]["sha256"], digest(gone.as_bytes()));
}

/// **The record names what the act read, its outcome, its run and its save
/// point** (`weaver-trace-Spec` section 3): `stdin` and `declaration` in
/// that order, the boundary file having retired with the trace door; a `Left`'s save point and the run it was taken
/// in; an install's save point; a noted run over an answer's; and a record past 4096 bytes, or one
/// whose clock did not read, is not composed.
///
/// Perturbations, each watched to fail: prefer the answer's run and the
/// noted one is lost; leave `TablesInstalled` out of the save point's arm
/// and the install's record names none; drop the bound and the long record's refusal names
/// its judgment instead; read a failed monotonic clock as zero and the
/// unstarted record composes.
#[test]
fn the_record_names_its_inputs_outcome_run_and_save_point() {
    let start = ActStart {
        act: Ok(act(5)),
        wall_ms: 10,
        monotonic_ns: Ok(1_000),
        boot: Ok("0123abcd-4567-89ab-cdef-0123456789ab".into()),
    };
    let end = ActEnd {
        wall_ms: 9,
        monotonic_ns: Ok(2_999_999),
    };
    assert_eq!(
        elapsed_ms(&start, &end),
        Some(2),
        "rounded down, the wall step ignored"
    );
    let report: weaver_types::SavePointReport = serde_json::from_value(serde_json::json!({
        "save_point": "ab",
        "name": "20261211T000000Z-ab.save-point",
        "run": "run-left",
        "sequence": 3,
        "turn": 1,
        "event_run": "run-left",
        "position": 3
    }))
    .expect("a report");
    let left = Ok(weaver_types::LifecycleAnswer::Left {
        save_point: Some(report),
        forced: false,
        no_state: false,
    });
    let _ = ActStart::draw();
    note_declaration(b"[agent]\n");
    let composed = compose(
        "unload",
        "weaver-admin unload alpha".into(),
        0,
        &start,
        &end,
        Some(input("stdin", b"x")),
        &left,
    )
    .expect("composes");
    assert_eq!(
        composed
            .inputs
            .iter()
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>(),
        ["stdin", "declaration"]
    );
    assert_eq!(composed.answer.as_deref(), Some("left"));
    assert_eq!(composed.run.as_deref(), Some("run-left"));
    assert_eq!(
        composed.save_point.as_deref(),
        Some("20261211T000000Z-ab.save-point")
    );
    // **An install names the save point it published**, `install-tables`'s
    // as `install-state`'s (`weaver-admin-operator-contract` section 8.18).
    let installed = Ok(weaver_types::LifecycleAnswer::TablesInstalled {
        sha256: "00".repeat(32),
        bytes: 12,
        save_point: "20261217T000000Z-cd.save-point".into(),
    });
    let tables = compose(
        "install-tables",
        "weaver-admin install-tables alpha".into(),
        0,
        &start,
        &end,
        None,
        &installed,
    )
    .expect("composes");
    assert_eq!(
        tables.save_point.as_deref(),
        Some("20261217T000000Z-cd.save-point")
    );
    note_run("run-noted");
    let noted = compose("unload", "c".into(), 0, &start, &end, None, &left).unwrap();
    assert_eq!(noted.run.as_deref(), Some("run-noted"));
    let long = compose(
        "unload",
        "x".repeat(ADMIN_ACT_BOUND),
        0,
        &start,
        &end,
        None,
        &left,
    );
    assert!(
        matches!(long, Err(ref why) if why.contains("past its bound of 4096")),
        "{long:?}"
    );
    let unbooted = ActStart {
        boot: Err("the boot identifier did not read: gone".into()),
        ..start.clone()
    };
    assert!(compose("unload", "c".into(), 0, &unbooted, &end, None, &left).is_err());
    // **A monotonic reading that failed is carried as the failure**, never
    // as zero: no duration from the clock's origin is measured or recorded.
    let unread = Err("the monotonic clock did not read: gone".to_string());
    let unstarted = ActStart {
        monotonic_ns: unread.clone(),
        ..start.clone()
    };
    let unended = ActEnd {
        monotonic_ns: unread,
        ..end.clone()
    };
    assert_eq!(elapsed_ms(&unstarted, &end), None);
    assert_eq!(elapsed_ms(&start, &unended), None);
    for (first, last) in [(&unstarted, &end), (&start, &unended)] {
        let refused = compose("unload", "c".into(), 0, first, last, None, &left);
        assert!(
            matches!(refused, Err(ref why) if why.contains("monotonic clock did not read")),
            "{refused:?}"
        );
    }
}

/// **The act's start reads the kernel's boot identifier and a fresh `act`**
/// (Spec section 8, the two clocks), each the floor's shape.
#[test]
fn the_start_draws_an_act_and_reads_the_boot() {
    let start = ActStart::draw();
    let id = start.act.expect("drawn");
    assert_eq!(id.len(), 16);
    assert!(
        id.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    let boot = start.boot.expect("read");
    assert_eq!(
        boot.split('-').map(str::len).collect::<Vec<_>>(),
        [8, 4, 4, 4, 12]
    );
    assert_ne!(ActStart::draw().act.unwrap(), id);
}

/// **The handed records' memfd holds their canonical form under all four
/// seals** (`weaver-admin-coordinator-contract` section 3).
///
/// Perturbation: drop a seal and the check fails.
#[test]
fn the_handed_memfd_is_sealed() {
    use nix::fcntl::{FcntlArg, SealFlag, fcntl};
    let canonical = format!("{}\n", line(&act(1)));
    let memfd = sealed_memfd(c"weaver-admin-acts", canonical.as_bytes()).unwrap();
    let seals = SealFlag::from_bits_truncate(fcntl(&memfd, FcntlArg::F_GET_SEALS).unwrap());
    assert!(seals.contains(
        SealFlag::F_SEAL_WRITE
            | SealFlag::F_SEAL_GROW
            | SealFlag::F_SEAL_SHRINK
            | SealFlag::F_SEAL_SEAL
    ));
    let mut held = vec![0u8; canonical.len()];
    assert_eq!(
        nix::sys::uio::pread(&memfd, &mut held, 0).unwrap(),
        canonical.len()
    );
    assert_eq!(held, canonical.as_bytes());
}

/// **A held lock is waited for only so long** (Spec section 8): with the
/// queue locked from another open file, an append answers `unqueued` and a
/// start step hands no acts, the queue left as it stood.
///
/// Perturbation: take the lock with no bound and both wait for the holder,
/// which lets go only after them, so the append answers `Queued`.
#[test]
fn a_held_lock_leaves_the_append_unqueued_and_the_load_without_acts() {
    let (config, _base) = territory("acts-held");
    let standing = format!("{}\n", line(&act(1)));
    std::fs::write(config.territory.join(QUEUE), &standing).unwrap();
    let holder = std::fs::File::open(config.territory.join(QUEUE)).unwrap();
    // SAFETY: flock on a descriptor this test owns.
    let locked = unsafe { nix::libc::flock(holder.as_raw_fd(), nix::libc::LOCK_EX) };
    assert_eq!(locked, 0, "the test takes the lock");
    // The holder lets go on its own after a while, so a wait with no bound
    // fails the assertions rather than hanging the suite.
    let (done, waiting) = std::sync::mpsc::channel::<()>();
    let held = std::thread::spawn(move || {
        let _ = waiting.recv_timeout(Duration::from_secs(30));
        drop(holder);
    });

    let queued = queue_within(
        fd(&config),
        config.file_owner(),
        &line(&act(2)),
        Duration::from_millis(100),
    );
    let Queuing::Unqueued(why) = queued else {
        panic!("the append did not give the lock up: {queued:?}");
    };
    assert!(why.starts_with("the queue's lock is not taken"), "{why}");

    // The load's own call, at the shipped bound.
    let seeding = weaver_types::EnterBinding::Seeding {
        prompt: None,
        entries: None,
    };
    let handing = crate::hand_queue(&config, &seeding);
    assert!(handing.is_none(), "no acts are handed: {handing:?}");
    let logged = log_lines(&config).pop().expect("the handing's line");
    let outcome = logged["outcome"].as_str().unwrap_or_default();
    assert!(
        outcome.starts_with("not handed: the queue's lock is not taken"),
        "{logged}"
    );

    assert_eq!(queue_bytes(&config), standing.as_bytes());
    drop(done);
    held.join().unwrap();
}
