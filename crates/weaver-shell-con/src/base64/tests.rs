use super::*;

#[test]
fn encode_and_decode_round_trip_every_length() {
    let data: Vec<u8> = (0..=255u8).collect();
    for len in 0..64 {
        let text = encode(&data[..len]);
        assert_eq!(text.len(), len.div_ceil(3) * 4);
        assert_eq!(decode(&text).as_deref(), Some(&data[..len]));
        assert!(decoded_at_most(text.len()) >= len);
    }
    assert_eq!(encode(b"print(1)\n"), "cHJpbnQoMSkK");
}

/// Perturbation: accept a set bit no octet fills and the second spelling of
/// "A" decodes.
#[test]
fn the_decode_is_strict() {
    for bad in [
        "A", "AA", "AAA", "AA=A", "A===", "AB==AAAA", "QR==", "QUJ=", "QU!=", "QUI ",
    ] {
        assert_eq!(decode(bad), None, "{bad:?}");
    }
    assert_eq!(decode("QQ==").as_deref(), Some(&b"A"[..]));
    assert_eq!(decode("QUI=").as_deref(), Some(&b"AB"[..]));
}
