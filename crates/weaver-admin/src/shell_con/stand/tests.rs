use super::*;
use std::path::PathBuf;
use weaver_types::{PythonGrant, ToolName};

/// A grant of `tools`, `run_python`'s member as given.
fn grant(tools: &[&str], python: Option<PythonGrant>) -> ShellConGrant {
    ShellConGrant {
        bash: None,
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
    vector(grant, 980, 20_000_000_000)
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
            "--store-bytes",
            "20000000000",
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
            "--store-bytes",
            "20000000000",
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

/// **The folder's tmpfs data** (Spec section 6): `folder-bytes` as its
/// size, `folder-files` and one inode, mode `0700`, the account's two ids
/// and `noswap`. No instrument here mounts it, since the kernel takes
/// `noswap` from real root alone, so its bytes are what is tested.
///
/// Perturbations: drop `noswap`, the added inode or either id, or swap the
/// ids, and the string differs.
#[test]
fn the_folders_tmpfs_data_is_bounded_owned_and_never_swapped() {
    assert_eq!(
        work_data(4_294_967_296, 100_000, 981, 982),
        "size=4294967296,nr_inodes=100001,mode=0700,uid=981,gid=982,noswap"
    );
}

/// **The readiness line is judged whole** (contract section 8.4,
/// `weaver-shell-con-Spec` section 4): `ready` stands, each of the eleven words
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
    assert_eq!(WORDS.len(), 11);
    assert_eq!(
        judge_line(b"store"),
        Readiness::Word("store", "shell-con's store")
    );
    let order: Vec<&str> = WORDS.iter().map(|(word, _)| *word).collect();
    assert_eq!(order[7..10], ["folder", "store", "domain"]);
    assert!(said(&Readiness::Word("bind", "shell-con's socket")).contains("bind"));
    assert!(said(&Readiness::Exited(Some(2))).contains("status 2"));
    assert!(said(&Readiness::Bound).contains("30 seconds"));
}
