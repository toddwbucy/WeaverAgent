use serde_json::json;

use super::*;

#[test]
fn scanner_detects_decoded_key_aliases_at_every_depth() {
    for bad in [
        r#"{"x":1,"x":2}"#,
        r#"{"outer":[{"x":1,"\u0078":2}]}"#,
        r#"{"raw":{"nested":{"x":1,"x":2}}}"#,
    ] {
        assert!(reject_duplicate_keys(bad).is_err(), "{bad}");
    }
    assert!(reject_duplicate_keys(r#"{"x":{"x":1},"y":{"x":2}}"#).is_ok());
    assert!(reject_duplicate_keys("{} {}").is_err());
}

#[test]
fn digest_constructor_and_decoder_reject_without_normalizing() {
    let valid = "0123456789abcdef".repeat(4);
    assert_eq!(Digest::new(&valid).unwrap().as_str(), valid);
    assert_eq!(
        serde_json::to_string(&Digest::new(&valid).unwrap()).unwrap(),
        format!("\"{valid}\"")
    );
    for invalid in [
        String::new(),
        "a".repeat(63),
        "a".repeat(65),
        "A".repeat(64),
        "g".repeat(64),
        format!(" {}", "a".repeat(63)),
    ] {
        assert!(Digest::new(&invalid).is_err());
        assert!(serde_json::from_str::<Digest>(&serde_json::to_string(&invalid).unwrap()).is_err());
    }
    assert!(serde_json::from_str::<Digest>("null").is_err());
}

/// A member that must stand, and may be null.
fn named_option<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(from)
}

fn read(value: &serde_json::Value) -> Result<RenamedCarrier, serde_json::Error> {
    serde_json::from_str(&value.to_string())
}

crate::strict::closed_object! {
    /// Test the supported container spelling with a field which actually changes.
    #[derive(Debug, PartialEq, Serialize)]
    #[serde(rename_all = "kebab-case")]
    struct RenamedCarrier {
        exact_value: String,
        #[serde(deserialize_with = "named_option")]
        prior_value: Option<String>,
    }
}

#[test]
fn closed_object_container_rename_is_shared_by_writer_and_named_map_reader() {
    let value = json!({"exact-value":"retained", "prior-value":null});
    assert_eq!(serde_json::to_value(read(&value).unwrap()).unwrap(), value);
    for bad in [
        json!({"exact_value":"retained", "prior_value":null}),
        json!({"exact-value":"retained"}),
        json!({"exact-value":"retained", "prior-value":null, "extra":1}),
        json!(["retained", null]),
    ] {
        assert!(read(&bad).is_err(), "{bad}");
        assert!(
            serde_json::from_value::<RenamedCarrier>(bad.clone()).is_err(),
            "{bad}"
        );
    }
    assert!(
        serde_json::from_str::<RenamedCarrier>(
            r#"{"exact-value":"a","exact-value":"b","prior-value":null}"#
        )
        .is_err()
    );
    let held = json!({"exact-value":"retained", "prior-value":"previous"});
    assert_eq!(serde_json::to_value(read(&held).unwrap()).unwrap(), held);
}
