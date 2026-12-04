use super::*;

/// **The input names a save point in one exact line**, per
/// `weaver-admin-Spec` section 2: a published name and a 64-hex digest are
/// read, with or without the closing newline, and a name of exactly 255
/// bytes; an empty input, another member, spacing, a second line, a name past
/// 255 bytes, a dot name, a slash, an escape and a control character each
/// refuse `RestoreUnnamed`.
///
/// Perturbations: drop the bound on the name together with the input's,
/// which backs it (each alone still refuses the 256-byte case), and it is
/// read;
/// drop the slash from the bare check and `a/b` is read; accept a second
/// newline and the two-line case is read.
#[test]
fn restores_input_names_a_save_point_in_one_exact_line() {
    let digest = "ab".repeat(32);
    let longest = "n".repeat(255);
    for (input, name) in [
        (
            "{\"save_point\":\"20261006T221404Z-ab12cd.save-point\"}\n".to_string(),
            "20261006T221404Z-ab12cd.save-point",
        ),
        (format!("{{\"save_point\":\"{digest}\"}}"), digest.as_str()),
        (
            format!("{{\"save_point\":\"{longest}\"}}\n"),
            longest.as_str(),
        ),
    ] {
        assert_eq!(read(input.as_bytes()).as_deref(), Ok(name), "{input:?}");
    }
    let past = "n".repeat(256);
    for input in [
        String::new(),
        "\n".to_string(),
        "{\"save_point\":\"\"}\n".to_string(),
        "{\"name\":\"x\"}\n".to_string(),
        "{ \"save_point\": \"x\" }\n".to_string(),
        "{\"save_point\":\"x\"}\n\n".to_string(),
        "{\"save_point\":\"x\"}\n{\"save_point\":\"y\"}\n".to_string(),
        format!("{{\"save_point\":\"{past}\"}}\n"),
        "{\"save_point\":\".\"}\n".to_string(),
        "{\"save_point\":\"..\"}\n".to_string(),
        "{\"save_point\":\"a/b\"}\n".to_string(),
        "{\"save_point\":\"a\\u0041b\"}\n".to_string(),
        "{\"save_point\":\"a\u{7}b\"}\n".to_string(),
        "x".repeat(10_000),
    ] {
        assert_eq!(
            read(input.as_bytes()),
            Err(LifecycleRefusal::RestoreUnnamed),
            "{input:?}"
        );
    }
}

/// **A read that fails or passes its deadline refuses `RestoreUnnamed`**, so
/// a connector that sends nothing is answered, never waited on past the
/// bound the caller's reader holds.
#[test]
fn a_read_that_fails_refuses_unnamed() {
    struct Late;
    impl std::io::Read for Late {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::TimedOut.into())
        }
    }
    assert_eq!(read(Late), Err(LifecycleRefusal::RestoreUnnamed));
}
