//! **The composition of a `Seeding` run**, per `weaver-harness-Spec` section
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
//! with `cargo test -p weaver-harness --test seeding_composition --locked --
//! --ignored`. A watchdog bounds it at [`DEADLINE`]: past it, the members
//! are killed and the instrument exits failed, as root or in the namespace.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use weaver_harness::{Harness, OrganBinaries, Outcome, bind_coordination};
use weaver_types::{
    ExchangeId, LifecycleAnswer, LifecycleDirective, MAX_ENVELOPE_BYTES, Opener, OrganEnvelope,
    Payload, Position,
};

const PROMPT: &str = "You are Ada, and you answer in one sentence.";

/// The largest declaration the tests carry (#743), admin's fixture, read as
/// text alone: the enter carries a declaration's bytes uninterpreted, so the
/// widest enter a seed may send is measured beside it.
const LARGEST_DECLARATION: &str =
    include_str!("../../weaver-admin/tests/fixtures/serving-declaration.toml");

/// The instrument's bound, over both its compositions together: a harness or
/// member that keeps its socket open without answering would otherwise hold
/// a read, and the caller's wait on it, forever. Each composition takes
/// seconds; the bound is 120 s for each.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(240);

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

fn seeding_enter(prompt: &str, declaration: &str) -> LifecycleDirective {
    LifecycleDirective::Enter {
        payload: Box::new(weaver_types::EnterPayload {
            session: weaver_types::SessionId("s-seed".into()),
            run: weaver_types::RunId("r-seed".into()),
            spu_instruction: None,
            binding: weaver_types::EnterBinding::Seeding {
                prompt: prompt.into(),
            },
            state_store: weaver_types::StateStore::default(),
            declaration: declaration.into(),
            restore: None,
            reset: None,
            stack: Default::default(),
            boundary: String::new(),
            cause: weaver_types::Cause { uid: 0 },
            operator: 0,
            library_path: None,
            drain_bound: None,
            wind_down_bound: None,
            state_election: weaver_types::StateElection::default(),
            turn_context: weaver_types::TurnContext::Continuous,
            wires: None,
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

fn compose(prompt: &str, declaration: &str) {
    watchdog();
    let scratch = Scratch(scratch_path());
    let _ = std::fs::remove_dir_all(&scratch.0);
    let territory = scratch.0.join("territory");
    std::fs::create_dir_all(&territory).expect("territory");
    let socket = scratch.0.join("coordination.sock");
    let listener = bind_coordination(&socket).expect("bind");
    let serving = std::thread::spawn(move || {
        let harness = Harness::listen(
            listener,
            OrganBinaries {
                loop_launch: None,
                classify: None,
                spu: "/nonexistent/spu".into(),
                gate: "/nonexistent/gate".into(),
            },
            weaver_harness::OrganParameters::default(),
        )
        .expect("listen");
        harness.serve(weaver_harness::LoopIdentity::compiled(
            "seeding-composition",
        ))
    });

    // The first member: an empty one, as a `Seeding` run stands it.
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let far = OwnedFd::from(far);
    let member = start_member(&territory, &far, None);
    drop(far);
    let sink_path = scratch.0.join("trace.ndjson");
    let sink = OwnedFd::from(std::fs::File::create(&sink_path).expect("sink"));
    let peer = dial(&socket);
    send(
        &peer,
        1,
        seeding_enter(prompt, declaration),
        &[sink.as_raw_fd(), near.as_raw_fd()],
    );
    drop(near);
    let entered = read(&peer);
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
        }) => report,
        other => panic!("the leave answers a graceful Left with its save point: {other:?}"),
    };
    let sha = {
        use sha2::Digest as _;
        format!("{:x}", sha2::Sha256::digest(prompt.as_bytes()))
    };
    assert_eq!(report.prompt, weaver_types::HeldPrompt::One(sha));
    let outcome = serving.join().expect("service did not panic");
    assert!(matches!(outcome, Ok(Outcome::Left)), "{outcome:?}");
    reap(member);
    drop(peer);

    let held = std::fs::read_to_string(&sink_path).expect("the sink reads back");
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
        .write_all(weaver_trace::opener("s-seed", &weaver_trace::Election::default()).as_bytes())
        .expect("the opener goes");
    asking
        .write_all(b"{\"ask\":{\"identity\":{}}}\n")
        .expect("the ask goes");
    let mut answer = String::new();
    BufReader::new(&near)
        .read_line(&mut answer)
        .expect("the member answers");
    drop(asking);
    drop(near);
    reap(member);
    assert!(
        answer.contains(r#""kind":"message.system""#) && answer.contains(&escaped(prompt)),
        "the restored member's identity carries the prompt: {answer}"
    );
}

/// **The instrument.** Inside a user namespace (or as root) it runs in place;
/// otherwise it re-executes itself under `unshare --map-root-user` and fails
/// with what the inner run said. Either way `compose`'s watchdog bounds it.
#[test]
#[ignore = "an instrument: needs the weaver-state binary built beside it and a user namespace"]
fn a_seeding_run_composes_with_the_real_member() {
    if nix::unistd::getuid().is_root() {
        compose(PROMPT, "");
        // **A prompt at the escaped bound seeds** (#743): 16384 quotes, the
        // worst escape a prompt admits, beside the largest declaration the
        // tests carry, cross the real coordination listener in one enter.
        let at_bound = "\"".repeat(weaver_types::PROMPT_ESCAPED_BOUND / 2);
        let enter = serde_json::to_vec(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Admin,
                ordinal: 1,
            },
            position: Position::Open,
            payload: Payload::Directive(seeding_enter(&at_bound, LARGEST_DECLARATION)),
        })
        .expect("renders")
        .len();
        eprintln!(
            "the Seeding enter at the bound beside the largest declaration: {enter} bytes of {MAX_ENVELOPE_BYTES}"
        );
        compose(&at_bound, LARGEST_DECLARATION);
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
}
