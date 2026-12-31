//! **The adapter scale amendment's device rows** (SCL-6): one context per
//! scale on the Granite binding, read as bitwise numerical replay (token ids
//! and per-token entropy and surprisal f32 bit patterns), the operator's
//! ruling of 2026-11-08.
//!
//! - SCL-3: greedy output at 0.5 after a generation at the declared scale is
//!   bitwise the output of a fresh session's context at 0.5, so the KV of
//!   one scale never reaches the other.
//! - SCL-4: a re-feed at the recorded scale reproduces the generation
//!   bitwise.
//! - SCL-5: the two-card run of the same binding passes the SCL-3 row.
//! - SCL-3: each context is made with its own scale attached, `0` and `-0`
//!   attaching nothing on one context, and with the load's readout election:
//!   elected where the binding's family declares a tap, and not elected where
//!   it does not, as on Granite, whose admission refuses the election. On
//!   Granite the readout half holds one direction only, below.
//!
//! Explicit accelerator instruments, run with `--ignored --exact`, one test
//! per process, since the LORA-3 observer installs once per process. They
//! read the variables `lora/fixture.rs` reads (the base, the adapter, its
//! digests, the declared scale and the binding's devices) and
//! `WEAVER_SCALE_PROMPT_IDS`, the identity prefix's token ids, and
//! `WEAVER_SCALE_DELTA_IDS`, the generation's delta, each comma-separated. A
//! missing input fails by name.
#![cfg(all(feature = "gguf", feature = "cuda"))]

mod common;
#[path = "lora/fixture.rs"]
mod fixture;

use fixture::{CAPACITY, HEADROOM_BYTES, Inputs, SAMPLING, Trace, first_numerical_difference};
use weaver_spu::artifact;
use weaver_spu::decoder::backend::TokenId;
use weaver_spu::decoder::scales::{Lanes, Resolved, attached_at};
use weaver_spu::decoder::session::{
    Generated, NeverCancels, PositionedSinks, SamplerBuild, Session, StopCondition,
};
use weaver_spu::devices::DeviceRefusal;
use weaver_spu::family;
use weaver_spu::lora::Fixture;
use weaver_spu::readout::ReadoutElection;
use weaver_spu::residency::{AdmitRefusal, Headroom, Resident};

/// The scale the rows generate at beside the declared one.
const OTHER: f32 = 0.5;

/// The bound each generation runs under.
const MAX_TOKENS: usize = 64;

fn ids(variable: &str) -> Vec<TokenId> {
    std::env::var(variable)
        .unwrap_or_else(|_| panic!("{variable} is not set, so the instrument did not run"))
        .split(',')
        .map(|id| TokenId(id.trim().parse().expect("a token id")))
        .collect()
}

fn stop(resident: &Resident) -> StopCondition {
    let stops = resident
        .stop_set((resident.declaration.renderer)())
        .expect("the family's stop set promotes");
    StopCondition {
        stop_tokens: vec![stops.terminator],
        terminator: stops.terminator,
        max_tokens: MAX_TOKENS,
    }
}

fn generate(session: &mut Session<'_>, delta: &[TokenId], stop: &StopCondition) -> Generated {
    session
        .append_and_generate(
            delta,
            stop,
            &mut NeverCancels,
            &mut |_| {},
            PositionedSinks {
                field: None,
                on_column: &mut |_, _| {},
            },
            SamplerBuild {
                seed: 0,
                sampling: SAMPLING,
            },
        )
        .expect("the generation runs")
}

fn trace(generated: &Generated) -> Trace {
    let bits = |values: &Option<weaver_spu::measurement::NonEmpty<f32>>| -> Vec<u32> {
        values
            .as_ref()
            .map(|v| v.iter().map(|x| x.to_bits()).collect())
            .unwrap_or_default()
    };
    Trace {
        tokens: generated.tokens.iter().map(|t| t.0).collect(),
        entropy: bits(&generated.signals.entropy_bits),
        surprisal: bits(&generated.signals.surprisal_bits),
        finish: format!("{:?}", generated.stopped),
        stop: generated.drawn_stop.map(|t| t.0),
    }
}

/// The resolved scale `scale` names on `lanes`.
fn at(lanes: &Lanes<'_>, scale: f32) -> Resolved {
    lanes.resolve(Some(scale)).expect("the scale resolves")
}

/// **The adapted admission**, its refusal named as what refused: SCL-3
/// charges a second KV cache and the headroom a second time, and a
/// two-context load the device holds must admit.
fn admit(fixture: &mut Fixture, inputs: &Inputs, readout: bool) {
    fixture
        .admit(
            &inputs.binding(true),
            Headroom(HEADROOM_BYTES),
            CAPACITY,
            ReadoutElection(readout),
            true,
        )
        .unwrap_or_else(|refusal| panic!("{}", refused(&refusal)));
}

/// **What an admission refusal says**, named by what refused. Only a device's
/// room refusal is the room judgment's, which on these rows means the device
/// does not hold a two-context load. Every other refusal is named as itself,
/// so a readout the family cannot tap does not read as a room fault.
fn refused(refusal: &AdmitRefusal) -> String {
    match refusal {
        AdmitRefusal::DeviceRefused(DeviceRefusal::NoRoom { .. }) => format!(
            "the adapted binding does not admit: the room judgment refused a two-context \
             load (a second KV cache and the headroom twice): {refusal:?}"
        ),
        other => format!("the adapted binding does not admit, refused before room: {other:?}"),
    }
}

/// **Whether the base's family declares a readout tap**, read from the
/// artifact's header and selected as admission selects it. A row elects the
/// readout only where this holds, since admission refuses an election the
/// family cannot tap (`readout::judge`).
fn family_taps_readout(inputs: &Inputs) -> bool {
    let mut pinned = artifact::pin(&inputs.base).expect("the base pins");
    let header = artifact::read_header(&mut pinned, artifact::Reference::File)
        .expect("the base's header reads");
    family::select(&header.family, header.chat_templates.reading())
        .expect("the base's family is in the registry")
        .taps_readout
}

/// The declared scale, which must be neither the other scale the rows use
/// nor 0, or the "other" or the 0 context would be the load's.
fn declared(inputs: &Inputs) -> f32 {
    assert!(
        inputs.scale.to_bits() != OTHER.to_bits(),
        "WEAVER_LORA_SCALE is {OTHER}, the scale these rows generate at beside the declared \
         one: declare another"
    );
    assert!(
        inputs.scale != 0.0,
        "WEAVER_LORA_SCALE is 0, which attaches nothing, and these rows make a 0 context \
         beside the declared one: declare a scale other than 0"
    );
    inputs.scale
}

/// The session's lanes over a fresh load context holding the prefix.
fn lanes<'r>(resident: &'r Resident, declared: f32, prefix: &[TokenId]) -> Lanes<'r> {
    let mut load = resident.open_session(CAPACITY).expect("a session opens");
    load.open(prefix).expect("the prefix decodes");
    Lanes::new(load, Some(declared), prefix.to_vec(), false)
}

/// **SCL-3's row on the binding's devices**: the 0.5 context after a
/// generation at the declared scale, against a fresh session's 0.5 context.
fn scale_keeps_its_own_cache(expect_devices: usize) {
    let inputs = Inputs::from_env();
    let declared = declared(&inputs);
    assert_eq!(
        inputs.devices.len(),
        expect_devices,
        "this row runs on {expect_devices} device(s)"
    );
    if let Err(why) = common::lease(&inputs.ordinals()) {
        panic!("the binding's devices are not leased, so the instrument did not run: {why}");
    }
    let prefix = ids("WEAVER_SCALE_PROMPT_IDS");
    let delta = ids("WEAVER_SCALE_DELTA_IDS");
    let mut fixture = Fixture::new().expect("the LORA-3 observer installs first");
    admit(&mut fixture, &inputs, false);
    let resident = fixture.resident().expect("the admission stands");
    let stop = stop(resident);
    let make = |scale| resident.open_scaled_session(CAPACITY, scale);

    let mut after = lanes(resident, declared, &prefix);
    let at_declared = trace(&generate(after.load_mut(), &delta, &stop));
    let other = at(&after, OTHER);
    after.ensure(other, make).expect("the 0.5 context opens");
    let following = trace(&generate(
        after.session_mut(other).expect("the 0.5 context"),
        &delta,
        &stop,
    ));
    drop(after);

    let mut fresh = lanes(resident, declared, &prefix);
    let other = at(&fresh, OTHER);
    fresh
        .ensure(other, make)
        .expect("the fresh 0.5 context opens");
    let alone = trace(&generate(
        fresh.session_mut(other).expect("the 0.5 context"),
        &delta,
        &stop,
    ));
    if let Some(difference) = first_numerical_difference(&following, &alone) {
        panic!("the 0.5 context after a declared-scale generation departs: {difference}");
    }
    // Both sides are made the same way, so they would match if neither ran
    // at 0.5. The 0.5 output must depart from the declared scale's.
    assert!(
        first_numerical_difference(&at_declared, &alone).is_some(),
        "the 0.5 context decodes as the declared scale does, so the scale did not reach it"
    );
}

#[test]
#[ignore = "needs the Granite base, its adapter and one leased device"]
fn a_second_scale_decodes_from_its_own_cache_on_one_card() {
    scale_keeps_its_own_cache(1);
}

/// SCL-5's guard: the same row under the PAIR-3 split.
#[test]
#[ignore = "needs the Granite base, its adapter and two leased devices"]
fn a_second_scale_decodes_from_its_own_cache_on_two_cards() {
    scale_keeps_its_own_cache(2);
}

/// **SCL-4: a re-feed at the recorded scale reproduces the generation
/// bitwise.** The generation at 0.5 is re-fed on a fresh session's 0.5
/// context with its own path, and the per-token entropy and surprisal bits
/// match.
#[test]
#[ignore = "needs the Granite base, its adapter and one leased device"]
fn a_refeed_at_the_recorded_scale_reproduces_the_generation() {
    let inputs = Inputs::from_env();
    let declared = declared(&inputs);
    if let Err(why) = common::lease(&inputs.ordinals()) {
        panic!("the binding's devices are not leased, so the instrument did not run: {why}");
    }
    let prefix = ids("WEAVER_SCALE_PROMPT_IDS");
    let delta = ids("WEAVER_SCALE_DELTA_IDS");
    let mut fixture = Fixture::new().expect("the LORA-3 observer installs first");
    admit(&mut fixture, &inputs, false);
    let resident = fixture.resident().expect("the admission stands");
    let stop = stop(resident);
    let make = |scale| resident.open_scaled_session(CAPACITY, scale);

    let mut source = lanes(resident, declared, &prefix);
    let other = at(&source, OTHER);
    source.ensure(other, make).expect("the 0.5 context opens");
    let generated = generate(
        source.session_mut(other).expect("the 0.5 context"),
        &delta,
        &stop,
    );
    drop(source);

    let mut replay = lanes(resident, declared, &prefix);
    let other = at(&replay, OTHER);
    replay.ensure(other, make).expect("the 0.5 context opens");
    let refed = replay
        .session_mut(other)
        .expect("the 0.5 context")
        .refeed(
            &delta,
            &generated.tokens,
            stop.terminator,
            &mut NeverCancels,
            PositionedSinks {
                field: None,
                on_column: &mut |_, _| {},
            },
            SamplerBuild {
                seed: 0,
                sampling: SAMPLING,
            },
        )
        .expect("the re-feed runs");
    let (source, refed) = (trace(&generated), trace(&refed));
    if source.entropy != refed.entropy || source.surprisal != refed.surprisal {
        panic!(
            "the re-feed at 0.5 departs: {:?}",
            first_numerical_difference(&source, &refed)
        );
    }
    assert_eq!(source.tokens, refed.tokens);
}

/// **SCL-3: each context is made at its own scale and with the load's
/// elections.** The load's context is attached at the declared scale, the 0.5
/// context at 0.5, and a context at `-0` attaches nothing and is the one
/// context `0` names. Each carries the readout tap exactly as the load
/// elected it, and a new context's opening carries the lines its making
/// logged.
///
/// The readout is elected where the base's family declares a tap. Granite
/// declares none, so on the Granite binding nothing is elected, and the
/// readout half holds one direction only: a new context that installs a tap
/// the load did not elect fails it, and one that drops an elected tap does
/// not. The elected direction needs an adapted binding on a family that
/// taps, and no fixture here has one, so on Granite the row does not prove
/// that a new context carries an elected tap.
#[test]
#[ignore = "needs the Granite base, its adapter and one leased device"]
fn a_new_context_is_made_with_its_scale_and_the_loads_elections() {
    let inputs = Inputs::from_env();
    let declared = declared(&inputs);
    if let Err(why) = common::lease(&inputs.ordinals()) {
        panic!("the binding's devices are not leased, so the instrument did not run: {why}");
    }
    let prefix = ids("WEAVER_SCALE_PROMPT_IDS");
    let elected = family_taps_readout(&inputs);
    let mut fixture = Fixture::new().expect("the LORA-3 observer installs first");
    admit(&mut fixture, &inputs, elected);
    let resident = fixture.resident().expect("the admission stands");
    let make = |scale| resident.open_scaled_session(CAPACITY, scale);

    let mut adapted = lanes(resident, declared, &prefix);
    let load = adapted.load().made_with();
    assert_eq!(load.attached, attached_at(Some(declared)));
    assert_eq!(
        load.readout, elected,
        "the load's context carries the tap exactly as elected"
    );
    let other = at(&adapted, OTHER);
    let opened = adapted
        .ensure(other, make)
        .expect("the 0.5 context opens")
        .expect("a new context");
    assert!(
        !opened.placement.is_empty(),
        "the new context's making logged its placement"
    );
    let made = adapted.session(other).expect("the 0.5 context").made_with();
    assert_eq!(made.attached, Some(OTHER));
    assert_eq!(made.readout, load.readout);
    drop(adapted);

    let mut base = lanes(resident, declared, &prefix);
    let zero = at(&base, -0.0);
    base.ensure(zero, make)
        .expect("the 0 context opens")
        .expect("a new context");
    let made = base.session(zero).expect("the 0 context").made_with();
    assert_eq!(made.attached, None, "scale 0 attaches nothing");
    assert_eq!(made.readout, elected);
    assert_eq!(
        base.ensure(at(&base, 0.0), make)
            .expect("the 0 context stands"),
        None,
        "0 and -0 name one context"
    );
}

/// **An admission refusal is named as what refused.** A readout the family
/// cannot tap is not the room judgment's, and a device's room refusal is.
///
/// Perturbation: name every refusal as the room judgment's, as the row did
/// before, and this fails.
#[test]
fn an_admission_refusal_is_named_as_what_refused() {
    let readout = refused(&AdmitRefusal::Readout(
        weaver_spu::readout::ReadoutRefusal::NotTappable { family: "granite" },
    ));
    assert!(!readout.contains("room judgment"), "{readout}");
    assert!(readout.contains("NotTappable"), "{readout}");
    let room = refused(&AdmitRefusal::DeviceRefused(DeviceRefusal::NoRoom {
        ordinal: 0,
        free: 1,
        needed: 2,
        total: 4,
    }));
    assert!(room.contains("room judgment"), "{room}");
}
