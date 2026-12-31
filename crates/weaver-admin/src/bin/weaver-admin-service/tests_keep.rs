//! **The save points an agent keeps** (`weaver-admin-operator-contract`
//! section 8.22): the service's half, against the stand-in for sudo. The root
//! program's half is `src/save_points/kept/tests.rs`.

use super::*;

const SERVER: &str = r#""principal":{"kind":"server"}"#;

fn digest(letter: &str) -> String {
    letter.repeat(64)
}

fn ask(member: &str) -> String {
    format!(r#"{{"keep_save_points":{{{member},{SERVER}}}}}"#)
}

fn mark(word: &str, letter: &str) -> String {
    format!(
        r#""{word}":{{"save_point":"{}","owner":"person"}}"#,
        digest(letter)
    )
}

fn opening(version: u64) -> String {
    format!(r#"{{"weaver_admin":{{"version":{version},"purpose":"control","agent":"a1"}}}}"#)
}

fn opened(fx: &Fixture, version: u64) -> Client {
    let mut client = fx.client();
    client.send(&opening(version));
    assert!(client.line().starts_with(r#"{"open":"#));
    client
}

/// **The transcript's lines of version 14** (section 8.22): what the root
/// program answers is the stand-in's, in the shapes the floor's tests hold.
pub(super) fn transcript(fx: &Fixture, r: &mut Recorder) {
    let case = "keep below version 14";
    let mut old = fx.client();
    r.ask(case, &mut old, &opening(13));
    r.answer(case, &mut old);
    r.ask(case, &mut old, &ask(r#""keep":10"#));
    r.answer(case, &mut old);
    let mut c = fx.client();
    r.ask("control at version 14", &mut c, &opening(14));
    r.answer("control at version 14", &mut c);
    fx.put(
        "granted",
        "show\nload\nunload\nlist-save-points\nkeep-save-points\n",
    );
    r.ask("grants at version 14", &mut c, r#"{"grants":{}}"#);
    r.answer("grants at version 14", &mut c);
    let (a, b) = (digest("a"), digest("b"));
    let marks = format!(r#"[{{"save_point":"{a}","owner":"person"}}]"#);
    for (case, member, answer, code) in [
        (
            "keep: the number",
            r#""keep":10"#.to_string(),
            r#"{"kind":"save_points_kept","keep":10,"marks":[]}"#.to_string(),
            0,
        ),
        (
            "keep: a mark",
            mark("mark", "a"),
            format!(r#"{{"kind":"save_points_kept","keep":10,"marks":{marks}}}"#),
            0,
        ),
        (
            "keep: not here",
            mark("mark", "b"),
            format!(r#"{{"kind":"save_point_not_here","save_point":"{b}"}}"#),
            0,
        ),
        (
            "keep: past the last mark",
            mark("mark", "c"),
            r#"{"kind":"keep_refused","cause":"count"}"#.to_string(),
            1,
        ),
        (
            "keep: a mark lifted",
            mark("unmark", "a"),
            r#"{"kind":"save_points_kept","keep":10,"marks":[]}"#.to_string(),
            0,
        ),
    ] {
        fx.put(
            "run-keep-save-points",
            &format!("cat >/dev/null\nprintf '%s\\n' '{answer}'\nexit {code}\n"),
        );
        r.ask(case, &mut c, &ask(&member));
        r.answer(case, &mut c);
        r.answer(case, &mut c);
    }
    fx.put(
        "run-list-save-points",
        &format!(
            "printf '%s\\n' '{}'\nexit 0\n",
            format_args!(
                r#"{{"kind":"save_points","keep":10,"lines":[{{"name":"20261231T070000Z-{a}.save-point","sha256":"{a}","ordinal":1,"taken":"2026-12-31T07:00:00Z","how":"published","prompt":null,"loadable":true,"marks":["person"]}}]}}"#
            )
        ),
    );
    let case = "save points at version 14";
    r.ask(case, &mut c, &format!(r#"{{"save_points":{{{SERVER}}}}}"#));
    r.answer(case, &mut c);
    r.answer(case, &mut c);
    r.ask("keep malformed", &mut c, &ask(r#""keep":0"#));
    r.answer("keep malformed", &mut c);
}

/// **Each form runs the one fixed line, its member on standard input and the
/// principal left out**, and the root program's object comes back as it is.
///
/// Perturbations: leave the principal in the line, and the first row fails;
/// spell a mark's members in another order, and the second does;
/// run another line, and the argv fails.
#[test]
fn each_form_runs_the_line_with_its_member() {
    for member in [
        r#""keep":3"#.to_string(),
        mark("mark", "a"),
        mark("unmark", "a"),
    ] {
        let fx = fixture("keep-forms");
        fx.put("granted", "keep-save-points\n");
        fx.put(
            "run-keep-save-points",
            "cat > \"$d/stdin\"\nprintf '%s\\n' '{\"kind\":\"save_points_kept\",\"keep\":3,\"marks\":[]}'\nexit 0\n",
        );
        let mut c = opened(&fx, 14);
        c.send(&ask(&member));
        assert!(c.line().starts_with(r#"{"started""#));
        let ran = c.value();
        assert_eq!(ran["ran"]["verb"], "keep-save-points", "{ran}");
        assert_eq!(ran["ran"]["answer"]["kind"], "save_points_kept", "{ran}");
        let said = std::fs::read(fx.dir.join("stdin")).unwrap();
        assert_eq!(said, format!("{{{member}}}\n").as_bytes());
        assert!(weaver_types::kept::read_ask(&said).is_ok(), "{member}");
        assert_eq!(fx.argv().last(), Some(&fx.run_line("keep-save-points")));
    }
}

/// **What is not one of the three in its shape is malformed**, read for no
/// grant and run by nothing; below version 14 the ask is unknown, so an older
/// service reads as one that has it not. Without its grant it is not granted,
/// and the grants name the line last at 14 and not at 13.
///
/// Perturbations: leave the line out of the grants' list, and its row fails;
/// take the first of two members, or run a number past the
/// largest, and a row runs; answer it from version 13, and the last part
/// fails.
#[test]
fn what_is_not_one_of_the_three_is_malformed() {
    let fx = fixture("keep-malformed");
    fx.put("granted", "keep-save-points\n");
    let short = r#""mark":{"save_point":"ab","owner":"person"}"#;
    let owner = mark("mark", "a").replace("person", "pe-1");
    for member in [
        r#""keep":0"#.to_string(),
        r#""keep":1001"#.into(),
        r#""keep":"3""#.into(),
        r#""other":1"#.into(),
        short.into(),
        owner,
        format!(r#""keep":3,{}"#, mark("mark", "a")),
        format!("{},{}", mark("mark", "a"), mark("unmark", "a")),
        r#""keep":3,"keep":4"#.into(),
    ] {
        let mut c = opened(&fx, 14);
        c.send(&ask(&member));
        assert_eq!(word(&c.value()), "ask_malformed", "{member}");
        assert!(c.closed(), "{member}");
    }
    let mut c = opened(&fx, 14);
    c.send(r#"{"keep_save_points":{"keep":3}}"#);
    assert_eq!(word(&c.value()), "ask_malformed");
    let mut c = opened(&fx, 13);
    c.send(&ask(r#""keep":3"#));
    assert_eq!(word(&c.value()), "ask_unknown");
    assert!(fx.argv().is_empty(), "nothing is read or run");
    fx.put("granted", "show\nreplay\nkeep-save-points\n");
    for (version, verbs) in [
        (13, r#"["show","replay"]"#),
        (14, r#"["show","replay","keep-save-points"]"#),
    ] {
        let mut c = opened(&fx, version);
        c.send(r#"{"grants":{}}"#);
        assert_eq!(c.line(), format!(r#"{{"grants":{{"verbs":{verbs}}}}}"#));
    }
    fx.put("granted", "show\n");
    let mut c = opened(&fx, 14);
    c.send(&ask(r#""keep":3"#));
    assert_eq!(word(&c.value()), "not_granted");
}
