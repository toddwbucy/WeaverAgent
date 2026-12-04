//! **`seed`, the system prompt entered into state**, per `weaver-admin-Spec`
//! section 4 (the prompt and the save points), on the operator's ruling of
//! 2026-12-02: the frame on standard input judged, the agent judged, the locks
//! taken and the room recovered as a load takes and recovers them, the copy
//! laid in `prompts/`, one run stood under the `Seeding` binding with no gate,
//! no SPU and no loop, its clean leave published, and `PromptSeeded`.
//!
//! The dormant foundation module named `seed` (`seed.rs`, ADMIN-SEED of
//! `weaver-admin-Spec-amendment`) is a different verb and is not reached from
//! here (the planning seat's decision of 2026-12-04, #734).

use weaver_types::{AgentName, LifecycleAnswer, LifecycleRefusal, PromptInput};

use crate::loop_folder;
use crate::prompts;
use crate::save_points;
use crate::{ServiceConfig, Standing, inventory};

/// The state seam's answer bound and the identity answer's fixed costs, as
/// the harness holds them (`weaver-harness-state-contract` section 3;
/// `weaver-harness` `state.rs`): one megabyte for the frame, 64 octets for the
/// frame's own text and 128 for each entry's envelope. Admin links no harness
/// crate, so the numbers are written here and a test pins them.
const ANSWER_BOUND_BYTES: usize = 1024 * 1024;
const ANSWER_FRAME_BYTES: usize = 64;
const ENVELOPE_BYTES: usize = 128;

/// **The one `system` message the `Seeding` run enters, rendered as the
/// harness renders it**: `{"role":"system","content":[{"type":"text","text":
/// ...}]}`, the text as a JSON string. A test pins the shape against the
/// harness's own.
pub(crate) fn rendered_message(text: &str) -> usize {
    serde_json::json!({
        "role": "system",
        "content": [{"type": "text", "text": text}],
    })
    .to_string()
    .len()
}

/// A name's length as the member renders it inside its quotes.
fn rendered_name(name: &str) -> usize {
    serde_json::to_string(name).map_or(name.len(), |json| json.len() - 2)
}

/// **Whether the prompt's `identity` answer stays within the seam's bound**
/// (Spec section 4, step 1): the message's rendering, the session's and the
/// run's names and the envelope, with the frame's own text. The run is named
/// by a reference of the length every minted one has.
pub(crate) fn identity_fits(text: &str, session: &str, run: &str) -> bool {
    rendered_message(text)
        .saturating_add(rendered_name(session))
        .saturating_add(rendered_name(run))
        .saturating_add(ENVELOPE_BYTES)
        .saturating_add(ANSWER_FRAME_BYTES)
        <= ANSWER_BOUND_BYTES
}

/// **The inventory a `Seeding` run stands on** (Spec section 4, steps 2 and
/// 5): a declaration that elects no state member refuses `ConfigInvalid`
/// naming the store, since a prompt held nowhere is seated nowhere; the
/// binding becomes `Seeding` with the prompt's text; no loop, no shell and no
/// lineage ride the enter.
pub(crate) fn seeding_inventory(
    inventory: &mut inventory::Inventory,
    prompt: &str,
) -> Result<(), LifecycleRefusal> {
    if inventory.member_account.is_none() {
        diag!(
            "weaver-admin: seed: the declaration elects no state member, and a prompt held nowhere is seated nowhere"
        );
        return Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("state-store.engine".into())),
        });
    }
    inventory.binding = weaver_types::EnterBinding::Seeding {
        prompt: prompt.to_string(),
    };
    inventory.wires = None;
    inventory.shell = None;
    inventory.lineage = None;
    Ok(())
}

/// The frame's causes as `seed` names them.
fn prompt_input(cause: weaver_types::LoopInput) -> PromptInput {
    match cause {
        weaver_types::LoopInput::Frame => PromptInput::Frame,
        weaver_types::LoopInput::Digest => PromptInput::Digest,
        weaver_types::LoopInput::Encoding => PromptInput::Encoding,
    }
}

/// **`seed`**, per Spec section 4, steps 1 to 7. `laid` is set to the copy's
/// digest and size once the copy stands, for the `admin.log` line.
pub(crate) fn seed(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl std::io::Read,
    laid: &mut Option<(String, u64)>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    // Step 1: the frame, before any lock.
    let frame = loop_folder::read_frame_within(input, prompts::PROMPT_BOUND).map_err(|cause| {
        LifecycleRefusal::PromptRefused {
            cause: prompt_input(cause),
        }
    })?;
    let text = std::str::from_utf8(&frame.bytes)
        .map_err(|_| LifecycleRefusal::PromptRefused {
            cause: PromptInput::Encoding,
        })?
        .to_string();
    // Step 2: the agent judged as the load's inventory judges it, still
    // before any lock. The identity cost needs the declaration's session, so
    // it is judged here, after the agent and before the locks.
    let mut judged = crate::take_inventory(config, agent)?;
    seeding_inventory(&mut judged, &text)?;
    let probe =
        crate::channel::mint_run_reference(&agent.0).ok_or(LifecycleRefusal::BoundaryUnverified)?;
    if !identity_fits(&text, &judged.config.session.0, &probe.0) {
        diag!(
            "weaver-admin: seed: the prompt's identity answer would pass the state seam's bound of {ANSWER_BOUND_BYTES} octets"
        );
        return Err(LifecycleRefusal::PromptRefused {
            cause: PromptInput::Identity,
        });
    }
    // Step 3: the invocation lock; the run lock and the recovery are the
    // load's, taken inside the start step below, which lays the copy (step
    // 4) once the room is recovered.
    let _invocation = crate::start::take_invocation_lock(
        &config.run_directory(),
        crate::verb_table::HolderVerb::Seed,
    )?;
    let mut standing = Standing::default();
    let seeding = crate::Seeding {
        frame: &frame,
        text: &text,
    };
    if let Err(refusal) = crate::run_load(config, agent, &mut standing, Some(&seeding), laid) {
        let (account, contained) = crate::roll_back_as(config, "seed", &mut standing);
        if !account.is_empty() {
            crate::record(config, "seed", &format!("rolled back: {account}"));
        }
        return Err(contained.err().unwrap_or(refusal));
    }
    // **This invocation lets go of the run lock's description before the
    // leave**, as a load does by exiting: the run's processes hold their own
    // copies, and the leave's wait reads the lock free only once all of
    // them, this one included, are closed.
    drop(standing);
    // Steps 6 and 7: the clean leave, published, and the answer.
    let report = crate::seed_leave(config)?;
    answer_of(config, save_points::ROOT, &frame, report)
}

/// **The answer once the leave concluded**: the `Seeding` run's save point
/// stands in the manifest under the name the member gave it, holding this
/// prompt, and `PromptSeeded` names it. A `Left` with no save point, or one
/// whose prompt is not this one, is no seed. `owner` is the manifest's,
/// root's in production.
fn answer_of(
    config: &ServiceConfig,
    owner: save_points::Owner,
    frame: &loop_folder::Frame,
    report: Option<weaver_types::SavePointReport>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let not_published = LifecycleRefusal::SavePointNotTaken {
        missed: weaver_types::SavePointLeg::Published,
    };
    let Some(report) = report else {
        diag!(
            "weaver-admin: seed: the Seeding run left with no save point, so nothing new is published"
        );
        crate::record(config, "seed", "refused: the run left with no save point");
        return Err(not_published);
    };
    if report.prompt != weaver_types::HeldPrompt::One(frame.sha256.clone()) {
        diag!(
            "weaver-admin: seed: the Seeding run's save point {} reports the prompt {:?}, not {}; it is published and is now the latest, so the next load seats what it holds",
            report.name,
            report.prompt,
            frame.sha256
        );
        crate::record(
            config,
            "seed",
            &format!(
                "refused: the save point {} does not hold the seeded prompt, and is published as the latest",
                report.name
            ),
        );
        return Err(LifecycleRefusal::Malformed);
    }
    let lines = save_points::read_manifest(config.save_points_fd()?, owner)?;
    if !lines.iter().any(|line| {
        line.name == report.name
            && line.prompt == save_points::LinePrompt::Digest(frame.sha256.clone())
    }) {
        diag!(
            "weaver-admin: seed: the save point {} is not on the manifest holding the prompt",
            report.name
        );
        crate::record(
            config,
            "seed",
            &format!("refused: the save point {} is not published", report.name),
        );
        return Err(not_published);
    }
    Ok(LifecycleAnswer::PromptSeeded {
        sha256: frame.sha256.clone(),
        bytes: frame.bytes.len() as u64,
        save_point: report.name,
    })
}

#[cfg(test)]
mod tests;
