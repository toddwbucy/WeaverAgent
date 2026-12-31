//! **The composition of a `Seeding` run**, per `weaver-coordinator-Spec` section
//! 6.1 and `weaver-admin-Spec` section 4 (the planning seat's decision of
//! 2026-12-04, act 5): the harness on its real coordination listener and the
//! real `weaver-state` member beside it, no SPU, no gate and no loop. A peer
//! playing admin enters under the `Seeding` binding, reads `Ready`, directs
//! the graceful leave and reads `Left`; then a second member, handed that save
//! point at descriptor 4 as a load hands it, answers the `identity` ask with
//! the prompt.
//!
//! **An instrument, not a gate**: it needs the member's binary built beside
//! this test (`cargo build -p weaver-state --locked`, the default `sqlite`
//! engine; the no-engine gate overwrites that binary), and a root dialer,
//! which it gets by re-executing itself inside `unshare --map-root-user`. Run
//! with `cargo test -p weaver-coordinator --test seeding_composition --locked --
//! --ignored`. A watchdog bounds it at [`DEADLINE`]: past it, the members
//! are killed and the instrument exits failed, as root or in the namespace.
#![cfg(target_os = "linux")]

#[path = "../src/sink_mirror.rs"]
mod sink_mirror;

use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use weaver_coordinator::{Coordinator, OrganBinaries, Outcome, bind_coordination};
use weaver_types::{
    ExchangeId, LifecycleAnswer, LifecycleDirective, MAX_ENVELOPE_BYTES, Opener, OrganEnvelope,
    Payload, Position,
};

const PROMPT: &str = "You are Ada, and you answer in one sentence.";

/// A declaration's digest as the enter carries it (#743): 64 characters,
/// whatever the file's size.
const DECLARATION_DIGEST: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// The instrument's bound, over its five compositions together: a harness or
/// member that keeps its socket open without answering would otherwise hold
/// a read, and the caller's wait on it, forever. Each composition takes
/// seconds; the bound is 120 s for each.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(600);

/// The members standing, killed by the watchdog at the deadline, since they
/// inherit the instrument's standard error and would hold its caller's
/// capture open past its exit.
static MEMBERS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// **The watchdog**: past [`DEADLINE`] it kills every member standing and
/// exits the instrument failed, so neither a silent socket nor a member
/// left behind can hold the run.
fn watchdog() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(watch);
    });
}

fn watch() {
    std::thread::sleep(DEADLINE);
    {
        for pid in MEMBERS.lock().map(|m| m.clone()).unwrap_or_default() {
            let _ = nix::sys::signal::kill(
                nix::unistd::Pid::from_raw(pid as i32),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
        let _ = std::fs::remove_dir_all(scratch_path());
        eprintln!(
            "the composition instrument passed its deadline of {} s; its members are killed",
            DEADLINE.as_secs()
        );
        std::process::exit(101);
    }
}

/// Waits for a member and takes it off the watchdog's list.
fn reap(mut member: std::process::Child) {
    let pid = member.id();
    let _ = member.wait();
    if let Ok(mut members) = MEMBERS.lock() {
        members.retain(|&p| p != pid);
    }
}

/// The member's binary, beside this test's own target directory.
fn member_binary() -> PathBuf {
    if let Some(named) = std::env::var_os("WEAVER_STATE_BIN") {
        return PathBuf::from(named);
    }
    let exe = std::env::current_exe().expect("the test names itself");
    // target/<profile>/deps/<test> -> target/<profile>/weaver-state
    exe.parent()
        .and_then(Path::parent)
        .expect("a target directory")
        .join("weaver-state")
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Starts the member with `end` at descriptor 3 and, where given, `image` at
/// descriptor 4, as admin's start step places them; no run lock, which the
/// member notes and serves on without.
fn start_member(territory: &Path, end: &OwnedFd, image: Option<&OwnedFd>) -> std::process::Child {
    // **Both are copied above 100 first**, as admin's start step copies
    // them, so neither placement overwrites the other's source.
    let high = |fd: RawFd| -> OwnedFd {
        // SAFETY: F_DUPFD_CLOEXEC returns a fresh descriptor with one owner.
        let copied = unsafe { nix::libc::fcntl(fd, nix::libc::F_DUPFD_CLOEXEC, 100) };
        assert!(copied >= 100, "a high copy");
        // SAFETY: the descriptor was just allocated and is owned here alone.
        unsafe { std::os::fd::FromRawFd::from_raw_fd(copied) }
    };
    let end = high(end.as_raw_fd());
    let image = image.map(|fd| high(fd.as_raw_fd()));
    let raw_end = end.as_raw_fd();
    let raw_image = image.as_ref().map(|fd| fd.as_raw_fd());
    let mut command = std::process::Command::new(member_binary());
    command
        .arg(territory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit());
    // SAFETY: dup2 and fcntl are async-signal-safe, run between fork and exec.
    unsafe {
        command.pre_exec(move || {
            let place = |from: RawFd, to: RawFd| -> std::io::Result<()> {
                if nix::libc::dup2(from, to) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                let flags = nix::libc::fcntl(to, nix::libc::F_GETFD);
                if nix::libc::fcntl(to, nix::libc::F_SETFD, flags & !nix::libc::FD_CLOEXEC) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            };
            place(raw_end, 3)?;
            if let Some(raw) = raw_image {
                place(raw, 4)?;
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("the member starts");
    if let Ok(mut members) = MEMBERS.lock() {
        members.push(child.id());
    }
    drop(end);
    drop(image);
    child
}

fn dial(path: &Path) -> OwnedFd {
    let fd = nix::sys::socket::socket(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::SeqPacket,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
        None,
    )
    .expect("socket");
    let address = nix::sys::socket::UnixAddr::new(path).expect("address");
    nix::sys::socket::connect(fd.as_raw_fd(), &address).expect("connect");
    fd
}

fn send(peer: &OwnedFd, ordinal: u64, directive: LifecycleDirective, descriptors: &[RawFd]) {
    let envelope = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Admin,
            ordinal,
        },
        position: Position::Open,
        payload: Payload::Directive(directive),
    };
    let body = serde_json::to_vec(&envelope).expect("render");
    let slices = [std::io::IoSlice::new(&body)];
    let rights = [nix::sys::socket::ControlMessage::ScmRights(descriptors)];
    let control: &[nix::sys::socket::ControlMessage] =
        if descriptors.is_empty() { &[] } else { &rights };
    nix::sys::socket::sendmsg::<()>(
        peer.as_raw_fd(),
        &slices,
        control,
        nix::sys::socket::MsgFlags::empty(),
        None,
    )
    .expect("sent");
}

fn read(peer: &OwnedFd) -> Payload {
    let mut buffer = vec![0u8; MAX_ENVELOPE_BYTES];
    let mut slices = [std::io::IoSliceMut::new(&mut buffer)];
    let message = nix::sys::socket::recvmsg::<()>(
        peer.as_raw_fd(),
        &mut slices,
        None,
        nix::sys::socket::MsgFlags::empty(),
    )
    .expect("an answer");
    let read = message.bytes;
    assert!(read > 0, "the harness closed without an answer");
    serde_json::from_slice::<OrganEnvelope>(&buffer[..read])
        .expect("the answer decodes")
        .payload
}

fn seeding_enter(
    prompt: &str,
    declaration: &str,
    entries: Option<weaver_types::SeedEntries>,
) -> LifecycleDirective {
    LifecycleDirective::Enter {
        payload: Box::new(weaver_types::EnterPayload {
            loops: Vec::new(),
            session: weaver_types::SessionId("s-seed".into()),
            run: weaver_types::RunId("r-seed".into()),
            spu_instruction: None,
            binding: weaver_types::EnterBinding::Seeding {
                prompt: Some(prompt.into()),
                entries,
            },
            state_store: weaver_types::StateStore::default(),
            declaration: declaration.into(),
            restore: None,
            reset: None,
            stack: Default::default(),
            cause: weaver_types::Cause { uid: 0 },
            operator: 0,
            library_path: None,
            drain_bound: None,
            wind_down_bound: None,
            state_election: weaver_types::StateElection::default(),
            turn_context: weaver_types::TurnContext::Continuous,
            wires: None,
            schema: None,
            acts: None,
            conversations: Vec::new(),
            land_changes: false,
            replay: None,
        }),
    }
}

/// Finds the file named `name` anywhere under `root`.
fn find(root: &Path, name: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        if path.is_file() && path.file_name().is_some_and(|n| n == name) {
            return Some(path);
        }
        if path.is_dir()
            && let Some(found) = find(&path, name)
        {
            return Some(found);
        }
    }
    None
}

/// The instrument, in place: the caller is root (inside the namespace).
/// The instrument's scratch directory, which the watchdog removes too,
/// since its exit runs no drop.
fn scratch_path() -> PathBuf {
    std::env::temp_dir().join(format!("weaver-seeding-composition-{}", std::process::id()))
}

/// The prompt's text as the record and the member write it, inside its
/// quotes.
fn escaped(prompt: &str) -> String {
    let json = serde_json::to_string(prompt).expect("renders");
    json[1..json.len() - 1].to_string()
}

/// The sealed memfd of `form`, as admin hands a state-form seed's entries
/// (`weaver-admin-coordinator-contract` section 3).
fn sealed(form: &str) -> OwnedFd {
    use nix::fcntl::SealFlag;
    let memfd = nix::sys::memfd::memfd_create(
        c"weaver-seed-entries",
        nix::sys::memfd::MFdFlags::MFD_CLOEXEC | nix::sys::memfd::MFdFlags::MFD_ALLOW_SEALING,
    )
    .expect("a memfd");
    let mut written = 0;
    while written < form.len() {
        written += nix::unistd::write(&memfd, &form.as_bytes()[written..]).expect("written");
    }
    nix::fcntl::fcntl(
        &memfd,
        nix::fcntl::FcntlArg::F_ADD_SEALS(
            SealFlag::F_SEAL_WRITE
                | SealFlag::F_SEAL_GROW
                | SealFlag::F_SEAL_SHRINK
                | SealFlag::F_SEAL_SEAL,
        ),
    )
    .expect("sealed");
    memfd
}

/// Seeds `prompt`, and under the state form its entries, through the real
/// harness and member (`None` is the prompt form, handed no memfd), and
/// answers the time from the enter's send to its `Ready`: the seed's time
/// without admin's process start and locks.
fn compose(
    prompt: &str,
    declaration: &str,
    state_form: Option<&[weaver_types::write_grammar::SeedEntry]>,
) -> std::time::Duration {
    let form = state_form.map(weaver_types::write_grammar::canonical_form);
    let entries = state_form.unwrap_or_default();
    let named = form.as_ref().map(|form| weaver_types::SeedEntries {
        sha256: {
            use sha2::Digest as _;
            format!("{:x}", sha2::Sha256::digest(form.as_bytes()))
        },
        count: entries.len() as u64,
    });
    let memfd = form.as_deref().map(sealed);
    watchdog();
    let scratch = Scratch(scratch_path());
    let _ = std::fs::remove_dir_all(&scratch.0);
    let territory = scratch.0.join("territory");
    std::fs::create_dir_all(&territory).expect("territory");
    let socket = scratch.0.join("coordination.sock");
    let listener = bind_coordination(&socket).expect("bind");
    let serving = std::thread::spawn(move || {
        let harness = Coordinator::listen(
            listener,
            OrganBinaries {
                loop_launch: None,
                classify: None,
                spu: "/nonexistent/spu".into(),
                gate: "/nonexistent/gate".into(),
            },
            weaver_coordinator::OrganParameters::default(),
        )
        .expect("listen");
        harness.serve(weaver_coordinator::LoopIdentity::compiled(
            "seeding-composition",
        ))
    });

    // The first member: an empty one, as a `Seeding` run stands it.
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let far = OwnedFd::from(far);
    let member = start_member(&territory, &far, None);
    drop(far);
    let sink_path = scratch.0.join("trace.ndjson");
    let sink = sink_mirror::mirrored_sink(&sink_path);
    let peer = dial(&socket);
    let mut descriptors = vec![sink.as_raw_fd(), near.as_raw_fd()];
    descriptors.extend(memfd.as_ref().map(AsRawFd::as_raw_fd));
    let started = std::time::Instant::now();
    send(
        &peer,
        1,
        seeding_enter(prompt, declaration, named.clone()),
        &descriptors,
    );
    drop(near);
    drop(memfd);
    let entered = read(&peer);
    let seeded_in = started.elapsed();
    assert_eq!(
        entered,
        Payload::Answer(LifecycleAnswer::Ready),
        "the Seeding enter stands with no SPU, gate or loop"
    );
    send(
        &peer,
        2,
        LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 0 },
            forced: false,
            rollback: false,
        },
        &[],
    );
    let report = match read(&peer) {
        Payload::Answer(LifecycleAnswer::Left {
            save_point: Some(report),
            forced: false,
            no_state: false,
            fork_cut: _,
        }) => report,
        other => panic!("the leave answers a graceful Left with its save point: {other:?}"),
    };
    let sha = {
        use sha2::Digest as _;
        format!("{:x}", sha2::Sha256::digest(prompt.as_bytes()))
    };
    assert_eq!(report.prompt, weaver_types::HeldPrompt::One(sha));
    assert_eq!(
        report.entries, named,
        "the report names the entries the enter named"
    );
    let outcome = serving.join().expect("service did not panic");
    assert!(matches!(outcome, Ok(Outcome::Left)), "{outcome:?}");
    reap(member);
    drop(peer);

    let held = sink_mirror::read_sink(&sink_path).expect("the sink reads back");
    let kinds: Vec<String> = held
        .lines()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).expect("parses")["kind"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        })
        .collect();
    assert_eq!(kinds.first().map(String::as_str), Some("load"), "{kinds:?}");
    assert_eq!(
        kinds.iter().filter(|k| *k == "message.system").count(),
        1,
        "{kinds:?}"
    );
    assert!(
        held.contains(&escaped(prompt)),
        "the record carries the text"
    );
    let writes: Vec<serde_json::Value> = held
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("parses"))
        .filter(|event| event["kind"] == "state.write")
        .collect();
    assert_eq!(writes.len(), entries.len(), "one state.write per entry");
    for (entry, event) in entries.iter().zip(&writes) {
        assert!(event.get("turn").is_none(), "turnless");
        assert_eq!(event["payload"]["key"], entry.key.as_str());
    }

    // The second member, handed the save point at descriptor 4 as a load
    // hands it, answers `identity` with the prompt.
    let file = find(&territory, &report.name)
        .unwrap_or_else(|| panic!("the save point {} stands in the room", report.name));
    let image = OwnedFd::from(std::fs::File::open(&file).expect("the save point opens"));
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let far = OwnedFd::from(far);
    let member = start_member(&territory, &far, Some(&image));
    drop(far);
    drop(image);
    let mut asking = near.try_clone().expect("clone");
    // The seam's opener first, naming the session, as the tee sends it at
    // every standing of the channel; then the ask.
    asking
        .write_all(
            weaver_trace::opener("s-seed", &weaver_trace::Election::default(), None).as_bytes(),
        )
        .expect("the opener goes");
    asking
        .write_all(b"{\"ask\":{\"identity\":{}}}\n")
        .expect("the ask goes");
    let mut answers = BufReader::new(&near);
    let mut answer = String::new();
    answers.read_line(&mut answer).expect("the member answers");
    // Each entry reads back from the save point as written, naming the
    // seed's run.
    for entry in entries {
        asking
            .write_all(
                format!(
                    "{}\n",
                    serde_json::json!({"ask": {"read": {"key": entry.key}}})
                )
                .as_bytes(),
            )
            .expect("the read goes");
        let mut line = String::new();
        answers.read_line(&mut line).expect("the member answers");
        assert!(
            line.starts_with(&format!(
                r#"{{"answer":{{"read":{{"found":true,"value":{},"written":{{"run":"r-seed","#,
                entry.spelling
            )),
            "{} reads back from the save point: {}",
            entry.key,
            &line[..line.len().min(200)]
        );
    }
    drop(asking);
    drop(near);
    reap(member);
    assert!(
        answer.contains(r#""kind":"message.system""#) && answer.contains(&escaped(prompt)),
        "the restored member's identity carries the prompt: {answer}"
    );
    seeded_in
}

/// A state-form seed's body as admin reads it: the prompt and the entries.
fn state_form(prompt: &str, entries: &[weaver_types::write_grammar::SeedEntry]) -> String {
    format!(
        r#"{{"prompt":{},"entries":{}}}"#,
        serde_json::to_string(prompt).unwrap(),
        weaver_types::write_grammar::canonical_form(entries)
    )
}

/// **The seed at the frame bound**: 32 entries, string values sized so the
/// state form's body is exactly `SEED_FRAME_BOUND` bytes.
fn at_the_frame_bound() -> Vec<weaver_types::write_grammar::SeedEntry> {
    use weaver_types::write_grammar::{SEED_ENTRIES_BOUND, SEED_FRAME_BOUND, SeedEntry};
    let entry = |index: usize, length: usize| SeedEntry {
        key: format!("k{index:02}"),
        spelling: format!("\"{}\"", "x".repeat(length)),
    };
    let empty: Vec<SeedEntry> = (0..SEED_ENTRIES_BOUND).map(|i| entry(i, 0)).collect();
    let room = SEED_FRAME_BOUND - state_form(PROMPT, &empty).len();
    let (each, spare) = (room / SEED_ENTRIES_BOUND, room % SEED_ENTRIES_BOUND);
    let entries: Vec<SeedEntry> = (0..SEED_ENTRIES_BOUND)
        .map(|i| entry(i, each + usize::from(i < spare)))
        .collect();
    assert_eq!(state_form(PROMPT, &entries).len(), SEED_FRAME_BOUND);
    entries
}

/// **The instrument.** Inside a user namespace (or as root) it runs in place;
/// otherwise it re-executes itself under `unshare --map-root-user` and fails
/// with what the inner run said. Either way `compose`'s watchdog bounds it.
#[test]
#[ignore = "an instrument: needs the weaver-state binary built beside it and a user namespace"]
fn a_seeding_run_composes_with_the_real_member() {
    if nix::unistd::getuid().is_root() {
        compose(PROMPT, "", None);
        // **A prompt at the escaped bound seeds** (#743): 16384 quotes, the
        // worst escape a prompt admits, cross the real coordination listener
        // in one enter beside a declaration's digest.
        let at_bound = "\"".repeat(weaver_types::PROMPT_ESCAPED_BOUND / 2);
        let enter = serde_json::to_vec(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Admin,
                ordinal: 1,
            },
            position: Position::Open,
            payload: Payload::Directive(seeding_enter(&at_bound, DECLARATION_DIGEST, None)),
        })
        .expect("renders")
        .len();
        eprintln!("the Seeding enter at the bound: {enter} bytes of {MAX_ENVELOPE_BYTES}");
        compose(&at_bound, DECLARATION_DIGEST, None);
        // **The widened seed's measurement** (the brief of 2026-12-11): the
        // seed's time through the real harness and member, from the enter to
        // `Ready`, without admin's process start and locks. A small seed, a
        // seed of no entries, and 32 entries at the state form's frame bound.
        let small = vec![
            weaver_types::write_grammar::SeedEntry {
                key: "plan".into(),
                spelling: r#"{"verbs":["add"],"n":-1}"#.into(),
            },
            weaver_types::write_grammar::SeedEntry {
                key: "goal".into(),
                spelling: r#""ship""#.into(),
            },
        ];
        let small_time = compose(PROMPT, "", Some(&small));
        let none_time = compose(PROMPT, "", Some(&[]));
        let bound = at_the_frame_bound();
        let bound_time = compose(PROMPT, DECLARATION_DIGEST, Some(&bound));
        eprintln!(
            "SEED-TIME small: {} entries, {} bytes of form, {:?} enter to Ready",
            small.len(),
            state_form(PROMPT, &small).len(),
            small_time
        );
        eprintln!("SEED-TIME none: 0 entries, {none_time:?} enter to Ready");
        eprintln!(
            "SEED-TIME bound: {} entries, {} bytes of form, {:?} enter to Ready",
            bound.len(),
            state_form(PROMPT, &bound).len(),
            bound_time
        );
        return;
    }
    assert!(
        member_binary().is_file(),
        "build the member first: cargo build -p weaver-state --locked ({} not found)",
        member_binary().display()
    );
    let exe = std::env::current_exe().expect("the test names itself");
    let output = std::process::Command::new("unshare")
        .arg("--map-root-user")
        .arg(&exe)
        .args([
            "--ignored",
            "--exact",
            "a_seeding_run_composes_with_the_real_member",
            "--nocapture",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("unshare runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "the composition failed inside the namespace\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    // The measurement, carried out of the namespace.
    for line in stderr.lines().chain(stdout.lines()) {
        if line.starts_with("SEED-TIME") || line.starts_with("the Seeding enter at the bound") {
            eprintln!("{line}");
        }
    }
}
