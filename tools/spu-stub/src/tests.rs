use super::*;

fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        content: vec![ContentBlock::Text {
            text: text.to_string(),
        }],
    }
}

#[test]
fn pattern_byte_i_is_the_pattern_at_i_mod_16() {
    assert_eq!(pattern(0), "");
    assert_eq!(pattern(20), "0123456789abcdef0123");
    let long = pattern(1000);
    assert_eq!(long.len(), 1000);
    for (i, byte) in long.bytes().enumerate() {
        assert_eq!(byte, PATTERN[i % 16], "byte {i}");
    }
}

#[test]
fn the_first_size_followed_by_digits_names_the_count() {
    assert_eq!(named_count("size:1048576", "size:"), Some(1_048_576));
    assert_eq!(named_count("fill size:20 please", "size:"), Some(20));
    assert_eq!(named_count("size: 5 then size:7", "size:"), Some(7));
    assert_eq!(named_count("size:12x34", "size:"), Some(12));
    assert_eq!(named_count("no count here", "size:"), None);
    assert_eq!(named_count("size:", "size:"), None);
    assert_eq!(
        named_count("size:99999999999999999999999", "size:"),
        Some(u64::MAX)
    );
}

#[test]
fn sizes_default_cap_and_share_the_budget() {
    assert_eq!(
        sizes(&[user("hello")]),
        Sizes {
            emission: DEFAULT_EMISSION_BYTES,
            pad: 0
        }
    );
    assert_eq!(sizes(&[]).emission, DEFAULT_EMISSION_BYTES);
    assert_eq!(sizes(&[user("size:1048576")]).emission, 1_048_576);
    assert_eq!(sizes(&[user("size:99999999")]).emission, SIZE_BUDGET);
    assert_eq!(SIZE_BUDGET, 8_126_464);
    let both = sizes(&[user("size:8000000 request:8000000")]);
    assert_eq!(both.emission, 8_000_000);
    assert_eq!(both.pad, SIZE_BUDGET - 8_000_000);
    // The last user message names the sizes, not an earlier one.
    let two = sizes(&[user("size:10"), user("size:30")]);
    assert_eq!(two.emission, 30);
}
