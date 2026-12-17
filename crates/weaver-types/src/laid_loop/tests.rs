use super::*;

/// **A loop's name is `[a-z0-9-]{1,64}` and nothing else, `wires` aside**
/// (VB-LOOP at the laying, `weaver-admin-Spec` section 4): `wires` is the
/// retired layout's one wire file, so no loop takes its name, and a route's
/// `loop` reads the same grammar. Perturbation: admit an upper-case letter,
/// `_`, a 65th byte or `wires`, and a case below fails.
#[test]
fn a_loop_name_is_its_grammar_alone() {
    for good in ["default", "a", "triage-2", &"a".repeat(64), "0", "-"] {
        assert!(name_admitted(good), "{good}");
    }
    for bad in [
        "",
        "Triage",
        "tri_age",
        "tri.age",
        "tri age",
        "\u{e9}",
        &"a".repeat(65),
        RESERVED_NAME,
    ] {
        assert!(!name_admitted(bad), "{bad:?}");
        assert!(!crate::config::loop_name_admitted(bad), "a route's {bad:?}");
    }
    assert!(name_admitted("wires-2") && name_admitted("wire"));
    assert_eq!(
        crate::config::LOOPS_LAID,
        LOOPS_LAID,
        "a route's bound is the laid loops'"
    );
}

/// **The loops an enter carries are judged at the enter** (`weaver-types-Spec`
/// section 4): at most eight, in name order with no name twice, each name,
/// cap, digest and file of its shape. Perturbation: drop any one check, and
/// its row is admitted.
#[test]
fn an_enters_loops_are_judged() {
    let one = |name: &str| LaidLoop {
        name: name.into(),
        file: format!("/etc/weaver/a1/loop/{name}.py"),
        sha256: "ab".repeat(32),
        max_decodes: 8,
    };
    assert!(loops_admitted(&[]));
    assert!(loops_admitted(&[one("default"), one("triage")]));
    let eight: Vec<LaidLoop> = (0..8).map(|n| one(&format!("l{n}"))).collect();
    assert!(loops_admitted(&eight));
    let nine: Vec<LaidLoop> = (0..9).map(|n| one(&format!("l{n}"))).collect();
    let mut capped = one("a");
    capped.max_decodes = 0;
    let mut wide = one("a");
    wide.max_decodes = 64;
    let mut upper = one("a");
    upper.sha256 = "AB".repeat(32);
    let mut short = one("a");
    short.sha256 = "ab".repeat(31);
    let mut fileless = one("a");
    fileless.file = String::new();
    for (row, loops) in [
        ("nine", nine),
        ("out of order", vec![one("triage"), one("default")]),
        ("twice", vec![one("default"), one("default")]),
        ("a name out of grammar", vec![one("Triage")]),
        ("the reserved name", vec![one(RESERVED_NAME)]),
        ("a cap of 0", vec![capped]),
        ("a cap of 64", vec![wide]),
        ("an upper-case digest", vec![upper]),
        ("a short digest", vec![short]),
        ("no file", vec![fileless]),
    ] {
        assert!(!loops_admitted(&loops), "{row}");
    }
}

/// **A decode cap is from 1 to 63.** Perturbation: admit 0 or 64.
#[test]
fn a_decode_cap_is_one_to_sixty_three() {
    assert!(decodes_admitted(1));
    assert!(decodes_admitted(u64::from(DECODES_DEFAULT)));
    assert!(decodes_admitted(63));
    assert!(!decodes_admitted(0));
    assert!(!decodes_admitted(64));
    assert!(!decodes_admitted(u64::MAX));
}

/// **`read-loop`'s line is a name or the list, within 128 bytes.**
#[test]
fn read_loops_line_is_a_name_or_the_list() {
    assert_eq!(
        read_loop_line(b"{\"name\":\"triage\"}\n"),
        Ok(LoopRead::Named("triage".into()))
    );
    assert_eq!(
        read_loop_line(b"{\"name\":\"triage\"}"),
        Ok(LoopRead::Named("triage".into()))
    );
    assert_eq!(read_loop_line(b"{\"list\":{}}\n"), Ok(LoopRead::List));
    let longest = format!("{{\"name\":\"{}\"}}\n", "a".repeat(64));
    assert!(read_loop_line(longest.as_bytes()).is_ok());
    for bad in [
        &b""[..],
        b"\n",
        b"{\"name\":\"Triage\"}\n",
        b"{\"name\":\"\"}\n",
        b"{\"name\": \"triage\"}\n",
        b"{\"name\":\"triage\"}\n\n",
        b"{\"list\":{}}\n\n",
        b"{\"list\":{} }\n",
        b"{\"name\":\"triage\",\"list\":{}}\n",
        b"{\"name\":\"tri\\u0061ge\"}\n",
    ] {
        assert!(
            read_loop_line(bad).is_err(),
            "{:?}",
            String::from_utf8_lossy(bad)
        );
    }
    let past = vec![b' '; READ_INPUT_BOUND + 1];
    assert_eq!(read_loop_line(&past), Err("the input passes 128 bytes"));
}

/// **The enter's and the list's loops refuse an unknown member** and spell
/// their members in order.
#[test]
fn a_laid_loop_crosses_in_its_one_shape() {
    let laid = LaidLoop {
        name: "default".into(),
        file: "/etc/weaver/a/loop/default.py".into(),
        sha256: "0".repeat(64),
        max_decodes: 8,
    };
    let spelled = serde_json::to_string(&laid).unwrap();
    assert_eq!(
        spelled,
        format!(
            "{{\"name\":\"default\",\"file\":\"/etc/weaver/a/loop/default.py\",\"sha256\":\"{}\",\"max_decodes\":8}}",
            "0".repeat(64)
        )
    );
    assert_eq!(serde_json::from_str::<LaidLoop>(&spelled).unwrap(), laid);
    let extra = spelled.replace('}', ",\"more\":1}");
    assert!(serde_json::from_str::<LaidLoop>(&extra).is_err());
    let listed = ListedLoop {
        name: "triage".into(),
        sha256: "f".repeat(64),
        bytes: 5120,
        laid: "2026-12-17T12:00:00Z".into(),
        max_decodes: 3,
    };
    let spelled = serde_json::to_string(&listed).unwrap();
    assert!(
        spelled.starts_with("{\"name\":\"triage\",\"sha256\":"),
        "{spelled}"
    );
    assert!(serde_json::from_str::<ListedLoop>(&spelled.replace('}', ",\"x\":0}")).is_err());
}
