use super::*;

const ID: &str = "0000000000000001";

fn line() -> String {
    let sha = "a".repeat(64);
    format!(
        "{{\"id\":\"{ID}\",\"count\":3,\"digest\":\"{sha}\",\"files\":[\
         {{\"path\":\"a%20b\",\"kind\":\"file\",\"what\":\"changed\",\"bytes\":2,\"before\":\"{sha}\",\"after\":\"{sha}\"}},\
         {{\"path\":\"out\",\"kind\":\"folder\",\"what\":\"made\",\"bytes\":null,\"before\":null,\"after\":null}}],\
         \"left_out\":1,\"unread\":4}}"
    )
}

/// The contract's line is read whole, and written again with the same members.
#[test]
fn a_list_of_the_contracts_shape_is_read_whole() {
    let list = read(&line(), ID).expect("a list");
    let said: serde_json::Value = serde_json::from_str(&line()).unwrap();
    assert_eq!(serde_json::to_value(&list).unwrap(), said);
}

/// **A text of another shape is no list.** Perturbations: take each check out,
/// and its case is read.
#[test]
fn a_text_of_another_shape_is_no_list() {
    let sha = "a".repeat(64);
    for (case, from, to) in [
        ("another id", ID, "0000000000000002"),
        ("a member more", "\"unread\":4", "\"unread\":4,\"note\":1"),
        ("a member less", ",\"unread\":4", ""),
        ("a null member absent", "\"bytes\":null,", ""),
        ("a kind not named", "\"folder\"", "\"socket\""),
        ("a what not named", "\"made\"", "\"moved\""),
        (
            "a count that is not the entries'",
            "\"count\":3",
            "\"count\":2",
        ),
        (
            "a digest that is no sha",
            &format!("\"digest\":\"{sha}\""),
            "\"digest\":\"aa\"",
        ),
        (
            "a before that is no sha",
            &format!("\"before\":\"{sha}\""),
            "\"before\":\"A\"",
        ),
        ("a path with a space", "a%20b", "a b"),
        ("an empty path", "\"out\"", "\"\""),
    ] {
        let text = line().replacen(from, to, 1);
        assert_ne!(text, line(), "{case}");
        assert!(read(&text, ID).is_none(), "{case}: {text}");
    }
    assert!(read("not an object", ID).is_none());
}
