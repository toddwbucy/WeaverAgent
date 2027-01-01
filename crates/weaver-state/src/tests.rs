/// **The answer bound is the contract's one number**, per
/// `weaver-coordinator-state-contract` section 3: one mebibyte, which the
/// harness's `ANSWER_BOUND_BYTES` holds as the same number under its own
/// watch, the two crates seeing neither's constant.
#[test]
fn the_answer_bound_is_the_contracts_mebibyte() {
    assert_eq!(super::ANSWER_BOUND, 1024 * 1024);
    // The replay answer's own, the harness's `REPLAY_ANSWER_BOUND_BYTES`.
    assert_eq!(super::REPLAY_ANSWER_BOUND, 16 * 1024 * 1024);
}

/// **Each answer crosses to its own bound**, per
/// `weaver-coordinator-state-contract` section 3: a replay answer at sixteen
/// mebibytes crosses whole, one byte more crosses as its size and the bound,
/// and so does every other answer past one mebibyte, so that a member that
/// lives is not taken for a dead one. A fault is silence.
///
/// Perturbation: hold the replay to `ANSWER_BOUND` and the first fails; answer
/// nothing past a bound and the second and the last do; give every ask the
/// replay's bound and the last crosses.
#[test]
fn a_replay_answer_past_its_bound_names_its_size() {
    use super::{ANSWER_BOUND, REPLAY_ANSWER_BOUND, sendable};
    use weaver_state::Ask;
    let whole = "x".repeat(REPLAY_ANSWER_BOUND);
    assert_eq!(
        sendable(&Ask::Replay, None, Ok(whole.clone())).map(|frame| frame.len()),
        Some(REPLAY_ANSWER_BOUND)
    );
    assert_eq!(
        sendable(&Ask::Replay, None, Ok(whole + "x")).as_deref(),
        Some(
            "{\"answer\":{\"replay\":{\"past-bound\":{\"bytes\":16777217,\"bound\":16777216}}}}\n"
        )
    );
    let recall = Ask::Recall { last_turns: None };
    assert!(sendable(&recall, None, Ok("x".repeat(ANSWER_BOUND))).is_some());
    for (ask, name) in [(Ask::Identity, "identity"), (Ask::Shape, "shape")] {
        assert_eq!(
            sendable(&ask, None, Ok("x".repeat(ANSWER_BOUND + 1))),
            Some(format!(
                "{{\"answer\":{{\"{name}\":{{\"past-bound\":{{\"bytes\":1048577,\"bound\":1048576}}}}}}}}\n"
            ))
        );
    }
    let fault = || weaver_state::CustodyFault::SavePoint("a fault".into());
    assert_eq!(sendable(&Ask::Replay, None, Err(fault())), None);
}

/// A path under the temp directory, removed when the test ends, pass or
/// fail: the guard drops on the unwind a failed assertion takes as on a
/// clean return (#690 item C2.9).
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        match std::fs::symlink_metadata(&self.0) {
            Ok(meta) if meta.is_dir() => drop(std::fs::remove_dir_all(&self.0)),
            Ok(_) => drop(std::fs::remove_file(&self.0)),
            Err(_) => {}
        }
    }
}

/// **The vector is the territory and the preload name, and no flag**, per
/// `weaver-state-Spec` section 2: the engine flag and the service engine's
/// three left with that engine. Perturbation: accept `--engine` again and
/// the retired flag parses.
#[test]
fn the_vector_is_the_territory_and_the_preload_name() {
    fn words(v: &[&str]) -> std::vec::IntoIter<String> {
        v.iter()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }
    let serving = super::StoreVector::parse(words(&["/t"])).expect("parses");
    assert_eq!(serving.territory, "/t");
    assert!(serving.preload_socket.is_none());
    let diagnostic = super::StoreVector::parse(words(&["/t", "/t/preload.sock"])).expect("parses");
    assert_eq!(diagnostic.territory, "/t");
    assert_eq!(
        diagnostic.preload_socket.as_deref(),
        Some("/t/preload.sock")
    );
    // The retired flags refuse as any unknown flag does.
    for flag in ["--engine", "--store-socket", "--database", "--role"] {
        assert!(
            super::StoreVector::parse(words(&[flag, "x", "/t"])).is_none(),
            "{flag} retired with the service engine"
        );
    }
    assert!(
        super::StoreVector::parse(words(&["--other", "x", "/t"])).is_none(),
        "an unknown flag"
    );
    assert!(
        super::StoreVector::parse(words(&["/t", "/p", "/x"])).is_none(),
        "three positionals"
    );
    assert!(
        super::StoreVector::parse(words(&[])).is_none(),
        "no territory"
    );
}

use super::*;

/// **The preload door denies every uid but its owner.**
///
/// `bind` sets no mode, so this name would land at `0777 & ~umask` and
/// the boundary's permissions would be whatever umask the process
/// inherited. Only `uid() == 0` is admitted at the accept, so there is no
/// group to reach the door, and `0700` is the access it offers.
///
/// **The ambient umask is read and left alone**, and where it would
/// produce `0700` by itself the test says so and skips rather than
/// asserting against a run that cannot distinguish.
///
/// Perturbation: drop the `PreloadUmask::deny_all_but_owner()` guard from
/// `stand_preload_name` and this reports `0777`. Watched under exactly
/// that removal, and watched **here** - the form this replaced skipped
/// wherever the ambient umask already produced `0700`, which `0077` does,
/// so on a hardened image it ran nowhere while its record said otherwise.
#[test]
fn the_preload_door_denies_every_uid_but_its_owner() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-preload-mode-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    let path = scratch.0.to_str().expect("a utf-8 scratch path");
    // **The ambient umask is elected rather than read, so this runs
    // everywhere.** An earlier form read it and skipped where it already
    // produced `0700`, which `0077` does - a common hardened default, so
    // the watch skipped on a hardened CI image and a later removal of
    // the guard would have shipped green. Reading avoided a false red at
    // the cost of the watch running nowhere, which is the trade this
    // program does not take.
    //
    // `0o000` cannot produce `0700` by itself, so under it the mode on
    // disk is the election or nothing. The lock is held across the whole
    // window, and it is reentrant, so `stand_preload_name` taking it
    // again inside is a no-op rather than a wait.
    let elected = with_umask_held(|| {
        let previous = nix::sys::stat::umask(nix::sys::stat::Mode::empty());
        let stood = stand_preload_name(path);
        let seen = std::fs::metadata(path).map(|meta| meta.permissions().mode() & 0o777);
        nix::sys::stat::umask(previous);
        (stood, seen)
    });
    let (listener, seen) = elected;
    assert!(listener.is_some(), "the preload name stands");
    let mode = seen.expect("the socket is on disk");
    assert_eq!(
        mode, 0o700,
        "the door states its mode rather than inheriting one, got {mode:04o}"
    );
    drop(listener);
}

/// **A replay ask parks at an open preload until the seal**, per
/// `weaver-coordinator-state-contract` section 2 and
/// `state-replay-answers-at-the-seal`: where the door stands and no
/// seal has landed the ask parks, a second replaces the first with one
/// answer still owed, the seal readies exactly one answer, and a
/// sealless close readies nothing because the seal alone answers.
/// Where no door stands the ask answers immediately.
///
/// Perturbation: make `parks` ignore the seal (park whenever the door
/// stands) and the after-the-seal case fails; make `take_ready` ignore
/// the seal and the sealless case fails.
#[test]
fn a_replay_parks_at_an_open_preload_until_the_seal() {
    // No door: never parks.
    let mut open_door = ReplayParking::new(false);
    assert!(
        !open_door.parks(&Ask::Replay, None),
        "no door, the ask answers now"
    );
    // Door standing, no seal: parks, and a second ask replaces the
    // first rather than queueing a second answer.
    let mut parking = ReplayParking::new(true);
    assert!(
        parking.parks(&Ask::Replay, Some(1)),
        "an open preload parks the ask"
    );
    assert!(
        parking.parks(&Ask::Replay, Some(2)),
        "a second ask replaces the first"
    );
    assert!(parking.take_ready().is_empty(), "the seal alone answers");
    parking.seal();
    assert_eq!(
        parking.take_ready(),
        vec![(Ask::Replay, Some(2))],
        "the seal readies one"
    );
    assert!(parking.take_ready().is_empty(), "one answer per parked ask");
    // After the seal, an ask answers immediately: sealed never unsets.
    assert!(
        !parking.parks(&Ask::Replay, None),
        "after the seal nothing parks"
    );
}

/// **The identity and recall asks park on the seal beside the replay**,
/// per `weaver-state-Spec` section 4 as of 2026-09-06 and the contract's
/// parking clause of 2026-09-04: where the door stands and no seal has
/// landed each parks, they answer at the seal in arrival order, the
/// replay's replacement rule reaches the replay alone, and the shape,
/// grants and read asks never park (the read per the contract's eighth ask
/// of 2026-12-03). Perturbation: add the read to the parkable asks and its
/// assertion fails.
///
/// Perturbation: park the replay alone, as the law did before this
/// act, and the identity ask answers before the seal from empty
/// holdings, the first assertion failing. Watched under exactly that
/// removal.
#[test]
fn the_enters_asks_park_on_the_seal_in_arrival_order() {
    let mut parking = ReplayParking::new(true);
    assert!(
        parking.parks(&Ask::Identity, Some(1)),
        "the identity ask parks"
    );
    assert!(
        parking.parks(&Ask::Recall { last_turns: None }, Some(2)),
        "the recall ask parks"
    );
    assert!(parking.parks(&Ask::Replay, Some(3)));
    assert!(
        parking.parks(&Ask::Replay, Some(4)),
        "the replay replaces its own"
    );
    assert!(!parking.parks(&Ask::Shape, None), "a shape ask answers now");
    assert!(
        !parking.parks(&Ask::Grants, None),
        "a grants ask answers now"
    );
    assert!(
        !parking.parks(&Ask::Read { key: "plan".into() }, None),
        "a read ask answers now, parking never"
    );
    assert!(parking.take_ready().is_empty(), "nothing before the seal");
    parking.seal();
    assert_eq!(
        parking.take_ready(),
        vec![
            (Ask::Identity, Some(1)),
            (Ask::Recall { last_turns: None }, Some(2)),
            (Ask::Replay, Some(4))
        ],
        "arrival order, the replay held once"
    );
    let mut doorless = ReplayParking::new(false);
    assert!(
        !doorless.parks(&Ask::Identity, None),
        "no door, the identity answers now"
    );
}

/// **The preload door admits the operator principal and refuses every
/// other peer**, per `weaver-state-Spec` section 4 as ruled 2026-08-26:
/// this member's one credential judgment, the agent's uid among the
/// refused and no longer knowable by number. The dial in this test
/// carries the running uid, which is not the operator's, so the door
/// refuses it. The refusal half is what a suite can exercise, the admit
/// half wanting the operator principal a test does not run as.
///
/// Perturbation: drop the `credentials.uid() == 0` arm from
/// `admit_operator` and this fails, a non-operator peer admitted to a
/// door that exists to keep everything but the operator out.
#[test]
fn the_preload_door_refuses_every_peer_but_the_operator() {
    if nix::unistd::getuid().is_root() {
        // The refusal half is meaningful only unrooted: a root dial is
        // the operator principal and is admitted.
        return;
    }
    let scratch =
        Scratch(std::env::temp_dir().join(format!("weaver-state-preload-{}", std::process::id())));
    let path = scratch.0.to_string_lossy().into_owned();
    let listener = stand_preload_name(&path).expect("the name stands");
    let _dialer = std::os::unix::net::UnixStream::connect(&path).expect("dials");
    // **Wait for the door to be readable before judging it.** The
    // listener is non-blocking and `admit_operator` answers `None`
    // both for a refused peer and for an accept that would block, so
    // a bare call could report a refusal the credential never made.
    // Polling first makes the accept certain and the `None` mean the
    // one thing this test is about.
    use std::os::fd::AsFd;
    let mut fds = [nix::poll::PollFd::new(
        listener.as_fd(),
        nix::poll::PollFlags::POLLIN,
    )];
    let ready = nix::poll::poll(&mut fds, 5_000u16).expect("the door answers poll");
    assert_eq!(ready, 1, "the dial reaches the door");
    assert!(
        admit_operator(&listener).is_none(),
        "a non-operator peer is refused"
    );
}

/// **The door stands only where the party that stands the member names
/// it**, per `weaver-state-Spec` section 4, and this crate's half of that
/// is the second argument: no name, no door. The kind is the caller's
/// fact and reaches here as the name's presence alone, which is what
/// keeps this crate from holding an opinion about the binding.
///
/// **The perturbation is at the vector and not here.** No name reaches
/// this function on a serving load, so the absence is decided in
/// `StoreVector::parse`, and defaulting the preload positional there
/// stands a door nothing should dial. Watched under exactly that change,
/// by `the_vector_is_the_territory_and_the_preload_name`, whose
/// `preload_socket.is_none()` fails on it.
///
/// **This test watches the positive half**, that a named one stands. Its
/// first line takes a `None` through `Option::map` and is a property of
/// that combinator rather than of this crate, `stand_preload_name` taking
/// a `&str` and never an absence. It is disclosed rather than deleted
/// because whether it goes is a decision about the suite.
#[test]
fn no_preload_name_means_no_preload_door() {
    let absent: Option<String> = None;
    assert!(
        absent.as_deref().map(stand_preload_name).is_none(),
        "a serving load names no preload socket and stands no door"
    );
    let scratch =
        Scratch(std::env::temp_dir().join(format!("weaver-state-named-{}", std::process::id())));
    let path = scratch.0.to_string_lossy().into_owned();
    assert!(
        stand_preload_name(&path).is_some(),
        "and a named one stands"
    );
}

/// **An acknowledgement finishes a part only on its ask and its digest
/// both** (the #99 area 1 review, T17): the right digest under another
/// ask's number is a late or misrouted frame, and the part is discarded,
/// no finished name given; the matching pair finishes it. Perturbation:
/// compare the digest alone and the misnumbered acknowledgement finishes
/// the part.
#[cfg(feature = "sqlite")]
#[test]
fn an_acknowledgement_finishes_only_on_its_number_and_digest() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-ack-number-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let finished = |dir: &std::path::Path| {
        std::fs::read_dir(dir)
            .expect("lists")
            .filter_map(|entry| entry.ok())
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .count()
    };
    answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect("answers");
    let digest = custody.pending.as_ref().expect("pending").digest.clone();
    let misnumbered = answer_frame(
        &Ask::Acknowledge {
            ordinal: 2,
            digest: digest.clone(),
        },
        &mut custody,
    );
    assert!(
        misnumbered.is_err(),
        "another ask's number finishes nothing"
    );
    assert_eq!(finished(&scratch.0), 0, "no finished name was given");
    answer_frame(
        &Ask::Snapshot {
            ordinal: 3,
            files: None,
        },
        &mut custody,
    )
    .expect("answers");
    let digest = custody.pending.as_ref().expect("pending").digest.clone();
    answer_frame(&Ask::Acknowledge { ordinal: 3, digest }, &mut custody)
        .expect("its own number and digest finish it");
    assert_eq!(finished(&scratch.0), 1);
}

/// A store whose landings all fail, the rest delegated to the embedded
/// engine, for the watch on a landing that does not land, and whose
/// `stand_schema` answers the third field where it holds one.
#[cfg(feature = "sqlite")]
struct RefusingLand(
    weaver_state::engine::sqlite::Sqlite,
    fn() -> weaver_state::CustodyFault,
    Option<weaver_state::SchemaRefusal>,
);

#[cfg(feature = "sqlite")]
impl weaver_state::Store for RefusingLand {
    fn stand_schema(
        &mut self,
        schema: &weaver_types::SchemaFile,
    ) -> Result<(), weaver_state::SchemaRefusal> {
        match &self.2 {
            Some(refusal) => Err(refusal.clone()),
            None => self.0.stand_schema(schema),
        }
    }
    fn index_election(&mut self, e: &Election) -> Result<(), weaver_state::CustodyFault> {
        self.0.index_election(e)
    }
    fn land(
        &mut self,
        _: &weaver_state::Distillate,
    ) -> Result<Vec<weaver_state::RuleLanding>, weaver_state::CustodyFault> {
        Err((self.1)())
    }
    fn is_table_part(&self, d: &weaver_state::Distillate) -> bool {
        self.0.is_table_part(d)
    }
    fn append_named(&self, d: &weaver_state::Distillate) -> Option<bool> {
        self.0.append_named(d)
    }
    fn prepare(
        &self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Result<weaver_state::PrepareAnswer, weaver_state::CustodyFault> {
        self.0.prepare(name, values)
    }
    fn tables(&self) -> Result<Option<String>, weaver_state::CustodyFault> {
        self.0.tables()
    }
    fn row_queries(&self) -> weaver_state::RowQueries {
        self.0.row_queries()
    }
    fn mark(&self, query: &str) -> Option<&'static str> {
        self.0.mark(query)
    }
    fn query(
        &self,
        name: &str,
        params: &[(String, weaver_types::write_grammar::Strict)],
        deadline: std::time::Instant,
    ) -> Result<weaver_state::QueryAnswer, weaver_state::CustodyFault> {
        self.0.query(name, params, deadline)
    }
    fn retire_and_index(
        &mut self,
        s: &str,
        e: &Election,
    ) -> Result<(), weaver_state::CustodyFault> {
        self.0.retire_and_index(s, e)
    }
    fn replay(
        &self,
        s: &str,
    ) -> Result<Vec<weaver_state::RecalledEvent>, weaver_state::CustodyFault> {
        self.0.replay(s)
    }
    fn held(&self) -> Result<i64, weaver_state::CustodyFault> {
        self.0.held()
    }
    fn shape(&self, s: &str) -> Result<Vec<weaver_state::RunShape>, weaver_state::CustodyFault> {
        self.0.shape(s)
    }
    fn recall(
        &self,
        s: &str,
        last_turns: Option<u64>,
    ) -> Result<Vec<weaver_state::RecalledEvent>, weaver_state::CustodyFault> {
        self.0.recall(s, last_turns)
    }
    fn identity(
        &self,
        s: &str,
    ) -> Result<Vec<weaver_state::RecalledEvent>, weaver_state::CustodyFault> {
        self.0.identity(s)
    }
    fn read(
        &self,
        s: &str,
        k: &str,
    ) -> Result<Option<weaver_state::HeldWrite>, weaver_state::CustodyFault> {
        self.0.read(s, k)
    }
    fn image(&self) -> Result<Vec<u8>, weaver_state::CustodyFault> {
        self.0.image()
    }
    fn judge_image(
        &self,
        image: &[u8],
        s: &str,
    ) -> Result<weaver_state::ImageFacts, weaver_state::CustodyFault> {
        self.0.judge_image(image, s)
    }
    fn adopt(&mut self, image: &[u8], e: &Election) -> Result<(), weaver_state::CustodyFault> {
        self.0.adopt(image, e)
    }
    fn schema(&self) -> Result<String, weaver_state::CustodyFault> {
        self.0.schema()
    }
    fn schema_before_turn(&self) -> Result<String, weaver_state::CustodyFault> {
        self.0.schema_before_turn()
    }
    fn position(
        &self,
    ) -> Result<Option<weaver_state::save_point::Stamp>, weaver_state::CustodyFault> {
        self.0.position()
    }
}

/// **A distillate the schema refuses poisons nothing** (the #99 area 1
/// grade of N2): the schema's refusal is `weaver-state-Spec` section 3's
/// designed outcome, so it notes nothing and the next `snapshot` still
/// answers; only a fault of the store does not. Perturbation: hold every
/// landing error as a store fault and the snapshot answers nothing.
#[cfg(feature = "sqlite")]
#[test]
fn a_landing_the_schema_refuses_poisons_nothing() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-refused-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = RefusingLand(
        weaver_state::engine::sqlite::Sqlite::stand().expect("stands"),
        || weaver_state::CustodyFault::LandingRefused("CHECK constraint failed".into()),
        None,
    );
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let (mut ours, _theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut reader = LineReader::new(&mut ours);
    reader.buffer = concat!(
        r#"{"envelope":{"session":"s-1","run":"r-1","kind":"turn.started","sequence":"1"}}"#,
        "\n"
    )
    .as_bytes()
    .to_vec();
    let mut parking = ReplayParking::new(false);
    drain_harness_lines(&mut reader, &mut custody, &mut parking);
    assert!(
        custody.unlanded.is_none(),
        "the schema's refusal is no fault"
    );
    answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect("the snapshot still answers");
}

/// **A landing that does not land is never silent, and no save point is
/// taken over it** (the operator's ruling of 2026-10-08 on #99, N2): the
/// fault is held on the custody, and the next `snapshot` answers
/// nothing, so the harness misses the leg and no save point publishes
/// holdings that lack what the trace holds. The landing arrives through
/// the drain the harness's lines take. Perturbations: discard the
/// landing's result in the drain again, drop the custody's note, or the
/// snapshot's look at it, and the snapshot answers.
#[cfg(feature = "sqlite")]
#[test]
fn a_landing_that_fails_refuses_every_later_snapshot() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-unlanded-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = RefusingLand(
        weaver_state::engine::sqlite::Sqlite::stand().expect("stands"),
        || weaver_state::CustodyFault::LandingFailed("database or disk is full".into()),
        None,
    );
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect("before any failed landing the snapshot answers");
    // The landing arrives as the harness sends it, through the drain.
    let (mut ours, _theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut reader = LineReader::new(&mut ours);
    reader.buffer = concat!(
        r#"{"envelope":{"session":"s-1","run":"r-1","kind":"turn.started","sequence":"1"}}"#,
        "\n"
    )
    .as_bytes()
    .to_vec();
    let mut parking = ReplayParking::new(false);
    drain_harness_lines(&mut reader, &mut custody, &mut parking);
    assert!(custody.unlanded.is_some(), "the failed landing is held");
    let refused = answer_frame(
        &Ask::Snapshot {
            ordinal: 2,
            files: None,
        },
        &mut custody,
    )
    .expect_err("no snapshot over a failed landing");
    assert!(
        format!("{refused:?}").contains("failed to land"),
        "{refused:?}"
    );
}

/// **A declared table's install is whole or no save point is taken over
/// it** (`weaver-state-Spec` sections 3 and 4): part 1 lands in its own
/// transaction, part 2 is refused at landing by the table's typing, and the
/// member holds that refusal as it holds a failed landing, so the next
/// `snapshot` answers nothing and the room holds no file. An ordinary write
/// the schema refuses still poisons nothing
/// (`a_landing_the_schema_refuses_poisons_nothing`).
///
/// Perturbation: let `land_or_note` pass a refused part as it passes an
/// ordinary refused write, or answer `is_table_part` false, and the
/// snapshot answers over the partial table.
#[cfg(feature = "sqlite")]
#[test]
fn a_part_refused_at_landing_refuses_every_later_snapshot() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-part-refused-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let schema = "[[table]]\nname = \"things\"\nkey = \"name\"\n\n[[table.column]]\nname = \"name\"\ntype = \"text\"\nrequired = true\n\n[[table.column]]\nname = \"count\"\ntype = \"integer\"\nrequired = false\n";
    weaver_state::Store::stand_schema(
        &mut store,
        &weaver_types::parse_schema(schema.as_bytes()).expect("the schema parses"),
    )
    .expect("the schema stands");
    let naming_nothing = weaver_trace::Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let installed = |sequence: u32, key: &str, value: &str| {
        let line = format!(
            concat!(
                r#"{{"session":"s-1","run":"r-1","kind":"state.write","#,
                r#""sequence":"{}","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"1","#,
                r#""payload":{{"key":"{}","value":{}}}}}"#
            ),
            sequence, key, value
        );
        let frame = weaver_trace::distill(&line, &naming_nothing).expect("the floor carries it");
        weaver_state::parse_distillate(&frame).expect("custody parses the frame")
    };
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    land_or_note(
        &mut custody,
        &installed(
            1,
            "things",
            r#"{"parts":2,"rows":[{"name":"a","count":1}]}"#,
        ),
    );
    assert!(custody.unlanded.is_none(), "part 1 landed");
    land_or_note(
        &mut custody,
        &installed(2, "things.2", r#"[{"name":"b","count":"many"}]"#),
    );
    assert!(
        custody
            .unlanded
            .as_deref()
            .is_some_and(|why| why.contains("part was refused")),
        "the refused part is held: {:?}",
        custody.unlanded
    );
    let refused = answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect_err("no snapshot over a table installed in part");
    assert!(
        format!("{refused:?}").contains("part was refused"),
        "{refused:?}"
    );
    assert!(custody.pending.is_none(), "no part is pending");
    let left: Vec<_> = std::fs::read_dir(&scratch.0)
        .expect("lists")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert!(left.is_empty(), "the room holds no file: {left:?}");
}

/// **A snapshot past the save point's bound answers nothing and leaves
/// no part**, per `weaver-state-Spec` section 3 on the operator's ruling
/// of 2026-10-08: with the custody's bound lowered under the file, the
/// `snapshot` ask is an `Err`, which the drain says on standard error and
/// answers with silence, no part is pending and the room holds no file,
/// the part the snapshot before it left cleared too; at the standing
/// bound the same holdings answer. Perturbation: drop the bound check
/// from `Room::write_part_within` and the lowered snapshot answers.
#[cfg(feature = "sqlite")]
#[test]
fn a_snapshot_past_the_bound_answers_nothing_and_leaves_no_part() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-snapshot-bound-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let answered = answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect("at the standing bound the snapshot answers");
    assert!(answered.contains("\"ask\":1"), "{answered}");
    assert!(custody.pending.is_some(), "a part is pending");
    custody.save_point_bound = 16;
    let refused = answer_frame(
        &Ask::Snapshot {
            ordinal: 2,
            files: None,
        },
        &mut custody,
    )
    .expect_err("past the bound the snapshot answers nothing");
    assert!(
        format!("{refused:?}").contains("past the bound of 16"),
        "{refused:?}"
    );
    assert!(custody.pending.is_none(), "no part is pending");
    let left: Vec<_> = std::fs::read_dir(&scratch.0)
        .expect("lists")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert!(left.is_empty(), "the room holds no file: {left:?}");
}

/// **No save point is taken under a laid schema that did not stand**: its
/// stamp would name a laid file whose tables the holdings lack, whatever
/// asks the snapshot after the `restored` ask stopped the run. With the custody
/// holding the schema's refusal, the `snapshot` ask is an `Err` naming it,
/// no part is pending and the room holds no file. Perturbation: drop the
/// refusal's check from the snapshot and it answers.
#[cfg(feature = "sqlite")]
#[test]
fn a_snapshot_under_a_refused_schema_answers_nothing() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-snapshot-refused-schema-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: &"a".repeat(64),
        restored: weaver_state::Restored::Refused("query-refused: wipe".into()),
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: Some("query-refused: wipe".into()),
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let refused = answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect_err("under a refused schema the snapshot answers nothing");
    assert!(
        format!("{refused:?}").contains("the laid schema did not stand (query-refused: wipe)"),
        "{refused:?}"
    );
    assert!(custody.pending.is_none(), "no part is pending");
    let left: Vec<_> = std::fs::read_dir(&scratch.0)
        .expect("lists")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert!(left.is_empty(), "the room holds no file: {left:?}");
}

/// **A save point taken under another search index is refused
/// `schema-mismatch`**, per `weaver-state-Spec` section 3: one table and one
/// row, the index over `title` alone, or over the same columns under another
/// name, where this load's schema indexes `title` and `body` as
/// `docs_search`. Each is refused by the laid file its stamp names, by its
/// stamp's catalog where it names this load's file, and by its image's own
/// catalog where its stamp is written to agree with both. One taken under the
/// same index is judged sound. Perturbation: leave the `docs` indexes' objects
/// out of the catalog's text, and the second and the third are admitted.
#[cfg(feature = "sqlite")]
#[test]
fn a_save_point_under_another_search_index_is_refused() {
    use weaver_state::Store;
    const EXAMPLE: &str =
        include_str!("../../weaver-types/tests/fixtures/schema-search-example.toml");
    let schema_file = "a".repeat(64);
    let stood = |schema: &str| {
        let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
        store
            .stand_schema(&weaver_types::parse_schema(schema.as_bytes()).expect("parses"))
            .expect("the schema stands");
        store
            .land(&weaver_state::Distillate {
                session: "s-1".into(),
                run: "r-1".into(),
                turn: None,
                kind: "state.write".into(),
                sequence: 1,
                pairs: vec![
                    ("key".into(), r#""docs""#.into()),
                    (
                        "value".into(),
                        r#"[{"id":1,"title":"os.path","body":"Join path components."}]"#.into(),
                    ),
                ],
                carried: Vec::new(),
                elided: Vec::new(),
                past_carrying: false,
            })
            .expect("the row lands");
        store
    };
    let standing = stood(EXAMPLE);
    let catalog = standing.schema().expect("reads");
    let judged = |taken: &dyn Store, schema: &str, file: &str| {
        let position = taken.position().expect("reads").expect("a landing");
        let image = taken.image().expect("serializes");
        let save_point = SavePoint::take(position, schema, file, None, image);
        judge_save_point(&standing, "s-1", &schema_file, &save_point).map(|_| ())
    };
    let title_alone = EXAMPLE
        .replace(r#"columns = ["title", "body"]"#, r#"columns = ["title"]"#)
        .replace("snippet(docs_search, 1,", "snippet(docs_search, 0,");
    let renamed = EXAMPLE.replace("docs_search", "docs_index");
    for (what, schema) in [("title alone", &title_alone), ("another name", &renamed)] {
        assert_ne!(schema, EXAMPLE, "{what}");
        let taken = stood(schema);
        let own = taken.schema().expect("reads");
        assert_eq!(
            judged(&taken, &own, &"b".repeat(64)),
            Err("schema-mismatch"),
            "{what}: as taken, under its own file"
        );
        assert_eq!(
            judged(&taken, &own, &schema_file),
            Err("schema-mismatch"),
            "{what}: its stamp's catalog"
        );
        assert_eq!(
            judged(&taken, &catalog, &schema_file),
            Err("schema-mismatch"),
            "{what}: its image's own catalog"
        );
    }
    assert_eq!(judged(&stood(EXAMPLE), &catalog, &schema_file), Ok(()));
}

/// **A save point whose image holds an altered index entry is refused**
/// (`weaver-state-Spec` section 3), its stamp true and its catalog the
/// standing one, with the word every image the engine's check refuses
/// answers. The same image unaltered is judged and passes. Perturbation:
/// judge by `quick_check`, which counts the entries alone, and it passes.
#[cfg(feature = "sqlite")]
#[test]
fn a_save_point_whose_index_disagrees_is_refused() {
    use weaver_state::Store;
    let schema_file = "a".repeat(64);
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    store
        .land(&weaver_state::Distillate {
            session: "s-1".into(),
            run: "r-1".into(),
            turn: None,
            kind: "state.write".into(),
            sequence: 1,
            pairs: vec![("key".into(), r#""docs""#.into())],
            carried: Vec::new(),
            elided: Vec::new(),
            past_carrying: false,
        })
        .expect("lands");
    let image = store.image().expect("serializes");
    let mut altered = rusqlite::Connection::open_in_memory().expect("opens");
    altered
        .deserialize_read_exact(rusqlite::MAIN_DB, &image[..], image.len(), false)
        .expect("deserializes");
    altered
        .execute_batch(
            "PRAGMA writable_schema = ON;
             INSERT INTO sqlite_master (type, name, tbl_name, rootpage, sql)
                 SELECT 'table', 'entries', 'entries', rootpage,
                     'CREATE TABLE entries (a, b, r, PRIMARY KEY (a, b, r)) WITHOUT ROWID'
                 FROM sqlite_master WHERE name = 'event_kind_sequence';
             PRAGMA writable_schema = RESET;
             UPDATE entries SET a = 'state.wrote';
             PRAGMA writable_schema = ON;
             DELETE FROM sqlite_master WHERE name = 'entries';
             PRAGMA writable_schema = RESET;",
        )
        .expect("the index's one entry is altered");
    let altered = altered
        .serialize(rusqlite::MAIN_DB)
        .expect("serializes")
        .to_vec();
    let judged = |image: Vec<u8>| {
        let position = store.position().expect("reads").expect("a landing");
        let catalog = store.schema().expect("reads");
        let save_point = SavePoint::take(position, &catalog, &schema_file, None, image);
        judge_save_point(&store, "s-1", &schema_file, &save_point).map(|_| ())
    };
    assert_eq!(judged(altered), Err("image refused by the engine"));
    assert_eq!(judged(image), Ok(()));
}

/// **A snapshot over a stamp the readers would refuse answers nothing
/// and leaves no part** (#99, K7): holdings whose last landing names a
/// run of 129 bytes stamp a save point no reader admits, so the
/// `snapshot` ask is an `Err`, answered with silence, no part is pending
/// and the room holds no file. Perturbation: drop the `stamp_bounds`
/// call from `Room::write_part_within` and the snapshot answers.
#[cfg(feature = "sqlite")]
#[test]
fn a_snapshot_over_a_run_past_the_bound_answers_nothing() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-snapshot-run-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    store
        .land(&weaver_state::Distillate {
            carried: Vec::new(),
            elided: Vec::new(),
            past_carrying: false,
            session: "s-1".into(),
            run: "r".repeat(129),
            turn: None,
            kind: "load".into(),
            sequence: 0,
            pairs: vec![],
        })
        .expect("lands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let refused = answer_frame(
        &Ask::Snapshot {
            ordinal: 1,
            files: None,
        },
        &mut custody,
    )
    .expect_err("a run past 128 bytes answers nothing");
    assert!(
        format!("{refused:?}").contains("128 printable"),
        "{refused:?}"
    );
    assert!(custody.pending.is_none(), "no part is pending");
    let left: Vec<_> = std::fs::read_dir(&scratch.0)
        .expect("lists")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert!(left.is_empty(), "the room holds no file: {left:?}");
}

/// The operator's 2026-09-22 ruling admits trace only as test scaffolding.
/// Read Cargo's dependency kinds, including aliases and target-qualified
/// declarations, so no normal or build edge can silently reintroduce it.
/// Perturbation: move the trace dependency back to production.
#[test]
fn trace_is_a_dev_dependency_only() {
    let metadata = std::process::Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--locked",
            "--offline",
        ])
        .output()
        .expect("cargo metadata runs");
    assert!(
        metadata.status.success(),
        "metadata failed: {}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&metadata.stdout).unwrap();
    let package = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|package| package["name"] == "weaver-state")
        .expect("state is in the manifest's workspace");
    let trace: Vec<_> = package["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|dependency| dependency["name"] == "weaver-trace")
        .collect();
    assert!(
        !trace.is_empty(),
        "the test scaffolding must remain declared"
    );
    assert!(
        trace.iter().all(|dependency| dependency["kind"] == "dev"),
        "trace must be test-only across every declaration: {trace:?}"
    );
}

/// The contract's election round trip, section 8: the opener as the
/// tee renders it parses to the same election on this end, so a
/// restarted member rebuilds the identical index set.
#[test]
fn the_opener_round_trips_across_the_seam() {
    let sent = weaver_trace::Election {
        all_kinds: false,
        keys: vec![weaver_trace::ElectedKind {
            kind: "turn.closed".into(),
            paths: vec!["close".into(), "request.sampling".into()],
        }],
        carried: Vec::new(),
    };
    let opener = weaver_trace::opener("s-1", &sent, None);
    let received = parse_election(opener.trim_end()).expect("the opener parses");
    assert!(!received.all_kinds);
    assert_eq!(
        received.keys,
        vec![(
            "turn.closed".to_string(),
            vec!["close".to_string(), "request.sampling".to_string()]
        )]
    );
}

// Shared by the parser and both real-door watches. Valid entries surround
// invalid entries so silently filtering a partial election cannot pass.
pub(super) fn malformed_openers() -> Vec<String> {
    use serde_json::{Value, json};
    let wrap = |election| json!({"session":"target", "election":election}).to_string();
    let mut cases = vec![
        "not json".into(),
        "null".into(),
        "[]".into(),
        json!({"session":"target"}).to_string(),
    ];
    for election in [
        Value::Null,
        json!([]),
        json!(false),
        json!({}),
        json!({"keys":[]}),
        json!({"all_kinds":false}),
    ] {
        cases.push(wrap(election));
    }
    for bad in [Value::Null, json!("false"), json!(0), json!([]), json!({})] {
        cases.push(wrap(json!({"all_kinds":bad,"keys":[]})));
    }
    for bad in [Value::Null, json!(false), json!(0), json!(""), json!({})] {
        cases.push(wrap(json!({"all_kinds":false,"keys":bad})));
    }
    let good = json!({"kind":"load", "paths":["new.index"]});
    let mut bad_entries = vec![
        Value::Null,
        json!([]),
        json!(false),
        json!("kind"),
        json!({}),
        json!({"kind":"load"}),
        json!({"paths":[]}),
    ];
    for bad in [Value::Null, json!(false), json!(0), json!([]), json!({})] {
        bad_entries.push(json!({"kind":bad,"paths":[]}));
    }
    for bad in [Value::Null, json!(false), json!(0), json!(""), json!({})] {
        bad_entries.push(json!({"kind":"load","paths":bad}));
    }
    for bad in [Value::Null, json!(false), json!(0), json!([]), json!({})] {
        bad_entries.push(json!({"kind":"load","paths":["before",bad,"after"]}));
    }
    for bad in bad_entries {
        cases.push(wrap(json!({"all_kinds":false,"keys":[good,bad,good]})));
    }
    cases
}

#[test]
fn a_malformed_election_refuses_whole() {
    for opener in malformed_openers() {
        assert!(parse_election(&opener).is_none(), "accepted {opener}");
    }
}

#[test]
fn explicit_empty_keys_and_paths_remain_elections() {
    for all_kinds in [false, true] {
        for keys in [vec![], vec![("load".to_string(), vec![])]] {
            let wire_keys: Vec<_> = keys
                .iter()
                .map(|(kind, paths)| serde_json::json!({"kind":kind,"paths":paths}))
                .collect();
            let opener = serde_json::json!({"election":{
                "all_kinds":all_kinds,"keys":wire_keys,"future":null}})
            .to_string();
            assert_eq!(parse_election(&opener), Some(Election { all_kinds, keys }));
        }
    }
}

/// A distillate as the tee renders it parses whole on this end: the
/// envelope's five attributable, the elected pair carried verbatim.
#[test]
fn a_distillate_crosses_from_tee_to_row() {
    let line = concat!(
        r#"{"session":"alpha-1","run":"r-1","turn":"t-1","kind":"turn.closed","#,
        r#""sequence":"7","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"2","#,
        r#""payload":{"close":"clean"}}"#
    );
    let election = weaver_trace::Election {
        all_kinds: true,
        keys: vec![weaver_trace::ElectedKind {
            kind: "turn.closed".into(),
            paths: vec!["close".into()],
        }],
        carried: Vec::new(),
    };
    let frame = weaver_trace::distill(line, &election).expect("distills");
    let distillate = parse_distillate(frame.trim_end()).expect("parses");
    assert_eq!(distillate.session, "alpha-1");
    assert_eq!(distillate.run, "r-1");
    assert_eq!(distillate.turn.as_deref(), Some("t-1"));
    assert_eq!(distillate.kind, "turn.closed");
    assert_eq!(distillate.sequence, 7);
    assert_eq!(
        distillate.pairs,
        vec![("close".to_string(), "\"clean\"".to_string())]
    );
}

/// **A loop's write crosses the tee, lands, and reads back byte for byte**,
/// per `weaver-coordinator-state-contract` section 2's eighth ask: a
/// `state.write` line distilled under an election that names no kind (the
/// tee's floor), parsed and landed as any distillate, is answered by the
/// member's `read` with its value spliced as the loop spelled it, an
/// object's members in the order sent and a large negative integer exact,
/// and the newer of two writes under the key wins. A key the session holds
/// no write under answers `found: false`, and another session's member does
/// not see the write.
///
/// Perturbation: render the answer's value through `serde_json::Value` and
/// the members come out sorted.
#[cfg(feature = "sqlite")]
#[test]
fn a_written_value_reads_back_through_the_member_byte_for_byte() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-read-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let naming_nothing = weaver_trace::Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let written = |sequence: u32, value: &str| {
        let line = format!(
            concat!(
                r#"{{"session":"s-1","run":"r-1","turn":"t-1","kind":"state.write","#,
                r#""sequence":"{}","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"1","#,
                r#""payload":{{"key":"plan","value":{}}}}}"#
            ),
            sequence, value
        );
        let frame = weaver_trace::distill(&line, &naming_nothing).expect("the floor carries it");
        weaver_state::parse_distillate(&frame).expect("custody parses the frame")
    };
    let newer = r#"{"zeta":-9223372036854775808,"alpha":["\u0001",null]}"#;
    store.land(&written(1, "1")).expect("lands");
    store.land(&written(2, newer)).expect("lands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let read = |custody: &mut Custody<'_>, key: &str| {
        answer_frame(&Ask::Read { key: key.into() }, custody).expect("answers")
    };
    assert_eq!(
        read(&mut custody, "plan"),
        format!(
            "{{\"answer\":{{\"read\":{{\"found\":true,\"value\":{newer},\"written\":{{\"run\":\"r-1\",\"sequence\":2,\"landed\":2}}}}}}}}\n"
        ),
        "the value as it crossed, and the write the answer chose"
    );
    assert_eq!(
        read(&mut custody, "absent"),
        "{\"answer\":{\"read\":{\"found\":false}}}\n"
    );
    custody.session = "s-2";
    assert_eq!(
        read(&mut custody, "plan"),
        "{\"answer\":{\"read\":{\"found\":false}}}\n",
        "another session's member does not see the write"
    );
}

/// **A store that fails while the laid schema stands is the store's fault,
/// not the schema's**: `stand_laid_schema` answers it as a fault, on which
/// the member exits as it does for every store fault at open, and never as a
/// `restored` refusal blaming the schema; a table the engine refuses is still
/// a refusal. Perturbation: answer the store's fault as a refusal and the
/// first assertion fails.
#[cfg(feature = "sqlite")]
#[test]
fn a_store_that_fails_under_the_laid_schema_is_no_refusal() {
    use sha2::Digest;
    let bytes = "[[table]]\nname = \"t\"\nkey = \"k\"\n\n[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n";
    let sha256: String = sha2::Sha256::digest(bytes.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let laid = LaidSchema {
        sha256,
        bytes: bytes.to_string(),
    };
    let stood = |refusal| {
        let mut store = RefusingLand(
            weaver_state::engine::sqlite::Sqlite::stand().expect("stands"),
            || weaver_state::CustodyFault::LandingFailed("unused".into()),
            refusal,
        );
        stand_laid_schema(&mut store, &laid)
    };
    assert_eq!(
        stood(Some(weaver_state::SchemaRefusal::Store {
            fault: "disk I/O error".into()
        })),
        Err(LaidFault::Store("disk I/O error".into()))
    );
    assert_eq!(
        stood(Some(weaver_state::SchemaRefusal::Table {
            name: "t".into(),
            fault: "refused".into()
        })),
        Err(LaidFault::Refused("schema-refused: t".into()))
    );
    assert_eq!(stood(None), Ok(()));
}

/// **An append's outcome is held for its ask and read once** (`weaver-state-Spec`
/// section 4): the ask naming its run and sequence answers `landed`, a second
/// ask answers `no-record`, an unknown append answers `unknown-append`, a row
/// the table refuses `landing-refused`, and a newer `state.append` replaces an
/// outcome left unread. The `tables` ask answers the nine's rows in its frame.
#[cfg(feature = "sqlite")]
#[test]
fn an_appends_outcome_is_held_for_its_ask_and_read_once() {
    use weaver_state::Store;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-append-outcome-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let schema = weaver_types::parse_schema(
        concat!(
            include_str!("../../weaver-types/tests/fixtures/schema-nine-tables.toml"),
            "\n[[table]]\nname = \"ledger\"\nkey = \"id\"\n",
            "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
            "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
            "[[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = true\n",
            "[[append]]\nname = \"note_it\"\ntable = \"ledger\"\n",
            "binding = [{ column = \"origin\", input = \"origin\" }, { column = \"body\", input = \"received\" }]\n",
        )
        .as_bytes(),
    )
    .expect("parses");
    store.stand_schema(&schema).expect("stands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let append = |sequence: i64, name: &str, values: &str| weaver_state::Distillate {
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
        session: "s-1".into(),
        run: "r-1".into(),
        turn: Some("t-1".into()),
        kind: "state.append".into(),
        sequence,
        pairs: vec![
            ("table".into(), "\"ledger\"".into()),
            ("append".into(), format!("\"{name}\"")),
            ("values".into(), values.into()),
            ("origin".into(), "\"model\"".into()),
        ],
    };
    let ask = |custody: &mut Custody<'_>, sequence: u64| {
        one_line_of(
            answer_frame(
                &Ask::Append {
                    run: "r-1".into(),
                    sequence,
                },
                custody,
            )
            .expect("answers"),
        )
    };
    let row = r#"{"origin":"model","body":"b"}"#;
    land_or_note(&mut custody, &append(1, "note_it", row));
    assert_eq!(
        ask(&mut custody, 2),
        r#"{"answer":{"append":{"refused":"no-record"}}}"#
    );
    assert_eq!(ask(&mut custody, 1), r#"{"answer":{"append":"landed"}}"#);
    assert_eq!(
        ask(&mut custody, 1),
        r#"{"answer":{"append":{"refused":"no-record"}}}"#
    );
    land_or_note(&mut custody, &append(2, "unknown", row));
    assert_eq!(
        ask(&mut custody, 2),
        r#"{"answer":{"append":{"refused":"unknown-append"}}}"#
    );
    land_or_note(&mut custody, &append(3, "note_it", r#"{"origin":"model"}"#));
    land_or_note(&mut custody, &append(4, "note_it", row));
    assert_eq!(
        ask(&mut custody, 3),
        r#"{"answer":{"append":{"refused":"no-record"}}}"#,
        "a newer append replaced the unread outcome"
    );
    assert_eq!(ask(&mut custody, 4), r#"{"answer":{"append":"landed"}}"#);
    land_or_note(&mut custody, &append(5, "note_it", r#"{"origin":"model"}"#));
    assert_eq!(
        ask(&mut custody, 5),
        r#"{"answer":{"append":{"refused":"landing-refused"}}}"#
    );
    assert!(
        custody.unlanded.is_none(),
        "a refused append poisons no save point"
    );
    let tables = one_line_of(answer_frame(&Ask::Tables, &mut custody).expect("answers"));
    assert!(
        tables.starts_with(r#"{"answer":{"tables":{"vocabulary":[],"#)
            && tables.ends_with(r#""routes":[]}}}"#),
        "{tables}"
    );
}

/// **The queries held as rows are answered beside `restored`, and no save
/// point is taken over a row that does not prove** (`weaver-state-Spec`
/// sections 3 and 4): a good row is named with its digest, a bad one by name
/// alone, as the rows stand at the ask, and a schema without the table
/// answers as it did. Perturbations: leave the refused name out of the
/// answer; take the save point whatever the rows are.
#[cfg(feature = "sqlite")]
#[test]
fn the_restored_answer_names_the_queries_and_no_bad_row_is_saved() {
    use weaver_state::Store;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-row-queries-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let nine = include_str!("../../weaver-types/tests/fixtures/schema-nine-tables.toml");
    let queries = include_str!("../../weaver-types/tests/fixtures/schema-queries.toml");
    let answers = |source: &str, sql: Option<&str>, frame: Option<&str>| {
        let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
        let schema = weaver_types::parse_schema(source.as_bytes()).expect("parses");
        store.stand_schema(&schema).expect("stands");
        let write = |key: &str, value: String| weaver_state::Distillate {
            carried: Vec::new(),
            elided: Vec::new(),
            past_carrying: false,
            session: "s-1".into(),
            run: "r-1".into(),
            turn: None,
            kind: "state.write".into(),
            sequence: 1,
            pairs: vec![
                ("key".into(), format!("\"{key}\"")),
                ("value".into(), value),
            ],
        };
        store.land(&write("routes", "[]".into())).expect("lands");
        if let Some(sql) = sql {
            let row = serde_json::json!([{
                "name": "one", "purpose": "p", "words": [], "statement": "SELECT",
                "parameters": [], "most_rows": 1, "sql": sql, "translate_returns": false,
                "frame": frame, "approved_by": "pe-1", "approved_at": "2026-12-28T00:00:00Z",
            }]);
            let mut landing = write("queries", row.to_string());
            landing.sequence = 2;
            store.land(&landing).expect("lands");
        }
        let mut custody = Custody {
            store: &mut store,
            room: &room,
            session: "s-1",
            schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
            restored: weaver_state::Restored::Empty,
            pending: None,
            save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
            unlanded: None,
            schema_refused: None,
            append: None,
            filter: weaver_state::RuleHolding::default(),
            keeping: None,
            landed: None,
            landing: 0,
        };
        let restored = one_line_of(answer_frame(&Ask::Restored, &mut custody).expect("answers"));
        let saved = answer_frame(
            &Ask::Snapshot {
                ordinal: 1,
                files: None,
            },
            &mut custody,
        );
        (restored, saved.map(drop).map_err(|e| format!("{e:?}")))
    };
    let ten = format!("{nine}\n{queries}");
    let (restored, saved) = answers(nine, None, None);
    assert_eq!(restored, r#"{"answer":{"restored":{}}}"#);
    assert_eq!(saved, Ok(()));
    let (restored, saved) = answers(&ten, None, None);
    assert_eq!(restored, r#"{"answer":{"restored":{"queries":[]}}}"#);
    assert_eq!(saved, Ok(()));
    let (restored, saved) = answers(&ten, Some("SELECT 1"), None);
    assert_eq!(
        restored,
        concat!(
            r#"{"answer":{"restored":{"queries":[{"name":"one","sha256":"#,
            r#""e004ebd5b5532a4b85984a62f8ad48a81aa3460c1ca07701f386135d72cdecf5"}]}}}"#
        )
    );
    assert_eq!(saved, Ok(()));
    let (framed, _) = answers(&ten, Some("SELECT 1"), Some("SELECT 1"));
    let digest = "e004ebd5b5532a4b85984a62f8ad48a81aa3460c1ca07701f386135d72cdecf5";
    let framed: serde_json::Value = serde_json::from_str(&framed).expect("json");
    assert_eq!(
        framed["answer"]["restored"]["queries"],
        serde_json::json!([{"name": "one", "sha256": digest, "frame_sha256": digest}]),
        "the frame's digest beside the text's"
    );
    let (restored, saved) = answers(&ten, Some("DELETE FROM routes"), None);
    assert_eq!(
        restored,
        r#"{"answer":{"restored":{"queries":{"refused":"one"}}}}"#
    );
    let refused = saved.expect_err("no save point over a bad row");
    assert!(refused.contains("one"), "{refused}");
}

/// **An answer frame is one line**: it ends in its line feed and holds no
/// other, since the harness reads the seam by lines and a frame without its
/// line feed is never read (`weaver-coordinator-state-contract` section 2). The
/// frame's text before the line feed is answered for the assertions.
/// Perturbation: end the `append`, `tables` or `query` arm without its line
/// feed and the test using it fails here.
#[cfg(feature = "sqlite")]
fn one_line_of(frame: String) -> String {
    let line = frame
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("the frame ends in its line feed: {frame:?}"));
    assert!(!line.contains('\n'), "one line: {frame:?}");
    line.to_string()
}

/// **A `query` answer carries its mark beside the value**, per
/// `weaver-state-Spec` section 4: no `origin` while no row of the table
/// taking appends has landed, the least trusted origin once one has, none on
/// a refusal, and `external` for a query that reads `part`. Perturbation:
/// drop the origin from the frame.
#[cfg(feature = "sqlite")]
#[test]
fn a_query_answer_carries_its_mark_beside_the_value() {
    use weaver_state::Store;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-query-mark-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let schema = weaver_types::parse_schema(
        concat!(
            "[[table]]\nname = \"ledger\"\nkey = \"id\"\n",
            "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
            "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
            "[[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = true\n",
            "[[append]]\nname = \"note_it\"\ntable = \"ledger\"\n",
            "binding = [{ column = \"origin\", input = \"origin\" }, { column = \"body\", input = \"received\" }]\n",
            "[[query]]\nname = \"notes\"\nsql = \"SELECT origin, body FROM ledger ORDER BY id\"\n",
            "[[query]]\nname = \"spoken\"\nsql = \"SELECT count(*) FROM part\"\n",
        )
        .as_bytes(),
    )
    .expect("parses");
    store.stand_schema(&schema).expect("stands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let ask = |custody: &mut Custody<'_>, name: &str| {
        one_line_of(
            answer_frame(
                &Ask::Query {
                    name: name.into(),
                    params: Vec::new(),
                },
                custody,
            )
            .expect("answers"),
        )
    };
    assert_eq!(
        ask(&mut custody, "notes"),
        r#"{"answer":{"query":{"columns":["origin","body"],"rows":[],"more":false}}}"#
    );
    assert_eq!(
        ask(&mut custody, "spoken"),
        r#"{"answer":{"query":{"columns":["count(*)"],"rows":[[0]],"more":false},"origin":"external"}}"#
    );
    assert_eq!(
        ask(&mut custody, "nothing"),
        r#"{"answer":{"query":{"refused":"unknown-query"}}}"#
    );
    land_or_note(
        &mut custody,
        &weaver_state::Distillate {
            carried: Vec::new(),
            elided: Vec::new(),
            past_carrying: false,
            session: "s-1".into(),
            run: "r-1".into(),
            turn: Some("t-1".into()),
            kind: "state.append".into(),
            sequence: 1,
            pairs: vec![
                ("table".into(), "\"ledger\"".into()),
                ("append".into(), "\"note_it\"".into()),
                ("values".into(), r#"{"origin":"model","body":"b"}"#.into()),
                ("origin".into(), "\"model\"".into()),
            ],
        },
    );
    assert_eq!(
        ask(&mut custody, "notes"),
        r#"{"answer":{"query":{"columns":["origin","body"],"rows":[["model","b"]],"more":false},"origin":"model"}}"#
    );
}

/// **An engine error answers `engine` on the seam, and the seam answers on**
/// (`weaver-state-Spec` section 4, the planning seat's ruling of 2026-12-17,
/// found in review): the member answers the refusal as one line, and the
/// `read` ask after it is answered. **A full answer is a 65,322-octet line**:
/// a value at `QUERY_ANSWER_BOUND`, the longest mark (`external`, a query
/// reading `part`) and the line feed, inside the seam's answer bound.
/// Perturbation: answer the engine's error as the store's fault and the
/// first frame is silence.
#[cfg(feature = "sqlite")]
#[test]
fn an_engine_refusal_answers_on_the_seam_and_a_full_answer_is_one_line() {
    use weaver_state::Store;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-query-engine-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let schema = weaver_types::parse_schema(
        concat!(
            "[[table]]\nname = \"notes\"\nkey = \"id\"\n",
            "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
            "[[query]]\nname = \"parsed\"\nsql = \"SELECT json(:t) AS v\"\n",
            "parameters = [{ name = \"t\", type = \"text\" }]\n",
            "[[query]]\nname = \"full\"\n",
            "sql = \"SELECT replace(hex(zeroblob(:n)), '00', 'c') AS x ",
            "WHERE (SELECT count(*) FROM part) >= 0\"\n",
            "parameters = [{ name = \"n\", type = \"integer\" }]\n",
        )
        .as_bytes(),
    )
    .expect("parses");
    store.stand_schema(&schema).expect("stands");
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let query = |custody: &mut Custody<'_>, name: &str, params| {
        answer_frame(
            &Ask::Query {
                name: name.into(),
                params,
            },
            custody,
        )
        .expect("answers")
    };
    let text = |value: &str| {
        vec![(
            "t".to_string(),
            weaver_types::write_grammar::Strict::Str(value.into()),
        )]
    };
    assert_eq!(
        query(&mut custody, "parsed", text("{")),
        "{\"answer\":{\"query\":{\"refused\":\"engine\"}}}\n"
    );
    let read = answer_frame(&Ask::Read { key: "plan".into() }, &mut custody).expect("answers");
    assert!(read.starts_with(r#"{"answer":{"read":"#), "{read}");
    let (head, tail) = (r#"{"columns":["x"],"rows":[[""#, r#""]],"more":false}"#);
    let n = weaver_state::QUERY_ANSWER_BOUND - head.len() - tail.len();
    let full = query(
        &mut custody,
        "full",
        vec![(
            "n".to_string(),
            weaver_types::write_grammar::Strict::Int(n as u64),
        )],
    );
    assert_eq!(
        full.len(),
        65_322,
        "a full member frame, its line feed included"
    );
    assert!(
        full.starts_with(r#"{"answer":{"query":{"columns":["x"]"#)
            && full.ends_with("\"more\":false},\"origin\":\"external\"}}\n"),
        "{}",
        &full[full.len() - 60..]
    );
}

/// A store under one rule `seen`, copying a `tool.call.completed`'s member `v` into an
/// integer column.
#[cfg(feature = "sqlite")]
fn one_rule_store() -> weaver_state::engine::sqlite::Sqlite {
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    let schema = weaver_types::parse_schema(
        concat!(
            "[[table]]\nname = \"seen\"\nkey = \"id\"\n",
            "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
            "[[table.column]]\nname = \"event_run\"\ntype = \"text\"\nrequired = true\n",
            "[[table.column]]\nname = \"event_sequence\"\ntype = \"text\"\nrequired = true\n",
            "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
            "[[table.column]]\nname = \"v\"\ntype = \"integer\"\nrequired = true\n",
            "[[rule]]\nname = \"seen\"\nkind = \"tool.call.completed\"\ntable = \"seen\"\n",
            "copy = [{ column = \"v\", path = \"v\" }]\n",
        )
        .as_bytes(),
    )
    .expect("parses");
    weaver_state::Store::stand_schema(&mut store, &schema).expect("stands");
    store
}

/// A distillate's frame as the tee sends it, `v` carried for the rule.
#[cfg(feature = "sqlite")]
fn tool_frame(sequence: u64, v: &str) -> String {
    format!(
        concat!(
            r#"{{"envelope":{{"session":"s-1","run":"r-1","kind":"tool.call.completed","sequence":"{}"}},"#,
            r#""pairs":{{}},"carried":{{"v":{}}}}}"#,
            "\n"
        ),
        sequence, v
    )
}

/// **A `filtered` ask is answered against the lines carried before it on the
/// stream and none after it** (`state-management-spec-16` TF-RECORD), one line
/// each, through the member's own drain: an ask between two distillates names
/// the first line's outcome alone, a refusal poisons no save point, the same
/// acknowledgement repeats what is held, and the one after drops it.
///
/// Perturbations: answer the asks before the lines are landed, and the first
/// answer holds nothing; drop an outcome as it is answered; end the arm
/// without its line feed.
#[cfg(feature = "sqlite")]
#[test]
fn a_filtered_ask_is_answered_against_the_lines_before_it() {
    use std::io::Read;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-filtered-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = one_rule_store();
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let ask = |ordinal: u64, acknowledged: u64| {
        format!(
            "{{\"ask\":\"filtered\",\"run\":\"r-1\",\"ordinal\":{ordinal},\"acknowledged\":{acknowledged}}}\n"
        )
    };
    let (mut ours, mut theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut reader = LineReader::new(&mut ours);
    reader.buffer = [
        ask(1, 0),
        tool_frame(4, "7"),
        ask(2, 0),
        tool_frame(6, "\"seven\""),
        ask(3, 0),
        ask(4, 1),
    ]
    .concat()
    .into_bytes();
    // A door that stands unsealed parks a replay, and never this ask.
    let mut parking = ReplayParking::new(true);
    assert!(drain_harness_lines(&mut reader, &mut custody, &mut parking).is_none());
    assert!(parking.parked.is_empty());
    assert!(custody.unlanded.is_none(), "a refused row is no fault");
    drop(reader);
    drop(ours);
    let mut answers = String::new();
    theirs.read_to_string(&mut answers).expect("reads");
    let first = r#"{"n":1,"sequence":4,"rule":"seen","row":1}"#;
    let second = r#"{"n":2,"sequence":6,"rule":"seen","refused":"type-mismatch"}"#;
    let expected = [
        r#"{"answer":{"filtered":{"ordinal":1,"outcomes":[]}}}"#.to_string(),
        format!(r#"{{"answer":{{"filtered":{{"ordinal":2,"through":4,"outcomes":[{first}]}}}}}}"#),
        format!(
            r#"{{"answer":{{"filtered":{{"ordinal":3,"through":6,"outcomes":[{first},{second}]}}}}}}"#
        ),
        format!(r#"{{"answer":{{"filtered":{{"ordinal":4,"through":6,"outcomes":[{second}]}}}}}}"#),
    ];
    assert_eq!(answers.lines().collect::<Vec<_>>(), expected);
    assert!(answers.ends_with('\n'));
}

/// **A landing that failed or was refused records no outcome and does not move
/// `through`** (`state-management-spec-16` TF-RECORD): the line before it stays
/// the highest the member says it landed.
///
/// Perturbation: record the line whatever its landing did, and `through` is 5.
#[cfg(feature = "sqlite")]
#[test]
fn through_does_not_move_past_a_line_not_landed() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-state-through-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let faults: [fn() -> weaver_state::CustodyFault; 2] = [
        || weaver_state::CustodyFault::LandingFailed("database or disk is full".into()),
        || weaver_state::CustodyFault::LandingRefused("CHECK constraint failed".into()),
    ];
    for fault in faults {
        let mut filter = weaver_state::RuleHolding::default();
        filter.landed("r-1", 4, Vec::new());
        let mut store = RefusingLand(one_rule_store(), fault, None);
        let mut custody = Custody {
            store: &mut store,
            room: &room,
            session: "s-1",
            schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
            restored: weaver_state::Restored::Empty,
            pending: None,
            save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
            unlanded: None,
            schema_refused: None,
            append: None,
            filter,
            keeping: None,
            landed: None,
            landing: 0,
        };
        let line = weaver_state::parse_distillate(&tool_frame(5, "7")).expect("parses");
        land_or_note(&mut custody, &line);
        assert_eq!(
            custody.filter.answer("r-1", 1, 0),
            r#"{"answer":{"filtered":{"ordinal":1,"through":4,"outcomes":[]}}}"#
        );
    }
}

/// **Many whole frames waiting are never one frame past the bound.** A peer
/// that writes faster than the member lands has twice the bound waiting: the
/// frames are taken read by read, and none is lost. A frame at the bound is
/// taken, and one byte more ends the channel. Perturbation: read on past the
/// end of a frame, and the burst ends the channel.
#[test]
fn a_burst_of_whole_frames_is_taken_and_one_frame_past_the_bound_ends_the_channel() {
    use std::io::Write as _;

    let bound = LineReader::FRAME_BOUND;
    let run = |frame: Vec<u8>, count: usize| {
        let (mut peer, mut ours) = std::os::unix::net::UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let writer =
            std::thread::spawn(move || (0..count).try_for_each(|_| peer.write_all(&frame)).is_ok());
        let (mut buffer, mut taken, mut most) = (Vec::new(), 0, 0);
        while fill_buffer(&mut ours, &mut buffer) {
            most = most.max(buffer.len());
            while take_frame(&mut buffer).is_some() {
                taken += 1;
            }
            std::thread::yield_now();
        }
        drop(ours);
        (taken, writer.join().unwrap(), most)
    };
    let frame = |length: usize| [&vec![b'y'; length][..], b"\n"].concat();
    let (taken, written, most) = run(frame(99_999), 2 * bound / 100_000);
    assert_eq!((taken, written), (2 * bound / 100_000, true));
    assert!(most <= 100_000 + 65_536, "the buffer held {most} bytes");
    assert_eq!(run(frame(bound), 1).0, 1, "a frame at the bound");
    assert_eq!(run(frame(bound + 1), 1).0, 0, "one byte past it");
}

#[cfg(feature = "sqlite")]
#[path = "tests/changes.rs"]
mod changes;

/// **A bounded recall that is too large still answers**, per
/// `weaver-coordinator-state-contract` section 3: of four turns of 300,000
/// bytes it carries the newest three whole and counts the one it left out. A
/// newest turn that alone does not fit leaves an empty list that says so, and
/// an answer that fits says nothing of it.
///
/// Perturbation: keep the oldest turns and the turns named are others; go on
/// past a turn that does not fit and the third case has a hole; leave `omitted`
/// out and the counts fail.
#[cfg(feature = "sqlite")]
#[test]
fn a_recall_past_the_bound_answers_its_newest_turns() {
    for (case, sizes, kept, omitted) in [
        ("four", vec![300_000; 4], vec!["t-2", "t-3", "t-4"], Some(1)),
        ("newest", vec![10, 1_100_000], vec![], Some(2)),
        ("middle", vec![10, 1_040_000, 20_000], vec!["t-3"], Some(2)),
        ("fits", vec![10, 20], vec!["t-1", "t-2"], None),
    ] {
        recall_cut(case, &sizes, &kept, omitted);
    }
}

/// **A turn that just fits is kept**, where keeping it takes a digit from the
/// counts of what was left out: at every bound the answer fits it, and the same
/// answer comes at the bound of its own length.
///
/// Perturbation: measure each turn with the counts from before it was kept, and
/// the newest of ten turns is left out where it fits alone.
#[test]
fn a_recall_that_just_fits_keeps_its_last_turn() {
    let events: Vec<weaver_state::RecalledEvent> = (1..=10)
        .map(|at| weaver_state::RecalledEvent {
            session: "s-1".into(),
            run: "r-1".into(),
            turn: Some(format!("t-{at}")),
            kind: "message.user".into(),
            sequence: at,
            pairs: vec![("content".into(), "\"x\"".into())],
        })
        .collect();
    let within = |bound| weaver_state::render_recall_within(&events, bound);
    let least = within(0).len();
    for bound in least..weaver_state::render_recall_answer(&events).len() {
        let answer = within(bound);
        assert!(answer.len() <= bound, "{bound}: {}", answer.len());
        assert_eq!(within(answer.len()), answer, "{bound}");
    }
}

/// Turns of two events, a question of the size named and a short reply.
#[cfg(feature = "sqlite")]
fn recall_cut(case: &str, sizes: &[usize], kept: &[&str], omitted: Option<u64>) {
    let scratch = Scratch(
        std::env::temp_dir().join(format!("weaver-state-recall-{case}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&scratch.0).expect("room");
    let room = Room::open(&scratch.0).expect("opens");
    let mut store = weaver_state::engine::sqlite::Sqlite::stand().expect("stands");
    for (at, size) in (1_i64..).zip(sizes) {
        for (kind, sequence, size) in [
            ("message.user", at * 2, *size),
            ("message.assistant", at * 2 + 1, 5),
        ] {
            store
                .land(&weaver_state::Distillate {
                    carried: Vec::new(),
                    elided: Vec::new(),
                    past_carrying: false,
                    session: "s-1".into(),
                    run: "r-1".into(),
                    turn: Some(format!("t-{at}")),
                    kind: kind.into(),
                    sequence,
                    pairs: vec![("content".into(), format!("\"{}\"", "x".repeat(size)))],
                })
                .expect("lands");
        }
    }
    let mut custody = Custody {
        store: &mut store,
        room: &room,
        session: "s-1",
        schema_file: weaver_state::save_point::NO_SCHEMA_FILE,
        restored: weaver_state::Restored::Empty,
        pending: None,
        save_point_bound: weaver_state::save_point::SAVE_POINT_BOUND,
        unlanded: None,
        schema_refused: None,
        append: None,
        filter: weaver_state::RuleHolding::default(),
        keeping: None,
        landed: None,
        landing: 0,
    };
    let ask = Ask::Recall {
        last_turns: Some(4),
    };
    let answered = answer_frame(&ask, &mut custody);
    let frame = super::sendable(&ask, None, answered).expect("an answer crosses");
    assert!(
        frame.len() <= super::ANSWER_BOUND,
        "{case}: {}",
        frame.len()
    );
    let answer: serde_json::Value = serde_json::from_str(&frame).expect("one frame");
    let recall = &answer["answer"]["recall"];
    let turns: Vec<&str> = recall["events"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|event| event["envelope"]["turn"].as_str().expect("a turn"))
        .collect();
    let whole: Vec<&str> = kept.iter().flat_map(|turn| [*turn, *turn]).collect();
    assert_eq!(turns, whole, "{case}");
    let counted = omitted.map(|turns| serde_json::json!({"turns": turns, "events": turns * 2}));
    assert_eq!(recall.get("omitted"), counted.as_ref(), "{case}");
    if omitted.is_some() && !kept.is_empty() {
        let events = custody.store.recall("s-1", Some(4)).expect("recalls");
        let within = |bound| weaver_state::render_recall_within(&events, bound);
        assert_eq!(within(frame.len()), frame, "{case}: a cut that just fits");
        assert!(within(frame.len() - 1).len() < frame.len(), "{case}");
    }
}

/// **Only an ask that carries its number is answered** (#1120;
/// `weaver-coordinator-state-contract` section 2): a small ask without one is
/// malformed, since its late answer could be taken for the next ask's. The asks
/// that say a number in their own body carry no second one.
///
/// Perturbation: take an ask without its number, and the first case fails.
#[test]
fn an_ask_without_its_number_is_malformed() {
    assert_eq!(numbered_ask(r#"{"ask":{"shape":{}}}"#), None);
    assert_eq!(
        numbered_ask(r#"{"ask":{"shape":{}},"ordinal":7}"#),
        Some((Ask::Shape, Some(7)))
    );
    let own = r#"{"ask":"behind","ordinal":3}"#;
    assert_eq!(numbered_ask(own), Some((Ask::Behind { ordinal: 3 }, None)));
}
