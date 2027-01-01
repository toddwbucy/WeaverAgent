//! The service's tests, per `weaver-admin-operator-contract` section 8. **No
//! test reaches sudo**: the test-only constructor below sets the sudo path to
//! a stand-in script that records its argv and answers as each test arranges,
//! and the root program's path is a name the stand-in receives and never runs.
use super::*;
use std::io::BufRead;
use std::os::unix::fs::PermissionsExt;

#[path = "tests_keep.rs"]
mod keep;
#[path = "tests_replay.rs"]
mod replay;

const INSTANCE: &str = "0123456789abcdef";
const CLOCK_MS: u64 = 1_795_651_200_000;
/// The fake's configured `elapsed_ms` (section 8.15).
const ELAPSED_MS: u64 = 1840;

/// The service's own log, kept for the test to read.
#[derive(Clone, Default)]
struct SharedLog(Arc<Mutex<Vec<u8>>>);

impl Write for SharedLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl SharedLog {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl Service {
    /// **The test-only constructor**: the sudo path is the test's stand-in,
    /// the connector and the service are the test's own uid, the root's owner
    /// is that uid, the waits are short, and the ids and the clock count, so a
    /// transcript has one byte form.
    fn for_test(sudo: PathBuf, admin: PathBuf, base: PathBuf, log: SharedLog) -> Service {
        let uid = nix::unistd::getuid().as_raw();
        let next = AtomicUsize::new(0);
        Service {
            sudo,
            admin,
            base,
            root_owner: uid,
            connector_uid: uid,
            intake_uid: uid,
            ceiling: TEST_SIZES.default_ceiling,
            sizes: TEST_SIZES,
            changed: std::sync::Condvar::new(),
            stopping: AtomicBool::new(false),
            own_uid: uid,
            instance: INSTANCE.into(),
            timing: Timing {
                // The real one: a client that a busy machine holds back is not late.
                opening: super::PRODUCTION.opening,
                judge_cut: Duration::from_millis(1500),
                trace_from: Duration::from_millis(600),
                early_idle: Duration::from_millis(100),
                idle: Duration::from_millis(300),
                stop_wait: Duration::from_secs(1),
                intake_wait: Duration::from_secs(2),
                grant: Duration::from_millis(1500),
                frame: Duration::from_millis(600),
                send: Duration::from_millis(600),
                series: Duration::from_secs(5),
                feed: Duration::from_millis(600),
                log_tick: Duration::from_millis(20),
                log_stall: Duration::from_secs(1),
            },
            connections_bound: CONNECTIONS,
            log_send_buffer: None,
            intake_send_buffer: None,
            trace_send_buffer: None,
            control_send_buffer: None,
            ids: Box::new(move || Ok(format!("{:016x}", next.fetch_add(1, Ordering::SeqCst) + 1))),
            clock: Box::new(|| CLOCK_MS),
            elapsed: Box::new(|_| ELAPSED_MS),
            spawn: Box::new(spawn_thread),
            log: Mutex::new(Box::new(log)),
            agents: Mutex::new(HashMap::new()),
            connections: AtomicUsize::new(0),
        }
    }
}

/// The stand-in for sudo. A grant read (`-n -l <admin> <verb> <agent>`)
/// answers by the files `granted` (one verb a line, exit 0), `grant-<verb>`
/// (an exit code), `grant-early` (said on standard error before any sleep)
/// and `grant-sleep`, and exits 1 otherwise. A run (`-n
/// <admin> <verb> <agent>`) sources `run-<verb>` where it stands, and prints
/// a small object otherwise. Every call appends its argv to `argv`, each
/// argument followed by `|`.
const STAND_IN: &str = r#"#!/bin/sh
d='@DIR@'
for a in "$@"; do printf '%s|' "$a"; done >>"$d/argv"
echo >>"$d/argv"
if [ "$1" = -n ] && [ "$2" = -l ]; then
  if [ -e "$d/vanish" ]; then chmod 000 "$0"; fi
  if [ -e "$d/grant-early" ]; then cat "$d/grant-early" >&2; fi
  if [ -e "$d/grant-sleep" ]; then sleep "$(cat "$d/grant-sleep")"; fi
  if [ -e "$d/grant-$4" ]; then echo "the grant read of $4" >&2; exit "$(cat "$d/grant-$4")"; fi
  if grep -qx -- "$4" "$d/granted" 2>/dev/null; then echo "    $3 $4 $5"; exit 0; fi
  echo "Sorry, user may not run $4 on $5." >&2
  exit 1
fi
if [ -e "$d/run-$3" ]; then . "$d/run-$3"; fi
printf '{"verb":"%s","agent":"%s"}\n' "$3" "$4"
"#;

struct Fixture {
    dir: PathBuf,
    socket: PathBuf,
    admin: PathBuf,
    log: SharedLog,
    service: Arc<Service>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// **An executable is written by a child process** (#497): a description of
/// it held open for writing in this process could be inherited by another
/// test's fork and refuse its exec `ETXTBSY`.
fn write_executable(path: &Path, text: &str) {
    let staged = path.with_extension("staged");
    std::fs::write(&staged, text).unwrap();
    let status = Command::new("/bin/cp")
        .arg("--")
        .arg(&staged)
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_file(&staged).unwrap();
}

fn fixture(tag: &str) -> Fixture {
    fixture_with(tag, |_| {})
}

fn fixture_with(tag: &str, adjust: impl FnOnce(&mut Service)) -> Fixture {
    let dir =
        std::env::temp_dir().join(format!("weaver-admin-service-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stand_in = dir.join("stand-in");
    write_executable(
        &stand_in,
        &STAND_IN.replace("@DIR@", &dir.display().to_string()),
    );
    let base = dir.join("roots");
    let root = base.join("a1");
    let territory = dir.join("territory");
    let coordination = dir.join("coordination");
    for d in [
        &base,
        &root,
        &territory,
        &coordination.join("weaver.run").join("a1"),
    ] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    for (key, value) in [
        ("territory", &territory),
        ("coordination-root", &coordination),
    ] {
        let path = root.join(key);
        std::fs::write(&path, format!("{}\n", value.display())).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let log_file = territory.join("admin.log");
    std::fs::write(&log_file, "").unwrap();
    std::fs::set_permissions(&log_file, std::fs::Permissions::from_mode(0o640)).unwrap();
    let admin = dir.join("bin").join("weaver-admin");
    let log = SharedLog::default();
    let mut service = Service::for_test(stand_in, admin.clone(), base, log.clone());
    adjust(&mut service);
    let socket = dir.join("service.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let service = Arc::new(service);
    let serving = Arc::clone(&service);
    std::thread::spawn(move || serve(serving, listener));
    Fixture {
        dir,
        socket,
        admin,
        log,
        service,
    }
}

impl Fixture {
    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.dir.join(name), text).unwrap();
    }
    fn argv(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("argv"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
    fn admin(&self) -> String {
        self.admin.display().to_string()
    }
    /// The argv line of a grant read.
    fn read_line(&self, verb: &str) -> String {
        format!("-n|-l|{}|{verb}|a1|", self.admin())
    }
    /// The argv line of a run.
    fn run_line(&self, verb: &str) -> String {
        format!("-n|{}|{verb}|a1|", self.admin())
    }
    fn log_path(&self) -> PathBuf {
        self.dir.join("territory").join("admin.log")
    }
    fn append(&self, text: &str) {
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(self.log_path())
            .unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }
    fn client(&self) -> Client {
        let stream = UnixStream::connect(&self.socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let reader = std::io::BufReader::new(stream.try_clone().unwrap());
        Client { stream, reader }
    }
    /// A control connection opened at version 2, its `open` read.
    fn opened_v2(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v2("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":2,"instance":"{INSTANCE}"}}}}"#),
            "a version 2 opening is answered open at version 2"
        );
        client
    }
    /// A control connection opened at version 3, its `open` read.
    fn opened_v3(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v3("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":3,"instance":"{INSTANCE}"}}}}"#),
            "a version 3 opening is answered open at version 3"
        );
        client
    }
    /// A connection opened for `purpose`, its `open` read.
    fn opened(&self, purpose: &str) -> Client {
        let mut client = self.client();
        client.send(&opening(purpose, "a1"));
        assert_eq!(client.line(), open_line(), "the opening is answered open");
        client
    }
}

fn opening(purpose: &str, agent: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":1,"purpose":"{purpose}","agent":"{agent}"}}}}"#)
}

fn open_line() -> String {
    format!(r#"{{"open":{{"version":1,"instance":"{INSTANCE}"}}}}"#)
}

fn opening_v2(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":2,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

fn opening_v3(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":3,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

fn verb_ask(verb: &str) -> String {
    format!(
        r#"{{"verb":{{"verb":"{verb}","principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#
    )
}

const RUN_ASK: &str = r#"{"run":{}}"#;

struct Client {
    stream: UnixStream,
    reader: std::io::BufReader<UnixStream>,
}

impl Client {
    fn send(&mut self, line: &str) {
        self.stream
            .write_all(format!("{line}\n").as_bytes())
            .unwrap();
    }
    /// The next line of a feed, `idle` skipped: a test's tick is short, and
    /// an `idle` may fall between any two lines. Ten seconds of nothing but
    /// `idle` fail the test.
    fn fed(&mut self) -> String {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let line = self.line();
            if !line.starts_with(r#"{"idle":"#) {
                return line;
            }
            assert!(Instant::now() < until, "no line of the feed but idle");
        }
    }
    /// The next line, which stands before `until` and is no close: a wait for
    /// one line of many ends where the feed does, and where the line never comes.
    fn line_before(&mut self, until: Instant) -> String {
        let line = self.line();
        assert!(!line.is_empty(), "the feed closed");
        assert!(Instant::now() < until, "what is waited for never came");
        line
    }
    /// When the next line of the feed was read.
    fn fed_at(&mut self) -> Instant {
        self.fed();
        Instant::now()
    }
    /// The next line, without its newline, or "" at the close.
    fn line(&mut self) -> String {
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        line.trim_end_matches('\n').to_string()
    }
    /// True where the service closed with no further byte.
    fn closed(&mut self) -> bool {
        // A peer that closes with bytes of ours unread resets the connection
        // on Linux rather than ending it, so a reset with nothing read is a
        // close too.
        let mut rest = Vec::new();
        match self.reader.read_to_end(&mut rest) {
            Ok(_) => rest.is_empty(),
            Err(e) => e.kind() == std::io::ErrorKind::ConnectionReset && rest.is_empty(),
        }
    }
    /// Exactly `n` raw bytes, a frame's.
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut bytes = vec![0_u8; n];
        self.reader.read_exact(&mut bytes).unwrap();
        bytes
    }
    fn value(&mut self) -> Value {
        let line = self.line();
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("a line: {line:?}"))
    }
}

fn word(value: &Value) -> &str {
    value["refused"]["word"].as_str().unwrap_or("")
}

/// **One whole log message carrying what was written**: the line ends in its
/// newline, and its payload decodes to `wanted`, as `text` for a line that is
/// no object or as the object's member `member` otherwise.
fn assert_log_message(read: &str, member: &str, wanted: &str) {
    let body = read.strip_suffix('\n').unwrap_or_else(|| {
        panic!(
            "a message ends in its newline: {:?}",
            &read[..read.len().min(80)]
        )
    });
    let value: Value = serde_json::from_str(body)
        .unwrap_or_else(|_| panic!("a message is JSON: {:?}", &body[..body.len().min(80)]));
    let got = if member == "text" {
        &value["log"]["text"]
    } else {
        &value["log"]["line"][member]
    };
    assert_eq!(
        got.as_str(),
        Some(wanted),
        "the message carries the line written"
    );
}

/// Waits, a bounded while, for a condition another thread makes true.
fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A run script that waits for the test to release it, **for at most 30
/// seconds and only while the fixture stands**, so a test that fails before
/// its release leaves no stand-in waiting past it.
const WAIT_FOR_RELEASE: &str = "n=0; while [ ! -e \"$d/release\" ] && [ -d \"$d\" ] && [ $n -lt 1500 ]; do sleep 0.02; n=$((n+1)); done\n";

// ---------------------------------------------------------------------------
// Admission and the opening
// ---------------------------------------------------------------------------

/// **A peer of neither admitted uid reads no byte**, section 8.1, and the
/// service's own log names its uid. Perturbation: admit any uid and the open
/// answers.
#[test]
fn a_peer_of_another_uid_reads_no_byte_and_is_logged() {
    let uid = nix::unistd::getuid().as_raw();
    let fx = fixture_with("peer", |s| {
        s.connector_uid = uid.wrapping_add(1);
        s.intake_uid = uid.wrapping_add(1);
    });
    let mut client = fx.client();
    assert!(client.closed(), "a refused peer reads no byte");
    eventually("the uid is logged", || {
        fx.log
            .text()
            .contains(&format!(r#""event":"refused_peer","peer_uid":{uid}"#))
    });
}

/// **main names the limit once the service stands**, before it serves: the
/// `started` line is the operator's one read of the limit the unit set, so
/// `main` calls it right after the service is built, ahead of the stopper
/// thread and the accept loop. Perturbation: drop the call from `main` and
/// this fails.
#[test]
fn main_names_the_open_file_limit_before_it_serves() {
    let source = include_str!("../weaver-admin-service.rs");
    let main = &source[source.find("fn main()").expect("main")..];
    let built = main
        .find("let service = Arc::new(service);\n    service.started();\n")
        .expect("started follows the service's build");
    let stopper = main
        .find("std::thread::Builder::new()")
        .expect("the stopper");
    assert!(built < stopper);
    assert_eq!(source.matches("service.started();").count(), 1);
}

/// **The service names its open-file limit once at start**, both halves as
/// the process holds them, so a unit laid without `LimitNOFILE` shows in the
/// journal. Perturbation: record the soft limit as the hard one and the line
/// differs wherever the two differ, which the test makes so.
#[test]
fn the_start_names_the_open_file_limit() {
    let mut limit = nix::libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit and setrlimit read and write one rlimit.
    assert_eq!(
        unsafe { nix::libc::getrlimit(nix::libc::RLIMIT_NOFILE, &mut limit) },
        0
    );
    // **The two halves differ**, so a swap shows: where they stand equal the
    // soft one is lowered by one for the read, which is always permitted, and
    // put back after it. Where they differ already nothing is touched.
    let soft = if limit.rlim_cur == limit.rlim_max {
        limit.rlim_max - 1
    } else {
        limit.rlim_cur
    };
    let lowered = nix::libc::rlimit {
        rlim_cur: soft,
        rlim_max: limit.rlim_max,
    };
    // **Lowered for the read alone, and put back by a guard** (CodeRabbit on
    // #844): the limit is the process's, shared by every test running beside
    // this one, so it is lowered after the fixture is built, around the one
    // call that reads it, and a panic puts it back too.
    struct PutBack(Option<nix::libc::rlimit>);
    impl Drop for PutBack {
        fn drop(&mut self) {
            if let Some(limit) = self.0 {
                // SAFETY: setrlimit writes one rlimit.
                unsafe { nix::libc::setrlimit(nix::libc::RLIMIT_NOFILE, &limit) };
            }
        }
    }
    let fx = fixture("started");
    {
        let _put_back = PutBack((soft != limit.rlim_cur).then_some(limit));
        if soft != limit.rlim_cur {
            assert_eq!(
                unsafe { nix::libc::setrlimit(nix::libc::RLIMIT_NOFILE, &lowered) },
                0
            );
        }
        fx.service.started();
    }
    let text = fx.log.text();
    let hard = if limit.rlim_max == nix::libc::RLIM_INFINITY {
        "\"unlimited\"".to_string()
    } else {
        limit.rlim_max.to_string()
    };
    assert!(
        text.contains(&format!(
            r#""event":"started","nofile_soft":{soft},"nofile_hard":{hard}"#
        )),
        "{text}"
    );
}

/// **Each opening refusal of section 8.2**, with its word, and the list a
/// newer connector reads.
#[test]
fn the_opening_refusals_carry_their_words() {
    let fx = fixture("opening");
    let long = format!(
        r#"{{"weaver_admin":{{"version":1,"purpose":"control","agent":"{}"}}}}"#,
        "a".repeat(4100)
    );
    let cases: Vec<(String, &str)> = vec![
        ("not json".into(), "opening_malformed"),
        (
            r#"{"weaver_admin":{"version":1,"purpose":"control","agent":"a1"},"x":{}}"#.into(),
            "opening_malformed",
        ),
        (
            r#"{"weaver_admin":{"version":0,"purpose":"control","agent":"a1"}}"#.into(),
            "opening_malformed",
        ),
        (
            r#"{"weaver_admin":{"version":"1","purpose":"control","agent":"a1"}}"#.into(),
            "opening_malformed",
        ),
        (
            r#"{"weaver_admin":{"version":1,"purpose":"control"}}"#.into(),
            "opening_malformed",
        ),
        (long, "opening_malformed"),
        (
            r#"{"weaver_admin":{"version":12,"purpose":"control","agent":"a1"}}"#.into(),
            "version_unknown",
        ),
        (
            r#"{"weaver_admin":{"version":1,"purpose":"pairing","agent":"a1"}}"#.into(),
            "purpose_unknown",
        ),
        (opening("control", "admin"), "name_refused"),
        (opening("control", "a1-state"), "name_refused"),
        (opening("control", "a b"), "name_refused"),
    ];
    for (line, expected) in cases {
        let mut client = fx.client();
        let _ = client.stream.write_all(format!("{line}\n").as_bytes());
        let value = client.value();
        assert_eq!(word(&value), expected, "{line:.80}");
        assert!(client.closed(), "an opening refusal closes: {line:.80}");
        match expected {
            "version_unknown" => {
                assert_eq!(
                    value["refused"]["versions"],
                    serde_json::json!([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14])
                )
            }
            "purpose_unknown" => {
                assert_eq!(
                    value["refused"]["purposes"],
                    serde_json::json!(["control", "trace", "log"])
                )
            }
            _ => {}
        }
    }
    // A line that ends without its newline.
    let mut client = fx.client();
    client
        .stream
        .write_all(opening("control", "a1").as_bytes())
        .unwrap();
    client.stream.shutdown(std::net::Shutdown::Write).unwrap();
    assert_eq!(word(&client.value()), "opening_malformed");
}

/// **No line within the wait is late**, section 8.2. Perturbation: wait
/// without bound and the read times out instead.
#[test]
fn an_opening_that_does_not_arrive_is_late() {
    let fx = fixture_with("late", |s| s.timing.opening = Duration::from_millis(600));
    let mut client = fx.client();
    let started = Instant::now();
    assert_eq!(word(&client.value()), "opening_late");
    assert!(started.elapsed() < Duration::from_secs(5));
}

/// **At most 8 control connections stand for an agent**, section 8.1, and a
/// closed one frees its place.
#[test]
fn a_ninth_control_connection_is_full_and_a_closed_one_frees_its_place() {
    let fx = fixture("eight");
    let mut held: Vec<Client> = (0..8).map(|_| fx.opened("control")).collect();
    let mut ninth = fx.client();
    ninth.send(&opening("control", "a1"));
    assert_eq!(word(&ninth.value()), "full");
    assert!(ninth.closed());
    drop(held.pop());
    eventually("a place is freed", || {
        let mut client = fx.client();
        client.send(&opening("control", "a1"));
        client.line() == open_line()
    });
}

/// **Past the service's bound, `full` is sent before the opening is read**,
/// section 8.2's table.
#[test]
fn past_the_service_bound_full_comes_before_the_opening() {
    let fx = fixture_with("bound", |s| s.connections_bound = 2);
    let _a = fx.client();
    let _b = fx.client();
    let mut third = fx.client();
    assert_eq!(word(&third.value()), "full");
}

// ---------------------------------------------------------------------------
// The grants
// ---------------------------------------------------------------------------

/// **The grants name the granted verbs in the list's order**, each read with
/// `sudo -n -l` on its fixed line, section 8.3.
#[test]
fn the_grants_name_the_granted_in_the_lists_order() {
    let fx = fixture("grants");
    fx.put("granted", "restore\nshow\nload\n");
    let mut client = fx.opened("control");
    client.send(r#"{"grants":{}}"#);
    assert_eq!(
        client.line(),
        r#"{"grants":{"verbs":["show","load","restore"]}}"#
    );
    let reads: Vec<String> = VERBS.iter().map(|v| fx.read_line(v)).collect();
    assert_eq!(fx.argv(), reads, "eight reads, one per verb, in order");
    assert!(
        fx.log
            .text()
            .contains("Sorry, user may not run stop on a1."),
        "sudo's stderr is kept"
    );
}

/// **A read that does not answer is not a guess**, section 8.3: an exit
/// other than 0 or 1, or the eight not read within the wait.
#[test]
fn a_grant_read_that_does_not_answer_refuses_grants_unread() {
    let fx = fixture("grants-unread");
    fx.put("granted", "show\n");
    fx.put("grant-stop", "2");
    let mut client = fx.opened("control");
    client.send(r#"{"grants":{}}"#);
    assert_eq!(word(&client.value()), "grants_unread");
    std::fs::remove_file(fx.dir.join("grant-stop")).unwrap();
    fx.put("grant-sleep", "5");
    client.send(r#"{"grants":{}}"#);
    let started = Instant::now();
    assert_eq!(
        word(&client.value()),
        "grants_unread",
        "the connection stands"
    );
    assert!(started.elapsed() < Duration::from_secs(4));
}

/// **A late read keeps what sudo said** (section 8.4: the service's own log
/// keeps sudo's standard error for every read that did not answer granted).
/// Perturbation: keep nothing on a late read and the log's line is empty.
#[test]
fn a_late_grant_read_keeps_what_sudo_said() {
    let fx = fixture("late-stderr");
    fx.put("grant-early", "sudo: a lookup is slow\n");
    fx.put("grant-sleep", "5");
    let mut client = fx.opened("control");
    client.send(r#"{"grants":{}}"#);
    assert_eq!(word(&client.value()), "grants_unread");
    let log = fx.log.text();
    let late = log
        .lines()
        .find(|l| l.contains(r#""event":"grant_read""#) && l.contains(r#""exit":"late""#))
        .unwrap_or_else(|| panic!("a late read is logged: {log}"));
    assert!(late.contains("a lookup is slow"), "{late}");
}

/// **A name of no agent leaves nothing in the map**: its control connection
/// is answered, and no entry stands after it. An agent that exists keeps its
/// entry. Perturbation: make an entry for every name and `a2` stands.
#[test]
fn a_name_of_no_agent_leaves_nothing_behind() {
    let fx = fixture("no-agent");
    let mut client = fx.client();
    client.send(&opening("control", "a2"));
    assert_eq!(client.line(), open_line());
    client.send(RUN_ASK);
    assert_eq!(
        client.line(),
        format!(r#"{{"run":{{"instance":"{INSTANCE}","standing":[],"ended":null}}}}"#)
    );
    client.send(r#"{"grants":{}}"#);
    assert_eq!(client.line(), r#"{"grants":{"verbs":[]}}"#);
    drop(client);
    let mut known = fx.opened("control");
    known.send(RUN_ASK);
    let _ = known.line();
    let agents = fx.service.agents.lock().unwrap();
    assert!(
        !agents.contains_key("a2"),
        "no entry for a name of no agent"
    );
    assert!(
        agents.contains_key("a1"),
        "an agent that exists keeps its entry"
    );
}

// ---------------------------------------------------------------------------
// A verb
// ---------------------------------------------------------------------------

/// **The connection's own state is read before a run is taken** (section
/// 8.4, S4): the connector closes while the grant is being read, and with
/// the control thread's flag still unset, the root program is not started.
/// A connection that stands starts its run. Perturbation: read the flag
/// alone and the closed connection's run starts.
#[test]
fn a_close_the_flag_has_not_seen_starts_nothing() {
    let fx = fixture("close-unseen");
    fx.put("granted", "load\n");
    fx.put("grant-sleep", "0.4");
    let principal = r#"{"kind":"person","person_id":"pe-0123456789abcdef"}"#;
    let closed = AtomicBool::new(false);
    let (watch, connector) = UnixStream::pair().unwrap();
    let read_line = fx.read_line("load");
    let argv = fx.dir.join("argv");
    let closer = std::thread::spawn(move || {
        // The close comes once the read is made and before it answers.
        let until = Instant::now() + Duration::from_secs(10);
        while !std::fs::read_to_string(&argv).is_ok_and(|t| t.contains(&read_line)) {
            assert!(Instant::now() < until, "the read was made");
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(connector);
    });
    let (tx, rx) = mpsc::channel();
    fx.service.verb(
        "a1",
        "load",
        principal,
        Instant::now(),
        (&closed, watch),
        Input::None,
        VERSION,
        &tx,
    );
    closer.join().unwrap();
    assert!(!fx.argv().contains(&fx.run_line("load")), "nothing started");
    assert!(rx.try_recv().is_err(), "no line for a closed connection");
    std::fs::remove_file(fx.dir.join("grant-sleep")).unwrap();
    let (watch, _connector) = UnixStream::pair().unwrap();
    let (tx, _rx) = mpsc::channel();
    fx.service.verb(
        "a1",
        "load",
        principal,
        Instant::now(),
        (&closed, watch),
        Input::None,
        VERSION,
        &tx,
    );
    assert!(
        fx.argv().contains(&fx.run_line("load")),
        "a standing connection's run starts"
    );
}

/// **The service checks the grant itself on every run-this-verb request**,
/// the operator's first condition and section 8.4: a grant removed after a
/// grants answer is refused at the verb, the read is made in the request on
/// the exact fixed line, and nothing runs. Perturbation: answer the verb from
/// the grants answer, or skip the read, and the removed grant runs.
#[test]
fn the_grant_is_read_in_every_verb_request() {
    let fx = fixture("grant-per-request");
    fx.put("granted", "load\n");
    let mut client = fx.opened("control");
    client.send(r#"{"grants":{}}"#);
    assert_eq!(client.line(), r#"{"grants":{"verbs":["load"]}}"#);
    fx.put("granted", "");
    client.send(&verb_ask("load"));
    let refused = client.value();
    assert_eq!(word(&refused), "not_granted");
    let argv = fx.argv();
    assert_eq!(
        argv.last(),
        Some(&fx.read_line("load")),
        "the verb's own read, after the ask"
    );
    assert!(!argv.contains(&fx.run_line("load")), "nothing ran");
    fx.put("granted", "load\n");
    client.send(&verb_ask("load"));
    assert_eq!(client.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    assert_eq!(word(&client.value()), "", "the run's final line");
    let argv = fx.argv();
    assert_eq!(
        &argv[argv.len() - 2..],
        [fx.read_line("load"), fx.run_line("load")]
    );
}

/// **A grant read that does not answer runs nothing**: an exit other than
/// 0 or 1, and a read past the wait.
#[test]
fn a_verb_whose_grant_is_unread_runs_nothing() {
    let fx = fixture("grant-unread");
    fx.put("grant-load", "2");
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(word(&client.value()), "grant_unread");
    std::fs::remove_file(fx.dir.join("grant-load")).unwrap();
    fx.put("granted", "load\n");
    fx.put("grant-sleep", "5");
    client.send(&verb_ask("load"));
    assert_eq!(word(&client.value()), "grant_unread");
    assert!(!fx.argv().contains(&fx.run_line("load")));
}

/// **A verb runs its fixed line and carries the root program's object as it
/// printed it**, section 8.4: `started`, then `ran` with the object's member
/// order and number text kept, its standard error, and the principal in no
/// argument (S3) and in the service's own log. Perturbation: re-render the
/// object through a map and the member order changes.
#[test]
fn a_verb_carries_the_root_programs_object_untouched() {
    let fx = fixture("ran");
    fx.put("granted", "load\n");
    fx.put(
        "run-load",
        "printf '{\"z\": 1.50, \"a\": [1, 2], \"s\": \"x y\"}\\n'; echo warn >&2; exit 1\n",
    );
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(client.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    assert_eq!(
        client.line(),
        r#"{"ran":{"run":"0000000000000001","verb":"load","exit_code":1,"answer":{"z":1.50,"a":[1,2],"s":"x y"},"stderr":"warn\n","stderr_cut":false}}"#
    );
    assert!(
        fx.argv().iter().all(|l| !l.contains("pe-")),
        "the principal reaches no argument"
    );
    assert!(
        fx.log.text().contains(r#""principal":{"kind":"person","person_id":"pe-0123456789abcdef"},"outcome":"ran, exit 1""#),
        "the principal is in the service's own log: {}",
        fx.log.text()
    );
}

/// **Every other end is a `fault`**, and standard error past 16 KiB is cut.
#[test]
fn a_root_program_that_ends_any_other_way_is_a_fault() {
    let fx = fixture("fault");
    fx.put("granted", "load\n");
    let cases = [
        ("exit 2\n", "the root program exited 2"),
        (
            "printf '{} {}'; exit 0\n",
            "its standard output carries more than one value",
        ),
        ("exit 0\n", "its standard output carries no object"),
        (
            "printf '[1]'; exit 0\n",
            "its standard output carries no object",
        ),
        (
            "printf '{\"a\":\"'; head -c 70000 /dev/zero | tr '\\0' a; printf '\"}'; exit 0\n",
            "its standard output is past 64 KiB",
        ),
        (
            "printf '{\"a\":\"\\377\"}'; exit 0\n",
            "its standard output is not UTF-8",
        ),
        ("kill -9 $$\n", "the root program ended by signal 9"),
    ];
    let mut client = fx.opened("control");
    for (n, (script, detail)) in cases.iter().enumerate() {
        fx.put("run-load", script);
        client.send(&verb_ask("load"));
        let id = format!("{:016x}", n + 1);
        assert_eq!(client.line(), format!(r#"{{"started":{{"run":"{id}"}}}}"#));
        assert_eq!(
            client.line(),
            format!(r#"{{"fault":{{"run":"{id}","verb":"load","detail":"{detail}"}}}}"#),
            "{script}"
        );
    }
    fx.put("run-load", "head -c 20000 /dev/zero | tr '\\0' e >&2\n");
    client.send(&verb_ask("load"));
    let _ = client.line();
    let ran = client.value();
    assert_eq!(ran["ran"]["stderr"].as_str().unwrap().len(), STDERR_KEPT);
    assert_eq!(ran["ran"]["stderr_cut"], Value::Bool(true));
}

/// **What stands and what closes**, section 8.2: an unknown ask and an
/// unknown verb stand, a principal of another shape, an ask naming `length`,
/// a line that does not parse and one past 4096 bytes close.
#[test]
fn ask_refusals_that_stand_and_that_close() {
    let fx = fixture("asks");
    let mut client = fx.opened("control");
    client.send(r#"{"pairing":{}}"#);
    assert_eq!(word(&client.value()), "ask_unknown");
    client.send(&verb_ask("reboot"));
    assert_eq!(word(&client.value()), "verb_unknown");
    client.send(RUN_ASK);
    assert!(client.value().get("run").is_some(), "the connection stood");
    for line in [
        r#"{"verb":{"verb":"load","principal":{"kind":"person","person_id":"pe-0123456789ABCDEF"}}}"#.to_string(),
        r#"{"verb":{"verb":"load","principal":{"kind":"server","extra":1}}}"#.to_string(),
        r#"{"grants":{"length":10,"sha256":"00"}}"#.to_string(),
        "{".to_string(),
        format!(r#"{{"run":{{"pad":"{}"}}}}"#, "p".repeat(4100)),
    ] {
        let mut client = fx.opened("control");
        client.send(&line);
        assert_eq!(word(&client.value()), "ask_malformed", "{line:.80}");
        assert!(client.closed(), "{line:.80}");
    }
    assert!(fx.argv().is_empty(), "no refusal read a grant");
}

/// **Two asks in turn on one control connection**, as the connector asks a
/// baseline `run` before its verb: each answered in turn, and the `run` after
/// names the verb's end.
#[test]
fn two_asks_in_turn_on_one_connection() {
    let fx = fixture("in-turn");
    fx.put("granted", "unload\n");
    let mut client = fx.opened("control");
    client.send(RUN_ASK);
    assert_eq!(
        client.line(),
        format!(r#"{{"run":{{"instance":"{INSTANCE}","standing":[],"ended":null}}}}"#)
    );
    client.send(&verb_ask("unload"));
    assert_eq!(client.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    let ran = client.line();
    client.send(RUN_ASK);
    assert_eq!(
        client.line(),
        format!(r#"{{"run":{{"instance":"{INSTANCE}","standing":[],"ended":{ran}}}}}"#)
    );
}

/// **A line while an ask is outstanding closes the connection, and the run
/// goes on**, sections 8.4 and 8.8.
#[test]
fn a_line_while_outstanding_closes_and_the_run_goes_on() {
    let fx = fixture("outstanding");
    fx.put("granted", "load\n");
    fx.put("run-load", WAIT_FOR_RELEASE);
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(client.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    client.send(RUN_ASK);
    assert_eq!(word(&client.value()), "ask_outstanding");
    assert!(client.closed());
    let mut other = fx.opened("control");
    other.send(RUN_ASK);
    assert_eq!(
        other.line(),
        format!(
            r#"{{"run":{{"instance":"{INSTANCE}","standing":[{{"run":"0000000000000001","verb":"load","started_ms":{CLOCK_MS}}}],"ended":null}}}}"#
        )
    );
    fx.put("release", "");
    eventually("the run ends and is kept", || {
        other.send(RUN_ASK);
        other.value()["run"]["ended"]["ran"]["run"] == "0000000000000001"
    });
}

/// **A close before the grant's read answers starts nothing** (S4).
/// Perturbation: drop the check after the read and the run starts.
#[test]
fn a_close_before_the_grant_answers_starts_nothing() {
    let fx = fixture("close-early");
    fx.put("granted", "load\n");
    fx.put("grant-sleep", "0.4");
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    drop(client);
    eventually("the read was made", || {
        fx.argv().contains(&fx.read_line("load"))
    });
    std::thread::sleep(Duration::from_millis(900));
    assert!(!fx.argv().contains(&fx.run_line("load")), "nothing started");
    let mut other = fx.opened("control");
    other.send(RUN_ASK);
    assert_eq!(
        other.line(),
        format!(r#"{{"run":{{"instance":"{INSTANCE}","standing":[],"ended":null}}}}"#)
    );
}

/// **One run at a time, with the two overlaps** (section 8.4, machine A): a
/// verb beside a run is `busy` naming it, a `show` starts beside anything
/// and is never listed or kept, a `force-unload` starts beside an `unload`,
/// and a third is `busy` naming the `unload`. Perturbation: admit every run
/// and the load starts.
#[test]
fn one_run_at_a_time_with_the_two_overlaps() {
    let fx = fixture("busy");
    fx.put("granted", "show\nload\nunload\nforce-unload\nstop\n");
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut first = fx.opened("control");
    first.send(&verb_ask("unload"));
    assert_eq!(first.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    let mut second = fx.opened("control");
    second.send(&verb_ask("load"));
    assert_eq!(
        second.line(),
        r#"{"refused":{"word":"busy","detail":"another run of the agent stands","run":"0000000000000001"}}"#
    );
    second.send(&verb_ask("show"));
    assert_eq!(second.line(), r#"{"started":{"run":"0000000000000002"}}"#);
    assert!(second.value().get("ran").is_some(), "a show runs beside");
    second.send(&verb_ask("force-unload"));
    assert_eq!(second.line(), r#"{"started":{"run":"0000000000000003"}}"#);
    let forced = second.line();
    let mut third = fx.opened("control");
    third.send(&verb_ask("stop"));
    assert_eq!(third.value()["refused"]["run"], "0000000000000001");
    third.send(RUN_ASK);
    assert_eq!(
        third.line(),
        format!(
            r#"{{"run":{{"instance":"{INSTANCE}","standing":[{{"run":"0000000000000001","verb":"unload","started_ms":{CLOCK_MS}}}],"ended":{forced}}}}}"#
        ),
        "the force-unload ended and is kept, the show never"
    );
    fx.put("release", "");
    let ran = first.line();
    third.send(RUN_ASK);
    assert_eq!(
        third.line(),
        format!(r#"{{"run":{{"instance":"{INSTANCE}","standing":[],"ended":{ran}}}}}"#)
    );
}

/// **A root program that cannot be started is `not_started`**, and the run
/// leaves `standing` with nothing kept as `ended`.
#[test]
fn a_root_program_that_does_not_start_is_not_started() {
    let fx = fixture("not-started");
    fx.put("granted", "load\n");
    fx.put("vanish", "");
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(word(&client.value()), "not_started");
    client.send(RUN_ASK);
    assert_eq!(
        client.line(),
        format!(r#"{{"run":{{"instance":"{INSTANCE}","standing":[],"ended":null}}}}"#)
    );
    assert!(fx.log.text().contains(r#""outcome":"not_started""#));
}

/// **A run goes on when its connection closes**, and a `run` on a new
/// connection names it standing and then ended (S4).
#[test]
fn a_run_goes_on_after_its_connection_closes() {
    let fx = fixture("goes-on");
    fx.put("granted", "load\n");
    fx.put("run-load", WAIT_FOR_RELEASE);
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(client.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    drop(client);
    let mut other = fx.opened("control");
    other.send(RUN_ASK);
    assert_eq!(
        other.value()["run"]["standing"][0]["run"],
        "0000000000000001"
    );
    fx.put("release", "");
    eventually("ended names it", || {
        other.send(RUN_ASK);
        other.value()["run"]["ended"]["ran"]["answer"]["verb"] == "load"
    });
}

/// **A descendant holding the root program's output does not hold its
/// answer**: the object it printed before its exit is carried.
#[test]
fn a_descendant_holding_the_pipes_does_not_hold_the_answer() {
    let fx = fixture("descendant");
    fx.put("granted", "load\n");
    fx.put("run-load", "sleep 30 &\n");
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    let _ = client.line();
    let started = Instant::now();
    assert!(client.value().get("ran").is_some());
    assert!(started.elapsed() < Duration::from_secs(5));
}

// ---------------------------------------------------------------------------
// The trace's feed (version 11)
// ---------------------------------------------------------------------------

/// The test's buffer numbers: the contract's, in kilobytes for mebibytes, so
/// a test fills a buffer with a few dozen lines.
const TEST_SIZES: feed::Sizes = feed::Sizes {
    floor: 32 * 1024,
    top: 1024 * 1024,
    default_ceiling: 64 * 1024,
    reserve: 8 * 1024,
    line: 16 * 1024,
    own: 8 * 1024,
};

fn opening_v11(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":11,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

fn open_v11() -> String {
    format!(r#"{{"open":{{"version":11,"instance":"{INSTANCE}"}}}}"#)
}

/// A line's hash as the next line's `prev`: the sha256 of its bytes.
fn hash(line: &str) -> String {
    sha(line.as_bytes())
}

impl Fixture {
    /// A run's intake opened as root opens it, its `open` read: the worker's
    /// side of the socket.
    fn intake(&self) -> Client {
        let mut worker = self.client();
        worker.send(&opening_v11("intake"));
        assert_eq!(worker.line(), open_v11(), "the intake is answered open");
        // `open` is sent outside the lock, and the run's line follows it.
        eventually("the run stands", || self.seen().intake);
        worker
    }
    /// A trace connection at version 11, its `open` read and `from` sent.
    fn feed_from(&self, n: u64) -> Client {
        let mut feed = self.client();
        feed.send(&opening_v11("trace"));
        assert_eq!(feed.line(), open_v11(), "the trace is answered open");
        feed.send(&format!(r#"{{"from":{{"n":{n}}}}}"#));
        feed
    }
    /// A control connection at version 11, its `open` read.
    fn control_v11(&self) -> Client {
        let mut control = self.client();
        control.send(&opening_v11("control"));
        assert_eq!(control.line(), open_v11());
        control
    }
    fn seen(&self) -> feed::Seen {
        self.service.seen("a1")
    }
}

/// A feed whose line of 15,000 bytes is half written: its connection, which
/// has read none of it and has said `taken` for it, and the line's number.
fn taken_half_written(name: &str) -> (Fixture, Client, Client, u64) {
    let fx = fixture_with(name, |service| {
        service.trace_send_buffer = Some(4096);
        service.timing.send = Duration::from_secs(3);
    });
    let mut worker = fx.intake();
    let n = fx.seen().next;
    worker.send(&padded(0, 15_000));
    eventually("the line is numbered", || fx.seen().next == n + 1);
    let mut feed = fx.feed_from(n);
    std::thread::sleep(Duration::from_millis(300));
    feed.send(&format!(r#"{{"taken":{{"n":{n}}}}}"#));
    std::thread::sleep(Duration::from_millis(300));
    (fx, worker, feed, n)
}

/// **A `taken` for a line half written keeps the line where its write fails**
/// (section 8.5.3, #863). Perturbation: apply it at once, and the next
/// connection reads `gone`.
#[test]
fn a_taken_for_a_line_half_written_keeps_it() {
    let (fx, _worker, feed, n) = taken_half_written("taken-half-written");
    assert!(fx.seen().held_bytes > 15_000, "the line is held yet");
    feed.stream.shutdown(std::net::Shutdown::Both).unwrap();
    let first = fx.feed_from(n).fed();
    assert!(
        first.starts_with(&format!(r#"{{"n":{n},"#)),
        "the unfinished line is gone: {:?}",
        &first[..first.len().min(80)]
    );
}

/// **And frees it once the line is written whole**, with no second `taken`.
/// Perturbation: drop the `taken` that waits, and the line stays held.
#[test]
fn a_taken_that_waited_frees_its_line_once_it_is_whole() {
    let (fx, _worker, mut feed, n) = taken_half_written("taken-waited");
    let line = feed.fed();
    assert!(line.starts_with(&format!(r#"{{"n":{n},"#)));
    eventually("the line is let go", || fx.seen().held_bytes == 0);
}

/// A worker's line of `n` bytes, one JSON object.
fn padded(i: usize, n: usize) -> String {
    let head = format!(r#"{{"e":{i},"pad":""#);
    format!("{head}{}\"}}", "x".repeat(n - head.len() - 2))
}

/// **Every line is numbered and chained** (section 8.5.1): `n` from 1 with
/// no number skipped, `prev` the sha256 of the line before as sent, line 1's
/// 64 zeros; the feed's line, the run's, the worker's object byte for byte,
/// anything else `malformed` with its length and digest, and the run's `end`
/// where the worker's end closes. Perturbation: hash a line with its newline,
/// and every `prev` after line 1 differs.
#[test]
fn the_feed_numbers_and_chains_every_line() {
    let fx = fixture("feed-chain");
    let mut worker = fx.intake();
    let event = r#"{"kind":"load", "seq" :1}"#;
    worker.send(event);
    worker.send("not an object");
    worker.send("[1,2]");
    let mut feed = fx.feed_from(1);
    let lines: Vec<String> = (0..5).map(|_| feed.fed()).collect();
    let mut prev = "0".repeat(64);
    for (i, line) in lines.iter().enumerate() {
        let value: Value = serde_json::from_str(line).unwrap();
        assert_eq!(
            value["n"],
            (i + 1) as u64,
            "line {} is numbered {}",
            i + 1,
            i + 1
        );
        assert_eq!(
            value["prev"],
            prev.as_str(),
            "line {} chains to the one before",
            i + 1
        );
        prev = hash(line);
    }
    assert_eq!(
        lines[0],
        format!(
            r#"{{"n":1,"prev":"{}","feed":{{"agent":"a1","instance":"{INSTANCE}"}}}}"#,
            "0".repeat(64)
        )
    );
    assert_eq!(
        lines[1],
        format!(
            r#"{{"n":2,"prev":"{}","run":{{"started":"2026-11-26T00:00:00Z","on_full":"hold","buffer":65536}}}}"#,
            hash(&lines[0])
        ),
        "the run's line names its start, its setting and its size"
    );
    assert_eq!(
        lines[2],
        format!(r#"{{"n":3,"prev":"{}","event":{event}}}"#, hash(&lines[1])),
        "the worker's object is carried byte for byte"
    );
    assert_eq!(
        lines[3],
        format!(
            r#"{{"n":4,"prev":"{}","malformed":{{"bytes":13,"sha256":"{}"}}}}"#,
            hash(&lines[2]),
            sha(b"not an object")
        )
    );
    assert_eq!(
        lines[4],
        format!(
            r#"{{"n":5,"prev":"{}","malformed":{{"bytes":5,"sha256":"{}"}}}}"#,
            hash(&lines[3]),
            sha(b"[1,2]")
        ),
        "an array is not one object"
    );
    drop(worker);
    assert_eq!(
        feed.fed(),
        format!(
            r#"{{"n":6,"prev":"{}","end":{{"reason":"closed"}}}}"#,
            hash(&lines[4])
        ),
        "the worker's close ends the run"
    );
}

/// **A line past the limit is carried as its length and digest** (section
/// 8.5.1), and a line at the limit whole. Perturbation: keep the line past
/// the limit, and it is carried as an event.
#[test]
fn a_line_past_the_limit_is_its_length_and_digest() {
    let fx = fixture("feed-limit");
    let mut worker = fx.intake();
    let at = padded(1, TEST_SIZES.line);
    let past = padded(2, TEST_SIZES.line + 1);
    worker.send(&at);
    worker.send(&past);
    let mut feed = fx.feed_from(3);
    let whole = feed.fed();
    assert!(
        whole.ends_with(&format!(r#","event":{at}}}"#)),
        "a line at the limit is carried"
    );
    assert_eq!(
        feed.value()["malformed"],
        serde_json::json!({"bytes": TEST_SIZES.line + 1, "sha256": sha(past.as_bytes())}),
        "a line past it is its length and digest"
    );
}

/// **A line taken is freed, and a later connection finds it gone** (section
/// 8.5.3): `taken` lets go of every line through its number, the agent's and
/// not the connection's, so a newer connection asking from 1 reads `gone`
/// naming the oldest line held, then that line, the same bytes. The newer
/// connection closes the older. Perturbation: free nothing at a `taken`, and
/// the later connection reads line 1 again.
#[test]
fn a_line_taken_is_freed_and_a_later_connection_finds_it_gone() {
    let fx = fixture("feed-catch");
    let mut worker = fx.intake();
    worker.send(r#"{"e":1}"#);
    worker.send(r#"{"e":2}"#);
    let mut feed = fx.feed_from(1);
    let first: Vec<String> = (0..4).map(|_| feed.fed()).collect();
    let before = fx.seen().held_bytes;
    let freed: u64 = first[..3].iter().map(|l| l.len() as u64 + 1).sum();
    feed.send(r#"{"taken":{"n":3}}"#);
    eventually("the lines through 3 are freed", || {
        fx.seen().held_bytes == before - freed
    });
    // A taken at or below the last taken changes nothing.
    feed.send(r#"{"taken":{"n":2}}"#);
    let mut later = fx.feed_from(1);
    assert_eq!(later.fed(), r#"{"gone":{"oldest":4}}"#);
    assert_eq!(later.fed(), first[3], "the line held, the same bytes");
    assert!(feed.closed(), "the newer connection closed the older");
    assert_eq!(fx.seen().held_bytes, before - freed);
    later.send(r#"{"taken":{"n":4}}"#);
    eventually("every line is freed", || fx.seen().held_bytes == 0);
}

/// **A `from` again sends the lines still held again** (section 8.5.3), the
/// same bytes, from the number named. Perturbation: read a later `from` as
/// malformed, and the connection is refused.
#[test]
fn a_from_again_sends_the_lines_held_again_byte_for_byte() {
    let fx = fixture("feed-resend");
    let mut worker = fx.intake();
    worker.send(r#"{"e":1}"#);
    worker.send(r#"{"e":2}"#);
    let mut feed = fx.feed_from(1);
    let first: Vec<String> = (0..4).map(|_| feed.fed()).collect();
    feed.send(r#"{"from":{"n":2}}"#);
    let again: Vec<String> = (0..3).map(|_| feed.fed()).collect();
    assert_eq!(again, first[1..], "lines 2 to 4 again, byte for byte");
    worker.send(r#"{"e":3}"#);
    let next: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(next["n"], 5, "and then the next line as it is numbered");
}

/// **`hold` at the mark, `go` at half, and no read while full** (section
/// 8.5.2): past the buffer less the reserve the worker reads `hold`; at a
/// full buffer the service reads no further line, so the feed stops short of
/// the lines written and holds no more than the buffer; once the connector
/// takes what is held, the worker reads `go` and every line arrives, none
/// lost. Perturbation: never send `hold`, and the worker reads nothing.
#[test]
fn hold_at_the_mark_go_at_half_and_no_read_while_full() {
    let fx = fixture("feed-hold");
    let mut worker = fx.intake();
    worker
        .stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let written = 80;
    for i in 0..written {
        worker.send(&padded(i, 1000));
    }
    assert_eq!(
        worker.line(),
        r#"{"hold":{}}"#,
        "the worker is held past the mark"
    );
    let size = TEST_SIZES.default_ceiling;
    eventually("the buffer fills", || fx.seen().held_bytes > size - 1200);
    let stalled = fx.seen();
    std::thread::sleep(Duration::from_millis(300));
    let still = fx.seen();
    assert_eq!(
        still.next, stalled.next,
        "no line is read while the buffer is full"
    );
    assert!(
        still.held_bytes <= size,
        "the buffer holds no more than its size"
    );
    assert!(
        still.next < 3 + written as u64,
        "the feed stops short of the lines written"
    );
    let mut feed = fx.feed_from(1);
    let mut last = 0;
    let mut events = 0;
    while events < written {
        let value: Value = serde_json::from_str(&feed.fed()).unwrap();
        last = value["n"].as_u64().unwrap();
        if value.get("event").is_some() {
            assert_eq!(value["event"]["e"], events, "every line, in order");
            events += 1;
        }
        feed.send(&format!(r#"{{"taken":{{"n":{last}}}}}"#));
    }
    assert_eq!(worker.line(), r#"{"go":{}}"#, "the worker goes on at half");
    assert_eq!(last, 2 + written as u64, "every line arrives, none lost");
}

/// **`mark_gap` drops what does not fit and marks the gap** (section
/// 8.5.2): the worker is never held, the feed holds no more than the buffer,
/// and once room returns the next line kept follows one `gap` line naming
/// the lines dropped and their bytes. Perturbations: write no `gap` line,
/// and the next line follows none; read `mark_gap` as `hold`, and the worker
/// is held.
#[test]
fn mark_gap_drops_what_does_not_fit_and_marks_the_gap() {
    let fx = fixture("feed-gap");
    let mut control = fx.control_v11();
    control.send(r#"{"trace_full":{"on_full":"mark_gap"}}"#);
    assert_eq!(
        control.line(),
        r#"{"trace_full":{"on_full":"mark_gap","buffer":65536,"ceiling":65536}}"#
    );
    let mut worker = fx.intake();
    let written = 80;
    for i in 0..written {
        worker.send(&padded(i, 1000));
    }
    eventually("every line is kept or dropped", || {
        let seen = fx.seen();
        seen.next - 3 + seen.dropped == written as u64
    });
    let seen = fx.seen();
    assert!(seen.dropped > 0, "lines are dropped");
    assert!(seen.held_bytes <= TEST_SIZES.default_ceiling);
    worker.stream.set_nonblocking(true).unwrap();
    let mut byte = [0_u8; 1];
    assert!(
        matches!(worker.stream.read(&mut byte), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "the worker is never held"
    );
    worker.stream.set_nonblocking(false).unwrap();
    let mut feed = fx.feed_from(1);
    let run: Value = serde_json::from_str(&{
        let _ = feed.fed();
        feed.fed()
    })
    .unwrap();
    assert_eq!(
        run["run"]["on_full"], "mark_gap",
        "the run names its setting"
    );
    let last = seen.next - 1;
    for _ in 3..=last {
        let _ = feed.fed();
    }
    feed.send(&format!(r#"{{"taken":{{"n":{last}}}}}"#));
    eventually("the lines are freed", || fx.seen().held_bytes == 0);
    worker.send(r#"{"e":"after"}"#);
    let gap: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(
        gap["gap"],
        serde_json::json!({"lines": seen.dropped, "bytes": seen.dropped * 1000}),
        "one gap line names what was dropped"
    );
    let after: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(after["event"]["e"], "after", "then the line kept");
}

/// **Lines dropped at a run's close are counted before its `end`** (section
/// 8.5.5): under `mark_gap` the worker's last lines do not fit and it closes;
/// the run's `end` follows one `gap` naming them. Perturbation: write the
/// `end` alone, and no `gap` precedes it.
#[test]
fn lines_dropped_at_a_runs_close_are_counted_before_its_end() {
    let fx = fixture("feed-gap-end");
    let mut control = fx.control_v11();
    control.send(r#"{"trace_full":{"on_full":"mark_gap"}}"#);
    let _ = control.line();
    let mut worker = fx.intake();
    let written = 80;
    for i in 0..written {
        worker.send(&padded(i, 1000));
    }
    eventually("every line is kept or dropped", || {
        let seen = fx.seen();
        seen.next - 3 + seen.dropped == written as u64
    });
    let dropped = fx.seen().dropped;
    let next = fx.seen().next;
    drop(worker);
    eventually("the run ends", || fx.seen().next == next + 2);
    let mut feed = fx.feed_from(next);
    let gap: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(
        gap["gap"],
        serde_json::json!({"lines": dropped, "bytes": dropped * 1000}),
        "the lines dropped are counted"
    );
    let end: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(end["end"]["reason"], "closed", "then the run's end");
}

/// **A worker that stops reading holds no one but its own writer** (section
/// 8.5.2): with its intake's send buffer small, the room for the service's
/// own lines wide, and the worker reading nothing, `hold` and `go` sent a
/// thousand times each still leave every control ask answered.
/// Perturbation: write the flow line under the map's lock, and the service
/// stops answering once the worker's socket fills.
#[test]
fn a_worker_that_stops_reading_holds_no_one_else() {
    let fx = fixture_with("feed-flow-unread", |service| {
        service.intake_send_buffer = Some(4096);
        service.sizes.own = 1024 * 1024;
    });
    // Every read of the test's is bounded, so a service that stops
    // answering fails the test rather than holding it.
    let mut control = fx.control_v11();
    control
        .stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut other = fx.control_v11();
    other
        .stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut worker = fx.intake();
    for i in 0..53 {
        worker.send(&padded(i, 1000));
    }
    eventually("the worker is past the mark", || fx.seen().next == 56);
    // **The flips run apart**, and the test waits for them within a bound:
    // a service that stops answering fails the test, wherever it holds the
    // flips' thread.
    let (done, finished) = mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..1000 {
            for setting in ["mark_gap", "hold"] {
                control.send(&format!(r#"{{"trace_full":{{"on_full":"{setting}"}}}}"#));
                if !control.line().contains(setting) {
                    return;
                }
            }
        }
        other.send(r#"{"trace_full":{}}"#);
        if other.line().starts_with(r#"{"trace_full":"#) {
            let _ = done.send(());
        }
    });
    assert!(
        finished.recv_timeout(Duration::from_secs(30)).is_ok(),
        "every ask, and another connection's, is answered while the worker reads nothing"
    );
    drop(worker);
}

/// **The service's own lines stay within their room** (section 8.5.2): a
/// thousand flips each way, every one answered, write `on_full` lines until
/// the room above the size is full, and each change past it is refused
/// `buffer_full`, the buffer never past its size and the room. The run's
/// `end` still fits, and the next intake is refused `buffer_full`.
/// Perturbations: admit a change past the room, and the buffer passes it;
/// admit an intake past the room, and it opens.
#[test]
fn the_services_own_lines_stay_within_their_room() {
    let fx = fixture("feed-own-room");
    let mut worker = fx.intake();
    // Past the mark and within the size, so no line waits in hand and the
    // worker's close is read.
    for i in 0..53 {
        worker.send(&padded(i, 1000));
    }
    eventually("the worker is past the mark", || fx.seen().next == 56);
    let mut control = fx.control_v11();
    let room = TEST_SIZES.default_ceiling + TEST_SIZES.own;
    let mut full = 0;
    for _ in 0..1000 {
        for setting in ["mark_gap", "hold"] {
            control.send(&format!(r#"{{"trace_full":{{"on_full":"{setting}"}}}}"#));
            let answer = control.line();
            if answer.contains(r#""word":"buffer_full""#) {
                full += 1;
            } else {
                assert!(answer.contains(setting), "every ask is answered");
            }
            assert!(
                fx.seen().held_bytes <= room,
                "the service's own lines stay within the room"
            );
        }
    }
    assert!(full > 0, "a change past the room is refused");
    let next = fx.seen().next;
    drop(worker);
    eventually("the run's end fits", || fx.seen().next == next + 1);
    assert!(fx.seen().held_bytes <= room);
    let mut again = fx.client();
    again.send(&opening_v11("intake"));
    assert_eq!(word(&again.value()), "buffer_full", "no room for a run");
    assert!(again.closed());
}

/// **The flow writer is bounded** (section 8.5.2): a worker that ends its
/// writes and never reads leaves its `hold` and `go` lines unread, and the
/// intake's writer gives up within the send's bound, so the service holds
/// no socket of the run once its intake has ended. Perturbation: no bound on
/// the writer, and the worker's socket never reads the service's close.
#[test]
fn a_flow_writer_that_is_not_read_gives_up_within_its_bound() {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    use std::os::fd::AsFd;
    let fx = fixture_with("feed-flow-bound", |service| {
        service.intake_send_buffer = Some(4096);
    });
    let mut worker = fx.intake();
    for i in 0..53 {
        worker.send(&padded(i, 1000));
    }
    eventually("the worker is past the mark", || fx.seen().next == 56);
    let mut control = fx.control_v11();
    for _ in 0..100 {
        for setting in ["mark_gap", "hold"] {
            control.send(&format!(r#"{{"trace_full":{{"on_full":"{setting}"}}}}"#));
            let _ = control.line();
        }
    }
    worker.stream.shutdown(std::net::Shutdown::Write).unwrap();
    eventually("the intake ends", || !fx.seen().intake);
    eventually("the service's side of the run closes", || {
        let mut fds = [PollFd::new(worker.stream.as_fd(), PollFlags::POLLHUP)];
        poll(&mut fds, PollTimeout::ZERO).unwrap() == 1
            && fds[0]
                .revents()
                .is_some_and(|r| r.contains(PollFlags::POLLHUP))
    });
}

/// **A gap is counted with the line it brings** (section 8.5.2): under
/// `mark_gap`, a line that fits the room left alone, but not with the `gap`
/// line before it, is dropped too, and the buffer holds no more than its
/// size. Perturbation: count the line alone, and the two pass the size.
#[test]
fn a_gap_is_counted_with_the_line_it_brings() {
    let fx = fixture("feed-gap-need");
    let mut control = fx.control_v11();
    control.send(r#"{"trace_full":{"on_full":"mark_gap"}}"#);
    let _ = control.line();
    let mut worker = fx.intake();
    let written = 80;
    for i in 0..written {
        worker.send(&padded(i, 1000));
    }
    eventually("every line is kept or dropped", || {
        let seen = fx.seen();
        seen.next - 3 + seen.dropped == written as u64
    });
    let before = fx.seen();
    assert!(before.dropped > 0 && before.next < 100);
    let mut feed = fx.feed_from(1);
    let freed: u64 = (0..2).map(|_| feed.fed().len() as u64 + 1).sum();
    feed.send(r#"{"taken":{"n":2}}"#);
    eventually("the feed's and the run's lines are freed", || {
        fx.seen().held_bytes == before.held_bytes - freed
    });
    // An event line of two-digit number is 92 bytes and the worker's.
    let room = TEST_SIZES.default_ceiling - (before.held_bytes - freed);
    worker.send(&padded(99, (room - 92) as usize));
    eventually("the line is kept or dropped", || {
        let seen = fx.seen();
        seen.dropped > before.dropped || seen.next > before.next
    });
    let after = fx.seen();
    assert_eq!(after.dropped, before.dropped + 1, "the line is dropped too");
    assert!(after.held_bytes <= TEST_SIZES.default_ceiling);
}

/// **A line that fits with its gap is kept** (section 8.5.2, CodeRabbit on
/// #844): the gap and the line are each counted at the number they take, so
/// a line that fills the room exactly together with its `gap` line is kept,
/// and the buffer holds its size to the byte. Perturbation: count the gap at
/// the widest number, and the line is dropped.
#[test]
fn a_line_that_fits_with_its_gap_is_kept() {
    let fx = fixture("feed-gap-exact");
    let mut control = fx.control_v11();
    control.send(r#"{"trace_full":{"on_full":"mark_gap"}}"#);
    let _ = control.line();
    let mut worker = fx.intake();
    let written = 80;
    for i in 0..written {
        worker.send(&padded(i, 1000));
    }
    eventually("every line is kept or dropped", || {
        let seen = fx.seen();
        seen.next - 3 + seen.dropped == written as u64
    });
    let mut feed = fx.feed_from(1);
    let freed: u64 = (0..2).map(|_| feed.fed().len() as u64 + 1).sum();
    let held = fx.seen().held_bytes;
    feed.send(r#"{"taken":{"n":2}}"#);
    eventually("the feed's and the run's lines are freed", || {
        fx.seen().held_bytes == held - freed
    });
    let before = fx.seen();
    assert!(
        before.dropped > 0 && before.next + 1 < 100,
        "two-digit numbers"
    );
    assert!(before.gap_line > 0);
    // An event line of two-digit number is 92 bytes and the worker's.
    let room = TEST_SIZES.default_ceiling - before.held_bytes;
    worker.send(&padded(99, (room - before.gap_line - 92) as usize));
    eventually("the line is kept or dropped", || {
        let seen = fx.seen();
        seen.dropped > before.dropped || seen.next > before.next
    });
    let after = fx.seen();
    assert_eq!(after.next, before.next + 2, "the gap and the line are kept");
    assert_eq!(after.dropped, 0);
    assert_eq!(after.held_bytes, TEST_SIZES.default_ceiling);
}

/// **A flow line not taken within its bound ends the run** (section 8.5.2):
/// a worker that reads nothing and writes on, its socket full of `hold` and
/// `go`, has its intake closed by the writer, and the run's `end` follows.
/// Perturbation: the writer gives up without closing the intake, and the
/// run stands with its flow lines lost.
#[test]
fn a_flow_line_not_taken_within_its_bound_ends_the_run() {
    let fx = fixture_with("feed-flow-ends", |service| {
        service.intake_send_buffer = Some(4096);
    });
    let mut worker = fx.intake();
    for i in 0..53 {
        worker.send(&padded(i, 1000));
    }
    eventually("the worker is past the mark", || fx.seen().next == 56);
    let mut control = fx.control_v11();
    for _ in 0..100 {
        for setting in ["mark_gap", "hold"] {
            control.send(&format!(r#"{{"trace_full":{{"on_full":"{setting}"}}}}"#));
            let _ = control.line();
        }
    }
    eventually("the run ends", || !fx.seen().intake);
    drop(worker);
}

/// **An intake its writer closed ends while a line waits for room**
/// (section 8.5.2): a worker past the buffer's size under `hold`, its line
/// waiting for room, that reads none of its flow lines, has its intake closed
/// by the writer, and the run's `end` `closed` follows at once. The line in
/// hand and every whole line already read are counted in a `gap` before it:
/// the ten lines, written in one write and so read in one, are each kept or
/// counted. Perturbations: wait on for room, and the run stands with no
/// worker to read its `go`; count the line in hand alone, and the lines read
/// with it are lost uncounted.
#[test]
fn an_intake_closed_by_its_writer_ends_while_a_line_waits() {
    let fx = fixture_with("feed-flow-waiting", |service| {
        service.intake_send_buffer = Some(4096);
        service.timing.send = Duration::from_secs(5);
    });
    let mut worker = fx.intake();
    for i in 0..53 {
        worker.send(&padded(i, 1000));
    }
    eventually("the worker is past the mark", || fx.seen().next == 56);
    let mut control = fx.control_v11();
    for _ in 0..20 {
        for setting in ["mark_gap", "hold"] {
            control.send(&format!(r#"{{"trace_full":{{"on_full":"{setting}"}}}}"#));
            let _ = control.line();
        }
    }
    control.send(r#"{"trace_full":{}}"#);
    assert!(
        control.line().contains(r#""on_full":"hold""#),
        "the run is held"
    );
    // Past the size in one write, so one read takes all ten and a line
    // waits for room while the writer waits on its flow lines.
    let ten: String = (53..63).map(|i| padded(i, 1000) + "\n").collect();
    worker.stream.write_all(ten.as_bytes()).unwrap();
    eventually("the run ends", || !fx.seen().intake);
    let mut feed = fx.feed_from(1);
    let (mut kept, mut gap) = (0, None);
    loop {
        let line: Value = serde_json::from_str(&feed.fed()).unwrap();
        if line["event"]["e"].as_u64().is_some_and(|e| e >= 53) {
            kept += 1;
        }
        if line.get("gap").is_some() {
            gap = Some(line["gap"].clone());
        }
        if line.get("end").is_some() {
            assert_eq!(line["end"]["reason"], "closed");
            break;
        }
    }
    let gap = gap.expect("a gap before the end");
    let counted = gap["lines"].as_u64().unwrap();
    assert!(
        counted >= 2,
        "the lines read with the one in hand are counted"
    );
    assert_eq!(kept + counted, 10, "each line read is kept or counted");
    assert_eq!(gap["bytes"].as_u64().unwrap(), counted * 1000);
    drop(worker);
}

/// **Only a flow line not taken within its bound gives the intake up**
/// (section 8.5.2): a worker whose end is gone fails the write at once, and
/// its intake is not given up, so its written lines are kept as room
/// returns; a worker that reads nothing fails it at the bound, and is, and
/// the intake waiting for room is woken. Perturbations: give up at any
/// failed write, and the first row is given up; give up without the wake,
/// and the second row wakes nothing.
#[test]
fn only_a_flow_line_not_taken_gives_the_intake_up() {
    let (ours, theirs) = UnixStream::pair().unwrap();
    drop(theirs);
    let gave_up = AtomicBool::new(false);
    let woke = std::cell::Cell::new(0);
    let (words, read) = mpsc::channel();
    words.send("go").unwrap();
    drop(words);
    feed::write_flows(ours, read, Duration::from_millis(300), &gave_up, &|| {
        woke.set(woke.get() + 1);
    });
    assert!(
        !gave_up.load(Ordering::SeqCst),
        "a worker gone is not given up"
    );
    assert_eq!(woke.get(), 0, "nothing given up wakes nothing");

    let (ours, theirs) = UnixStream::pair().unwrap();
    nix::sys::socket::setsockopt(&ours, nix::sys::socket::sockopt::SndBuf, &4096).unwrap();
    let gave_up = AtomicBool::new(false);
    let (words, read) = mpsc::channel();
    for _ in 0..1000 {
        words.send("hold").unwrap();
    }
    drop(words);
    feed::write_flows(ours, read, Duration::from_millis(300), &gave_up, &|| {
        woke.set(woke.get() + 1);
    });
    assert!(
        gave_up.load(Ordering::SeqCst),
        "a line not taken gives it up"
    );
    assert_eq!(woke.get(), 1, "giving up wakes the intake waiting for room");
    drop(theirs);
}

/// **An intake waits for its agent's run whose worker has closed**
/// (section 8.2, `busy`): an unloaded worker's lines still wait for room
/// under `hold`, its socket closed, when the next intake opens; the opening
/// waits, and once a `taken` lets the old run read on to its `end`, it is
/// answered `open`. Perturbation: answer `busy` at once, and the next load
/// is refused for a run already over.
#[test]
fn an_intake_waits_for_a_run_whose_worker_has_closed() {
    // What must happen inside the wait takes a loaded machine longer than the
    // fixture's two seconds.
    let fx = fixture_with("feed-busy-wait", |service| {
        service.timing.intake_wait = Duration::from_secs(10);
    });
    let mut worker = fx.intake();
    for i in 0..70 {
        worker.send(&padded(i, 1000));
    }
    eventually("the worker waits for room", || {
        let before = fx.seen().next;
        std::thread::sleep(Duration::from_millis(100));
        fx.seen().next == before && before > 3
    });
    drop(worker);
    let mut next = fx.client();
    next.send(&opening_v11("intake"));
    eventually("the opening meets the run", || fx.seen().met_standing == 1);
    let held = fx.seen().next - 1;
    let mut feed = fx.feed_from(1);
    let mut n = 0;
    while n < held {
        let value: Value = serde_json::from_str(&feed.fed()).unwrap();
        n = value["n"].as_u64().unwrap();
    }
    feed.send(&format!(r#"{{"taken":{{"n":{held}}}}}"#));
    assert_eq!(next.line(), open_v11(), "the next intake opens");
}

/// **The room counts from the runs whose lines are held** (section 8.5.2):
/// a run of the ceiling's size, then a smaller size set and a second run
/// opened while the first's lines are held; once they are taken, the room
/// counts from the second run's size alone. Perturbation: keep every run's
/// size, and the room stays the first's.
#[test]
fn the_room_counts_from_the_runs_whose_lines_are_held() {
    let fx = fixture("feed-room-span");
    let mut first = fx.intake();
    first.send(r#"{"e":1}"#);
    drop(first);
    eventually("the first run ends", || !fx.seen().intake);
    let end = fx.seen().next - 1;
    let mut control = fx.control_v11();
    control.send(&format!(
        r#"{{"trace_full":{{"buffer":{}}}}}"#,
        TEST_SIZES.floor
    ));
    let _ = control.line();
    let second = fx.intake();
    let mut feed = fx.feed_from(1);
    let mut n = 0;
    while n < end + 1 {
        let value: Value = serde_json::from_str(&feed.fed()).unwrap();
        n = value["n"].as_u64().unwrap();
    }
    feed.send(&format!(r#"{{"taken":{{"n":{end}}}}}"#));
    let room = TEST_SIZES.floor + TEST_SIZES.own;
    let mut full = 0;
    for _ in 0..1000 {
        for setting in ["mark_gap", "hold"] {
            control.send(&format!(r#"{{"trace_full":{{"on_full":"{setting}"}}}}"#));
            if control.line().contains(r#""word":"buffer_full""#) {
                full += 1;
            }
        }
    }
    assert!(full > 0, "a change past the second run's room is refused");
    assert!(
        fx.seen().held_bytes <= room,
        "the room counts from the second run's size"
    );
    drop(second);
}

/// **Bytes read before a failed read are a line** (section 8.5.1): a worker
/// that writes part of a line and closes with the service's `hold` unread
/// fails the service's next read; the part is carried `malformed` with its
/// length and digest before the run's `end` `broken`. Perturbation: drop the
/// part at the failed read, and the `end` follows the last whole line.
#[test]
fn bytes_before_a_failed_read_are_a_line() {
    let fx = fixture("feed-cut-read");
    let mut worker = fx.intake();
    // 53 lines of 1092 bytes held, and the feed's and the run's: past the
    // mark and within the size.
    for i in 0..53 {
        worker.send(&padded(i, 1000));
    }
    worker
        .stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut peek = [0u8; 1];
    let peeked = nix::sys::socket::recv(
        std::os::fd::AsRawFd::as_raw_fd(&worker.stream),
        &mut peek,
        nix::sys::socket::MsgFlags::MSG_PEEK,
    );
    assert_eq!(peeked, Ok(1), "hold is sent, and left unread");
    eventually("every line is read", || fx.seen().next == 56);
    let next = fx.seen().next;
    worker.stream.write_all(br#"{"e":"cut"#).unwrap();
    drop(worker);
    let mut feed = fx.feed_from(next);
    let cut: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(
        cut["malformed"],
        serde_json::json!({"bytes": 9, "sha256": sha(br#"{"e":"cut"#)}),
        "the part read is a line"
    );
    let end: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(end["end"]["reason"], "broken");
}

/// **One trace connection stands for a name of no agent too** (sections 8.1
/// and 8.7): a second closes the first, and the name keeps no entry once the
/// second goes. Perturbation: number a name of no agent's connections alike,
/// and the first stands beside the second.
#[test]
fn one_trace_connection_stands_for_a_name_of_no_agent() {
    let fx = fixture("feed-stray");
    let opening = r#"{"weaver_admin":{"version":11,"purpose":"trace","agent":"a2"}}"#;
    let mut first = fx.client();
    first.send(opening);
    assert_eq!(first.line(), open_v11());
    first.send(r#"{"from":{"n":1}}"#);
    let mut second = fx.client();
    second.send(opening);
    assert_eq!(second.line(), open_v11());
    assert!(first.closed(), "the newer closes the older");
    second.send(r#"{"from":{"n":1}}"#);
    assert_eq!(second.line(), r#"{"idle":{"next":1}}"#, "the newer stands");
    drop(second);
    eventually("the name keeps no entry", || {
        !fx.service.agents.lock().unwrap().contains_key("a2")
    });
}

/// **A replaced trace connection closes after the line in hand** (section
/// 8.5.3, every line written whole): the older connection's sender, inside a
/// line its connector has not read yet, finishes it before the close, so the
/// older reads whole lines and then its end. Perturbation: shut the older
/// connection both ways at the replacement, and it reads part of a line.
#[test]
fn a_replaced_trace_connection_closes_after_the_line_in_hand() {
    let fx = fixture_with("feed-replaced-whole", |service| {
        service.trace_send_buffer = Some(4096);
        service.timing.send = Duration::from_secs(5);
    });
    let mut worker = fx.intake();
    worker.send(&padded(0, 15_000));
    eventually("the line is held", || fx.seen().next == 4);
    let mut older = fx.feed_from(1);
    // Lines 1 and 2 and the start of line 3, a byte at a time from the
    // socket itself, so nothing more is drained: the sender is then inside
    // line 3, its rest waiting on the older's 4096-byte buffer.
    let mut got = Vec::new();
    let mut byte = [0u8; 1];
    let mut newlines = 0;
    while newlines < 2 || got.len() < 64 + got.iter().rposition(|b| *b == b'\n').unwrap_or(0) {
        older.stream.read_exact(&mut byte).unwrap();
        got.push(byte[0]);
        newlines += usize::from(byte[0] == b'\n');
    }
    assert_eq!(newlines, 2, "the start of line 3 read, not its end");
    let newer = fx.feed_from(1);
    older.stream.read_to_end(&mut got).unwrap();
    assert!(got.ends_with(b"\n"), "the older reads no part of a line");
    let numbered: Vec<u64> = got
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice::<Value>(line).unwrap())
        .filter_map(|value| value["n"].as_u64())
        .collect();
    assert_eq!(numbered, [1, 2, 3], "the line in hand is finished");
    drop(newer);
    drop(worker);
}

/// **A trace connection of a name of no agent stands and then carries its
/// feed** (section 8.5.3): it reads `idle` while no entry stands, and the
/// entry root's intake makes later is its own, so the feed reaches it.
/// Perturbation: number the connection's generation from a throwaway entry,
/// and it closes once the intake makes the real one.
#[test]
fn a_trace_connection_before_the_agents_entry_carries_its_feed() {
    let fx = fixture("feed-no-entry");
    let a2 = |purpose: &str| {
        format!(r#"{{"weaver_admin":{{"version":11,"purpose":"{purpose}","agent":"a2"}}}}"#)
    };
    let mut feed = fx.client();
    feed.send(&a2("trace"));
    assert_eq!(feed.line(), open_v11());
    feed.send(r#"{"from":{"n":1}}"#);
    assert_eq!(feed.line(), r#"{"idle":{"next":1}}"#);
    let mut worker = fx.client();
    worker.send(&a2("intake"));
    assert_eq!(worker.line(), open_v11());
    worker.send(r#"{"e":1}"#);
    let mut numbered = Vec::new();
    while numbered.len() < 3 {
        // `fed` skips `idle` within its deadline, so an intake that publishes
        // nothing fails the test rather than hang it (CodeRabbit on #844).
        let line = feed.fed();
        assert!(!line.is_empty(), "the connection stands");
        let value: Value = serde_json::from_str(&line).unwrap();
        if value.get("n").is_some() {
            numbered.push(value);
        }
    }
    assert_eq!(numbered[0]["feed"]["agent"], "a2");
    assert_eq!(numbered[2]["event"]["e"], 1, "the intake's feed reaches it");
}

/// **A `trace_full` for a name of no agent is refused `agent_unknown`**
/// (sections 8.2 and 8.5.4): a set, a size, a size out of range and a read
/// alike, since the service keeps no entry for the name and an answer would
/// name a setting in force for nothing. The connection stands, and the next
/// ask is answered. Perturbations: drop the refusal and the first ask is
/// answered `mark_gap`; end the connection at the refusal and the next ask
/// meets a closed connection.
#[test]
fn a_trace_full_for_a_name_of_no_agent_is_refused_and_the_connection_stands() {
    let fx = fixture("trace-full-no-agent");
    let mut control = fx.client();
    control.send(&opening_v11("control").replace(r#""a1""#, r#""nobody""#));
    assert_eq!(control.line(), open_v11(), "a name of no agent opens");
    for ask in [
        r#"{"trace_full":{"on_full":"mark_gap"}}"#,
        r#"{"trace_full":{"buffer":40000}}"#,
        r#"{"trace_full":{"buffer":1}}"#,
        r#"{"trace_full":{}}"#,
    ] {
        control.send(ask);
        let value = control.value();
        assert_eq!(word(&value), "agent_unknown", "{ask}");
    }
    control.send(r#"{"trace_full":{"on_full":"later"}}"#);
    assert_eq!(
        word(&control.value()),
        "ask_malformed",
        "a malformed ask is judged by its shape first"
    );
    // No entry is made for the name, so nothing of it is held.
    assert_eq!(fx.service.seen("nobody").next, 1);
}

/// **A made agent's setting is answered and kept** past the connection that
/// set it (section 8.5.4). Perturbation: refuse every name `agent_unknown`
/// and the setting is never answered.
#[test]
fn a_made_agents_setting_is_answered_and_kept() {
    let fx = fixture("trace-full-made-agent");
    let mut control = fx.control_v11();
    control.send(r#"{"trace_full":{"on_full":"mark_gap","buffer":40000}}"#);
    assert_eq!(
        control.line(),
        r#"{"trace_full":{"on_full":"mark_gap","buffer":40000,"ceiling":65536}}"#
    );
    drop(control);
    let mut again = fx.control_v11();
    again.send(r#"{"trace_full":{}}"#);
    assert_eq!(
        again.line(),
        r#"{"trace_full":{"on_full":"mark_gap","buffer":40000,"ceiling":65536}}"#,
        "the setting is kept past the connection that made it"
    );
}

/// **`trace_full` reads, sets and refuses** (section 8.5.4): neither member
/// reads; a `buffer` outside the floor and the ceiling is `buffer_refused`
/// naming the ceiling and changes nothing, `on_full` included; a size takes
/// effect at the next run's intake; a change of setting writes one `on_full`
/// line where a feed stands, and none for no change; below version 11 the
/// ask is unknown. Perturbation: apply `on_full` before judging `buffer`,
/// and the refused ask changes the setting.
#[test]
fn trace_full_reads_sets_and_refuses() {
    let fx = fixture("trace-full");
    let mut control = fx.control_v11();
    let read = |control: &mut Client| {
        control.send(r#"{"trace_full":{}}"#);
        control.line()
    };
    assert_eq!(
        read(&mut control),
        r#"{"trace_full":{"on_full":"hold","buffer":65536,"ceiling":65536}}"#
    );
    for ask in [
        r#"{"trace_full":{"buffer":32767}}"#,
        r#"{"trace_full":{"buffer":65537,"on_full":"mark_gap"}}"#,
        r#"{"trace_full":{"buffer":"40000"}}"#,
    ] {
        control.send(ask);
        let value = control.value();
        assert_eq!(word(&value), "buffer_refused", "{ask}");
        assert_eq!(value["refused"]["ceiling"], 65536);
    }
    assert_eq!(
        read(&mut control),
        r#"{"trace_full":{"on_full":"hold","buffer":65536,"ceiling":65536}}"#,
        "a refused ask changes nothing, its on_full included"
    );
    let worker = fx.intake();
    control.send(r#"{"trace_full":{"buffer":40000}}"#);
    assert_eq!(
        control.line(),
        r#"{"trace_full":{"on_full":"hold","buffer":40000,"ceiling":65536}}"#
    );
    let mut feed = fx.feed_from(2);
    let run: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(run["run"]["buffer"], 65536, "a size waits for the next run");
    drop(worker);
    let _end = feed.fed();
    let _worker = fx.intake();
    let run: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(run["run"]["buffer"], 40000, "and is in force from it");
    control.send(r#"{"trace_full":{"on_full":"mark_gap"}}"#);
    let _ = control.line();
    let line: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(
        line["on_full"], "mark_gap",
        "a change writes one on_full line"
    );
    let next = fx.seen().next;
    control.send(r#"{"trace_full":{"on_full":"mark_gap"}}"#);
    let _ = control.line();
    assert_eq!(fx.seen().next, next, "no change writes none");
    control.send(r#"{"trace_full":{"on_full":"later"}}"#);
    assert_eq!(word(&control.value()), "ask_malformed");
    assert!(control.closed());
    let mut older = fx.client();
    older.send(r#"{"weaver_admin":{"version":10,"purpose":"control","agent":"a1"}}"#);
    let _ = older.line();
    older.send(r#"{"trace_full":{}}"#);
    assert_eq!(
        word(&older.value()),
        "ask_unknown",
        "no trace_full below version 11"
    );
}

/// **The intake is root's alone, and one at a time** (section 8.1,
/// `weaver-admin-Spec` section 5): the connector's opening of `intake` and
/// root's of `control` are each `purpose_unknown`, naming the peer's own
/// purposes; `intake` is of version 11; a second intake while one stands is
/// `busy`. Perturbation: admit `intake` from the connector, and its opening
/// is answered `open`.
#[test]
fn the_intake_is_roots_alone_and_one_at_a_time() {
    let other = nix::unistd::getuid().as_raw() + 1;
    let fx = fixture_with("intake-not-root", |s| s.intake_uid = other);
    let mut client = fx.client();
    client.send(&opening_v11("intake"));
    let value = client.value();
    assert_eq!(word(&value), "purpose_unknown");
    assert_eq!(
        value["refused"]["purposes"],
        serde_json::json!(["control", "trace", "log"])
    );
    let fx = fixture_with("intake-root", |s| s.connector_uid = other);
    let mut client = fx.client();
    client.send(&opening_v11("control"));
    let value = client.value();
    assert_eq!(word(&value), "purpose_unknown");
    assert_eq!(value["refused"]["purposes"], serde_json::json!(["intake"]));
    let mut client = fx.client();
    client.send(r#"{"weaver_admin":{"version":10,"purpose":"intake","agent":"a1"}}"#);
    let value = client.value();
    assert_eq!(word(&value), "purpose_unknown", "intake is of version 11");
    assert_eq!(value["refused"]["purposes"], serde_json::json!([]));
    let _worker = fx.intake();
    let mut second = fx.client();
    second.send(&opening_v11("intake"));
    assert_eq!(word(&second.value()), "busy");
    assert!(second.closed());
}

/// **A trace opening below version 11 is `relay_unreachable`** (section
/// 8.5): the relay is retired, and nothing is dialled.
#[test]
fn a_trace_opening_below_version_11_is_relay_unreachable() {
    let fx = fixture("no-relay");
    for version in [1, 10] {
        let mut client = fx.client();
        client.send(&format!(
            r#"{{"weaver_admin":{{"version":{version},"purpose":"trace","agent":"a1"}}}}"#
        ));
        assert_eq!(word(&client.value()), "relay_unreachable");
        assert!(client.closed());
    }
}

/// **A trace connection's lines are judged** (sections 8.5.3 and 8.7): a
/// `from` above the next line's number, no `from` within its bound, a
/// `taken` above the highest line sent and a member named twice are each
/// `ask_malformed` and close; with nothing to send, `idle` names the next
/// line's number. Perturbation: take a `taken` above the highest sent, and
/// the connection stands.
#[test]
fn a_trace_connections_lines_are_judged() {
    let fx = fixture("feed-judged");
    let mut above = fx.feed_from(2);
    assert_eq!(
        word(&above.value()),
        "ask_malformed",
        "no feed: the next line is 1"
    );
    assert!(above.closed());
    let mut late = fx.client();
    late.send(&opening_v11("trace"));
    assert_eq!(late.line(), open_v11());
    assert_eq!(
        word(&late.value()),
        "ask_malformed",
        "no from within its bound"
    );
    assert!(late.closed());
    let mut idle = fx.feed_from(1);
    assert_eq!(idle.line(), r#"{"idle":{"next":1}}"#);
    idle.send(r#"{"taken":{"n":1}}"#);
    assert_eq!(word(&idle.value()), "ask_malformed", "nothing was sent");
    assert!(idle.closed());
    let mut twice = fx.feed_from(1);
    twice.send(r#"{"from":{"n":1,"n":1}}"#);
    assert_eq!(word(&twice.value()), "ask_malformed");
    assert!(twice.closed());
}

/// A feed at the service's own two waits, its early `idle` read.
fn a_rested_feed(name: &str) -> (Fixture, Client, Client) {
    let fx = fixture_with(name, |service| {
        service.timing.early_idle = super::EARLY_IDLE;
        service.timing.idle = Duration::from_secs(5);
    });
    let worker = fx.intake();
    let mut feed = fx.feed_from(1);
    let until = Instant::now() + Duration::from_secs(20);
    while !feed.line_before(until).starts_with(r#"{"idle":"#) {}
    (fx, worker, feed)
}

/// **A reader hears at once that it has caught up, and then every 5 seconds**
/// (section 8.5.3): the first `idle` after a line comes with the early wait and
/// not before it, and the one after that with the long wait. Perturbations:
/// wait 5 seconds for the first, and it is late; say it at once with no wait,
/// and it is early; go on with the early wait, and the second is early.
#[test]
fn a_reader_that_caught_up_hears_it_early_and_then_seldom() {
    let (fx, mut worker, mut feed) = a_rested_feed("feed-early-idle");
    let sent = Instant::now();
    worker.send(&padded(0, 100));
    let at = feed.fed_at();
    let next = fx.seen().next;
    let idle = feed.line();
    assert_eq!(idle, format!(r#"{{"idle":{{"next":{next}}}}}"#));
    assert!(
        sent.elapsed() >= Duration::from_millis(250),
        "it came after {:?}",
        sent.elapsed()
    );
    assert!(at.elapsed() < Duration::from_secs(4), "{:?}", at.elapsed());
    let first = Instant::now();
    assert!(feed.line().starts_with(r#"{"idle":"#));
    assert!(
        first.elapsed() > Duration::from_secs(4),
        "the second came after {:?}",
        first.elapsed()
    );
}

/// **A `from` that leaves nothing to send is answered as early** (section
/// 8.5.3), though an `idle` was said before it. Perturbation: keep the
/// connection rested over the `from`, and the answer comes 5 seconds later.
#[test]
fn a_from_sent_again_is_answered_early() {
    let (fx, _worker, mut feed) = a_rested_feed("feed-idle-from");
    let next = fx.seen().next;
    let asked = Instant::now();
    feed.send(&format!(r#"{{"from":{{"n":{next}}}}}"#));
    assert_eq!(feed.line(), format!(r#"{{"idle":{{"next":{next}}}}}"#));
    assert!(
        asked.elapsed() < Duration::from_secs(4),
        "{:?}",
        asked.elapsed()
    );
}

/// **Lines that keep coming bring no `idle` between them, and one after the
/// last** (section 8.5.3): fifteen lines, 200 milliseconds apart. A machine that
/// lets the early wait pass between two of them says nothing of the rule, so
/// that round is run again. **The time is the service's**: it sent no line
/// before the worker wrote it, and holds the next one by the time the test
/// sees it held, so a round where these two stand closer than the wait can
/// hold no `idle` that is due. Perturbation: say `idle` after 100
/// milliseconds, and one stands between two lines.
#[test]
fn lines_that_keep_coming_bring_no_idle_between_them() {
    let (fx, mut worker, mut feed) = a_rested_feed("feed-idle-between");
    for round in 0..10 {
        let mut slow = false;
        let mut last = Instant::now();
        for i in 0..15 {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(200));
            }
            let next = fx.seen().next;
            let written = Instant::now();
            worker.send(&padded(round * 15 + i, 100));
            eventually("the service holds the line", || fx.seen().next > next);
            slow |= i > 0 && last.elapsed() >= super::EARLY_IDLE;
            last = written;
        }
        let mut order = String::new();
        let until = Instant::now() + Duration::from_secs(20);
        while order.matches('L').count() < 15 || !order.ends_with('i') {
            order.push(if feed.line_before(until).starts_with(r#"{"idle":"#) {
                'i'
            } else {
                'L'
            });
        }
        if slow {
            continue;
        }
        assert_eq!(order, "LLLLLLLLLLLLLLLi", "round {round}");
        return;
    }
    panic!("the machine let 250 milliseconds pass in every one of ten rounds");
}

/// **The stop ends every run and waits for the connector** (`weaver-admin-Spec`
/// section 5): `end` `stopping` into the open intake's run, the intake
/// closed so the worker's next write fails, no intake opened after it, and
/// the wait ends once every line is taken. Perturbation: write no `end` at
/// the stop, and the connector reads none.
#[test]
fn the_stop_ends_every_run_and_waits_for_the_connector() {
    let fx = fixture("feed-stop");
    let mut worker = fx.intake();
    worker.send(r#"{"e":1}"#);
    let mut feed = fx.feed_from(1);
    for _ in 0..3 {
        let _ = feed.fed();
    }
    fx.service.stop_intakes();
    let end: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(end["end"]["reason"], "stopping");
    assert!(
        (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            worker.stream.write_all(b"{\"e\":2}\n").is_err()
        }),
        "the worker's write fails once its intake is closed"
    );
    let mut late = fx.client();
    late.send(&opening_v11("intake"));
    assert_eq!(
        word(&late.value()),
        "stopping",
        "no intake opens after the stop"
    );
    assert!(late.closed());
    assert!(
        !fx.service.drained_by(Duration::from_millis(100)),
        "lines are held"
    );
    feed.send(r#"{"taken":{"n":4}}"#);
    assert!(
        fx.service.drained_by(Duration::from_secs(5)),
        "every line taken"
    );
}

/// **A trace connection's socket is let go with it** (CodeRabbit on #844):
/// the clone the service keeps to close a connection on its replacement goes
/// when that connection ends, and an older connection's end leaves the
/// newer's. Perturbation: never clear it, and the descriptor is kept.
#[test]
fn a_trace_connections_socket_is_let_go_with_it() {
    let fx = fixture("feed-reader");
    let first = fx.feed_from(1);
    eventually("the socket is kept", || fx.seen().reader);
    let second = fx.feed_from(1);
    drop(first);
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        fx.seen().reader,
        "the older's end leaves the newer's socket"
    );
    drop(second);
    eventually("the socket is let go", || !fx.seen().reader);
}

/// **The stop waits for an intake answered `open` as it begins**
/// (`weaver-admin-Spec` section 5, CodeRabbit on #844): such an intake writes
/// its run and its `end` `stopping` only when it takes the lock again, so the
/// wait holds while it stands between the two. Perturbation: read only the
/// held lines in the wait, and it ends at once.
#[test]
fn the_stop_waits_for_an_intake_between_its_open_and_its_run() {
    let fx = fixture("feed-stop-opening");
    fx.service.stop_intakes();
    fx.service.set_opening("a1", true);
    assert!(
        !fx.service.drained_by(Duration::from_millis(200)),
        "an intake stands between its open and its run"
    );
    fx.service.set_opening("a1", false);
    assert!(
        fx.service.drained_by(Duration::from_secs(5)),
        "the window ended, and no line is held"
    );
}

/// **The stop's answer covers every line** (CodeRabbit on #844): the wait
/// hands back the agents lock, so a `trace_full` that would write a setting's
/// line after the last line was taken waits on it, and the process ends
/// under it. Perturbation: let the lock go when the wait ends, and the ask
/// writes its line.
#[test]
fn no_ask_writes_a_line_after_the_stops_wait() {
    let fx = fixture("feed-stop-held");
    fx.service.stop_intakes();
    let (taken, agents) = fx.service.drain(Duration::from_secs(5));
    assert!(taken, "every line taken");
    std::thread::scope(|scope| {
        let ask = scope.spawn(|| {
            fx.service
                .trace_full("a1", Some(feed::OnFull::MarkGap), None)
        });
        std::thread::sleep(Duration::from_millis(200));
        assert!(!ask.is_finished(), "the ask waits on the stop's lock");
        drop(agents);
        let _ = ask.join().unwrap();
    });
}

/// **The buffer's numbers are the contract's** (sections 8.5.1 and 8.5.2),
/// and the ceiling is the one argument within its range (`weaver-admin-Spec`
/// section 1).
#[test]
fn the_ceiling_is_the_one_argument_within_its_range() {
    let s = feed::SIZES;
    assert_eq!(
        (s.floor, s.top, s.default_ceiling, s.reserve, s.line),
        (33_554_432, 1_073_741_824, 67_108_864, 8_388_608, 16_777_216)
    );
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(feed::ceiling_from(&[], s), Ok(67_108_864));
    for good in ["33554432", "1073741824"] {
        assert_eq!(
            feed::ceiling_from(&args(&["--trace-buffer", good]), s),
            Ok(good.parse().unwrap())
        );
    }
    for bad in [
        &["--trace-buffer", "33554431"][..],
        &["--trace-buffer", "1073741825"],
        &["--trace-buffer", "64MiB"],
        &["--trace-buffer"],
        &["--other", "33554432"],
        &["--trace-buffer", "33554432", "x"],
    ] {
        assert!(feed::ceiling_from(&args(bad), s).is_err(), "{bad:?}");
    }
}

/// The run line's time: the civil date in UTC, to the second.
#[test]
fn the_run_lines_time_is_utc_to_the_second() {
    for (ms, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400_000, "2000-02-29T00:00:00Z"),
        (CLOCK_MS + 999, "2026-11-26T00:00:00Z"),
        (4_102_444_799_000, "2099-12-31T23:59:59Z"),
    ] {
        assert_eq!(feed::utc_for_test(ms), text);
    }
}

// ---------------------------------------------------------------------------
// The log
// ---------------------------------------------------------------------------

/// **The log's lines as appended**, section 8.6: no history before `open`,
/// an object carried as written with `through_service` judged from the line
/// alone, a line that is no object as text, one past 8 KiB as its length, and
/// a truncation and a replacement as discontinuities. Perturbation: judge
/// every line `through_service` and the other uid's line reads true.
#[test]
fn the_log_carries_lines_as_appended() {
    let fx = fixture("log");
    let uid = nix::unistd::getuid().as_raw();
    fx.append("{\"history\":1}\n");
    let mut client = fx.opened("log");
    fx.append(&format!(
        "{{\"wall_ms\":1,\"uid\":{uid},\"verb\":\"load\"}}\n"
    ));
    assert_eq!(
        client.line(),
        format!(
            r#"{{"log":{{"line":{{"wall_ms":1,"uid":{uid},"verb":"load"}},"through_service":true}}}}"#
        )
    );
    // **Another uid is derived from this one**, so it differs whatever uid
    // the test runs as.
    let other = uid.wrapping_add(1);
    fx.append(&format!("{{\"uid\":{other},\"verb\":\"show\"}}\n"));
    assert_eq!(
        client.line(),
        format!(r#"{{"log":{{"line":{{"uid":{other},"verb":"show"}},"through_service":false}}}}"#)
    );
    // **The verb is not judged**, so an old line that names one that is gone
    // passes as written, and so do the lines after it.
    fx.append(&format!("{{\"uid\":{uid},\"verb\":\"plan-update\"}}\n"));
    assert_eq!(
        client.line(),
        format!(
            r#"{{"log":{{"line":{{"uid":{uid},"verb":"plan-update"}},"through_service":true}}}}"#
        )
    );
    fx.append("not an object\n");
    assert_eq!(
        client.line(),
        r#"{"log":{"text":"not an object","through_service":false}}"#
    );
    fx.append(&format!("{}\n", "o".repeat(9000)));
    assert_eq!(client.line(), r#"{"log":{"oversized":9000}}"#);
    std::fs::write(fx.log_path(), "").unwrap();
    eventually("the truncation is seen", || {
        std::fs::metadata(fx.log_path()).unwrap().len() == 0
    });
    assert_eq!(client.line(), r#"{"log":{"discontinuity":"truncated"}}"#);
    fx.append("{\"after\":1}\n");
    assert_eq!(client.value()["log"]["line"]["after"], 1);
    let newer = fx.dir.join("territory").join("admin.log.new");
    std::fs::write(&newer, "{\"replaced\":1}\n").unwrap();
    std::fs::set_permissions(&newer, std::fs::Permissions::from_mode(0o640)).unwrap();
    std::fs::rename(&newer, fx.log_path()).unwrap();
    assert_eq!(client.line(), r#"{"log":{"discontinuity":"replaced"}}"#);
    assert_eq!(
        client.value()["log"]["line"]["replaced"],
        1,
        "the new file read from its start"
    );
}

/// **The newest log connection replaces the older**, and **a byte from the
/// connector is malformed**, section 8.6.
#[test]
fn a_newer_log_connection_closes_the_older_and_a_byte_is_malformed() {
    let fx = fixture("log-newer");
    let mut older = fx.opened("log");
    let mut newer = fx.opened("log");
    assert!(older.closed(), "the older is closed");
    newer.send("x");
    assert_eq!(word(&newer.value()), "ask_malformed");
    assert!(newer.closed());
}

/// **A log that does not open or judge is `log_unread`**: absent, a link,
/// a second link, and an agent with no root.
#[test]
fn an_unjudged_log_is_log_unread() {
    let fx = fixture("log-unread");
    let path = fx.log_path();
    let aside = fx.dir.join("admin.log.aside");
    std::fs::rename(&path, &aside).unwrap();
    let refused = |agent: &str| {
        let mut client = fx.client();
        client.send(&opening("log", agent));
        word(&client.value()).to_string()
    };
    assert_eq!(refused("a1"), "log_unread", "absent");
    std::os::unix::fs::symlink(&aside, &path).unwrap();
    assert_eq!(refused("a1"), "log_unread", "a symbolic link");
    std::fs::remove_file(&path).unwrap();
    std::fs::hard_link(&aside, &path).unwrap();
    assert_eq!(refused("a1"), "log_unread", "a second link");
    assert_eq!(refused("a2"), "log_unread", "no root");
}

/// **A connector that reads is never closed as one that does not** (section
/// 8.6): a burst past 1 MiB of lines whose messages are six times their raw
/// length, each byte escaped, arrives whole with no `log_behind`, as a burst
/// of JSON lines does. Perturbation: take each chunk read whole, past the
/// bound, and the reading connector is closed.
#[test]
fn a_reading_connector_takes_a_burst_of_escaped_lines_whole() {
    let fx = fixture("log-burst");
    let mut client = fx.opened("log");
    let lines = 300;
    let written = "\u{1}".repeat(4000);
    let wanted = written.clone();
    let reader = std::thread::spawn(move || {
        let (mut got, mut behind) = (0, false);
        let mut text = String::new();
        while got < lines {
            text.clear();
            match client.reader.read_line(&mut text) {
                Ok(0) | Err(_) => break,
                Ok(_) if text.contains("log_behind") => {
                    behind = true;
                    break;
                }
                Ok(_) => {
                    assert_log_message(&text, "text", &wanted);
                    got += 1;
                }
            }
        }
        (got, behind)
    });
    fx.append(&format!("{written}\n").repeat(lines));
    let (got, behind) = reader.join().unwrap();
    assert!(!behind, "a reading connector reads no log_behind");
    assert_eq!(got, lines, "every line arrives");
}

/// **A length at opening that ends inside a line skips that line's rest**
/// (section 8.6, no history before `open`): the first message is the next
/// whole line. Perturbation: skip nothing and the fragment goes out first.
#[test]
fn an_opening_inside_a_line_skips_its_rest() {
    let fx = fixture("log-fragment");
    fx.append("{\"half\":");
    let mut client = fx.opened("log");
    fx.append("1}\n{\"whole\":1}\n");
    assert_eq!(
        client.value()["log"]["line"]["whole"],
        1,
        "the first message is the next whole line"
    );
}

/// **A key is trimmed as the root program trims it** (`main.rs`,
/// `load_service_config_from`): a trailing space or a trailing CR names the
/// same territory. Perturbation: strip the newline alone and each opening is
/// `log_unread`.
#[test]
fn a_key_is_trimmed_as_the_root_program_trims_it() {
    let fx = fixture("key-trim");
    let key = fx.dir.join("roots").join("a1").join("territory");
    let territory = fx.dir.join("territory");
    for written in [
        format!("{} \n", territory.display()),
        format!("{}\r\n", territory.display()),
    ] {
        std::fs::write(&key, &written).unwrap();
        let mut client = fx.client();
        client.send(&opening("log", "a1"));
        assert_eq!(
            client.line(),
            open_line(),
            "{written:?} names the territory"
        );
    }
}

/// **A reading connector that pauses is not closed** (section 8.6): behind a
/// backlog of 4 MiB the service's own read fills the queue to 1 MiB at once,
/// and a connector that takes one line, pauses for many ticks well inside the
/// 1 second stall, then reads on, receives every line and no `log_behind`.
/// Perturbation: close at 1 MiB standing, with no stall, and the pausing
/// connector is closed.
#[test]
fn a_reading_connector_that_pauses_is_not_closed() {
    let fx = fixture("log-pause");
    let mut client = fx.opened("log");
    let lines = 1024;
    let pad = "b".repeat(4000);
    let line = format!("{{\"pad\":\"{pad}\"}}\n");
    fx.append(&line.repeat(lines));
    let mut text = String::new();
    client.reader.read_line(&mut text).unwrap();
    assert_log_message(&text, "pad", &pad);
    std::thread::sleep(Duration::from_millis(300));
    let mut got = 1;
    while got < lines {
        text.clear();
        match client.reader.read_line(&mut text) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                assert!(!text.contains("log_behind"), "no log_behind after a pause");
                assert_log_message(&text, "pad", &pad);
                got += 1;
            }
        }
    }
    assert_eq!(got, lines, "every line arrives");
}

/// **A half-closed control connection reads its end while the run goes on**
/// (section 8.4, S4): the verb's watch is dropped once the peek before the
/// run has answered, so the service's close reaches the connector with the
/// run still standing. Perturbation: keep the watch for the run and the
/// connector reads no end until the run ends.
#[test]
fn a_half_close_after_started_reads_its_end_before_the_run_ends() {
    let fx = fixture("half-close");
    fx.put("granted", "load\n");
    fx.put("run-load", WAIT_FOR_RELEASE);
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(client.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    client.stream.shutdown(std::net::Shutdown::Write).unwrap();
    client
        .stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    assert!(client.closed(), "the end arrives while the run stands");
    let mut other = fx.opened("control");
    other.send(RUN_ASK);
    assert_eq!(
        other.value()["run"]["standing"][0]["run"],
        "0000000000000001",
        "the run still stands"
    );
    fx.put("release", "");
    eventually("the run ends", || {
        other.send(RUN_ASK);
        other.value()["run"]["ended"]["ran"]["answer"]["verb"] == "load"
    });
}

/// **A connector that does not read is closed past 1 MiB unsent**, section
/// 8.6: it takes no byte for past the 1 second stall. Perturbation: no bound
/// and the connection stays open.
#[test]
fn a_log_connector_that_does_not_read_is_closed() {
    let fx = fixture("log-behind");
    let mut client = fx.opened("log");
    let line = format!("{{\"pad\":\"{}\"}}\n", "b".repeat(4000));
    fx.append(&line.repeat(1024));
    std::thread::sleep(Duration::from_millis(1800));
    let mut all = Vec::new();
    client.reader.read_to_end(&mut all).unwrap();
    assert!(
        all.len() < 2 * 1024 * 1024,
        "closed with most of 4 MiB unsent: {}",
        all.len()
    );
}

/// **A burst after a pause below 1 MiB gets its whole second** (#667's second
/// review, section 8.6): the queue stands past the socket's buffer and under
/// 1 MiB while the connector pauses past the stall, then a burst fills it to
/// 1 MiB, and a connector that reads on within the second receives every line
/// and no `log_behind`. Perturbation: restart the stall only on an empty
/// queue, and the pause below 1 MiB counts, so the burst closes the
/// connection at its first tick.
#[test]
fn a_burst_after_a_pause_below_the_limit_is_not_closed() {
    // **The sockets' buffers are set, not the host's**: the service's send
    // buffer and the client's receive buffer at 64 KiB each, which the kernel
    // doubles, so the first batch outruns them on any host and the queue
    // stands through the pause, below 1 MiB (#667's third review).
    use nix::sys::socket::{getsockopt, setsockopt, sockopt};
    const SET: usize = 64 * 1024;
    let fx = fixture_with("log-burst-after-pause", |service| {
        service.log_send_buffer = Some(SET);
    });
    let mut client = fx.opened("log");
    setsockopt(&client.stream, sockopt::RcvBuf, &SET).unwrap();
    let pad = "c".repeat(1000);
    let line = format!("{{\"pad\":\"{pad}\"}}\n");
    let (first, burst) = (600, 4096);
    let held = 2 * SET + getsockopt(&client.stream, sockopt::RcvBuf).unwrap();
    assert!(
        first * line.len() > held + 64 * 1024 && first * line.len() < LOG_UNSENT,
        "the first batch ({} bytes) stands above the buffers ({held}) and below 1 MiB",
        first * line.len()
    );
    client
        .stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    fx.append(&line.repeat(first));
    std::thread::sleep(Duration::from_millis(1300));
    fx.append(&line.repeat(burst));
    std::thread::sleep(Duration::from_millis(300));
    let mut got = 0;
    let mut text = String::new();
    while got < first + burst {
        text.clear();
        match client.reader.read_line(&mut text) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                assert!(
                    !text.contains("log_behind"),
                    "no log_behind: {got} lines in"
                );
                assert_log_message(&text, "pad", &pad);
                got += 1;
            }
        }
    }
    assert_eq!(got, first + burst, "every line arrives");
}

/// **The opening's line boundary is read off the history kept** (#667's
/// second review): the last byte of `Before` says whether the length ends
/// inside a line, and a length past 0 with no byte kept before it is a
/// boundary nothing verifies, which the log refuses to open on.
/// Perturbations: take the first byte kept, and a history ending in a newline
/// after other bytes reads inside a line; open on no history, and the
/// unverified boundary reads as a line's start.
#[test]
fn the_opening_boundary_is_the_kept_history_s_last_byte() {
    assert_eq!(boundary(&Before(b"one\ntwo".to_vec()), 8), Some(true));
    assert_eq!(boundary(&Before(b"one\ntwo\n".to_vec()), 9), Some(false));
    assert_eq!(boundary(&Before(b"x\n".to_vec()), 2), Some(false));
    assert_eq!(boundary(&Before(b"\nx".to_vec()), 2), Some(true));
    assert_eq!(boundary(&Before::default(), 0), Some(false));
    assert_eq!(boundary(&Before::default(), 5), None);
    // A length the file no longer reaches, as after a cut between the length's
    // read and the history's: the history reads nothing, and the boundary is
    // none.
    let fx = fixture("log-boundary");
    let path = fx.dir.join("short.log");
    std::fs::write(&path, b"ab").unwrap();
    let file = std::fs::File::open(&path).unwrap();
    assert_eq!(boundary(&Before::read(&file, 10), 10), None);
    assert_eq!(boundary(&Before::read(&file, 2), 2), Some(true));
}

// ---------------------------------------------------------------------------
// The transcript
// ---------------------------------------------------------------------------

/// The exchanges of section 8 as the service's tests make them, one line
/// each, kept here as the fixture of what the service sends.
const TRANSCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/service-transcript.ndjson"
);

struct Recorder {
    lines: Vec<String>,
}

impl Recorder {
    fn put(&mut self, case: &str, from: &str, line: &str) {
        self.lines.push(object(&[
            ("case", js(case)),
            ("from", js(from)),
            ("line", js(line)),
        ]));
    }
    fn ask(&mut self, case: &str, client: &mut Client, line: &str) {
        self.put(case, "connector", line);
        client.send(line);
    }
    fn answer(&mut self, case: &str, client: &mut Client) -> String {
        let line = client.line();
        self.put(case, "service", &line);
        line
    }
}

/// **The transcript is the service's own**: each exchange run against the
/// service and recorded, then compared with the fixture byte for byte.
/// `WEAVER_ADMIN_SERVICE_TRANSCRIPT=write` writes it instead.
#[test]
fn the_transcript_is_the_services_own() {
    let fx = fixture("transcript");
    let uid = nix::unistd::getuid().as_raw();
    let mut r = Recorder { lines: Vec::new() };
    for (case, line) in [
        (
            "opening refused: version",
            r#"{"weaver_admin":{"version":12,"purpose":"control","agent":"a1"}}"#.to_string(),
        ),
        (
            "opening refused: purpose",
            r#"{"weaver_admin":{"version":1,"purpose":"pairing","agent":"a1"}}"#.to_string(),
        ),
        ("opening refused: name", opening("control", "admin")),
        ("opening refused: relay", opening("trace", "a1")),
    ] {
        let mut client = fx.client();
        r.ask(case, &mut client, &line);
        r.answer(case, &mut client);
    }
    fx.put("granted", "show\nload\nunload\n");
    fx.put(
        "run-load",
        "printf '{\"lifecycle-answer\":{\"agent\":\"a1\",\"state\":\"Serving\"}}\\n'; exit 0\n",
    );
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut c = fx.client();
    r.ask("control", &mut c, &opening("control", "a1"));
    r.answer("control", &mut c);
    r.ask("grants", &mut c, r#"{"grants":{}}"#);
    r.answer("grants", &mut c);
    r.ask("baseline", &mut c, RUN_ASK);
    r.answer("baseline", &mut c);
    r.ask("verb ran", &mut c, &verb_ask("load"));
    r.answer("verb ran", &mut c);
    r.answer("verb ran", &mut c);
    r.ask("verb not granted", &mut c, &verb_ask("stop"));
    r.answer("verb not granted", &mut c);
    r.ask("verb unknown", &mut c, &verb_ask("reboot"));
    r.answer("verb unknown", &mut c);
    r.ask("ask unknown", &mut c, r#"{"pairing":{}}"#);
    r.answer("ask unknown", &mut c);
    r.ask(
        "verb standing",
        &mut c,
        r#"{"verb":{"verb":"unload","principal":{"kind":"server"}}}"#,
    );
    r.answer("verb standing", &mut c);
    let mut d = fx.client();
    r.ask("busy", &mut d, &opening("control", "a1"));
    r.answer("busy", &mut d);
    r.ask("busy", &mut d, &verb_ask("load"));
    r.answer("busy", &mut d);
    r.ask("run standing", &mut d, RUN_ASK);
    r.answer("run standing", &mut d);
    fx.put("release", "");
    r.answer("verb standing", &mut c);
    r.ask("run ended", &mut d, RUN_ASK);
    r.answer("run ended", &mut d);
    let mut l = fx.client();
    r.ask("log", &mut l, &opening("log", "a1"));
    r.answer("log", &mut l);
    fx.append(&format!("{{\"wall_ms\":1,\"command\":\"weaver-admin load a1\",\"uid\":{uid},\"verb\":\"load\",\"agent\":\"a1\",\"outcome\":\"ready\"}}\n"));
    let line = l.line().replace(&format!("\"uid\":{uid}"), "\"uid\":992");
    r.put("log", "service", &line);
    fx.append("a line that is no object\n");
    r.answer("log", &mut l);
    fx.append(&format!("{}\n", "o".repeat(9000)));
    r.answer("log", &mut l);
    std::fs::write(fx.log_path(), "").unwrap();
    r.answer("log", &mut l);
    // Version 2's exchanges that are lines alone, after version 1's, so the
    // rows and the run ids before them stand as they were.
    fx.put("granted", "show\nload\nunload\nread-loop\n");
    fx.put(
        "run-read-loop",
        "printf '{\"kind\":\"no_loop\"}\\n'; exit 0\n",
    );
    r.ask("loop at version 1", &mut c, LOOP_ASK);
    r.answer("loop at version 1", &mut c);
    let mut v = fx.client();
    r.ask("control at version 2", &mut v, &opening_v2("control"));
    r.answer("control at version 2", &mut v);
    r.ask("grants at version 2", &mut v, r#"{"grants":{}}"#);
    r.answer("grants at version 2", &mut v);
    r.ask("loop none", &mut v, LOOP_ASK);
    r.answer("loop none", &mut v);
    r.answer("loop none", &mut v);
    r.ask("verb names a root line", &mut v, &verb_ask("read-loop"));
    r.answer("verb names a root line", &mut v);
    r.ask(
        "length outside install_loop",
        &mut v,
        r#"{"loop":{"length":1,"principal":{"kind":"server"}}}"#,
    );
    r.answer("length outside install_loop", &mut v);
    // Version 3's exchanges that are lines alone, after version 2's.
    fx.put("granted", "show\ngate-request\n");
    fx.put(
        "run-gate-request",
        "printf '{\"kind\":\"gate_request\",\"request\":\"PEM\"}\\n'; exit 0\n",
    );
    let mut g = fx.client();
    r.ask("control at version 3", &mut g, &opening_v3("control"));
    r.answer("control at version 3", &mut g);
    r.ask("grants at version 3", &mut g, r#"{"grants":{}}"#);
    r.answer("grants at version 3", &mut g);
    r.ask("gate request", &mut g, GATE_REQUEST_ASK);
    r.answer("gate request", &mut g);
    r.answer("gate request", &mut g);
    r.ask("gate adopt not granted", &mut g, &adopt_ask(ANSWER_BYTES));
    let _ = g.stream.write_all(ANSWER_BYTES);
    r.answer("gate adopt not granted", &mut g);
    r.ask(
        "length outside install_loop and gate_adopt",
        &mut g,
        r#"{"gate_request":{"length":1,"principal":{"kind":"server"}}}"#,
    );
    r.answer("length outside install_loop and gate_adopt", &mut g);
    // Version 4's exchanges that are lines alone, after version 3's.
    fx.put("granted", "show\nrestore\nread-prompt\nlist-save-points\n");
    fx.put(
        "run-read-prompt",
        "printf '{\"kind\":\"no_prompt\"}\\n'; exit 0\n",
    );
    fx.put(
        "run-list-save-points",
        "printf '{\"kind\":\"save_points\",\"lines\":[]}\\n'; exit 0\n",
    );
    fx.put(
        "run-restore",
        "cat >/dev/null; printf '{\"kind\":\"restore_unnamed\"}\\n'; exit 1\n",
    );
    let mut p = fx.client();
    r.ask("control at version 4", &mut p, &opening_v4("control"));
    r.answer("control at version 4", &mut p);
    r.ask("grants at version 4", &mut p, r#"{"grants":{}}"#);
    r.answer("grants at version 4", &mut p);
    r.ask("prompt none", &mut p, PROMPT_ASK);
    r.answer("prompt none", &mut p);
    r.answer("prompt none", &mut p);
    r.ask("save points", &mut p, SAVE_POINTS_ASK);
    r.answer("save points", &mut p);
    r.answer("save points", &mut p);
    r.ask("restore named", &mut p, &restore_named_ask(PUBLISHED));
    r.answer("restore named", &mut p);
    r.answer("restore named", &mut p);
    r.ask(
        "install prompt not granted",
        &mut p,
        &install_prompt_ask(PROMPT),
    );
    let _ = p.stream.write_all(PROMPT);
    r.answer("install prompt not granted", &mut p);
    r.ask(
        "length outside the three framed asks",
        &mut p,
        r#"{"prompt":{"length":1,"principal":{"kind":"server"}}}"#,
    );
    r.answer("length outside the three framed asks", &mut p);
    // Version 5's one ask, after version 4's: the model's check, its three
    // answers, and the ask on a version 4 connection.
    fx.put("granted", "check-model\n");
    let mut m = fx.client();
    r.ask("control at version 5", &mut m, &opening_v5("control"));
    r.answer("control at version 5", &mut m);
    r.ask("grants at version 5", &mut m, r#"{"grants":{}}"#);
    r.answer("grants at version 5", &mut m);
    for (case, script) in [
        (
            "model checked",
            r#"printf '%s\n' '{"kind":"model_checked","file_type":"bf16","files":1,"artifact":"/mnt/weaver/models/base.gguf"}'; exit 0"#,
        ),
        (
            "model mismatch",
            r#"printf '%s\n' '{"kind":"model_mismatch","check":"file-type","declared":"bf16","found":"1","path":"/mnt/weaver/models/base.gguf"}'; exit 1"#,
        ),
        (
            "model unread",
            r#"printf '%s\n' '{"kind":"model_unread","path":"/mnt/weaver/models/base.gguf","reason":"custody"}'; exit 1"#,
        ),
    ] {
        fx.put("run-check-model", &format!("{script}\n"));
        r.ask(case, &mut m, CHECK_MODEL_ASK);
        r.answer(case, &mut m);
        r.answer(case, &mut m);
    }
    let mut q = fx.client();
    r.ask("check model at version 4", &mut q, &opening_v4("control"));
    r.answer("check model at version 4", &mut q);
    r.ask("check model at version 4", &mut q, CHECK_MODEL_ASK);
    r.answer("check model at version 4", &mut q);
    // Version 6's one ask, after version 5's: the state seeded, refused for
    // its entries, the ask on a version 5 connection, and `length` outside
    // the four framed asks.
    fx.put("granted", "seed\n");
    let mut z = fx.client();
    r.ask("control at version 6", &mut z, &opening_v6("control"));
    r.answer("control at version 6", &mut z);
    r.ask("grants at version 6", &mut z, r#"{"grants":{}}"#);
    r.answer("grants at version 6", &mut z);
    for (case, script) in [
        (
            "state seeded",
            format!(
                "cat >/dev/null; printf '%s\\n' '{}'; exit 0",
                state_seeded_answer()
            ),
        ),
        (
            "state refused: entries",
            r#"cat >/dev/null; printf '%s\n' '{"kind":"prompt_refused","cause":"entries"}'; exit 1"#
                .to_string(),
        ),
    ] {
        fx.put("run-seed", &format!("{script}\n"));
        r.ask(case, &mut z, &seed_state_ask(STATE));
        let _ = z.stream.write_all(STATE);
        r.answer(case, &mut z);
        r.answer(case, &mut z);
    }
    r.ask(
        "length outside the four framed asks",
        &mut z,
        r#"{"prompt":{"length":1,"principal":{"kind":"server"}}}"#,
    );
    r.answer("length outside the four framed asks", &mut z);
    let mut y = fx.client();
    r.ask("seed state at version 5", &mut y, &opening_v5("control"));
    r.answer("seed state at version 5", &mut y);
    r.ask(
        "seed state at version 5",
        &mut y,
        r#"{"seed_state":{"principal":{"kind":"server"}}}"#,
    );
    r.answer("seed state at version 5", &mut y);
    // Version 7's run's time, after version 6's: a `ran` and a `fault`
    // carrying both members, and `ended` rendered at the asking connection's
    // version, with both at version 7 and neither at version 6.
    fx.put("granted", "load\nunload\n");
    fx.put(
        "run-load",
        "printf '{\"lifecycle-answer\":{\"agent\":\"a1\",\"state\":\"Serving\"}}\\n'; exit 0\n",
    );
    fx.put("run-unload", "exit 0\n");
    let mut t = fx.client();
    r.ask("control at version 7", &mut t, &opening_v7("control"));
    r.answer("control at version 7", &mut t);
    r.ask("grants at version 7", &mut t, r#"{"grants":{}}"#);
    r.answer("grants at version 7", &mut t);
    r.ask("verb ran with its time", &mut t, &verb_ask("load"));
    r.answer("verb ran with its time", &mut t);
    r.answer("verb ran with its time", &mut t);
    r.ask("verb fault with its time", &mut t, &verb_ask("unload"));
    r.answer("verb fault with its time", &mut t);
    r.answer("verb fault with its time", &mut t);
    r.ask("run ended at version 7", &mut t, RUN_ASK);
    r.answer("run ended at version 7", &mut t);
    let mut u = fx.client();
    r.ask("run ended at version 6", &mut u, &opening_v6("control"));
    r.answer("run ended at version 6", &mut u);
    r.ask("run ended at version 6", &mut u, RUN_ASK);
    r.answer("run ended at version 6", &mut u);
    // Version 8's schema laid and Install state, after version 7's: the
    // eighteen grants, a lay laid and a lay refused, an install, the
    // prompt's ask on `install-state`, `seed_state` on its alias, and a
    // `lay_schema` at version 7.
    fx.put("granted", "seed\ncheck-model\nlay-schema\ninstall-state\n");
    let mut v = fx.client();
    r.ask("control at version 8", &mut v, &opening_v8("control"));
    r.answer("control at version 8", &mut v);
    r.ask("grants at version 8", &mut v, r#"{"grants":{}}"#);
    r.answer("grants at version 8", &mut v);
    for (case, script) in [
        (
            "schema laid",
            format!("cat >/dev/null; printf '%s\\n' '{}'; exit 0", schema_laid_answer()),
        ),
        (
            "schema refused: grammar",
            r#"cat >/dev/null; printf '%s\n' '{"kind":"schema_refused","cause":"grammar","field":"table.0.name"}'; exit 1"#
                .to_string(),
        ),
    ] {
        fx.put("run-lay-schema", &format!("{script}\n"));
        r.ask(case, &mut v, &lay_schema_ask(SCHEMA));
        let _ = v.stream.write_all(SCHEMA);
        r.answer(case, &mut v);
        r.answer(case, &mut v);
    }
    fx.put(
        "run-install-state",
        &format!(
            "cat >/dev/null; printf '%s\\n' '{}'; exit 0\n",
            state_seeded_answer()
        ),
    );
    r.ask("state installed", &mut v, &install_state_ask(STATE));
    let _ = v.stream.write_all(STATE);
    r.answer("state installed", &mut v);
    r.answer("state installed", &mut v);
    fx.put(
        "run-seed",
        &format!(
            "cat >/dev/null; printf '%s\\n' '{}'; exit 0\n",
            state_seeded_answer()
        ),
    );
    r.ask("seed state as the alias", &mut v, &seed_state_ask(STATE));
    let _ = v.stream.write_all(STATE);
    r.answer("seed state as the alias", &mut v);
    r.answer("seed state as the alias", &mut v);
    r.ask(
        "length outside the six framed asks",
        &mut v,
        r#"{"prompt":{"length":1,"principal":{"kind":"server"}}}"#,
    );
    r.answer("length outside the six framed asks", &mut v);
    let mut w = fx.client();
    r.ask("lay schema at version 7", &mut w, &opening_v7("control"));
    r.answer("lay schema at version 7", &mut w);
    r.ask(
        "lay schema at version 7",
        &mut w,
        r#"{"lay_schema":{"principal":{"kind":"server"}}}"#,
    );
    r.answer("lay schema at version 7", &mut w);
    // Version 9's three control asks, after version 8's (sections 8.17 to
    // 8.19): the opening and the grants, a held turn released and the same
    // turn then not held, the tables installed and refused for a row, a
    // conversation kept for the next load, and the two asks of another
    // shape, each closing its own connection.
    fx.put(
        "granted",
        "release-turn\nrefuse-turn\ninstall-tables\nset-conversation\n",
    );
    // **The agent's eight control places are freed first** (section 8.7):
    // the connections done with are closed, and the service has seen each
    // close before the next opening.
    drop((m, q, y, t, u, w));
    let freed = Instant::now() + Duration::from_secs(10);
    while fx.service.with_agent("a1", |a| a.control) > 2 {
        assert!(
            Instant::now() < freed,
            "the closed connections free their places"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut n = fx.client();
    r.ask("control at version 9", &mut n, &opening_v9("control"));
    r.answer("control at version 9", &mut n);
    r.ask("grants at version 9", &mut n, r#"{"grants":{}}"#);
    r.answer("grants at version 9", &mut n);
    for (case, script) in [
        (
            "held turn released",
            r#"cat >/dev/null; printf '%s\n' '{"kind":"turn_released","run":"r-1","turn":"7"}'; exit 0"#,
        ),
        (
            "held turn not held",
            r#"cat >/dev/null; printf '%s\n' '{"kind":"not_held","run":"r-1","turn":"7"}'; exit 1"#,
        ),
    ] {
        fx.put("run-release-turn", &format!("{script}\n"));
        r.ask(case, &mut n, &held_turn_ask("release", "r-1", "7"));
        r.answer(case, &mut n);
        r.answer(case, &mut n);
    }
    for (case, script) in [
        (
            "tables installed",
            format!(
                "cat >/dev/null; printf '%s\\n' '{}'; exit 0",
                tables_installed_answer()
            ),
        ),
        (
            "tables refused: a row",
            r#"cat >/dev/null; printf '%s\n' '{"kind":"tables_refused","cause":"check","table":"routes","row":0,"check":"route_own_principal"}'; exit 1"#
                .to_string(),
        ),
    ] {
        fx.put("run-install-tables", &format!("{script}\n"));
        r.ask(case, &mut n, &install_tables_ask(TABLES));
        let _ = n.stream.write_all(TABLES);
        r.answer(case, &mut n);
        r.answer(case, &mut n);
    }
    fx.put(
        "run-set-conversation",
        "cat >/dev/null; printf '%s\\n' '{\"kind\":\"conversation_kept\",\"channel\":0,\"conversation\":\"c-2026-12-16-a\",\"at\":\"next_load\"}'; exit 0\n",
    );
    r.ask(
        "conversation kept",
        &mut n,
        &set_conversation_ask(0.into(), "c-2026-12-16-a".into()),
    );
    r.answer("conversation kept", &mut n);
    r.answer("conversation kept", &mut n);
    let mut o = fx.client();
    r.ask("held turn malformed", &mut o, &opening_v9("control"));
    r.answer("held turn malformed", &mut o);
    r.ask(
        "held turn malformed",
        &mut o,
        &held_turn_ask("release", "r-1", "7").replace(r#""turn":"7""#, r#""turn":7"#),
    );
    r.answer("held turn malformed", &mut o);
    let mut p9 = fx.client();
    r.ask("conversation malformed", &mut p9, &opening_v9("control"));
    r.answer("conversation malformed", &mut p9);
    r.ask(
        "conversation malformed",
        &mut p9,
        &set_conversation_ask(0.into(), "c 1".into()),
    );
    r.answer("conversation malformed", &mut p9);
    // Version 10 (section 8.9): an install by name and its cap, one of
    // another shape, a loop read by name, one not laid, and the list.
    let open = fx.service.with_agent("a1", |a| a.control);
    drop((n, o, p9));
    let freed = Instant::now() + Duration::from_secs(10);
    while fx.service.with_agent("a1", |a| a.control) >= open {
        assert!(
            Instant::now() < freed,
            "the closed connections free their places"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    fx.put("granted", "install-loop\nread-loop\n");
    let mut x = fx.client();
    r.ask("control at version 10", &mut x, &opening_v10("control"));
    r.answer("control at version 10", &mut x);
    fx.put(
        "run-install-loop",
        &format!(
            "cat >/dev/null; printf '%s\\n' '{{\"kind\":\"loop_installed\",\"sha256\":\"{}\",\"bytes\":{},\"name\":\"triage\",\"max_decodes\":8}}'; exit 0\n",
            sha(WIRES),
            WIRES.len()
        ),
    );
    r.ask(
        "loop installed by name",
        &mut x,
        &install_loop_v10_ask(WIRES, "triage", None),
    );
    let _ = x.stream.write_all(WIRES);
    r.answer("loop installed by name", &mut x);
    r.answer("loop installed by name", &mut x);
    fx.put(
        "run-read-loop",
        &format!(
            "cat >/dev/null; printf '%s\\n' '{{\"kind\":\"loop_laid\",\"sha256\":\"{}\",\"bytes\":{},\"laid\":\"{LAID}\",\"name\":\"triage\",\"max_decodes\":8}}'; printf '%s' '{}'; exit 0\n",
            sha(WIRES),
            WIRES.len(),
            std::str::from_utf8(WIRES).unwrap()
        ),
    );
    r.ask("loop read by name", &mut x, &loop_v10_ask("triage"));
    r.answer("loop read by name", &mut x);
    r.answer("loop read by name", &mut x);
    assert_eq!(x.bytes(WIRES.len()), WIRES, "the frame's bytes follow it");
    fx.put(
        "run-read-loop",
        "cat >/dev/null; printf '%s\\n' '{\"kind\":\"no_loop\"}'; exit 0\n",
    );
    r.ask("loop not laid", &mut x, &loop_v10_ask("absent"));
    r.answer("loop not laid", &mut x);
    r.answer("loop not laid", &mut x);
    fx.put(
        "run-read-loop",
        &format!(
            "cat >/dev/null; printf '%s\\n' '{{\"kind\":\"loops_listed\",\"loops\":[{{\"name\":\"default\",\"sha256\":\"{}\",\"bytes\":{},\"laid\":\"{LAID}\",\"max_decodes\":8}},{{\"name\":\"triage\",\"sha256\":\"{}\",\"bytes\":{},\"laid\":\"{LAID}\",\"max_decodes\":3}}]}}'; exit 0\n",
            sha(WIRES),
            WIRES.len(),
            sha(WIRES),
            WIRES.len()
        ),
    );
    r.ask("loops listed", &mut x, LOOPS_ASK);
    r.answer("loops listed", &mut x);
    r.answer("loops listed", &mut x);
    fx.put("granted", "install-loop\nread-loop\nremove-loop\n");
    fx.put(
        "run-remove-loop",
        "cat >/dev/null; printf '%s\\n' '{\"kind\":\"loop_removed\",\"name\":\"triage\"}'; exit 0\n",
    );
    r.ask("loop removed", &mut x, &remove_loop_ask("triage"));
    r.answer("loop removed", &mut x);
    r.answer("loop removed", &mut x);
    fx.put(
        "run-remove-loop",
        "cat >/dev/null; printf '%s\\n' '{\"kind\":\"no_loop\"}'; exit 0\n",
    );
    r.ask(
        "loop to remove not laid",
        &mut x,
        &remove_loop_ask("absent"),
    );
    r.answer("loop to remove not laid", &mut x);
    r.answer("loop to remove not laid", &mut x);
    r.ask(
        "loop installed malformed",
        &mut x,
        &install_loop_v10_ask(WIRES, "TRIAGE", None),
    );
    r.answer("loop installed malformed", &mut x);
    // **Version 11: the trace's feed** (section 8.5), as a catcher meets it.
    // Its opening recorded, so the asks below read at version 11 (CodeRabbit
    // on #844).
    let mut k = fx.client();
    r.ask("control at version 11", &mut k, &opening_v11("control"));
    r.answer("control at version 11", &mut k);
    r.ask("trace_full read", &mut k, r#"{"trace_full":{}}"#);
    r.answer("trace_full read", &mut k);
    r.ask(
        "trace_full refused",
        &mut k,
        r#"{"trace_full":{"buffer":1}}"#,
    );
    r.answer("trace_full refused", &mut k);
    let mut u = fx.client();
    let line = opening_v11("control").replace(r#""a1""#, r#""nobody""#);
    r.ask("trace_full of no agent", &mut u, &line);
    r.answer("trace_full of no agent", &mut u);
    r.ask(
        "trace_full of no agent",
        &mut u,
        r#"{"trace_full":{"on_full":"mark_gap"}}"#,
    );
    r.answer("trace_full of no agent", &mut u);
    let mut w = fx.client();
    let line = opening_v11("intake");
    r.put("intake", "root", &line);
    w.send(&line);
    r.answer("intake", &mut w);
    let line = r#"{"kind":"load","seq":0}"#;
    r.put("intake", "worker", line);
    w.send(line);
    let mut f = fx.client();
    r.ask("feed", &mut f, &opening_v11("trace"));
    r.answer("feed", &mut f);
    r.ask("feed", &mut f, r#"{"from":{"n":1}}"#);
    for _ in 0..3 {
        r.answer("feed", &mut f);
    }
    r.ask("feed taken", &mut f, r#"{"taken":{"n":3}}"#);
    r.answer("feed idle", &mut f);
    drop(w);
    r.answer("feed end", &mut f);
    r.ask("feed again", &mut f, r#"{"from":{"n":1}}"#);
    r.answer("feed again", &mut f);
    r.answer("feed again", &mut f);
    r.ask("feed taken malformed", &mut f, r#"{"taken":{"n":9}}"#);
    r.answer("feed taken malformed", &mut f);
    replay::transcript(&fx, &mut r);
    keep::transcript(&fx, &mut r);
    let mut text = r.lines.join("\n");
    text.push('\n');
    if std::env::var("WEAVER_ADMIN_SERVICE_TRANSCRIPT").as_deref() == Ok("write") {
        std::fs::write(TRANSCRIPT, &text).unwrap();
    }
    let kept = std::fs::read_to_string(TRANSCRIPT).expect("the kept transcript");
    assert_eq!(
        kept, text,
        "the transcript the service makes is the one kept"
    );
}

// ---------------------------------------------------------------------------
// Edges: a line beside the answer, a late exit, a refused thread, a refused
// newer log, a log cut and grown
// ---------------------------------------------------------------------------

/// **A line already waiting when the work answers is outstanding** (section
/// 8.4): it was sent before the answer was, so it is refused, never read as
/// the next ask. With nothing waiting, the answer is taken. Perturbation:
/// take the answer before looking at the connection, and the waiting line
/// reads as a new ask.
#[test]
fn a_line_waiting_when_the_answer_comes_is_outstanding() {
    let (mut ours, mut theirs) = UnixStream::pair().unwrap();
    theirs.write_all(format!("{RUN_ASK}\n").as_bytes()).unwrap();
    let (tx, rx) = mpsc::channel();
    tx.send("final").unwrap();
    assert!(
        matches!(outstanding(&mut ours, &[], &rx), Waited::Outstanding),
        "a line beside the answer is outstanding"
    );
    let (mut ours, _theirs) = UnixStream::pair().unwrap();
    let (tx, rx) = mpsc::channel();
    tx.send("final").unwrap();
    assert!(
        matches!(outstanding(&mut ours, &[], &rx), Waited::Got("final")),
        "with nothing waiting the answer is taken"
    );
}

/// **An exit seen past the deadline is late** (section 8.4): a pause that
/// runs past the deadline and past sudo's exit never makes a grant of it. An
/// exit seen in time is the answer. Perturbation: judge an exit without the
/// deadline, and the late exit reads as exited 0.
#[test]
fn an_exit_seen_past_the_deadline_is_late() {
    let child = |script: &str| {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .stdin(Stdio::null())
            .spawn()
            .unwrap()
    };
    let kept = Arc::new(Mutex::new(Kept::default()));
    let (_done, drained) = mpsc::channel();
    let mut late = child("sleep 0.3");
    let deadline = Instant::now() + Duration::from_millis(100);
    let paused = AtomicBool::new(false);
    let answer = by_deadline(&mut late, deadline, &kept, &drained, || {
        assert!(!paused.swap(true, Ordering::SeqCst), "one pause, past both");
        std::thread::sleep(Duration::from_millis(700));
    });
    assert!(
        matches!(answer, Bounded::Late(_)),
        "an exit seen late is late"
    );
    let mut early = child("exit 0");
    let deadline = Instant::now() + Duration::from_secs(5);
    let answer = by_deadline(&mut early, deadline, &kept, &drained, || {
        std::thread::sleep(Duration::from_millis(5))
    });
    assert!(
        matches!(answer, Bounded::Exited(status, _) if status.code() == Some(0)),
        "an exit seen in time is the answer"
    );
}

/// **A drain the OS will not start runs nothing and holds nothing**: the
/// run's two drains are reserved before sudo starts, so a refused thread is
/// `not_started`, the root program's line is never run, and the agent stands
/// free for the next verb. Perturbation: start sudo before reserving the
/// drains, and the run's line is in the stand-in's argv.
#[test]
fn a_drain_the_os_refuses_runs_nothing_and_holds_nothing() {
    let fx = fixture_with("drain-refused", |service| {
        service.spawn = Box::new(|name, job| {
            if name == "run-stderr" {
                Err(std::io::Error::other("the OS refuses the thread"))
            } else {
                spawn_thread(name, job)
            }
        });
    });
    fx.put("granted", "load\n");
    let mut client = fx.opened("control");
    client.send(&verb_ask("load"));
    assert_eq!(word(&client.value()), "not_started");
    assert!(
        !fx.argv().contains(&fx.run_line("load")),
        "the root program's line never ran: {:?}",
        fx.argv()
    );
    client.send(RUN_ASK);
    let run = client.value();
    assert_eq!(run["run"]["standing"], Value::Array(vec![]), "nothing held");
    assert_eq!(run["run"]["ended"], Value::Null, "nothing kept as ended");
}

/// **A read after a cut and regrow takes nothing** (section 8.6, #667's
/// review): the history before the offset is read from the old file, then the
/// file is rewritten with other bytes, longer than the offset, as a writer that
/// truncates and regrows between the tick's check and the read would leave it.
/// The read at the old offset is refused, so no suffix of the new file goes out
/// without its prefix. An append keeps the history and is taken.
/// Perturbation: the recheck after the read removed, and the new file's bytes
/// are taken.
#[test]
fn a_read_after_a_cut_and_regrow_takes_nothing() {
    use std::io::Write as _;
    let fx = fixture("log-regrow");
    let path = fx.dir.join("admin.log");
    std::fs::write(&path, vec![b'a'; 100]).unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let before = Before::read(&file, 100);
    let mut chunk = vec![0_u8; 256];
    std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"more\n")
        .unwrap();
    assert_eq!(
        read_kept(&file, 100, &before, &mut chunk).unwrap(),
        Some(5),
        "an append is taken"
    );
    std::fs::write(&path, vec![b'b'; 200]).unwrap();
    assert_eq!(
        read_kept(&file, 100, &before, &mut chunk).unwrap(),
        None,
        "a rewrite is refused"
    );
    // **A file cut below the offset after the read is a rewrite** (#667's
    // review): the history's own read fails at the end of the file, which
    // the tick's check reads as no change. Perturbation: judge by the history
    // alone, and the cut file reads as kept.
    std::fs::write(&path, vec![b'a'; 100]).unwrap();
    assert!(kept_after(&file, 100, &before), "the same file is kept");
    std::fs::write(&path, vec![b'a'; 50]).unwrap();
    assert!(
        !kept_after(&file, 100, &before),
        "a file cut below the offset is not"
    );
}

/// **A newer log connection that is refused closes no older one** (section
/// 8.6): one that sends a byte past its opening line is answered `open`, then
/// refused, and the older goes on carrying lines. Perturbation: count the
/// newer connection before it is judged, and the older is closed.
#[test]
fn a_newer_log_connection_that_is_refused_closes_no_older() {
    let fx = fixture("log-refused-newer");
    let mut older = fx.opened("log");
    let mut newer = fx.client();
    newer
        .stream
        .write_all(format!("{}\nx", opening("log", "a1")).as_bytes())
        .unwrap();
    assert_eq!(newer.line(), open_line());
    assert_eq!(word(&newer.value()), "ask_malformed");
    fx.append("{\"after\":1}\n");
    assert_eq!(
        older.value()["log"]["line"]["after"],
        1,
        "the older still carries lines"
    );
}

/// **A log cut and grown past the offset is a truncation** (section 8.6): the
/// file rewritten in place, longer than what was read and never shorter, is
/// the same inode and no shorter, and the bytes before the offset tell it.
/// Perturbation: judge a truncation by the length alone, and the rewritten
/// file's suffix goes out as lines.
#[test]
fn a_log_cut_and_grown_past_the_offset_is_a_truncation() {
    let fx = fixture("log-regrown");
    let mut client = fx.opened("log");
    fx.append("{\"a\":1}\n");
    assert_eq!(client.value()["log"]["line"]["a"], 1);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(fx.log_path())
        .unwrap();
    file.write_all_at(b"{\"b\":22}\n{\"c\":3}\n", 0).unwrap();
    assert_eq!(client.line(), r#"{"log":{"discontinuity":"truncated"}}"#);
    assert_eq!(
        client.value()["log"]["line"]["b"],
        22,
        "the file read again from its start"
    );
}

/// **A newer log connection that closes its side before `open` replaces
/// nothing** (section 8.6): its close stands on the socket when the service
/// looks after sending `open`, so the older goes on carrying lines. The
/// opening and the close are queued on a socket pair before the service holds
/// its end (#667's review), so no schedule lets the service read the opening
/// and replace the older before the close stands.
/// Perturbation: judge the newer by `pending` alone, and the older is
/// closed.
#[test]
fn a_newer_log_connection_closed_before_open_replaces_nothing() {
    let fx = fixture("log-closed-newer");
    let mut older = fx.opened("log");
    let (stream, theirs) = UnixStream::pair().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let reader = std::io::BufReader::new(stream.try_clone().unwrap());
    let mut newer = Client { stream, reader };
    newer.send(&opening("log", "a1"));
    newer.stream.shutdown(std::net::Shutdown::Write).unwrap();
    let service = Arc::clone(&fx.service);
    let peer = Peer {
        connector: true,
        root: false,
    };
    std::thread::spawn(move || connection(&service, theirs, Instant::now(), peer));
    assert_eq!(newer.line(), open_line());
    assert!(newer.closed(), "the newer is closed");
    fx.append("{\"after\":1}\n");
    assert_eq!(
        older.value()["log"]["line"]["after"],
        1,
        "the older still carries lines"
    );
}

// ---------------------------------------------------------------------------
// Version 2: the loop in and out (section 8.9)
// ---------------------------------------------------------------------------

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// The wire file the tests carry. Its first line is an ask's shape, so a
/// frame byte read as a line would show.
const WIRES: &[u8] = b"{\"grants\":{}}\nRECALL_TURNS = 4\n# the end\n";
const LAID: &str = "2026-11-29T23:30:00Z";
const LOOP_ASK: &str = r#"{"loop":{"principal":{"kind":"server"}}}"#;

fn install_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"install_loop":{{"length":{},"sha256":"{}","principal":{{"kind":"server"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

/// The ask's line, then its bytes.
fn send_install(client: &mut Client, bytes: &[u8]) {
    client
        .stream
        .write_all(format!("{}\n", install_ask(bytes)).as_bytes())
        .unwrap();
    client.stream.write_all(bytes).unwrap();
}

/// **Each version opens as it was written**, section 8.2: a version 1
/// opening is answered `open` at version 1, a version 2 opening at version
/// 2, a version 3 opening at version 3, a version 4 opening at version 4
/// and a version 5 opening at version 5, on a control and a log connection.
/// Perturbation: answer every opening at the service's own version, and the
/// version 1 open reads 5.
#[test]
fn each_version_opens_as_written() {
    let fx = fixture("versions");
    let _ = fx.opened("control");
    let _ = fx.opened_v2();
    let _ = fx.opened_v3();
    let _ = fx.opened_v4();
    let _ = fx.opened_v5();
    let mut log = fx.client();
    log.send(&opening_v2("log"));
    assert_eq!(
        log.line(),
        format!(r#"{{"open":{{"version":2,"instance":"{INSTANCE}"}}}}"#)
    );
    let mut log = fx.client();
    log.send(&opening_v3("log"));
    assert_eq!(
        log.line(),
        format!(r#"{{"open":{{"version":3,"instance":"{INSTANCE}"}}}}"#)
    );
}

/// **A version 2 grants answer names the loop's two lines after the
/// eight**, section 8.3, each read in turn, and a version 1 answer reads the
/// eight alone. Perturbations: read the two at version 1, and its reads are
/// ten; leave them out at version 2, and its answer is short.
#[test]
fn the_grants_of_version_2_name_the_loops_two_lines_after_the_eight() {
    let fx = fixture("grants-v2");
    fx.put("granted", "read-loop\nshow\ninstall-loop\n");
    let mut two = fx.opened_v2();
    two.send(r#"{"grants":{}}"#);
    assert_eq!(
        two.line(),
        r#"{"grants":{"verbs":["show","install-loop","read-loop"]}}"#
    );
    let reads: Vec<String> = VERBS
        .iter()
        .chain(LOOP_LINES.iter())
        .map(|v| fx.read_line(v))
        .collect();
    assert_eq!(fx.argv(), reads, "ten reads, in the list's order");
    let mut one = fx.opened("control");
    one.send(r#"{"grants":{}}"#);
    assert_eq!(one.line(), r#"{"grants":{"verbs":["show"]}}"#);
    assert_eq!(fx.argv().len(), 18, "version 1 reads the eight alone");
}

/// **The loop asks are version 2's alone**, sections 8.2 and 8.9: at
/// version 1 `loop`, and an `install_loop` not naming `length`, is
/// `ask_unknown` and the connection stands, and an ask naming `length`, an
/// `install_loop` among them, is `ask_malformed` and closes it.
/// At version 2 an ask naming `length` other than `install_loop` closes it,
/// and a `verb` naming either root line is `verb_unknown`. Nothing is read
/// or run. Perturbations: judge every ask at version 2, and version 1's
/// `loop` runs; let `length` pass on any version 2 ask, and the `loop`
/// naming it is answered.
#[test]
fn the_loop_asks_are_version_2_s_alone() {
    let fx = fixture("asks-v2");
    fx.put("granted", "read-loop\ninstall-loop\n");
    let mut c = fx.opened("control");
    c.send(LOOP_ASK);
    assert_eq!(word(&c.value()), "ask_unknown");
    c.send(r#"{"install_loop":{"principal":{"kind":"server"}}}"#);
    assert_eq!(word(&c.value()), "ask_unknown", "without length, unknown");
    c.send(&install_ask(WIRES));
    assert_eq!(word(&c.value()), "ask_malformed");
    assert!(c.closed());
    let mut c = fx.opened_v2();
    c.send(&verb_ask("install-loop"));
    assert_eq!(word(&c.value()), "verb_unknown");
    c.send(&verb_ask("read-loop"));
    assert_eq!(word(&c.value()), "verb_unknown");
    c.send(r#"{"loop":{"length":1,"principal":{"kind":"server"}}}"#);
    assert_eq!(word(&c.value()), "ask_malformed");
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **An `install_loop` that frames nothing closes the connection**,
/// section 8.9: a length out of 1 to 262144 or not an integer, a sha256 not
/// 64 lowercase hex characters, or a principal of another shape, is
/// `ask_malformed`, and nothing is read or run, while a frame of 1 or of
/// 262144 bytes is taken. Perturbation: admit a length of 262145, and its
/// row is refused for its late bytes instead of its line.
#[test]
fn an_install_loop_that_frames_nothing_closes_the_connection() {
    let fx = fixture("frame-shape");
    let good = sha(WIRES);
    let server = r#"{"kind":"server"}"#;
    let ask = |length: &str, sha256: &str, principal: &str| {
        format!(
            r#"{{"install_loop":{{"length":{length},"sha256":{sha256},"principal":{principal}}}}}"#
        )
    };
    let quoted = format!("\"{good}\"");
    for line in [
        ask("0", &quoted, server),
        ask("262145", &quoted, server),
        ask("\"5\"", &quoted, server),
        ask("1.5", &quoted, server),
        ask("-1", &quoted, server),
        ask("5", &format!("\"{}\"", good.to_uppercase()), server),
        ask("5", &format!("\"{}\"", &good[..63]), server),
        ask("5", "null", server),
        ask("5", &quoted, r#"{"kind":"robot"}"#),
        format!(r#"{{"install_loop":{{"length":5,"sha256":"{good}"}}}}"#),
        format!(r#"{{"install_loop":{{"sha256":"{good}","principal":{server}}}}}"#),
    ] {
        let mut c = fx.opened_v2();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line}");
        // The line's own refusal, never the late bytes' a frame admitted and
        // not sent would meet.
        let detail = refused["refused"]["detail"].as_str().unwrap_or("");
        assert!(!detail.contains("arrive"), "{line}: {detail}");
        assert!(c.closed(), "{line}");
    }
    assert!(fx.argv().is_empty());
    // Both ends of the range frame: their bytes taken, the grant then read.
    for length in [1, FRAME_BOUND] {
        let bytes = vec![b'#'; length];
        let mut c = fx.opened_v2();
        send_install(&mut c, &bytes);
        assert_eq!(word(&c.value()), "not_granted", "a frame of {length}");
        c.send(RUN_ASK);
        assert!(c.value().get("run").is_some(), "the connection stands");
    }
}

/// **An `install_loop`'s bytes reach the root program as they arrived**,
/// section 8.9: once its grant's read on the `install-loop` line answers
/// granted, the root program's standard input is exactly
/// `{"length":N,"sha256":"<hex>"}`, a newline, the bytes, then its end, the
/// principal left out, and its object comes back as `ran`. Bytes shaped as
/// an ask are the frame's. Machine A holds the run and keeps it as `ended`,
/// and the service's own log keeps its principal. Perturbations: write the
/// principal into the header, or drop its newline, and the input differs;
/// take the run beside others, and it is not kept.
#[test]
fn an_install_loop_hands_the_root_program_its_frame() {
    let fx = fixture("install");
    fx.put("granted", "install-loop\n");
    fx.put(
        "run-install-loop",
        "cat >\"$d/stdin\"\nprintf '{\"kind\":\"loop_installed\",\"sha256\":\"s\",\"bytes\":45}\\n'\nexit 0\n",
    );
    let mut c = fx.opened_v2();
    send_install(&mut c, WIRES);
    assert_eq!(c.value()["started"]["run"], "0000000000000001");
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "install-loop");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "loop_installed");
    // **Below version 10 the install is the loop `default`'s** (the
    // planning seat's answer of 2026-12-17), at the default cap.
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\",\"name\":\"default\"}}\n",
        WIRES.len(),
        sha(WIRES)
    )
    .into_bytes();
    want.extend_from_slice(WIRES);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("install-loop"), fx.run_line("install-loop")]
    );
    c.send(RUN_ASK);
    let run = c.value();
    assert_eq!(run["run"]["ended"]["ran"]["verb"], "install-loop");
    let log = fx.log.text();
    assert!(
        log.lines().any(|l| l.contains("\"event\":\"run\"")
            && l.contains("\"verb\":\"install-loop\"")
            && l.contains("\"principal\":{\"kind\":\"server\"}")),
        "{log}"
    );
}

/// **Bytes that do not all arrive within the wait start nothing**, section
/// 8.9 (K10): `ask_malformed` and the close, with no grant read, and a close
/// before the last byte starts nothing either. Perturbation: read the grant
/// before the bytes, and a read is made.
#[test]
fn an_install_loop_whose_bytes_run_late_starts_nothing() {
    let fx = fixture("install-late");
    fx.put("granted", "install-loop\n");
    let mut c = fx.opened_v2();
    // The wait runs from the line, so the clock starts before it is sent:
    // started after, it would read less than the wait the service kept.
    let asked = Instant::now();
    c.stream
        .write_all(format!("{}\n", install_ask(WIRES)).as_bytes())
        .unwrap();
    c.stream.write_all(&WIRES[..10]).unwrap();
    assert_eq!(word(&c.value()), "ask_malformed");
    assert!(asked.elapsed() >= Duration::from_millis(600));
    assert!(c.closed());
    let mut d = fx.opened_v2();
    d.stream
        .write_all(format!("{}\n", install_ask(WIRES)).as_bytes())
        .unwrap();
    d.stream.write_all(&WIRES[..10]).unwrap();
    d.stream.shutdown(std::net::Shutdown::Write).unwrap();
    assert!(d.closed());
    std::thread::sleep(Duration::from_millis(200));
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **An `install_loop` is a verb ask in its grant and machine A**, section
/// 8.9: not granted is `not_granted` with no run, the connection standing;
/// beside a standing run it is `busy` naming that run. A `loop` starts beside
/// the run, answers `none` where no loop is laid, and is never kept: `ended`
/// is the standing run's once it ends. Perturbations: let the install beside
/// a run, and it runs; hold the read in machine A, and it is `busy`, or kept.
#[test]
fn an_install_loop_is_a_verb_and_a_loop_read_starts_beside_any_run() {
    let fx = fixture("install-a");
    let mut c = fx.opened_v2();
    send_install(&mut c, WIRES);
    let refused = c.value();
    assert_eq!(word(&refused), "not_granted");
    assert_eq!(
        refused["refused"]["detail"],
        "the grant read of the root line install-loop answers not granted"
    );
    assert_eq!(fx.argv(), vec![fx.read_line("install-loop")]);
    fx.put("granted", "install-loop\nunload\nread-loop\n");
    fx.put("run-unload", WAIT_FOR_RELEASE);
    fx.put(
        "run-read-loop",
        "printf '{\"kind\":\"no_loop\"}\\n'; exit 0\n",
    );
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    let unload = u.value()["started"]["run"].as_str().unwrap().to_string();
    send_install(&mut c, WIRES);
    let busy = c.value();
    assert_eq!(word(&busy), "busy");
    assert_eq!(busy["refused"]["run"], unload.as_str());
    c.send(LOOP_ASK);
    assert!(c.value().get("started").is_some());
    assert_eq!(c.line(), r#"{"loop":{"none":{}}}"#);
    c.send(RUN_ASK);
    let run = c.value();
    assert_eq!(run["run"]["standing"][0]["verb"], "unload");
    assert_eq!(run["run"]["standing"].as_array().unwrap().len(), 1);
    fx.put("release", "");
    assert!(u.value().get("ran").is_some());
    c.send(RUN_ASK);
    assert_eq!(c.value()["run"]["ended"]["ran"]["verb"], "unload");
}

/// **A loop read sends its frame whole**, section 8.9: the root program's
/// header and exactly its bytes, their count and sha256 agreeing, become
/// `{"loop":{"length","sha256","laid"}}` and the bytes, and the connection
/// stands for the next ask, where `ended` is still none. Perturbation: drop
/// the bytes after the line, and the next ask reads them short.
#[test]
fn a_loop_read_sends_the_frame_the_root_program_wrote() {
    let fx = fixture("loop");
    fx.put("granted", "read-loop\n");
    std::fs::write(fx.dir.join("wires"), WIRES).unwrap();
    let header = format!(
        r#"{{"kind":"loop_laid","sha256":"{}","bytes":{},"laid":"{LAID}","name":"default","max_decodes":8}}"#,
        sha(WIRES),
        WIRES.len()
    );
    fx.put(
        "run-read-loop",
        &format!("cat >\"$d/stdin\"; printf '%s\\n' '{header}'; cat \"$d/wires\"; exit 0\n"),
    );
    let mut c = fx.opened_v2();
    c.send(LOOP_ASK);
    assert_eq!(c.value()["started"]["run"], "0000000000000001");
    assert_eq!(
        c.line(),
        format!(
            r#"{{"loop":{{"length":{},"sha256":"{}","laid":"{LAID}"}}}}"#,
            WIRES.len(),
            sha(WIRES)
        )
    );
    assert_eq!(c.bytes(WIRES.len()), WIRES);
    // **Below version 10 the read asks for the loop `default`.**
    assert_eq!(
        std::fs::read(fx.dir.join("stdin")).unwrap(),
        b"{\"name\":\"default\"}\n"
    );
    c.send(RUN_ASK);
    let run = c.value();
    assert_eq!(run["run"]["ended"], Value::Null);
    assert_eq!(run["run"]["standing"], serde_json::json!([]));
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("read-loop"), fx.run_line("read-loop")]
    );
}

/// **`laid` is a day its month has in that year** (section 8.9): every real
/// day admitted, a leap day of a leap year and of a fourth century among
/// them, and no other. Perturbations: February always 28 days, the century
/// rule or the fourth-century rule dropped, or April given 31, and a row
/// fails.
#[test]
fn laid_is_a_day_its_month_has_in_that_year() {
    for admitted in [
        "2028-02-29T00:00:00Z",
        "2000-02-29T00:00:00Z",
        "2026-02-28T23:59:59Z",
        "2026-01-31T12:00:00Z",
        "2026-12-31T12:00:00Z",
        "2026-04-30T12:00:00Z",
    ] {
        assert!(utc_second(admitted), "{admitted} is a day");
    }
    for refused in [
        "2026-02-29T00:00:00Z",
        "2100-02-29T00:00:00Z",
        "2026-04-31T00:00:00Z",
        "2026-06-31T00:00:00Z",
        "2026-01-00T00:00:00Z",
    ] {
        assert!(!utc_second(refused), "{refused} is no day");
    }
}

/// **A loop read that is no frame is `none`, `ran` or a `fault`, never part
/// of a frame**, section 8.9: `no_loop` alone is `none`, a refusal at exit
/// 1 is `ran`, and a short count, bytes past the count, a digest that
/// differs, a header of another shape (a `laid` out of its layout or its
/// ranges, a day its month does not have among them, a member past its four) or past 4096 bytes, another answer, bytes
/// after `no_loop`, or another exit is a `fault`. The connection stands after
/// each, no frame byte sent. Perturbations: skip the digest check, or the
/// count's, admit a header of any member count, judge `laid` by its layout alone, or admit
/// bytes after `no_loop`, and a row sends a frame or `none`.
#[test]
fn a_loop_read_that_is_no_frame_is_none_ran_or_fault() {
    let fx = fixture("loop-faults");
    fx.put("granted", "read-loop\n");
    std::fs::write(fx.dir.join("wires"), WIRES).unwrap();
    let n = WIRES.len();
    let good = sha(WIRES);
    let header = |sha256: &str, laid: &str| {
        format!(
            r#"{{"kind":"loop_laid","sha256":"{sha256}","bytes":{n},"laid":"{laid}","name":"default","max_decodes":8}}"#
        )
    };
    let with = |head: String, body: &str, exit: u8| {
        format!("printf '%s\\n' '{head}'; {body}; exit {exit}")
    };
    let zeros = "0".repeat(64);
    // A count that disagrees with the bytes beside a digest that agrees.
    let miscounted = |count: usize| {
        with(
            format!(
                r#"{{"kind":"loop_laid","sha256":"{good}","bytes":{count},"laid":"{LAID}","name":"default","max_decodes":8}}"#
            ),
            "cat \"$d/wires\"",
            0,
        )
    };
    let cases: Vec<(String, &str)> = vec![
        ("printf '{\"kind\":\"no_loop\"}\\n'; exit 0".into(), "none"),
        (miscounted(n - 1), "fault"),
        (miscounted(n + 1), "fault"),
        (
            "printf '{\"kind\":\"boundary_unverified\"}\\n'; exit 1".into(),
            "ran",
        ),
        (
            "printf '{\"kind\":\"no_loop\"}\\n'; printf x; exit 0".into(),
            "fault",
        ),
        (
            with(
                header(&good, LAID),
                &format!("head -c {} \"$d/wires\"", n - 1),
                0,
            ),
            "fault",
        ),
        (
            with(header(&good, LAID), "cat \"$d/wires\"; printf x", 0),
            "fault",
        ),
        (with(header(&zeros, LAID), "cat \"$d/wires\"", 0), "fault"),
        (
            with(header(&good, "yesterday"), "cat \"$d/wires\"", 0),
            "fault",
        ),
        (with(header(&good, LAID), "cat \"$d/wires\"", 2), "fault"),
        (
            with(header(&good, "2026-02-29T23:30:00Z"), "cat \"$d/wires\"", 0),
            "fault",
        ),
        (
            with(header(&good, "2100-02-29T23:30:00Z"), "cat \"$d/wires\"", 0),
            "fault",
        ),
        (
            with(header(&good, "2026-04-31T23:30:00Z"), "cat \"$d/wires\"", 0),
            "fault",
        ),
        (
            with(header(&good, "2026-13-29T23:30:00Z"), "cat \"$d/wires\"", 0),
            "fault",
        ),
        (
            with(header(&good, "2026-11-29T24:30:00Z"), "cat \"$d/wires\"", 0),
            "fault",
        ),
        (
            with(
                format!(
                    r#"{{"kind":"loop_laid","sha256":"{good}","bytes":{n},"laid":"{LAID}","agent":"a1"}}"#
                ),
                "cat \"$d/wires\"",
                0,
            ),
            "fault",
        ),
        (
            "printf '{\"kind\":\"state\",\"state\":\"idle\"}\\n'; exit 0".into(),
            "fault",
        ),
        (
            "head -c 5000 /dev/zero | tr '\\0' a; exit 0".into(),
            "fault",
        ),
    ];
    for (script, expect) in cases {
        fx.put("run-read-loop", &format!("{script}\n"));
        let mut c = fx.opened_v2();
        c.send(LOOP_ASK);
        assert!(c.value().get("started").is_some(), "{script}");
        let answer = c.value();
        match expect {
            "none" => assert_eq!(answer, serde_json::json!({"loop":{"none":{}}}), "{script}"),
            "ran" => assert_eq!(answer["ran"]["exit_code"], 1, "{script}"),
            _ => assert_eq!(answer["fault"]["verb"], "read-loop", "{script}: {answer}"),
        }
        c.send(RUN_ASK);
        assert!(
            c.value().get("run").is_some(),
            "the connection stands: {script}"
        );
    }
}

/// **A root program that refuses before it reads its input is answered**:
/// a frame larger than a pipe holds, a root program that reads none of it
/// and refuses, and its refusal travels as `ran`, the feed's cut write
/// dropped.
#[test]
fn an_install_whose_root_program_reads_nothing_is_answered() {
    let fx = fixture("install-unread");
    fx.put("granted", "install-loop\n");
    fx.put(
        "run-install-loop",
        "printf '{\"kind\":\"loop_refused\",\"cause\":\"frame\"}\\n'; exit 1\n",
    );
    let big = vec![b'#'; 200 * 1024];
    let mut c = fx.opened_v2();
    send_install(&mut c, &big);
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["exit_code"], 1);
    assert_eq!(ran["ran"]["answer"]["kind"], "loop_refused");
}

/// **The service's judge takes the root program's own rendering** (section
/// 8.9): `LoopLaid` and `NoLoop` as the floor renders them, which is how
/// `weaver-admin read-loop` writes its line, are a frame and `none`, a laid
/// time the root program's calendar draws included, and a header line of
/// exactly 4096 bytes with its newline is judged while one byte more is a
/// fault. Perturbation: bound the header at 4095 bytes, and the row at the
/// bound fails.
#[test]
fn the_loop_judge_takes_the_root_programs_own_rendering() {
    use std::os::unix::process::ExitStatusExt as _;
    use weaver_types::LifecycleAnswer;
    let exit0 = Some(ExitStatus::from_raw(0));
    let kept = |bytes: Vec<u8>| Kept {
        total: bytes.len(),
        bytes,
    };
    let none = Kept::default();
    let laid = LifecycleAnswer::LoopLaid {
        sha256: sha(WIRES),
        bytes: WIRES.len() as u64,
        laid: LAID.into(),
        name: "default".into(),
        max_decodes: 8,
    };
    let mut out = serde_json::to_string(&laid).unwrap().into_bytes();
    out.push(b'\n');
    out.extend_from_slice(WIRES);
    match loop_answer(
        "r",
        "read-loop",
        exit0,
        &kept(out),
        &none,
        None,
        (&default_asked(), 2),
    )
    .0
    {
        Event::Framed(line, bytes) => {
            assert_eq!(
                line,
                format!(
                    r#"{{"loop":{{"length":{},"sha256":"{}","laid":"{LAID}"}}}}"#,
                    WIRES.len(),
                    sha(WIRES)
                )
            );
            assert_eq!(bytes, WIRES);
        }
        _ => panic!("the root program's LoopLaid is a frame"),
    }
    let mut out = serde_json::to_string(&LifecycleAnswer::NoLoop)
        .unwrap()
        .into_bytes();
    out.push(b'\n');
    match loop_answer(
        "r",
        "read-loop",
        exit0,
        &kept(out),
        &none,
        None,
        (&default_asked(), 2),
    )
    .0
    {
        Event::Final(line) => assert_eq!(line, r#"{"loop":{"none":{}}}"#),
        _ => panic!("NoLoop is none"),
    }
    // A `no_loop` carrying a member past its kind says so.
    let out = b"{\"kind\":\"no_loop\",\"agent\":\"a1\"}\n".to_vec();
    match loop_answer(
        "r",
        "read-loop",
        exit0,
        &kept(out),
        &none,
        None,
        (&default_asked(), 2),
    )
    .0
    {
        Event::Final(line) => assert!(line.contains("its no_loop carries a member"), "{line}"),
        _ => panic!("a no_loop with a member is a fault"),
    }
    // A header padded by whitespace inside its object to the bound.
    let header = |len: usize| {
        let core = format!(
            r#""kind":"loop_laid","sha256":"{}","bytes":{},"laid":"{LAID}","name":"default","max_decodes":8}}"#,
            sha(WIRES),
            WIRES.len()
        );
        let mut line = format!("{{{}{core}", " ".repeat(len - 2 - core.len()));
        line.push('\n');
        let mut out = line.into_bytes();
        out.extend_from_slice(WIRES);
        out
    };
    let at = header(4096);
    assert_eq!(at.len() - WIRES.len(), 4096);
    assert!(matches!(
        loop_answer(
            "r",
            "read-loop",
            exit0,
            &kept(at),
            &none,
            None,
            (&default_asked(), 2)
        )
        .0,
        Event::Framed(..)
    ));
    match loop_answer(
        "r",
        "read-loop",
        exit0,
        &kept(header(4097)),
        &none,
        None,
        (&default_asked(), 2),
    )
    .0
    {
        Event::Final(line) => assert!(line.starts_with(r#"{"fault""#), "{line}"),
        _ => panic!("a header past 4096 bytes is a fault"),
    }
}

/// **A control send not written within its bound closes the connection**
/// (section 8.7): a connector that asks a `loop` and never reads holds its
/// place no longer than the bound, the frame far past what the socket holds
/// at a send buffer the test sets, and the control slot is freed.
/// Perturbation: write the frame without the bound, and the slot stays held.
#[test]
fn a_control_send_not_written_within_its_bound_closes_the_connection() {
    let fx = fixture_with("send-bound", |s| s.control_send_buffer = Some(4096));
    fx.put("granted", "read-loop\n");
    let big = vec![b'#'; FRAME_BOUND];
    std::fs::write(fx.dir.join("wires"), &big).unwrap();
    let header = format!(
        r#"{{"kind":"loop_laid","sha256":"{}","bytes":{},"laid":"{LAID}","name":"default","max_decodes":8}}"#,
        sha(&big),
        big.len()
    );
    fx.put(
        "run-read-loop",
        &format!("printf '%s\\n' '{header}'; cat \"$d/wires\"; exit 0\n"),
    );
    let mut c = fx.opened_v2();
    c.send(LOOP_ASK);
    assert!(c.value().get("started").is_some());
    let control = || fx.service.with_agent("a1", |a| a.control);
    assert_eq!(control(), 1);
    // Read nothing more, and wait for the service to give up the send.
    eventually("the control slot is freed", || control() == 0);
    let mut rest = Vec::new();
    let _ = c.reader.read_to_end(&mut rest);
    assert!(
        rest.len() < FRAME_BOUND,
        "the frame was not sent whole: {} bytes",
        rest.len()
    );
}

/// **A byte past an `install_loop`'s frame is a line sent while the ask is
/// outstanding** (section 8.8), refused `ask_outstanding` before its grant
/// is read, so a refused ask runs no `sudo -n -l`. Perturbation: look for the
/// byte only once the run is under way, and a grant read is made.
#[test]
fn a_byte_past_the_frame_is_outstanding_before_the_grant_is_read() {
    let fx = fixture("past-frame");
    fx.put("granted", "install-loop\n");
    let mut c = fx.opened_v2();
    let mut all = format!("{}\n", install_ask(WIRES)).into_bytes();
    all.extend_from_slice(WIRES);
    all.extend_from_slice(b"{\"run\":{}}\n");
    c.stream.write_all(&all).unwrap();
    assert_eq!(word(&c.value()), "ask_outstanding");
    assert!(c.closed());
    std::thread::sleep(Duration::from_millis(200));
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **The feed is bounded, joined with the run, and a failed one is logged**
/// (sections 8.7 and 8.9): a root program that refuses and leaves a
/// descendant holding its input unread is answered `ran` once the feed's
/// bound ends the write, well before the descendant ends, and the service's
/// own log names the feed. A root program that closes its input unread logs
/// nothing, its refusal being the authority. Perturbations: drop the join,
/// and no line is logged; log a closed input, and the first run logs.
#[test]
fn a_feed_that_does_not_finish_with_the_run_is_logged() {
    let fx = fixture("feed");
    fx.put("granted", "install-loop\n");
    let refusal = "printf '{\"kind\":\"loop_refused\",\"cause\":\"frame\"}\\n'; exit 1\n";
    fx.put("run-install-loop", &format!("exec 0<&-\n{refusal}"));
    let big = vec![b'#'; 200 * 1024];
    let mut c = fx.opened_v2();
    send_install(&mut c, &big);
    assert!(c.value().get("started").is_some());
    assert_eq!(c.value()["ran"]["exit_code"], 1);
    assert!(
        !fx.log.text().contains("feed_failed"),
        "an input closed unread is no failure: {}",
        fx.log.text()
    );
    fx.put(
        "run-install-loop",
        // A background job's input is /dev/null unless it is named, so the
        // pipe is handed to it through a descriptor of its own.
        &format!("exec 3<&0\nsleep 5 <&3 >/dev/null 2>&1 &\n{refusal}"),
    );
    send_install(&mut c, &big);
    assert!(c.value().get("started").is_some());
    let asked = Instant::now();
    assert_eq!(c.value()["ran"]["exit_code"], 1);
    assert!(
        asked.elapsed() < Duration::from_secs(4),
        "the feed's bound, not the descendant, ends the run"
    );
    let log = fx.log.text();
    assert!(
        log.lines().any(|l| l.contains("\"event\":\"feed_failed\"")
            && l.contains("the input was not taken within its bound")),
        "{log}"
    );
}

// ---------------------------------------------------------------------------
// Version 3: gate-con's enrollment (section 8.11)
// ---------------------------------------------------------------------------

const GATE_REQUEST_ASK: &str = r#"{"gate_request":{"principal":{"kind":"server"}}}"#;

/// The console's answer the tests carry: one JSON object, its first line an
/// ask's shape, so a frame byte read as a line would show.
const ANSWER_BYTES: &[u8] = b"{\"grants\":{},\"certificate\":\"C\"}\n";

fn adopt_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"gate_adopt":{{"length":{},"sha256":"{}","principal":{{"kind":"server"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

/// The ask's line, then its bytes.
fn send_adopt(client: &mut Client, bytes: &[u8]) {
    client
        .stream
        .write_all(format!("{}\n", adopt_ask(bytes)).as_bytes())
        .unwrap();
    client.stream.write_all(bytes).unwrap();
}

/// **A version 3 grants answer names gate-con's two lines after the ten**,
/// section 8.3, each read in turn, and a version 2 answer reads the ten
/// alone. Perturbations: read the two at version 2, and its reads are
/// twelve; leave them out at version 3, and its answer is short.
#[test]
fn the_grants_of_version_3_name_gate_cons_two_lines_after_the_ten() {
    let fx = fixture("grants-v3");
    fx.put("granted", "gate-adopt\nshow\ngate-request\nread-loop\n");
    let mut three = fx.opened_v3();
    three.send(r#"{"grants":{}}"#);
    assert_eq!(
        three.line(),
        r#"{"grants":{"verbs":["show","read-loop","gate-request","gate-adopt"]}}"#
    );
    let reads: Vec<String> = VERBS
        .iter()
        .chain(LOOP_LINES.iter())
        .chain(GATE_LINES.iter())
        .map(|v| fx.read_line(v))
        .collect();
    assert_eq!(fx.argv(), reads, "twelve reads, in the list's order");
    let mut two = fx.opened_v2();
    two.send(r#"{"grants":{}}"#);
    assert_eq!(two.line(), r#"{"grants":{"verbs":["show","read-loop"]}}"#);
    assert_eq!(fx.argv().len(), 22, "version 2 reads the ten alone");
}

/// **The gate asks are version 3's alone**, sections 8.2 and 8.11: at
/// version 2 a `gate_request`, and a `gate_adopt` not naming `length`, is
/// `ask_unknown` and the connection stands, and a `gate_adopt` naming
/// `length` is `ask_malformed` and closes it. At version 3 a `verb` naming
/// either root line is `verb_unknown`, and an ask naming `length` other
/// than `install_loop` and `gate_adopt` closes it. Nothing is read or run.
/// Perturbations: judge the gate asks at version 2, and its `gate_request`
/// runs; let `length` pass on a version 3 `gate_request`, and it is answered.
#[test]
fn the_gate_asks_are_version_3_s_alone() {
    let fx = fixture("asks-v3");
    fx.put("granted", "gate-request\ngate-adopt\n");
    let mut c = fx.opened_v2();
    c.send(GATE_REQUEST_ASK);
    assert_eq!(word(&c.value()), "ask_unknown");
    c.send(r#"{"gate_adopt":{"principal":{"kind":"server"}}}"#);
    assert_eq!(word(&c.value()), "ask_unknown", "without length, unknown");
    c.send(&adopt_ask(ANSWER_BYTES));
    assert_eq!(word(&c.value()), "ask_malformed");
    assert!(c.closed());
    let mut c = fx.opened_v3();
    c.send(&verb_ask("gate-request"));
    assert_eq!(word(&c.value()), "verb_unknown");
    c.send(&verb_ask("gate-adopt"));
    assert_eq!(word(&c.value()), "verb_unknown");
    c.send(r#"{"gate_request":{"length":1,"principal":{"kind":"server"}}}"#);
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop or a gate_adopt alone"
    );
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **A `gate_adopt` that frames nothing closes the connection**, section
/// 8.11: a length out of 1 to 65536, a sha256 of another shape, or a
/// principal of another shape, is `ask_malformed`, and nothing is read or
/// run, while a frame of 1 or of 65536 bytes is taken. Perturbation: admit
/// `install_loop`'s bound, and the 65537 row is refused for its late bytes
/// instead of its line.
#[test]
fn a_gate_adopt_that_frames_nothing_closes_the_connection() {
    let fx = fixture("adopt-shape");
    let good = sha(ANSWER_BYTES);
    let ask = |length: &str, sha256: &str, principal: &str| {
        format!(
            r#"{{"gate_adopt":{{"length":{length},"sha256":{sha256},"principal":{principal}}}}}"#
        )
    };
    let quoted = format!("\"{good}\"");
    let server = r#"{"kind":"server"}"#;
    for line in [
        ask("0", &quoted, server),
        ask("65537", &quoted, server),
        ask("\"5\"", &quoted, server),
        ask("5", &format!("\"{}\"", &good[..63]), server),
        ask("5", &quoted, r#"{"kind":"robot"}"#),
    ] {
        let mut c = fx.opened_v3();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line}");
        let detail = refused["refused"]["detail"].as_str().unwrap_or("");
        assert!(!detail.contains("arrive"), "{line}: {detail}");
        assert!(c.closed(), "{line}");
    }
    assert!(fx.argv().is_empty());
    for length in [1, GATE_FRAME_BOUND] {
        let bytes = vec![b'#'; length];
        let mut c = fx.opened_v3();
        send_adopt(&mut c, &bytes);
        let refused = c.value();
        assert_eq!(word(&refused), "not_granted", "a frame of {length}");
        assert_eq!(
            refused["refused"]["detail"],
            "the grant read of the root line gate-adopt answers not granted"
        );
        c.send(RUN_ASK);
        assert!(c.value().get("run").is_some(), "the connection stands");
    }
}

/// **A `gate_request` runs its root line as a verb ask**, section 8.11:
/// its grant read on the `gate-request` line, then `started` and `ran`
/// carrying the root program's object, the run kept as `ended`, and its
/// principal in the service's own log. Beside a standing run it is `busy`.
/// Perturbations: run it on another line, and the argv differs; take it
/// beside a run, and it starts.
#[test]
fn a_gate_request_runs_its_root_line_as_a_verb() {
    let fx = fixture("gate-request");
    fx.put("granted", "gate-request\nunload\n");
    fx.put(
        "run-gate-request",
        "printf '{\"kind\":\"gate_request\",\"request\":\"PEM\"}\\n'; exit 0\n",
    );
    let mut c = fx.opened_v3();
    c.send(GATE_REQUEST_ASK);
    assert_eq!(c.value()["started"]["run"], "0000000000000001");
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "gate-request");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "gate_request");
    assert_eq!(ran["ran"]["answer"]["request"], "PEM");
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("gate-request"), fx.run_line("gate-request")]
    );
    c.send(RUN_ASK);
    assert_eq!(c.value()["run"]["ended"]["ran"]["verb"], "gate-request");
    let log = fx.log.text();
    assert!(
        log.lines().any(|l| l.contains("\"event\":\"run\"")
            && l.contains("\"verb\":\"gate-request\"")
            && l.contains("\"principal\":{\"kind\":\"server\"}")),
        "{log}"
    );
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    let unload = u.value()["started"]["run"].as_str().unwrap().to_string();
    c.send(GATE_REQUEST_ASK);
    let busy = c.value();
    assert_eq!(word(&busy), "busy");
    assert_eq!(busy["refused"]["run"], unload.as_str());
    fx.put("release", "");
    assert!(u.value().get("ran").is_some());
}

/// **A `gate_adopt`'s bytes reach the root program as they arrived**,
/// section 8.11: once its grant's read on the `gate-adopt` line answers
/// granted, the root program's standard input is exactly
/// `{"length":N,"sha256":"<hex>"}`, a newline, the bytes, then its end, the
/// principal left out, and its object comes back as `ran`. Perturbation:
/// hand it on the `install-loop` line, and the argv differs.
#[test]
fn a_gate_adopt_hands_the_root_program_its_frame() {
    let fx = fixture("gate-adopt");
    fx.put("granted", "gate-adopt\n");
    fx.put(
        "run-gate-adopt",
        "cat >\"$d/stdin\"\nprintf '{\"kind\":\"gate_adopted\",\"agent\":\"a\",\"agent_id\":\"i\",\"sha256\":\"s\"}\\n'\nexit 0\n",
    );
    let mut c = fx.opened_v3();
    send_adopt(&mut c, ANSWER_BYTES);
    assert_eq!(c.value()["started"]["run"], "0000000000000001");
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "gate-adopt");
    assert_eq!(ran["ran"]["answer"]["kind"], "gate_adopted");
    assert_eq!(ran["ran"]["answer"]["agent_id"], "i");
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\"}}\n",
        ANSWER_BYTES.len(),
        sha(ANSWER_BYTES)
    )
    .into_bytes();
    want.extend_from_slice(ANSWER_BYTES);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("gate-adopt"), fx.run_line("gate-adopt")]
    );
}

/// **A `gate_adopt` whose bytes do not all arrive within the wait starts
/// nothing**, section 8.11 (K10): `ask_malformed` and the close, with no
/// grant read. Perturbation: read the grant before the bytes, and a read is
/// made.
#[test]
fn a_gate_adopt_whose_bytes_run_late_starts_nothing() {
    let fx = fixture("adopt-late");
    fx.put("granted", "gate-adopt\n");
    let mut c = fx.opened_v3();
    c.stream
        .write_all(format!("{}\n", adopt_ask(ANSWER_BYTES)).as_bytes())
        .unwrap();
    c.stream.write_all(&ANSWER_BYTES[..5]).unwrap();
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert!(
        refused["refused"]["detail"]
            .as_str()
            .unwrap_or("")
            .contains("arrive"),
        "{refused}"
    );
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **Version 3 keeps version 2's asks**, section 8.2: an `install_loop`
/// and a `loop` on a version 3 connection reach their own root lines.
/// Perturbation: judge the loop asks at version 2 alone, and both are
/// refused before a read.
#[test]
fn version_3_keeps_the_loop_asks_of_version_2() {
    let fx = fixture("loop-on-v3");
    let mut c = fx.opened_v3();
    send_install(&mut c, WIRES);
    assert_eq!(
        c.value()["refused"]["detail"],
        "the grant read of the root line install-loop answers not granted"
    );
    c.send(LOOP_ASK);
    assert_eq!(
        c.value()["refused"]["detail"],
        "the grant read of the root line read-loop answers not granted"
    );
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("install-loop"), fx.read_line("read-loop")]
    );
}

/// **An older connection sees a gate line's run by its name**, section
/// 8.8: while a `gate-request` asked at version 3 stands, a version 1
/// connection's `run` lists it as `gate-request`, its `unload` is `busy`
/// naming that run, and once it ends `ended` names it. Perturbation: list
/// a run to a connection only where its version speaks the run's line, and
/// the version 1 `standing` is empty.
#[test]
fn an_older_connection_sees_a_gate_run_by_its_name() {
    let fx = fixture("gate-seen-old");
    fx.put("granted", "gate-request\nunload\n");
    fx.put("run-gate-request", WAIT_FOR_RELEASE);
    let mut g = fx.opened_v3();
    g.send(GATE_REQUEST_ASK);
    let run = g.value()["started"]["run"].as_str().unwrap().to_string();
    let mut one = fx.opened("control");
    one.send(RUN_ASK);
    let standing = one.value();
    assert_eq!(standing["run"]["standing"][0]["verb"], "gate-request");
    assert_eq!(standing["run"]["standing"][0]["run"], run.as_str());
    one.send(&verb_ask("unload"));
    let busy = one.value();
    assert_eq!(word(&busy), "busy");
    assert_eq!(busy["refused"]["run"], run.as_str());
    fx.put("release", "");
    let last = g.value();
    assert_eq!(last["ran"]["verb"], "gate-request", "{last}");
    one.send(RUN_ASK);
    let ended = one.value();
    assert_eq!(
        ended["run"]["ended"]["ran"]["verb"], "gate-request",
        "{ended}"
    );
    assert_eq!(ended["run"]["ended"]["ran"]["run"], run.as_str());
}

// ---------------------------------------------------------------------------
// Version 4: the prompt and a previous state (section 8.12)
// ---------------------------------------------------------------------------

fn opening_v4(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":4,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

impl Fixture {
    /// A control connection opened at version 4, its `open` read.
    fn opened_v4(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v4("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":4,"instance":"{INSTANCE}"}}}}"#),
            "a version 4 opening is answered open at version 4"
        );
        client
    }
}

/// The prompt the tests carry. Its first line is an ask's shape, so a frame
/// byte read as a line would show.
const PROMPT: &[u8] = b"{\"grants\":{}}\nYou are a careful assistant.\n";
const PROMPT_ASK: &str = r#"{"prompt":{"principal":{"kind":"server"}}}"#;
const SAVE_POINTS_ASK: &str = r#"{"save_points":{"principal":{"kind":"server"}}}"#;
const PUBLISHED: &str = "0003-20261204T231500Z.save-point";

fn install_prompt_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"install_prompt":{{"length":{},"sha256":"{}","principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

/// The ask's line, then its bytes.
fn send_install_prompt(client: &mut Client, bytes: &[u8]) {
    client
        .stream
        .write_all(format!("{}\n", install_prompt_ask(bytes)).as_bytes())
        .unwrap();
    client.stream.write_all(bytes).unwrap();
}

fn opening_v8(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":8,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

/// A schema file's bytes, template 1's first table (section 8.16).
const SCHEMA: &[u8] = b"[[table]]\nname = \"entries\"\nkey = \"key\"\n\n[[table.column]]\nname = \"key\"\ntype = \"text\"\nrequired = true\n";

/// The `lay_schema` ask for `bytes`, as the contract writes it.
fn lay_schema_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"lay_schema":{{"length":{},"sha256":"{}","version":3,"origin":"sv-0123456789abcdef","principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

fn send_lay_schema(client: &mut Client, bytes: &[u8]) {
    client
        .stream
        .write_all(format!("{}\n", lay_schema_ask(bytes)).as_bytes())
        .unwrap();
    client.stream.write_all(bytes).unwrap();
}

/// The root program's `SchemaLaid` for [`SCHEMA`], as section 8.16 writes it.
fn schema_laid_answer() -> String {
    format!(
        r#"{{"kind":"schema_laid","sha256":"{}","bytes":{},"version":3,"origin":"sv-0123456789abcdef","again":false}}"#,
        sha(SCHEMA),
        SCHEMA.len()
    )
}

/// The `install_state` ask for `bytes`, as the contract writes it.
fn install_state_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"install_state":{{"length":{},"sha256":"{}","principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

fn opening_v7(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":7,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

fn opening_v6(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":6,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

/// A state form's bytes as the contract writes them (section 8.14).
const STATE: &[u8] = br#"{"prompt":"You are a careful assistant.","entries":[{"key":"approved-verbs","value":{"verbs":["add","check"]}},{"key":"rules","value":"Answer in one sentence."}]}"#;

/// The `seed_state` ask for `bytes`, as the contract writes it.
fn seed_state_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"seed_state":{{"length":{},"sha256":"{}","principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

fn send_seed_state(client: &mut Client, bytes: &[u8]) {
    client
        .stream
        .write_all(format!("{}\n", seed_state_ask(bytes)).as_bytes())
        .unwrap();
    client.stream.write_all(bytes).unwrap();
}

/// The root program's `StateSeeded` for [`STATE`], as section 8.14 writes it.
fn state_seeded_answer() -> String {
    let prompt = b"You are a careful assistant.";
    let first = br#"{"verbs":["add","check"]}"#;
    let second = br#""Answer in one sentence.""#;
    format!(
        r#"{{"kind":"state_seeded","sha256":"{}","bytes":{},"save_point":"{PUBLISHED}","entries":[{{"key":"approved-verbs","sha256":"{}","bytes":{}}},{{"key":"rules","sha256":"{}","bytes":{}}}]}}"#,
        sha(prompt),
        prompt.len(),
        sha(first),
        first.len(),
        sha(second),
        second.len()
    )
}

fn opening_v5(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":5,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

/// **On a connection of version 7 or later, `ran` and `fault` carry the
/// run's time after `verb`, and `ended` is rendered at the asking
/// connection's version** (section 8.15): `started_ms` is the moment
/// `started` names, the value `standing` lists, and `elapsed_ms` the
/// service's reading of the run's end; a version 6 connection meets neither
/// member, in its own final line or in `ended`; a `refused` line carries
/// neither.
///
/// Perturbations, each watched to fail: send the timed line at every
/// version and the version 6 `ran` carries `started_ms`; keep one `ended`
/// rendering and the version 6 `run` answer carries it; place the members
/// after `exit_code` and the key order fails.
#[test]
fn the_runs_time_rides_at_version_7() {
    let fx = fixture("run-time");
    fx.put("granted", "load\nunload\n");
    fx.put("run-load", "printf '{\"kind\":\"ready\"}\\n'; exit 0\n");
    fx.put("run-unload", "exit 3\n");
    let mut t = fx.opened_v7();
    t.send(&verb_ask("load"));
    let started = t.value();
    assert!(started.get("started").is_some(), "{started}");
    let ran = t.line();
    assert!(
        ran.starts_with(&format!(
            r#"{{"ran":{{"run":"0000000000000001","verb":"load","started_ms":{CLOCK_MS},"elapsed_ms":{ELAPSED_MS},"exit_code":0,"#
        )),
        "{ran}"
    );
    t.send(&verb_ask("unload"));
    let _ = t.line();
    let fault: Value = serde_json::from_str(&t.line()).unwrap();
    assert_eq!(fault["fault"]["started_ms"], CLOCK_MS, "{fault}");
    assert_eq!(fault["fault"]["elapsed_ms"], ELAPSED_MS, "{fault}");
    t.send(&verb_ask("stop"));
    let refused = t.value();
    assert_eq!(word(&refused), "not_granted");
    assert!(refused["refused"].get("started_ms").is_none(), "{refused}");
    t.send(RUN_ASK);
    let run = t.value();
    assert_eq!(
        run["run"]["ended"]["fault"]["elapsed_ms"], ELAPSED_MS,
        "{run}"
    );
    let mut old = fx.opened_v6();
    old.send(RUN_ASK);
    let run = old.value();
    assert!(run["run"]["ended"]["fault"].is_object(), "{run}");
    assert!(
        run["run"]["ended"]["fault"].get("started_ms").is_none(),
        "{run}"
    );
    assert!(
        run["run"]["ended"]["fault"].get("elapsed_ms").is_none(),
        "{run}"
    );
    old.send(&verb_ask("load"));
    let _ = old.line();
    let ran: Value = serde_json::from_str(&old.line()).unwrap();
    assert_eq!(ran["ran"]["exit_code"], 0, "{ran}");
    assert!(ran["ran"].get("started_ms").is_none(), "{ran}");
    assert!(ran["ran"].get("elapsed_ms").is_none(), "{ran}");
}

/// **`elapsed_ms` is read on the monotonic clock, rounded down** (section
/// 8.15): a reading 25 milliseconds after its start answers at least 25,
/// a sleep that overran by scheduling answering more, and a start in the
/// future answers 0.
#[test]
fn elapsed_is_read_on_the_monotonic_clock() {
    let since = Instant::now();
    std::thread::sleep(Duration::from_millis(25));
    let read = monotonic_ms_since(since);
    assert!(read >= 25, "{read}");
    assert_eq!(
        monotonic_ms_since(Instant::now() + Duration::from_secs(5)),
        0
    );
}

impl Fixture {
    /// A control connection opened at version 8, its `open` read.
    fn opened_v8(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v8("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":8,"instance":"{INSTANCE}"}}}}"#),
            "a version 8 opening is answered open at version 8"
        );
        client
    }

    /// A control connection opened at version 7, its `open` read.
    fn opened_v7(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v7("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":7,"instance":"{INSTANCE}"}}}}"#),
            "a version 7 opening is answered open at version 7"
        );
        client
    }

    /// A control connection opened at version 6, its `open` read.
    fn opened_v6(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v6("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":6,"instance":"{INSTANCE}"}}}}"#),
            "a version 6 opening is answered open at version 6"
        );
        client
    }

    /// A control connection opened at version 5, its `open` read.
    fn opened_v5(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v5("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":5,"instance":"{INSTANCE}"}}}}"#),
            "a version 5 opening is answered open at version 5"
        );
        client
    }
}

/// The `check_model` ask as the contract writes it (section 8.13).
const CHECK_MODEL_ASK: &str =
    r#"{"check_model":{"principal":{"kind":"person","person_id":"pe-0123456789abcdef"}}}"#;

/// **A version 5 grants answer names `check-model` after the fifteen**,
/// section 8.13, each read in turn, and a version 4 answer reads the fifteen
/// alone. Perturbations: read it at version 4, and its reads are sixteen;
/// leave it out at version 5, and its answer is short.
#[test]
fn the_grants_of_version_5_name_check_model_after_the_fifteen() {
    let fx = fixture("grants-v5");
    fx.put("granted", "check-model\nlist-save-points\nshow\n");
    let mut five = fx.opened_v5();
    five.send(r#"{"grants":{}}"#);
    assert_eq!(
        five.line(),
        r#"{"grants":{"verbs":["show","list-save-points","check-model"]}}"#
    );
    let reads: Vec<String> = VERBS
        .iter()
        .chain(LOOP_LINES.iter())
        .chain(GATE_LINES.iter())
        .chain(PROMPT_LINES.iter())
        .chain(CHECK_LINES.iter())
        .map(|v| fx.read_line(v))
        .collect();
    assert_eq!(fx.argv(), reads, "sixteen reads, in the list's order");
    let mut four = fx.opened_v4();
    four.send(r#"{"grants":{}}"#);
    assert_eq!(
        four.line(),
        r#"{"grants":{"verbs":["show","list-save-points"]}}"#
    );
    assert_eq!(fx.argv().len(), 31, "version 4 reads the fifteen alone");
}

/// **`check_model` is a verb ask by the root line `check-model`**, section
/// 8.13: its grant read in the request, then the one fixed line with no
/// further argument and no standard input, `started`, then `ran` carrying
/// the root program's object and its exit. Perturbation: run it as any
/// other line, and the argv differs.
#[test]
fn a_check_model_runs_its_one_fixed_line() {
    let fx = fixture("check-model");
    fx.put("granted", "check-model\n");
    fx.put(
        "run-check-model",
        "test -t 0 || [ \"$(cat)\" = \"\" ] || exit 9; printf '%s\\n' '{\"kind\":\"model_checked\",\"file_type\":\"bf16\",\"files\":2,\"artifact\":\"/mnt/weaver/models/split\"}'; exit 0\n",
    );
    let mut c = fx.opened_v5();
    c.send(CHECK_MODEL_ASK);
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "check-model");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "model_checked");
    assert_eq!(ran["ran"]["answer"]["files"], 2);
    assert_eq!(
        fx.argv(),
        [fx.read_line("check-model"), fx.run_line("check-model")],
        "the grant read, then the one line"
    );
}

/// **`check_model` is one of machine A's runs** (section 8.13, as a verb
/// is): while another run stands it is `busy`, naming that run.
/// Perturbation: let it run beside, as `read-prompt` does, and it starts.
#[test]
fn a_check_model_is_busy_beside_another_run() {
    let fx = fixture("check-model-busy");
    fx.put("granted", "check-model\nunload\n");
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    assert_eq!(u.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    let mut c = fx.opened_v5();
    c.send(CHECK_MODEL_ASK);
    assert_eq!(
        c.line(),
        r#"{"refused":{"word":"busy","detail":"another run of the agent stands","run":"0000000000000001"}}"#
    );
    fx.put("release", "");
    assert!(u.value().get("ran").is_some());
}

/// **The model's check is version 5's alone**, sections 8.2 and 8.13: at
/// version 4 `check_model` is `ask_unknown` and the connection stands, at
/// version 5 a `verb` naming `check-model` is `verb_unknown`, a principal of
/// another shape is `ask_malformed`, and a grant read answering not granted
/// names the root line. Perturbations: judge it at version 4, and it runs;
/// add `check-model` to the eight, and the `verb` runs.
#[test]
fn the_check_model_ask_is_version_5_s_alone() {
    let fx = fixture("check-model-v5");
    let mut four = fx.opened_v4();
    four.send(CHECK_MODEL_ASK);
    assert_eq!(word(&four.value()), "ask_unknown");
    four.send(r#"{"grants":{}}"#);
    assert!(
        four.value().get("grants").is_some(),
        "the connection stands"
    );
    let mut five = fx.opened_v5();
    five.send(&verb_ask("check-model"));
    assert_eq!(word(&five.value()), "verb_unknown");
    five.send(CHECK_MODEL_ASK);
    assert_eq!(
        five.line(),
        r#"{"refused":{"word":"not_granted","detail":"the grant read of the root line check-model answers not granted"}}"#
    );
    five.send(r#"{"check_model":{"principal":{"kind":"robot"}}}"#);
    assert_eq!(word(&five.value()), "ask_malformed");
    assert!(
        !fx.argv()
            .iter()
            .any(|line| *line == fx.run_line("check-model")),
        "nothing ran"
    );
}

fn restore_named_ask(save_point: &str) -> String {
    format!(
        r#"{{"restore_named":{{"save_point":{},"principal":{{"kind":"server"}}}}}}"#,
        js(save_point)
    )
}

/// **A version 4 grants answer names the prompt's three lines after the
/// twelve**, section 8.3, each read in turn, and a version 3 answer reads the
/// twelve alone. Perturbations: read the three at version 3, and its reads
/// are fifteen; leave them out at version 4, and its answer is short.
#[test]
fn the_grants_of_version_4_name_the_prompts_three_lines_after_the_twelve() {
    let fx = fixture("grants-v4");
    fx.put(
        "granted",
        "list-save-points\nrestore\nseed\nread-prompt\ngate-adopt\n",
    );
    let mut four = fx.opened_v4();
    four.send(r#"{"grants":{}}"#);
    assert_eq!(
        four.line(),
        r#"{"grants":{"verbs":["restore","gate-adopt","seed","read-prompt","list-save-points"]}}"#
    );
    let reads: Vec<String> = VERBS
        .iter()
        .chain(LOOP_LINES.iter())
        .chain(GATE_LINES.iter())
        .chain(PROMPT_LINES.iter())
        .map(|v| fx.read_line(v))
        .collect();
    assert_eq!(fx.argv(), reads, "fifteen reads, in the list's order");
    let mut three = fx.opened_v3();
    three.send(r#"{"grants":{}}"#);
    assert_eq!(
        three.line(),
        r#"{"grants":{"verbs":["restore","gate-adopt"]}}"#
    );
    assert_eq!(fx.argv().len(), 27, "version 3 reads the twelve alone");
}

/// **The prompt asks are version 4's alone**, sections 8.2 and 8.12: at
/// version 3 a `prompt`, a `save_points`, a `restore_named` and an
/// `install_prompt` not naming `length` are `ask_unknown` and the connection
/// stands, and an `install_prompt` naming `length` is `ask_malformed` and
/// closes it. At version 4 a `verb` naming any of the three lines is
/// `verb_unknown`, and an ask naming `length` other than the three framed
/// asks closes it. Nothing is read or run. Perturbations: judge the prompt
/// asks at version 3, and its `prompt` runs; let `length` pass on a version 4
/// `prompt`, and it is answered.
#[test]
fn the_prompt_asks_are_version_4_s_alone() {
    let fx = fixture("asks-v4");
    fx.put("granted", "seed\nread-prompt\nlist-save-points\nrestore\n");
    let mut c = fx.opened_v3();
    for ask in [
        PROMPT_ASK.to_string(),
        SAVE_POINTS_ASK.to_string(),
        restore_named_ask(PUBLISHED),
        r#"{"install_prompt":{"principal":{"kind":"server"}}}"#.to_string(),
    ] {
        c.send(&ask);
        assert_eq!(word(&c.value()), "ask_unknown", "{ask}");
    }
    c.send(&install_prompt_ask(PROMPT));
    assert_eq!(word(&c.value()), "ask_malformed");
    assert!(c.closed());
    let mut c = fx.opened_v4();
    for verb in PROMPT_LINES {
        c.send(&verb_ask(verb));
        assert_eq!(word(&c.value()), "verb_unknown", "{verb}");
    }
    c.send(r#"{"prompt":{"length":1,"principal":{"kind":"server"}}}"#);
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop, a gate_adopt or an install_prompt alone"
    );
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **An `install_prompt` that frames nothing closes the connection**,
/// section 8.12: a length out of 1 to 32768 (#743) or not an integer, a
/// sha256 of another shape, or a principal of another shape, is
/// `ask_malformed`, and nothing is read or run, while a frame of 1 or of
/// 32768 bytes is taken, its grant read on the `seed` line. Perturbation:
/// admit `install_loop`'s bound, and the 32769 row is taken.
#[test]
fn an_install_prompt_that_frames_nothing_closes_the_connection() {
    let fx = fixture("prompt-shape");
    let good = sha(PROMPT);
    let server = r#"{"kind":"server"}"#;
    let ask = |length: &str, sha256: &str, principal: &str| {
        format!(
            r#"{{"install_prompt":{{"length":{length},"sha256":{sha256},"principal":{principal}}}}}"#
        )
    };
    let quoted = format!("\"{good}\"");
    for line in [
        ask("0", &quoted, server),
        ask("32769", &quoted, server),
        ask("\"5\"", &quoted, server),
        ask("5", &format!("\"{}\"", good.to_uppercase()), server),
        ask("5", &quoted, r#"{"kind":"robot"}"#),
        format!(r#"{{"install_prompt":{{"length":5,"sha256":"{good}"}}}}"#),
    ] {
        let mut c = fx.opened_v4();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line}");
        let detail = refused["refused"]["detail"].as_str().unwrap_or("");
        assert!(!detail.contains("arrive"), "{line}: {detail}");
        assert!(c.closed(), "{line}");
    }
    assert!(fx.argv().is_empty());
    // The contract's number, not the constant's: a bound that shrank would
    // still refuse 32769 and accept its own largest frame.
    for length in [1, 32_768] {
        let bytes = vec![b'#'; length];
        let mut c = fx.opened_v4();
        send_install_prompt(&mut c, &bytes);
        let refused = c.value();
        assert_eq!(word(&refused), "not_granted", "a frame of {length}");
        assert_eq!(
            refused["refused"]["detail"],
            "the grant read of the root line seed answers not granted"
        );
        c.send(RUN_ASK);
        assert!(c.value().get("run").is_some(), "the connection stands");
    }
    assert_eq!(fx.argv(), vec![fx.read_line("seed"), fx.read_line("seed")]);
}

/// **An `install_prompt`'s bytes reach `seed` as they arrived**, section
/// 8.12: once its grant's read on the `seed` line answers granted, the root
/// program's standard input is exactly `{"length":N,"sha256":"<hex>"}`, a
/// newline, the bytes, then its end, the principal left out, and its
/// `PromptSeeded` comes back as `ran`. Machine A holds the run and keeps it
/// as `ended`, the service's own log keeps its principal, and beside a
/// standing run it is `busy`. Perturbations: hand it on the `install-loop`
/// line, and the argv differs; take it beside a run, and it starts.
#[test]
fn an_install_prompt_hands_seed_its_frame() {
    let fx = fixture("install-prompt");
    fx.put("granted", "seed\nunload\n");
    fx.put(
        "run-seed",
        &format!(
            "cat >\"$d/stdin\"\nprintf '{{\"kind\":\"prompt_seeded\",\"sha256\":\"{}\",\"bytes\":{},\"save_point\":\"{PUBLISHED}\"}}\\n'\nexit 0\n",
            sha(PROMPT),
            PROMPT.len()
        ),
    );
    let mut c = fx.opened_v4();
    send_install_prompt(&mut c, PROMPT);
    assert_eq!(c.value()["started"]["run"], "0000000000000001");
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "seed");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "prompt_seeded");
    assert_eq!(ran["ran"]["answer"]["sha256"], sha(PROMPT).as_str());
    assert_eq!(ran["ran"]["answer"]["save_point"], PUBLISHED);
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\"}}\n",
        PROMPT.len(),
        sha(PROMPT)
    )
    .into_bytes();
    want.extend_from_slice(PROMPT);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    assert_eq!(fx.argv(), vec![fx.read_line("seed"), fx.run_line("seed")]);
    c.send(RUN_ASK);
    assert_eq!(c.value()["run"]["ended"]["ran"]["verb"], "seed");
    let log = fx.log.text();
    assert!(
        log.lines().any(|l| l.contains("\"event\":\"run\"")
            && l.contains("\"verb\":\"seed\"")
            && l.contains("\"person_id\":\"pe-0123456789abcdef\"")),
        "{log}"
    );
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    let unload = u.value()["started"]["run"].as_str().unwrap().to_string();
    send_install_prompt(&mut c, PROMPT);
    let busy = c.value();
    assert_eq!(word(&busy), "busy");
    assert_eq!(busy["refused"]["run"], unload.as_str());
    fx.put("release", "");
    assert!(u.value().get("ran").is_some());
}

/// **An `install_prompt` whose bytes do not all arrive within the wait
/// starts nothing**, section 8.12 (K10): `ask_malformed` and the close, with
/// no grant read. Perturbation: read the grant before the bytes, and a read
/// is made.
#[test]
fn an_install_prompt_whose_bytes_run_late_starts_nothing() {
    let fx = fixture("prompt-late");
    fx.put("granted", "seed\n");
    let mut c = fx.opened_v4();
    c.stream
        .write_all(format!("{}\n", install_prompt_ask(PROMPT)).as_bytes())
        .unwrap();
    c.stream.write_all(&PROMPT[..5]).unwrap();
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert!(
        refused["refused"]["detail"]
            .as_str()
            .unwrap_or("")
            .contains("arrive"),
        "{refused}"
    );
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "no read and no run: {:?}", fx.argv());
}

/// **A `prompt` sends the frame `read-prompt` wrote, beside any run**,
/// section 8.12: a `prompt_held` header and the bytes it names travel as the
/// `prompt` frame, the bytes untouched, while another run stands, and the
/// read is never listed or kept. Perturbations: hold the read in machine A,
/// and it is `busy`; send the header's `bytes` member as written, and the
/// line differs.
#[test]
fn a_prompt_read_sends_the_frame_beside_any_run() {
    let fx = fixture("prompt-read");
    fx.put("granted", "read-prompt\nunload\n");
    std::fs::write(fx.dir.join("prompt"), PROMPT).unwrap();
    let header = format!(
        r#"{{"kind":"prompt_held","sha256":"{}","bytes":{},"save_point":"{PUBLISHED}"}}"#,
        sha(PROMPT),
        PROMPT.len()
    );
    fx.put(
        "run-read-prompt",
        &format!("printf '%s\\n' '{header}'; cat \"$d/prompt\"; exit 0\n"),
    );
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    let unload = u.value()["started"]["run"].as_str().unwrap().to_string();
    let mut c = fx.opened_v4();
    c.send(PROMPT_ASK);
    assert!(c.value().get("started").is_some());
    assert_eq!(
        c.line(),
        format!(
            r#"{{"prompt":{{"length":{},"sha256":"{}","save_point":"{PUBLISHED}"}}}}"#,
            PROMPT.len(),
            sha(PROMPT)
        )
    );
    assert_eq!(c.bytes(PROMPT.len()), PROMPT);
    c.send(RUN_ASK);
    let run = c.value();
    assert_eq!(
        run["run"]["ended"],
        Value::Null,
        "the read is never kept as ended"
    );
    assert_eq!(run["run"]["standing"].as_array().unwrap().len(), 1);
    assert_eq!(run["run"]["standing"][0]["run"], unload.as_str());
    fx.put("release", "");
    assert!(u.value().get("ran").is_some());
    c.send(RUN_ASK);
    assert_eq!(c.value()["run"]["ended"]["ran"]["verb"], "unload");
}

/// **A prompt read that is no frame is `none`, `unkept`, `unknown`, `ran` or
/// a `fault`, never part of a frame**, section 8.12: `no_prompt` alone is
/// `none`, `prompt_unkept` naming its sha256 and save point is `unkept`,
/// `prompt_unknown` naming its save point is `unknown`, a refusal at exit 1
/// is `ran`, and a short count, bytes past the count, a digest that differs,
/// a header of another shape or past 4096 bytes, a member past its kind's,
/// bytes after an answer that carries none, another answer, or another exit
/// is a `fault`. The connection stands after each, no frame byte sent.
/// Perturbations: skip the digest check, or the count's, admit a member past
/// a kind's, or admit bytes after `no_prompt`, and a row sends a frame or an
/// answer.
#[test]
fn a_prompt_read_that_is_no_frame_is_none_unkept_unknown_ran_or_fault() {
    let fx = fixture("prompt-faults");
    fx.put("granted", "read-prompt\n");
    std::fs::write(fx.dir.join("prompt"), PROMPT).unwrap();
    let n = PROMPT.len();
    let good = sha(PROMPT);
    let zeros = "0".repeat(64);
    let held = |sha256: &str, count: usize, extra: &str| {
        format!(
            r#"{{"kind":"prompt_held","sha256":"{sha256}","bytes":{count},"save_point":"{PUBLISHED}"{extra}}}"#
        )
    };
    let with = |head: String, body: &str, exit: u8| {
        format!("printf '%s\\n' '{head}'; {body}; exit {exit}")
    };
    let cases: Vec<(String, Value)> = vec![
        (
            "printf '{\"kind\":\"no_prompt\"}\\n'; exit 0".into(),
            serde_json::json!({"prompt":{"none":{}}}),
        ),
        (
            with(
                format!(
                    r#"{{"kind":"prompt_unkept","sha256":"{good}","save_point":"{PUBLISHED}"}}"#
                ),
                "true",
                0,
            ),
            serde_json::json!({"prompt":{"unkept":{"sha256":good,"save_point":PUBLISHED}}}),
        ),
        (
            with(
                format!(r#"{{"kind":"prompt_unknown","save_point":"{PUBLISHED}"}}"#),
                "true",
                0,
            ),
            serde_json::json!({"prompt":{"unknown":{"save_point":PUBLISHED}}}),
        ),
        (
            "printf '{\"kind\":\"boundary_unverified\"}\\n'; exit 1".into(),
            Value::from("ran"),
        ),
        (
            with(held(&good, n - 1, ""), "cat \"$d/prompt\"", 0),
            Value::from("fault"),
        ),
        (
            with(held(&good, n + 1, ""), "cat \"$d/prompt\"", 0),
            Value::from("fault"),
        ),
        (
            with(held(&good, n, ""), "cat \"$d/prompt\"; printf x", 0),
            Value::from("fault"),
        ),
        (
            with(held(&zeros, n, ""), "cat \"$d/prompt\"", 0),
            Value::from("fault"),
        ),
        (
            with(held(&good, n, r#","agent":"a1""#), "cat \"$d/prompt\"", 0),
            Value::from("fault"),
        ),
        (
            with(held(&good, n, ""), "cat \"$d/prompt\"", 2),
            Value::from("fault"),
        ),
        (
            "printf '{\"kind\":\"no_prompt\"}\\n'; printf x; exit 0".into(),
            Value::from("fault"),
        ),
        (
            "printf '{\"kind\":\"no_prompt\",\"agent\":\"a1\"}\\n'; exit 0".into(),
            Value::from("fault"),
        ),
        (
            with(
                r#"{"kind":"prompt_unknown","save_point":"a/b"}"#.into(),
                "true",
                0,
            ),
            Value::from("fault"),
        ),
        (
            with(
                format!(r#"{{"kind":"prompt_unkept","save_point":"{PUBLISHED}"}}"#),
                "true",
                0,
            ),
            Value::from("fault"),
        ),
        (
            "printf '{\"kind\":\"no_loop\"}\\n'; exit 0".into(),
            Value::from("fault"),
        ),
        (
            "head -c 5000 /dev/zero | tr '\\0' a; exit 0".into(),
            Value::from("fault"),
        ),
        (
            with(
                format!(r#"{{"kind":"prompt_unknown","save_point":"{PUBLISHED}","agent":"a1"}}"#),
                "true",
                0,
            ),
            Value::from("fault"),
        ),
        (
            with(
                format!(
                    r#"{{"kind":"prompt_unkept","sha256":"{good}","save_point":"{PUBLISHED}","agent":"a1"}}"#
                ),
                "true",
                0,
            ),
            Value::from("fault"),
        ),
    ];
    for (script, expect) in cases {
        fx.put("run-read-prompt", &format!("{script}\n"));
        let mut c = fx.opened_v4();
        c.send(PROMPT_ASK);
        assert!(c.value().get("started").is_some(), "{script}");
        let answer = c.value();
        match expect.as_str() {
            Some("ran") => assert_eq!(answer["ran"]["exit_code"], 1, "{script}"),
            Some(_) => assert_eq!(answer["fault"]["verb"], "read-prompt", "{script}: {answer}"),
            None => assert_eq!(answer, expect, "{script}"),
        }
        c.send(RUN_ASK);
        let run = c.value();
        assert!(run.get("run").is_some(), "the connection stands: {script}");
        // A prompt read is never kept as ended, its final line included.
        assert_eq!(run["run"]["ended"], Value::Null, "{script}");
    }
}

/// **The prompt judge takes the root program's own rendering**: the four
/// answers `read-prompt` serializes from `weaver-types` are the `prompt`
/// frame, `none`, `unkept` and `unknown`. Perturbation: read the header's
/// count from `length`, and `PromptHeld` is a fault.
#[test]
fn the_prompt_judge_takes_the_root_programs_own_rendering() {
    use std::os::unix::process::ExitStatusExt as _;
    use weaver_types::LifecycleAnswer;
    let exit0 = Some(ExitStatus::from_raw(0));
    let kept = |bytes: Vec<u8>| Kept {
        total: bytes.len(),
        bytes,
    };
    let none = Kept::default();
    let rendered = |answer: &LifecycleAnswer, after: &[u8]| {
        let mut out = serde_json::to_string(answer).unwrap().into_bytes();
        out.push(b'\n');
        out.extend_from_slice(after);
        kept(out)
    };
    let held = LifecycleAnswer::PromptHeld {
        sha256: sha(PROMPT),
        bytes: PROMPT.len() as u64,
        save_point: PUBLISHED.into(),
    };
    match prompt_answer(
        "r",
        "read-prompt",
        exit0,
        &rendered(&held, PROMPT),
        &none,
        None,
    )
    .0
    {
        Event::Framed(line, bytes) => {
            assert_eq!(
                line,
                format!(
                    r#"{{"prompt":{{"length":{},"sha256":"{}","save_point":"{PUBLISHED}"}}}}"#,
                    PROMPT.len(),
                    sha(PROMPT)
                )
            );
            assert_eq!(bytes, PROMPT);
        }
        _ => panic!("the root program's PromptHeld is a frame"),
    }
    for (answer, want) in [
        (
            LifecycleAnswer::NoPrompt,
            r#"{"prompt":{"none":{}}}"#.to_string(),
        ),
        (
            LifecycleAnswer::PromptUnkept {
                sha256: sha(PROMPT),
                save_point: PUBLISHED.into(),
            },
            format!(
                r#"{{"prompt":{{"unkept":{{"sha256":"{}","save_point":"{PUBLISHED}"}}}}}}"#,
                sha(PROMPT)
            ),
        ),
        (
            LifecycleAnswer::PromptUnknown {
                save_point: PUBLISHED.into(),
            },
            format!(r#"{{"prompt":{{"unknown":{{"save_point":"{PUBLISHED}"}}}}}}"#),
        ),
    ] {
        match prompt_answer(
            "r",
            "read-prompt",
            exit0,
            &rendered(&answer, b""),
            &none,
            None,
        )
        .0
        {
            Event::Final(line) => assert_eq!(line, want),
            _ => panic!("{answer:?} is a line"),
        }
    }
}

/// **A `save_points` runs `list-save-points` beside any run and carries its
/// object**, section 8.12: its grant read on its line, `started` and `ran`
/// carrying the root program's `SavePoints` while another run stands, and
/// the read never listed or kept. Perturbation: hold the read in machine A,
/// and it is `busy`.
#[test]
fn a_save_points_read_carries_the_listing_beside_any_run() {
    let fx = fixture("save-points");
    fx.put("granted", "list-save-points\nunload\n");
    fx.put(
        "run-list-save-points",
        &format!(
            "printf '{{\"kind\":\"save_points\",\"lines\":[{{\"name\":\"{PUBLISHED}\",\"loadable\":true}}]}}\\n'; exit 0\n"
        ),
    );
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    let unload = u.value()["started"]["run"].as_str().unwrap().to_string();
    let mut c = fx.opened_v4();
    c.send(SAVE_POINTS_ASK);
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "list-save-points");
    assert_eq!(ran["ran"]["answer"]["kind"], "save_points");
    assert_eq!(ran["ran"]["answer"]["lines"][0]["name"], PUBLISHED);
    c.send(RUN_ASK);
    let run = c.value();
    assert_eq!(
        run["run"]["ended"],
        Value::Null,
        "the listing is never kept as ended"
    );
    assert_eq!(run["run"]["standing"].as_array().unwrap().len(), 1);
    assert_eq!(run["run"]["standing"][0]["run"], unload.as_str());
    assert_eq!(
        fx.argv()[2..],
        [
            fx.read_line("list-save-points"),
            fx.run_line("list-save-points")
        ]
    );
    fx.put("release", "");
    assert!(u.value().get("ran").is_some());
}

/// **A `restore_named` is the verb `restore`, the save point on its standard
/// input**, section 8.12: its grant read on the `restore` line, then the one
/// line `{"save_point":"<value>"}` and the end of input, the principal left
/// out, its `RestoreNamed` back as `ran`, the run kept. A save point of
/// another shape, as the root program's rule reads one, is `ask_malformed`
/// with nothing read; a name of 255 bytes and a digest are taken. A version
/// 1 `verb` ask of `restore` feeds nothing (section 8.8's second
/// exception). Perturbations: admit a quote or a slash, and its row reads
/// the grant; feed the version 1 ask a line, and its input is not empty.
#[test]
fn a_restore_named_feeds_restore_its_one_line() {
    let fx = fixture("restore-named");
    fx.put("granted", "restore\n");
    fx.put(
        "run-restore",
        &format!(
            "cat >\"$d/stdin\"\nprintf '{{\"kind\":\"restore_named\",\"save_point\":\"{}\",\"name\":\"{PUBLISHED}\"}}\\n'\nexit 0\n",
            "a".repeat(64)
        ),
    );
    let mut c = fx.opened_v4();
    c.send(&restore_named_ask(PUBLISHED));
    assert_eq!(c.value()["started"]["run"], "0000000000000001");
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "restore");
    assert_eq!(ran["ran"]["answer"]["kind"], "restore_named");
    assert_eq!(
        std::fs::read_to_string(fx.dir.join("stdin")).unwrap(),
        format!("{{\"save_point\":\"{PUBLISHED}\"}}\n")
    );
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("restore"), fx.run_line("restore")]
    );
    c.send(RUN_ASK);
    assert_eq!(c.value()["run"]["ended"]["ran"]["verb"], "restore");
    let reads = fx.argv().len();
    for bad in [
        String::new(),
        "a".repeat(256),
        "a/b".into(),
        "a\"b".into(),
        "a\\b".into(),
        "a\nb".into(),
        ".".into(),
        "..".into(),
    ] {
        let mut c = fx.opened_v4();
        c.send(&restore_named_ask(&bad));
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{bad:?}");
        assert_eq!(
            refused["refused"]["detail"], "the save point is not of its shape",
            "{bad:?}"
        );
        assert!(c.closed(), "{bad:?}");
    }
    for line in [
        r#"{"restore_named":{"save_point":5,"principal":{"kind":"server"}}}"#,
        r#"{"restore_named":{"principal":{"kind":"server"}}}"#,
        &format!(r#"{{"restore_named":{{"save_point":"{PUBLISHED}"}}}}"#),
    ] {
        let mut c = fx.opened_v4();
        c.send(line);
        assert_eq!(word(&c.value()), "ask_malformed", "{line}");
        assert!(c.closed(), "{line}");
    }
    assert_eq!(fx.argv().len(), reads, "nothing read for a refused shape");
    for good in ["a".repeat(255), "b".repeat(64)] {
        let mut c = fx.opened_v4();
        c.send(&restore_named_ask(&good));
        assert!(c.value().get("started").is_some(), "{good}");
        assert!(c.value().get("ran").is_some(), "{good}");
        assert_eq!(
            std::fs::read_to_string(fx.dir.join("stdin")).unwrap(),
            format!("{{\"save_point\":\"{good}\"}}\n")
        );
    }
    let mut one = fx.opened("control");
    one.send(&verb_ask("restore"));
    assert!(one.value().get("started").is_some());
    assert!(one.value().get("ran").is_some());
    assert_eq!(
        std::fs::read(fx.dir.join("stdin")).unwrap(),
        b"",
        "a version 1 restore feeds nothing"
    );
}

/// **Version 4 keeps version 3's asks**, section 8.2: a `gate_request`, an
/// `install_loop` and a `loop` on a version 4 connection reach their own
/// root lines. Perturbation: judge the gate asks at version 3 alone, and
/// the `gate_request` is refused before a read.
#[test]
fn version_4_keeps_the_asks_of_version_3() {
    let fx = fixture("gate-on-v4");
    let mut c = fx.opened_v4();
    c.send(GATE_REQUEST_ASK);
    assert_eq!(
        c.value()["refused"]["detail"],
        "the grant read of the root line gate-request answers not granted"
    );
    send_install(&mut c, WIRES);
    assert_eq!(
        c.value()["refused"]["detail"],
        "the grant read of the root line install-loop answers not granted"
    );
    c.send(LOOP_ASK);
    assert_eq!(
        c.value()["refused"]["detail"],
        "the grant read of the root line read-loop answers not granted"
    );
    assert_eq!(
        fx.argv(),
        vec![
            fx.read_line("gate-request"),
            fx.read_line("install-loop"),
            fx.read_line("read-loop")
        ]
    );
}

/// **An older connection sees a `seed` by its name**, section 8.8: while a
/// `seed` asked at version 4 stands, a version 1 connection's `run` lists it
/// as `seed`, its `unload` is `busy` naming that run, and once it ends
/// `ended` names it. Perturbation: list a run only to a connection whose
/// version speaks its line, and the version 1 `standing` is empty.
#[test]
fn an_older_connection_sees_a_seed_by_its_name() {
    let fx = fixture("seed-seen-old");
    fx.put("granted", "seed\nunload\n");
    fx.put("run-seed", &format!("cat >/dev/null\n{WAIT_FOR_RELEASE}"));
    let mut s = fx.opened_v4();
    send_install_prompt(&mut s, PROMPT);
    let run = s.value()["started"]["run"].as_str().unwrap().to_string();
    let mut one = fx.opened("control");
    one.send(RUN_ASK);
    let standing = one.value();
    assert_eq!(standing["run"]["standing"][0]["verb"], "seed");
    assert_eq!(standing["run"]["standing"][0]["run"], run.as_str());
    one.send(&verb_ask("unload"));
    let busy = one.value();
    assert_eq!(word(&busy), "busy");
    assert_eq!(busy["refused"]["run"], run.as_str());
    fx.put("release", "");
    assert_eq!(s.value()["ran"]["verb"], "seed");
    one.send(RUN_ASK);
    let ended = one.value();
    assert_eq!(ended["run"]["ended"]["ran"]["verb"], "seed", "{ended}");
}

/// **`seed_state` is version 6's alone**, sections 8.2 and 8.14: at version
/// 5 one not naming `length` is `ask_unknown` and the connection stands, and
/// one naming `length` is `ask_malformed` and closes it. At version 6 an ask
/// naming `length` other than the four framed asks closes it, and the grants
/// are version 5's sixteen. Nothing is run. Perturbations: judge `seed_state`
/// at version 5, and it reads a grant; let it pass at version 6 without a
/// frame, and nothing closes.
#[test]
fn seed_state_is_version_6_s_alone() {
    let fx = fixture("asks-v6");
    fx.put("granted", "seed\n");
    let mut c = fx.opened_v5();
    c.send(r#"{"seed_state":{"principal":{"kind":"server"}}}"#);
    assert_eq!(word(&c.value()), "ask_unknown");
    c.send(&seed_state_ask(STATE));
    assert_eq!(word(&c.value()), "ask_malformed");
    assert!(c.closed());
    let mut c = fx.opened_v6();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(c.line(), r#"{"grants":{"verbs":["seed"]}}"#);
    let reads = fx.argv().len();
    assert_eq!(reads, 16, "version 6 reads version 5's sixteen grants");
    c.send(r#"{"prompt":{"length":1,"principal":{"kind":"server"}}}"#);
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop, a gate_adopt, an install_prompt or a seed_state alone"
    );
    assert!(c.closed());
    let mut c = fx.opened_v6();
    c.send(r#"{"seed_state":{"principal":{"kind":"server"}}}"#);
    assert_eq!(
        word(&c.value()),
        "ask_malformed",
        "a seed_state frames its bytes"
    );
    assert!(c.closed());
    assert_eq!(fx.argv().len(), reads, "no run and no further read");
}

/// **A `seed_state`'s frame is judged at its own bound**, section 8.14: a
/// length out of 1 to 262144 is `ask_malformed` and closes, and a frame of 1
/// or of 262144 bytes is taken, its grant read on the `seed` line. The
/// service judges neither the object nor its digest. Perturbation: judge it
/// at `install_prompt`'s bound, and the 262144 row is refused.
#[test]
fn a_seed_states_frame_is_judged_at_its_own_bound() {
    let fx = fixture("state-shape");
    let good = sha(STATE);
    for length in ["0", "262145"] {
        let mut c = fx.opened_v6();
        c.send(&format!(
            r#"{{"seed_state":{{"length":{length},"sha256":"{good}","principal":{{"kind":"server"}}}}}}"#
        ));
        assert_eq!(word(&c.value()), "ask_malformed", "{length}");
        assert!(c.closed(), "{length}");
    }
    assert!(fx.argv().is_empty());
    for length in [1, 262_144] {
        let bytes = vec![b'#'; length];
        let mut c = fx.opened_v6();
        send_seed_state(&mut c, &bytes);
        let refused = c.value();
        assert_eq!(word(&refused), "not_granted", "a frame of {length}");
        assert_eq!(
            refused["refused"]["detail"],
            "the grant read of the root line seed answers not granted"
        );
    }
    assert_eq!(fx.argv(), vec![fx.read_line("seed"), fx.read_line("seed")]);
}

/// **A `seed_state`'s bytes reach `seed` under the state form's line**,
/// section 8.14: the root program's standard input is exactly
/// `{"length":N,"sha256":"<hex>","form":"state"}`, a newline, the bytes
/// untouched, then its end, the principal left out, and its `StateSeeded`
/// comes back as `ran`. Perturbation: write `install_prompt`'s line, and the
/// standard input differs.
#[test]
fn a_seed_state_hands_seed_the_state_forms_line() {
    let fx = fixture("seed-state");
    fx.put("granted", "seed\n");
    fx.put(
        "run-seed",
        &format!(
            "cat >\"$d/stdin\"\nprintf '%s\\n' '{}'\nexit 0\n",
            state_seeded_answer()
        ),
    );
    let mut c = fx.opened_v6();
    send_seed_state(&mut c, STATE);
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "seed");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "state_seeded");
    assert_eq!(ran["ran"]["answer"]["entries"][1]["key"], "rules");
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\",\"form\":\"state\"}}\n",
        STATE.len(),
        sha(STATE)
    )
    .into_bytes();
    want.extend_from_slice(STATE);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    assert_eq!(fx.argv(), vec![fx.read_line("seed"), fx.run_line("seed")]);
}

// ---------------------------------------------------------------------------
// Version 8: the schema laid and Install state (section 8.16)

/// **Version 8's grants name eighteen**: version 7's sixteen, then
/// `lay-schema` and `install-state`, `seed` staying among the sixteen, each
/// read on its own fixed line. Perturbation: leave the two out of the
/// grants, and the list and the count are short.
#[test]
fn the_grants_of_version_8_name_the_two_lines_after_the_sixteen() {
    let fx = fixture("grants-v8");
    fx.put("granted", "show\nseed\nlay-schema\ninstall-state\n");
    let mut c = fx.opened_v8();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(
        c.line(),
        r#"{"grants":{"verbs":["show","seed","lay-schema","install-state"]}}"#
    );
    let reads = fx.argv();
    assert_eq!(reads.len(), 18, "version 8 reads eighteen grants");
    assert_eq!(
        reads[16..],
        [fx.read_line("lay-schema"), fx.read_line("install-state")]
    );
    let mut c = fx.opened_v7();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(c.line(), r#"{"grants":{"verbs":["show","seed"]}}"#);
    assert_eq!(fx.argv().len(), 18 + 16, "version 7 still reads sixteen");
}

/// **`lay_schema` and `install_state` are version 8's alone**: below it
/// each is `ask_unknown`, or `ask_malformed` naming a length, and closes.
/// Perturbation: judge them at version 7, and a grant is read.
#[test]
fn the_schema_asks_are_version_8_s_alone() {
    let fx = fixture("asks-v8");
    fx.put("granted", "lay-schema\ninstall-state\n");
    for ask in [
        r#"{"lay_schema":{"principal":{"kind":"server"}}}"#,
        r#"{"install_state":{"principal":{"kind":"server"}}}"#,
    ] {
        let mut c = fx.opened_v7();
        c.send(ask);
        assert_eq!(word(&c.value()), "ask_unknown", "{ask}");
    }
    let mut c = fx.opened_v7();
    c.send(&lay_schema_ask(SCHEMA));
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop, a gate_adopt, an install_prompt or a seed_state alone"
    );
    assert!(c.closed());
    let mut c = fx.opened_v8();
    c.send(r#"{"prompt":{"length":1,"principal":{"kind":"server"}}}"#);
    let refused = c.value();
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop, a gate_adopt, an install_prompt, a seed_state, an install_state or a lay_schema alone"
    );
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "nothing is read or run");
}

/// **A `lay_schema`'s frame is judged at its own bound with its two
/// members**: a length out of 1 to 65536, a version out of 1 to 2^63 - 1 or
/// missing, and an origin empty, past 255 bytes, holding a non-printable
/// byte or missing are each `ask_malformed` naming its member and close. A
/// frame of 65536 bytes is taken, its grant read on `lay-schema`.
/// Perturbations: judge it at `install_loop`'s bound, or drop the origin's
/// rule, and the row is admitted to wait for its bytes, refused late with
/// another detail.
#[test]
fn a_lay_schemas_frame_is_judged_at_its_own_bound() {
    let fx = fixture("schema-shape");
    let good = sha(SCHEMA);
    let ask = |length: &str, version: &str, origin: &str| {
        format!(
            r#"{{"lay_schema":{{"length":{length},"sha256":"{good}"{version}{origin},"principal":{{"kind":"server"}}}}}}"#
        )
    };
    let long = format!(r#","origin":"{}""#, "o".repeat(256));
    let length = "the frame's length is not an integer from 1 to 65536";
    let version = "the frame's version is not an integer from 1 to 2^63 - 1";
    let origin = "the frame's origin is not 1 to 255 printable ASCII bytes";
    for (line, what, detail) in [
        (
            ask("0", r#","version":1"#, r#","origin":"o""#),
            "length 0",
            length,
        ),
        (
            ask("65537", r#","version":1"#, r#","origin":"o""#),
            "length 65537",
            length,
        ),
        (
            ask("1", r#","version":0"#, r#","origin":"o""#),
            "version 0",
            version,
        ),
        (
            ask("1", r#","version":9223372036854775808"#, r#","origin":"o""#),
            "version 2^63",
            version,
        ),
        (
            ask("1", r#","version":"1""#, r#","origin":"o""#),
            "version a string",
            version,
        ),
        (ask("1", "", r#","origin":"o""#), "no version", version),
        (
            ask("1", r#","version":1"#, r#","origin":"""#),
            "an empty origin",
            origin,
        ),
        (
            ask("1", r#","version":1"#, &long),
            "an origin of 256",
            origin,
        ),
        (
            ask("1", r#","version":1"#, r#","origin":"a\tb""#),
            "a tab",
            origin,
        ),
        (ask("1", r#","version":1"#, ""), "no origin", origin),
    ] {
        let mut c = fx.opened_v8();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{what}");
        assert_eq!(refused["refused"]["detail"], detail, "{what}");
        assert!(c.closed(), "{what}");
    }
    assert!(fx.argv().is_empty());
    let bytes = vec![b'#'; 65_536];
    let mut c = fx.opened_v8();
    send_lay_schema(&mut c, &bytes);
    let refused = c.value();
    assert_eq!(word(&refused), "not_granted");
    assert_eq!(
        refused["refused"]["detail"],
        "the grant read of the root line lay-schema answers not granted"
    );
    assert_eq!(fx.argv(), vec![fx.read_line("lay-schema")]);
}

/// **A `lay_schema`'s bytes reach `lay-schema` under the schema's line**,
/// section 8.16: the root program's standard input is exactly
/// `{"length":N,"sha256":"<hex>","form":"schema","version":V,"origin":"<string>"}`,
/// a newline, the bytes untouched, then its end, the principal left out,
/// and its `SchemaLaid` comes back as `ran`. Perturbation: drop the
/// schema's members from the line, and the standard input differs.
#[test]
fn a_lay_schema_hands_lay_schema_the_schemas_line() {
    let fx = fixture("lay-schema");
    fx.put("granted", "lay-schema\n");
    fx.put(
        "run-lay-schema",
        &format!(
            "cat >\"$d/stdin\"\nprintf '%s\\n' '{}'\nexit 0\n",
            schema_laid_answer()
        ),
    );
    let mut c = fx.opened_v8();
    send_lay_schema(&mut c, SCHEMA);
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "lay-schema");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "schema_laid");
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\",\"form\":\"schema\",\"version\":3,\"origin\":\"sv-0123456789abcdef\"}}\n",
        SCHEMA.len(),
        sha(SCHEMA)
    )
    .into_bytes();
    want.extend_from_slice(SCHEMA);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    assert_eq!(
        fx.argv(),
        vec![fx.read_line("lay-schema"), fx.run_line("lay-schema")]
    );
}

/// **An origin holding `"` or `\\` reaches the root program as the service
/// spells a JSON string**, one escape each, the one spelling the root
/// program admits. Perturbation: write the origin unescaped, and the line
/// does not parse.
#[test]
fn a_lay_schemas_origin_is_spelled_as_one_json_string() {
    let fx = fixture("lay-schema-origin");
    fx.put("granted", "lay-schema\n");
    fx.put("run-lay-schema", "cat >\"$d/stdin\"\nexit 1\n");
    let mut c = fx.opened_v8();
    let origin = r#"a "q" \ b"#;
    c.stream
        .write_all(
            format!(
                "{}\n",
                serde_json::json!({"lay_schema": {
                    "length": SCHEMA.len(),
                    "sha256": sha(SCHEMA),
                    "version": 1,
                    "origin": origin,
                    "principal": {"kind": "server"},
                }})
            )
            .as_bytes(),
        )
        .unwrap();
    c.stream.write_all(SCHEMA).unwrap();
    assert!(c.value().get("started").is_some());
    let _ = c.value();
    let stdin = std::fs::read(fx.dir.join("stdin")).unwrap();
    let line = &stdin[..stdin.iter().position(|b| *b == b'\n').unwrap()];
    let parsed: Value = serde_json::from_slice(line).unwrap();
    assert_eq!(parsed["origin"], origin);
    assert!(
        std::str::from_utf8(line)
            .unwrap()
            .ends_with(r#","origin":"a \"q\" \\ b"}"#)
    );
}

/// **`install_state` is `seed_state` renamed, run on `install-state`**, and
/// at version 8 `install_prompt` runs `install-state` too, while
/// `seed_state` stays on its alias's `seed` line; at version 7
/// `install_prompt` still runs `seed`. Perturbation: leave `install_prompt`
/// on `seed` at version 8, and its run line differs.
#[test]
fn install_state_and_the_prompt_run_install_state_at_version_8() {
    let fx = fixture("install-state");
    fx.put("granted", "seed\ninstall-state\n");
    fx.put(
        "run-install-state",
        &format!(
            "cat >\"$d/stdin\"\nprintf '%s\\n' '{}'\nexit 0\n",
            state_seeded_answer()
        ),
    );
    fx.put(
        "run-seed",
        "cat >/dev/null\nprintf '%s\\n' '{\"kind\":\"prompt_refused\",\"cause\":\"frame\"}'\nexit 1\n",
    );
    let mut c = fx.opened_v8();
    c.stream
        .write_all(format!("{}\n", install_state_ask(STATE)).as_bytes())
        .unwrap();
    c.stream.write_all(STATE).unwrap();
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "install-state");
    assert_eq!(ran["ran"]["answer"]["kind"], "state_seeded");
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\",\"form\":\"state\"}}\n",
        STATE.len(),
        sha(STATE)
    )
    .into_bytes();
    want.extend_from_slice(STATE);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    let prompt = b"You are Ada.";
    let prompt_ask = |bytes: &[u8]| {
        format!(
            r#"{{"install_prompt":{{"length":{},"sha256":"{}","principal":{{"kind":"server"}}}}}}"#,
            bytes.len(),
            sha(bytes)
        )
    };
    for (version_8, line) in [(true, "install-state"), (false, "seed")] {
        let mut c = if version_8 {
            fx.opened_v8()
        } else {
            fx.opened_v7()
        };
        c.stream
            .write_all(format!("{}\n", prompt_ask(prompt)).as_bytes())
            .unwrap();
        c.stream.write_all(prompt).unwrap();
        assert!(c.value().get("started").is_some(), "{line}");
        let ran = c.value();
        assert_eq!(ran["ran"]["verb"], line, "install_prompt runs {line}");
    }
    let mut c = fx.opened_v8();
    send_seed_state(&mut c, STATE);
    assert!(c.value().get("started").is_some());
    assert_eq!(
        c.value()["ran"]["verb"],
        "seed",
        "seed_state keeps its alias"
    );
    let argv = fx.argv();
    assert!(argv.contains(&fx.run_line("install-state")));
    assert!(argv.contains(&fx.run_line("seed")));
}

// ---------------------------------------------------------------------------
// Version 9: the held turn, the nine tables and a channel's conversation
// ---------------------------------------------------------------------------

fn opening_v9(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":9,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

impl Fixture {
    /// A control connection opened at version 9, its `open` read.
    fn opened_v9(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v9("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":9,"instance":"{INSTANCE}"}}}}"#),
            "a version 9 opening is answered open at version 9"
        );
        client
    }
}

/// The `held_turn` ask as the contract writes it (section 8.17).
fn held_turn_ask(answer: &str, run: &str, turn: &str) -> String {
    format!(
        r#"{{"held_turn":{{"answer":{},"run":{},"turn":{},"principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        js(answer),
        js(run),
        js(turn)
    )
}

/// The `set_conversation` ask as the contract writes it (section 8.19).
fn set_conversation_ask(channel: Value, conversation: Value) -> String {
    format!(
        r#"{{"set_conversation":{{"channel":{channel},"conversation":{conversation},"principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#
    )
}

/// A tables frame's bytes: one member, `entries` (section 8.18).
const TABLES: &[u8] = br#"{"entries":{"routes":[{"position":0,"caller_kind":"uid","caller":4000,"loop":"ste-default","approved_by":"pe-1","approved_at":"2026-12-17T00:00:00Z"}]}}"#;

/// The `install_tables` ask for `bytes`, as the contract writes it.
fn install_tables_ask(bytes: &[u8]) -> String {
    format!(
        r#"{{"install_tables":{{"length":{},"sha256":"{}","principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

/// The root program's `TablesInstalled` for [`TABLES`], section 8.18.
fn tables_installed_answer() -> String {
    format!(
        r#"{{"kind":"tables_installed","sha256":"{}","bytes":{},"save_point":"0004-20261217T000000Z.save-point"}}"#,
        sha(TABLES),
        TABLES.len()
    )
}

/// **Version 9's grants name twenty-two**: version 8's eighteen, then
/// `release-turn`, `refuse-turn`, `install-tables` and `set-conversation`,
/// each read on its own fixed line, and version 8 still reads eighteen.
/// Perturbation: leave the four out of the grants, and the list and the
/// count are short.
#[test]
fn the_grants_of_version_9_name_the_four_lines_after_the_eighteen() {
    let fx = fixture("grants-v9");
    fx.put(
        "granted",
        "show\ninstall-state\nrelease-turn\ninstall-tables\nset-conversation\n",
    );
    let mut c = fx.opened_v9();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(
        c.line(),
        r#"{"grants":{"verbs":["show","install-state","release-turn","install-tables","set-conversation"]}}"#
    );
    let reads = fx.argv();
    assert_eq!(reads.len(), 22, "version 9 reads twenty-two grants");
    assert_eq!(
        reads[18..],
        [
            fx.read_line("release-turn"),
            fx.read_line("refuse-turn"),
            fx.read_line("install-tables"),
            fx.read_line("set-conversation"),
        ]
    );
    let mut c = fx.opened_v8();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(c.line(), r#"{"grants":{"verbs":["show","install-state"]}}"#);
    assert_eq!(fx.argv().len(), 22 + 18, "version 8 still reads eighteen");
}

/// **The three control asks are version 9's alone**: below it each is
/// `ask_unknown`, and an `install_tables` naming a length `ask_malformed`,
/// closing; at version 9 a length outside the seven framed asks names
/// `install_tables` among them. Perturbation: judge them at version 8, and
/// a grant is read.
#[test]
fn the_control_asks_are_version_9_s_alone() {
    let fx = fixture("asks-v9");
    fx.put(
        "granted",
        "release-turn\nrefuse-turn\ninstall-tables\nset-conversation\n",
    );
    for ask in [
        held_turn_ask("release", "r-1", "7"),
        r#"{"install_tables":{"principal":{"kind":"server"}}}"#.to_string(),
        set_conversation_ask(0.into(), "c-1".into()),
    ] {
        let mut c = fx.opened_v8();
        c.send(&ask);
        assert_eq!(word(&c.value()), "ask_unknown", "{ask}");
    }
    let mut c = fx.opened_v8();
    c.send(&install_tables_ask(TABLES));
    let refused = c.value();
    assert_eq!(word(&refused), "ask_malformed");
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop, a gate_adopt, an install_prompt, a seed_state, an install_state or a lay_schema alone"
    );
    assert!(c.closed());
    let mut c = fx.opened_v9();
    c.send(r#"{"held_turn":{"length":1,"principal":{"kind":"server"}}}"#);
    let refused = c.value();
    assert_eq!(
        refused["refused"]["detail"],
        "an ask naming length is an install_loop, a gate_adopt, an install_prompt, a seed_state, an install_state, a lay_schema or an install_tables alone"
    );
    assert!(c.closed());
    assert!(fx.argv().is_empty(), "nothing is read or run");
}

/// **A `held_turn` runs the line of its answer with the held turn's one
/// line** (section 8.17): `release` on `release-turn`, `refuse` on
/// `refuse-turn`, the standard input exactly `{"run":"<run>","turn":"<turn>"}`
/// and a newline, the principal left out, and the root program's object
/// carried back as `ran`. Perturbation: run both answers on one line, and
/// the refusal's argv differs.
#[test]
fn a_held_turn_runs_the_line_of_its_answer() {
    let fx = fixture("held-turn");
    fx.put("granted", "release-turn\nrefuse-turn\n");
    fx.put(
        "run-release-turn",
        "cat >\"$d/stdin\"\nprintf '%s\\n' '{\"kind\":\"turn_released\",\"run\":\"r \\\"1\\\"\",\"turn\":\"7\"}'\nexit 0\n",
    );
    fx.put(
        "run-refuse-turn",
        "cat >\"$d/stdin-refuse\"\nprintf '%s\\n' '{\"kind\":\"not_held\",\"run\":\"r-1\",\"turn\":\"7\"}'\nexit 1\n",
    );
    let mut c = fx.opened_v9();
    c.send(&held_turn_ask("release", r#"r "1""#, "7"));
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "release-turn");
    assert_eq!(ran["ran"]["exit_code"], 0);
    assert_eq!(ran["ran"]["answer"]["kind"], "turn_released");
    assert_eq!(
        std::fs::read_to_string(fx.dir.join("stdin")).unwrap(),
        "{\"run\":\"r \\\"1\\\"\",\"turn\":\"7\"}\n"
    );
    c.send(&held_turn_ask("refuse", "r-1", "7"));
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "refuse-turn");
    assert_eq!(ran["ran"]["exit_code"], 1);
    assert_eq!(ran["ran"]["answer"]["kind"], "not_held");
    assert_eq!(
        std::fs::read_to_string(fx.dir.join("stdin-refuse")).unwrap(),
        "{\"run\":\"r-1\",\"turn\":\"7\"}\n"
    );
    assert_eq!(
        fx.argv(),
        [
            fx.read_line("release-turn"),
            fx.run_line("release-turn"),
            fx.read_line("refuse-turn"),
            fx.run_line("refuse-turn"),
        ]
    );
}

/// **A `held_turn` of another shape is `ask_malformed` and closes**
/// (section 8.17): an answer that is neither `release` nor `refuse`, a
/// `turn` that is not a string, a `run` empty, past 256 bytes or holding a
/// control character, and a principal of another shape. A `run` of 256
/// bytes is taken. Perturbation: drop the bound, and the 257-byte run is
/// read for its grant.
#[test]
fn a_held_turn_of_another_shape_is_malformed() {
    let fx = fixture("held-turn-shape");
    fx.put("granted", "");
    let ask = |answer: Value, run: Value, turn: Value| {
        serde_json::json!({"held_turn": {
            "answer": answer, "run": run, "turn": turn,
            "principal": {"kind": "server"},
        }})
        .to_string()
    };
    for (line, detail) in [
        (
            ask("maybe".into(), "r-1".into(), "7".into()),
            "the answer is not release or refuse",
        ),
        (
            ask("release".into(), "r-1".into(), 7.into()),
            "the turn is not a string of 1 to 256 bytes without a control character",
        ),
        (
            ask("release".into(), "".into(), "7".into()),
            "the run is not a string of 1 to 256 bytes without a control character",
        ),
        (
            ask("release".into(), "r".repeat(257).into(), "7".into()),
            "the run is not a string of 1 to 256 bytes without a control character",
        ),
        (
            ask("refuse".into(), "r-1".into(), "7\u{7}".into()),
            "the turn is not a string of 1 to 256 bytes without a control character",
        ),
        (
            r#"{"held_turn":{"answer":"release","run":"r-1","turn":"7"}}"#.to_string(),
            "the principal is not of its shape",
        ),
    ] {
        let mut c = fx.opened_v9();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line:.80}");
        assert_eq!(refused["refused"]["detail"], detail, "{line:.80}");
        assert!(c.closed(), "{line:.80}");
    }
    assert!(fx.argv().is_empty(), "nothing is read or run");
    let mut c = fx.opened_v9();
    c.send(&ask("release".into(), "r".repeat(256).into(), "7".into()));
    assert_eq!(word(&c.value()), "not_granted");
    assert_eq!(fx.argv(), [fx.read_line("release-turn")]);
}

/// **A `held_turn` is one of machine A's runs** (section 8.17, a verb ask in
/// everything): while another run stands it is `busy`, naming that run.
/// Perturbation: let it run beside, as `read-prompt` does, and it starts.
#[test]
fn a_held_turn_is_busy_beside_another_run() {
    let fx = fixture("held-turn-busy");
    fx.put("granted", "release-turn\nunload\n");
    fx.put("run-unload", WAIT_FOR_RELEASE);
    let mut u = fx.opened("control");
    u.send(&verb_ask("unload"));
    assert_eq!(u.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    let mut c = fx.opened_v9();
    c.send(&held_turn_ask("release", "r-1", "7"));
    let refused = c.value();
    assert_eq!(word(&refused), "busy");
    assert_eq!(refused["refused"]["run"], "0000000000000001");
    fx.put("release", "");
    let _ = u.line();
}

/// **An `install_tables`'s bytes reach `install-tables` under the tables
/// form's line** (section 8.18): the standard input is exactly
/// `{"length":N,"sha256":"<hex>","form":"tables"}`, a newline, the bytes
/// untouched, then its end, and its `TablesInstalled` comes back as `ran`.
/// A length past 262144 is `ask_malformed`. Perturbation: hand it the state
/// form's line, and the standard input differs.
#[test]
fn an_install_tables_hands_install_tables_the_tables_line() {
    let fx = fixture("install-tables");
    fx.put("granted", "install-tables\n");
    fx.put(
        "run-install-tables",
        &format!(
            "cat >\"$d/stdin\"\nprintf '%s\\n' '{}'\nexit 0\n",
            tables_installed_answer()
        ),
    );
    let mut c = fx.opened_v9();
    c.stream
        .write_all(format!("{}\n", install_tables_ask(TABLES)).as_bytes())
        .unwrap();
    c.stream.write_all(TABLES).unwrap();
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "install-tables");
    assert_eq!(ran["ran"]["answer"]["kind"], "tables_installed");
    let mut want = format!(
        "{{\"length\":{},\"sha256\":\"{}\",\"form\":\"tables\"}}\n",
        TABLES.len(),
        sha(TABLES)
    )
    .into_bytes();
    want.extend_from_slice(TABLES);
    assert_eq!(std::fs::read(fx.dir.join("stdin")).unwrap(), want);
    assert_eq!(
        fx.argv(),
        [
            fx.read_line("install-tables"),
            fx.run_line("install-tables")
        ]
    );
    let mut c = fx.opened_v9();
    c.send(&format!(
        r#"{{"install_tables":{{"length":262145,"sha256":"{}","principal":{{"kind":"server"}}}}}}"#,
        sha(TABLES)
    ));
    let refused = c.value();
    assert_eq!(
        refused["refused"]["detail"],
        "the frame's length is not an integer from 1 to 262144"
    );
    assert!(c.closed());
}

/// **A `lay_schema` at version 9 asks that the schema declare `routes`**
/// (section 8.16): its line ends `,"routes":"required"}`, and at version 8
/// it does not. Perturbation: add the member at every version, and version
/// 8's line differs.
#[test]
fn a_lay_schema_at_version_9_requires_routes() {
    let fx = fixture("lay-schema-v9");
    fx.put("granted", "lay-schema\n");
    fx.put("run-lay-schema", "cat >>\"$d/stdin\"\nexit 1\n");
    for c in [fx.opened_v9(), fx.opened_v8()] {
        let mut c = c;
        send_lay_schema(&mut c, SCHEMA);
        assert!(c.value().get("started").is_some());
        let _ = c.value();
    }
    let stdin = std::fs::read(fx.dir.join("stdin")).unwrap();
    let head = |version_9: bool| {
        let mut line = format!(
            "{{\"length\":{},\"sha256\":\"{}\",\"form\":\"schema\",\"version\":3,\"origin\":\"sv-0123456789abcdef\"",
            SCHEMA.len(),
            sha(SCHEMA)
        );
        if version_9 {
            line.push_str(",\"routes\":\"required\"");
        }
        line.push_str("}\n");
        line.into_bytes()
    };
    let mut want = head(true);
    want.extend_from_slice(SCHEMA);
    want.extend(head(false));
    want.extend_from_slice(SCHEMA);
    assert_eq!(stdin, want);
}

/// **A `set_conversation` runs `set-conversation` with the setting's one
/// line** (section 8.19): exactly `{"channel":P,"conversation":"<c>"}`, or
/// `null` for a cleared channel, and a newline, the principal left out.
/// Perturbation: write the conversation unquoted, and the line differs.
#[test]
fn a_set_conversation_feeds_its_setting() {
    let fx = fixture("set-conversation");
    fx.put("granted", "set-conversation\n");
    fx.put(
        "run-set-conversation",
        "cat >>\"$d/stdin\"\nprintf '%s\\n' '{\"kind\":\"conversation_kept\",\"channel\":0,\"conversation\":\"c-1\",\"at\":\"next_load\"}'\nexit 0\n",
    );
    let mut c = fx.opened_v9();
    c.send(&set_conversation_ask(0.into(), "c-2026-12-16-a".into()));
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "set-conversation");
    assert_eq!(ran["ran"]["answer"]["at"], "next_load");
    c.send(&set_conversation_ask(
        9_007_199_254_740_991u64.into(),
        Value::Null,
    ));
    assert!(c.value().get("started").is_some());
    let _ = c.value();
    assert_eq!(
        std::fs::read_to_string(fx.dir.join("stdin")).unwrap(),
        "{\"channel\":0,\"conversation\":\"c-2026-12-16-a\"}\n\
         {\"channel\":9007199254740991,\"conversation\":null}\n"
    );
}

/// **A `set_conversation` of another shape is `ask_malformed` and closes**
/// (section 8.19): a channel negative, past 2^53 - 1, fractional or absent,
/// and a conversation holding a space, past 64 bytes, empty, a number or
/// absent. Perturbation: admit any string, and the spaced one is read for
/// its grant.
#[test]
fn a_set_conversation_of_another_shape_is_malformed() {
    let fx = fixture("set-conversation-shape");
    fx.put("granted", "");
    let channel = "the channel is not an integer from 0 to 9007199254740991";
    let conversation =
        "the conversation is not null or 1 to 64 bytes of ASCII letters, digits, ., _ and -";
    for (line, detail) in [
        (set_conversation_ask((-1).into(), "c".into()), channel),
        (
            set_conversation_ask(9_007_199_254_740_992u64.into(), "c".into()),
            channel,
        ),
        (set_conversation_ask(1.5.into(), "c".into()), channel),
        (
            r#"{"set_conversation":{"conversation":"c","principal":{"kind":"server"}}}"#
                .to_string(),
            channel,
        ),
        (set_conversation_ask(0.into(), "a b".into()), conversation),
        (
            set_conversation_ask(0.into(), "c".repeat(65).into()),
            conversation,
        ),
        (set_conversation_ask(0.into(), "".into()), conversation),
        (set_conversation_ask(0.into(), 7.into()), conversation),
        (
            r#"{"set_conversation":{"channel":0,"principal":{"kind":"server"}}}"#.to_string(),
            conversation,
        ),
    ] {
        let mut c = fx.opened_v9();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line:.80}");
        assert_eq!(refused["refused"]["detail"], detail, "{line:.80}");
        assert!(c.closed(), "{line:.80}");
    }
    assert!(fx.argv().is_empty(), "nothing is read or run");
}

// ---------------------------------------------------------------------------
// Version 10: several loops, by name
// ---------------------------------------------------------------------------

fn opening_v10(purpose: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":10,"purpose":"{purpose}","agent":"a1"}}}}"#)
}

impl Fixture {
    /// A control connection opened at version 10, its `open` read.
    fn opened_v10(&self) -> Client {
        let mut client = self.client();
        client.send(&opening_v10("control"));
        assert_eq!(
            client.line(),
            format!(r#"{{"open":{{"version":10,"instance":"{INSTANCE}"}}}}"#),
            "a version 10 opening is answered open at version 10"
        );
        client
    }
}

/// The `install_loop` ask of version 10 for `bytes`, naming the loop and,
/// where given, its cap (section 8.9).
fn install_loop_v10_ask(bytes: &[u8], name: &str, max_decodes: Option<&str>) -> String {
    let cap = max_decodes.map_or(String::new(), |cap| format!(r#","max_decodes":{cap}"#));
    format!(
        r#"{{"install_loop":{{"length":{},"sha256":"{}","name":{}{cap},"principal":{{"kind":"person","person_id":"pe-0123456789abcdef"}}}}}}"#,
        bytes.len(),
        sha(bytes),
        js(name)
    )
}

/// The `loop` ask of version 10, naming the loop.
fn loop_v10_ask(name: &str) -> String {
    format!(
        r#"{{"loop":{{"name":{},"principal":{{"kind":"server"}}}}}}"#,
        js(name)
    )
}

/// The `loops` ask of version 10.
const LOOPS_ASK: &str = r#"{"loops":{"principal":{"kind":"server"}}}"#;

/// A `remove_loop` ask of version 10 naming `name`.
fn remove_loop_ask(name: &str) -> String {
    format!(
        r#"{{"remove_loop":{{"name":{},"principal":{{"kind":"server"}}}}}}"#,
        js(name)
    )
}

/// **Version 10's grants name twenty-three**: version 9's twenty-two, then
/// `remove-loop` on its own fixed line, and version 9 still reads
/// twenty-two. Perturbation: leave `remove-loop` out of the grants, and the
/// list and the count are short; read it at version 9, and version 9's
/// count is long.
#[test]
fn the_grants_of_version_10_name_remove_loop_after_the_twenty_two() {
    let fx = fixture("grants-v10");
    fx.put("granted", "show\nset-conversation\nremove-loop\n");
    let mut c = fx.opened_v10();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(
        c.line(),
        r#"{"grants":{"verbs":["show","set-conversation","remove-loop"]}}"#
    );
    let reads = fx.argv();
    assert_eq!(reads.len(), 23, "version 10 reads twenty-three grants");
    assert_eq!(reads[22], fx.read_line("remove-loop"));
    let mut c = fx.opened_v9();
    c.send(r#"{"grants":{}}"#);
    assert_eq!(
        c.line(),
        r#"{"grants":{"verbs":["show","set-conversation"]}}"#
    );
    assert_eq!(fx.argv().len(), 23 + 22, "version 9 still reads twenty-two");
}

/// **A `remove_loop` runs `remove-loop` with the loop's one line** (section
/// 8.9, version 10): exactly `{"name":"<name>"}` and a newline, the
/// principal left out, under the line's own grant, `ran` carrying the root
/// program's answer; ungranted it is `not_granted` naming the root line. It
/// is a run machine A holds, never one beside the others. Perturbation: run
/// it under `read-loop`'s grant, or hand it the list's line, and a row
/// fails; list it among the runs beside, and the last row fails.
#[test]
fn a_remove_loop_feeds_its_name() {
    let fx = fixture("remove-loop");
    fx.put("granted", "remove-loop\n");
    fx.put(
        "run-remove-loop",
        "cat >>\"$d/stdin\"\nprintf '%s\\n' '{\"kind\":\"loop_removed\",\"name\":\"triage\"}'\nexit 0\n",
    );
    let mut c = fx.opened_v10();
    c.send(&remove_loop_ask("triage"));
    assert!(c.value().get("started").is_some());
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "remove-loop");
    assert_eq!(ran["ran"]["answer"]["kind"], "loop_removed");
    assert_eq!(ran["ran"]["answer"]["name"], "triage");
    assert_eq!(
        std::fs::read_to_string(fx.dir.join("stdin")).unwrap(),
        "{\"name\":\"triage\"}\n"
    );
    fx.put("granted", "read-loop\n");
    let mut c = fx.opened_v10();
    c.send(&remove_loop_ask("triage"));
    let refused = c.value();
    assert_eq!(word(&refused), "not_granted");
    assert_eq!(
        refused["refused"]["detail"],
        "the grant read of the root line remove-loop answers not granted"
    );
    assert!(!beside("remove-loop"), "a removal is held by machine A");
}

/// **A version 10 install hands the root program the loop's name and, where
/// asked, its cap** (section 8.9): `{"length","sha256","name"}` with
/// `max_decodes` after the name where the ask named one and absent where
/// not, then the bytes, and `ran` carries the root program's object. A
/// version 10 opening is answered at version 10, and the grants name the
/// same lines. Perturbation: drop the name from the root program's line, or
/// write a cap the ask did not name, and a row fails.
#[test]
fn a_version_10_install_names_its_loop_and_its_cap() {
    let fx = fixture("install-v10");
    fx.put("granted", "install-loop\n");
    fx.put(
        "run-install-loop",
        "cat >\"$d/stdin\"\nprintf '{\"kind\":\"loop_installed\",\"sha256\":\"s\",\"bytes\":45,\"name\":\"triage\",\"max_decodes\":3}\\n'\nexit 0\n",
    );
    for (cap, members) in [
        (Some("3"), r#","name":"triage","max_decodes":3"#),
        (None, r#","name":"triage""#),
    ] {
        let mut c = fx.opened_v10();
        c.send(&install_loop_v10_ask(WIRES, "triage", cap));
        let _ = c.stream.write_all(WIRES);
        assert!(c.value().get("started").is_some(), "{cap:?}");
        let ran = c.value();
        assert_eq!(ran["ran"]["exit_code"], 0, "{cap:?}");
        assert_eq!(ran["ran"]["answer"]["name"], "triage", "{cap:?}");
        let mut want = format!(
            "{{\"length\":{},\"sha256\":\"{}\"{members}}}\n",
            WIRES.len(),
            sha(WIRES)
        )
        .into_bytes();
        want.extend_from_slice(WIRES);
        assert_eq!(
            std::fs::read(fx.dir.join("stdin")).unwrap(),
            want,
            "{cap:?}"
        );
    }
}

/// What a `read-loop` below version 10 is asked: the loop `default`.
fn default_asked() -> weaver_types::laid_loop::LoopRead {
    weaver_types::laid_loop::LoopRead::Named(weaver_types::laid_loop::DEFAULT_NAME.into())
}

/// **A version 10 install or loop of another shape is `ask_malformed` and
/// starts nothing** (section 8.9): a name outside `[a-z0-9-]{1,64}`, none,
/// or a cap that is not an integer from 1 to 63 closes the connection before
/// any grant is read, its detail naming what failed. `loops` below version
/// 10 is `ask_unknown`. Perturbation: admit any row's value, and it starts a
/// run or is refused for another reason (a frame's bytes not arriving).
#[test]
fn a_version_10_loop_ask_of_another_shape_is_malformed() {
    let fx = fixture("loop-v10-malformed");
    fx.put("granted", "install-loop\nread-loop\n");
    let long = "a".repeat(65);
    let name = "the loop's name is not";
    let cap = "the loop's max_decodes is not";
    let rows = [
        (install_loop_v10_ask(WIRES, "TRIAGE", None), name),
        (install_loop_v10_ask(WIRES, "", None), name),
        (install_loop_v10_ask(WIRES, &long, None), name),
        (install_loop_v10_ask(WIRES, "wires", None), name),
        (install_loop_v10_ask(WIRES, "t", Some("0")), cap),
        (install_loop_v10_ask(WIRES, "t", Some("64")), cap),
        (install_loop_v10_ask(WIRES, "t", Some("\"3\"")), cap),
        (install_loop_v10_ask(WIRES, "t", Some("3.5")), cap),
        (install_loop_v10_ask(WIRES, "t", Some("null")), cap),
        (
            format!(
                r#"{{"install_loop":{{"length":{},"sha256":"{}","principal":{{"kind":"server"}}}}}}"#,
                WIRES.len(),
                sha(WIRES)
            ),
            name,
        ),
        (loop_v10_ask("Triage"), name),
        (loop_v10_ask(""), name),
        (loop_v10_ask("wires"), name),
        (
            r#"{"loop":{"principal":{"kind":"server"}}}"#.to_string(),
            name,
        ),
        (remove_loop_ask("Triage"), name),
        (remove_loop_ask(""), name),
        (remove_loop_ask("wires"), name),
        (
            r#"{"remove_loop":{"principal":{"kind":"server"}}}"#.to_string(),
            name,
        ),
    ];
    for (row, detail) in rows {
        let mut c = fx.opened_v10();
        c.send(&row);
        let value = c.value();
        assert_eq!(word(&value), "ask_malformed", "{row}");
        assert!(
            value.to_string().contains(detail),
            "{row} refused for its own reason: {value}"
        );
        assert!(c.closed(), "{row}");
    }
    assert_eq!(fx.argv(), Vec::<String>::new(), "nothing started");
    for ask in [LOOPS_ASK.to_string(), remove_loop_ask("triage")] {
        let mut c = fx.opened_v9();
        c.send(&ask);
        assert_eq!(word(&c.value()), "ask_unknown", "{ask}");
    }
}

/// **A version 10 loop reads one loop by name and `loops` lists them**
/// (section 8.9): `read-loop` is handed `{"name":"<name>"}` or
/// `{"list":{}}` on its standard input, the frame names the loop and its
/// cap, and the list is `{"loops":[...]}`, both under `read-loop`'s grant.
/// Perturbation: hand the read no name, or answer the list as a frame, and a
/// row fails.
#[test]
fn a_version_10_loop_reads_by_name_and_loops_lists() {
    let fx = fixture("loop-v10");
    fx.put("granted", "read-loop\n");
    std::fs::write(fx.dir.join("wires"), WIRES).unwrap();
    let header = format!(
        r#"{{"kind":"loop_laid","sha256":"{}","bytes":{},"laid":"{LAID}","name":"triage","max_decodes":3}}"#,
        sha(WIRES),
        WIRES.len()
    );
    fx.put(
        "run-read-loop",
        &format!("cat >\"$d/stdin\"; printf '%s\\n' '{header}'; cat \"$d/wires\"; exit 0\n"),
    );
    let mut c = fx.opened_v10();
    c.send(&loop_v10_ask("triage"));
    assert!(c.value().get("started").is_some());
    assert_eq!(
        c.line(),
        format!(
            r#"{{"loop":{{"length":{},"sha256":"{}","laid":"{LAID}","name":"triage","max_decodes":3}}}}"#,
            WIRES.len(),
            sha(WIRES)
        )
    );
    assert_eq!(c.bytes(WIRES.len()), WIRES);
    assert_eq!(
        std::fs::read(fx.dir.join("stdin")).unwrap(),
        b"{\"name\":\"triage\"}\n"
    );
    let listed = format!(
        r#"{{"kind":"loops_listed","loops":[{{"name":"triage","sha256":"{}","bytes":{},"laid":"{LAID}","max_decodes":3}}]}}"#,
        sha(WIRES),
        WIRES.len()
    );
    fx.put(
        "run-read-loop",
        &format!("cat >\"$d/stdin\"; printf '%s\\n' '{listed}'; exit 0\n"),
    );
    c.send(LOOPS_ASK);
    assert!(c.value().get("started").is_some());
    assert_eq!(
        c.line(),
        format!(
            r#"{{"loops":[{{"name":"triage","sha256":"{}","bytes":{},"laid":"{LAID}","max_decodes":3}}]}}"#,
            sha(WIRES),
            WIRES.len()
        )
    );
    assert_eq!(
        std::fs::read(fx.dir.join("stdin")).unwrap(),
        b"{\"list\":{}}\n"
    );
}

/// **The loop judge holds each answer to the ask it answers** (section 8.9,
/// version 10): a list answered by a frame or `no_loop`, or a name answered
/// by a list, is a `fault`; a list holding more than eight, out of name
/// order, of another member, or followed by bytes is a `fault`; and an empty
/// list is `{"loops":[]}`. Perturbation: drop any one check, and its row
/// answers.
#[test]
fn the_loop_judge_holds_each_answer_to_its_ask() {
    use std::os::unix::process::ExitStatusExt as _;
    let exit0 = Some(ExitStatus::from_raw(0));
    let kept = |text: String| Kept {
        total: text.len(),
        bytes: text.into_bytes(),
    };
    let none = Kept::default();
    let one = |name: &str| {
        format!(
            r#"{{"name":"{name}","sha256":"{}","bytes":3,"laid":"{LAID}","max_decodes":8}}"#,
            sha(b"abc")
        )
    };
    let listed = |loops: &[String]| {
        format!(
            "{{\"kind\":\"loops_listed\",\"loops\":[{}]}}\n",
            loops.join(",")
        )
    };
    let judged = |out: String, listing: bool| match loop_answer(
        "r",
        "read-loop",
        exit0,
        &kept(out),
        &none,
        None,
        (
            &if listing {
                weaver_types::laid_loop::LoopRead::List
            } else {
                weaver_types::laid_loop::LoopRead::Named("a".into())
            },
            10,
        ),
    )
    .0
    {
        Event::Final(line) => line,
        Event::Framed(line, _) => format!("framed {line}"),
        _ => "other".into(),
    };
    assert_eq!(judged(listed(&[]), true), r#"{"loops":[]}"#);
    assert_eq!(
        judged(listed(&[one("a"), one("b")]), true),
        format!("{{\"loops\":[{},{}]}}", one("a"), one("b"))
    );
    let laid = format!(
        "{{\"kind\":\"loop_laid\",\"sha256\":\"{}\",\"bytes\":3,\"laid\":\"{LAID}\",\"name\":\"a\",\"max_decodes\":8}}\nabc",
        sha(b"abc")
    );
    assert!(judged(laid.clone(), false).starts_with("framed "));
    let nine: Vec<String> = (0..9).map(|n| one(&format!("l{n}"))).collect();
    for (row, out, listing) in [
        ("a list answered by a frame", laid.clone(), true),
        (
            "a list answered none",
            "{\"kind\":\"no_loop\"}\n".into(),
            true,
        ),
        ("a name answered by a list", listed(&[one("a")]), false),
        ("nine", listed(&nine), true),
        ("out of order", listed(&[one("b"), one("a")]), true),
        ("twice", listed(&[one("a"), one("a")]), true),
        (
            "another member",
            listed(&[one("a").replace('}', r#","file":"x"}"#)]),
            true,
        ),
        (
            "a cap past 63",
            listed(&[one("a").replace(":8}", ":64}")]),
            true,
        ),
        ("bytes after", format!("{}abc", listed(&[one("a")])), true),
        (
            "a frame with no name",
            laid.replace(r#","name":"a""#, ""),
            false,
        ),
        // **The frame is the loop asked, its header its six members** (the
        // planning seat's review of 2026-12-17 on #834).
        (
            "a frame naming another loop",
            laid.replace(r#""name":"a""#, r#""name":"b""#),
            false,
        ),
        (
            "a header past its six members",
            laid.replace(r#""max_decodes":8}"#, r#""max_decodes":8,"file":"x"}"#),
            false,
        ),
    ] {
        let line = judged(out, listing);
        assert!(line.starts_with(r#"{"fault""#), "{row}: {line}");
    }
}

/// **A version 10 loop ask naming a member twice is `ask_malformed` and
/// closes** (section 8.2, the planning seat's review of 2026-12-17 on #834):
/// an `install_loop` naming `name` or `max_decodes` twice, a `loop` naming
/// `name` twice, a `loops` naming `principal` twice and a `remove_loop`
/// naming `name` twice are each refused before any grant is read, so
/// `{"name":"evil","name":"triage"}` never reads `triage`. Each naming its
/// members once is read for its grant.
/// Perturbation: leave the four out of the look, and the rows are read for
/// their grant.
#[test]
fn a_version_10_loop_ask_naming_a_member_twice_is_malformed() {
    let fx = fixture("loop-twice");
    fx.put("granted", "");
    let frame = format!(r#""length":{},"sha256":"{}""#, WIRES.len(), sha(WIRES));
    let principal = r#""principal":{"kind":"server"}"#;
    for line in [
        format!(r#"{{"install_loop":{{{frame},"name":"evil","name":"triage",{principal}}}}}"#),
        format!(
            r#"{{"install_loop":{{{frame},"name":"triage","max_decodes":3,"max_decodes":9,{principal}}}}}"#
        ),
        format!(r#"{{"loop":{{"name":"evil","name":"triage",{principal}}}}}"#),
        format!(r#"{{"loops":{{{principal},{principal}}}}}"#),
        format!(r#"{{"remove_loop":{{"name":"evil","name":"triage",{principal}}}}}"#),
    ] {
        let mut c = fx.opened_v10();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line:.90}");
        assert_eq!(
            refused["refused"]["detail"], "the line names a member twice",
            "{line:.90}"
        );
        assert!(c.closed(), "{line:.90}");
    }
    assert!(fx.argv().is_empty(), "nothing is read or run");
    for line in [
        format!(r#"{{"loop":{{"name":"triage",{principal}}}}}"#),
        format!(r#"{{"loops":{{{principal}}}}}"#),
        format!(r#"{{"remove_loop":{{"name":"triage",{principal}}}}}"#),
    ] {
        let mut c = fx.opened_v10();
        c.send(&line);
        assert_eq!(word(&c.value()), "not_granted", "{line:.90}");
    }
}

/// **An ask of version 9 naming a member twice is `ask_malformed` and
/// closes** (section 8.2, the planning seat's note of 2026-12-17): a
/// `held_turn` naming `answer` twice, one spelled with an escape, a
/// `set_conversation` naming `channel` twice, an `install_tables` naming
/// `length` twice, and a principal naming `kind` twice, each refused before
/// any grant is read, so `{"answer":"refuse","answer":"release"}` never runs
/// `release-turn`. The same asks naming each member once are read for their
/// grant. Perturbation: drop the look, and the first row runs the second
/// `answer`'s line.
#[test]
fn a_version_9_ask_naming_a_member_twice_is_malformed() {
    let fx = fixture("ask-twice");
    fx.put("granted", "");
    let principal = r#""principal":{"kind":"server"}"#;
    for line in [
        format!(r#"{{"held_turn":{{"answer":"refuse","answer":"release","run":"r-1","turn":"7",{principal}}}}}"#),
        format!(r#"{{"held_turn":{{"answer":"refuse","\u0061nswer":"release","run":"r-1","turn":"7",{principal}}}}}"#),
        format!(r#"{{"set_conversation":{{"channel":1,"channel":2,"conversation":"c-1",{principal}}}}}"#),
        format!(
            r#"{{"install_tables":{{"length":3,"length":4,"sha256":"{}",{principal}}}}}"#,
            "a".repeat(64)
        ),
        r#"{"held_turn":{"answer":"refuse","run":"r-1","turn":"7","principal":{"kind":"server","kind":"server"}}}"#.to_string(),
    ] {
        let mut c = fx.opened_v9();
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line:.90}");
        assert_eq!(
            refused["refused"]["detail"], "the line names a member twice",
            "{line:.90}"
        );
        assert!(c.closed(), "{line:.90}");
    }
    assert!(fx.argv().is_empty(), "nothing is read or run");
    // Each member once, a string holding a quote, a brace and a comma
    // among them: read for its grant.
    for line in [
        format!(r#"{{"held_turn":{{"answer":"refuse","run":"r-\",{{1","turn":"7",{principal}}}}}"#),
        format!(r#"{{"set_conversation":{{"channel":1,"conversation":"c-1",{principal}}}}}"#),
    ] {
        let mut c = fx.opened_v9();
        c.send(&line);
        assert_eq!(word(&c.value()), "not_granted", "{line:.90}");
    }
}
