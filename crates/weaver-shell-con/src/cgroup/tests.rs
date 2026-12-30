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
/// `oom_kill` alone is the count: `oom_group_kill` counts groups.
#[test]
fn the_oom_kill_line_reads_strictly() {
    let events = "low 0\nhigh 0\nmax 9\noom 1\noom_kill 3\noom_group_kill 1\n";
    assert_eq!(oom_kills_of(events), Some(3));
    assert_eq!(oom_kills_of("oom_group_kill 1\n"), None);
    assert_eq!(oom_kills_of("oom_kill many\n"), None);
    assert_eq!(oom_kills_of(""), None);
}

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
