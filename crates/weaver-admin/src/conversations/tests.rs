//! Test-only: the territory's `conversations` and the eighth exchange, per
//! `weaver-admin-Spec` section 4 (a channel's conversation) and
//! `weaver-admin-operator-contract` section 8.19.

use super::*;
use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, send, socketpair};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use weaver_types::OrganEnvelope;

/// A scratch territory and its descriptor, removed on drop.
struct Territory(std::path::PathBuf, OwnedFd);

impl Territory {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "weaver-admin-conversations-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let fd = nix::fcntl::open(
            &dir,
            nix::fcntl::OFlag::O_DIRECTORY | nix::fcntl::OFlag::O_RDONLY,
            nix::sys::stat::Mode::empty(),
        )
        .unwrap();
        Territory(dir, fd)
    }
    fn fd(&self) -> BorrowedFd<'_> {
        self.1.as_fd()
    }
    fn file(&self) -> std::path::PathBuf {
        self.0.join(FILE)
    }
}

impl Drop for Territory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn owner() -> (u32, u32) {
    (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    )
}

fn line(channel: u64, conversation: &str) -> ConversationLine {
    ConversationLine {
        channel,
        conversation: conversation.into(),
        uid: 1000,
    }
}

/// **The file is kept by a temporary and a rename and read back judged**:
/// written root's (here the suite's own uid), grouped to the access group,
/// mode `0640`, one line per channel; no line left removes it, and a
/// territory with none reads as none.
///
/// Perturbation: write the lines without the rename's temporary mode, and
/// the read refuses `BoundaryUnverified`; keep an empty file rather than
/// removing it, and the last assertion fails.
#[test]
fn the_file_is_kept_whole_and_read_back() {
    let territory = Territory::new("kept");
    let (_, gid) = owner();
    assert_eq!(read(territory.fd(), gid), Ok(Vec::new()));
    let lines = vec![line(1, "c-1"), line(4, "c-4")];
    write(territory.fd(), owner(), &lines).unwrap();
    let meta = std::fs::symlink_metadata(territory.file()).unwrap();
    assert_eq!(meta.permissions().mode() & 0o7777, 0o640);
    assert_eq!(meta.gid(), gid);
    assert!(!territory.0.join(PARTIAL).exists());
    assert_eq!(
        std::fs::read_to_string(territory.file()).unwrap(),
        "{\"channel\":1,\"conversation\":\"c-1\",\"uid\":1000}\n\
         {\"channel\":4,\"conversation\":\"c-4\",\"uid\":1000}\n"
    );
    assert_eq!(read(territory.fd(), gid), Ok(lines));
    write(territory.fd(), owner(), &[]).unwrap();
    assert!(!territory.file().exists());
}

/// **A file that stands out of its custody refuses `BoundaryUnverified`,
/// and one that does not judge refuses `ConfigInvalid` naming
/// `conversations`**, never read as no setting.
///
/// Perturbation: map the grammar's refusal to an empty list, and the
/// falling channels read as none.
#[test]
fn a_file_out_of_custody_or_grammar_refuses() {
    let territory = Territory::new("refused");
    let (_, gid) = owner();
    std::fs::write(
        territory.file(),
        "{\"channel\":1,\"conversation\":\"c-1\",\"uid\":1000}\n",
    )
    .unwrap();
    std::fs::set_permissions(territory.file(), std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        read(territory.fd(), gid),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    std::fs::write(
        territory.file(),
        "{\"channel\":4,\"conversation\":\"c-4\",\"uid\":1000}\n\
         {\"channel\":1,\"conversation\":\"c-1\",\"uid\":1000}\n",
    )
    .unwrap();
    std::fs::set_permissions(territory.file(), std::fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(
        read(territory.fd(), gid),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName(FILE.into()))
        })
    );
    // A file one byte past the bound, every line well formed: the read stops
    // past the bound and the grammar refuses a 65th line.
    let mut long: String = (0..64)
        .map(|channel| {
            format!(
                "{{\"channel\":{},\"conversation\":\"{}\",\"uid\":4000000000}}\n",
                9_007_199_254_740_927_u64 + channel,
                "c".repeat(64)
            )
        })
        .collect();
    assert_eq!(long.len() as u64, FILE_BOUND, "64 lines at their longest");
    long.push_str("{\"channel\":9007199254740991,\"conversation\":\"d\",\"uid\":1}\n");
    std::fs::write(territory.file(), long).unwrap();
    assert_eq!(
        read(territory.fd(), gid),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName(FILE.into()))
        })
    );
}

/// A fake worker answering the eighth exchange with `close` applied, or
/// answering nothing and holding its end open until the sender returned
/// beside it is used or dropped, so a silent case meets the bound and never
/// a closed peer.
fn worker(
    close: Option<fn(&mut OrganEnvelope)>,
) -> (
    Coordination,
    std::thread::JoinHandle<()>,
    std::sync::mpsc::Sender<()>,
) {
    let (release, released) = std::sync::mpsc::channel::<()>();
    let (end, peer) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let handle = std::thread::spawn(move || {
        let mut bytes = vec![0; weaver_types::MAX_ENVELOPE_BYTES];
        let n = recv(peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap();
        let request: OrganEnvelope = serde_json::from_slice(&bytes[..n]).unwrap();
        assert_eq!(
            request.payload,
            Payload::Directive(LifecycleDirective::SetConversation {
                channel: 4,
                conversation: Some("c-4".into()),
                uid: 73,
            })
        );
        let Some(close) = close else {
            let _ = released.recv();
            return;
        };
        let mut answer = OrganEnvelope {
            exchange: request.exchange,
            position: Position::Close,
            payload: Payload::Answer(LifecycleAnswer::ConversationTaken { channel: 4 }),
        };
        close(&mut answer);
        let bytes = serde_json::to_vec(&answer).unwrap();
        send(peer.as_raw_fd(), &bytes, MsgFlags::MSG_NOSIGNAL).unwrap();
    });
    (Coordination::adopt(end), handle, release)
}

/// **The eighth exchange answers `next_turn` only where the worker took the
/// setting** (section 8.19): `ConversationTaken` naming the channel on this
/// exchange's close; `OutOfOrder` (the harness's stub until D4b, or a run
/// not serving), another channel, another exchange, or no close within the
/// bound is `next_load`.
///
/// A case that answers is judged by its answer: its bound is generous and the
/// call must return well inside it. Only the silent case meets a short bound,
/// with the worker's end held open until the call returns.
///
/// Perturbation: answer `next_turn` on any close, and the `OutOfOrder` case
/// claims a serving run took a setting it did not.
#[test]
fn a_setting_is_taken_at_the_next_turn_only_where_the_worker_says_so() {
    type Close = Option<fn(&mut OrganEnvelope)>;
    let cases: [(&str, Close, ConversationAt); 5] = [
        ("taken", Some(|_| {}), ConversationAt::NextTurn),
        (
            "out of order",
            Some(|e| e.payload = Payload::Refusal(LifecycleRefusal::OutOfOrder)),
            ConversationAt::NextLoad,
        ),
        (
            "another channel",
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::ConversationTaken { channel: 5 })
            }),
            ConversationAt::NextLoad,
        ),
        (
            "another exchange",
            Some(|e| e.exchange.ordinal += 1),
            ConversationAt::NextLoad,
        ),
        ("silent", None, ConversationAt::NextLoad),
    ];
    for (name, close, expected) in cases {
        let answers = close.is_some();
        let (mut channel, handle, release) = worker(close);
        let bound = if answers {
            std::time::Duration::from_secs(10)
        } else {
            std::time::Duration::from_millis(100)
        };
        let started = std::time::Instant::now();
        let at = tell(&mut channel, 4, Some("c-4".into()), 73, bound);
        let took = started.elapsed();
        drop(release);
        assert_eq!(at, expected, "{name}");
        if answers {
            assert!(
                took < bound / 2,
                "{name}: judged by the bound, not the answer"
            );
        }
        handle.join().unwrap();
    }
}
