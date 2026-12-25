use super::*;

/// Perturbation: drop the suffix check and a runner outside `serve/` stands.
#[test]
fn the_runner_must_be_in_its_serve_leaf() {
    assert_eq!(
        runner_of("0::/user.slice/agent.scope/runner/serve\n").unwrap(),
        "/user.slice/agent.scope/runner"
    );
    for text in [
        "0::/user.slice/agent.scope/runner/request\n",
        "0::/user.slice/agent.scope/runner\n",
        "0::/user.slice/agent.scope/runners/serve/x\n",
        "1:name=systemd:/runner/serve\n",
        "",
    ] {
        assert!(runner_of(text).is_err(), "{text:?}");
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
    let scratch = std::env::temp_dir().join(format!("weaver-runner-cg-{}", std::process::id()));
    let runner = scratch.join("a/runner");
    std::fs::create_dir_all(runner.join("request")).unwrap();
    std::fs::write(runner.join("request/cgroup.events"), "populated 0\n").unwrap();
    let own = scratch.join("own");
    std::fs::write(&own, "0::/a/runner/serve\n").unwrap();
    let refused = Cgroup::open(&own, &scratch).err().unwrap();
    std::fs::remove_dir_all(&scratch).unwrap();
    assert!(refused.contains("not on a cgroup2 filesystem"), "{refused}");
}
