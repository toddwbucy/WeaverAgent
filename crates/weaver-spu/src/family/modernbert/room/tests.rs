use super::*;
use crate::devices::tests::Recording;

const MIB: u64 = 1024 * 1024;

/// A folder with a classifier's two files that the judgment reads: a config of
/// 12 heads by 768, 8192 positions, and a weights file whose header names a
/// half-precision tensor of 1000 by 768. Its data is not there.
fn model(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("weaver-room-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"hidden_size":768,"num_attention_heads":12,"intermediate_size":1152,
            "max_position_embeddings":8192}"#,
    )
    .unwrap();
    let header = r#"{"__metadata__":{"format":"pt"},
        "w":{"dtype":"F16","shape":[1000,768],"data_offsets":[0,1536000]}}"#;
    let mut file = (header.len() as u64).to_le_bytes().to_vec();
    file.extend_from_slice(header.as_bytes());
    std::fs::write(dir.join("model.safetensors"), file).unwrap();
    dir
}

const SHAPE: Shape = Shape {
    hidden: 768,
    heads: 12,
    intermediate: 1152,
    positions: 8192,
};

/// The weights as 32-bit floats, the two rotary tables, and no text yet.
const RESIDENT: u64 = 1000 * 768 * 4 + 8192 * 64 * 8;

/// **The load refuses one byte short and stands at the exact edge**, and the
/// refusal says what was needed and what was free.
///
/// Perturbation: leave out the weights, the rotary tables, the working memory
/// or the headroom, count the file's half precision, or judge by the model's
/// limit where the declaration has one, and it fails.
#[test]
fn the_room_is_judged_for_the_longest_text_the_load_takes() {
    let dir = model("edge");
    let judged = |limit, free| {
        judge(
            &dir,
            &DeviceOrdinal(1),
            limit,
            100,
            &Recording::uniform(1, free),
        )
    };
    for (limit, tokens) in [(Some(1024), 1024), (None, 8192)] {
        let needed = RESIDENT + SHAPE.working(tokens) + 100;
        assert_eq!(judged(limit, needed), Ok(tokens));
        assert_eq!(
            judged(limit, needed - 1),
            Err(format!(
                "device 1 has no room for a text of {tokens} tokens: needed {needed} bytes, \
                 free {} of {}",
                needed - 1,
                48u64 << 30
            ))
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A driver that does not answer is no room, and a file that cannot be read
/// refuses before the driver is asked.
///
/// Perturbations: let the header's length count its own eight bytes, and the
/// cut file is read; drop the bound, and the long one is.
#[test]
fn what_cannot_be_read_refuses() {
    let dir = model("unread");
    let mut silent = Recording::uniform(1, u64::MAX);
    silent.memory = vec![None];
    let judge = |query: &Recording| judge(&dir, &DeviceOrdinal(1), None, 0, query);
    assert!(judge(&silent).unwrap_err().contains("did not answer"));
    let ample = Recording::uniform(1, u64::MAX);
    let weights = dir.join("model.safetensors");
    std::fs::write(&weights, u64::MAX.to_le_bytes()).unwrap();
    assert!(judge(&ample).unwrap_err().contains("longer than the file"));
    // A header cut short by one byte, which would fit without the length's own.
    let mut cut = 3u64.to_le_bytes().to_vec();
    cut.extend_from_slice(b"{}");
    std::fs::write(&weights, cut).unwrap();
    assert!(judge(&ample).unwrap_err().contains("longer than the file"));
    // One past the bound, in a file long enough to hold it and laid with no
    // bytes: the refusal comes before the read.
    let past = std::fs::File::create(&weights).unwrap();
    std::io::Write::write_all(&mut &past, &(HEADER_BOUND + 1).to_le_bytes()).unwrap();
    past.set_len(HEADER_BOUND + 9).unwrap();
    assert!(judge(&ample).unwrap_err().contains("past the bound"));
    std::fs::write(&weights, "short").unwrap();
    assert!(judge(&ample).unwrap_err().contains("weights unreadable"));
    std::fs::write(dir.join("config.json"), "{}").unwrap();
    assert!(judge(&ample).unwrap_err().contains("hidden_size"));
    assert!(ample.asked.borrow().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

/// The declaration's limit counts where it stands, the model's own where it
/// does not, and a limit above the model's refuses.
#[test]
fn the_declared_limit_counts_and_the_models_own_otherwise() {
    assert_eq!(bound(None, 8192), Ok(8192));
    assert_eq!(bound(Some(2048), 8192), Ok(2048));
    assert_eq!(bound(Some(8192), 8192), Ok(8192));
    let above = bound(Some(8193), 8192).unwrap_err();
    assert!(above.contains("8193") && above.contains("8192"), "{above}");
    assert!(bound(Some(0), 8192).is_err());
}

/// The figures that were counted on the processor (#1058), each held from
/// below: the need is never less than the engine takes, nor a tenth more.
#[test]
fn the_working_memory_covers_what_was_measured() {
    let wide = Shape {
        hidden: 1024,
        heads: 16,
        intermediate: 2624,
        positions: 8192,
    };
    for (shape, tokens, measured) in [
        (SHAPE, 1024, 282),
        (SHAPE, 2048, 1068),
        (wide, 1024, 372),
        (wide, 2048, 1408),
    ] {
        let counted = shape.working(tokens);
        assert!(
            counted + MIB > measured * MIB && counted < measured * MIB * 11 / 10,
            "{tokens} tokens: {} MiB counted, {measured} measured",
            counted / MIB
        );
    }
    // A number no card has is a refusal and not a wrap.
    assert_eq!(SHAPE.working(u64::MAX), u64::MAX);
}

#[test]
fn the_arguments_are_named_and_a_wrong_one_refuses() {
    let read = |line: &str| Arguments::read(line.split(' ').map(str::to_string));
    let plain = read("/models/scorer 1").unwrap();
    assert_eq!((plain.max_tokens, plain.headroom), (None, HEADROOM_BYTES));
    assert_eq!(
        read("/models/scorer 1 --headroom-bytes 5 --max-tokens 2048").unwrap(),
        Arguments {
            artifact: "/models/scorer".to_string(),
            device: "1".to_string(),
            max_tokens: Some(2048),
            headroom: 5,
        }
    );
    for wrong in [
        "/models/scorer",
        "/models/scorer 1 2048",
        "/models/scorer 1 --max-tokens",
        "/models/scorer 1 --max-tokens many",
        "/models/scorer 1 --max-tokens 1 --max-tokens 2",
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
}
