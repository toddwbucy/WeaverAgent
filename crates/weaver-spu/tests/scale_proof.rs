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
use weaver_spu::decoder::backend::TokenId;
use weaver_spu::decoder::scales::Lanes;
use weaver_spu::decoder::session::{
    Generated, NeverCancels, PositionedSinks, SamplerBuild, Session, StopCondition,
};
use weaver_spu::lora::Fixture;
use weaver_spu::readout::ReadoutElection;
use weaver_spu::residency::{Headroom, Resident};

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
    fixture
        .admit(
            &inputs.binding(true),
            Headroom(HEADROOM_BYTES),
            CAPACITY,
            ReadoutElection(false),
            true,
        )
        .expect("the adapted binding admits");
    let resident = fixture.resident().expect("the admission stands");
    let stop = stop(resident);
    let make = |scale| resident.open_scaled_session(CAPACITY, scale);

    let mut after = lanes(resident, inputs.scale, &prefix);
    generate(after.load_mut(), &delta, &stop);
    after
        .ensure(Some(OTHER), make)
        .expect("the 0.5 context opens");
    let following = trace(&generate(
        after.session_mut(Some(OTHER)).expect("the 0.5 context"),
        &delta,
        &stop,
    ));
    drop(after);

    let mut fresh = lanes(resident, inputs.scale, &prefix);
    fresh
        .ensure(Some(OTHER), make)
        .expect("the fresh 0.5 context opens");
    let alone = trace(&generate(
        fresh.session_mut(Some(OTHER)).expect("the 0.5 context"),
        &delta,
        &stop,
    ));
    if let Some(difference) = first_numerical_difference(&following, &alone) {
        panic!("the 0.5 context after a declared-scale generation departs: {difference}");
    }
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
    if let Err(why) = common::lease(&inputs.ordinals()) {
        panic!("the binding's devices are not leased, so the instrument did not run: {why}");
    }
    let prefix = ids("WEAVER_SCALE_PROMPT_IDS");
    let delta = ids("WEAVER_SCALE_DELTA_IDS");
    let mut fixture = Fixture::new().expect("the LORA-3 observer installs first");
    fixture
        .admit(
            &inputs.binding(true),
            Headroom(HEADROOM_BYTES),
            CAPACITY,
            ReadoutElection(false),
            true,
        )
        .expect("the adapted binding admits");
    let resident = fixture.resident().expect("the admission stands");
    let stop = stop(resident);
    let make = |scale| resident.open_scaled_session(CAPACITY, scale);

    let mut source = lanes(resident, inputs.scale, &prefix);
    source
        .ensure(Some(OTHER), make)
        .expect("the 0.5 context opens");
    let generated = generate(
        source.session_mut(Some(OTHER)).expect("the 0.5 context"),
        &delta,
        &stop,
    );
    drop(source);

    let mut replay = lanes(resident, inputs.scale, &prefix);
    replay
        .ensure(Some(OTHER), make)
        .expect("the 0.5 context opens");
    let refed = replay
        .session_mut(Some(OTHER))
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
