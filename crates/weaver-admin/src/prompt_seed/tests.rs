use weaver_types::{AgentName, LifecycleRefusal, PromptInput};

use super::{
    InstallWord, StateEntries, answer_of, identity_fits, judge_table_entries, rendered_message,
    seed, seeding_inventory, table_rows,
};
use crate::tests::log_config;

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// A state-form frame of `bytes` under the digest `digest`.
fn state_framed(bytes: &[u8], digest: &str) -> Vec<u8> {
    let mut input = format!(
        "{{\"length\":{},\"sha256\":\"{digest}\",\"form\":\"state\"}}\n",
        bytes.len()
    )
    .into_bytes();
    input.extend_from_slice(bytes);
    input
}

/// A frame of `bytes` under the digest `digest`.
fn framed(bytes: &[u8], digest: &str) -> Vec<u8> {
    let mut input =
        format!("{{\"length\":{},\"sha256\":\"{digest}\"}}\n", bytes.len()).into_bytes();
    input.extend_from_slice(bytes);
    input
}

/// **`install-state`'s input is judged before any lock**, per `weaver-admin-Spec`
/// section 4, step 1: a line out of its form, a count past 32768, bytes short
/// of the count, a digest that disagrees, bytes that are not UTF-8 and bytes
/// holding a NUL each refuse `PromptRefused` naming the cause; so do a
/// control character other than tab, line feed and carriage return
/// (`encoding`) and an escaped form one byte past 32768 (`frame`, #743); and
/// no lock is taken and nothing laid: the run directory holds no lock file
/// and the territory no `prompts/`. A prompt at the escaped bound, and one
/// holding tab, line feed and carriage return, pass step 1.
///
/// Perturbations: map `Digest` to `Frame`, and the digest case reads `frame`;
/// take the invocation lock before the frame, and a lock file stands; drop
/// the control check or the escaped bound, and its rows go on to step 2.
#[test]
fn seeds_input_is_judged_before_any_lock() {
    let (config, _base) = log_config("seed-input");
    let agent = AgentName("alpha".into());
    let before: Vec<_> = std::fs::read_dir(config.run_directory())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.file_name())
                .collect()
        })
        .unwrap_or_default();
    let refused = |input: Vec<u8>, cause: PromptInput, what: &str| {
        let mut laid = None;
        assert_eq!(
            seed(
                &config,
                &agent,
                InstallWord::InstallState,
                &input[..],
                &mut laid,
                &mut None
            ),
            Err(LifecycleRefusal::PromptRefused { cause }),
            "{what}"
        );
        assert_eq!(laid, None, "{what} lays nothing");
    };
    let text = b"You are Ada.";
    refused(
        b"not a frame\n".to_vec(),
        PromptInput::Frame,
        "a line out of form",
    );
    refused(Vec::new(), PromptInput::Frame, "no input");
    // The bound is the Spec's number, written out.
    let past = vec![b'a'; 32_769];
    refused(
        framed(&past, &sha(&past)),
        PromptInput::Frame,
        "a count past 32768",
    );
    // The escaped form one byte past 32768: 16384 quotes and one letter.
    let mut escaped = vec![b'"'; 16_384];
    escaped.push(b'a');
    refused(
        framed(&escaped, &sha(&escaped)),
        PromptInput::Frame,
        "an escaped form one byte past 32768",
    );
    for control in ["\u{1}", "\u{1f}", "\u{7f}", "\u{85}"] {
        let bytes = format!("a{control}b").into_bytes();
        refused(
            framed(&bytes, &sha(&bytes)),
            PromptInput::Encoding,
            &format!("the control character {control:?}"),
        );
    }
    // At the bound, and with the three admitted controls, step 1 passes:
    // what refuses next is the agent's judgment, never the frame.
    for passing in [vec![b'"'; 16_384], b"a\tb\nc\rd".to_vec()] {
        let mut laid = None;
        let answered = seed(
            &config,
            &agent,
            InstallWord::InstallState,
            &framed(&passing, &sha(&passing))[..],
            &mut laid,
            &mut None,
        );
        assert!(
            !matches!(answered, Err(LifecycleRefusal::PromptRefused { .. })),
            "{answered:?}"
        );
    }
    let mut short = framed(text, &sha(text));
    short.pop();
    refused(short, PromptInput::Frame, "bytes short of the count");
    refused(
        framed(text, &sha(b"other")),
        PromptInput::Digest,
        "a digest that disagrees",
    );
    let latin = b"caf\xe9";
    refused(
        framed(latin, &sha(latin)),
        PromptInput::Encoding,
        "bytes that are not UTF-8",
    );
    let nul = b"a\0b";
    refused(framed(nul, &sha(nul)), PromptInput::Encoding, "a NUL");
    let after: Vec<_> = std::fs::read_dir(config.run_directory())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.file_name())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(before, after, "no lock file is made");
    assert!(
        !config.territory.join("prompts").exists(),
        "no prompts/ is made"
    );
}

/// **The identity cost is the harness's, to the octet**, per
/// `weaver-admin-Spec` section 4, step 2 and `weaver-coordinator-state-contract`
/// section 3: the message renders in the harness's shape (whose own test pins
/// the same literal), and a prompt whose answer reaches the one-megabyte
/// bound exactly fits while one octet more does not. The numbers are the
/// contract's, written out.
///
/// Perturbations: drop the frame's 64 octets or the envelope's 128, and the
/// prompt one octet past the bound fits.
#[test]
fn the_identity_cost_is_the_harnesss_to_the_octet() {
    assert_eq!(
        rendered_message("x\"y"),
        r#"{"role":"system","content":[{"type":"text","text":"x\"y"}]}"#.len()
    );
    let session = "s-1";
    let run = "2026-12-04T18:36:01.123Z-alpha-0123456789abcdef";
    let fixed = rendered_message("") + session.len() + run.len() + 128 + 64;
    let room = 1024 * 1024 - fixed;
    assert!(
        identity_fits(&"a".repeat(room), session, run),
        "at the bound"
    );
    assert!(
        !identity_fits(&"a".repeat(room + 1), session, run),
        "one octet past"
    );
    // Escapes count as the member renders them.
    assert!(!identity_fits(&"\u{1}".repeat(262_144), session, run));
    // Within the escaped bound the identity bound cannot be reached (#743).
    assert!(identity_fits(
        &"\"".repeat(weaver_types::PROMPT_ESCAPED_BOUND / 2),
        session,
        run
    ));
}

/// **A `Seeding` run's inventory**, per `weaver-admin-Spec` section 4, step
/// 2: the binding becomes `Seeding` with the prompt's text and the enter
/// carries no loop, no shell and no lineage. The member every agent stands
/// is the inventory's by type since `none` retired.
///
/// Perturbation: leave the lineage in place, and the last assertion fails.
#[test]
fn a_seeding_runs_inventory_carries_the_prompt_and_nothing_else() {
    let declaration = weaver_types::parse(concat!(
        "session = \"s-1\"\n",
        "tool-set = []\n",
        "binding-kind = \"diagnostic\"\n",
        "\n",
        "[spu-instruction.decoder]\n",
        "residual-readout-election = false\n",
        "tunable-values = {}\n",
        "\n",
        "[spu-instruction.decoder.model-binding]\n",
        "artifact = \"qwen3-4b-instruct\"\n",
        "devices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
    ))
    .expect("the declaration parses");
    let mut inventory = crate::inventory::Inventory {
        config: declaration,
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Diagnostic,
        lineage: Some(weaver_types::Lineage {
            save_point: "ab.save-point".into(),
            run: weaver_types::RunId("r-0".into()),
            sequence: 1,
            turn: 0,
            named_at_restore: false,
            built_from: None,
        }),
        land_changes: false,
        member_account: crate::inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: vec![weaver_types::laid_loop::LaidLoop {
            name: "default".into(),
            file: "loop.py".into(),
            sha256: "a".repeat(64),
            max_decodes: 8,
        }],
        wires: Some(weaver_types::WiresElection {
            file: "loop.py".into(),
            sha256: "a".repeat(64),
        }),
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    seeding_inventory(&mut inventory, Some("You are Ada."), None);
    assert_eq!(
        inventory.binding,
        weaver_types::EnterBinding::Seeding {
            prompt: Some("You are Ada.".into()),
            entries: None,
        }
    );
    assert_eq!(inventory.wires, None);
    assert!(inventory.loops.is_empty(), "a Seeding run carries no loop");
    assert!(inventory.shell.is_none());
    assert_eq!(inventory.lineage, None);
}

/// **`PromptSeeded` names a save point the manifest holds with this
/// prompt**, per `weaver-admin-Spec` section 4, steps 6 and 7: a `Left` with
/// no save point refuses `SavePointNotTaken` naming `published`; a report
/// whose prompt is another refuses `Malformed`; a report the manifest does
/// not hold, or holds with another prompt, refuses `published`; and one it
/// holds with this prompt answers `PromptSeeded` with the frame's sha256 and
/// bytes and its published name, which is not the member's.
///
/// Perturbations: answer without reading the manifest, and the third case
/// answers `PromptSeeded`; drop the report's prompt check, and the second
/// case reads the manifest instead.
#[test]
fn prompt_seeded_names_a_save_point_the_manifest_holds() {
    use std::os::unix::fs::PermissionsExt;
    let (mut config, _base) = log_config("seed-answer");
    let points = config.territory.join("save-points");
    std::fs::create_dir_all(&points).unwrap();
    config.save_points = Some(crate::save_points::open_directory(&points).unwrap());
    let owner = crate::save_points::Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };
    let text = b"You are Ada.";
    let frame = crate::loop_folder::Frame {
        sha256: sha(text),
        bytes: text.to_vec(),
    };
    let report = |prompt: weaver_types::HeldPrompt| weaver_types::SavePointReport {
        idle_since: None,
        save_point: "ab".into(),
        name: "ab.save-point".into(),
        run: weaver_types::RunId("r".into()),
        sequence: 1,
        turn: 0,
        event_run: weaver_types::RunId("r".into()),
        position: 4,
        prompt,
        entries: None,
        files: None,
    };
    let manifest = |prompt: serde_json::Value| {
        let line = serde_json::json!({
            "ordinal": 1,
            "digest": "ab",
            "name": "20261228T212949Z-ab.save-point",
            "stamp": {"run": "r", "sequence": 1, "turn": 0, "schema": ""},
            "taken": {"wall_ns": "0"},
            "arrived": "leave",
            "prompt": prompt,
        });
        let path = points.join("save-points.manifest");
        std::fs::write(&path, format!("{line}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    };
    let published = LifecycleRefusal::SavePointNotTaken {
        missed: weaver_types::SavePointLeg::Published,
    };
    let held = weaver_types::HeldPrompt::One(frame.sha256.clone());
    assert_eq!(
        answer_of(
            &config,
            InstallWord::InstallState,
            owner,
            &frame,
            None,
            None
        ),
        Err(published.clone())
    );
    assert_eq!(
        answer_of(
            &config,
            InstallWord::InstallState,
            owner,
            &frame,
            None,
            Some(report(weaver_types::HeldPrompt::One(sha(b"other"))))
        ),
        Err(LifecycleRefusal::Malformed)
    );
    manifest(serde_json::json!(sha(b"other")));
    assert_eq!(
        answer_of(
            &config,
            InstallWord::InstallState,
            owner,
            &frame,
            None,
            Some(report(held.clone()))
        ),
        Err(published.clone()),
        "the manifest holds the name with another prompt"
    );
    manifest(serde_json::json!(frame.sha256));
    assert_eq!(
        answer_of(
            &config,
            InstallWord::InstallState,
            owner,
            &frame,
            None,
            Some(report(held))
        ),
        Ok(weaver_types::LifecycleAnswer::PromptSeeded {
            sha256: frame.sha256.clone(),
            bytes: text.len() as u64,
            save_point: "20261228T212949Z-ab.save-point".into(),
        })
    );
}

/// **A state form's input is judged before any lock**, per
/// `weaver-admin-Spec` section 4, step 1: the line at its own bound of
/// 262144, past which it refuses `frame` though the prompt form's 32768 does
/// not bind it; the object's shape (`frame`); the prompt judged as the prompt
/// form's text is, before any entry, so a control character in the prompt
/// beside a bad entry reads `encoding`; then each entry (`entries`). Nothing
/// is laid and no lock is taken, and a form that judges goes on to step 2.
///
/// Perturbations: judge the entries before the prompt, and the control row
/// reads `entries`; bound the state form at the prompt's 32768, and the
/// 40000-byte form refuses `frame`; map an entry's member named twice to
/// `frame`, and its row reads `frame`.
#[test]
fn a_state_forms_input_is_judged_before_any_lock() {
    let (config, _base) = log_config("seed-state-input");
    let agent = AgentName("alpha".into());
    let refused = |bytes: &[u8], cause: PromptInput, what: &str| {
        let mut laid = None;
        let mut entries_laid = None;
        assert_eq!(
            seed(
                &config,
                &agent,
                InstallWord::InstallState,
                &state_framed(bytes, &sha(bytes))[..],
                &mut laid,
                &mut entries_laid
            ),
            Err(LifecycleRefusal::PromptRefused { cause }),
            "{what}"
        );
        assert_eq!(laid, None, "{what} lays nothing");
        assert_eq!(entries_laid, None, "{what} names no entries");
    };
    let passes = |bytes: &[u8], what: &str| {
        let answered = seed(
            &config,
            &agent,
            InstallWord::InstallState,
            &state_framed(bytes, &sha(bytes))[..],
            &mut None,
            &mut None,
        );
        assert!(
            !matches!(answered, Err(LifecycleRefusal::PromptRefused { .. })),
            "{what}: {answered:?}"
        );
    };
    // The line: its bound is the Spec's number, written out, and its form
    // exactly.
    let past = vec![b' '; 262_145];
    refused(&past, PromptInput::Frame, "a count past 262144");
    let mut other_form = format!(
        "{{\"length\":2,\"sha256\":\"{}\",\"form\":\"prompt\"}}\n",
        sha(b"{}")
    )
    .into_bytes();
    other_form.extend_from_slice(b"{}");
    assert_eq!(
        seed(
            &config,
            &agent,
            InstallWord::InstallState,
            &other_form[..],
            &mut None,
            &mut None
        ),
        Err(LifecycleRefusal::PromptRefused {
            cause: PromptInput::Frame
        }),
        "a form of another name"
    );
    // The object's shape.
    for (bytes, what) in [
        (&br#"[]"#[..], "an array"),
        (br#"{"entries":[],"prompt":"p"}"#, "members out of order"),
        (br#"{"prompt":"p","entries":[],"x":1}"#, "a third member"),
        (br#"{"prompt":"","entries":[]}"#, "an empty prompt"),
        (br#"{"prompt":"p","entries":{}}"#, "entries not an array"),
    ] {
        refused(bytes, PromptInput::Frame, what);
    }
    // The prompt, before any entry.
    refused(
        br#"{"prompt":"a\u0001b","entries":[{"key":"k","value":null}]}"#,
        PromptInput::Encoding,
        "a control character in the prompt beside a bad entry",
    );
    let escaped = format!(r#"{{"prompt":"{}a","entries":[]}}"#, "\\\"".repeat(16_384));
    refused(
        escaped.as_bytes(),
        PromptInput::Frame,
        "a prompt one byte past its escaped bound",
    );
    // Each entry.
    for (bytes, what) in [
        (
            br#"{"prompt":"p","entries":[{"key":"k","value":null}]}"#.to_vec(),
            "a null value",
        ),
        (
            br#"{"prompt":"p","entries":[{"key":"k","value":{"a":1,"a":2}}]}"#.to_vec(),
            "a member named twice inside a value",
        ),
        (
            br#"{"prompt":"p","entries":[{"key":"k","value":1},{"key":"k","value":2}]}"#.to_vec(),
            "a key named twice",
        ),
        (
            br#"{"prompt":"p","entries":[{"key":"","value":1}]}"#.to_vec(),
            "an empty key",
        ),
        (
            br#"{"prompt":"p","entries":[{"value":1,"key":"k"}]}"#.to_vec(),
            "value before key",
        ),
        (
            br#"{"prompt":"p","entries":[{"key":"k","value":1.5}]}"#.to_vec(),
            "a fraction",
        ),
        (
            format!(
                r#"{{"prompt":"p","entries":[{}]}}"#,
                (0..33)
                    .map(|i| format!(r#"{{"key":"k{i}","value":{i}}}"#))
                    .collect::<Vec<_>>()
                    .join(",")
            )
            .into_bytes(),
            "33 entries",
        ),
    ] {
        refused(&bytes, PromptInput::Entries, what);
    }
    // Forms that judge go on to the agent's judgment: no entries, 32, and a
    // form past the prompt form's 32768 bytes.
    passes(br#"{"prompt":"You are Ada.","entries":[]}"#, "no entries");
    let thirty_two = format!(
        r#"{{"prompt":"p","entries":[{}]}}"#,
        (0..32)
            .map(|i| format!(r#"{{"key":"k{i}","value":{i}}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    passes(thirty_two.as_bytes(), "32 entries");
    let wide = format!(
        r#"{{"prompt":"p","entries":[{{"key":"k","value":"{}"}}]}}"#,
        "x".repeat(40_000)
    );
    assert!(wide.len() > 32_768);
    passes(wide.as_bytes(), "a form past 32768 bytes");
    let lock_files: Vec<_> = std::fs::read_dir(config.run_directory())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.file_name())
                .collect()
        })
        .unwrap_or_default();
    assert!(lock_files.is_empty(), "no lock file: {lock_files:?}");
    assert!(
        !config.territory.join("prompts").exists(),
        "no prompts/ is made"
    );
}

/// **`StateSeeded` names a save point holding this seed's prompt and
/// entries**, per `weaver-admin-Spec` section 4, steps 6 and 7: a report
/// whose entries are not the frame's is no seed (`Malformed`), as one whose
/// prompt is not, a prompt-form seed's report naming entries included; a
/// manifest line naming other entries is no publication; and the answer names
/// each entry's key and its spelling's sha256 and byte count in write order.
///
/// Perturbations: drop the report's entries check, and the second case reads
/// the manifest; drop the line's, and the fourth answers.
#[test]
fn state_seeded_names_a_save_point_holding_the_entries() {
    use std::os::unix::fs::PermissionsExt;
    let (mut config, _base) = log_config("seed-state-answer");
    let points = config.territory.join("save-points");
    std::fs::create_dir_all(&points).unwrap();
    config.save_points = Some(crate::save_points::open_directory(&points).unwrap());
    let owner = crate::save_points::Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };
    let text = b"You are Ada.";
    let frame = crate::loop_folder::Frame {
        sha256: sha(text),
        bytes: text.to_vec(),
    };
    let (_, judged) = weaver_types::write_grammar::read_state_form(
        br#"{"prompt":"p","entries":[{"key":"verbs","value":["add","check"]},{"key":"rules","value":"Answer briefly."}]}"#,
    )
    .unwrap();
    let state = super::StateEntries::of(judged.unwrap());
    assert_eq!(
        state.canonical,
        r#"[{"key":"verbs","value":["add","check"]},{"key":"rules","value":"Answer briefly."}]"#
    );
    assert_eq!(state.named.sha256, sha(state.canonical.as_bytes()));
    assert_eq!(state.named.count, 2);
    let report = |entries: Option<weaver_types::SeedEntries>| weaver_types::SavePointReport {
        idle_since: None,
        save_point: "ab".into(),
        name: "ab.save-point".into(),
        run: weaver_types::RunId("r".into()),
        sequence: 1,
        turn: 0,
        event_run: weaver_types::RunId("r".into()),
        position: 4,
        prompt: weaver_types::HeldPrompt::One(frame.sha256.clone()),
        entries,
        files: None,
    };
    let manifest = |entries: Option<serde_json::Value>| {
        let mut line = serde_json::json!({
            "ordinal": 1,
            "digest": "ab",
            "name": "20261228T212949Z-ab.save-point",
            "stamp": {"run": "r", "sequence": 1, "turn": 0, "schema": ""},
            "taken": {"wall_ns": "0"},
            "arrived": "leave",
            "prompt": frame.sha256,
        });
        if let Some(entries) = entries {
            line["entries"] = entries;
        }
        let path = points.join("save-points.manifest");
        std::fs::write(&path, format!("{line}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    };
    let other = weaver_types::SeedEntries {
        sha256: sha(b"other"),
        count: 2,
    };
    for (entries, reported, what) in [
        (
            Some(&state),
            None,
            "a state seed's report naming no entries",
        ),
        (
            Some(&state),
            Some(other.clone()),
            "a report naming other entries",
        ),
        (
            None,
            Some(state.named.clone()),
            "a prompt seed's report naming entries",
        ),
    ] {
        assert_eq!(
            answer_of(
                &config,
                InstallWord::InstallState,
                owner,
                &frame,
                entries,
                Some(report(reported))
            ),
            Err(LifecycleRefusal::Malformed),
            "{what}"
        );
    }
    manifest(Some(
        serde_json::json!({"count": 2, "sha256": other.sha256}),
    ));
    assert_eq!(
        answer_of(
            &config,
            InstallWord::InstallState,
            owner,
            &frame,
            Some(&state),
            Some(report(Some(state.named.clone())))
        ),
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Published,
        }),
        "the manifest names the save point with other entries"
    );
    manifest(Some(
        serde_json::json!({"count": 2, "sha256": state.named.sha256}),
    ));
    assert_eq!(
        answer_of(
            &config,
            InstallWord::InstallState,
            owner,
            &frame,
            Some(&state),
            Some(report(Some(state.named.clone())))
        ),
        Ok(weaver_types::LifecycleAnswer::StateSeeded {
            sha256: frame.sha256.clone(),
            bytes: text.len() as u64,
            save_point: "20261228T212949Z-ab.save-point".into(),
            entries: vec![
                weaver_types::SeededEntry {
                    key: "verbs".into(),
                    sha256: sha(br#"["add","check"]"#),
                    bytes: 15,
                },
                weaver_types::SeededEntry {
                    key: "rules".into(),
                    sha256: sha(br#""Answer briefly.""#),
                    bytes: 17,
                },
            ],
        })
    );
}

/// **The entries' memfd holds exactly their canonical form under all four
/// seals** (`weaver-admin-Spec` section 4, step 5): close-on-exec, its bytes
/// the form, and `F_SEAL_WRITE`, `F_SEAL_GROW`, `F_SEAL_SHRINK` and
/// `F_SEAL_SEAL` standing, so a write and a further seal both fail. An empty
/// form (no entries spells `[]`) is sealed the same way. Perturbation: leave
/// `F_SEAL_SEAL` out, and the seals read short.
#[test]
fn the_entries_memfd_holds_the_form_under_every_seal() {
    use nix::fcntl::{FcntlArg, FdFlag, SealFlag, fcntl};
    use std::os::fd::AsRawFd;
    for form in [r#"[{"key":"k","value":1}]"#, "[]"] {
        let memfd = crate::sealed_entries(form).expect("the memfd");
        let seals = SealFlag::from_bits_truncate(fcntl(&memfd, FcntlArg::F_GET_SEALS).unwrap());
        assert_eq!(
            seals,
            SealFlag::F_SEAL_WRITE
                | SealFlag::F_SEAL_GROW
                | SealFlag::F_SEAL_SHRINK
                | SealFlag::F_SEAL_SEAL,
            "{form}"
        );
        let flags = FdFlag::from_bits_truncate(fcntl(&memfd, FcntlArg::F_GETFD).unwrap());
        assert!(flags.contains(FdFlag::FD_CLOEXEC), "{form}");
        let mut held = vec![0_u8; form.len() + 1];
        let read = nix::sys::uio::pread(&memfd, &mut held, 0).unwrap();
        assert_eq!(&held[..read], form.as_bytes());
        assert!(nix::unistd::write(&memfd, b"x").is_err(), "a write fails");
        assert!(
            fcntl(&memfd, FcntlArg::F_ADD_SEALS(SealFlag::F_SEAL_FUTURE_WRITE)).is_err(),
            "a further seal fails"
        );
        let _ = memfd.as_raw_fd();
    }
}

/// Template 1's `entries` table, the floor's fixture.
fn template_entries() -> weaver_types::DeclaredTable {
    let file = weaver_types::parse_schema(include_bytes!(
        "../../../weaver-types/tests/fixtures/schema-template-1.toml"
    ))
    .expect("template 1 parses");
    file.table[0].clone()
}

/// A table of every column type, the key `id` an integer and `note` alone
/// not required.
fn typed_table() -> weaver_types::DeclaredTable {
    let file = weaver_types::parse_schema(
        concat!(
            "[[table]]\nname = \"t\"\nkey = \"id\"\n",
            "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
            "[[table.column]]\nname = \"on\"\ntype = \"boolean\"\nrequired = true\n",
            "[[table.column]]\nname = \"body\"\ntype = \"json\"\nrequired = true\n",
            "[[table.column]]\nname = \"note\"\ntype = \"text\"\nrequired = false\n",
        )
        .as_bytes(),
    )
    .expect("the typed table parses");
    file.table[0].clone()
}

/// **A declared table's rows** (Spec section 4, step 2): an array of
/// objects, the table's columns alone, every required column and the key
/// present and not `null`, each value of its column's type, an integer
/// within the engine's range, a column not required absent or `null`, and
/// no key twice. Each row below refuses alone, and the passing rows pass.
/// Perturbation: drop any one rule, and its row passes.
#[test]
fn a_tables_rows_are_judged_by_its_columns() {
    let table = typed_table();
    for passes in [
        "[]",
        r#"[{"id":1,"on":true,"body":{"a":[1]},"note":"n"}]"#,
        r#"[{"id":1,"on":false,"body":false}]"#,
        r#"[{"id":1,"on":true,"body":0,"note":null},{"id":2,"on":true,"body":"x"}]"#,
        r#"[{"id":-9223372036854775808,"on":true,"body":1},{"id":9223372036854775807,"on":true,"body":1}]"#,
    ] {
        assert!(table_rows(&table, passes).is_ok(), "{passes}");
    }
    for refused in [
        r#"{"id":1}"#,
        r#""rows""#,
        r#"[1]"#,
        r#"[{"id":1,"on":true,"body":1,"extra":1}]"#,
        r#"[{"on":true,"body":1}]"#,
        r#"[{"id":null,"on":true,"body":1}]"#,
        r#"[{"id":1,"body":1}]"#,
        r#"[{"id":1,"on":null,"body":1}]"#,
        r#"[{"id":"1","on":true,"body":1}]"#,
        r#"[{"id":9223372036854775808,"on":true,"body":1}]"#,
        r#"[{"id":1,"on":1,"body":1}]"#,
        r#"[{"id":1,"on":true,"body":1,"note":2}]"#,
        r#"[{"id":1,"on":true,"body":1},{"id":1,"on":false,"body":2}]"#,
    ] {
        assert!(
            table_rows(&table, refused).is_err(),
            "{refused} must refuse"
        );
    }
    // A required json column holding `null` holds no value, and one absent
    // the same.
    assert!(table_rows(&table, r#"[{"id":1,"on":true,"body":null}]"#).is_err());
    assert!(table_rows(&table, r#"[{"id":1,"on":true}]"#).is_err());
    // Template 1's `entries`, by its own columns: a text key and a json
    // value, both required.
    let entries = template_entries();
    assert_eq!(
        table_rows(
            &entries,
            r#"[{"key":"a","value":{"b":1}},{"key":"c","value":[1]}]"#
        ),
        Ok(vec![serde_json::json!("a"), serde_json::json!("c")])
    );
    assert!(table_rows(&entries, r#"[{"key":"a"}]"#).is_err());
    assert!(table_rows(&entries, r#"[{"key":"a","value":1},{"key":"a","value":2}]"#).is_err());
}

/// An inventory of a diagnostic declaration that judges no schema until a
/// test lays one.
/// A principal no fixture's route names: the checks of the nine tables judge
/// routes against it.
fn principal() -> super::AgentPrincipal {
    super::AgentPrincipal {
        uid: 4_000_000_000,
        gids: vec![4_000_000_001],
    }
}

pub(crate) fn schema_inventory() -> crate::inventory::Inventory {
    crate::inventory::Inventory {
        config: weaver_types::parse(concat!(
            "session = \"s-1\"\n",
            "[spu-instruction.decoder]\nresidual-readout-election = false\ntunable-values = {}\n",
            "[spu-instruction.decoder.model-binding]\nartifact = \"a\"\ndevices = [0]\n",
            "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
            "file-type = \"bf16\"\n",
            "[gate-instruction.access-rule]\nallowed-uids = [0]\nallowed-gids = []\ndenied-uids = []\n",
        ))
        .expect("the declaration parses"),
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Diagnostic,
        lineage: None,
        land_changes: false,
        member_account: crate::inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    }
}

/// **The key alone decides which entries are rows** (Spec section 4, step
/// 2): an entry whose key names a table of the laid schema is judged as that
/// table's rows and refuses `PromptRefused` naming `entries` where it is not
/// them, an entry naming no table passes, and an inventory with no schema
/// judges nothing. Perturbation: skip the judgment, and the string under
/// `entries` passes.
#[test]
fn an_entry_naming_a_declared_table_is_judged_as_its_rows() {
    let mut inventory = schema_inventory();
    let entries = |key: &str, spelling: &str| {
        StateEntries::of(vec![weaver_types::write_grammar::SeedEntry {
            key: key.into(),
            spelling: spelling.into(),
        }])
    };
    let refused = Some(LifecycleRefusal::PromptRefused {
        cause: PromptInput::Entries,
    });
    let word = InstallWord::InstallState;
    let string = entries("entries", r#""a note""#);
    assert_eq!(
        judge_table_entries(&inventory, Some(&string), word, || Ok(principal())),
        Ok(()),
        "no schema judges nothing"
    );
    inventory.schema = Some(
        weaver_types::parse_schema(include_bytes!(
            "../../../weaver-types/tests/fixtures/schema-template-1.toml"
        ))
        .expect("template 1 parses"),
    );
    assert_eq!(
        judge_table_entries(&inventory, Some(&string), word, || Ok(principal())).err(),
        refused,
        "a string under a declared table's name"
    );
    assert_eq!(
        judge_table_entries(&inventory, Some(&entries("entries", "[]")), word, || Ok(
            principal()
        )),
        Ok(()),
        "the table with no row"
    );
    assert_eq!(
        judge_table_entries(
            &inventory,
            Some(&entries("notes", r#""a note""#)),
            word,
            || Ok(principal())
        ),
        Ok(()),
        "a key naming no table lands as before"
    );
    assert_eq!(
        judge_table_entries(&inventory, None, word, || Ok(principal())),
        Ok(())
    );
}

/// **No install fills a rule's table** (`state-management-spec-16` TF-ROW,
/// `weaver-admin-operator-contract` section 8.16): an entry whose key names
/// one refuses `PromptRefused` naming `entries`, holding rows, no row or
/// rows in the rule's own shape, and so does a part of one, a table beside it
/// no rule names landing as before. Perturbation: drop the rule's arm, and
/// the empty table passes.
#[test]
fn an_entry_for_a_rules_table_or_its_part_is_refused() {
    let mut inventory = schema_inventory();
    inventory.schema = Some(
        weaver_types::parse_schema(include_bytes!(
            "../../../weaver-types/tests/fixtures/schema-one-rule.toml"
        ))
        .expect("the rule's schema parses"),
    );
    let judge = |key: &str, spelling: &str| {
        judge_table_entries(
            &inventory,
            Some(&StateEntries::of(vec![
                weaver_types::write_grammar::SeedEntry {
                    key: key.into(),
                    spelling: spelling.into(),
                },
            ])),
            InstallWord::InstallState,
            || Ok(principal()),
        )
    };
    let refused = Err(LifecycleRefusal::PromptRefused {
        cause: PromptInput::Entries,
    });
    let row = r#"[{"id":1,"event_run":"r","event_sequence":"4","origin":"filter"}]"#;
    for (key, spelling) in [
        ("seen", "[]"),
        ("seen", row),
        ("seen", r#"{"parts":2,"rows":[]}"#),
        ("seen.2", "[]"),
        ("seen.02", "[]"),
    ] {
        assert_eq!(judge(key, spelling), refused, "{key} {spelling}");
    }
    assert_eq!(judge("notes", r#"[{"k":"a"}]"#), Ok(()));
    assert_eq!(judge("unseen", "[]"), Ok(()), "a key naming no table");
}

/// **A table crosses as parts** (Spec section 4, step 2, the operator's
/// ruling of 2026-12-14): the table's name is its first part and its name,
/// a `.` and a number from 2 a further part, each after the one before it,
/// other entries between them or not. Each part is the table's rows, and no
/// key value stands in two parts. A part out of order, a number that is no
/// part's, and a key two parts hold each refuse `PromptRefused` naming
/// `entries`. A key of a part's shape on no declared table, or with more
/// than digits after the `.`, is no part. Perturbation: drop the order
/// check, the number check or the keys across parts, and its row passes.
#[test]
fn a_table_crosses_as_parts_in_order_with_no_key_twice() {
    let mut inventory = schema_inventory();
    inventory.schema = Some(
        weaver_types::parse_schema(include_bytes!(
            "../../../weaver-types/tests/fixtures/schema-template-1.toml"
        ))
        .expect("template 1 parses"),
    );
    let seed = |entries: &[(&str, &str)]| {
        StateEntries::of(
            entries
                .iter()
                .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                    key: (*key).into(),
                    spelling: (*spelling).into(),
                })
                .collect(),
        )
    };
    let judge = |entries: &[(&str, &str)]| {
        judge_table_entries(
            &inventory,
            Some(&seed(entries)),
            InstallWord::InstallState,
            || Ok(principal()),
        )
    };
    let refused = Err(LifecycleRefusal::PromptRefused {
        cause: PromptInput::Entries,
    });
    let a = r#"[{"key":"a","value":1}]"#;
    let b = r#"[{"key":"b","value":2}]"#;
    let c = r#"[{"key":"c","value":3}]"#;
    // A split table's first part states its count (the operator's pick of
    // 2026-12-15).
    let a2 = r#"{"parts":2,"rows":[{"key":"a","value":1}]}"#;
    let a3 = r#"{"parts":3,"rows":[{"key":"a","value":1}]}"#;
    for (passes, why) in [
        (vec![("entries", a2), ("entries.2", b)], "two parts"),
        (
            vec![("entries", a3), ("entries.2", b), ("entries.3", c)],
            "three parts",
        ),
        (
            vec![("entries", a2), ("rules", r#""x""#), ("entries.2", b)],
            "another entry between",
        ),
        (
            vec![("entries", a2), ("entries.2", "[]")],
            "a part with no row",
        ),
        (
            vec![("notes.2", r#""a note""#)],
            "a part's shape on no declared table",
        ),
        (
            vec![("entries.x", r#""a note""#)],
            "more than digits after the dot",
        ),
    ] {
        assert_eq!(judge(&passes), Ok(()), "{why}");
    }
    for (refuses, why) in [
        (vec![("entries.2", b)], "part 2 with no part 1"),
        (
            vec![("entries.2", b), ("entries", a)],
            "part 2 before part 1",
        ),
        (
            vec![("entries", a3), ("entries.3", c)],
            "part 3 with no part 2",
        ),
        (vec![("entries", a2), ("entries.1", b)], "a part numbered 1"),
        (vec![("entries", a2), ("entries.02", b)], "a leading zero"),
        (
            vec![("entries", a2), ("entries.2", a)],
            "a key two parts hold",
        ),
        (
            vec![
                ("entries", a3),
                ("entries.2", b),
                ("entries.3", r#"[{"key":"a","value":9}]"#),
            ],
            "a key the first and third parts hold",
        ),
        (
            vec![("entries", a2), ("entries.2", r#""a note""#)],
            "a part that is not rows",
        ),
    ] {
        assert_eq!(judge(&refuses), refused, "{why}");
    }
}

/// **Each table's parts are counted and keyed on their own** (Spec section
/// 4, step 2): under a schema of two tables whose keys share a column name,
/// the two tables' parts may interleave, each following its own table's part
/// before it, and the two tables may hold the same key value. A part of one
/// table never stands for the other's: `notes.2` after `entries` alone
/// refuses. Perturbation: keep one counter, or one set of key values, for
/// every table, and its row fails.
#[test]
fn two_tables_parts_are_counted_and_keyed_apart() {
    let mut inventory = schema_inventory();
    inventory.schema = Some(
        weaver_types::parse_schema(
            concat!(
                "[[table]]\nname = \"entries\"\nkey = \"key\"\n",
                "[[table.column]]\nname = \"key\"\ntype = \"text\"\nrequired = true\n",
                "[[table.column]]\nname = \"value\"\ntype = \"json\"\nrequired = true\n",
                "[[table]]\nname = \"notes\"\nkey = \"key\"\n",
                "[[table.column]]\nname = \"key\"\ntype = \"text\"\nrequired = true\n",
                "[[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = false\n",
            )
            .as_bytes(),
        )
        .expect("the two tables parse"),
    );
    let seed = |entries: &[(&str, &str)]| {
        StateEntries::of(
            entries
                .iter()
                .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                    key: (*key).into(),
                    spelling: (*spelling).into(),
                })
                .collect(),
        )
    };
    let judge = |entries: &[(&str, &str)]| {
        judge_table_entries(
            &inventory,
            Some(&seed(entries)),
            InstallWord::InstallState,
            || Ok(principal()),
        )
    };
    let refused = Err(LifecycleRefusal::PromptRefused {
        cause: PromptInput::Entries,
    });
    let entry = |key: &str| format!(r#"[{{"key":"{key}","value":1}}]"#);
    let note = |key: &str| format!(r#"[{{"key":"{key}"}}]"#);
    let (ea, eb, ec) = (entry("a"), entry("b"), entry("c"));
    let (na, nb, nc) = (note("a"), note("b"), note("c"));
    let counted = |parts: u32, rows: &str| format!(r#"{{"parts":{parts},"rows":{rows}}}"#);
    let (ea2, eb3) = (counted(2, &ea), counted(3, &eb));
    let (na2, na3) = (counted(2, &na), counted(3, &na));
    for (passes, why) in [
        (
            vec![
                ("entries", ea2.as_str()),
                ("notes", na2.as_str()),
                ("entries.2", eb.as_str()),
                ("notes.2", nb.as_str()),
            ],
            "the two tables' parts interleaved, the same key values in each",
        ),
        (
            vec![
                ("notes", na3.as_str()),
                ("entries", eb3.as_str()),
                ("notes.2", nb.as_str()),
                ("notes.3", nc.as_str()),
                ("entries.2", ea.as_str()),
                ("entries.3", ec.as_str()),
            ],
            "one table's three parts between the other's",
        ),
    ] {
        assert_eq!(judge(&passes), Ok(()), "{why}");
    }
    for (refuses, why) in [
        (
            vec![("entries", ea.as_str()), ("notes.2", nb.as_str())],
            "notes' part 2 after entries' part 1 alone",
        ),
        (
            vec![
                ("entries", ea2.as_str()),
                ("entries.2", eb.as_str()),
                ("notes", na3.as_str()),
                ("notes.3", nc.as_str()),
            ],
            "notes' part 3 after entries' part 2",
        ),
        (
            vec![
                ("entries", ea.as_str()),
                ("notes", na2.as_str()),
                ("notes.2", na.as_str()),
            ],
            "a key two parts of one table hold, beside the other table's",
        ),
    ] {
        assert_eq!(judge(&refuses), refused, "{why}");
    }
}

/// **A split table's parts are judged against the count its first part
/// states** (Spec section 4, step 2, the operator's pick of 2026-12-15): the
/// whole table passes, and a table in one entry states no count. A part
/// missing, a part extra, a count that is no split table's, a later part
/// where the first states no count, a later part stating a count, and a later
/// part with no first part each refuse `PromptRefused` naming `entries`.
/// Perturbation: drop the missing check, the extra check, the count's floor
/// or the later part's count check, and its row passes.
#[test]
fn a_split_tables_parts_answer_the_count_its_first_part_states() {
    let mut inventory = schema_inventory();
    inventory.schema = Some(
        weaver_types::parse_schema(include_bytes!(
            "../../../weaver-types/tests/fixtures/schema-template-1.toml"
        ))
        .expect("template 1 parses"),
    );
    let seed = |entries: &[(&str, &str)]| {
        StateEntries::of(
            entries
                .iter()
                .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                    key: (*key).into(),
                    spelling: (*spelling).into(),
                })
                .collect(),
        )
    };
    let judge = |entries: &[(&str, &str)]| {
        judge_table_entries(
            &inventory,
            Some(&seed(entries)),
            InstallWord::InstallState,
            || Ok(principal()),
        )
    };
    let refused = Err(LifecycleRefusal::PromptRefused {
        cause: PromptInput::Entries,
    });
    let a = r#"[{"key":"a","value":1}]"#;
    let b = r#"[{"key":"b","value":2}]"#;
    let c = r#"[{"key":"c","value":3}]"#;
    let first = |parts: u32| format!(r#"{{"parts":{parts},"rows":{a}}}"#);
    let (one, two, three) = (first(1), first(2), first(3));
    for (passes, why) in [
        (
            vec![
                ("entries", three.as_str()),
                ("entries.2", b),
                ("entries.3", c),
            ],
            "the whole table, its count stated",
        ),
        (vec![("entries", a)], "a table in one entry, no count"),
    ] {
        assert_eq!(judge(&passes), Ok(()), "{why}");
    }
    for (refuses, why) in [
        (
            vec![("entries", three.as_str()), ("entries.2", b)],
            "a part missing",
        ),
        (
            vec![("entries", two.as_str())],
            "the first part alone of two",
        ),
        (
            vec![
                ("entries", two.as_str()),
                ("entries.2", b),
                ("entries.3", c),
            ],
            "a part extra",
        ),
        (vec![("entries", one.as_str())], "a count of 1"),
        (
            vec![("entries", r#"{"parts":0,"rows":[{"key":"a","value":1}]}"#)],
            "a count of 0",
        ),
        (
            vec![("entries", a), ("entries.2", b)],
            "a later part where the first states no count",
        ),
        (
            vec![
                ("entries", two.as_str()),
                ("entries.2", r#"{"parts":2,"rows":[{"key":"b","value":2}]}"#),
            ],
            "a later part stating a count",
        ),
        (vec![("entries.2", b)], "a later part with no first part"),
    ] {
        assert_eq!(judge(&refuses), refused, "{why}");
    }
}

/// **A key of two columns is its two values together**: rows sharing one
/// column pass, a row repeating both refuses, and the answer is each row's
/// pair in the file's order. Perturbation: key the rows by the first column
/// alone and the second row is refused.
#[test]
fn a_key_of_two_columns_is_its_two_values_together() {
    let file = weaver_types::parse_schema(
        concat!(
            "[[table]]\nname = \"pairs\"\nkey = [\"verb\", \"noun_kind\"]\n",
            "[[table.column]]\nname = \"noun_kind\"\ntype = \"text\"\nrequired = true\n",
            "[[table.column]]\nname = \"verb\"\ntype = \"text\"\nrequired = true\n",
        )
        .as_bytes(),
    )
    .expect("the table parses");
    let table = &file.table[0];
    let keys = table_rows(
        table,
        r#"[{"verb":"read","noun_kind":"file"},{"verb":"read","noun_kind":"log"}]"#,
    )
    .expect("rows sharing one key column pass");
    assert_eq!(
        keys,
        vec![
            serde_json::json!(["read", "file"]),
            serde_json::json!(["read", "log"])
        ]
    );
    assert!(
        table_rows(
            table,
            r#"[{"verb":"read","noun_kind":"file"},{"noun_kind":"file","verb":"read"}]"#,
        )
        .is_err()
    );
}

/// The nine tables, beside a `ledger` table a named append names, whose
/// `origin` the grammar holds a required `text` column, and a `plain` table
/// no append names that has an `origin` column of its own.
fn nine_and_ledger() -> weaver_types::SchemaFile {
    let mut source =
        include_str!("../../../weaver-types/tests/fixtures/schema-nine-tables.toml").to_string();
    source.push_str(concat!(
        "\n[[table]]\nname = \"ledger\"\nkey = \"id\"\n",
        "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = true\n",
        "[[append]]\nname = \"note_it\"\ntable = \"ledger\"\n",
        "binding = [{ column = \"origin\", input = \"origin\" }, { column = \"body\", input = \"received\" }]\n",
        "[[table]]\nname = \"plain\"\nkey = \"id\"\n",
        "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = false\n",
    ));
    weaver_types::parse_schema(source.as_bytes()).expect("the nine and the ledger parse")
}

/// **`install-state` runs the floor's checks on the nine tables' rows and
/// refuses `TablesRefused`** (`weaver-admin-operator-contract` section 8.16,
/// the planning seat's answer of 2026-12-17): naming the table, the row's
/// place among the table's rows across its parts, the check and, for a check
/// of one column, the column. The agent's account is read only where the
/// install carries one of the nine. Perturbations: skip the checks and the
/// route naming the agent passes; number the rows per part and the refusal
/// names row 0; read the account always and the install of the ledger alone
/// refuses `BoundaryUnverified`.
#[test]
fn install_state_runs_the_checks_of_the_nine_and_refuses_tables_refused() {
    let mut inventory = schema_inventory();
    inventory.schema = Some(nine_and_ledger());
    let agent = super::AgentPrincipal {
        uid: 3000,
        gids: vec![3001],
    };
    let route = |position: u32, kind: &str, caller: u32| {
        format!(
            r#"{{"position":{position},"caller_kind":"{kind}","caller":{caller},"loop":"ste-default","approved_by":"pe-1","approved_at":"2026-12-17T00:00:00Z"}}"#
        )
    };
    let judge = |entries: &[(&str, String)], account: Option<&super::AgentPrincipal>| {
        let entries = StateEntries::of(
            entries
                .iter()
                .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                    key: (*key).into(),
                    spelling: spelling.clone(),
                })
                .collect(),
        );
        judge_table_entries(
            &inventory,
            Some(&entries),
            InstallWord::InstallState,
            || account.cloned().ok_or(LifecycleRefusal::BoundaryUnverified),
        )
    };
    let refused = |table: &str, row: Option<u64>, check: &str, column: Option<&str>| {
        Err(LifecycleRefusal::TablesRefused {
            cause: weaver_types::TablesInput::Check,
            table: Some(table.into()),
            row,
            check: Some(check.into()),
            column: column.map(Into::into),
        })
    };
    assert_eq!(
        judge(
            &[("routes", format!("[{}]", route(1, "uid", 2000)))],
            Some(&agent)
        ),
        Ok(()),
        "a route naming another uid passes"
    );
    assert_eq!(
        judge(
            &[
                (
                    "routes",
                    format!(r#"{{"parts":2,"rows":[{}]}}"#, route(1, "uid", 2000))
                ),
                ("routes.2", format!("[{}]", route(2, "uid", 3000))),
            ],
            Some(&agent)
        ),
        refused("routes", Some(1), "route_own_principal", None),
        "the agent's own uid, in the second part: row 1 counts across the parts"
    );
    assert_eq!(
        judge(
            &[("routes", format!("[{}]", route(1, "group", 3001)))],
            Some(&agent)
        ),
        refused("routes", Some(0), "route_own_principal", None),
        "a group the agent holds"
    );
    assert_eq!(
        judge(
            &[("routes", format!("[{}]", route(1, "user", 2000)))],
            Some(&agent)
        ),
        refused("routes", Some(0), "spelling", Some("caller_kind")),
        "a check of one column names it"
    );
    assert_eq!(
        judge(
            &[(
                "ledger",
                r#"[{"id":1,"origin":"operator","body":"b"}]"#.into()
            )],
            None
        ),
        Ok(()),
        "no table of the nine carried, so no account is read"
    );
}

/// **A row Install state lays into a table some named append names carries
/// `origin` `operator`** (`state-management-spec-15` VB-APPEND, the planning
/// seat's answer of 2026-12-17): an empty or any other value refuses
/// `TablesRefused` naming the table, the row, the check `origin` and the
/// column `origin`, and the bytes are never rewritten. An absent or `null`
/// origin refuses first by the rows' own rule, the column being required by
/// the grammar, `PromptRefused` naming `entries`. The row is counted across
/// the table's parts, a value's case counts, and a table no append names is
/// not judged so, whatever its `origin` holds. Perturbations: admit any
/// non-empty origin, compare without case, number the rows per part, or
/// judge every table with an `origin` column, and a case fails.
#[test]
fn an_appended_tables_rows_carry_origin_operator() {
    let mut inventory = schema_inventory();
    inventory.schema = Some(nine_and_ledger());
    let judge_entries = |entries: &[(&str, String)]| {
        let entries = StateEntries::of(
            entries
                .iter()
                .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                    key: (*key).into(),
                    spelling: spelling.clone(),
                })
                .collect(),
        );
        judge_table_entries(
            &inventory,
            Some(&entries),
            InstallWord::InstallState,
            || Ok(principal()),
        )
    };
    let judge = |spelling: &str| judge_entries(&[("ledger", spelling.to_string())]);
    let refused = |row: u64| {
        Err(LifecycleRefusal::TablesRefused {
            cause: weaver_types::TablesInput::Check,
            table: Some("ledger".into()),
            row: Some(row),
            check: Some("origin".into()),
            column: Some("origin".into()),
        })
    };
    let operator = r#"{"id":1,"origin":"operator","body":"a"}"#;
    assert_eq!(judge(&format!("[{operator}]")), Ok(()));
    for row in [
        r#"{"id":2,"body":"b"}"#,
        r#"{"id":2,"origin":null,"body":"b"}"#,
    ] {
        assert_eq!(
            judge(&format!("[{operator},{row}]")),
            Err(LifecycleRefusal::PromptRefused {
                cause: PromptInput::Entries
            }),
            "{row}"
        );
    }
    for (row, why) in [
        (r#"{"id":2,"origin":"","body":"b"}"#, "empty"),
        (r#"{"id":2,"origin":"model","body":"b"}"#, "another origin"),
        (r#"{"id":2,"origin":"Operator","body":"b"}"#, "another case"),
    ] {
        assert_eq!(judge(&format!("[{operator},{row}]")), refused(1), "{why}");
    }
    assert_eq!(
        judge_entries(&[
            ("ledger", format!(r#"{{"parts":2,"rows":[{operator}]}}"#)),
            (
                "ledger.2",
                r#"[{"id":2,"origin":"model","body":"b"}]"#.into()
            ),
        ]),
        refused(1),
        "the second part's first row is the table's row 1"
    );
    assert_eq!(
        judge_entries(&[(
            "plain",
            r#"[{"id":1,"origin":"model"},{"id":2,"origin":""}]"#.into()
        )]),
        Ok(()),
        "a table no append names keeps its origin unjudged"
    );
}

/// **A row of a table a prepared write names is the operator's too**, with no
/// append beside it. Perturbation: judge the appends' tables alone.
#[test]
fn a_written_tables_rows_carry_origin_operator() {
    let mut schema = nine_and_ledger();
    schema.append.clear();
    schema.write = vec![weaver_types::NamedWrite {
        name: "drop_one".into(),
        about: None,
        does: weaver_types::WriteAction::Remove,
        table: "ledger".into(),
        takes: vec!["id".into()],
    }];
    let mut inventory = schema_inventory();
    inventory.schema = Some(schema);
    let judge = |origin: &str| {
        let entries = StateEntries::of(vec![weaver_types::write_grammar::SeedEntry {
            key: "ledger".into(),
            spelling: format!(r#"[{{"id":1,"origin":"{origin}","body":"a"}}]"#),
        }]);
        judge_table_entries(
            &inventory,
            Some(&entries),
            InstallWord::InstallState,
            || Ok(principal()),
        )
    };
    assert_eq!(judge("operator"), Ok(()));
    assert!(matches!(
        judge("model"),
        Err(LifecycleRefusal::TablesRefused { .. })
    ));
}

/// **The Chat template's first install, as `tools/template-install/frame.py`
/// makes it, passes admin's checks**: the frame, the object, the prompt's
/// bounds, and every table's rows under the template's own schema, with each
/// row under the name given. With no name given it writes nothing.
/// Perturbations: drop a member of a row, or route to the agent's own uid.
#[test]
fn a_templates_frame_passes_the_installs_checks() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let template = format!("{root}/templates/chat/1");
    let made = |uid: &str, more: &[&str]| {
        std::process::Command::new("/usr/bin/python3")
            .args(["-I", "-B"])
            .arg(format!("{root}/tools/template-install/frame.py"))
            .args([&template, "--caller-uid", uid])
            .args(["--approved-at", "2026-12-28T00:00:00Z"])
            .args(more)
            .output()
            .expect("python3 runs")
    };
    let unnamed = made("2000", &[]);
    assert_eq!(unnamed.status.code(), Some(2), "a name is required");
    assert!(unnamed.stdout.is_empty());

    let schema = std::fs::read(format!("{template}/schema.toml")).expect("the schema");
    let mut inventory = schema_inventory();
    inventory.schema = Some(weaver_types::parse_schema(&schema).expect("it parses"));
    let judged = |uid: &str| {
        let done = made(uid, &["--approved-by", "pe-7"]);
        assert!(done.status.success(), "{done:?}");
        let (frame, form) =
            crate::loop_folder::read_seed_frame(&done.stdout[..], crate::prompts::PROMPT_BOUND)
                .expect("the frame reads");
        assert!(matches!(form, crate::loop_folder::SeedForm::State));
        let (prompt, entries) =
            weaver_types::write_grammar::read_state_form(&frame.bytes).expect("the object reads");
        assert_eq!(
            prompt.as_bytes(),
            std::fs::read(format!("{template}/prompt.md")).expect("the prompt")
        );
        assert!(prompt.chars().all(weaver_types::prompt_admits));
        let entries = entries.expect("the entries read");
        let rows = |key: &str| -> Vec<serde_json::Value> {
            let entry = entries.iter().find(|entry| entry.key == key).expect(key);
            serde_json::from_str(&entry.spelling).expect("rows")
        };
        assert_eq!((entries.len(), rows("queries").len()), (10, 12));
        assert_eq!(rows("routes")[0]["loop"], "chat");
        for row in rows("queries").iter().chain(&rows("routes")) {
            assert_eq!(row["approved_by"], "pe-7");
        }
        judge_table_entries(
            &inventory,
            Some(&StateEntries::of(entries)),
            InstallWord::InstallState,
            || {
                Ok(super::AgentPrincipal {
                    uid: 3000,
                    gids: vec![3001],
                })
            },
        )
    };
    assert_eq!(judged("2000"), Ok(()));
    assert!(judged("3000").is_err(), "a route to the agent itself");
}

/// **An install is answered over the name a real publication gives**, for the
/// prompt, the state and the tables alike: the member's room holds
/// `<digest>.save-point`, the publication leads that with the stamp's clock,
/// and the answer finds the line by the digest and names the published file.
///
/// Perturbation: compare the line's name with the report's, and each refuses
/// `published` over a save point that is published.
#[test]
fn an_install_answers_over_a_real_publication() {
    use crate::save_points::{self, Arrival, LinePrompt};
    use std::os::fd::AsFd;
    let (mut config, _base) = log_config("seed-real-publication");
    let points = config.territory.join("save-points");
    let room = config.territory.join("seed-real-room");
    std::fs::create_dir_all(&points).unwrap();
    std::fs::create_dir_all(&room).unwrap();
    config.save_points = Some(save_points::open_directory(&points).unwrap());
    let me = nix::unistd::getuid().as_raw();
    let owner = save_points::Owner {
        uid: me,
        gid: nix::unistd::getgid().as_raw(),
    };
    let text = b"You are Ada.";
    let frame = crate::loop_folder::Frame {
        sha256: sha(text),
        bytes: text.to_vec(),
    };
    let state = StateEntries::of(vec![weaver_types::write_grammar::SeedEntry {
        key: "rules".into(),
        spelling: "1".into(),
    }]);
    let source = LinePrompt::Digest(frame.sha256.clone());
    for (at, form) in ["prompt", "state", "tables"].into_iter().enumerate() {
        let at = at as u64 + 1;
        let bytes =
            save_points::tests::save_point("r-1", at, 0, at * 1_000_000_000, form.as_bytes());
        let digest = save_points::judge(&bytes).unwrap().digest;
        let member = format!("{digest}.save-point");
        std::fs::write(room.join(&member), &bytes).unwrap();
        let report = weaver_types::SavePointReport {
            idle_since: None,
            save_point: digest,
            name: member.clone(),
            run: weaver_types::RunId("r-1".into()),
            sequence: at,
            turn: 0,
            event_run: weaver_types::RunId("r-1".into()),
            position: at,
            prompt: weaver_types::HeldPrompt::One(frame.sha256.clone()),
            entries: (form != "prompt").then(|| state.named.clone()),
            files: None,
        };
        let lines = save_points::publish(
            save_points::open_directory(&room).unwrap().as_fd(),
            me,
            config.save_points_fd().unwrap(),
            (me, owner.gid),
            owner,
            &[(report.clone(), Arrival::Leave)],
        )
        .unwrap();
        assert_ne!(lines[0].name, member, "the published name is another");
        let answer = match form {
            "tables" => crate::tables_install::answer_of(
                &config,
                owner,
                &frame,
                &state,
                Some(&source),
                Some(report),
            ),
            _ => answer_of(
                &config,
                InstallWord::InstallState,
                owner,
                &frame,
                (form == "state").then_some(&state),
                Some(report),
            ),
        };
        let named = match answer {
            Ok(
                weaver_types::LifecycleAnswer::PromptSeeded { save_point, .. }
                | weaver_types::LifecycleAnswer::StateSeeded { save_point, .. }
                | weaver_types::LifecycleAnswer::TablesInstalled { save_point, .. },
            ) => save_point,
            other => panic!("{form}: {other:?}"),
        };
        assert_eq!(named, lines[0].name, "{form}");
    }
}
