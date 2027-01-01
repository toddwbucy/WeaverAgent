use super::*;

/// **What one end writes the other reads**, and the frame comes back as it
/// was. A number inside an answer or a string is no number of the frame.
#[test]
fn a_frames_number_is_its_last_member() {
    for frame in [
        r#"{"ask":{"shape":{}}}"#,
        r#"{"answer":{"query":{"rows":[]},"origin":"external"}}"#,
    ] {
        for ordinal in [1, u64::MAX] {
            let sent = with_ordinal(&format!("{frame}\n"), ordinal);
            assert!(sent.len() <= frame.len() + 1 + ORDINAL_BYTES);
            assert!(serde_json::from_str::<serde_json::Value>(&sent).is_ok());
            let line = sent.strip_suffix('\n').expect("one line");
            assert_eq!(split_ordinal(line), Some((ordinal, frame.to_string())));
        }
    }
    for other in [
        r#"{"answer":{"behind":{"changes":{},"ordinal":4}}}"#,
        r#"{"answer":{"read":{"value":",\"ordinal\":4"}}}"#,
        r#"{"answer":{"shape":{}},"ordinal":"4"}"#,
        r#"{"answer":{"shape":{}},"ordinal":04}"#,
        r#"{"answer":{"shape":{}},"ordinal":-4}"#,
        r#"{"answer":{"shape":{}}}"#,
    ] {
        assert_eq!(split_ordinal(other), None, "{other}");
    }
}
