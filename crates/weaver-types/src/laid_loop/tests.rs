use super::*;

/// **A loop's name is `[a-z0-9-]{1,64}` and nothing else** (VB-LOOP at the
/// laying, `weaver-admin-Spec` section 4). Perturbation: admit an upper-case
/// letter, `_`, or a 65th byte, and a case below fails.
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
    ] {
        assert!(!name_admitted(bad), "{bad:?}");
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
