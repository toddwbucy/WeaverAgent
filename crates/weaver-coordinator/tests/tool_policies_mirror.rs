//! **The trace's `ToolPolicies` mirror serializes as the floor's** (the
//! Planner's review of #870). `weaver-trace` links no floor, so its declaration
//! payload carries a serialize-only copy of `state_flow`'s `ToolPolicies`; the
//! harness links both, and this test holds the two to one shape, each member
//! populated and each left out.
//!
//! Perturbation: rename the mirror's `run_python` or `bash` member, or drop its
//! `skip_serializing_if`, and a case fails.

use serde_json::Value;
use weaver_trace::serving::payloads as trace;
use weaver_types::state_flow as floor;

fn floor_policy(clock_ms: u64, measurement_ref: &str) -> floor::ToolPolicy {
    floor::ToolPolicy {
        clock_ms,
        measurement_ref: measurement_ref.to_owned(),
    }
}

fn trace_policy(clock_ms: u64, measurement_ref: &str) -> trace::ToolPolicy {
    trace::ToolPolicy {
        clock_ms,
        measurement_ref: measurement_ref.to_owned(),
    }
}

fn both(
    sh: Option<(u64, &str)>,
    bash: Option<(u64, &str)>,
    run_python: Option<(u64, &str)>,
    write_file: Option<(u64, &str)>,
) -> (Value, Value) {
    let floor = floor::ToolPolicies {
        sh: sh.map(|(c, m)| floor_policy(c, m)),
        bash: bash.map(|(c, m)| floor_policy(c, m)),
        run_python: run_python.map(|(c, m)| floor_policy(c, m)),
        write_file: write_file.map(|(c, m)| floor_policy(c, m)),
    };
    let trace = trace::ToolPolicies {
        sh: sh.map(|(c, m)| trace_policy(c, m)),
        bash: bash.map(|(c, m)| trace_policy(c, m)),
        run_python: run_python.map(|(c, m)| trace_policy(c, m)),
        write_file: write_file.map(|(c, m)| trace_policy(c, m)),
    };
    (
        serde_json::to_value(floor).unwrap(),
        serde_json::to_value(trace).unwrap(),
    )
}

#[test]
fn the_trace_mirror_serializes_as_the_floor_does() {
    let sh = Some((60_000, "fixture-sh"));
    let run_python = Some((240_000, "fixture-run_python"));
    let write_file = Some((1, "fixture-write_file"));
    let bash = Some((240_000, "fixture-bash"));
    let cases = [
        (sh, None, run_python, write_file),
        (None, bash, run_python, write_file),
        (sh, None, None, None),
        (None, bash, None, None),
        (None, None, None, write_file),
        (None, None, None, None),
    ];
    for (sh, bash, run_python, write_file) in cases {
        let (floor, trace) = both(sh, bash, run_python, write_file);
        assert_eq!(floor, trace);
    }
    let (floor, _) = both(sh, bash, run_python, write_file);
    assert_eq!(
        floor["run_python"],
        serde_json::json!({"clock_ms": 240_000, "measurement_ref": "fixture-run_python"})
    );
    assert_eq!(
        floor["bash"],
        serde_json::json!({"clock_ms": 240_000, "measurement_ref": "fixture-bash"})
    );
    assert_eq!(both(None, None, None, None).0, serde_json::json!({}));
}
