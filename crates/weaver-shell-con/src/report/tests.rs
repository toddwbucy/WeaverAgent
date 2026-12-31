use serde_json::Value;
use sha2::{Digest, Sha256};

use super::*;
use crate::picture::{Kind as Entry, What};

fn made(path: &[u8]) -> Change {
    Change {
        path: path.to_vec(),
        kind: Entry::File,
        what: What::Made,
        bytes: Some(3),
        before: None,
        after: Some(Sha::of(b"one")),
    }
}

/// The line's object, and the bytes it takes as the gate's message carries it.
fn read(changes: &Changes) -> (Value, usize) {
    let line = line("0123456789abcdef", changes).unwrap();
    let line = std::str::from_utf8(line.bytes()).unwrap();
    let object = line
        .strip_prefix("{\"files\":")
        .and_then(|rest| rest.strip_suffix("}\n"))
        .unwrap();
    let carried = serde_json::to_string(object).unwrap().len();
    (serde_json::from_str(object).unwrap(), carried)
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// **1,000 changes give `left_out` and the digest of all**, in a line within
/// its bound as the message carries it. The digest's text is written out here
/// as the contract states it. Perturbations: digest the entries kept alone;
/// judge the line by its raw bytes.
#[test]
fn a_thousand_changes_are_cut_and_all_digested() {
    let changes = Changes {
        list: (0..1000)
            .map(|n| made(format!("f{n:04}").as_bytes()))
            .collect(),
        unread: 7,
        cut: None,
    };
    let (object, carried) = read(&changes);
    let after = hex(b"one");
    let all: String = (0..1000)
        .map(|n| format!("made\tfile\t3\t-\t{after}\tf{n:04}\n"))
        .collect();
    assert_eq!(object["digest"], hex(all.as_bytes()));
    assert_eq!(object["count"], 1000);
    assert_eq!(object["unread"], 7);
    let kept = object["files"].as_array().unwrap().len();
    assert!((150..1000).contains(&kept), "{kept}");
    assert_eq!(object["left_out"], 1000 - kept);
    assert_eq!(object["files"][0]["path"], "f0000");
    // Within the bound, and no entry would still have fit.
    assert!(carried <= 60_000, "{carried}");
    assert!(carried + 200 > 60_000, "{carried}");
}

/// **A path that is not text is spelled `%XX`**, as in a list, a quote and a
/// backslash are JSON's to escape, and each member stands as the contract
/// names it. Perturbation: carry the path's bytes lossily.
#[test]
fn a_path_that_is_not_text_and_the_entrys_members() {
    let changes = Changes {
        list: vec![
            made(b"q\"b\\"),
            Change {
                path: b"\xff\n ".to_vec(),
                kind: Entry::Folder,
                what: What::Removed,
                bytes: None,
                before: None,
                after: None,
            },
        ],
        unread: 0,
        cut: None,
    };
    let (object, _) = read(&changes);
    assert_eq!(object["files"][0]["path"], "q\"b\\");
    assert_eq!(
        object["files"][1],
        serde_json::json!({
            "path": "%FF%0A%20", "kind": "folder", "what": "removed",
            "bytes": null, "before": null, "after": null
        })
    );
    assert_eq!(object["left_out"], 0);
}

/// No change is a line all the same, at `count` 0, its digest that of no text.
#[test]
fn no_change_is_a_line_too() {
    let (object, _) = read(&Changes::default());
    assert_eq!(
        object,
        serde_json::json!({
            "id": "0123456789abcdef", "count": 0, "digest": hex(b""),
            "files": [], "left_out": 0, "unread": 0
        })
    );
}
