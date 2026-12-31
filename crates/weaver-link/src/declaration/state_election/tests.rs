use super::*;
use std::path::Path;

/// The agent's source beside this crate: read, never linked.
fn source(file: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(root.join("../weaver-trace/src").join(file)).unwrap()
}

/// **The kinds a row may name are the ones that the agent's tee sends**: its
/// canonical kinds in their order, less those that the tee drops whatever the
/// election. Perturbations: take a kind off [`KINDS`]; add a kind to the
/// agent's enum alone; let the tee drop one more.
#[test]
fn the_kinds_are_the_ones_the_tee_sends() {
    let event = source("event.rs");
    let kinds = event.split_once("pub enum Kind {").unwrap().1;
    let kinds = kinds.split_once("\n}\n").unwrap().0;
    let tee = source("tee.rs");
    let distill = tee.split_once("pub fn distill(").unwrap().1;
    let distill = distill.split_once("\n}\n").unwrap().0;
    let dropped: Vec<&str> = distill
        .split("if event.kind == \"")
        .skip(1)
        .filter_map(|rest| rest.split_once("\" {\n        return None;"))
        .map(|(kind, _)| kind)
        .filter(|kind| !kind.contains('"'))
        .collect();
    assert_eq!(dropped, ["save_point", "admin.act", "tool.files"]);
    let sent: Vec<&str> = kinds
        .split("#[serde(rename = \"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .filter(|kind| !dropped.contains(kind))
        .collect();
    assert_eq!(KINDS.as_slice(), sent);
}

/// **A kind that crosses is taken, and one that never does is refused.**
#[test]
fn a_row_names_a_kind_that_crosses() {
    let row =
        |kind: &str| parse(&json!({"all_kinds": false, "keys": [{"kind": kind, "paths": []}]}));
    for kind in ["model.context", "loop.ask", "reply.ended"] {
        assert_eq!(row(kind).unwrap().keys[0].kind, kind);
    }
    for kind in ["save_point", "admin.act", "tool.files", "turn.start"] {
        assert!(row(kind).is_err(), "{kind}");
    }
}
