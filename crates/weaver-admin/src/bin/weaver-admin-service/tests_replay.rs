//! **A `replay` and its frames** (`weaver-admin-operator-contract` sections
//! 8.20's exchange and 8.21): the service's half, against the stand-in for
//! sudo. The root program's half is `src/replay/tests.rs`.

use super::*;

const RUN: &str = "2026-12-30T04:19:02.113Z-a1-0123456789abcdef";
pub(super) const SERVER: &str = r#""principal":{"kind":"server"}"#;
/// The stand-in reads its whole input, keeps it, and answers.
const READS_ALL: &str = "cat > \"$d/stdin\"\n";

/// The ask's members but the principal, for `frames` of `bytes` in all.
pub(super) fn members(frames: &[&[u8]]) -> String {
    let whole = frames.concat();
    format!(
        r#""source":{{"session":"s-a1","run":"{RUN}","through":1}},"session":"s-a1.replay-1","go_on":null,"elect":{{"readout":false,"surprisal":true,"field":4}},"frames":{},"bytes":{},"sha256":"{}""#,
        frames.len(),
        whole.len(),
        sha(&whole)
    )
}

fn ask(members: &str) -> String {
    format!(r#"{{"replay":{{{members},{SERVER}}}}}"#)
}

pub(super) fn frame_line(n: u64, bytes: &[u8]) -> String {
    format!(
        r#"{{"frame":{{"n":{n},"length":{},"sha256":"{}"}}}}"#,
        bytes.len(),
        sha(bytes)
    )
}

impl Client {
    fn frame(&mut self, n: u64, bytes: &[u8]) {
        self.send(&frame_line(n, bytes));
        self.stream.write_all(bytes).unwrap();
    }
}

pub(super) fn opened(fx: &Fixture, version: u64) -> Client {
    let mut client = fx.client();
    client.send(&format!(
        r#"{{"weaver_admin":{{"version":{version},"purpose":"control","agent":"a1"}}}}"#
    ));
    assert_eq!(
        client.line(),
        format!(r#"{{"open":{{"version":{version},"instance":"{INSTANCE}"}}}}"#)
    );
    client
}

/// The answer to a `run` ask once no run stands, so what the root program was
/// given is whole.
fn ended(fx: &Fixture) -> Value {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let mut c = opened(fx, 13);
        c.send(RUN_ASK);
        let run = c.value();
        if run["run"]["standing"].as_array().unwrap().is_empty() {
            return run["run"]["ended"].clone();
        }
        assert!(Instant::now() < until, "the run ends");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn given(fx: &Fixture) -> Vec<u8> {
    std::fs::read(fx.dir.join("stdin")).unwrap_or_default()
}

pub(super) const ONE: &[u8] = b"{\"run\":{}}\n{\"frame\"";
const TWO: &[u8] = b":1}\n{}\n";

/// **The transcript's lines of version 13** (section 8.21's list): what the
/// root program answers is the stand-in's, in the shapes `src/replay/tests.rs`
/// and the coordinator's own tests hold.
pub(super) fn transcript(fx: &Fixture, r: &mut Recorder) {
    let mut old = fx.client();
    r.ask("replay below version 13", &mut old, &opening_v11("control"));
    r.answer("replay below version 13", &mut old);
    r.ask("replay below version 13", &mut old, &ask(&members(&[ONE])));
    r.answer("replay below version 13", &mut old);
    let mut c = fx.client();
    let line = opening_v11("control").replace("11", "13");
    r.ask("control at version 13", &mut c, &line);
    r.answer("control at version 13", &mut c);
    fx.put("granted", "show\nload\nunload\nreplay\n");
    r.ask("grants at version 13", &mut c, r#"{"grants":{}}"#);
    r.answer("grants at version 13", &mut c);
    r.ask("run at version 13", &mut c, RUN_ASK);
    r.answer("run at version 13", &mut c);
    let source = format!(r#"{{"session":"s-a1","run":"{RUN}","through":1}}"#);
    let run = "2026-12-30T05:02:41.870Z-a1-fedcba9876543210-replay";
    let mut replayed = |case: &str, members: &str, frames: &[&[u8]], answer: &str, code: u8| {
        fx.put(
            "run-replay",
            &format!("cat >/dev/null\nprintf '%s\\n' '{answer}'\nexit {code}\n"),
        );
        r.ask(case, &mut c, &ask(members));
        r.answer(case, &mut c);
        for (n, bytes) in (1..).zip(frames) {
            r.ask(case, &mut c, &frame_line(n, bytes));
            // The bytes themselves are not a line, and are kept by none.
            c.stream.write_all(bytes).unwrap();
            r.answer(case, &mut c);
        }
        r.answer(case, &mut c);
    };
    let refused = |cause: &str| format!(r#"{{"kind":"replay_refused","cause":"{cause}"}}"#);
    let two = members(&[ONE, TWO]);
    replayed(
        "replay",
        &two,
        &[ONE, TWO],
        &format!(
            r#"{{"kind":"replaying","run":"{run}","session":"s-a1.replay-1","source":{source},"turns":1}}"#
        ),
        0,
    );
    replayed(
        "replay refused: stream",
        &two,
        &[ONE, TWO],
        &refused("stream"),
        1,
    );
    let on = members(&[ONE]).replacen("null", r#"{"tools":"on"}"#, 1);
    replayed("replay refused: go_on", &on, &[ONE], &refused("go_on"), 1);
    replayed(
        "replay refused: running",
        &members(&[ONE]),
        &[ONE],
        r#"{"kind":"agent_running"}"#,
        1,
    );
    for (state, done, outcome) in [
        ("active", 0, "null"),
        ("idle", 1, r#"{"kind":"certified"}"#),
    ] {
        fx.put(
            "run-show",
            &format!(
                "printf '%s\\n' '{}'\nexit 0\n",
                format_args!(
                    r#"{{"kind":"state","state":"{state}","replay":{{"session":"s-a1.replay-1","source":{source},"turns":1,"done":{done},"outcome":{outcome}}}}}"#
                )
            ),
        );
        let case = "show while a replay stands";
        r.ask(case, &mut c, &verb_ask("show"));
        r.answer(case, &mut c);
        r.answer(case, &mut c);
    }
}

/// **A whole replay crosses frame by frame.** The run is started on the ask's
/// line alone, each frame is answered `fed` once it was written, and the root
/// program is given its first line, each frame's line and bytes and then the
/// end, with no principal. The connection stands after, and so does its next
/// ask. A frame's bytes that look like lines are bytes.
///
/// Perturbations: leave the principal in the line, drop a frame's number,
/// answer `fed` before the write, or end the input after the first frame.
#[test]
fn a_replay_crosses_frame_by_frame() {
    let fx = fixture("replay-whole");
    fx.put("granted", "replay\n");
    fx.put("run-replay", READS_ALL);
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&[ONE, TWO])));
    assert_eq!(c.line(), r#"{"started":{"run":"0000000000000001"}}"#);
    c.frame(1, ONE);
    assert_eq!(c.line(), r#"{"fed":{"n":1}}"#);
    c.frame(2, TWO);
    assert_eq!(c.line(), r#"{"fed":{"n":2}}"#);
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "replay", "{ran}");
    assert_eq!(ran["ran"]["exit_code"], 0, "{ran}");
    let mut whole = format!("{{\"form\":\"replay\",{}}}\n", members(&[ONE, TWO])).into_bytes();
    for (n, bytes) in [(1, ONE), (2, TWO)] {
        whole.extend(
            format!(
                "{{\"length\":{},\"sha256\":\"{}\",\"frame\":{n}}}\n",
                bytes.len(),
                sha(bytes)
            )
            .bytes(),
        );
        whole.extend(bytes);
    }
    assert_eq!(
        String::from_utf8_lossy(&given(&fx)),
        String::from_utf8_lossy(&whole)
    );
    assert_eq!(fx.argv(), [fx.read_line("replay"), fx.run_line("replay")]);
    c.send(RUN_ASK);
    assert_eq!(c.value()["run"]["ended"]["ran"]["verb"], "replay");
}

/// **Two frames sent at once are read one after the other**: what follows a
/// frame waits as the next line until its `fed` is said. A line past the last
/// frame is one sent while the ask is outstanding.
#[test]
fn frames_sent_ahead_wait_their_turn() {
    let fx = fixture("replay-ahead");
    fx.put("granted", "replay\n");
    fx.put("run-replay", READS_ALL);
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&[ONE, TWO])));
    c.line();
    let mut both = Vec::new();
    for (n, bytes) in [(1, ONE), (2, TWO)] {
        both.extend(format!("{}\n", frame_line(n, bytes)).bytes());
        both.extend(bytes);
    }
    c.stream.write_all(&both).unwrap();
    assert_eq!(c.line(), r#"{"fed":{"n":1}}"#);
    assert_eq!(c.line(), r#"{"fed":{"n":2}}"#);
    assert_eq!(c.value()["ran"]["exit_code"], 0);

    fx.put("run-replay", &format!("{READS_ALL}sleep 0.3\n"));
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&[ONE])));
    c.line();
    c.frame(1, ONE);
    assert_eq!(c.line(), r#"{"fed":{"n":1}}"#);
    c.send(RUN_ASK);
    assert_eq!(word(&c.value()), "ask_outstanding");
    assert!(c.closed());
    // The run went on without its connection.
    assert_eq!(ended(&fx)["ran"]["exit_code"], 0);
}

/// **The ask's line is judged whole before a grant is read**: a member too
/// many, missing, named twice or out of its range is `ask_malformed`, and the
/// connection closes with nothing run.
///
/// Perturbation: judge the line without `ReplayLine`, or drop the look at
/// `form`, and a row waits for its grant.
#[test]
fn a_replays_line_is_judged_before_its_grant() {
    let fx = fixture("replay-line");
    fx.put("granted", "replay\n");
    let good = members(&[ONE]);
    let with = |old: &str, new: &str| {
        assert!(good.contains(old), "{old}");
        ask(&good.replacen(old, new, 1))
    };
    let rows = [
        ask(&format!(r#"{good},"more":1"#)),
        ask(&format!(r#"{good},"form":"replay""#)),
        ask(&format!(r#"{good},"frames":1"#)),
        with(r#""go_on":null,"#, ""),
        with(r#""go_on":null"#, r#""go_on":"no""#),
        with(r#""through":1"#, r#""through":0"#),
        with(r#""through":1"#, r#""through":1,"through":1"#),
        with(r#""session":"s-a1.replay-1""#, r#""session":"s-a1""#),
        with(r#""session":"s-a1.replay-1""#, r#""session":"""#),
        with(r#""frames":1"#, r#""frames":0"#),
        with(r#""frames":1"#, r#""frames":257"#),
        with(r#""bytes":"#, r#""bytes":67108865,"was":"#),
        with(r#""readout":false"#, r#""readout":0"#),
        with(
            r#"{"readout":false,"surprisal":true,"field":4}"#,
            "[false,true,4]",
        ),
        format!(r#"{{"replay":{{{good}}}}}"#),
        format!(r#"{{"replay":{{{good},"principal":{{"kind":"nobody"}}}}}}"#),
    ];
    for line in rows {
        let mut c = opened(&fx, 13);
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line}\n{refused}");
        assert!(c.closed(), "{line}");
    }
    assert!(fx.argv().is_empty(), "nothing is read or run");
}

/// **A `go_on` that is an object reaches the root program**, which refuses it
/// by name (section 8.21.1): the service judges no more of it than that.
#[test]
fn playing_on_is_the_root_programs_to_refuse() {
    let fx = fixture("replay-go-on");
    fx.put("granted", "replay\n");
    fx.put("run-replay", READS_ALL);
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&[ONE]).replacen(
        "null",
        r#"{"tools":"off"}"#,
        1,
    )));
    c.line();
    c.frame(1, ONE);
    assert_eq!(c.line(), r#"{"fed":{"n":1}}"#);
    c.line();
    assert!(String::from_utf8_lossy(&given(&fx)).contains(r#""go_on":{"tools":"off"},"#));
}

/// **`replay` is version 13's**, and version 12 is spoken by no one: its
/// opening is refused as one past the last is, naming the versions there are.
/// Below 13 the ask is unknown and the connection stands, a grants answer
/// leaves the line out, and at 13 it names it last.
#[test]
fn the_replay_ask_is_version_13_s_alone() {
    let fx = fixture("replay-version");
    fx.put("granted", "show\nremove-loop\nreplay\n");
    for version in [12, 16] {
        let mut c = fx.client();
        c.send(&format!(
            r#"{{"weaver_admin":{{"version":{version},"purpose":"control","agent":"a1"}}}}"#
        ));
        let refused = c.value();
        assert_eq!(word(&refused), "version_unknown", "{refused}");
        assert_eq!(
            refused["refused"]["versions"],
            serde_json::json!([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15])
        );
        assert!(c.closed());
    }
    let mut c = opened(&fx, 11);
    c.send(&ask(&members(&[ONE])));
    assert_eq!(word(&c.value()), "ask_unknown");
    c.send(r#"{"grants":{}}"#);
    assert_eq!(c.line(), r#"{"grants":{"verbs":["show","remove-loop"]}}"#);
    let mut c = opened(&fx, 13);
    c.send(r#"{"install_series":{"frames":1}}"#);
    assert_eq!(word(&c.value()), "ask_unknown");
    c.send(r#"{"grants":{}}"#);
    assert_eq!(
        c.line(),
        r#"{"grants":{"verbs":["show","remove-loop","replay"]}}"#
    );
    assert!(!fx.argv().contains(&fx.run_line("replay")));
}

/// **A refusal before the start sends for no frame**, and the connection
/// stands: no grant, and another run of the agent.
#[test]
fn a_replay_not_started_leaves_the_connection() {
    let fx = fixture("replay-refused");
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&[ONE])));
    assert_eq!(word(&c.value()), "not_granted");
    fx.put("granted", "replay\nload\n");
    fx.put("run-load", "sleep 0.4\n");
    let mut other = opened(&fx, 13);
    other.send(&verb_ask("load"));
    other.line();
    c.send(&ask(&members(&[ONE])));
    let busy = c.value();
    assert_eq!(word(&busy), "busy");
    assert_eq!(busy["refused"]["run"], "0000000000000001");
    c.send(r#"{"grants":{}}"#);
    assert_eq!(c.line(), r#"{"grants":{"verbs":["load","replay"]}}"#);
}

/// **A frame out of order, out of shape or late cuts the input** (section
/// 8.20's bounds): the word is `ask_malformed`, the connection closes, and the
/// root program meets the end of its input after the frames that were fed,
/// and nothing of the wrong one.
///
/// Perturbations: judge no number, let a member more pass, keep no bound on
/// the line or on the bytes, or count neither against the series' own.
#[test]
fn a_wrong_or_late_frame_cuts_the_input() {
    let good = frame_line(2, TWO);
    let rows: Vec<(&str, Option<String>, &str)> = vec![
        ("n", Some(frame_line(3, TWO)), "where 2 is due"),
        ("n again", Some(frame_line(1, TWO)), "where 2 is due"),
        ("no n", Some(good.replace(r#""n":2,"#, "")), "shape"),
        (
            "more",
            Some(good.replace(r#""n":2"#, r#""n":2,"of":2"#)),
            "shape",
        ),
        (
            "twice",
            Some(good.replace(r#""n":2"#, r#""n":3,"n":2"#)),
            "shape",
        ),
        (
            "beside",
            Some(good.replace("}}", r#"},"more":1}"#)),
            "shape",
        ),
        ("empty", Some(frame_line(2, b"")), "length"),
        (
            "long",
            Some(good.replace(&format!(r#""length":{}"#, TWO.len()), r#""length":262145"#)),
            "length",
        ),
        ("sha", Some(good.replace(&sha(TWO), "00")), "sha256"),
        ("an ask", Some(RUN_ASK.into()), "shape"),
        ("a line past its bound", Some(" ".repeat(5000)), "4096"),
        ("no line", None, "frame 2's line did not arrive"),
        (
            "no bytes",
            Some(good.clone()),
            "frame 2's bytes did not arrive",
        ),
    ];
    for (n, (what, line, detail)) in rows.into_iter().enumerate() {
        let fx = fixture(&format!("replay-wrong-{n}"));
        fx.put("granted", "replay\n");
        fx.put("run-replay", READS_ALL);
        let mut c = opened(&fx, 13);
        c.send(&ask(&members(&[ONE, TWO])));
        c.line();
        c.frame(1, ONE);
        assert_eq!(c.line(), r#"{"fed":{"n":1}}"#);
        if let Some(line) = line {
            c.send(&line);
        }
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{what}: {refused}");
        let said = refused["refused"]["detail"].as_str().unwrap();
        assert!(said.contains(detail), "{what}: {said}");
        assert!(c.closed(), "{what}");
        assert_eq!(ended(&fx)["ran"]["verb"], "replay", "{what}: the run ends");
        let given = given(&fx);
        assert!(given.ends_with(ONE), "{what}: the first frame, and no more");
    }
}

/// **The whole series has a bound of its own**, however prompt each frame.
/// Perturbation: bound each frame alone, and all of them are fed.
#[test]
fn a_series_past_its_bound_is_cut() {
    let fx = fixture_with("replay-slow", |service| {
        service.timing.series = Duration::from_millis(400);
    });
    fx.put("granted", "replay\n");
    fx.put("run-replay", READS_ALL);
    let frames = [ONE; 9];
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&frames)));
    c.line();
    let mut last = Value::Null;
    for n in 1..=9 {
        std::thread::sleep(Duration::from_millis(100));
        // A write after the cut meets a closed connection, whose last line
        // still stands to be read.
        let _ = c
            .stream
            .write_all(&[format!("{}\n", frame_line(n, ONE)).as_bytes(), ONE].concat());
        last = c.value();
        if last["fed"].is_null() {
            break;
        }
    }
    assert_eq!(word(&last), "ask_malformed", "{last}");
    assert_eq!(ended(&fx)["ran"]["verb"], "replay");
}

/// **Bytes that come after the bound are late**, though a read was under way
/// when it passed. Perturbation: let each read last 20 ms whatever is left,
/// and the bytes are taken.
#[test]
fn bytes_past_the_bound_are_not_taken() {
    let (mut near, mut far) = UnixStream::pair().unwrap();
    let (_run, events) = mpsc::channel();
    let begun = Instant::now();
    let sender = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(12));
        let _ = far.write_all(ONE);
        far
    });
    let came = series_read(
        &mut near,
        &mut Vec::new(),
        &events,
        begun + Duration::from_millis(2),
        Wanted::Bytes(ONE.len()),
    );
    assert!(matches!(came, Came::Late));
    drop(sender.join().unwrap());
}

/// **A root program that answers before its input ends is heard at once**: its
/// final line comes in place of the `fed`, whether the connector is to send a
/// line, is inside a frame or has just sent one, and the connection closes.
///
/// Perturbations: look at the run only between frames, and the row waits for
/// its frame's bound and reads `ask_malformed`; or let the feed wait on for a
/// frame past the root program's end, and the answer comes that much later.
#[test]
fn an_early_answer_stands_in_for_the_fed() {
    for (n, sends) in ["nothing", "a line", "a frame"].into_iter().enumerate() {
        let fx = fixture_with(&format!("replay-early-{n}"), |service| {
            service.timing.frame = Duration::from_secs(8);
            service.timing.feed = Duration::from_secs(8);
        });
        fx.put("granted", "replay\n");
        fx.put(
            "run-replay",
            "read -r line\nsleep 0.3\nprintf '{\"kind\":\"replay_refused\",\"cause\":\"input\"}\\n'\nexit 1\n",
        );
        let large = vec![b'x'; 262_144];
        let mut c = opened(&fx, 13);
        c.send(&ask(&members(&[&large, ONE])));
        c.line();
        let began = Instant::now();
        match sends {
            "a line" => c.send(&frame_line(1, &large)),
            "a frame" => c.frame(1, &large),
            _ => {}
        }
        let ran = c.value();
        assert_eq!(ran["ran"]["exit_code"], 1, "{sends}: {ran}");
        assert_eq!(ran["ran"]["answer"]["cause"], "input", "{sends}: {ran}");
        assert!(c.closed(), "{sends}");
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "{sends}: heard at once"
        );
    }
}

/// **A connector that goes ends the root program's input** where it goes, and
/// the run's end is kept.
#[test]
fn a_connector_that_goes_ends_the_input() {
    for (n, sends) in ["nothing", "half a line", "half a frame"]
        .into_iter()
        .enumerate()
    {
        let fx = fixture_with(&format!("replay-gone-{n}"), |service| {
            service.timing.frame = Duration::from_secs(8);
            service.timing.series = Duration::from_secs(8);
        });
        fx.put("granted", "replay\n");
        fx.put("run-replay", READS_ALL);
        let mut c = opened(&fx, 13);
        c.send(&ask(&members(&[ONE, TWO])));
        c.line();
        let line = frame_line(1, ONE);
        match sends {
            "half a line" => c.stream.write_all(&line.as_bytes()[..9]).unwrap(),
            "half a frame" => {
                c.send(&line);
                c.stream.write_all(&ONE[..4]).unwrap();
            }
            _ => {}
        }
        drop(c);
        assert_eq!(ended(&fx)["ran"]["verb"], "replay", "{sends}");
        let given = String::from_utf8(given(&fx)).unwrap();
        assert_eq!(given.lines().count(), 1, "{sends}: the first line alone");
    }
}

/// **A root program that takes no input costs the feed's bound and no more**:
/// the connection closes with no word, and the run is let go.
#[test]
fn a_frame_not_taken_closes_the_connection() {
    let fx = fixture("replay-stuck");
    fx.put("granted", "replay\n");
    fx.put("run-replay", "read -r line\nsleep 2\n");
    let large = vec![b'x'; 262_144];
    let mut c = opened(&fx, 13);
    c.send(&ask(&members(&[&large])));
    c.line();
    let began = Instant::now();
    c.frame(1, &large);
    assert!(c.closed());
    assert!(began.elapsed() < Duration::from_millis(1800));
    assert_eq!(ended(&fx)["ran"]["verb"], "replay");
}

/// **No ask of any version names a member twice** (section 8.2, #833): the
/// parse keeps the last of two, so a line with two values is refused before a
/// grant is read, and the connection closes. One row for each ask that the
/// versions before 9 brought; the later ones have their own tests.
///
/// Perturbation: look at the asks of version 9 on alone, and each row is read
/// for its grant or answered.
#[test]
fn an_older_ask_naming_a_member_twice_is_malformed() {
    let fx = fixture("older-twice");
    fx.put("granted", "");
    let frame = format!(r#""length":3,"sha256":"{}""#, "a".repeat(64));
    let rows = [
        (1, r#"{"run":{"a":1,"a":2}}"#.to_string()),
        (1, r#"{"grants":{},"grants":{}}"#.into()),
        (
            1,
            format!(r#"{{"verb":{{"verb":"show","verb":"unload",{SERVER}}}}}"#),
        ),
        (
            1,
            format!(r#"{{"verb":{{"verb":"show",{SERVER},{SERVER}}}}}"#),
        ),
        (
            2,
            format!(r#"{{"install_loop":{{{frame},"length":4,{SERVER}}}}}"#),
        ),
        (2, format!(r#"{{"loop":{{{SERVER},{SERVER}}}}}"#)),
        (3, format!(r#"{{"gate_request":{{{SERVER},{SERVER}}}}}"#)),
        (
            3,
            format!(r#"{{"gate_adopt":{{{frame},"length":4,{SERVER}}}}}"#),
        ),
        (
            4,
            format!(r#"{{"install_prompt":{{{frame},"length":4,{SERVER}}}}}"#),
        ),
        (4, format!(r#"{{"prompt":{{{SERVER},{SERVER}}}}}"#)),
        (4, format!(r#"{{"save_points":{{{SERVER},{SERVER}}}}}"#)),
        (
            4,
            format!(r#"{{"restore_named":{{"save_point":"a","save_point":"b",{SERVER}}}}}"#),
        ),
        (5, format!(r#"{{"check_model":{{{SERVER},{SERVER}}}}}"#)),
        (
            6,
            format!(r#"{{"seed_state":{{{frame},"length":4,{SERVER}}}}}"#),
        ),
        (
            8,
            format!(r#"{{"install_state":{{{frame},"length":4,{SERVER}}}}}"#),
        ),
        (
            8,
            format!(
                r#"{{"lay_schema":{{{frame},"version":1,"version":2,"origin":"o",{SERVER}}}}}"#
            ),
        ),
    ];
    for (version, line) in rows {
        let mut c = opened(&fx, version);
        c.send(&line);
        let refused = c.value();
        assert_eq!(word(&refused), "ask_malformed", "{line}\n{refused}");
        assert_eq!(
            refused["refused"]["detail"], "the line names a member twice",
            "{line}"
        );
        assert!(c.closed(), "{line}");
    }
    assert!(fx.argv().is_empty(), "nothing is read or run");
}
