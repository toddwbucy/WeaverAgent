use super::*;
use std::path::PathBuf;

fn bounds() -> ResolvedShellConBounds {
    weaver_types::ShellConBounds::resolve(None)
}

/// **The vector is `weaver-shell-con-Spec` section 2's**: the eight bounds the
/// shell-con applies, each once as `--flag value` in decimal, then the
/// interpreter and the agent's uid, and none of the four the start step
/// applies itself.
///
/// Perturbation: render `--tmp-bytes`, and the flag list fails; drop
/// `--agent-uid`, and the length fails.
#[test]
fn the_vector_is_the_shell_cons_table() {
    let interpreter = PathBuf::from("/opt/x/lib/weaver-shell-con-python/bin/python3.10");
    let rendered = vector(&bounds(), 20_000, &interpreter, 980);
    let rendered: Vec<String> = rendered
        .iter()
        .map(|arg| arg.to_str().unwrap().to_string())
        .collect();
    assert_eq!(rendered.len(), 20);
    let flags: Vec<&str> = rendered.iter().step_by(2).map(String::as_str).collect();
    assert_eq!(
        flags,
        [
            "--code-bytes",
            "--file-bytes",
            "--clock-max-seconds",
            "--address-space-bytes",
            "--processes",
            "--open-files",
            "--file-size-bytes",
            "--answer-bytes",
            "--interpreter",
            "--agent-uid",
        ]
    );
    let b = bounds();
    let values: Vec<&str> = rendered
        .iter()
        .skip(1)
        .step_by(2)
        .map(String::as_str)
        .collect();
    assert_eq!(
        values,
        [
            b.code_bytes.to_string().as_str(),
            &b.file_bytes.to_string(),
            &b.clock_max_seconds.to_string(),
            &b.address_space_bytes.to_string(),
            &b.processes.to_string(),
            &b.open_files.to_string(),
            &b.file_size_bytes.to_string(),
            "20000",
            interpreter.to_str().unwrap(),
            "980",
        ]
    );
    for value in &values[..8] {
        assert!(
            value.bytes().all(|byte| byte.is_ascii_digit()) && !value.starts_with('0'),
            "{value}"
        );
    }
}

/// **A declared bound reaches the vector, a default where the key is
/// absent** (Spec section 6, item 3).
///
/// Perturbation: render the defaults whatever is declared, and the declared
/// clock is lost.
#[test]
fn a_declared_bound_reaches_the_vector() {
    let declared = weaver_types::ShellConBounds {
        clock_max_seconds: Some(77),
        ..Default::default()
    };
    let rendered = vector(
        &weaver_types::ShellConBounds::resolve(Some(&declared)),
        16_384,
        Path::new("/i"),
        1,
    );
    let at = rendered
        .iter()
        .position(|arg| arg == "--clock-max-seconds")
        .unwrap();
    assert_eq!(rendered[at + 1], "77");
}

/// **The namespace's tmpfs data** (contract section 8.1, step 2.5): its
/// size, `nr_inodes=65536` and mode `1777`.
#[test]
fn the_tmpfs_data_carries_size_inodes_and_mode() {
    assert_eq!(
        tmpfs_data(1_073_741_824),
        "size=1073741824,nr_inodes=65536,mode=1777"
    );
}

/// **The folder's limits are the declaration's in the kernel's units**
/// (Spec section 9): bytes rounded down to the granule, never above the
/// bound, counted in 512-byte blocks; files as declared.
///
/// Perturbation: round up, and the odd bound's limit exceeds it.
#[test]
fn the_folder_limits_round_bytes_down_to_blocks() {
    let mut b = bounds();
    b.folder_bytes = 67_108_864 + 4095;
    b.folder_files = 1000;
    let set = limits(&b, 4096);
    assert_eq!(set.blocks, 67_108_864 / 512);
    assert!(set.blocks * QUOTA_BLOCK <= b.folder_bytes);
    assert_eq!(set.files, 1000);
    assert_eq!(limits(&b, 1024).blocks, (67_108_864 + 3072) / 512);
    assert_eq!(limits(&bounds(), 4096).blocks, bounds().folder_bytes / 512);
}

/// **The granule is the drive's block, at least 1024 bytes** (Spec section
/// 9): a drive of 512-byte blocks still has ext4's quota file's 1024; a
/// block size that is not a power of two of at least 512 refuses.
///
/// Perturbation: drop the 1024 floor, and the 512-byte drive's granule is
/// 512.
#[test]
fn the_granule_is_the_drives_block_and_at_least_1024() {
    assert_eq!(granule(512), Ok(1024));
    assert_eq!(granule(1024), Ok(1024));
    assert_eq!(granule(4096), Ok(4096));
    assert_eq!(granule(65_536), Ok(65_536));
    for odd in [0, 256, 1000, 3072] {
        let why = granule(odd).unwrap_err();
        assert!(why.contains(&format!("block size of {odd} ")), "{why}");
    }
}

/// **The readiness line is judged whole** (contract section 8.4,
/// `weaver-shell-con-Spec` section 4): `ready` stands, each of the ten words
/// names its check, and anything else, a word with a space or `ready`
/// misspelled, is out of shape.
///
/// Perturbation: judge by prefix, and `readyx` stands.
#[test]
fn the_readiness_line_is_judged_whole() {
    assert_eq!(judge_line(b"ready"), Readiness::Ready);
    for (word, names) in WORDS {
        assert_eq!(judge_line(word.as_bytes()), Readiness::Word(word, names));
    }
    for line in [
        &b"readyx"[..],
        b"ready ",
        b" ready",
        b"READY",
        b"",
        b"vector2",
        b"stopping",
    ] {
        assert_eq!(judge_line(line), Readiness::OutOfShape, "{line:?}");
    }
    assert_eq!(WORDS.len(), 10);
    assert!(said(&Readiness::Word("bind", "shell-con's socket")).contains("bind"));
    assert!(said(&Readiness::Exited(Some(2))).contains("status 2"));
    assert!(said(&Readiness::Bound).contains("30 seconds"));
}
