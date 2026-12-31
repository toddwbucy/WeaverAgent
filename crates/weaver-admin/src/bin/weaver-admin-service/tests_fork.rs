//! **A `fork` and its end** (`weaver-admin-operator-contract` section 8.23):
//! the service's half, against the stand-in for sudo. The root program's half
//! is `src/fork/tests.rs`, and the feed's is `tests_side.rs`.

use super::replay::{ONE, SERVER, frame_line, members, opened};
use super::side::{opening_v15, side, side_from, side_intake};
use super::*;

const MEMBER: &str = r#"{"change":{"kind":"message"},"state":{"from":"member"},"tools":"off"}"#;
const END: &str = r#"{"end_fork":{"principal":{"kind":"server"}}}"#;
const REAL: &str = "2026-12-31T04:19:02.113Z-a1-0123456789abcdef";
const SIDE_RUN: &str = "2026-12-31T05:02:41.870Z-a1-fedcba9876543210-play-on";

fn ask(go_on: &str) -> String {
    let members = members(&[ONE]).replacen("null", go_on, 1);
    format!(r#"{{"fork":{{{members},{SERVER}}}}}"#)
}

fn connection(fx: &Fixture, version: u64) -> Client {
    let mut client = fx.client();
    client.send(&opening_v15("control", "a1").replace(":15", &format!(":{version}")));
    assert!(client.line().starts_with(r#"{"open":"#));
    client
}

/// A side connection the service has taken in, so a fork is not refused for
/// want of one.
fn heard(fx: &Fixture) -> Client {
    let (feed, _) = side_from(fx, 1);
    eventually("the side connection stands", || {
        fx.service.seen_at(side("a1")).reader
    });
    feed
}

fn answers(fx: &Fixture, verb: &str, answer: &str, code: u8) {
    fx.put(
        &format!("run-{verb}"),
        &format!("cat > \"$d/stdin\"\nprintf '%s\\n' '{answer}'\nexit {code}\n"),
    );
}

/// **The transcript's lines of a fork** (section 8.23's list), met before the
/// side feed's own: what the root program answers is the stand-in's, in the
/// shapes `src/fork/tests.rs` holds.
pub(super) fn transcript(fx: &Fixture, r: &mut Recorder) {
    let case = "fork below version 15";
    let mut old = fx.client();
    let line = opening_v15("control", "a1");
    r.ask(case, &mut old, &line.replace(":15", ":14"));
    r.answer(case, &mut old);
    r.ask(case, &mut old, &ask(MEMBER));
    r.answer(case, &mut old);
    let mut c = fx.client();
    r.ask("control at version 15", &mut c, &line);
    r.answer("control at version 15", &mut c);
    fx.put("granted", "show\nkeep-save-points\nfork\nend-fork\n");
    r.ask("grants at version 15", &mut c, r#"{"grants":{}}"#);
    r.answer("grants at version 15", &mut c);
    r.ask("fork refused: side feed", &mut c, &ask(MEMBER));
    r.answer("fork refused: side feed", &mut c);
    let _feed = heard(fx);
    let source = format!(r#"{{"session":"s-a1","run":"{REAL}","through":1}}"#);
    let forking = format!(
        r#"{{"kind":"forking","run":"{SIDE_RUN}","beside":"{REAL}","source":{source},"turns":1}}"#
    );
    let named = format!(
        r#"{{"change":{{"kind":"message"}},"state":{{"bytes":0,"save_point":"{}","sha256":"{}"}},"tools":"off"}}"#,
        "a".repeat(64),
        sha(b"")
    );
    for (case, go_on, answer, code) in [
        ("fork from the member", MEMBER, forking.as_str(), 0),
        ("fork from a save point", &named, &forking, 0),
        (
            "fork refused: memory",
            MEMBER,
            r#"{"kind":"fork_refused","cause":"memory","needed":3221225472,"free":1073741824}"#,
            1,
        ),
        (
            "fork refused: cut",
            MEMBER,
            r#"{"kind":"fork_refused","cause":"cut"}"#,
            1,
        ),
    ] {
        answers(fx, "fork", answer, code);
        r.ask(case, &mut c, &ask(go_on));
        r.answer(case, &mut c);
        r.ask(case, &mut c, &frame_line(1, ONE));
        c.stream.write_all(ONE).unwrap();
        r.answer(case, &mut c);
        r.answer(case, &mut c);
    }
    let case = "show while a fork stands";
    answers(
        fx,
        "show",
        &format!(
            r#"{{"kind":"state","state":"idle","fork":{{"run":"{SIDE_RUN}","source":{source},"turns":1,"done":1,"outcome":{{"kind":"certified"}}}}}}"#
        ),
        0,
    );
    r.ask(case, &mut c, &verb_ask("show"));
    r.answer(case, &mut c);
    r.answer(case, &mut c);
    for (case, lost) in [("end_fork", 0), ("end_fork with lines lost", 12)] {
        let answer = format!(
            r#"{{"kind":"fork_ended","run":"{SIDE_RUN}","outcome":{{"kind":"certified"}},"lost":{lost}}}"#
        );
        answers(fx, "end-fork", &answer, 0);
        r.ask(case, &mut c, END);
        r.answer(case, &mut c);
        r.answer(case, &mut c);
    }
}

/// **A fork crosses as a replay does, under its own root line**, the state's
/// form handed on for the root program to judge, and its end names nothing.
/// Perturbations: run the `replay` line, or hand on no `go_on`.
#[test]
fn a_fork_and_its_end_run_their_own_lines() {
    let fx = fixture("fork-lines");
    fx.put("granted", "fork\nend-fork\n");
    answers(&fx, "fork", r#"{"kind":"forking"}"#, 0);
    let _feed = heard(&fx);
    let mut c = connection(&fx, 15);
    c.send(&ask(MEMBER));
    assert!(c.line().starts_with(r#"{"started""#));
    c.send(&frame_line(1, ONE));
    c.stream.write_all(ONE).unwrap();
    assert_eq!(c.line(), r#"{"fed":{"n":1}}"#);
    let ran = c.value();
    assert_eq!(ran["ran"]["verb"], "fork", "{ran}");
    let given = std::fs::read(fx.dir.join("stdin")).unwrap();
    let given = String::from_utf8_lossy(&given);
    assert!(given.contains(&format!(r#""go_on":{MEMBER},"#)), "{given}");
    assert!(!given.contains("principal"), "{given}");
    answers(&fx, "end-fork", r#"{"kind":"fork_ended"}"#, 0);
    c.send(END);
    assert!(c.line().starts_with(r#"{"started""#));
    assert_eq!(c.value()["ran"]["verb"], "end-fork");
    assert_eq!(
        fx.argv(),
        ["fork", "end-fork"]
            .map(|v| [fx.read_line(v), fx.run_line(v)])
            .concat()
    );
}

/// **No fork begins where nobody hears it, or over lines not yet taken**, and
/// each is refused with no root line run and no run held. Its end asks for
/// neither. Perturbations: leave either look out of `admits_a_fork`, and its
/// row starts a run.
#[test]
fn a_fork_needs_its_feed_heard_and_clear() {
    let fx = fixture("fork-feed");
    fx.put("granted", "fork\nend-fork\n");
    answers(&fx, "fork", r#"{"kind":"forking"}"#, 0);
    let mut c = connection(&fx, 15);
    c.send(&ask(MEMBER));
    assert_eq!(word(&c.value()), "side_feed_closed");
    assert_eq!(fx.argv(), [fx.read_line("fork")]);
    fx.put("run-end-fork", "printf '{}\\n'\n");
    c.send(END);
    assert!(c.line().starts_with(r#"{"started""#), "the end needs none");
    c.line();

    let _own = fx.intake();
    let (beside, _) = side_intake(&fx);
    let mut feed = heard(&fx);
    let mut refused = |what: &str| {
        c.send(&ask(MEMBER));
        let value = c.value();
        assert_eq!(word(&value), "busy", "{what}: {value}");
        assert!(value["refused"].get("run").is_none(), "{what}: {value}");
    };
    refused("the side run stands");
    drop(beside);
    eventually("the side run ends", || {
        let seen = fx.service.seen_at(side("a1"));
        !seen.intake && seen.next == 4
    });
    refused("its lines are held");
    for _ in 0..3 {
        feed.fed();
    }
    refused("they are sent and not taken");
    feed.send(r#"{"taken":{"n":3}}"#);
    eventually("its lines are taken", || {
        fx.service.seen_at(side("a1")).held_bytes == 0
    });
    c.send(&ask(MEMBER));
    assert!(c.line().starts_with(r#"{"started""#), "the feed is clear");
}

/// **Both asks are version 15's**, judged whole before a grant is read, and
/// the grants name their lines last. Perturbations: take a `go_on` of `null`,
/// or a member beside the principal, and its row waits for a grant.
#[test]
fn the_forks_asks_are_judged_at_version_15() {
    let fx = fixture("fork-judged");
    fx.put("granted", "keep-save-points\nfork\nend-fork\n");
    let mut c = opened(&fx, 14);
    for line in [ask(MEMBER), END.to_string()] {
        c.send(&line);
        assert_eq!(word(&c.value()), "ask_unknown", "{line}");
    }
    c.send(r#"{"grants":{}}"#);
    assert_eq!(c.line(), r#"{"grants":{"verbs":["keep-save-points"]}}"#);
    let mut c = connection(&fx, 15);
    c.send(r#"{"grants":{}}"#);
    assert_eq!(
        c.line(),
        r#"{"grants":{"verbs":["keep-save-points","fork","end-fork"]}}"#
    );
    let argv = fx.argv();
    for line in [
        ask("null"),
        ask(r#""member""#),
        ask(MEMBER).replacen(r#""frames""#, r#""form":"fork","frames""#, 1),
        ask(MEMBER).replacen(SERVER, r#""principal":{}"#, 1),
        r#"{"end_fork":{}}"#.into(),
        END.replacen("{\"principal\"", "{\"run\":\"r\",\"principal\"", 1),
    ] {
        let mut c = connection(&fx, 15);
        c.send(&line);
        assert_eq!(word(&c.value()), "ask_malformed", "{line}");
        assert!(c.closed(), "{line}");
    }
    assert_eq!(fx.argv(), argv, "nothing is read or run");
    fx.put("granted", "show\n");
    for line in [ask(MEMBER), END.to_string()] {
        let mut c = connection(&fx, 15);
        c.send(&line);
        assert_eq!(word(&c.value()), "not_granted", "{line}");
    }
}
