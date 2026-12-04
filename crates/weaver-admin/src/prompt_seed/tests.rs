use weaver_types::{AgentName, LifecycleRefusal, PromptInput};

use super::{identity_fits, rendered_message, seed, seeding_inventory};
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
/// section 4, step 1: a line out of its form, a count past 262144, bytes short
/// of the count, a digest that disagrees, bytes that are not UTF-8 and bytes
/// holding a NUL each refuse `PromptRefused` naming the cause, and no lock is
/// taken and nothing laid: the run directory holds no lock file and the
/// territory no `prompts/`.
///
/// Perturbations: map `Digest` to `Frame`, and the digest case reads `frame`;
/// take the invocation lock before the frame, and a lock file stands.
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
    let past = vec![b'a'; 262_145];
    refused(
        framed(&past, &sha(&past)),
        PromptInput::Frame,
        "a count past 262144",
    );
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
/// `weaver-admin-Spec` section 4, step 1 and `weaver-harness-state-contract`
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
}

/// **A `Seeding` run stands on a state member**, per `weaver-admin-Spec`
/// section 4, step 2: a declaration that elects none refuses `ConfigInvalid`
/// naming the store, and one that does becomes the `Seeding` binding with the
/// prompt's text and carries no loop, no shell and no lineage.
///
/// Perturbation: drop the member check, and the first case stands.
#[test]
fn a_seeding_run_stands_on_a_state_member() {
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
        member_account: None,
        shell: None,
        wires: Some(weaver_types::WiresElection {
            file: "loop.py".into(),
            sha256: "a".repeat(64),
        }),
    };
    assert_eq!(
        seeding_inventory(&mut inventory, "You are Ada."),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("state-store.engine".into())),
        })
    );
    inventory.member_account = Some(crate::inventory::MemberAccount { uid: 1, gid: 1 });
    assert_eq!(seeding_inventory(&mut inventory, "You are Ada."), Ok(()));
    assert_eq!(
        inventory.binding,
        weaver_types::EnterBinding::Seeding {
            prompt: "You are Ada.".into()
        }
    );
    assert_eq!(inventory.wires, None);
    assert!(inventory.shell.is_none());
    assert_eq!(inventory.lineage, None);
}
