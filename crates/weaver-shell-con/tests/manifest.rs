//! The manifest assertions of `weaver-shell-con-Spec` section 1: exactly three
//! normal dependencies, no `weaver-*` crate anywhere in the resolved tree, and
//! one library and one binary.
//!
//! `--locked --offline` keep these inner cargo calls from writing the lock as a
//! side effect of answering, and they gate nothing: the outer `cargo test` has
//! already resolved. `process/gates/lock.sh` is the instrument that can fail on
//! the lock, and it runs before the suite (as `weaver-gate`'s manifest test
//! says, measured on 2026-09-15).

use std::process::Command;

fn cargo_output(args: &[&str]) -> String {
    let mut full: Vec<&str> = args.to_vec();
    full.extend_from_slice(&[
        "--locked",
        "--offline",
        "--manifest-path",
        concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"),
    ]);
    let out = Command::new(env!("CARGO"))
        .args(&full)
        .output()
        .unwrap_or_else(|error| panic!("cargo {} runs: {error}", args[0]));
    assert!(
        out.status.success(),
        "cargo {} failed: {}",
        args[0],
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf8")
}

/// This package's entry in `cargo metadata --no-deps`.
fn package() -> serde_json::Value {
    let metadata: serde_json::Value = serde_json::from_str(&cargo_output(&[
        "metadata",
        "--no-deps",
        "--format-version",
        "1",
    ]))
    .expect("cargo metadata is json");
    let mut found: Vec<serde_json::Value> = metadata["packages"]
        .as_array()
        .expect("packages is a list")
        .iter()
        .filter(|p| p["name"] == "weaver-shell-con")
        .cloned()
        .collect();
    assert_eq!(
        found.len(),
        1,
        "metadata names exactly one weaver-shell-con"
    );
    found.remove(0)
}

/// **The normal dependencies are exactly three**, read from cargo's own
/// declared list, where the normal kind is `null`, so a dependency arriving
/// target-qualified, optional or renamed is seen. Perturbation: a
/// `weaver-types` line, or a fourth dependency, fails here.
#[test]
fn the_normal_dependencies_are_exactly_three() {
    let mut normal: Vec<String> = package()["dependencies"]
        .as_array()
        .expect("dependencies is a list")
        .iter()
        .filter(|d| d["kind"].is_null())
        .map(|d| d["name"].as_str().expect("a name").to_string())
        .collect();
    normal.sort();
    assert_eq!(normal, ["nix", "serde_json", "sha2"]);
}

/// **No `weaver-*` crate is in the resolved tree at any depth**: shell-con
/// speaks its contract's lines and links nothing interior, the floor included
/// (`weaver-shell-con-PRD` section 3), and a build script's dependencies count.
/// Perturbation: a `weaver-types` line fails here as well as above, since the
/// floor brings `weaver-traits` with it, and one under `[build-dependencies]`
/// fails here alone.
#[test]
fn no_weaver_crate_is_in_the_resolved_tree() {
    let tree = cargo_output(&[
        "tree",
        "-p",
        "weaver-shell-con",
        "--edges",
        "normal,build",
        "--prefix",
        "none",
    ]);
    let interior: Vec<&str> = tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with("weaver-") && *name != "weaver-shell-con")
        .collect();
    assert!(
        interior.is_empty(),
        "interior crates resolved: {interior:?}"
    );
}

/// **One library and one binary** (`weaver-shell-con-Spec` section 1); test
/// targets are not counted, since each suite under `tests/` is one.
/// Perturbation: a second `[[bin]]` fails here.
#[test]
fn one_library_and_one_binary() {
    let mut shipped: Vec<(String, String)> = package()["targets"]
        .as_array()
        .expect("targets is a list")
        .iter()
        .flat_map(|t| {
            let name = t["name"].as_str().expect("a name").to_string();
            t["kind"]
                .as_array()
                .expect("kind is a list")
                .iter()
                .filter_map(|k| k.as_str())
                .filter(|k| *k == "lib" || *k == "bin")
                .map(|k| (k.to_string(), name.clone()))
                .collect::<Vec<_>>()
        })
        .collect();
    shipped.sort();
    assert_eq!(
        shipped,
        [
            ("bin".to_string(), "weaver-shell-con".to_string()),
            ("lib".to_string(), "weaver_shell_con".to_string()),
        ]
    );
}

/// **The `files` line's bound is the floor's**, which shell-con does not link:
/// read from its source beside this crate. Perturbation: move either number.
#[test]
fn the_files_lines_bound_is_the_floors() {
    let wire = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../weaver-types/src/wire.rs"
    ))
    .expect("the floor stands beside this crate");
    let declared = wire
        .split_once("pub const FILES_LINE_BOUND: u64 = ")
        .and_then(|(_, rest)| rest.split_once(';'))
        .map(|(number, _)| number.replace('_', ""))
        .expect("the floor declares the bound");
    assert_eq!(
        declared,
        weaver_shell_con::report::FILES_LINE_BOUND.to_string()
    );
}
