//! The record's intake, per `weaver-admin-Spec` section 5: the start step's
//! dial against a stand-in service on a scratch socket.

use super::*;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixListener;

fn scratch(tag: &str) -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-sink-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    let _ = std::fs::remove_dir_all(&dir.0);
    std::fs::create_dir_all(&dir.0).expect("scratch");
    dir
}

fn alpha() -> AgentName {
    AgentName("alpha".into())
}

/// A stand-in service: one connection accepted, its opening line read and
/// handed to `answer` with the stream.
fn stand(
    dir: &crate::scratch::Scratch,
    answer: impl FnOnce(String, UnixStream) + Send + 'static,
) -> (std::path::PathBuf, std::thread::JoinHandle<()>) {
    let socket = dir.0.join("admin.sock");
    let listener = UnixListener::bind(&socket).expect("the stand-in binds");
    let service = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the dial arrives");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut opening = String::new();
        reader.read_line(&mut opening).expect("the opening line");
        answer(opening, stream);
    });
    (socket, service)
}

const OPEN: &str = "{\"open\":{\"version\":11,\"instance\":\"0123456789abcdef\"}}\n";

/// **On `open` the connected socket is handed on, and nothing past the
/// answer's line is taken**: the stand-in sends `open` and `hold` in one
/// write, as a service past the agent's mark does (section 5), and the
/// handed socket still yields `hold`. The opening line is the section's to
/// the byte; the handed descriptor is close-on-exec and carries no timeout
/// of the bound; and a line written on it reaches the service.
///
/// Perturbation: read the answer through a buffer of 64 bytes and `hold` is
/// taken with it, so the handed socket reads nothing.
#[test]
fn an_open_answer_hands_the_connected_socket_on() {
    let dir = scratch("open");
    let (taken_tx, taken_rx) = std::sync::mpsc::channel();
    let (socket, service) = stand(&dir, move |opening, mut stream| {
        assert_eq!(
            opening,
            "{\"weaver_admin\":{\"version\":11,\"purpose\":\"intake\",\"agent\":\"alpha\"}}\n"
        );
        stream
            .write_all(format!("{OPEN}{{\"hold\":{{}}}}\n").as_bytes())
            .unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        taken_tx.send(line).unwrap();
    });
    let fd = open_at(&socket, &alpha(), Duration::from_secs(10)).expect("the intake opens");
    assert!(
        crate::surface::is_close_on_exec(std::os::fd::AsFd::as_fd(&fd)),
        "the handed socket is close-on-exec"
    );
    let mut stream = UnixStream::from(fd);
    assert_eq!(
        stream.read_timeout().unwrap(),
        None,
        "no read bound rides it"
    );
    assert_eq!(
        stream.write_timeout().unwrap(),
        None,
        "no write bound rides it"
    );
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut flow = String::new();
    BufReader::new(stream.try_clone().unwrap())
        .read_line(&mut flow)
        .expect("the line after open is the worker's");
    assert_eq!(flow, "{\"hold\":{}}\n");
    stream.write_all(b"{\"kind\":\"load\"}\n").unwrap();
    assert_eq!(
        taken_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        "{\"kind\":\"load\"}\n"
    );
    service.join().unwrap();
}

/// **Each of the service's refusals refuses the load naming its word**
/// (section 5 step 2): `busy`, `stopping` and `buffer_full` each answer
/// `Refused` with the word, which `open` reports and maps to
/// `DescriptorsUnusable`.
///
/// Perturbation: judge a `refused` line as out of shape and the word is lost.
#[test]
fn each_refusal_refuses_naming_the_services_word() {
    for word in ["busy", "stopping", "buffer_full", "full"] {
        let dir = scratch(word);
        let (socket, service) = stand(&dir, move |_, mut stream| {
            let line = format!(
                "{{\"refused\":{{\"word\":\"{word}\",\"detail\":\"the service's own\"}}}}\n"
            );
            stream.write_all(line.as_bytes()).unwrap();
        });
        assert_eq!(
            open_at(&socket, &alpha(), Duration::from_secs(10)).err(),
            Some(Unopened::Refused(word.to_string())),
            "{word}"
        );
        service.join().unwrap();
    }
}

/// **No service standing refuses the load**: no socket at the path, and a
/// socket whose listener is gone, each answer `NoService`.
/// **A refusal sent before the opening is read still names its word**: a
/// service past a bound of `weaver-admin-operator-contract` section 8.1
/// sends `refused` `full` before it reads the opening line and closes, so
/// the opening's write fails, and the answer waiting is still read and
/// judged. A socket the opening did not reach is not handed on, even on an
/// `open`.
///
/// Perturbation: take a failed write as no answer, and `full` is lost.
#[test]
fn a_refusal_sent_before_the_opening_is_read_names_its_word() {
    let deadline = || Instant::now() + Duration::from_secs(5);
    let (ours, mut service) = UnixStream::pair().expect("a pair");
    service
        .write_all(b"{\"refused\":{\"word\":\"full\",\"detail\":\"past the bound\"}}\n")
        .unwrap();
    drop(service);
    assert_eq!(
        exchange(ours, &alpha(), &REAL, deadline()).err(),
        Some(Unopened::Refused("full".into()))
    );
    let (ours, mut service) = UnixStream::pair().expect("a pair");
    service.write_all(OPEN.as_bytes()).unwrap();
    drop(service);
    assert_eq!(
        exchange(ours, &alpha(), &REAL, deadline()).err(),
        Some(Unopened::NoAnswer)
    );
}

/// **An answer is at most 4096 bytes with its newline**
/// (`weaver-admin-operator-contract` section 8.2): an `open` padded to 4095
/// bytes and its newline opens, and one byte more is out of shape.
///
/// Perturbation: count the bound without the newline, and the longer opens.
#[test]
fn an_answer_is_at_most_4096_bytes_with_its_newline() {
    let open = OPEN.trim_end();
    for (length, opens) in [(ANSWER_LINE_MAX - 1, true), (ANSWER_LINE_MAX, false)] {
        let (ours, mut service) = UnixStream::pair().expect("a pair");
        let line = format!("{open}{}\n", " ".repeat(length - open.len()));
        service.write_all(line.as_bytes()).unwrap();
        let answered = exchange(
            ours,
            &alpha(),
            &REAL,
            Instant::now() + Duration::from_secs(5),
        );
        assert_eq!(answered.is_ok(), opens, "{length} bytes and the newline");
        if !opens {
            assert_eq!(answered.err(), Some(Unopened::OutOfShape));
        }
    }
}

#[test]
fn no_service_standing_refuses() {
    let dir = scratch("absent");
    let socket = dir.0.join("admin.sock");
    assert!(matches!(
        open_at(&socket, &alpha(), Duration::from_secs(10)),
        Err(Unopened::NoService(_))
    ));
    drop(UnixListener::bind(&socket).unwrap());
    assert!(matches!(
        open_at(&socket, &alpha(), Duration::from_secs(10)),
        Err(Unopened::NoService(_))
    ));
}

/// **The answer is bounded**: a service that takes the opening line and
/// answers nothing refuses at the bound, not after it, and one that closes
/// with no answer refuses at once.
///
/// Perturbation: drop the read timeout and the first case waits until the
/// stand-in lets go, past the bound.
#[test]
fn no_answer_within_the_bound_refuses() {
    let dir = scratch("silent");
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let (socket, service) = stand(&dir, move |_, stream| {
        let _ = release_rx.recv_timeout(Duration::from_secs(30));
        drop(stream);
    });
    let started = Instant::now();
    assert_eq!(
        open_at(&socket, &alpha(), Duration::from_millis(300)).err(),
        Some(Unopened::NoAnswer)
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "within the bound"
    );
    release_tx.send(()).unwrap();
    service.join().unwrap();

    let dir = scratch("closed");
    let (socket, service) = stand(&dir, |_, stream| drop(stream));
    assert_eq!(
        open_at(&socket, &alpha(), Duration::from_secs(10)).err(),
        Some(Unopened::NoAnswer)
    );
    service.join().unwrap();
}

/// **Nothing but `open` at this version, or `refused` with a word, is an
/// answer**: another version, a missing or malformed instance, a second
/// member, a `refused` with no word, a flow line, a line that is not JSON
/// and a line past the bound on its length are each out of shape.
#[test]
fn an_answer_out_of_shape_refuses() {
    let long = format!("\"{}\"", "x".repeat(ANSWER_LINE_MAX + 1));
    for line in [
        "{\"open\":{\"version\":10,\"instance\":\"0123456789abcdef\"}}".to_string(),
        "{\"open\":{\"version\":11}}".to_string(),
        "{\"open\":{\"version\":11,\"instance\":\"0123\"}}".to_string(),
        "{\"open\":{\"version\":11,\"instance\":\"0123456789abcdef\"},\"x\":1}".to_string(),
        "{\"refused\":{\"detail\":\"no word\"}}".to_string(),
        "{\"hold\":{}}".to_string(),
        "open".to_string(),
        long,
    ] {
        let dir = scratch("shape");
        let sent = line.clone();
        let (socket, service) = stand(&dir, move |_, mut stream| {
            let _ = stream.write_all(format!("{sent}\n").as_bytes());
        });
        assert_eq!(
            open_at(&socket, &alpha(), Duration::from_secs(10)).err(),
            Some(Unopened::OutOfShape),
            "{}",
            &line[..line.len().min(80)]
        );
        service.join().unwrap();
    }
}

/// **The connect is bounded**: a service that takes no connection, its
/// listen backlog full, refuses at the bound rather than holding the load
/// for ever.
///
/// Perturbation: connect with no send timeout and the dial waits until the
/// stand-in's listener goes.
#[test]
fn a_service_taking_no_connection_refuses_at_the_bound() {
    use nix::sys::socket::{
        AddressFamily, Backlog, SockFlag, SockType, UnixAddr, bind, listen, socket,
    };
    let dir = scratch("backlog");
    let path = dir.0.join("admin.sock");
    let listener = socket(
        AddressFamily::Unix,
        SockType::Stream,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .unwrap();
    bind(
        std::os::fd::AsRawFd::as_raw_fd(&listener),
        &UnixAddr::new(&path).unwrap(),
    )
    .unwrap();
    listen(&listener, Backlog::new(0).unwrap()).unwrap();
    // The backlog's one place taken, never accepted.
    let _queued = UnixStream::connect(&path).expect("the first is queued");
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let held = std::thread::spawn(move || {
        let _ = release_rx.recv_timeout(Duration::from_secs(30));
        drop(listener);
    });
    let started = Instant::now();
    let opened = open_at(&path, &alpha(), Duration::from_millis(300));
    let waited = started.elapsed();
    release_tx.send(()).unwrap();
    held.join().unwrap();
    assert_eq!(opened.err(), Some(Unopened::NoAnswer));
    assert!(
        waited < Duration::from_secs(5),
        "within the bound: {waited:?}"
    );
}

/// **A side run's intake is asked for by its own purpose at version 15**, and
/// an `open` at the real one's version is no answer to it.
///
/// Perturbations: ask for `intake`; judge the answer at version 11.
#[test]
fn a_side_intake_is_asked_for_by_its_own_purpose() {
    for (version, opens) in [(15, true), (11, false)] {
        let dir = scratch(&format!("side-{version}"));
        let (told, asked) = std::sync::mpsc::channel();
        let (socket, service) = stand(&dir, move |opening, mut stream| {
            told.send(opening).unwrap();
            stream
                .write_all(OPEN.replace("11", &version.to_string()).as_bytes())
                .unwrap();
        });
        let opened = open_for(&socket, &alpha(), &SIDE, Duration::from_secs(10));
        assert_eq!(opened.is_ok(), opens, "{version}");
        assert_eq!(
            asked.recv().unwrap(),
            "{\"weaver_admin\":{\"version\":15,\"purpose\":\"side-intake\",\"agent\":\"alpha\"}}\n"
        );
        service.join().unwrap();
    }
}
