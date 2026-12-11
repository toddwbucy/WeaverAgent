use weaver_types::{AgentName, LifecycleRefusal, PromptInput};

use super::{answer_of, identity_fits, rendered_message, seed, seeding_inventory};
use crate::tests::log_config;

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// A frame of `bytes` under the digest `digest`.
fn framed(bytes: &[u8], digest: &str) -> Vec<u8> {
    let mut input =
        format!("{{\"length\":{},\"sha256\":\"{digest}\"}}\n", bytes.len()).into_bytes();
    input.extend_from_slice(bytes);
    input
}

/// **`seed`'s input is judged before any lock**, per `weaver-admin-Spec`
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
            seed(&config, &agent, &input[..], &mut laid),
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
            &framed(&passing, &sha(&passing))[..],
            &mut laid,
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
/// `weaver-admin-Spec` section 4, step 2 and `weaver-harness-state-contract`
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
        "\n",
        "[trace-sink]\n",
        "kind = \"file\"\n",
        "path = \"/nonexistent/territory/trace.ndjson\"\n",
        "create = true\n",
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
        member_account: crate::inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        wires: Some(weaver_types::WiresElection {
            file: "loop.py".into(),
            sha256: "a".repeat(64),
        }),
    };
    seeding_inventory(&mut inventory, "You are Ada.");
    assert_eq!(
        inventory.binding,
        weaver_types::EnterBinding::Seeding {
            prompt: "You are Ada.".into(),
            entries: None,
        }
    );
    assert_eq!(inventory.wires, None);
    assert!(inventory.shell.is_none());
    assert_eq!(inventory.lineage, None);
}

/// **`PromptSeeded` names a save point the manifest holds with this
/// prompt**, per `weaver-admin-Spec` section 4, steps 6 and 7: a `Left` with
/// no save point refuses `SavePointNotTaken` naming `published`; a report
/// whose prompt is another refuses `Malformed`; a report the manifest does
/// not hold, or holds with another prompt, refuses `published`; and one it
/// holds with this prompt answers `PromptSeeded` with the frame's sha256 and
/// bytes and the member's name for it.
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
        save_point: "ab".into(),
        name: "n1.save-point".into(),
        run: weaver_types::RunId("r".into()),
        sequence: 1,
        turn: 0,
        event_run: weaver_types::RunId("r".into()),
        position: 4,
        prompt,
        entries: None,
    };
    let manifest = |prompt: serde_json::Value| {
        let line = serde_json::json!({
            "ordinal": 1,
            "digest": "ab",
            "name": "n1.save-point",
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
        answer_of(&config, owner, &frame, None),
        Err(published.clone())
    );
    assert_eq!(
        answer_of(
            &config,
            owner,
            &frame,
            Some(report(weaver_types::HeldPrompt::One(sha(b"other"))))
        ),
        Err(LifecycleRefusal::Malformed)
    );
    manifest(serde_json::json!(sha(b"other")));
    assert_eq!(
        answer_of(&config, owner, &frame, Some(report(held.clone()))),
        Err(published.clone()),
        "the manifest holds the name with another prompt"
    );
    manifest(serde_json::json!(frame.sha256));
    assert_eq!(
        answer_of(&config, owner, &frame, Some(report(held))),
        Ok(weaver_types::LifecycleAnswer::PromptSeeded {
            sha256: frame.sha256.clone(),
            bytes: text.len() as u64,
            save_point: "n1.save-point".into(),
        })
    );
}
