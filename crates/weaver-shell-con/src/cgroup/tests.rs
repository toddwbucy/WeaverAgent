use super::*;

/// Perturbation: drop the suffix check and a shell-con outside `serve/` stands.
#[test]
fn the_shell_con_must_be_in_its_serve_leaf() {
    assert_eq!(
        shell_con_of("0::/user.slice/agent.scope/shell-con/serve\n").unwrap(),
        "/user.slice/agent.scope/shell-con"
    );
    for text in [
        "0::/user.slice/agent.scope/shell-con/request\n",
        "0::/user.slice/agent.scope/shell-con\n",
        "0::/user.slice/agent.scope/shell-cons/serve/x\n",
        "1:name=systemd:/shell-con/serve\n",
        "",
    ] {
        assert!(shell_con_of(text).is_err(), "{text:?}");
    }
}

#[test]
fn the_populated_line_reads_strictly() {
    assert_eq!(populated_of("populated 0\nfrozen 0\n"), Some(false));
    assert_eq!(populated_of("populated 1\nfrozen 0\n"), Some(true));
    assert_eq!(populated_of("populated 2\n"), None);
    assert_eq!(populated_of("frozen 0\n"), None);
}

/// A plain folder holding the files of a cgroup's names is no cgroup.
#[test]
fn a_plain_folder_is_no_cgroup() {
    let scratch = std::env::temp_dir().join(format!("weaver-shell-con-cg-{}", std::process::id()));
    let shell_con = scratch.join("a/shell-con");
    std::fs::create_dir_all(shell_con.join("request")).unwrap();
    std::fs::write(shell_con.join("request/cgroup.events"), "populated 0\n").unwrap();
    let own = scratch.join("own");
    std::fs::write(&own, "0::/a/shell-con/serve\n").unwrap();
    let refused = Cgroup::open(&own, &scratch).err().unwrap();
    std::fs::remove_dir_all(&scratch).unwrap();
    assert!(refused.contains("not on a cgroup2 filesystem"), "{refused}");
}
