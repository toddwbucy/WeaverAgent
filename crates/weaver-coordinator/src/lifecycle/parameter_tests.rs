//! Test-only: the `parameter_tests` suite of `lifecycle.rs`,
//! moved out of the production file by #118.

use super::OrganParameters;

/// **A deployment that states nothing hands nothing**, so an organ keeps
/// the default it compiled and an installation that never thought about a
/// parameter behaves as it always did.
#[test]
fn no_parameter_is_no_argument() {
    assert!(OrganParameters::default().spu_arguments().is_empty());
}

/// A stated parameter travels as a named flag and its value, so a
/// deployment supplying one need not know the order of any other.
#[test]
fn a_stated_parameter_travels_named() {
    let parameters = OrganParameters {
        headroom_bytes: Some("268435456".to_string()),
    };
    assert_eq!(
        parameters.spu_arguments(),
        vec!["--headroom-bytes".to_string(), "268435456".to_string()]
    );
}

/// **The classifier is started with the declaration's limit and the SPU's
/// headroom**, and with neither where neither is stated.
///
/// Perturbation: drop the limit or the headroom from the vector, and it fails.
#[test]
fn the_classifier_gets_its_limit_and_the_spus_headroom() {
    let device = weaver_types::DeviceOrdinal(1);
    let mut instruction: weaver_types::ClassifyInstruction = serde_json::from_value(
        serde_json::json!({"model-binding": {"artifact": "/models/scorer", "devices": [1]}}),
    )
    .expect("an instruction without a limit");
    assert_eq!(
        OrganParameters::default().classify_arguments(&instruction, &device),
        ["/models/scorer", "1"]
    );
    instruction.max_tokens = Some(2048);
    let parameters = OrganParameters {
        headroom_bytes: Some("5".to_string()),
    };
    assert_eq!(
        parameters.classify_arguments(&instruction, &device),
        [
            "/models/scorer",
            "1",
            "--max-tokens",
            "2048",
            "--headroom-bytes",
            "5"
        ]
    );
}
