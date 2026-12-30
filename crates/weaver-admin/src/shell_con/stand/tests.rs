use super::*;
use std::path::PathBuf;
use weaver_types::{PythonGrant, ToolName};

fn bounds() -> ResolvedShellConBounds {
    weaver_types::ShellConBounds::resolve(None)
}

/// A grant of `tools`, `run_python`'s member as given.
fn grant(tools: &[&str], python: Option<PythonGrant>) -> ShellConGrant {
    ShellConGrant {
        tools: tools
            .iter()
            .map(|tool| ToolName(tool.to_string()))
            .collect(),
        socket: PathBuf::from("/nonexistent/shell-con.sock"),
        uid: 990,
        python,
        clock_max_seconds: 77,
        answer_bytes: 20_000,
    }
}

fn rendered(grant: &ShellConGrant) -> Vec<String> {
    vector(grant, 980)
        .iter()
        .map(|arg| arg.to_str().unwrap().to_string())
        .collect()
}

/// **The vector is `weaver-shell-con-Spec` section 2's**: the grant's clock,
/// answer bound and tools, the config's four limits and its interpreter, and
/// the agent's uid, and none of the four the start step applies itself. A
/// declared limit reaches it.
///
/// Perturbations: render `--tmp-bytes`, and the list fails; render a limit
/// from another's member, and its value does.
#[test]
fn the_vector_is_the_shell_cons_table() {
    let python = PythonGrant {
        interpreter: PathBuf::from("/opt/x/lib/weaver-shell-con-python/bin/python3.10"),
        tree_sha256: "ab".repeat(32),
        address_space_bytes: 536_870_912,
        processes: 17,
        open_files: 65,
        file_size_bytes: 2_097_152,
    };
    assert_eq!(
        rendered(&grant(&["write_file", "run_python"], Some(python))),
        [
            "--clock-max-seconds",
            "77",
            "--answer-bytes",
            "20000",
            "--tools",
            "write_file,run_python",
            "--python-address-space-bytes",
            "536870912",
            "--python-processes",
            "17",
            "--python-open-files",
            "65",
            "--python-file-size-bytes",
            "2097152",
            "--interpreter",
            "/opt/x/lib/weaver-shell-con-python/bin/python3.10",
            "--agent-uid",
            "980",
        ]
    );
}

/// **Without `run_python` the vector holds none of the config's five
/// options.** Perturbation: render a default limit where the member is
/// absent, and the list is longer.
#[test]
fn a_grant_without_python_renders_no_option_of_it() {
    assert_eq!(
        rendered(&grant(&["write_file"], None)),
        [
            "--clock-max-seconds",
            "77",
            "--answer-bytes",
            "20000",
            "--tools",
            "write_file",
            "--agent-uid",
            "980",
        ]
    );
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
