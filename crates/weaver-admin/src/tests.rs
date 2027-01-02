use super::*;

/// **`state.log` is root's and the member's group** (#99 area 2, K12):
/// verify-load and update-stack read it as the member, and a log
/// `root:root` reads empty to them. Perturbation: answer root's group
/// and this fails.
/// **The territory's two groups are two, and neither is gid 0** (#99
/// area 2, H2). Perturbation: drop either half of the comparison and
/// this fails.
#[test]
fn the_territory_groups_are_two_and_not_roots() {
    let groups = |access, state| TerritoryGroups { access, state }.distinct();
    assert!(groups(1001, 1002).is_ok());
    assert!(groups(1001, 1001).is_err(), "one gid for both refuses");
    assert!(groups(0, 1002).is_err(), "an access group of gid 0 refuses");
    assert!(groups(1001, 0).is_err(), "a state group of gid 0 refuses");
}

#[test]
fn the_state_log_is_grouped_to_the_member() {
    let member = inventory::MemberAccount {
        uid: 4242,
        gid: 4343,
    };
    assert_eq!(state_log_owner(member), (0, 4343));
}

/// **The cause is the uid sudo reports, parsed strictly**, per
/// `weaver-admin-Spec` section 2: absent is a root shell and uid 0, a
/// decimal uid is that uid, and anything else refuses `Malformed` rather
/// than falling back. Perturbation: answer uid 0 for a value that does
/// not parse and the malformed cases record a cause nobody gave.
#[test]
fn the_cause_is_sudo_uid_parsed_strictly() {
    use std::ffi::OsStr;
    assert_eq!(cause_from(None), Ok(weaver_types::Cause { uid: 0 }));
    assert_eq!(
        cause_from(Some(OsStr::new("1000"))),
        Ok(weaver_types::Cause { uid: 1000 })
    );
    assert_eq!(
        cause_from(Some(OsStr::new("0"))),
        Ok(weaver_types::Cause { uid: 0 })
    );
    for malformed in [
        "",
        "-1",
        "+5",
        " 1000",
        "1000 ",
        "01000",
        "1e3",
        "4294967296",
        "x",
    ] {
        assert_eq!(
            cause_from(Some(OsStr::new(malformed))),
            Err(LifecycleRefusal::Malformed),
            "{malformed:?} refuses"
        );
    }
}

/// Spawn `readlink` over the named child descriptors with the given
/// pre-exec arming, and return what each resolved to - the socket's
/// inode identity, or an empty string where the number held nothing.
/// Identity rather than existence, because a child's own bookkeeping
/// can land a descriptor on a number this test is watching.
fn probe_child_fds<F>(arming: F, numbers: &[i32]) -> Vec<String>
where
    F: FnMut() -> std::io::Result<()> + Send + Sync + 'static,
{
    let mut probe = std::process::Command::new("/usr/bin/readlink");
    for number in numbers {
        probe.arg(format!("/proc/self/fd/{number}"));
    }
    probe
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    unsafe {
        use std::os::unix::process::CommandExt;
        probe.pre_exec(arming);
    }
    let held = probe.output().expect("the probe runs");
    std::str::from_utf8(&held.stdout)
        .expect("fd targets are ascii")
        .lines()
        .map(str::to_string)
        .collect()
}

/// This process's own reading of a descriptor's identity, the string
/// the child's probe must match for the same open file description.
fn own_fd_identity(raw: i32) -> String {
    std::fs::read_link(format!("/proc/self/fd/{raw}"))
        .expect("own descriptor resolves")
        .to_string_lossy()
        .into_owned()
}

/// **The third walk's enumerate half, on the real arming path**, per
/// `weaver-admin-Spec` section 10 as amended 2026-08-26: spawn a
/// subprocess with the member's spawn arming, enumerate its descriptors,
/// and confirm none of this process's crossed but the one the spawn
/// deliberately arms. Two layouts, because the arming has two paths:
/// the ordinary one, the end above the target and `dup2` moving it, and
/// the equal-number corner, the end already at three with close-on-exec
/// set, where `dup2` is a no-op and the unconditional flag clear is the
/// whole repair, per `weaver-coordinator-Spec` section 2.2.
///
/// Perturbation: remove the flag clear from `arm_member_end` and the
/// corner layout fails, the armed number closing at exec. Remove the
/// `dup2` and the ordinary layout fails.
#[test]
fn the_spawn_arms_the_gift_and_nothing_else_crosses() {
    // Layout one, ordinary: the end relocated above the child's own
    // low numbers, so the listing below cannot alias it.
    let (harness_end, member_end) = nix::sys::socket::socketpair(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::Stream,
        None,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
    )
    .expect("the pair");
    let relocate = |end: std::os::fd::OwnedFd| -> std::os::fd::OwnedFd {
        let raw =
            nix::fcntl::fcntl(&end, nix::fcntl::FcntlArg::F_DUPFD_CLOEXEC(16)).expect("relocates");
        // SAFETY: a fresh descriptor this process owns, adopted once,
        // the low original dropping with `end`.
        unsafe {
            use std::os::fd::FromRawFd;
            std::os::fd::OwnedFd::from_raw_fd(raw)
        }
    };
    let harness_end = relocate(harness_end);
    let member_end = relocate(member_end);
    let harness_raw = {
        use std::os::fd::AsRawFd;
        harness_end.as_raw_fd()
    };
    let member_raw = {
        use std::os::fd::AsRawFd;
        member_end.as_raw_fd()
    };
    let member_identity = own_fd_identity(member_raw);
    let listed = probe_child_fds(move || arm_member_end(member_raw), &[3, harness_raw]);
    assert_eq!(
        listed.first().map(String::as_str),
        Some(member_identity.as_str()),
        "the gift stands at the fixed number as the member's own end: {listed:?}"
    );
    assert_eq!(
        listed.len(),
        1,
        "this process's other end did not cross: {listed:?}"
    );
    drop(harness_end);
    drop(member_end);

    // Layout two, the corner: the end seated at the target with the
    // flag set before the arming runs, so `dup2` is a no-op and only
    // the unconditional clear keeps the gift alive across exec.
    let (own_end, corner_end) = nix::sys::socket::socketpair(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::Stream,
        None,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
    )
    .expect("the corner pair");
    let corner_raw = {
        use std::os::fd::AsRawFd;
        corner_end.as_raw_fd()
    };
    let corner_identity = own_fd_identity(corner_raw);
    let listed = probe_child_fds(
        move || {
            // Seat the end at three with close-on-exec set, which is
            // the layout an unlucky descriptor table hands the real
            // spawn.
            if unsafe { nix::libc::dup2(corner_raw, 3) } < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if unsafe { nix::libc::fcntl(3, nix::libc::F_SETFD, nix::libc::FD_CLOEXEC) } < 0 {
                return Err(std::io::Error::last_os_error());
            }
            arm_member_end(3)
        },
        &[3],
    );
    assert_eq!(
        listed.first().map(String::as_str),
        Some(corner_identity.as_str()),
        "the corner's gift survives exec on the flag clear alone: {listed:?}"
    );
    drop(own_end);
    drop(corner_end);
}

/// **The vector this crate composes, in both directions**, per
/// `weaver-admin-Spec` section 6 as ruled 2026-08-26: a serving
/// inventory puts one value on it and a diagnostic inventory puts two,
/// the preload path the territory with a fixed leaf. Two watches rather
/// than one, because one would not fail on both directions.
///
/// Perturbation: make the arm that appends the preload path
/// unconditional and the serving half fails on a load carrying two.
/// Remove the arm and the diagnostic half fails on a load carrying one.
#[test]
fn the_vector_follows_the_kind_in_both_directions() {
    let territory = std::path::Path::new("/dbpool/agents/alpha/state");
    let serving_binding = weaver_types::EnterBinding::Serving {
        gate_instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: Default::default(),
                allowed_gids: Default::default(),
                denied_uids: Default::default(),
            },
        },
        shell: None,
        shell_con: None,
        turn_tool_seconds: 180,
    };
    let serving = member_vector(territory, &serving_binding);
    assert_eq!(
        serving.len(),
        1,
        "a serving load carries the territory alone"
    );
    assert_eq!(serving[0], territory.as_os_str());
    let diagnostic = member_vector(territory, &weaver_types::EnterBinding::Diagnostic);
    assert_eq!(
        diagnostic.len(),
        2,
        "a diagnostic load carries the preload path"
    );
    assert_eq!(diagnostic[0], territory.as_os_str());
    assert_eq!(
        diagnostic[1],
        territory.join("preload.sock").into_os_string(),
        "the territory with the fixed leaf, no invocation input composing it"
    );
    // **A serving load that elects a restore names no door**, per Spec
    // section 6 as of A3.2: it restores through descriptor 4, so the
    // vector is the territory alone whatever the lineage.
    assert_eq!(member_vector(territory, &serving_binding).len(), 1);
}

/// **The stack names the binaries this crate started and handed the
/// worker**, per `weaver-admin-coordinator-contract` section 3 and Spec
/// section 9: the worker on every load, the member only where it stood, and
/// the root's SPU and the gate always.
///
/// Perturbations, each failing an assertion here: name the member whatever
/// stood; leave the SPU out; leave the gate out.
#[test]
fn the_stack_names_what_was_started_and_handed() {
    let config = unread_config();
    let without = stack_digests(&config, false, None);
    let names: Vec<&str> = without.keys().map(String::as_str).collect();
    assert_eq!(names, ["custom-spu", "weaver-gate", "worker"]);
    let with = stack_digests(&config, true, None);
    assert_eq!(
        with.len(),
        4,
        "the worker, the member, the SPU and the gate"
    );
    assert!(with.contains_key("weaver-state"));
    // The classify arm's binary is named where it is handed.
    // Perturbation: drop it from the set and the key is absent.
    let classified = stack_digests(
        &config,
        false,
        Some(std::path::Path::new("/nonexistent/bin/weaver-spu-classify")),
    );
    assert!(classified.contains_key("weaver-spu-classify"));
}

/// **The vector carries the root's values and nothing composed from the
/// invocation's input**, per Spec
/// section 6: the socket, the SPU the root names and the gate, the gate's
/// socket in its door, then each named flag only where its value stands.
/// Perturbation: substitute a fixed SPU path in `worker_arguments` and the
/// first assertion fails; emit `--classify-binary` or the loop's two flags
/// unconditionally and the bare vector carries them; name the gate's socket
/// beside the coordination socket and the bare vector differs.
#[test]
fn the_roots_spu_reaches_the_vector() {
    let config = unread_config();
    let socket = config.coordination_socket();
    let gate_socket = config.gate_socket();
    assert_eq!(
        gate_socket,
        std::path::PathBuf::from("/nonexistent/weaver.run/alpha/gate/gate.sock"),
        "the gate's socket stands in its door under the run directory"
    );
    let bare = start::worker_arguments(
        &socket,
        &config.spu,
        &config.gate,
        &gate_socket,
        None,
        None,
        None,
    );
    assert_eq!(
        bare,
        vec![
            socket.display().to_string(),
            "/nonexistent/alternate/custom-spu".to_string(),
            "/nonexistent/bin/weaver-gate".to_string(),
            "--gate-socket".to_string(),
            "/nonexistent/weaver.run/alpha/gate/gate.sock".to_string(),
        ]
    );
    let full = start::worker_arguments(
        &socket,
        &config.spu,
        &config.gate,
        &gate_socket,
        Some("4096"),
        Some(std::path::Path::new("/opt/weaver/bin/weaver-spu-classify")),
        Some((
            std::path::Path::new("/opt/weaver/bin/weaver-loop-launch"),
            std::path::Path::new("/opt/weaver/lib/weaver-loop/grant"),
        )),
    );
    for (flag, value) in [
        ("--headroom-bytes", "4096"),
        ("--classify-binary", "/opt/weaver/bin/weaver-spu-classify"),
        ("--loop-launcher", "/opt/weaver/bin/weaver-loop-launch"),
        ("--loop-grant", "/opt/weaver/lib/weaver-loop/grant"),
    ] {
        let at = full.iter().position(|a| a == flag).expect(flag);
        assert_eq!(full[at + 1], value);
    }
}

/// **The loop's launcher stands beside the worker and its grant file in the
/// runner's folder the stack lays** (section 6): `<prefix>/bin/worker` gives
/// `<prefix>/bin/weaver-loop-launch` and `<prefix>/lib/weaver-loop/grant`,
/// as `deploy/loop-grant.sh` lays them. Perturbation: derive the grant from
/// the worker's own folder, and the second path differs.
#[test]
fn the_loops_launcher_and_grant_stand_where_the_stack_lays_them() {
    assert_eq!(
        start::loop_launch_beside(std::path::Path::new("/opt/weaver/bin/worker")),
        Some((
            std::path::PathBuf::from("/opt/weaver/bin/weaver-loop-launch"),
            std::path::PathBuf::from("/opt/weaver/lib/weaver-loop/grant"),
        ))
    );
    assert_eq!(
        start::loop_launch_beside(std::path::Path::new("/worker")),
        None
    );
}

/// **Admin hands the loop's paths only where the enter carries a loop**, per
/// `weaver-admin-Spec` section 6: none where it does not, the pair where it
/// does, and a refusal naming the binary where the worker has no prefix.
/// Perturbation: hand the pair whatever the enter carries, or none, and its
/// row fails.
#[test]
fn admin_hands_the_loops_paths_only_where_the_enter_carries_a_loop() {
    let worker = std::path::Path::new("/opt/weaver/bin/worker");
    assert_eq!(start::loop_launch_for(false, worker), Ok(None));
    assert_eq!(
        start::loop_launch_for(true, worker),
        Ok(start::loop_launch_beside(worker))
    );
    assert!(start::loop_launch_for(true, worker).unwrap().is_some());
    let refused =
        start::loop_launch_for(true, std::path::Path::new("/worker")).expect_err("no prefix");
    assert!(refused.contains("/worker"), "{refused}");
    assert_eq!(
        start::loop_launch_for(false, std::path::Path::new("/worker")),
        Ok(None)
    );
}

/// The configuration as `validate`, `load` and `restore` read it: the
/// territory judged, then the declaration read through it and judged
/// where it is read (the #94 survey's S8).
fn load_and_read(
    base: &std::path::Path,
    agent: &str,
    owner: u32,
    access_gid: u32,
) -> Result<ServiceConfig, LifecycleRefusal> {
    let config = load_service_config_at(base, agent, owner, access_gid)?;
    read_declaration(&config)?;
    Ok(config)
}

/// **The Scratch guard removes its root's territory sibling** (#113):
/// `write_root` lays the territory out beside the root, as
/// `<root>.territory`, and a guard that removed only the root left one
/// behind on every run. Perturbation: remove the root alone, and the
/// sibling stays.
#[test]
fn scratch_removes_its_territory_sibling() {
    let path = std::env::temp_dir().join(format!(
        "weaver-admin-scratch-sibling-{}",
        std::process::id()
    ));
    let sibling = path.with_extension("territory");
    {
        let root = crate::scratch::Scratch(path.clone());
        write_root(&root);
        assert!(sibling.is_dir(), "write_root lays the sibling out");
    }
    assert!(!path.exists(), "the root is removed");
    assert!(!sibling.exists(), "the territory sibling is removed");
}

/// The values every root carries, written into a scratch root, with the
/// agent's territory beside it, `<root>.territory`, laid out as the
/// judgment asks with this test's uid in root's place: mode 0710, its
/// `save-points/` 0750, and an empty `agent.toml` 0640. Answers the
/// territory.
fn write_root(root: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(root).unwrap();
    let territory = root.with_extension("territory");
    let _ = std::fs::remove_dir_all(&territory);
    std::fs::create_dir_all(territory.join("save-points")).unwrap();
    std::fs::set_permissions(
        territory.join("save-points"),
        std::fs::Permissions::from_mode(0o750),
    )
    .unwrap();
    std::fs::write(territory.join("agent.toml"), "").unwrap();
    std::fs::set_permissions(
        territory.join("agent.toml"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    std::fs::set_permissions(&territory, std::fs::Permissions::from_mode(0o710)).unwrap();
    let operator = nix::unistd::getuid().as_raw().to_string();
    let territory_path = territory.display().to_string();
    for (name, text) in [
        ("coordination-root", "/run/weaver"),
        ("worker-binary", "/opt/weaver/bin/worker"),
        ("spu-binary", "/opt/weaver/bin/weaver-spu"),
        ("gate-binary", "/opt/weaver/bin/weaver-gate"),
        ("territory", territory_path.as_str()),
        ("operator", operator.as_str()),
    ] {
        std::fs::write(root.join(name), text).unwrap();
    }
    territory
}

/// **A root naming two binaries under one file name fails the read**,
/// before any verb, per Spec section 9, and a sound root reads as this
/// agent's, its declaration beside it. Perturbation: drop the
/// `judge_names` call from the read and the second assertion fails.
#[test]
fn a_root_naming_two_binaries_under_one_name_fails_the_read() {
    // Held by the guard, so its territory sibling goes with it (#113).
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-root-read-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&root);
    write_root(&root);
    let config = load_service_config_from(&root, "alpha").expect("a sound root reads");
    assert_eq!(config.agent, "alpha");
    std::fs::write(root.join("gate-binary"), "/opt/other/worker").unwrap();
    let failure = load_service_config_from(&root, "alpha")
        .err()
        .unwrap_or_default();
    assert!(failure.contains("share the file name"), "{failure:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// **The agent's root is admitted only as a directory root holds that no
/// other principal may write**, per Spec section 9. Judged here against
/// this test's own uid, the one parameter production fixes at root's.
///
/// Perturbations: drop the owner comparison and the first refusal
/// admits; drop the mode test and the group- and world-writable cases
/// admit.
#[test]
fn the_root_is_admitted_only_owned_and_closed() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-root-judge-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    std::fs::create_dir_all(&root).unwrap();
    let mode = |bits| std::fs::set_permissions(&root, std::fs::Permissions::from_mode(bits));
    mode(0o755).unwrap();
    assert_eq!(judge_root(&root, me), Ok(()));
    if me != 0 {
        assert_eq!(
            judge_root(&root, 0),
            Err(LifecycleRefusal::BoundaryUnverified),
            "a root another uid holds"
        );
    }
    for open in [0o775, 0o757, 0o777] {
        mode(open).unwrap();
        assert_eq!(
            judge_root(&root, me),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{open:o} lets another principal write"
        );
    }
    mode(0o755).unwrap();
    assert_eq!(
        judge_root(&base.join("beta"), me),
        Err(LifecycleRefusal::NoSuchAgent),
        "no root is no agent"
    );
    std::fs::write(base.join("gamma"), "a file").unwrap();
    assert_eq!(
        judge_root(&base.join("gamma"), me),
        Err(LifecycleRefusal::NoSuchAgent),
        "a file is not a root"
    );
    std::os::unix::fs::symlink(&root, base.join("delta")).unwrap();
    assert_eq!(
        judge_root(&base.join("delta"), me),
        Err(LifecycleRefusal::NoSuchAgent),
        "a link at the root is not followed"
    );
}

/// **Every directory above the root is closed as the root is**, per Spec
/// section 9: a directory a group or the world may write refuses
/// `BoundaryUnverified` unless it is sticky, and a closed or sticky one
/// admits. Codex on #45, round 9: a writable ancestor let another principal
/// swap the judged root before the reads. Perturbation: drop the
/// `judge_ancestors` call, and the open base reads.
#[test]
fn every_directory_above_the_root_is_closed() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-ancestors-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let base_mode =
        |bits| std::fs::set_permissions(&base, std::fs::Permissions::from_mode(bits)).unwrap();
    for open in [0o775, 0o757, 0o777] {
        base_mode(open);
        assert_eq!(
            load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
            Some(LifecycleRefusal::BoundaryUnverified),
            "a base of mode {open:o} lets another principal swap the root"
        );
    }
    for closed in [0o755, 0o1777] {
        base_mode(closed);
        assert!(
            load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).is_ok(),
            "a base of mode {closed:o} admits"
        );
    }
    // A writable directory two levels up refuses as the parent does.
    let deeper = base.join("deeper");
    write_root(&deeper.join("beta"));
    std::fs::set_permissions(deeper.join("beta"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&deeper, std::fs::Permissions::from_mode(0o755)).unwrap();
    base_mode(0o777);
    assert_eq!(
        load_service_config_at(&deeper, "beta", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a writable grandparent"
    );
    base_mode(0o755);
}

/// **The territory and `save-points/` are grouped by name** (Codex on
/// #94), per Spec section 9: the territory's gid is judged against the
/// state group and `save-points/`'s against the access group, each
/// resolved by name in production and never taken as it stands.
/// The territory stands under this test's own gid and the judgment is
/// given a gid one off, so the case needs no supplementary group and
/// never skips: one off refuses, its own reads. Perturbation: take the
/// territory's gid as it stands again and the one-off case reads.
#[test]
fn a_territory_under_another_group_than_the_access_group_refuses() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let mine = nix::unistd::getegid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-territory-gid-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        load_service_config_at(&base, "alpha", me, mine.wrapping_add(1)).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a territory under another group than the access group refuses"
    );
    let config = load_service_config_at(&base, "alpha", me, mine).expect("its own group reads");
    assert_eq!(config.access_gid, mine);
    // **The territory is the state group's, `save-points/` and the
    // declaration the access group's** (the operator's ruling of
    // 2026-10-08 on #1): judged against two groups apart, the territory
    // under the access group alone refuses. Perturbation: judge the
    // territory against the access group and it reads.
    let apart = TerritoryGroups {
        access: mine,
        state: mine.wrapping_add(1),
    };
    assert_eq!(
        load_service_config_with(&base, "alpha", me, apart).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a territory under the access group rather than the state group refuses"
    );
}

/// **The territory `deploy/create-agent.sh` lays out passes both of
/// admin's judgments of it** (the #94 survey's S1): `judge_territory`,
/// which asks the ruled mode and group, and section 4's denial walk,
/// `agent_can_traverse` on the sink's directory, which asks that the
/// agent's uid cannot pass. At `0711` the two could never both hold, and
/// every load refused. The mode and the group are read from the script's
/// own line, so the script, the judgment and the walk cannot drift apart
/// again. The line is found by its `install -d` and its `"$HOME_DIR"`,
/// whatever runs it (`sudo`, or the script's `root` helper since #583), so
/// the wrapper's name is not part of the pin. Perturbation: lay the
/// territory out, or judge it, at `0711`.
#[test]
fn the_territory_create_agent_lays_out_passes_both_judgments() {
    use std::os::unix::fs::PermissionsExt;
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/create-agent.sh"),
    )
    .unwrap();
    let lines: Vec<&str> = script
        .lines()
        .filter(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            !line.trim_start().starts_with('#')
                && words.windows(2).any(|pair| pair == ["install", "-d"])
                && line.ends_with("\"$HOME_DIR\"")
        })
        .collect();
    let [line] = lines[..] else {
        panic!("create-agent.sh lays the territory out with one install line: {lines:?}");
    };
    let words: Vec<&str> = line.split_whitespace().collect();
    let after = |flag: &str| words[words.iter().position(|w| *w == flag).unwrap() + 1];
    assert_eq!(after("-o"), "root", "{line}");
    assert_eq!(after("-g"), "\"$STATE_GROUP\"", "{line}");
    let mode = u32::from_str_radix(after("-m"), 8).unwrap();
    assert!(
        script.contains("STATE_GROUP=\"$MEMBER_USER\""),
        "the state group is the member's own primary group"
    );
    let me = nix::unistd::getuid().as_raw();
    let mine = nix::unistd::getegid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-laid-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let territory = write_root(&base.join("alpha"));
    std::fs::set_permissions(&territory, std::fs::Permissions::from_mode(mode)).unwrap();
    let groups = TerritoryGroups {
        access: mine,
        state: mine,
    };
    assert!(
        judge_territory(&territory, groups).is_ok(),
        "create-agent's mode {mode:o} passes the territory's judgment"
    );
    // The agent's uid is not the territory's owner and holds neither
    // the state group nor the access group.
    let boundary = inventory::Boundary {
        agent_uid: me.wrapping_add(1),
        admin_uid: me,
        agent_gids: vec![mine.wrapping_add(1)],
        home: territory.clone(),
        territory: territory.clone(),
        member_binary: None,
        member_account: None,
        member_group: None,
    };
    assert!(
        !inventory::agent_can_traverse(&territory, &boundary),
        "create-agent's mode {mode:o} lets the agent's uid pass into the territory"
    );
    assert!(inventory::admin_holds_custody(&territory, &boundary));
}

/// **A territory with no `agent.toml` is no agent, and one
/// that is not a closed regular file refuses**, per Spec section 9: the
/// root's keys standing do not make an agent. Perturbations: drop the
/// declaration check, or judge presence alone, and a case here reads.
#[test]
fn a_territory_without_a_declaration_is_no_agent() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-no-decl-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let declarations = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw())
        .expect("a declared agent reads");
    assert_eq!(config.agent, "alpha");
    assert_eq!(
        config.territory,
        std::fs::canonicalize(&declarations).unwrap()
    );
    std::fs::remove_file(declarations.join("agent.toml")).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::NoSuchAgent),
        "no agent.toml is no agent"
    );
    std::fs::create_dir(declarations.join("agent.toml")).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a directory named agent.toml"
    );
    std::fs::remove_dir(declarations.join("agent.toml")).unwrap();
    std::os::unix::fs::symlink(declarations.join("gone"), declarations.join("agent.toml")).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a link named agent.toml"
    );
}

#[test]
fn a_root_holding_a_retired_key_refuses_by_its_name() {
    // **Nothing of an older layout is read or tolerated** (the operator's
    // ruling of 2026-10-08 on #1): each retired key refuses
    // `ConfigInvalid` naming it, whatever else the root holds, and the
    // force with it. Perturbation: drop `refuse_retired_keys` from the
    // judgment and a root holding one loads.
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-retired-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gid = nix::unistd::getegid().as_raw();
    assert!(load_and_read(&base, "alpha", me, gid).is_ok());
    // A retired name refuses by its name whatever stands there: a file,
    // a directory, a dangling link (#107). Perturbation: judge the
    // entries before the retired names, and the directory and the link
    // refuse `BoundaryUnverified` unnamed.
    for (key, form) in RETIRED_ROOT_KEYS
        .iter()
        .flat_map(|(key, _)| ["directory", "dangling link"].map(|form| (*key, form)))
    {
        let stale = root.join(key);
        if form == "directory" {
            std::fs::create_dir(&stale).unwrap();
        } else {
            std::os::unix::fs::symlink(base.join("nowhere"), &stale).unwrap();
        }
        assert_eq!(
            load_and_read(&base, "alpha", me, gid).err(),
            Some(LifecycleRefusal::ConfigInvalid {
                field: Some(FieldName(key.to_string())),
            }),
            "{key} as a {form} refuses by its name"
        );
        if form == "directory" {
            std::fs::remove_dir(&stale).unwrap();
        } else {
            std::fs::remove_file(&stale).unwrap();
        }
    }
    for (key, _) in RETIRED_ROOT_KEYS {
        let stale = root.join(key);
        std::fs::write(&stale, "/old\n").unwrap();
        std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            load_and_read(&base, "alpha", me, gid).err(),
            Some(LifecycleRefusal::ConfigInvalid {
                field: Some(FieldName(key.to_string())),
            }),
            "{key} refuses by its name"
        );
        assert_eq!(
            load_service_config_judged(
                &base,
                "alpha",
                me,
                Some(TerritoryGroups {
                    access: gid,
                    state: gid
                }),
                true,
                true
            )
            .err(),
            Some(LifecycleRefusal::ConfigInvalid {
                field: Some(FieldName(key.to_string())),
            }),
            "{key} refuses the force too"
        );
        std::fs::remove_file(&stale).unwrap();
    }
    assert!(load_and_read(&base, "alpha", me, gid).is_ok());
}

/// **The territory is root's at mode 0710, its `save-points/` 0750 and
/// its declaration the access group's at 0640, and never a link at its
/// own name**, per Spec section 9 on the operator's rulings of 2026-10-07
/// and 2026-10-08 on #1, with this test's uid in root's place: the `0711`
/// of the first 2026-10-08 ruling refuses now, as does every other mode.
/// Perturbations: test only the write bits and the 0750 territory reads;
/// judge 0711 again and the 0710 territory refuses; drop the save-points
/// judgment and the 0770 one reads; judge the declaration's write bits
/// alone and the 0644 one reads; drop its group comparison and one under
/// another group reads.
#[test]
fn the_territory_is_roots_at_0710_and_never_a_link() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-decl-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).is_ok());
    for open in [0o750, 0o711, 0o700, 0o770, 0o1710] {
        std::fs::set_permissions(&territory, std::fs::Permissions::from_mode(open)).unwrap();
        assert_eq!(
            load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
            Some(LifecycleRefusal::BoundaryUnverified),
            "{open:o} is not the territory's 0710"
        );
    }
    std::fs::set_permissions(&territory, std::fs::Permissions::from_mode(0o710)).unwrap();
    let save_points = territory.join("save-points");
    for open in [0o770, 0o755, 0o700] {
        std::fs::set_permissions(&save_points, std::fs::Permissions::from_mode(open)).unwrap();
        assert_eq!(
            load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
            Some(LifecycleRefusal::BoundaryUnverified),
            "{open:o} is not save-points' 0750"
        );
    }
    std::fs::set_permissions(&save_points, std::fs::Permissions::from_mode(0o750)).unwrap();
    std::fs::rename(&save_points, territory.join("aside")).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "no save-points directory is the provisioning incomplete"
    );
    std::fs::rename(territory.join("aside"), &save_points).unwrap();
    let declaration = territory.join("agent.toml");
    std::fs::set_permissions(&declaration, std::fs::Permissions::from_mode(0o664)).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a declaration the group could write"
    );
    // **Root's and the access group's, 0640 exactly** (the operator's
    // ruling of 2026-10-08 on #1): the territory's passage is the state
    // group's, whose member must not read the declaration, so one any uid
    // could read refuses, and one read by the access group alone reads. Perturbation: judge the write
    // bits alone again and the 0644 declaration reads.
    std::fs::set_permissions(&declaration, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a declaration every uid could read"
    );
    std::fs::set_permissions(&declaration, std::fs::Permissions::from_mode(0o640)).unwrap();
    assert!(load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).is_ok());
    // **Grouped to the access group**: a declaration at 0640 under any
    // other group is read by that group, so it refuses. Set to another
    // of this uid's own groups, and skipped, naming why, where it holds
    // none. Perturbation: drop the group comparison and it reads.
    let mine = nix::unistd::getegid();
    match nix::unistd::getgroups()
        .unwrap_or_default()
        .into_iter()
        .find(|g| *g != mine)
    {
        Some(other) => {
            nix::unistd::chown(&declaration, None, Some(other)).unwrap();
            assert_eq!(
                load_and_read(&base, "alpha", me, mine.as_raw()).err(),
                Some(LifecycleRefusal::BoundaryUnverified),
                "a declaration grouped to another group than the access group"
            );
            nix::unistd::chown(&declaration, None, Some(mine)).unwrap();
        }
        None => eprintln!("skipped the declaration's group case: this uid holds one group"),
    }
    let link = base.join("linked.territory");
    std::os::unix::fs::symlink(&territory, &link).unwrap();
    std::fs::write(root.join("territory"), link.display().to_string()).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a link at the territory's own name"
    );
    // **A link above the territory's name** (#99 area 2, H3): the open
    // follows it and the logs would be made at the canonical path, so
    // a key that is not canonical refuses. Perturbation: drop the
    // canonical comparison and this loads.
    let via = base.join("via");
    std::os::unix::fs::symlink(territory.parent().unwrap(), &via).unwrap();
    let through = via.join(territory.file_name().unwrap());
    std::fs::write(root.join("territory"), through.display().to_string()).unwrap();
    assert_eq!(
        load_and_read(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a territory named through a link above it"
    );
}

/// **`save-points/` is judged for access-control entries as the
/// territory is** (the custody audit's G7): a default entry granting a
/// principal outside the access group read refuses the territory. Skips,
/// naming why, where `setfacl` cannot set the entry. Perturbation: drop
/// the look and the territory reads.
#[test]
fn a_save_points_carrying_an_access_entry_refuses() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-acl-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let save_points = root.with_extension("territory").join("save-points");
    let set = std::process::Command::new("setfacl")
        .args(["-d", "-m", "u:nobody:r"])
        .arg(&save_points)
        .status();
    if !set.is_ok_and(|status| status.success()) {
        eprintln!("SKIP: setfacl could not set a default entry here");
        return;
    }
    assert_eq!(
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "an access-control entry on save-points refuses"
    );
}

/// **The declaration and a log carrying an access entry beyond their mode
/// are refused** (#99 area 2, H5; #107): an entry granting the member read
/// hides under the mask, which still shows 0640. Skips, naming why, where
/// setfacl cannot set the entry. Perturbations: drop the look from
/// `open_declaration` and the declaration reads; from `log::open_append`
/// and the log opens.
#[test]
fn a_declaration_or_a_log_carrying_an_access_entry_refuses() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let gid = nix::unistd::getegid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-file-acl-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let entry = |path: &std::path::Path, args: &[&str]| {
        std::process::Command::new("setfacl")
            .args(args)
            .arg(path)
            .status()
            .is_ok_and(|status| status.success())
    };
    let declaration = territory.join("agent.toml");
    if !entry(&declaration, &["-m", "u:nobody:r"]) {
        eprintln!("SKIP: setfacl could not set an entry here");
        return;
    }
    assert_eq!(
        load_and_read(&base, "alpha", me, gid).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a declaration the member could read through an entry"
    );
    assert!(entry(&declaration, &["-b"]));
    std::fs::set_permissions(&declaration, std::fs::Permissions::from_mode(0o640)).unwrap();
    assert!(
        load_and_read(&base, "alpha", me, gid).is_ok(),
        "and without it it reads"
    );
    let log_path = base.join("worker.log");
    std::fs::write(&log_path, "").unwrap();
    assert!(entry(&log_path, &["-m", "u:nobody:r"]));
    assert!(
        log::open_append(&log_path, None).is_err(),
        "a log the member could read through an entry"
    );
    assert!(entry(&log_path, &["-b"]));
    assert!(
        log::open_append(&log_path, None).is_ok(),
        "and without it it opens"
    );
}

/// **A load with save points still waiting in the room refuses before it
/// selects** (Codex on #94, at ab8acef, and the #99 area 1 review, T2):
/// the load's publication, its gate and its selection run in that order
/// in `publish_then_select`, and a room file the copy cannot publish, its
/// stamp sound and its body not, defers, so the load refuses
/// `BoundaryUnverified` and never reaches the selection; the helper says
/// nothing deferred goes on. Perturbations: drop the gate from
/// `publish_then_select` and the deferred load selects nothing and goes
/// on; ignore the flag in `load_may_select` and the same.
#[test]
fn a_load_with_save_points_waiting_in_the_room_refuses() {
    let (config, report, _base) = territory_with_one_room_file("load-deferred");
    // The room's file keeps its sound stamp and its name, and its body
    // no longer digests to the name: the scan admits it, every copy
    // refuses it, and the publication defers.
    let room = config.territory.join(save_points::ROOM).join(&report.name);
    let mut bytes = std::fs::read(&room).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&room, &bytes).unwrap();
    assert_eq!(
        publish_then_select(&config, &AgentName("alpha".into())).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "the deferred load refuses before it selects"
    );
    assert!(room.exists(), "the file stays for the operator");
    assert_eq!(load_may_select(&config, false), Ok(()));
}

/// **The publication never reads the declaration** (the #94 survey's
/// S8): it runs after a run ended, so a declaration saved unparsable
/// while the run stood must not strand the leave's save point. With
/// `agent.toml` holding no TOML, a sound room file publishes through
/// `publish_from_room`, the entry point the unload and the `save-point`
/// verb call, its test seam standing in only for the account lookup.
/// Perturbation: derive the room through `room_inventory` again and it
/// refuses.
#[test]
fn the_publication_does_not_read_the_declaration() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-no-decl-read-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(territory.join("agent.toml"), "this is [ not toml").unwrap();
    let room = territory.join(save_points::ROOM);
    std::fs::create_dir(&room).unwrap();
    let bytes = save_points::tests::save_point("r-1", 1, 0, 1_000_000_000, b"room");
    let digest = save_points::judge(&bytes).unwrap().digest;
    std::fs::write(room.join(format!("{digest}.save-point")), &bytes).unwrap();
    let config = load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw())
        .expect("the root reads");
    let mine = save_points::Owner {
        uid: me,
        gid: nix::unistd::getgid().as_raw(),
    };
    TEST_PUBLICATION.with(|cell| cell.set(Some((me, mine))));
    let lines =
        publish_from_room(&config, &AgentName("alpha".into()), &[]).expect("the room publishes");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].digest, digest);
    assert!(!room.join(format!("{digest}.save-point")).exists());
}

/// **The root reads no boundary file**, per Spec section 9 on the
/// operator's approval of 2026-12-17: `roles.toml` retired with the trace
/// door, so a root holding none reads, and a stray one, however damaged, is
/// read by nothing. Every value's failure names nothing. Perturbation: read
/// `roles.toml` as a required key again and the first assertion fails.
#[test]
fn the_root_reads_no_boundary_file() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-roles-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!root.join("roles.toml").exists());
    load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw())
        .expect("a root with no boundary file reads");
    std::fs::write(root.join("roles.toml"), "trace-reader = \"x\"\nroles = 1\n").unwrap();
    load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw())
        .expect("a stray boundary file is read by nothing");
    std::fs::remove_file(root.join("spu-binary")).unwrap();
    assert_eq!(
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::ConfigInvalid { field: None }),
        "another value names nothing"
    );
}

/// **Every key is closed as the root is.** A key a group or the world may
/// write, a key that is a link, and a directory inside the root each refuse
/// `BoundaryUnverified`; a root of closed files reads. Codex on #45, round 7:
/// the directory's own mode let a writable key name the program admin runs
/// as root. Perturbation: drop `judge_entries`, and each case reads.
#[test]
fn every_key_of_the_root_is_closed() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-keys-{}", std::process::id())),
    );
    let fresh = || {
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("alpha");
        write_root(&root);
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        for entry in std::fs::read_dir(&root).unwrap() {
            let path = entry.unwrap().path();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        root
    };
    let root = fresh();
    assert!(
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).is_ok(),
        "a closed root reads"
    );
    std::fs::set_permissions(
        root.join("worker-binary"),
        std::fs::Permissions::from_mode(0o666),
    )
    .unwrap();
    assert_eq!(
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a world-writable key"
    );
    let root = fresh();
    std::fs::remove_file(root.join("gate-binary")).unwrap();
    std::fs::write(base.join("elsewhere"), "/opt/weaver/bin/weaver-gate").unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), root.join("gate-binary")).unwrap();
    assert_eq!(
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a key that is a link"
    );
    let root = fresh();
    std::fs::create_dir(root.join("stray")).unwrap();
    assert_eq!(
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a directory inside the root"
    );
}

/// **A malformed name refuses before any path is built from it**, so
/// `.`, `..` and a name carrying `/` never reach the base.
#[test]
fn a_malformed_name_refuses_before_the_base_is_read() {
    for bad in [".", "..", "a/b", "../alpha", "", "al pha"] {
        assert_eq!(
            load_service_config(&AgentName(bad.into()), false, true).err(),
            Some(LifecycleRefusal::NoSuchAgent),
            "{bad:?}"
        );
    }
}

/// **Every path a key names is absolute, and the enter's bound forms a
/// deadline**, per Spec sections 9 and 2: a relative value at each path key
/// fails the read naming the key, as does a `load-bound-seconds` too large
/// to add to the clock. Perturbations: accept a relative path and the
/// root reads with its paths resolved against the working directory;
/// accept any positive count and `u64::MAX` reads, to panic at the
/// enter's wait.
#[test]
fn a_relative_path_or_an_unreachable_bound_fails_the_read() {
    // Held by the guard, so its territory sibling goes with it (#113).
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-relative-{}", std::process::id())),
    );
    let fresh = || {
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        write_root(&root);
    };
    for name in [
        "worker-binary",
        "spu-binary",
        "gate-binary",
        "coordination-root",
        "territory",
        "library-path",
    ] {
        fresh();
        std::fs::write(root.join(name), "relative/path").unwrap();
        let failure = load_service_config_from(&root, "alpha")
            .err()
            .unwrap_or_default();
        assert!(
            failure.contains(name) && failure.contains("not an absolute path"),
            "{name}: {failure:?}"
        );
    }
    fresh();
    std::fs::write(root.join("load-bound-seconds"), u64::MAX.to_string()).unwrap();
    let failure = load_service_config_from(&root, "alpha")
        .err()
        .unwrap_or_default();
    assert!(failure.contains("load-bound-seconds"), "{failure:?}");
    fresh();
    std::fs::write(root.join("load-bound-seconds"), "1800").unwrap();
    assert_eq!(
        load_service_config_from(&root, "alpha").unwrap().load_bound,
        std::time::Duration::from_secs(1800)
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// **An optional value is absent only where nothing stands at its path**,
/// per Spec section 9: at each optional path a directory and bytes that are
/// not UTF-8 and a dangling link fail the read, naming the value, and an
/// absent file leaves the read standing. Perturbations: read every error as
/// absent, as the first form of this loader did, or decide presence by
/// following the link, as the second did, and the failing cases are accepted.
/// `models-root` is read the same way and its failure held for `check-model`
/// alone (`the_models_root_is_the_roots_or_the_default`).
#[test]
fn an_optional_value_that_does_not_read_fails_the_read() {
    // Held by the guard, so its territory sibling goes with it (#113).
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-optional-{}", std::process::id())),
    );
    let fresh = || {
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        write_root(&root);
    };
    for name in ["headroom-bytes", "library-path", "load-bound-seconds"] {
        fresh();
        assert!(
            load_service_config_from(&root, "alpha").is_ok(),
            "{name} absent"
        );
        std::fs::create_dir(root.join(name)).unwrap();
        let failure = load_service_config_from(&root, "alpha")
            .err()
            .unwrap_or_default();
        assert!(failure.contains(name), "{name} as a directory: {failure:?}");
        fresh();
        std::fs::write(root.join(name), [0xff, 0xfe, 0x00]).unwrap();
        let failure = load_service_config_from(&root, "alpha")
            .err()
            .unwrap_or_default();
        assert!(failure.contains(name), "{name} not UTF-8: {failure:?}");
        fresh();
        std::os::unix::fs::symlink(root.join("gone"), root.join(name)).unwrap();
        let failure = load_service_config_from(&root, "alpha")
            .err()
            .unwrap_or_default();
        assert!(
            failure.contains(name),
            "{name} a dangling link: {failure:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// **The root's `models-root` is read raw, and judged by `check-model`
/// alone** (Spec section 9, on the planning seat's ruling of 2026-12-12):
/// the configuration's read keeps what it found, absent, the trimmed text
/// or why it did not read, and fails no verb, so an unload stands whatever
/// the file holds. [`crate::models_root`] then reads absent as
/// `/mnt/weaver/models`, refuses an empty file (as the scripts refuse an
/// empty value) and one that did not read, takes the text in
/// `models_root_refusal`'s shape (no `.`, `..` or empty component, no
/// trailing `/`, not `/`, printable ASCII ending in no space), and refuses
/// a root that is, lies inside or holds a guarded tree, fixed or the
/// configuration's own. Perturbations: keep the singular default, read an
/// empty file as absent, drop the shape's rules or the guard's either
/// direction, or judge at the configuration's read, and a row fails.
#[test]
fn the_models_root_is_the_roots_or_the_default() {
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-models-root-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    write_root(&root);
    let read = || load_service_config_from(&root, "alpha").map(|config| config.models_root);
    assert_eq!(read(), Ok(Ok(None)));
    std::fs::write(root.join("models-root"), "\n").unwrap();
    assert_eq!(read(), Ok(Ok(Some(String::new()))));
    std::fs::write(root.join("models-root"), "/srv/../models\n").unwrap();
    assert_eq!(read(), Ok(Ok(Some("/srv/../models".into()))));
    // A file that does not read, as `an_optional_value_that_does_not_read_fails_the_read`
    // judges every optional value: a directory, bytes not UTF-8, a dangling
    // link. The read stands and holds the failure, and the judgment refuses.
    let unread = |make: &dyn Fn(&std::path::Path)| {
        let _ = std::fs::remove_file(root.join("models-root"));
        let _ = std::fs::remove_dir(root.join("models-root"));
        make(&root.join("models-root"));
        let held = read().unwrap();
        assert!(
            matches!(&held, Err(failure) if failure.contains("models-root")),
            "{held:?}"
        );
        assert!(crate::models_root(&held, &[]).is_err());
    };
    unread(&|path| std::fs::create_dir(path).unwrap());
    unread(&|path| std::fs::write(path, [0xff, 0xfe, 0x00]).unwrap());
    unread(&|path| std::os::unix::fs::symlink(root.join("gone"), path).unwrap());
    let _ = std::fs::remove_dir(root.join("models-root"));
    let _ = std::fs::remove_file(root.join("models-root"));
    let _ = std::fs::remove_dir_all(&root);

    let judge = |text: Option<&str>| crate::models_root(&Ok(text.map(String::from)), &[]);
    assert_eq!(judge(None), Ok(PathBuf::from("/mnt/weaver/models")));
    assert!(crate::models_root(&Err("models-root does not read".into()), &[]).is_err());
    assert!(
        judge(Some(""))
            .unwrap_err()
            .contains("models-root is empty")
    );
    for bad in [
        "",
        "/srv/../models",
        "/srv/./models",
        "/",
        "//",
        "/srv/models/",
        "/srv//models",
        "/srv/models ",
        "/srv/caf\u{e9}",
        "/srv/a\tb",
        "/srv/models/.",
        "/srv/models/..",
        "srv/models",
    ] {
        let failure = judge(Some(bad)).err().unwrap_or_default();
        assert!(failure.contains("models-root"), "{bad:?}: {failure:?}");
    }
    for guarded in [
        "/etc",
        "/etc/weaver/admin/models",
        "/usr/share/models",
        "/boot/m",
        "/proc/self",
        "/sys/m",
        "/dev/shm/m",
        "/run/m",
        "/root/models",
        "/var/lib/weaver/m",
        "/var/lib/weaver-agent/alpha",
        "/var/lib",
        "/var",
        "/mnt/weaver/state/models",
        "/mnt/weaver",
        "/mnt",
    ] {
        let failure = judge(Some(guarded)).err().unwrap_or_default();
        assert!(
            failure.contains("lies inside or holds"),
            "{guarded:?}: {failure:?}"
        );
    }
    let configured = [PathBuf::from("/srv/agents")];
    for (text, refused) in [
        ("/srv/agents/a", true),
        ("/srv", true),
        ("/srv/agents", true),
        ("/srv/models", false),
    ] {
        assert_eq!(
            crate::models_root(&Ok(Some(text.into())), &configured).is_err(),
            refused,
            "{text}"
        );
    }
    for good in [
        "/mnt/weaver/models",
        "/srv/weaver-models",
        "/a",
        "/var/lib/weaver-models",
    ] {
        assert_eq!(judge(Some(good)), Ok(PathBuf::from(good)));
    }
}

/// **The guarded trees a configuration adds** are its admin base, its
/// agents' directory and its coordination root, and one that is `/` guards
/// nothing. Perturbation: keep `/`, and every root refuses.
#[test]
fn the_configured_guarded_trees_are_the_bases() {
    let mut config = unread_config();
    config.root = PathBuf::from("/srv/admin/alpha");
    config.territory = PathBuf::from("/srv/agents/alpha/weaver-alpha");
    config.coordination_root = PathBuf::from("/srv/run");
    assert_eq!(
        config.models_root_guarded(),
        ["/srv/admin", "/srv/agents", "/srv/run"]
            .map(PathBuf::from)
            .to_vec()
    );
    config.root = PathBuf::from("/alpha");
    config.territory = PathBuf::from("/alpha/weaver-alpha");
    config.coordination_root = PathBuf::from("/");
    assert_eq!(config.models_root_guarded(), Vec::<PathBuf>::new());
}

/// A configuration whose values are never read by the arm under test.
/// `dispatch`'s observation arm touches no field, which is what lets this
/// stand without a filesystem.
fn unread_config() -> ServiceConfig {
    ServiceConfig {
        agent: "alpha".into(),
        coordination_root: PathBuf::from("/nonexistent"),
        worker: PathBuf::from("/nonexistent/bin/worker"),
        spu: PathBuf::from("/nonexistent/alternate/custom-spu"),
        gate: PathBuf::from("/nonexistent/bin/weaver-gate"),
        headroom_bytes: None,
        library_path: None,
        shell_binary: None,
        shell_con_binary: None,
        python_interpreter: None,
        load_bound: DEFAULT_LOAD_BOUND,
        models_root: Ok(None),
        required: None,
        driver_folder: "/nonexistent/driver".into(),
        bus: "/nonexistent/bus".into(),
        territory: PathBuf::from("/nonexistent/territory"),
        territory_fd: None,
        save_points: None,
        territory_unjudged: false,
        operator: 1000,
        // The caller's own, the one group a plain account may give a file.
        access_gid: nix::unistd::getegid().as_raw(),
        root: PathBuf::from("/nonexistent/root"),
    }
}

#[test]
fn stop_checks_the_name_before_building_a_path() {
    let config = unread_config();
    for hostile in ["../../etc", "alpha/../beta", "a/b", "..", ""] {
        let refused = dispatch(
            &config,
            surface::Request::Stop(AgentName(hostile.to_string())),
        );
        assert_eq!(
            refused,
            Err(LifecycleRefusal::NoSuchAgent),
            "{hostile:?} is refused before any path is built"
        );
    }
    // And a well-formed name that is not this root's agent is refused by
    // the same check, so what a verb may name has one answer.
    let refused = dispatch(&config, surface::Request::Stop(AgentName("beta".into())));
    assert_eq!(refused, Err(LifecycleRefusal::NoSuchAgent));
}

/// The shared check admits exactly the agent whose root was read and
/// refuses every shape that could leave the directory.
#[test]
fn the_name_check_is_one_answer_for_every_verb() {
    let config = unread_config();
    assert_eq!(admissible(&config, &AgentName("alpha".into())), Ok(()));
    for bad in ["alpha/", "/alpha", "al pha", "alpha\u{0}", "ALPHA/../x"] {
        assert_eq!(
            admissible(&config, &AgentName(bad.to_string())),
            Err(LifecycleRefusal::NoSuchAgent),
            "{bad:?} is not admissible"
        );
    }
}

/// **`show` reads the run lock before it dials, and names the run's
/// constituents beside the harness's word**, per Spec section 3 and
/// toddwbucy/WeaverWeb#15. A free lock answers `Unloaded` without
/// dialing, so no state is invented from a missing socket. A lock held by
/// a stand-in constituent with no worker listening answers `Unloaded`
/// with that constituent's pid, a run that never entered, for the caller
/// to end with `unload`. Perturbation: answer the constituents empty and
/// the second case fails; read a held lock as `Idle` and it fails too.
#[test]
fn show_reads_the_lock_and_names_the_constituents() {
    if crate::test_isolation::isolated!(show_reads_the_lock_and_names_the_constituents) {
        return;
    }
    use std::os::unix::process::CommandExt;
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-show-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let mut config = unread_config();
    config.coordination_root = base.to_path_buf();
    let run_directory = config.run_directory();
    std::fs::create_dir_all(&run_directory).unwrap();
    assert_eq!(
        show(&config),
        Ok(LifecycleAnswer::State {
            state: weaver_types::AgentState::Unloaded,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
        }),
        "a free lock is no run"
    );
    // **What is read beside the answer is read under the same lock**, so no
    // load or unload stands between the two. Perturbation: hand the answer
    // out of the lock, and the verb's lock is taken.
    let taken = |config: &ServiceConfig| {
        start::take_invocation_lock(&config.run_directory(), crate::verb_table::HolderVerb::Load)
            .is_ok()
    };
    // In a process of its own, a process never being refused by its own lock.
    let elsewhere = |config: &ServiceConfig| match unsafe { nix::unistd::fork() }.unwrap() {
        nix::unistd::ForkResult::Child => unsafe { nix::libc::_exit(taken(config).into()) },
        nix::unistd::ForkResult::Parent { child } => {
            matches!(
                nix::sys::wait::waitpid(child, None),
                Ok(nix::sys::wait::WaitStatus::Exited(_, 1))
            )
        }
    };
    assert_eq!(show_then(&config, |_| elsewhere(&config)), Ok(false));
    assert!(elsewhere(&config), "and it is free after the answer");
    let lock = start::take_run_lock(&run_directory).unwrap().unwrap();
    let high = start::high(lock.raw()).unwrap();
    let raw = std::os::fd::AsRawFd::as_raw_fd(&high);
    let mut command = std::process::Command::new("/bin/sleep");
    command.arg("30");
    // SAFETY: dup2 is async-signal-safe.
    unsafe {
        command.pre_exec(move || start::place(raw, start::RUN_LOCK_FD));
    }
    let mut child = command.spawn().unwrap();
    drop((high, lock));
    assert_eq!(
        show(&config),
        Ok(LifecycleAnswer::InTransition {
            constituents: vec![child.id()],
        }),
        "a held lock with no worker is no Unloaded: InTransition, naming who holds it"
    );
    let _ = child.kill();
    let _ = child.wait();
}

/// **A save point asked of a worker that is gone refuses `OutOfOrder`**
/// (`weaver-admin-Spec` 3.0, S8b x save-point: no worker): the run lock is
/// held by a constituent and no worker listens, so the verb table answers
/// `OutOfOrder` rather than the dial's `Unanswered`. Perturbation: dial the
/// harness without observing, and the verb answers `Unanswered`.
#[test]
fn s8b_save_point_refuses_out_of_order() {
    let (config, _scratch) = scratch_config("s8b-save-point");
    let agent = AgentName("alpha".into());
    let mut holder = stand_in_holder(&config);
    let answered = save_point(&config, &agent);
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered, Err(LifecycleRefusal::OutOfOrder));
}

/// **`show` answers by the ladder** (`weaver-admin-Spec` section 3, the
/// ladder; 3.0, the verb table's `show` column), the rungs the tests above
/// leave: (i) the worker's word, `Idle` with its facts, `InTransition` while
/// a leave is pending, and `InTransition` naming the constituents in place
/// of an `Unloaded` while the run lock is held; (ii) a worker that accepts
/// and does not answer, `Unanswered`. Rung (0) is
/// `show_answers_a_transition_in_flight`'s, and (iii) and (iv)
/// `show_reads_the_lock_and_names_the_constituents`'. Perturbation: answer a
/// held run's `Unloaded` word as `Unloaded`, and the third case fails.
#[test]
fn show_ladder_rung_0_to_iv() {
    // A child that another test forks holds this run's lock until its exec, and is then
    // one constituent more.
    if crate::test_isolation::isolated!(show_ladder_rung_0_to_iv) {
        return;
    }
    let state = |state| {
        weaver_types::Payload::Answer(LifecycleAnswer::State {
            state,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
        })
    };
    // (case, the worker's answer or none for a wedged one, the answer for
    // the run lock's holder `pid`)
    type Want = fn(u32) -> Result<LifecycleAnswer, LifecycleRefusal>;
    let cases: [(&str, Option<weaver_types::Payload>, Want); 4] = [
        (
            "(i) the worker's word, the constituents named",
            Some(state(weaver_types::AgentState::Idle)),
            |pid| {
                Ok(LifecycleAnswer::State {
                    state: weaver_types::AgentState::Idle,
                    load: None,
                    constituents: vec![pid],
                    replay: None,
                    changes: None,
                })
            },
        ),
        (
            "(i) a leave pending",
            Some(weaver_types::Payload::Answer(
                LifecycleAnswer::InTransition {
                    constituents: Vec::new(),
                },
            )),
            |pid| {
                Ok(LifecycleAnswer::InTransition {
                    constituents: vec![pid],
                })
            },
        ),
        (
            "(i) an Unloaded word under a held run lock",
            Some(state(weaver_types::AgentState::Unloaded)),
            |pid| {
                Ok(LifecycleAnswer::InTransition {
                    constituents: vec![pid],
                })
            },
        ),
        ("(ii) a wedged worker", None, |_| {
            Err(LifecycleRefusal::Unanswered)
        }),
    ];
    for (case, worker, want) in cases {
        let (config, _scratch) = scratch_config("show-ladder");
        let mut holder = stand_in_holder(&config);
        let worker = match worker {
            Some(answer) => {
                answering_worker(&config, vec![answer]);
                None
            }
            None => Some(silent_worker(&config)),
        };
        let answered = show(&config);
        let pid = holder.id();
        let _ = holder.kill();
        let _ = holder.wait();
        drop(worker);
        assert_eq!(answered, want(pid), "{case}");
    }
}

/// The verb's answer once the run has ended.
pub(crate) fn unloaded() -> Result<LifecycleAnswer, LifecycleRefusal> {
    Ok(LifecycleAnswer::State {
        state: weaver_types::AgentState::Unloaded,
        load: None,
        constituents: Vec::new(),
        replay: None,
        changes: None,
    })
}

/// **A force on an agent already down leaves the marker as it stands**
/// (`weaver-admin-Spec` 3.0, S0d x force-unload): it publishes the room as
/// `unload` does and answers `Unloaded`, a force on an agent already down
/// having ended nothing, so the next load records the cause the marker
/// holds. Perturbation: close the marker `Forced` as before, and it reads
/// forced.
#[test]
fn a_force_on_a_down_agent_leaves_the_marker_as_it_stands() {
    let (config, _scratch) = scratch_config("force-down");
    let open = save_points::Marker::Open { run: "r-1".into() };
    save_points::write_marker(&config.root, Some(&open)).unwrap();
    assert_eq!(force_unload(&config), unloaded());
    assert_eq!(save_points::read_marker(&config.root), Some(open));
}

/// **A run whose worker is gone is ended by the escalation, its room then
/// published, the marker as it stands** (`weaver-admin-Spec` 3.0, S8b x
/// unload and x force-unload): no worker listens, so neither verb directs a
/// leave; the escalation ends what holds the run lock, and the S0d path
/// publishes the room as recovered; a force leaves the marker as `unload`
/// does, the worker's death being no operator's force. Perturbation: close
/// the forced marker, or skip the publication, and the case fails.
#[test]
fn s8b_unload_and_force_end_by_the_escalation_then_publish_the_room() {
    for forced in [false, true] {
        let (config, _report, _base) = territory_with_one_room_file(&format!("s8b-{forced}"));
        let open = save_points::Marker::Open { run: "r-1".into() };
        save_points::write_marker(&config.root, Some(&open)).unwrap();
        let mut holder = stand_in_holder(&config);
        let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, forced);
        let _ = holder.kill();
        let _ = holder.wait();
        assert_eq!(answered, unloaded(), "forced = {forced}");
        assert_eq!(
            manifest_lines(&config).len(),
            1,
            "forced = {forced}: the room published"
        );
        assert_eq!(
            save_points::read_marker(&config.root),
            Some(open),
            "forced = {forced}: the marker as it stands"
        );
    }
}

/// **A force on a run never entered, or on a leave pending, directs its
/// forced leave first** (`weaver-admin-Spec` 3.0, outside the envelope:
/// `force-unload` directs `Leave{forced}`), and only where the harness
/// refuses it `OutOfOrder` ends the run by the escalation and writes
/// `Forced` by the marker-write rule. Perturbation: escalate without the
/// leave, and no `Leave` is directed.
#[test]
fn a_force_on_a_run_never_entered_directs_the_leave_first() {
    for (case, word) in [
        (
            "a run never entered",
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Unloaded,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
        ),
        (
            "a leave pending",
            weaver_types::Payload::Answer(LifecycleAnswer::InTransition {
                constituents: Vec::new(),
            }),
        ),
    ] {
        let (config, _scratch) = scratch_config("force-unentered");
        let open = save_points::Marker::Open { run: "r-1".into() };
        save_points::write_marker(&config.root, Some(&open)).unwrap();
        let mut holder = stand_in_holder(&config);
        let worker = recording_worker(
            &config,
            vec![
                word,
                weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder),
            ],
        );
        let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
        let _ = holder.kill();
        let _ = holder.wait();
        let directed = worker.join().unwrap();
        assert_eq!(answered, unloaded(), "{case}");
        assert!(
            matches!(
                directed.get(1),
                Some(weaver_types::Payload::Directive(
                    LifecycleDirective::Leave { forced: true, .. }
                ))
            ),
            "{case}: the forced leave directed first: {directed:?}"
        );
        assert_eq!(
            save_points::read_marker(&config.root),
            Some(save_points::Marker::Forced { run: "r-1".into() }),
            "{case}"
        );
    }
}

/// **An unload meeting a pending leave refuses `OutOfOrder`** (`weaver-admin-
/// Spec` 3.0, outside the envelope: `unload` observes first, and where the
/// harness answers `InTransition` it directs nothing, the leave finishing on
/// its own and `force-unload` the recourse). Perturbation: direct the leave
/// anyway, and a second `Leave` reaches the worker.
#[test]
fn unload_meeting_a_pending_leave_refuses_out_of_order() {
    let (config, _scratch) = scratch_config("unload-pending");
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![weaver_types::Payload::Answer(
            LifecycleAnswer::InTransition {
                constituents: Vec::new(),
            },
        )],
    );
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, false);
    let directed = worker.join().unwrap();
    let standing = start::run_lock_held(&config.run_directory()).unwrap();
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered, Err(LifecycleRefusal::OutOfOrder));
    assert_eq!(directed.len(), 1, "the observation alone: {directed:?}");
    assert!(standing, "nothing was ended");
}

/// A stand-in invocation holding admin's lock as `verb`, another process
/// taking it through the production writer, so its record names the verb.
pub(crate) fn holding_as(config: &ServiceConfig, verb: &str) -> std::process::Child {
    start::tests::holding_invocation(
        &config.run_directory(),
        &[("WEAVER_ADMIN_HOLDER_MODE", &format!("take:{verb}"))],
    )
}

/// Ends a stand-in process and reaps it.
fn end(mut child: std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// How long a test waits for the end of a process that the act has signalled.
const END_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

/// **The end of a process that an act has signalled**, waited for within
/// `bound` on its pidfd, which reads ready once the process can be reaped, and
/// `None` where it still runs then. A freed run lock comes earlier: the kernel
/// closes a dying process's descriptors, the lock's among them, before its
/// parent can reap it, so a `try_wait` at the lock's freeing can read a killed
/// process as running.
fn ended_within(
    child: &mut std::process::Child,
    bound: std::time::Duration,
) -> Option<std::process::ExitStatus> {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    use std::os::fd::AsFd;
    let pidfd = start::pidfd_open(child.id() as i32).expect("a pidfd on an unreaped child");
    let deadline = std::time::Instant::now() + bound;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let mut fds = [PollFd::new(pidfd.as_fd(), PollFlags::POLLIN)];
        match poll(&mut fds, PollTimeout::try_from(left).unwrap()) {
            Ok(0) => return None,
            Ok(_) => return Some(child.wait().unwrap()),
            Err(nix::errno::Errno::EINTR) => {}
            Err(error) => panic!("the pidfd's poll: {error}"),
        }
    }
}

/// Whether a process ended by a signal, as the escalation ends one, and not
/// by itself.
fn signalled(ended: Option<std::process::ExitStatus>) -> bool {
    use std::os::unix::process::ExitStatusExt;
    ended.is_some_and(|status| status.signal().is_some())
}

/// The `Left` a joined leave answers, forced, with no save point named.
pub(crate) fn left_forced() -> weaver_types::Payload {
    weaver_types::Payload::Answer(LifecycleAnswer::Left {
        save_point: None,
        forced: true,
        no_state: false,
    })
}

/// Ends the stand-in `holder` once the run lock has freed, as a concluding
/// `unload` releases its lock after its run, within ten seconds; answers
/// whether the run lock freed first.
pub(crate) fn release_after_the_run(
    config: &ServiceConfig,
    holder: std::process::Child,
) -> std::thread::JoinHandle<bool> {
    let run_directory = config.run_directory();
    std::thread::spawn(move || {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while start::run_lock_held(&run_directory).unwrap() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let freed_first = !start::run_lock_held(&run_directory).unwrap();
        end(holder);
        freed_first
    })
}

/// **A force beside any holder but an `unload` refuses
/// `InvocationInFlight`** (`weaver-admin-Spec` 3.0, the forced unload,
/// joining; I1): it reads the holder's verb, and beside a load, its rollback
/// included, a `save-point`, a `restore`, a `stop`, a `validate` or another
/// force it sends no `JoinLeave`, one command at a time being the caller's
/// to keep. Perturbation: join beside any holder, and a dial reaches the
/// worker.
#[test]
fn a_force_beside_any_other_holder_refuses_invocation_in_flight() {
    for verb in [
        "load",
        "force-unload",
        "save-point",
        "restore",
        "stop",
        "validate",
    ] {
        let (config, _scratch) = scratch_config(&format!("force-beside-{verb}"));
        let listener = silent_worker(&config);
        nix::fcntl::fcntl(
            &listener,
            nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK),
        )
        .unwrap();
        let holder = holding_as(&config, verb);
        let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
        end(holder);
        assert_eq!(
            answered,
            Err(LifecycleRefusal::InvocationInFlight),
            "{verb}"
        );
        assert!(
            accept_within(&listener, std::time::Duration::ZERO).is_none(),
            "{verb}: no JoinLeave dialed"
        );
    }
}

/// **A force beside an `unload` joins lock-free** (`weaver-admin-Spec` 3.0,
/// the forced unload, joining; I1, I3): it reads the holder's verb, sends
/// `JoinLeave`, and once answered `Left` answers `Unloaded` only after the
/// run lock has freed and it has taken the invocation lock behind the
/// concluding holder, so `Unloaded` always means the processes are gone and
/// the holder concluded first, the force then finding the marker closed and
/// changing nothing. Perturbations: answer at `Left`, and the force answers
/// before the holder lets go; conclude without reading the marker under the
/// lock, and the clean marker reads `Forced`.
#[test]
fn a_force_beside_an_unload_joins_and_both_conclude_once() {
    let (config, _scratch) = scratch_config("force-joins");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let worker = recording_worker(&config, vec![left_forced()]);
    let root = config.root.clone();
    let ender = std::thread::spawn(move || {
        let directed = worker.join().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        end(run);
        // The holder concludes first, holding its lock: the clean close of
        // its leave's save point published.
        save_points::write_marker(
            &root,
            Some(&save_points::Marker::Closed { run: "r-1".into() }),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let freeing = std::time::Instant::now();
        end(holder);
        (directed, freeing)
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    let at = std::time::Instant::now();
    let (directed, freeing) = ender.join().unwrap();
    assert_eq!(answered, unloaded());
    assert!(
        matches!(
            directed.as_slice(),
            [weaver_types::Payload::Directive(
                LifecycleDirective::JoinLeave { .. }
            )]
        ),
        "one JoinLeave: {directed:?}"
    );
    assert!(at >= freeing, "answered only once the holder let go");
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Closed { run: "r-1".into() }),
        "the force found the marker closed and changed nothing"
    );
}

/// **`show` reads an empty constituent scan against the run lock again**
/// (`weaver-admin-Spec` section 3, the show ladder; Codex on #126, round 4):
/// the run lock is held when `show` reads it, no worker listens, and the
/// last holder lets go during the observation's failed dial; the scan that
/// follows finds no constituent, and `show` answers `Unloaded` (rung iv), the
/// run being down, never `InTransition` naming nothing. Perturbation: drop
/// the recheck, and `show` answers an empty `InTransition`.
#[test]
fn show_reads_an_empty_scan_against_the_run_lock_again() {
    let (config, _scratch) = scratch_config("show-recheck");
    let holder = stand_in_holder(&config);
    // The dial's ceiling is one second; the run ends well inside it.
    let ender = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        end(holder);
    });
    let answered = show(&config);
    ender.join().unwrap();
    assert_eq!(answered, unloaded());
}

/// **A joined force answered `Left` takes the invocation lock before the
/// run lock frees** (`weaver-admin-Spec` 3.0, the conclusion: "it takes the
/// invocation lock first"; Codex on #126, round 1): the holder lets go while
/// the run's processes still stand, and the force holds the lock from then
/// on, so a `load` meeting it in that gap, another process, is refused
/// rather than starting a run the force would answer `Unloaded` over; the
/// force then waits the run out and concludes the old run by its `Left`'s
/// row. Perturbation: wait on the run lock first, and the load takes the
/// lock.
#[test]
fn a_joined_force_holds_the_lock_before_the_run_ends() {
    let (config, _scratch) = scratch_config("join-lock-first");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let worker = recording_worker(&config, vec![left_forced()]);
    let run_directory = config.run_directory();
    let gap = std::thread::spawn(move || {
        let _ = worker.join();
        end(holder);
        std::thread::sleep(std::time::Duration::from_millis(200));
        // The gap: the holder gone, the run still standing. A load in
        // another process tries the lock without waiting; refused, the
        // stand-in's take panics and it exits.
        let mut load = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "start::tests::holder_stand_in",
                "--test-threads",
                "1",
            ])
            .env("WEAVER_ADMIN_HOLDER_DIR", &run_directory)
            .env("WEAVER_ADMIN_HOLDER_MODE", "take:load")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let refused = loop {
            if let Some(status) = load.try_wait().unwrap() {
                break !status.success();
            }
            if std::time::Instant::now() >= until {
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        end(load);
        end(run);
        refused
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    assert!(
        gap.join().unwrap(),
        "the load in the gap was refused the lock"
    );
    assert_eq!(answered, unloaded());
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Forced { run: "r-1".into() }),
        "the old run concluded by its Left's row"
    );
}

/// **A joined force behind another run's load ends nothing of it**
/// (`weaver-admin-Spec` 3.0, the forced unload, joining; section 4, the
/// marker-write rule (c); the Planner's ruling of 2026-10-12 on #126): a
/// load won the lock between the holder and the force, outside the
/// envelope, and its run stands. Under the lock the force reads the marker
/// first, finds it open on that run, escalates nothing and writes nothing,
/// and answers `AgentRunning` while that run holds the run lock. The run is
/// untouched. Perturbation: drop the guard, and the after-left wait
/// escalates the new run.
#[test]
fn a_joined_force_behind_another_runs_load_ends_nothing_of_it() {
    let (config, _scratch) = scratch_config("join-behind-load");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    // The run lock's holder stands for the run the load started.
    let mut run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let worker = recording_worker(&config, vec![left_forced()]);
    let root = config.root.clone();
    let ender = std::thread::spawn(move || {
        let _ = worker.join();
        // The load that won the lock opened its run's marker and let go.
        save_points::write_marker(
            &root,
            Some(&save_points::Marker::Open { run: "r-2".into() }),
        )
        .unwrap();
        end(holder);
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    ender.join().unwrap();
    let standing = run.try_wait().unwrap().is_none();
    end(run);
    assert_eq!(answered, Err(LifecycleRefusal::AgentRunning));
    assert!(standing, "the new run was not ended");
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-2".into() }),
        "the new run's marker is left whole"
    );
}

/// **A join refused `OutOfOrder` is retried every second while the
/// holder's verb stays `unload`** (`weaver-admin-Spec` 3.0, the forced
/// unload, joining): the refusal means only that the unload has not yet
/// directed its leave. Perturbation: return the refusal, and the force
/// answers `OutOfOrder`.
#[test]
fn a_join_refused_out_of_order_is_retried_while_the_holder_stays_unload() {
    let (config, _scratch) = scratch_config("join-retried");
    let run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder),
            left_forced(),
        ],
    );
    let ender = std::thread::spawn(move || {
        let directed = worker.join().unwrap();
        end(run);
        std::thread::sleep(std::time::Duration::from_millis(100));
        end(holder);
        directed
    });
    let began = std::time::Instant::now();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    let took = began.elapsed();
    let directed = ender.join().unwrap();
    assert_eq!(answered, unloaded());
    assert_eq!(directed.len(), 2, "joined twice: {directed:?}");
    assert!(directed.iter().all(|payload| matches!(
        payload,
        weaver_types::Payload::Directive(LifecycleDirective::JoinLeave { .. })
    )));
    assert!(
        took >= std::time::Duration::from_secs(1),
        "retried after a second: {took:?}"
    );
}

/// **Past the seal, the run lock held, the join waits the leave's bound and
/// then escalates** (`weaver-admin-Spec` 3.0, S8a x force-unload; S11): no
/// socket answers, the worker or a member still holding the run lock; the
/// force waits at most the leave's bound from finding no socket, ends the
/// processes lock-free, then takes the lock behind the holder and writes
/// `Forced`, no `Left` being held. Perturbation: escalate at once, and the
/// force answers inside the bound.
#[test]
fn after_the_seal_a_join_waits_150_s_under_the_run_lock_then_escalates() {
    let (config, _scratch) = scratch_config("seal-held");
    let open = save_points::Marker::Open { run: "r-1".into() };
    save_points::write_marker(&config.root, Some(&open)).unwrap();
    let mut run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let ender = release_after_the_run(&config, holder);
    let began = std::time::Instant::now();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    let took = began.elapsed();
    assert!(ender.join().unwrap(), "the run ended with the lock held");
    let status = run.wait().unwrap();
    assert_eq!(answered, unloaded());
    assert!(
        took >= TEST_UNLOAD_BOUNDS.leave,
        "waited the leave's bound: {took:?}"
    );
    assert!(
        std::os::unix::process::ExitStatusExt::signal(&status).is_some(),
        "the escalation ended the run"
    );
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Forced { run: "r-1".into() })
    );
}

/// **Past the seal, the run lock free, the join waits for the invocation
/// lock with no deadline** (`weaver-admin-Spec` 3.0, S8a x force-unload):
/// the holder is publishing, a publication bounded by its size and not by
/// time, so the force neither escalates nor writes the marker, and answers
/// `Unloaded` once the holder lets go. Perturbation: bound the wait by the
/// leave's, and the force answers before the holder lets go.
#[test]
fn after_the_seal_with_the_run_lock_free_the_join_waits_on_the_invocation_lock() {
    let (config, _scratch) = scratch_config("seal-free");
    let open = save_points::Marker::Open { run: "r-1".into() };
    save_points::write_marker(&config.root, Some(&open)).unwrap();
    let holder = holding_as(&config, "unload");
    let hold = TEST_UNLOAD_BOUNDS.leave + std::time::Duration::from_secs(1);
    let ender = std::thread::spawn(move || {
        std::thread::sleep(hold);
        end(holder);
    });
    let began = std::time::Instant::now();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    let took = began.elapsed();
    ender.join().unwrap();
    assert_eq!(answered, unloaded());
    assert!(took >= hold, "waited for the holder: {took:?}");
    assert_eq!(save_points::read_marker(&config.root), Some(open));
}

/// **A silent harness is ended lock-free, then marked `Forced`**
/// (`weaver-admin-Spec` 3.0, the forced unload, a silent harness; S11; I3):
/// a join unanswered within the leave's bound ends the run's processes
/// without the invocation lock (phase a), and only then takes the lock
/// behind the holder and writes `Forced` (phase b). Perturbation: take the
/// invocation lock before phase (a), and the run is still standing when
/// the holder lets go.
#[test]
fn a_silent_harness_is_ended_lock_free_then_marked_forced() {
    let (config, _scratch) = scratch_config("silent-join");
    let open = save_points::Marker::Open { run: "r-1".into() };
    save_points::write_marker(&config.root, Some(&open)).unwrap();
    let mut run = stand_in_holder(&config);
    let _listener = silent_worker(&config);
    let holder = holding_as(&config, "unload");
    let ender = release_after_the_run(&config, holder);
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    assert!(ender.join().unwrap(), "phase (a) took no lock");
    let _ = run.wait();
    assert_eq!(answered, unloaded());
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Forced { run: "r-1".into() })
    );
}

/// **A force while `show` holds the lock waits and proceeds** (`weaver-
/// admin-Spec` section 3, the invocation lock): a shared hold is no
/// transition, so the force retries within `show`'s bound and acts once it
/// is gone. Perturbation: refuse a shared hold at once, and the force
/// answers `InvocationInFlight`.
#[test]
fn a_force_while_show_holds_the_lock_waits_and_proceeds() {
    let (config, _scratch) = scratch_config("force-behind-show");
    let reader = start::tests::holding_invocation(
        &config.run_directory(),
        &[("WEAVER_ADMIN_HOLDER_MODE", "shared:400")],
    );
    let began = std::time::Instant::now();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    let took = began.elapsed();
    end(reader);
    assert_eq!(answered, unloaded());
    assert!(
        took >= std::time::Duration::from_millis(300),
        "waited out the shared hold: {took:?}"
    );
}

/// **A force that meets an exclusive holder, then a `show` taking the lock in
/// the gap before its holder read, takes again** (#125; `weaver-admin-Spec`
/// section 3, the invocation lock): its take refused at once and waited for
/// no reader, so the shared hold is judged afresh and waited out within the
/// one bound. Perturbation: refuse on the shared read, as before, and the
/// force answers `InvocationInFlight`.
#[test]
fn a_force_that_meets_a_show_in_the_gap_after_an_exclusive_holder_takes_again() {
    let (config, _scratch) = scratch_config("force-show-gap");
    let mut holder = Some(holding_as(&config, "load"));
    let mut reader = None;
    let taken = take_or_join_reading(&config, TEST_UNLOAD_BOUNDS, |dir| {
        // The gap: the exclusive holder lets go and a `show` takes the lock
        // before the force reads who holds it.
        if let Some(holder) = holder.take() {
            end(holder);
            reader = Some(start::tests::holding_invocation(
                dir,
                &[("WEAVER_ADMIN_HOLDER_MODE", "shared:300")],
            ));
        }
        start::read_holder(dir)
    });
    if let Some(reader) = reader {
        end(reader);
    }
    assert!(
        matches!(taken, Ok(Taken::Sole(_))),
        "the force takes once the show is gone: {:?}",
        taken.err()
    );
}

/// **A force that readers starve refuses at about the one bound** (#125;
/// `weaver-admin-Spec` section 3): its own take waited out `show`'s bound,
/// so it refuses `InvocationInFlight` with readers named and never takes
/// again behind them. Perturbation: take again after a starved take, as
/// after one an exclusive holder refused, and the force waits out the
/// reader and takes.
#[test]
fn a_force_that_readers_starve_refuses_at_the_one_bound() {
    let (config, _scratch) = scratch_config("force-starved");
    let reader = start::tests::holding_invocation(
        &config.run_directory(),
        &[("WEAVER_ADMIN_HOLDER_MODE", "shared:4000")],
    );
    let began = std::time::Instant::now();
    let taken = take_or_join(&config, TEST_UNLOAD_BOUNDS);
    let took = began.elapsed();
    end(reader);
    assert!(
        matches!(taken, Err(LifecycleRefusal::InvocationInFlight)),
        "starved, the force refuses"
    );
    assert!(
        took < std::time::Duration::from_secs(3),
        "at about the one bound, not twice it: {took:?}"
    );
}

/// One leave answered `left` to `unload` (or, `forced`, `force-unload`) over
/// a run standing with the marker open on `r-1`; answers the verb's answer.
fn concluded_by(
    config: &ServiceConfig,
    forced: bool,
    left: LifecycleAnswer,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let holder = stand_in_holder(config);
    let worker = recording_worker(
        config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(left),
        ],
    );
    let answered = unload_within(config, TEST_UNLOAD_BOUNDS, forced);
    end(holder);
    let _ = worker.join();
    answered
}

/// **Every `Left` concludes by its row** (`weaver-admin-Spec` 3.0, the
/// conclusion's outcomes; section 4, the marker-write rule; I2, I4): one
/// stand-in `Left` per reachable row a verb's caller meets, the rollback's
/// being the load's (`the_rollback_before_and_after_load`); the marker, the
/// manifest and the answer are the row's. Perturbations: close the marker
/// by the leave's `forced` rather than the row, and the forced leave whose
/// save point published reads `Forced`; publish the room on a `no_state`
/// leave, and its manifest gains a line.
#[test]
fn every_left_concludes_by_its_row() {
    let open = || Some(save_points::Marker::Open { run: "r-1".into() });
    let closed = || Some(save_points::Marker::Closed { run: "r-1".into() });
    let forced_marker = || Some(save_points::Marker::Forced { run: "r-1".into() });
    let not_published = Err(LifecycleRefusal::SavePointNotTaken {
        missed: weaver_types::SavePointLeg::Published,
    });
    struct Row {
        case: &'static str,
        forced: bool,
        unjudged: bool,
        no_state: bool,
        reported: Option<(&'static str, bool)>,
        answered: Result<LifecycleAnswer, LifecycleRefusal>,
        marker: Option<save_points::Marker>,
        lines: usize,
    }
    let rows = [
        Row {
            case: "row 2: an unjudged territory",
            forced: true,
            unjudged: true,
            no_state: false,
            reported: Some(("r-1", true)),
            answered: unloaded(),
            marker: forced_marker(),
            lines: 0,
        },
        Row {
            case: "row 3: no state to keep",
            forced: false,
            unjudged: false,
            no_state: true,
            reported: None,
            answered: unloaded(),
            marker: closed(),
            lines: 0,
        },
        Row {
            case: "row 4: forced, its save point not taken",
            forced: true,
            unjudged: false,
            no_state: false,
            reported: None,
            answered: unloaded(),
            marker: forced_marker(),
            lines: 0,
        },
        Row {
            case: "row 5: another run's save point",
            forced: false,
            unjudged: false,
            no_state: false,
            reported: Some(("r-0", true)),
            answered: unloaded(),
            marker: open(),
            lines: 1,
        },
        Row {
            case: "row 6: this run's, published",
            forced: false,
            unjudged: false,
            no_state: false,
            reported: Some(("r-1", true)),
            answered: unloaded(),
            marker: closed(),
            lines: 1,
        },
        Row {
            case: "row 6: this run's, forced, published",
            forced: true,
            unjudged: false,
            no_state: false,
            reported: Some(("r-1", true)),
            answered: unloaded(),
            marker: closed(),
            lines: 1,
        },
        Row {
            // The reported file is not in the room; the room's own file is
            // recovered beside it.
            case: "row 7: this run's, not published",
            forced: false,
            unjudged: false,
            no_state: false,
            reported: Some(("r-1", false)),
            answered: not_published,
            marker: open(),
            lines: 1,
        },
    ];
    for (n, row) in rows.into_iter().enumerate() {
        let (mut config, report, _base) = territory_with_one_room_file(&format!("row-{n}"));
        config.territory_unjudged = row.unjudged;
        let save_point = row.reported.map(|(event_run, in_room)| {
            let mut report = report.clone();
            report.event_run = weaver_types::RunId(event_run.into());
            if !in_room {
                report.save_point = "ff".into();
                report.name = "ff.save-point".into();
            }
            report
        });
        let answered = concluded_by(
            &config,
            row.forced,
            LifecycleAnswer::Left {
                save_point,
                forced: row.forced,
                no_state: row.no_state,
            },
        );
        assert_eq!(answered, row.answered, "{}", row.case);
        assert_eq!(
            save_points::read_marker(&config.root),
            row.marker,
            "{}",
            row.case
        );
        assert_eq!(manifest_lines(&config).len(), row.lines, "{}", row.case);
    }
}

/// **A joined force concludes by its own `Left` where the holder did not**
/// (`weaver-admin-Spec` 3.0, the conclusion: any caller answered `Left`
/// concludes): the holder ended after `Left` without concluding, the force
/// takes the lock behind it, finds the marker still open on the run, and
/// writes its row, `Forced` for a forced leave with no save point.
/// Perturbation: conclude nothing on the join, and the marker stays open.
#[test]
fn a_joined_force_concludes_where_the_holder_did_not() {
    let (config, _scratch) = scratch_config("join-concludes");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let worker = recording_worker(&config, vec![left_forced()]);
    let ender = std::thread::spawn(move || {
        let _ = worker.join();
        end(run);
        end(holder);
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    ender.join().unwrap();
    assert_eq!(answered, unloaded());
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Forced { run: "r-1".into() })
    );
}

/// The refusals the harness answers past the seal, the unwind run whole:
/// the drain's, and the lower's (`weaver-coordinator-Spec` section 6).
fn refusals_past_the_seal() -> [LifecycleRefusal; 2] {
    [
        LifecycleRefusal::DescriptorsUnusable { word: None },
        LifecycleRefusal::OrganRefused {
            organ: weaver_types::RefusingOrgan::Gate,
            reason: Box::new(LifecycleRefusal::Malformed),
        },
    ]
}

/// What a leave's dialer may be answered past the seal, with the refusal
/// the verb returns for it: each refusal past the seal as itself, and an
/// answer out of form, neither `Left` nor a refusal, as `Malformed`.
fn answers_past_the_seal() -> Vec<(weaver_types::Payload, LifecycleRefusal)> {
    let mut answers: Vec<_> = refusals_past_the_seal()
        .into_iter()
        .map(|refusal| (weaver_types::Payload::Refusal(refusal.clone()), refusal))
        .collect();
    answers.push((
        weaver_types::Payload::Answer(LifecycleAnswer::State {
            state: weaver_types::AgentState::Idle,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
        }),
        LifecycleRefusal::Malformed,
    ));
    answers
}

/// **A leave refused past the seal concludes as no answer**
/// (`weaver-admin-Spec` 3.0, the conclusion: a leave refused in S7): the
/// drain's `DescriptorsUnusable`, or the lower's refusal answered after the
/// unwind ran whole, publishes nothing, leaves the marker `Open` though the
/// verb was forced, ends the run's processes by the escalation where they
/// still stand, and returns the refusal; an answer out of form reads as
/// `Malformed` and concludes the same way. Perturbations: conclude it as a
/// forced `Left` with no save point, and the marker reads `Forced`; return
/// the lower's refusal at once, or read `Malformed` as met with the run
/// standing, and the run is left standing.
#[test]
fn a_leave_refused_past_the_seal_concludes_as_no_answer() {
    for (payload, refusal) in answers_past_the_seal() {
        let (config, _report, _base) = territory_with_one_room_file("past-the-seal");
        save_points::write_marker(
            &config.root,
            Some(&save_points::Marker::Open { run: "r-1".into() }),
        )
        .unwrap();
        let mut holder = stand_in_holder(&config);
        let worker = recording_worker(
            &config,
            vec![
                weaver_types::Payload::Answer(LifecycleAnswer::State {
                    state: weaver_types::AgentState::Idle,
                    load: None,
                    constituents: Vec::new(),
                    replay: None,
                    changes: None,
                }),
                payload,
            ],
        );
        let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
        let _ = worker.join();
        let ended = ended_within(&mut holder, END_BOUND);
        end(holder);
        assert_eq!(answered, Err(refusal.clone()));
        assert!(
            signalled(ended),
            "{refusal:?}: the escalation ended the standing run: {ended:?}"
        );
        assert_eq!(
            save_points::read_marker(&config.root),
            Some(save_points::Marker::Open { run: "r-1".into() }),
            "{refusal:?}"
        );
        assert!(
            manifest_lines(&config).is_empty(),
            "{refusal:?}: nothing published"
        );
    }
}

/// **A join refused past the seal, or answered out of form, concludes as
/// no answer**, as the holder's leave does (`weaver-admin-Spec` 3.0, the
/// conclusion; I3; Codex on #126, round 2): the joined force ends the run's
/// processes where they still stand and returns the refusal, `Malformed`
/// for an answer that is neither `Left` nor a refusal, the marker as it
/// stands. Perturbations: return the refusal at once, or `Malformed` at once
/// for the out-of-form answer, and the run is left standing.
#[test]
fn a_join_refused_past_the_seal_ends_the_run() {
    for (payload, refusal) in answers_past_the_seal() {
        let (config, _scratch) = scratch_config("join-past-the-seal");
        let open = save_points::Marker::Open { run: "r-1".into() };
        save_points::write_marker(&config.root, Some(&open)).unwrap();
        let mut run = stand_in_holder(&config);
        let holder = holding_as(&config, "unload");
        let worker = recording_worker(&config, vec![payload]);
        let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
        let _ = worker.join();
        let ended = ended_within(&mut run, END_BOUND);
        end(run);
        end(holder);
        assert_eq!(answered, Err(refusal.clone()));
        assert!(
            signalled(ended),
            "{refusal:?}: the run was ended: {ended:?}"
        );
        assert_eq!(
            save_points::read_marker(&config.root),
            Some(open),
            "{refusal:?}"
        );
    }
}

/// **A marker closed for a run is never rewritten** (`weaver-admin-Spec`
/// section 4, the marker-write rule (d); 3.0, the conclusion): a caller
/// answered `Left` after the run's marker closed, clean or forced, changes
/// nothing, whatever its own row would write. Perturbation: write by the
/// row over a marker closed for the run, and the clean marker reads
/// `Forced`.
#[test]
fn a_closed_marker_is_never_rewritten() {
    let (config, _scratch) = scratch_config("never-rewritten");
    for marker in [
        save_points::Marker::Closed { run: "r-1".into() },
        save_points::Marker::Forced { run: "r-1".into() },
    ] {
        save_points::write_marker(&config.root, Some(&marker)).unwrap();
        for (forced, no_state) in [(true, false), (false, true)] {
            let answered = conclude_answered(
                &config,
                LeaveDirected::of_unload(forced),
                Some("r-1"),
                &Left {
                    save_point: None,
                    forced,
                    no_state,
                },
            );
            assert_eq!(answered, Ok(unloaded_answer()));
            assert_eq!(
                save_points::read_marker(&config.root),
                Some(marker.clone()),
                "{marker:?} under forced {forced}, no_state {no_state}"
            );
        }
    }
}

/// **Another run's open marker is left alone** (`weaver-admin-Spec` section
/// 4, the marker-write rule (c)): a conclusion for `r-1` that finds the
/// marker open on `r-2`, that run having superseded it, writes nothing.
/// Perturbation: close whatever run the marker is open on, and it reads
/// `Forced` on `r-2`.
#[test]
fn another_runs_open_marker_is_left_alone() {
    let (config, _scratch) = scratch_config("another-run");
    let theirs = save_points::Marker::Open { run: "r-2".into() };
    save_points::write_marker(&config.root, Some(&theirs)).unwrap();
    let answered = conclude_answered(
        &config,
        LeaveDirected::Forced,
        Some("r-1"),
        &Left {
            save_point: None,
            forced: true,
            no_state: false,
        },
    );
    assert_eq!(answered, Ok(unloaded_answer()));
    assert_eq!(save_points::read_marker(&config.root), Some(theirs));
}

/// The worker's `Idle` word, its load's facts declaring `bounds`.
fn idle_declaring(bounds: (Option<u64>, Option<u64>)) -> weaver_types::Payload {
    weaver_types::Payload::Answer(LifecycleAnswer::State {
        state: weaver_types::AgentState::Idle,
        load: Some(Box::new(weaver_types::LoadFacts {
            session: weaver_types::SessionId("s-1".into()),
            run: weaver_types::RunId("r-1".into()),
            declaration: String::new(),
            artifact: weaver_types::ArtifactRef("a".into()),
            residual_readout: false,
            field: None,
            surprisal: false,
            state_election: weaver_types::StateElection {
                all_kinds: false,
                keys: Vec::new(),
                carried: Vec::new(),
            },
            state_store: weaver_types::StateStore::default(),
            state_member: false,
            composer: weaver_types::Composer {
                binary: "b".into(),
                file: None,
                sha256: None,
            },
            drain_bound: bounds.0,
            wind_down_bound: bounds.1,
        })),
        constituents: Vec::new(),
        replay: None,
        changes: None,
    })
}

/// One unload against a run whose worker answers the observation `idle`
/// after `observed` and the leave `Left{no_state}` after `left`; answers the
/// verb's answer, how long it took, and the marker after. A `Left` concluded
/// closes the marker; an escalation, holding no `Left`, writes `Forced`.
fn leave_timed(
    tag: &str,
    forced: bool,
    idle: weaver_types::Payload,
    observed: std::time::Duration,
    left: std::time::Duration,
) -> (
    Result<LifecycleAnswer, LifecycleRefusal>,
    std::time::Duration,
    Option<save_points::Marker>,
) {
    let (config, _scratch) = scratch_config(tag);
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let holder = stand_in_holder(&config);
    let _worker = timed_worker(
        &config,
        vec![
            (observed, idle),
            (
                left,
                weaver_types::Payload::Answer(LifecycleAnswer::Left {
                    save_point: None,
                    forced,
                    no_state: true,
                }),
            ),
        ],
    );
    let began = std::time::Instant::now();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, forced);
    let took = began.elapsed();
    end(holder);
    (answered, took, save_points::read_marker(&config.root))
}

/// **The leave's deadline runs from its direction** (`weaver-admin-Spec`
/// section 3, the leave's bound, as amended on #119): the observation
/// spends its own bound, so a `Left` that lands inside the leave's bound
/// from the send, though past it from the verb's start, concludes and is
/// never escalated. Perturbation: take the deadline at the verb's start,
/// and the leave is escalated, the marker `Forced`.
#[test]
fn the_leave_deadline_runs_from_the_leaves_direction() {
    let step = TEST_UNLOAD_BOUNDS.leave * 3 / 4;
    let (answered, took, marker) =
        leave_timed("direction", true, idle_declaring((None, None)), step, step);
    assert_eq!(answered, unloaded());
    assert!(
        took > TEST_UNLOAD_BOUNDS.leave,
        "past the bound from the start: {took:?}"
    );
    assert_eq!(
        marker,
        Some(save_points::Marker::Closed { run: "r-1".into() }),
        "the Left concluded, no escalation"
    );
}

/// **An undeclared graceful unload is never escalated** (`weaver-admin-Spec`
/// 3.0, the bounds): with either bound undeclared the graceful leave waits
/// for `Left` without a deadline, a joining force the recourse.
/// Perturbation: arm the leave's bound for every leave, and the late `Left`
/// is escalated, the marker left open.
#[test]
fn an_undeclared_graceful_unload_is_never_escalated() {
    for (tag, bounds) in [
        ("undeclared", (None, None)),
        ("drain-only", (Some(1), None)),
    ] {
        let late = TEST_UNLOAD_BOUNDS.leave + std::time::Duration::from_secs(1);
        let (answered, _took, marker) = leave_timed(
            tag,
            false,
            idle_declaring(bounds),
            std::time::Duration::ZERO,
            late,
        );
        assert_eq!(answered, unloaded(), "{tag}");
        assert_eq!(
            marker,
            Some(save_points::Marker::Closed { run: "r-1".into() }),
            "{tag}: the late Left concluded"
        );
    }
}

/// **A declared graceful unload waits the leave's bound past both declared
/// bounds** (`weaver-admin-Spec` 3.0, the bounds): a `Left` inside the sum
/// concludes; one past it is escalated, and the escalation, holding no
/// `Left`, writes `Forced` whatever verb escalated (3.0, S11), so the next
/// load records `ForcedUnload`. Perturbations: wait the leave's bound alone,
/// and the first `Left` is escalated; write `Forced` only for a force, and
/// the second marker stays open.
#[test]
fn a_declared_graceful_unload_waits_the_sum_plus_150() {
    let window = TEST_UNLOAD_BOUNDS.leave + std::time::Duration::from_secs(2);
    let (answered, _took, marker) = leave_timed(
        "declared-inside",
        false,
        idle_declaring((Some(1), Some(1))),
        std::time::Duration::ZERO,
        window - std::time::Duration::from_secs(1),
    );
    assert_eq!(answered, unloaded());
    assert_eq!(
        marker,
        Some(save_points::Marker::Closed { run: "r-1".into() })
    );
    let (answered, took, marker) = leave_timed(
        "declared-past",
        false,
        idle_declaring((Some(1), Some(1))),
        std::time::Duration::ZERO,
        window + std::time::Duration::from_secs(1),
    );
    assert_eq!(answered, unloaded());
    assert!(took >= window, "waited the whole window: {took:?}");
    assert_eq!(
        marker,
        Some(save_points::Marker::Forced { run: "r-1".into() })
    );
}

/// **A forced unload escalates at the leave's bound**, whatever the run
/// declared (`weaver-admin-Spec` section 3, the leave's bound): its window
/// is the leave's alone. Perturbation: follow the declared bounds on a
/// force, and the late `Left` concludes instead.
#[test]
fn a_forced_unload_escalates_at_150() {
    let (answered, took, marker) = leave_timed(
        "forced-at-bound",
        true,
        idle_declaring((Some(100), Some(100))),
        std::time::Duration::ZERO,
        TEST_UNLOAD_BOUNDS.leave + std::time::Duration::from_secs(2),
    );
    assert_eq!(answered, unloaded());
    assert!(
        took < TEST_UNLOAD_BOUNDS.leave + std::time::Duration::from_secs(2),
        "escalated at the bound: {took:?}"
    );
    assert_eq!(
        marker,
        Some(save_points::Marker::Forced { run: "r-1".into() })
    );
}

/// **A bound near `u64::MAX` never escalates early and never panics**
/// (`weaver-admin-Spec` 3.0, the bounds; the plan's review focus 3): the sum
/// saturates and reads as no deadline. Perturbation: add the bounds with
/// `+`, and the verb panics.
#[test]
fn an_unload_under_a_bound_near_u64_max_never_escalates_early() {
    let (answered, _took, marker) = leave_timed(
        "near-max",
        false,
        idle_declaring((Some(u64::MAX), Some(u64::MAX - 1))),
        std::time::Duration::ZERO,
        TEST_UNLOAD_BOUNDS.leave + std::time::Duration::from_secs(1),
    );
    assert_eq!(answered, unloaded());
    assert_eq!(
        marker,
        Some(save_points::Marker::Closed { run: "r-1".into() })
    );
}

/// A folder held at `0500` until this drops, which gives `0700` back, so a
/// failed test's guard can still empty it.
struct Unwritable<'a>(&'a std::path::Path);

impl<'a> Unwritable<'a> {
    fn new(folder: &'a std::path::Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let held = Self(folder);
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o500)).unwrap();
        held
    }
}

impl Drop for Unwritable<'_> {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let given = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o700));
        if !std::thread::panicking() {
            given.unwrap();
        }
    }
}

/// A scratch coordination root for one test, with the agent's run
/// directory made inside it as this test's user.
pub(crate) fn scratch_config(tag: &str) -> (ServiceConfig, crate::scratch::Scratch) {
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let mut config = unread_config();
    config.coordination_root = base.to_path_buf();
    config.root = base.join("root");
    std::fs::create_dir_all(&config.root).unwrap();
    std::fs::create_dir_all(config.run_directory()).unwrap();
    (config, base)
}

/// A stand-in constituent: `sleep` holding the run lock's description at
/// its fixed number, as a member or a worker does.
pub(crate) fn stand_in_holder(config: &ServiceConfig) -> std::process::Child {
    use std::os::unix::process::CommandExt;
    let lock = start::take_run_lock(&config.run_directory())
        .unwrap()
        .expect("a free run lock");
    let high = start::high(lock.raw()).unwrap();
    let raw = std::os::fd::AsRawFd::as_raw_fd(&high);
    let mut command = std::process::Command::new("/bin/sleep");
    command.arg("30");
    // SAFETY: dup2 is async-signal-safe.
    unsafe {
        command.pre_exec(move || start::place(raw, start::RUN_LOCK_FD));
    }
    command.spawn().unwrap()
}

/// A stand-in worker that binds the coordination socket and accepts, and
/// then answers nothing: a silent run.
fn silent_worker(config: &ServiceConfig) -> std::os::fd::OwnedFd {
    let socket = config.coordination_socket();
    std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
    let listener = nix::sys::socket::socket(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::SeqPacket,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
        None,
    )
    .unwrap();
    let address = nix::sys::socket::UnixAddr::new(&socket).unwrap();
    nix::sys::socket::bind(std::os::fd::AsRawFd::as_raw_fd(&listener), &address).unwrap();
    nix::sys::socket::listen(&listener, nix::sys::socket::Backlog::new(8).unwrap()).unwrap();
    listener
}

/// **The coordination root and every directory above it are held closed
/// before the run directory is made**, per Spec section 3: an open root,
/// sticky or not, or an open directory above it, refuses
/// `BoundaryUnverified` and makes nothing, and a closed one admits and
/// makes the run directory.
/// Judged against this test's uid, production's owner being uid 0.
/// Perturbation: drop the judgment from `prepare_run_directory` and the
/// open cases make the run directory.
#[test]
fn the_coordination_root_is_judged_before_any_lock() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-coord-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("run");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = unread_config();
    config.coordination_root = root.clone();
    let mode = |path: &std::path::Path, bits| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap()
    };
    for open in [0o775, 0o757, 0o777, 0o1777] {
        mode(&root, open);
        assert_eq!(
            prepare_run_directory(&config, me).err(),
            Some(LifecycleRefusal::BoundaryUnverified),
            "a coordination root of mode {open:o}, sticky or not"
        );
        assert!(
            !root.join("weaver.run").exists(),
            "and nothing is made in it"
        );
    }
    mode(&root, 0o755);
    assert!(
        prepare_run_directory(&config, me).is_ok(),
        "a closed root admits"
    );
    assert!(
        config.run_directory().is_dir(),
        "and the run directory stands"
    );
    mode(&base, 0o777);
    assert_eq!(
        prepare_run_directory(&config, me).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "an open directory above the root"
    );
    mode(&base, 0o755);
}

/// **The load's account carries the gate group, and refuses without it**, per
/// Spec section 6: every box carries a `root` user and a `root` group and no
/// `root-gate` group, so the account `root` resolves its user and its own
/// group and refuses on the gate group. Perturbation: take the gate's gid
/// from the agent's own group, and the account resolves.
#[test]
fn an_account_without_its_gate_group_refuses() {
    assert_eq!(
        AgentAccount::resolve("root").err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "no root-gate group stands"
    );
}

/// **The gate's door is laid `2750`, owned by the agent's account and grouped
/// to the gate group**, per Spec section 6: made where absent, repaired where
/// it stands at another mode, a `gate.sock` a dead gate left cleared, and a
/// link at its name refused. Judged with this test's uid and primary group,
/// production's being the agent's and the gate group's. Perturbation: lay the
/// door at `0750`, or leave the stale socket, or follow the link, and the
/// matching assertion fails.
#[test]
fn the_gates_door_is_laid_setgid_to_the_gate_group() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let me = nix::unistd::getuid().as_raw();
    let my_group = nix::unistd::getgid().as_raw();
    let base = std::env::temp_dir().join(format!("weaver-admin-door-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // The folder goes on a pass and on a panic alike.
    struct Removed(std::path::PathBuf);
    impl Drop for Removed {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _removed = Removed(base.clone());
    let run = base.join("weaver.run").join("a");
    std::fs::create_dir_all(&run).unwrap();
    // **The account's own group and its gate group differ**, so the door
    // shows which one it was given. The agent's own gid is one no group on a
    // box carries and this caller cannot take. Perturbation: lay the door
    // with `account.gid`, and the chown is refused or the gid read below is
    // not the gate group's.
    let account = crate::AgentAccount {
        uid: me,
        gid: u32::MAX - 1,
        gate_gid: my_group,
        home: base.clone(),
    };
    let door = start::prepare_gate_door(&run, &account).unwrap();
    assert_eq!(door, run.join("gate"));
    assert_eq!(start::gate_socket(&run), run.join("gate").join("gate.sock"));
    let laid = std::fs::symlink_metadata(&door).unwrap();
    assert!(laid.is_dir());
    assert_eq!(
        laid.mode() & 0o7777,
        0o2750,
        "the door is setgid and closed to others"
    );
    assert_eq!((laid.uid(), laid.gid()), (me, my_group));
    // A door another act left wider is repaired.
    std::fs::set_permissions(&door, std::fs::Permissions::from_mode(0o777)).unwrap();
    let stale = door.join("gate.sock");
    drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());
    assert!(std::fs::symlink_metadata(&stale).is_ok());
    start::prepare_gate_door(&run, &account).unwrap();
    assert_eq!(
        std::fs::symlink_metadata(&door).unwrap().mode() & 0o7777,
        0o2750,
        "a wider door is set back"
    );
    assert!(
        std::fs::symlink_metadata(&stale).is_err(),
        "a stale gate.sock is cleared"
    );
    // A link at the door's name is refused, and its target left as it was.
    std::fs::remove_dir(&door).unwrap();
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &door).unwrap();
    assert_eq!(
        start::prepare_gate_door(&run, &account).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "a link at the door's name"
    );
    assert_eq!(
        std::fs::metadata(&elsewhere).unwrap().mode() & 0o7777,
        0o700,
        "and the link's target is not repaired"
    );
}

/// A stand-in worker that answers each dial with the next scripted payload:
/// it accepts, reads the directive, and closes the exchange with the
/// answer, one connection per answer, as admin dials once per exchange.
fn answering_worker(
    config: &ServiceConfig,
    answers: Vec<weaver_types::Payload>,
) -> std::thread::JoinHandle<()> {
    let listener = silent_worker(config);
    std::thread::spawn(move || {
        for payload in answers {
            let Ok(raw) = nix::sys::socket::accept(std::os::fd::AsRawFd::as_raw_fd(&listener))
            else {
                return;
            };
            // SAFETY: accept answered a fresh descriptor this thread owns.
            let fd = unsafe { <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(raw) };
            let peer = channel::Coordination::adopt(fd);
            let Ok(request) = peer.recv() else { return };
            let _ = peer.send(&weaver_types::OrganEnvelope {
                exchange: request.exchange,
                position: weaver_types::Position::Close,
                payload,
            });
        }
    })
}

/// A worker that answers as `answering_worker` does and keeps every
/// directive it was sent, so a test reads what admin directed.
pub(crate) fn recording_worker(
    config: &ServiceConfig,
    answers: Vec<weaver_types::Payload>,
) -> std::thread::JoinHandle<Vec<weaver_types::Payload>> {
    timed_worker(
        config,
        answers
            .into_iter()
            .map(|payload| (std::time::Duration::ZERO, payload))
            .collect(),
    )
}

/// `recording_worker`, each answer sent its delay after the directive it
/// answers was read, so a test can place an answer against admin's bounds.
fn timed_worker(
    config: &ServiceConfig,
    answers: Vec<(std::time::Duration, weaver_types::Payload)>,
) -> std::thread::JoinHandle<Vec<weaver_types::Payload>> {
    let listener = silent_worker(config);
    nix::fcntl::fcntl(
        &listener,
        nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK),
    )
    .unwrap();
    std::thread::spawn(move || {
        let mut directed = Vec::new();
        for (delay, payload) in answers {
            // A dial that never comes ends the worker rather than hanging
            // the test that joins it.
            let Some(raw) = accept_within(&listener, std::time::Duration::from_secs(5)) else {
                break;
            };
            let fd = unsafe { <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(raw) };
            let peer = channel::Coordination::adopt(fd);
            let Ok(request) = peer.recv() else { break };
            directed.push(request.payload);
            std::thread::sleep(delay);
            let _ = peer.send(&weaver_types::OrganEnvelope {
                exchange: request.exchange,
                position: weaver_types::Position::Close,
                payload,
            });
        }
        directed
    })
}

/// One dial accepted on a non-blocking listener within `bound`, or none.
fn accept_within(
    listener: &std::os::fd::OwnedFd,
    bound: std::time::Duration,
) -> Option<std::os::fd::RawFd> {
    let deadline = std::time::Instant::now() + bound;
    loop {
        match nix::sys::socket::accept(std::os::fd::AsRawFd::as_raw_fd(listener)) {
            Ok(raw) => return Some(raw),
            Err(nix::errno::Errno::EAGAIN) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}

fn report() -> weaver_types::SavePointReport {
    weaver_types::SavePointReport {
        idle_since: None,
        prompt: weaver_types::HeldPrompt::None,
        save_point: "ab".into(),
        name: "ab.save-point".into(),
        run: weaver_types::RunId("r-1".into()),
        sequence: 5,
        turn: 1,
        event_run: weaver_types::RunId("r-1".into()),
        position: 7,
        entries: None,
        files: None,
    }
}

/// **An unload whose leave save point is not taken does not complete**,
/// per Spec section 3 on the operator's ruling of 2026-10-06 on #1 (A3.0
/// item 6): the harness's `SavePointNotTaken` returns as the verb's
/// refusal, no escalation ends the run, and the holder keeps the run
/// lock; **`force-unload` directs the leave with `forced`** and completes,
/// the escalation ending what still holds the lock. Perturbations: treat
/// the refusal as silence and the first case escalates, the holder
/// ending; send `forced: false` from `force_unload` and the second
/// assertion fails; note no run before the leave and the refused unload's
/// act record names none (Spec section 8, the act record's `run`).
#[test]
fn an_unload_without_its_save_point_stops_and_a_forced_one_completes() {
    if crate::test_isolation::isolated!(
        an_unload_without_its_save_point_stops_and_a_forced_one_completes
    ) {
        return;
    }
    let (config, _scratch) = scratch_config("unload-stops");
    let mut holder = stand_in_holder(&config);
    let open = save_points::Marker::Open {
        run: "run-directed".into(),
    };
    save_points::write_marker(&config.root, Some(&open)).unwrap();
    let _ = acts::ActStart::draw();
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Refusal(LifecycleRefusal::SavePointNotTaken {
                missed: weaver_types::SavePointLeg::Finished,
            }),
        ],
    );
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Finished,
        })
    );
    let directed = worker.join().unwrap();
    assert!(matches!(
        directed[1],
        weaver_types::Payload::Directive(LifecycleDirective::Leave { forced: false, .. })
    ));
    assert_eq!(
        acts::noted_run().as_deref(),
        Some("run-directed"),
        "the refused leave's record names the run it was directed at"
    );
    assert!(
        start::run_lock_held(&config.run_directory()).unwrap(),
        "the run stays open, its lock held"
    );
    assert!(
        holder.try_wait().unwrap().is_none(),
        "the holder was not ended"
    );

    // The first worker's name goes before the second binds it, and an
    // open marker stands, which the forced unload closes as forced even
    // through the escalation (Codex on #94, round 1).
    let _ = std::fs::remove_file(config.coordination_socket());
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: None,
                forced: true,
                no_state: false,
            }),
        ],
    );
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, true),
        Ok(LifecycleAnswer::State {
            state: weaver_types::AgentState::Unloaded,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
        })
    );
    let directed = worker.join().unwrap();
    assert!(
        matches!(
            directed[1],
            weaver_types::Payload::Directive(LifecycleDirective::Leave { forced: true, .. })
        ),
        "the forced unload directs a forced leave: {directed:?}"
    );
    let _ = holder.wait();
    assert!(!start::run_lock_held(&config.run_directory()).unwrap());
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Forced { run: "r-1".into() }),
        "the escalated forced unload still closes the marker as forced"
    );

    // **A marker that cannot be written refuses the unload** (Codex on
    // #94, round 2, the load's class at the other end): the root made
    // unwritable, an open marker standing, the forced unload ends the
    // run and answers `BoundaryUnverified` rather than unloaded.
    // Perturbation: log the failed write and answer unloaded again.
    let _ = std::fs::remove_file(config.coordination_socket());
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-2".into() }),
    )
    .unwrap();
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: None,
                forced: true,
                no_state: false,
            }),
        ],
    );
    let unwritable = Unwritable::new(&config.root);
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    drop(unwritable);
    let _ = worker.join();
    let _ = holder.wait();
    if nix::unistd::getuid().is_root() {
        // Root writes through the mode; the case cannot stand as root.
        assert!(answered.is_ok());
    } else {
        assert_eq!(answered, Err(LifecycleRefusal::BoundaryUnverified));
        assert_eq!(
            save_points::read_marker(&config.root),
            Some(save_points::Marker::Open { run: "r-2".into() }),
            "the marker stands as it was"
        );
    }
}

/// **A save point the worker refuses still names its run** (Spec section 8,
/// the act record's `run`): the open marker's run is noted before the
/// directive goes, so the refused act's record names the run it was
/// directed at. Perturbation: drop the note and the record names none.
#[test]
fn a_refused_save_point_names_the_run_it_was_directed_at() {
    if crate::test_isolation::isolated!(a_refused_save_point_names_the_run_it_was_directed_at) {
        return;
    }
    let (config, _scratch) = scratch_config("save-point-refused-run");
    let agent = AgentName("alpha".into());
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Refusal(LifecycleRefusal::SavePointNotTaken {
                missed: weaver_types::SavePointLeg::Finished,
            }),
        ],
    );
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open {
            run: "run-saved".into(),
        }),
    )
    .unwrap();
    let _ = acts::ActStart::draw();
    assert_eq!(
        save_point(&config, &agent),
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Finished,
        })
    );
    let _ = worker.join();
    assert_eq!(acts::noted_run().as_deref(), Some("run-saved"));
    let _ = holder.kill();
    let _ = holder.wait();
}

/// **The `save-point` verb asks the running worker and answers the
/// report only once it is published**, per Spec sections 2 and 6: one
/// directive, one answer, out of order where no run stands, a refusal
/// where the publication cannot be made, and the report where it is: with
/// the reported file in a scratch territory's room, the verb answers
/// `SavePointTaken` and the manifest holds its line as arrived on demand
/// at the event's position. Perturbations: drop the run-lock check and
/// the second case dials an absent worker and answers `Unanswered`
/// instead; answer the report whatever the publication did and the third
/// assertion sees `SavePointTaken`; refuse whatever the publication did
/// and the last case refuses.
#[test]
fn the_save_point_verb_answers_the_report_and_is_out_of_order_without_a_run() {
    let (config, _scratch) = scratch_config("save-point-verb");
    let agent = AgentName("alpha".into());
    assert_eq!(
        save_point(&config, &agent),
        Err(LifecycleRefusal::OutOfOrder),
        "no run, no save point"
    );
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken { report: report() }),
        ],
    );
    // This box holds no member account and the fixture no room, so
    // nothing is published and the verb refuses rather than answering a
    // report of a save point that stands in the room alone (Codex on
    // #94, round 1); the directive reached the worker all the same.
    // A save point taken and not published is named so (the #94
    // survey's S12), as the unload names it. The marker stands open on the
    // report's run, so the refusal is this run's row (yes, not landed), not
    // another run's (S17).
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open {
            run: report().event_run.0,
        }),
    )
    .unwrap();
    let answered = save_point(&config, &agent);
    assert_eq!(
        answered,
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Published,
        }),
        "answers only a published save point"
    );
    let directed = worker.join().unwrap();
    // The verb observes first, by the verb table (3.0), then directs.
    assert!(matches!(
        directed[0],
        weaver_types::Payload::Directive(LifecycleDirective::Observe)
    ));
    assert!(matches!(
        directed[1],
        weaver_types::Payload::Directive(LifecycleDirective::SavePoint { .. })
    ));
    let _ = holder.kill();
    let _ = holder.wait();
    // The reported file stands in the territory's room and the report is
    // the open marker's run's: it publishes as on demand, and the verb
    // answers the report.
    let (config, report, _base) = territory_with_one_room_file("save-point-verb-published");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open {
            run: report.event_run.0.clone(),
        }),
    )
    .unwrap();
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken {
                report: report.clone(),
            }),
        ],
    );
    let answered = save_point(&config, &agent);
    let _ = worker.join();
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(
        answered,
        Ok(LifecycleAnswer::SavePointTaken {
            report: report.clone()
        })
    );
    let lines = manifest_lines(&config);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (
            lines[0].digest.as_str(),
            lines[0].arrived,
            lines[0].position.clone()
        ),
        (
            report.save_point.as_str(),
            save_points::Arrival::Demand,
            Some((report.event_run.0.clone(), report.position))
        )
    );
    // **The scan's count is in `admin.log`** (S16): a `publish` line naming
    // the room's one finished name. Perturbation: record no count and it is
    // missing.
    let log = std::fs::read_to_string(config.territory.join("admin.log")).unwrap();
    assert!(
        log.lines().any(|line| {
            let line: serde_json::Value = serde_json::from_str(line).unwrap();
            line["verb"] == "publish" && line["outcome"] == "the room holds 1 finished names"
        }),
        "{log}"
    );
}

/// **A save point reported for another run publishes as recovered and the
/// verb answers none** (S17, the operator's ruling of 2026-10-14 on #140;
/// 3.0, the `save-point` verb's publication): the marker stands open on
/// `r-2`, the worker reports a save point of `r-1`, and the file publishes
/// with no position and arrived recovered, the verb refusing
/// `SavePointNotTaken` naming `published`. Perturbation: accept the report
/// whatever its run, and the line arrives on demand with the report's
/// position and the verb answers it.
#[test]
fn a_save_point_reported_for_another_run_publishes_as_recovered() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("save-point-verb-foreign");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-2".into() }),
    )
    .unwrap();
    assert_ne!(report.event_run.0, "r-2");
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken {
                report: report.clone(),
            }),
        ],
    );
    let answered = save_point(&config, &agent);
    let _ = worker.join();
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(
        answered,
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Published,
        })
    );
    let lines = manifest_lines(&config);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (
            lines[0].digest.as_str(),
            lines[0].arrived,
            lines[0].position.clone()
        ),
        (
            report.save_point.as_str(),
            save_points::Arrival::Recovered,
            None
        )
    );
}

/// **A marker that does not read refuses the verb before anything is
/// published** (S17; 3.0, the `save-point` verb's publication): the report
/// cannot be judged this run's or another's, so the file stays in the room
/// for the next verb, never minted recovered on a read that failed.
/// Perturbation: read a failed marker as no match, and the file publishes
/// as recovered.
#[test]
fn a_save_point_over_a_marker_that_does_not_read_refuses_and_publishes_nothing() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("save-point-verb-unread-marker");
    std::fs::write(config.root.join(save_points::MARKER), b"not a marker").unwrap();
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken {
                report: report.clone(),
            }),
        ],
    );
    let answered = save_point(&config, &agent);
    let _ = worker.join();
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered, Err(LifecycleRefusal::BoundaryUnverified));
    assert!(manifest_lines(&config).is_empty(), "nothing is published");
}

/// **A force refused before `Left` answers at once** (the #99 area 1
/// review, K3): a worker refusing the forced leave `ActivityNotAtRest`,
/// its run plainly standing, is answered without the after-left wait.
/// Perturbation: wait on every refusal again and the verb takes the
/// whole wait.
#[test]
fn a_force_refused_before_left_answers_without_the_wait() {
    let (config, _scratch) = scratch_config("forced-not-at-rest");
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Active,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Refusal(LifecycleRefusal::ActivityNotAtRest),
        ],
    );
    let bounds = UnloadBounds {
        after_left: std::time::Duration::from_secs(5),
        ..TEST_UNLOAD_BOUNDS
    };
    let started = std::time::Instant::now();
    let answered = unload_within(&config, bounds, true);
    let took = started.elapsed();
    let _ = worker.join();
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered, Err(LifecycleRefusal::ActivityNotAtRest));
    assert!(
        took < std::time::Duration::from_secs(3),
        "answered in {took:?}, inside the five-second wait"
    );
}

/// **A force does not depend on the territory** (the operator's ruling of
/// 2026-10-08 on #99, K5): with the territory at a mode the judgment
/// refuses, every other verb refuses at the configuration, while the
/// force's configuration stands marked unjudged; the force over a run
/// already ended publishes nothing from the room, writes no `admin.log`
/// line, and leaves the marker as it stands (3.0, S0d x force-unload).
/// Perturbation: judge the territory
/// for the force too and its configuration refuses.
#[test]
fn a_force_ends_the_run_where_the_territory_does_not_judge() {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let mine = nix::unistd::getegid().as_raw();
    let base = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-force-unjudged-{}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let room = territory.join(save_points::ROOM);
    std::fs::create_dir(&room).unwrap();
    let bytes = save_points::tests::save_point("r-1", 1, 0, 1_000_000_000, b"room");
    let digest = save_points::judge(&bytes).unwrap().digest;
    std::fs::write(room.join(format!("{digest}.save-point")), &bytes).unwrap();
    std::fs::set_permissions(&territory, std::fs::Permissions::from_mode(0o711)).unwrap();
    let groups = TerritoryGroups {
        access: mine,
        state: mine,
    };
    assert_eq!(
        load_service_config_judged(&base, "alpha", me, Some(groups), false, true).err(),
        Some(LifecycleRefusal::BoundaryUnverified),
        "every other verb refuses the drifted territory"
    );
    let mut config = load_service_config_judged(&base, "alpha", me, Some(groups), true, true)
        .expect("the force's configuration stands");
    assert!(config.territory_unjudged);
    config.coordination_root = base.join("coordination");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    // The publication runs as this uid, so only the unjudged mark keeps
    // it from the room.
    TEST_PUBLICATION.with(|cell| {
        cell.set(Some((
            me,
            save_points::Owner {
                uid: me,
                gid: nix::unistd::getgid().as_raw(),
            },
        )))
    });
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, true),
        Ok(unloaded_answer())
    );
    record(&config, "force-unload", "unloaded");
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() })
    );
    assert!(
        room.join(format!("{digest}.save-point")).exists(),
        "nothing is published from the unjudged territory"
    );
    assert!(
        !territory.join("admin.log").exists(),
        "nothing is written there"
    );
    // Without its groups the force still stands.
    assert!(
        load_service_config_judged(&base, "alpha", me, None, true, true)
            .expect("stands")
            .territory_unjudged
    );
}

/// **The marker where the run already ended**, per Spec section 3: with the
/// lock free and an open marker standing, `unload` and `force-unload` both
/// answer unloaded and leave it open as the unclean stop it is, a force on an
/// agent already down having ended nothing (3.0, S0d x force-unload); and a
/// forced leave refused `DescriptorsUnusable` by a harness that then goes
/// down concludes as no answer, the marker left open and the refusal
/// returned (3.0, the conclusion: a leave refused in S7). Perturbations:
/// close the marker forced on the lock-free force and the second marker
/// reads forced; close it on the refusal, as before 3.0, and the third
/// does.
#[test]
fn the_marker_where_the_run_already_ended() {
    let (config, _scratch) = scratch_config("forced-ended");
    let open = |run: &str| save_points::Marker::Open { run: run.into() };
    save_points::write_marker(&config.root, Some(&open("r-1"))).unwrap();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, false);
    assert!(matches!(
        answered,
        Ok(LifecycleAnswer::State {
            state: weaver_types::AgentState::Unloaded,
            ..
        })
    ));
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(open("r-1")),
        "an unforced verb leaves the unclean stop for the next load"
    );
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    assert!(matches!(
        answered,
        Ok(LifecycleAnswer::State {
            state: weaver_types::AgentState::Unloaded,
            ..
        })
    ));
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(open("r-1")),
        "a force on an agent already down leaves the marker as it stands"
    );
    // The refusal arm: the holder keeps the lock while the worker
    // refuses the leave past `Left`, a drain that failed being one such
    // refusal, then goes down inside the after-left wait. A refusal
    // answered before `Left` is never waited on (K3).
    save_points::write_marker(&config.root, Some(&open("r-2"))).unwrap();
    let _ = std::fs::remove_file(config.coordination_socket());
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Refusal(LifecycleRefusal::DescriptorsUnusable { word: None }),
        ],
    );
    // **The holder goes down once the leave is answered** (#113, section
    // 1): it was a 100 ms sleep, which under load could outrun the 300 ms
    // after-left wait. The worker's thread ends once it has answered the
    // observation and the leave, so the kill follows the refusal; the wait
    // on it is bounded, so a regression fails rather than hangs.
    let (answered_leave, leave_answered) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let directed = worker.join();
        let _ = answered_leave.send(());
        directed
    });
    let ender = std::thread::spawn(move || {
        let in_time = leave_answered
            .recv_timeout(std::time::Duration::from_secs(5))
            .is_ok();
        let _ = holder.kill();
        let _ = holder.wait();
        in_time
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    assert!(
        ender.join().unwrap(),
        "the worker answered the leave inside the bound"
    );
    let _ = worker.join();
    assert!(matches!(
        answered,
        Err(LifecycleRefusal::DescriptorsUnusable { word: None })
    ));
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(open("r-2")),
        "a leave refused in S7 leaves the marker open"
    );
}

/// **The member's group set is its own group alone**, per Spec section 6
/// on the operator's ruling of 2026-10-08 on #1 (the custody audit's
/// G11): the territory is `0710` under the state group, the member's own
/// primary group, so the member needs no other group to reach its room,
/// and the access group, which reads the logs and the
/// published save points, is not the member's. Perturbation: put the
/// access group back beside the member's own and the assertion fails.
#[test]
fn the_members_group_set_carries_no_access_group() {
    let member = inventory::MemberAccount {
        uid: 1501,
        gid: 1501,
    };
    assert_eq!(member_groups(member), [1501]);
}

/// **A clean unload whose leave save point did not publish does not
/// complete**, per Spec section 3 on A3.0 item 6 (Codex on #94, round 9):
/// the worker answers `Left` naming a save point, the publication refuses
/// (here the scratch inventory's refusal; on a box, a room file past the
/// bound or any publication that does not land), the verb refuses
/// `SavePointNotTaken` naming the publication and the marker stays open,
/// so the next load records `NoCleanUnload`. The forced unload's case,
/// no save point reported, is `the_marker_where_the_run_already_ended`.
/// Perturbation: discard the publication's result again and the verb
/// answers unloaded with the marker closed.
#[test]
fn a_clean_unload_whose_save_point_did_not_publish_stops() {
    let (config, _scratch) = scratch_config("unload-unpublished");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: Some(report()),
                forced: false,
                no_state: false,
            }),
        ],
    );
    let ender = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _ = holder.kill();
        let _ = holder.wait();
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, false);
    ender.join().unwrap();
    let _ = worker.join();
    assert_eq!(
        answered,
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Published,
        })
    );
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() }),
        "the marker stays open for the next load's reset"
    );
    // The helper's own cases: a reported digest among the lines passes,
    // one missing or a refused publication names it, none reported passes.
    let line = save_points::ManifestLine {
        idle_since: None,
        prompt: crate::save_points::LinePrompt::Absent,
        ordinal: 1,
        digest: "ab".into(),
        name: "x".into(),
        stamp: save_points::Stamp {
            run: "r-1".into(),
            sequence: 5,
            turn: 1,
            schema: String::new(),
            files: None,
            wall_ns: 0,
        },
        position: None,
        arrived: save_points::Arrival::Leave,
        entries: None,
        changes_given_up: 0,
    };
    let reports = vec![(report(), save_points::Arrival::Leave)];
    assert_eq!(unpublished_leave(&reports, &Ok(vec![line])), None);
    assert_eq!(unpublished_leave(&reports, &Ok(vec![])), Some("ab".into()));
    assert_eq!(
        unpublished_leave(&reports, &Err(LifecycleRefusal::BoundaryUnverified)),
        Some("ab".into())
    );
    assert_eq!(
        unpublished_leave(&[], &Err(LifecycleRefusal::BoundaryUnverified)),
        None
    );
}

/// A configuration over a judged scratch territory whose room holds one
/// sound finished save point, with a run directory beside it and the
/// publication run as this test's uid; answers the config, the room
/// file's report and the base, removed when it drops.
pub(crate) fn territory_with_one_room_file(
    tag: &str,
) -> (
    ServiceConfig,
    weaver_types::SavePointReport,
    crate::scratch::Scratch,
) {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    let room = territory.join(save_points::ROOM);
    std::fs::create_dir(&room).unwrap();
    let bytes = save_points::tests::save_point("r-1", 5, 1, 1_000_000_000, b"room");
    let digest = save_points::judge(&bytes).unwrap().digest;
    std::fs::write(room.join(format!("{digest}.save-point")), &bytes).unwrap();
    let mut config =
        load_service_config_at(&base, "alpha", me, nix::unistd::getegid().as_raw()).unwrap();
    config.coordination_root = base.join("coordination");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    TEST_PUBLICATION.with(|cell| {
        cell.set(Some((
            me,
            save_points::Owner {
                uid: me,
                gid: nix::unistd::getgid().as_raw(),
            },
        )))
    });
    let report = weaver_types::SavePointReport {
        idle_since: None,
        save_point: digest.clone(),
        name: format!("{digest}.save-point"),
        ..report()
    };
    (config, report, base)
}

/// **A tables install restores the latest save point, or refuses
/// `NoSavePoint`** (`weaver-admin-operator-contract` section 8.18, steps 3 and
/// 4): the room's file is published as a load publishes it, then selected,
/// and the selected line's `prompt` is kept for the run's own line, here a
/// recovered line's, which names none; a territory with no save point
/// refuses `NoSavePoint` and keeps nothing.
///
/// Perturbations: select before publishing, and the first case refuses
/// `NoSavePoint`; keep no prompt, and `restored_prompt` reads `None`.
#[test]
fn a_tables_install_restores_the_latest_or_refuses_no_save_point() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("tables-select");
    let mut standing = Standing::default();
    let selected = select_for_tables(&config, &agent, "install-tables", &mut standing)
        .expect("the room's save point is published and selected");
    assert_eq!(selected.line.digest, report.save_point);
    assert_eq!(
        standing.restored_prompt,
        Some(save_points::LinePrompt::Absent),
        "a recovered line names no prompt"
    );
    let (config, report, _base) = territory_with_one_room_file("tables-none");
    std::fs::remove_file(config.territory.join(save_points::ROOM).join(&report.name)).unwrap();
    let mut standing = Standing::default();
    assert_eq!(
        select_for_tables(&config, &agent, "install-tables", &mut standing).err(),
        Some(LifecycleRefusal::NoSavePoint)
    );
    assert_eq!(standing.restored_prompt, None);
}

/// **A tables install with save points still waiting in the room refuses
/// before it selects** (`weaver-admin-operator-contract` section 8.18, step
/// 3, as a load from S0d refuses): a room file the copy cannot publish
/// defers, so the install refuses `BoundaryUnverified` and never reaches the
/// selection, keeping no restored prompt. Perturbation: drop the deferral's
/// gate from `select_for_tables`, and the install selects nothing and
/// refuses `NoSavePoint`.
#[test]
fn a_tables_install_with_save_points_waiting_refuses() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("tables-deferred");
    let room = config.territory.join(save_points::ROOM).join(&report.name);
    let mut bytes = std::fs::read(&room).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&room, &bytes).unwrap();
    let mut standing = Standing::default();
    assert_eq!(
        select_for_tables(&config, &agent, "install-tables", &mut standing).err(),
        Some(LifecycleRefusal::BoundaryUnverified)
    );
    assert_eq!(standing.restored_prompt, None);
    assert!(room.exists(), "the file stays for the operator");
}

/// **`restore` reads its save point before any lock** (`weaver-admin-Spec`
/// section 2, the operator's answer of 2026-12-02): an input that is empty,
/// out of its one line's shape or past its bound refuses `RestoreUnnamed`,
/// and no lock file is made. Perturbation: take the invocation lock before
/// the read, and the run directory gains `admin.lock`.
#[test]
fn restores_name_is_read_before_any_lock() {
    let agent = AgentName("alpha".into());
    let (config, _report, _base) = territory_with_one_room_file("restore-unnamed");
    let listed = |config: &ServiceConfig| -> Vec<_> {
        std::fs::read_dir(config.run_directory())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name())
            .collect()
    };
    let before = listed(&config);
    for input in [
        &b""[..],
        b"\n",
        b"{\"save_point\":\"\"}\n",
        b"{\"save_point\":\"a/b\"}\n",
        b"{\"save_point\":\"x\"}\n{\"save_point\":\"y\"}\n",
    ] {
        assert_eq!(
            restore(&config, &agent, input).err(),
            Some(LifecycleRefusal::RestoreUnnamed),
            "{}",
            String::from_utf8_lossy(input)
        );
    }
    assert_eq!(before, listed(&config), "no lock file is made");
    assert!(manifest_lines(&config).is_empty(), "nothing is published");
}

/// **`restore` changes nothing on a live agent** (`weaver-admin-Spec`
/// section 4): while a run holds the run lock it refuses `AgentRunning`,
/// and the room's file stays unpublished. Perturbation: go on past a lock
/// that is held, and the room's file publishes.
#[test]
fn restore_refuses_while_a_run_holds_the_run_lock() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("restore-running");
    let mut holder = stand_in_holder(&config);
    let named = format!("{{\"save_point\":\"{}\"}}\n", report.save_point);
    let answered = restore(&config, &agent, named.as_bytes());
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered.err(), Some(LifecycleRefusal::AgentRunning));
    assert!(manifest_lines(&config).is_empty(), "nothing is published");
}

/// **`restore` recovers the room before it names** (`weaver-admin-Spec`
/// section 4, as a load from S0d recovers it): a finished save point left
/// in the member's room publishes as recovered, and the name then finds it
/// on the manifest. The inventory before it needs the member's account, which
/// a test box does not carry, so this enters past it. Perturbation: skip the
/// recovery, and the digest names nothing the manifest or `save-points/`
/// holds.
#[test]
fn restore_recovers_the_room_before_it_names() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("restore-recovers");
    let mine = save_points::Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };
    let answered = name_recovering(&config, &agent, &report.save_point, mine);
    let lines = manifest_lines(&config);
    assert_eq!(lines.len(), 1, "{answered:?}");
    assert_eq!(
        (lines[0].digest.as_str(), lines[0].arrived),
        (report.save_point.as_str(), save_points::Arrival::Recovered)
    );
    assert_eq!(
        answered,
        Ok(LifecycleAnswer::RestoreNamed {
            save_point: report.save_point.clone(),
            name: lines[0].name.clone(),
        })
    );
}

/// **A `restore` gives up the turns that no save point holds, and no others**
/// (`weaver-admin-Spec` section 4, `weaver-state-Spec` section 3.1), through
/// the verb's own path and the load's own look at the room. A changes file
/// lands at the next load. Naming the latest save point gives it up, although
/// the file follows that very save point. A second load still passes over it
/// where the run between them left no file of its own. The turns of a run
/// after the `restore` land. A new save point ends what was given up, so a
/// file numbered from one again lands too. Perturbations: write no
/// line where the latest is named, and the given-up turns come back; take
/// `land` from the line's arrival alone, and the later run's turns are lost.
#[test]
fn a_restore_gives_up_the_unsaved_turns_and_no_later_ones() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("restore-gives-up");
    let mine = save_points::Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };
    let room = config.territory.join(save_points::ROOM);
    let latest = || {
        manifest_lines(&config)
            .into_iter()
            .max_by_key(|line| line.ordinal)
    };
    let lands = || lands_changes(&config, &[], latest().as_ref()).unwrap();
    assert!(!lands(), "nothing stands");
    publish_from_room(&config, &agent, &[]).unwrap();
    std::fs::write(room.join("changes-3"), b"").unwrap();
    for strange in [
        "changes-",
        "changes-07",
        "changes-9x",
        ".new-changes-8",
        "changes-+5",
    ] {
        std::fs::write(room.join(strange), b"").unwrap();
    }
    assert!(lands(), "the crash's turns land");
    // The operator names the save point that is the latest already.
    name_recovering(&config, &agent, &report.save_point, mine).unwrap();
    let lines = manifest_lines(&config);
    assert_eq!(lines.len(), 2, "the latest is named again: {lines:?}");
    assert_eq!(
        (lines[1].arrived, lines[1].changes_given_up),
        (save_points::Arrival::Restore, 3)
    );
    assert!(!lands(), "they are given up");
    assert!(!lands(), "and stay so where the next run left no file");
    // Nothing is left to give up, so the same name writes no third line.
    name_recovering(&config, &agent, &report.save_point, mine).unwrap();
    assert_eq!(manifest_lines(&config).len(), 2);
    // A run after the restore crashed too: its turns land.
    std::fs::write(room.join("changes-4"), b"").unwrap();
    assert!(lands(), "a later run's turns are not given up");
    // A save point of that run removes every file, and the numbers start again.
    for file in ["changes-3", "changes-4"] {
        std::fs::remove_file(room.join(file)).unwrap();
    }
    assert!(!lands());
    let bytes = save_points::tests::save_point("r-2", 9, 1, 2_000_000_000, b"later");
    let digest = save_points::judge(&bytes).unwrap().digest;
    std::fs::write(room.join(format!("{digest}.save-point")), &bytes).unwrap();
    publish_from_room(&config, &agent, &[]).unwrap();
    std::fs::write(room.join("changes-1"), b"").unwrap();
    assert!(lands(), "file 1 after file 3 was given up lands");
}

/// **`restore` empties every channel's conversation before it names**
/// (`weaver-admin-Spec` section 4, a channel's conversation): the save
/// point's routes come back, so no setting outlives them, and the act's
/// final `admin.log` line names `conversations` emptied once; a name the
/// manifest refuses keeps them. Perturbations: drop the emptying from
/// `name_recovering`, and the file stands after the name; empty before the
/// naming, and the refused name loses the settings.
#[test]
fn restore_empties_the_conversations_before_it_names() {
    let agent = AgentName("alpha".into());
    let (config, report, _base) = territory_with_one_room_file("restore-empties");
    let _ = conversations::take_emptied();
    conversations::write(
        config.territory_fd().unwrap(),
        config.file_owner(),
        &[weaver_types::conversation::ConversationLine {
            channel: 1,
            conversation: "c-1".into(),
            uid: 1000,
        }],
    )
    .unwrap();
    let file = config.territory.join(conversations::FILE);
    assert!(file.exists());
    let mine = save_points::Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };
    // A name the manifest refuses keeps every setting.
    let refused = name_recovering(&config, &agent, &"ab".repeat(32), mine);
    assert!(refused.is_err(), "{refused:?}");
    assert!(file.exists(), "a refused name keeps the settings");
    assert!(!conversations::take_emptied());
    let answered = name_recovering(&config, &agent, &report.save_point, mine);
    assert!(answered.is_ok(), "{answered:?}");
    assert!(!file.exists());
    assert!(conversations::take_emptied());
    assert!(!conversations::take_emptied(), "the note is taken once");
}

/// **A setting is kept first, and a 65th channel refuses naming `count`**
/// (`weaver-admin-operator-contract` section 8.19, steps 3 and 4): the
/// channel's line replaced in place, cleared by a null, and nothing written
/// where the file holds sixty-four channels already.
/// Perturbation: keep past the bound, and the 65th line is written.
#[test]
fn a_setting_is_kept_and_a_sixty_fifth_channel_refuses() {
    let (config, _report, _base) = territory_with_one_room_file("set-conversation");
    let territory = config.territory_fd().unwrap();
    let read = || conversations::read(territory, config.access_gid).unwrap();
    conversations::keep(&config, 3, Some("c-3"), 1000).unwrap();
    conversations::keep(&config, 3, Some("c-3b"), 1001).unwrap();
    assert_eq!(
        read(),
        vec![weaver_types::conversation::ConversationLine {
            channel: 3,
            conversation: "c-3b".into(),
            uid: 1001,
        }]
    );
    conversations::keep(&config, 3, None, 1000).unwrap();
    assert!(!config.territory.join(conversations::FILE).exists());
    for channel in 1..=64 {
        conversations::keep(&config, channel, Some("c"), 1000).unwrap();
    }
    let before = std::fs::read(config.territory.join(conversations::FILE)).unwrap();
    assert_eq!(
        conversations::keep(&config, 65, Some("c"), 1000),
        Err(LifecycleRefusal::ConversationRefused {
            cause: weaver_types::ConversationInput::Count
        })
    );
    assert_eq!(
        std::fs::read(config.territory.join(conversations::FILE)).unwrap(),
        before
    );
    conversations::keep(&config, 64, Some("d"), 1000).unwrap();
    assert_eq!(read().len(), 64);
}

/// **An install's `Seeding` run that has not concluded refuses a setting**
/// (`weaver-admin-operator-contract` section 8.19, the planning seat's answer
/// of 2026-12-17): where `seeding.pending` stands and a run holds the run
/// lock, or the room holds a save point not yet published,
/// `set-conversation` refuses `InvocationInFlight`, keeping nothing and the
/// record standing; with the lock free and the room drained the record is
/// stale, removed, and the setting kept; and with no record a run holding
/// the lock beside a waiting room file is a serving run's, the setting kept.
/// `mark_pending` writes the record and `settle` removes it, an absent one
/// included.
///
/// Perturbations: drop the run lock's look, and the orphan case keeps the
/// setting; drop the room's look, and the waiting case keeps it; refuse
/// without the record, and the serving case refuses; leave a stale record
/// standing, and it is still there after the setting.
///
/// In its own process: the setting takes the run lock and lets it go, and a
/// child that another test thread forks in between holds that description
/// until its own exec, so the next take here met a held lock.
#[test]
fn an_unconcluded_install_refuses_a_setting() {
    if crate::test_isolation::isolated!(an_unconcluded_install_refuses_a_setting) {
        return;
    }
    let (config, report, _base) = territory_with_one_room_file("set-pending");
    let room_file = config.territory.join(save_points::ROOM).join(&report.name);
    let record = config.territory.join(conversations::PENDING);
    let file = config.territory.join(conversations::FILE);
    let line = &b"{\"channel\":2,\"conversation\":\"c-2\"}\n"[..];
    let set = || {
        let answered = conversations::set(&config, line);
        let _ = conversations::take_setting();
        answered
    };
    let refused = Err(LifecycleRefusal::InvocationInFlight);

    // No record: a run holding the lock beside a waiting room file is a
    // serving run's, and the setting is kept.
    let mut holder = stand_in_holder(&config);
    let serving = set();
    let _ = holder.kill();
    let _ = holder.wait();
    assert!(serving.is_ok(), "no record, no refusal: {serving:?}");
    std::fs::remove_file(&file).unwrap();

    conversations::mark_pending(&config, "install-tables").unwrap();
    assert_eq!(
        std::fs::read_to_string(&record).unwrap(),
        "install-tables\n"
    );
    {
        use std::os::unix::fs::MetadataExt as _;
        let metadata = std::fs::symlink_metadata(&record).unwrap();
        assert_eq!(
            (metadata.mode() & 0o7777, metadata.gid()),
            (0o640, config.access_gid),
            "written as conversations is"
        );
    }
    assert!(
        !config.territory.join("seeding.pending.partial").exists(),
        "no temporary is left"
    );
    // The room holds the run's save point, not yet published.
    assert_eq!(set(), refused, "a save point waits in the room");
    assert!(!file.exists(), "nothing kept");
    assert!(record.exists());
    // **A reboot keeps the record** (the planning seat's note of
    // 2026-12-17): the run directory, a tmpfs, comes back empty, and the
    // record read from the territory still refuses while the save point
    // waits.
    std::fs::remove_dir_all(config.run_directory()).unwrap();
    std::fs::create_dir_all(config.run_directory()).unwrap();
    assert_eq!(
        set(),
        refused,
        "after a reboot, a save point waits in the room"
    );
    assert!(!file.exists(), "nothing kept");
    assert!(record.exists());
    // The orphan stands, the room drained.
    std::fs::remove_file(&room_file).unwrap();
    let mut holder = stand_in_holder(&config);
    let orphan = set();
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(orphan, refused, "the run lock is held");
    assert!(!file.exists(), "nothing kept");
    assert!(record.exists());
    // Concluded: the lock free and the room drained.
    assert_eq!(
        set(),
        Ok(LifecycleAnswer::ConversationKept {
            channel: 2,
            conversation: Some("c-2".into()),
            at: weaver_types::ConversationAt::NextLoad,
        })
    );
    assert!(!record.exists(), "the stale record is removed");
    assert!(file.exists(), "the setting is kept");

    conversations::mark_pending(&config, "install-state").unwrap();
    conversations::settle(&config);
    assert!(!record.exists());
    conversations::settle(&config);
}

/// **An install's `Seeding` run writes its record before it empties the
/// settings** (Spec section 4, a channel's conversation): the record stands
/// and every setting is gone, noted for `admin.log`; where the record will
/// not write, here a directory standing at its temporary's name, the act
/// refuses `BoundaryUnverified` and every setting stands. Perturbations:
/// drop the record, and none stands after the emptying; drop the emptying,
/// and the setting stands; empty first, and the refused case loses it.
#[test]
fn a_seeding_run_writes_its_record_before_it_empties() {
    let (config, _report, _base) = territory_with_one_room_file("mark-then-empty");
    let record = config.territory.join(conversations::PENDING);
    let file = config.territory.join(conversations::FILE);
    let _ = conversations::take_emptied();
    conversations::keep(&config, 1, Some("c-1"), 1000).unwrap();
    std::fs::create_dir(config.territory.join("seeding.pending.partial")).unwrap();
    assert_eq!(
        conversations::mark_then_empty(&config, "install-tables"),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert!(file.exists(), "a record not written empties nothing");
    assert!(!record.exists());
    assert!(!conversations::take_emptied());
    std::fs::remove_dir(config.territory.join("seeding.pending.partial")).unwrap();
    conversations::mark_then_empty(&config, "install-tables").unwrap();
    assert!(record.exists(), "the record stands");
    assert!(!file.exists(), "every setting is emptied");
    assert!(conversations::take_emptied());
}

/// **Only an install's answer settles its record** (Spec section 4, a
/// channel's conversation), through `settle_answered`, which each install
/// calls before its invocation guard drops: an answer removes the record, and
/// a refusal keeps it for the next `set-conversation` or serving load.
/// Perturbation: settle on a refusal, or never, and an assertion fails.
#[test]
fn only_an_installs_answer_settles_its_record() {
    let (config, _report, _base) = territory_with_one_room_file("settle-answered");
    let record = config.territory.join(conversations::PENDING);
    conversations::mark_pending(&config, "install-tables").unwrap();
    let refused: Result<(), LifecycleRefusal> = Err(LifecycleRefusal::BoundaryUnverified);
    assert_eq!(
        conversations::settle_answered(&config, refused.clone()),
        refused
    );
    assert!(record.exists(), "a refusal keeps the record");
    assert_eq!(conversations::settle_answered(&config, Ok(7)), Ok(7));
    assert!(!record.exists(), "an answer settles the record");
}

/// **A peer that is not the worker is treated as no worker**
/// (`weaver-admin-operator-contract` section 8.19, the planning seat's answer
/// of 2026-12-17): with a run standing and a stranger at the coordination
/// socket, `set-conversation` keeps the setting and answers `next_load`,
/// never refusing after the setting is kept and never taking the stranger's
/// word. Perturbation: refuse `BoundaryUnverified` for the wrong peer, and
/// the kept setting answers a refusal.
#[test]
fn a_setting_beside_a_stranger_at_the_socket_is_kept_for_the_next_load() {
    let (config, _report, _base) = territory_with_one_room_file("set-stranger");
    let mut holder = stand_in_holder(&config);
    let _listener = silent_worker(&config);
    TEST_WORKER_UID.with(|uid| uid.set(Some(nix::unistd::getuid().as_raw().wrapping_add(1))));
    let answered = conversations::set(&config, &b"{\"channel\":4,\"conversation\":\"c-4\"}\n"[..]);
    TEST_WORKER_UID.with(|uid| uid.set(None));
    let _ = holder.kill();
    let _ = holder.wait();
    let _ = conversations::take_setting();
    assert_eq!(
        answered,
        Ok(LifecycleAnswer::ConversationKept {
            channel: 4,
            conversation: Some("c-4".into()),
            at: weaver_types::ConversationAt::NextLoad,
        })
    );
    assert_eq!(
        conversations::read(config.territory_fd().unwrap(), config.access_gid).unwrap(),
        vec![weaver_types::conversation::ConversationLine {
            channel: 4,
            conversation: "c-4".into(),
            uid: invocation_cause().uid,
        }]
    );
}

/// **A refused conclusion of `install-state` says where its save point stands**
/// (Spec section 4, step 7): published and the latest where the manifest
/// holds its name, the room where it does not, and nothing claimed where the
/// manifest does not read. Perturbation: answer the room's sentence for every
/// arm, and the published arm claims a save point unpublished that the next
/// load seats.
#[test]
fn a_refused_seed_conclusion_says_where_its_save_point_stands() {
    let name = "0003-20261205T000000Z.save-point";
    let (published, _) = seed_unconcluded(name, Some(true));
    assert!(
        published.contains("is published and is the latest"),
        "{published}"
    );
    assert!(!published.contains("did not publish"), "{published}");
    let (room, logged) = seed_unconcluded(name, Some(false));
    assert!(room.contains("stays in the member's room"), "{room}");
    assert!(logged.contains("unpublished"), "{logged}");
    let (unread, _) = seed_unconcluded(name, None);
    assert!(unread.contains("not known"), "{unread}");
    assert!(
        !unread.contains("did not publish") && !unread.contains("is published"),
        "{unread}"
    );
}

/// **`install-state`'s leave lets go of the run lock first** (Spec section
/// 4, step 6): the start step's standing holds the run lock, as it does
/// once the `Seeding` run stands, and the stand-in worker reads whether the
/// lock is still held when the leave reaches it, answering the graceful
/// `Left` with the room's save point where it is free and a standing
/// refusal where it is held, so a kept lock fails here without the
/// escalation, which would find no holder but this process. Perturbation:
/// keep the standing through the leave, and the worker finds the lock held
/// and the leave refuses.
#[test]
fn seeds_leave_lets_go_of_the_run_lock_before_it_waits() {
    let (config, report, _base) = territory_with_one_room_file("seed-leave-lets-go");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let standing = Standing {
        run_lock: start::take_run_lock(&config.run_directory()).unwrap(),
        ..Standing::default()
    };
    assert!(
        standing.run_lock.is_some(),
        "the standing holds the run lock"
    );
    let listener = silent_worker(&config);
    nix::fcntl::fcntl(
        &listener,
        nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK),
    )
    .unwrap();
    let run_directory = config.run_directory();
    let reported = report.clone();
    let worker = std::thread::spawn(move || {
        let raw = accept_within(&listener, std::time::Duration::from_secs(5))?;
        let fd = unsafe { <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(raw) };
        let peer = channel::Coordination::adopt(fd);
        let request = peer.recv().ok()?;
        let held = start::run_lock_held(&run_directory).ok()?;
        let payload = if held {
            weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder)
        } else {
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point: Some(reported),
                forced: false,
                no_state: false,
            })
        };
        let _ = peer.send(&weaver_types::OrganEnvelope {
            exchange: request.exchange,
            position: weaver_types::Position::Close,
            payload,
        });
        Some(held)
    });
    let answered = leave_letting_go(
        &config,
        standing,
        TEST_UNLOAD_BOUNDS,
        prompt_seed::InstallWord::InstallState,
    );
    let held = worker.join().unwrap();
    assert_eq!(
        held,
        Some(false),
        "the run lock was free when the leave arrived"
    );
    assert_eq!(
        answered.map(|left| left.map(|report| report.save_point)),
        Ok(Some(report.save_point.clone()))
    );
    assert_eq!(
        manifest_lines(&config).len(),
        1,
        "the leave's save point is published"
    );
}

/// The lines the scratch territory's manifest holds.
pub(crate) fn manifest_lines(config: &ServiceConfig) -> Vec<save_points::ManifestLine> {
    let me = nix::unistd::getuid().as_raw();
    save_points::read_manifest(
        config.save_points_fd().unwrap(),
        save_points::Owner {
            uid: me,
            gid: nix::unistd::getgid().as_raw(),
        },
    )
    .unwrap()
}

/// The digests the scratch territory's manifest names.
fn manifest_digests(config: &ServiceConfig) -> Vec<String> {
    manifest_lines(config)
        .into_iter()
        .map(|line| line.digest)
        .collect()
}

/// **A leave whose lock outlives the after-left wait keeps its save
/// point** (the #94 survey's S7): the worker answers `Left` naming the
/// room's file, a holder outlives the wait and is ended by the
/// escalation, and the report is published before `Unloaded`, its line
/// arrived at the leave with the event's position, the marker closing
/// clean; and where the reported file is not in the room, the unload
/// refuses `SavePointNotTaken` naming `published` and the marker stays
/// open. Perturbation: drop the report on the escalation's path again
/// and the first file publishes as recovered with no position, and the
/// second unload answers unloaded over a marker closed clean.
#[test]
fn a_leave_ended_by_the_escalation_still_publishes_its_save_point() {
    let escalated_leave = |config: &ServiceConfig, report: &weaver_types::SavePointReport| {
        save_points::write_marker(
            &config.root,
            Some(&save_points::Marker::Open { run: "r-1".into() }),
        )
        .unwrap();
        let mut holder = stand_in_holder(config);
        let worker = recording_worker(
            config,
            vec![
                weaver_types::Payload::Answer(LifecycleAnswer::State {
                    state: weaver_types::AgentState::Idle,
                    load: None,
                    constituents: Vec::new(),
                    replay: None,
                    changes: None,
                }),
                weaver_types::Payload::Answer(LifecycleAnswer::Left {
                    save_point: Some(report.clone()),
                    forced: false,
                    no_state: false,
                }),
            ],
        );
        let answered = unload_within(config, TEST_UNLOAD_BOUNDS, false);
        let _ = holder.kill();
        let _ = holder.wait();
        let _ = worker.join();
        answered
    };
    let (config, report, _base) = territory_with_one_room_file("left-escalated");
    assert_eq!(escalated_leave(&config, &report), Ok(unloaded_answer()));
    let lines = manifest_lines(&config);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (
            lines[0].digest.as_str(),
            lines[0].arrived,
            lines[0].position.clone()
        ),
        (
            report.save_point.as_str(),
            save_points::Arrival::Leave,
            Some((report.event_run.0.clone(), report.position))
        ),
        "published as the leave's, at the event's position"
    );
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Closed { run: "r-1".into() })
    );
    // The reported file absent from the room: the leave's save point
    // did not publish, so the unload does not complete.
    let (config, report, _base) = territory_with_one_room_file("left-escalated-absent");
    let room = config.territory.join(save_points::ROOM);
    std::fs::remove_file(room.join(&report.name)).unwrap();
    assert_eq!(
        escalated_leave(&config, &report),
        Err(LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Published,
        })
    );
    assert!(manifest_lines(&config).is_empty());
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() }),
        "the marker stays open for the next load's reset"
    );
}

/// **Save points are removed at the end of a clean unload alone** (Spec
/// section 4, the save points kept): with one kept and one older standing, a
/// clean unload whose own save point is on the drive removes the older one,
/// says it in one line of `admin.log` and answers unloaded. A forced one, one
/// whose save point is another run's, one whose save point did not land, one
/// that took none, and a seed's leave remove nothing. A file of marks that
/// does not read removes nothing either, and the unload still answers
/// unloaded.
///
/// Perturbations: drop each condition in turn, and its row loses the older
/// one; refuse the unload on the marks, and the last row fails.
#[test]
fn only_a_clean_unload_removes_save_points() {
    for (row, gone) in [
        ("clean", true),
        ("forced", false),
        ("other-run", false),
        ("not-landed", false),
        ("none-taken", false),
        ("install-state", false),
        ("broken-marks", false),
    ] {
        let (config, mut report, _base) = territory_with_one_room_file(&format!("sweep-{row}"));
        let room = config.territory.join(save_points::ROOM);
        publish_from_room(&config, &AgentName("alpha".into()), &[]).unwrap();
        let older = report.save_point.clone();
        let bytes = save_points::tests::save_point("r-1", 9, 2, 2_000_000_000, b"newer");
        report.save_point = save_points::judge(&bytes).unwrap().digest;
        report.name = format!("{}.save-point", report.save_point);
        if row != "not-landed" {
            std::fs::write(room.join(&report.name), &bytes).unwrap();
        }
        // Two stand before this leave, so a removal would take the older.
        if row == "none-taken" {
            publish_from_room(&config, &AgentName("alpha".into()), &[]).unwrap();
        }
        if row == "other-run" {
            report.event_run = weaver_types::RunId("r-0".into());
        } else {
            report.event_run = weaver_types::RunId("r-1".into());
        }
        let marks: &[u8] = match row {
            "broken-marks" => b"{",
            _ => b"{\"keep\":1,\"marks\":[]}\n",
        };
        let kept = config.territory.join(save_points::kept::FILE);
        std::fs::write(&kept, marks).unwrap();
        std::fs::set_permissions(&kept, std::os::unix::fs::PermissionsExt::from_mode(0o640))
            .unwrap();
        save_points::write_marker(
            &config.root,
            Some(&save_points::Marker::Open { run: "r-1".into() }),
        )
        .unwrap();
        let forced = row == "forced";
        let answered = conclude_answered_as(
            &config,
            if row == "install-state" {
                row
            } else {
                "unload"
            },
            LeaveDirected::Graceful,
            Some("r-1"),
            &Left {
                save_point: (row != "none-taken").then(|| report.clone()),
                forced,
                no_state: row == "none-taken",
            },
        );
        assert_eq!(answered.is_ok(), row != "not-landed", "{row}: {answered:?}");
        assert_eq!(
            !manifest_digests(&config).contains(&older),
            gone,
            "{row}: {:?}",
            manifest_digests(&config)
        );
        let log = std::fs::read_to_string(config.territory.join("admin.log")).unwrap_or_default();
        let said = log.matches("removed the save point").count();
        assert_eq!(said, usize::from(gone), "{row}: {log}");
        assert_eq!(
            log.contains("no save point is removed"),
            row == "broken-marks",
            "{row}: {log}"
        );
    }
}

/// **A retry on a run already ended publishes the room first** (the #94
/// survey's S11): after an unload refused `published`, the leave's save
/// point stands in the room; a `force-unload` with the run lock free
/// publishes it and leaves the marker as it stands (3.0, S0d), never clean,
/// since a published file proves no leave (Codex on #94 at 197e80b).
/// Perturbation: drop the publication from the lock-free branch and the
/// file stays in the room.
#[test]
fn a_retry_on_an_ended_run_publishes_the_room_first() {
    let (config, report, _base) = territory_with_one_room_file("ended-retry");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, true),
        Ok(unloaded_answer())
    );
    assert_eq!(manifest_digests(&config), [report.save_point]);
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() })
    );
}

/// **A run ended with its own on-demand save point in the room
/// concludes open** (Codex on #94 at 197e80b): the file is
/// this run's, its stamp naming the run the marker stands open on, but
/// no leave answered, so a plain unload publishes it and the marker
/// stays open for the next load's `NoCleanUnload`. The act's record names
/// that run (#1214). Perturbation: close the marker clean on this run's own
/// file and it reads closed; note no run, and the record names none.
#[test]
fn a_run_ended_with_its_own_demand_file_concludes_open() {
    let (config, report, _base) = territory_with_one_room_file("own-demand");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let _ = acts::ActStart::draw();
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        Ok(unloaded_answer())
    );
    assert_eq!(acts::noted_run().as_deref(), Some("r-1"));
    assert_eq!(manifest_digests(&config), [report.save_point]);
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() })
    );
}

/// **A file of an older run makes no run clean** (the push review of
/// 197e80b): a run that crashed with only an older run's file in its
/// room publishes it as recovered, and the marker stays open on the
/// crashed run, so the next load records `NoCleanUnload`. Perturbation:
/// close the marker on any publication and it reads closed.
#[test]
fn a_recovered_file_of_an_older_run_leaves_the_marker_open() {
    let (config, report, _base) = territory_with_one_room_file("older-run");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-2".into() }),
    )
    .unwrap();
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        Ok(unloaded_answer())
    );
    assert_eq!(manifest_digests(&config), [report.save_point]);
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-2".into() })
    );
}

/// **A leave's save point of another run makes no run clean** (the push
/// review of 197e80b): the worker reports a save point whose event run
/// is not the run the marker stands open on; its file publishes as
/// recovered, with no position (S17, the operator's ruling of 2026-10-14 on
/// #140; 3.0, row 5), the verb answers unloaded, and the marker stays open
/// for the next load's reset. The run compared is the event's, never the
/// covered run: a run restored and left with no turn covers the prior run's
/// position, so a report covering `r-0` whose event is `r-1`, with the
/// marker open on `r-1`, closes it clean, published at the leave.
/// Perturbations: close the marker whatever the report's run and the first
/// reads closed; publish another run's report as reported and its line
/// arrives at the leave; compare the covered run and the second stays open.
#[test]
fn a_leave_reporting_another_runs_save_point_leaves_the_marker_open() {
    let leave =
        |config: &ServiceConfig, report: &weaver_types::SavePointReport, marker_run: &str| {
            save_points::write_marker(
                &config.root,
                Some(&save_points::Marker::Open {
                    run: marker_run.into(),
                }),
            )
            .unwrap();
            let mut holder = stand_in_holder(config);
            let worker = recording_worker(
                config,
                vec![
                    weaver_types::Payload::Answer(LifecycleAnswer::State {
                        state: weaver_types::AgentState::Idle,
                        load: None,
                        constituents: Vec::new(),
                        replay: None,
                        changes: None,
                    }),
                    weaver_types::Payload::Answer(LifecycleAnswer::Left {
                        save_point: Some(report.clone()),
                        forced: false,
                        no_state: false,
                    }),
                ],
            );
            let ender = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let _ = holder.kill();
                let _ = holder.wait();
            });
            let answered = unload_within(config, TEST_UNLOAD_BOUNDS, false);
            ender.join().unwrap();
            let _ = worker.join();
            answered
        };
    let (config, report, _base) = territory_with_one_room_file("other-run-leave");
    assert_eq!(leave(&config, &report, "r-2"), Ok(unloaded_answer()));
    assert_eq!(
        manifest_digests(&config),
        std::slice::from_ref(&report.save_point)
    );
    let lines = manifest_lines(&config);
    assert_eq!(
        (lines[0].arrived, lines[0].position.clone()),
        (save_points::Arrival::Recovered, None),
        "another run's report publishes as recovered"
    );
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-2".into() })
    );
    // Covering the prior run, the event this run's: the marker closes.
    let (config, report, _base) = territory_with_one_room_file("restored-run-leave");
    let report = weaver_types::SavePointReport {
        run: weaver_types::RunId("r-0".into()),
        event_run: weaver_types::RunId("r-1".into()),
        ..report
    };
    assert_eq!(leave(&config, &report, "r-1"), Ok(unloaded_answer()));
    assert_eq!(
        manifest_digests(&config),
        std::slice::from_ref(&report.save_point)
    );
    assert_eq!(
        manifest_lines(&config)[0].arrived,
        save_points::Arrival::Leave,
        "this run's report publishes as reported"
    );
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Closed { run: "r-1".into() }),
        "the event's run is compared, not the covered run"
    );
}

/// **A rollback before `load` is on the trace leaves the marker as the load
/// found it** (`weaver-admin-Spec` 3.0, the conclusion's row 1; section 4 on
/// A3.0 item 5): a load that wrote the marker open and failed before its run
/// could author `load` puts back what stood before, a closed marker or none.
/// Perturbation: skip the marker in `roll_back` and the open marker
/// survives the failure.
#[test]
fn the_rollback_before_load_leaves_the_marker_as_found() {
    let (config, _scratch) = scratch_config("marker-rollback");
    let closed = save_points::Marker::Closed { run: "r-0".into() };
    save_points::write_marker(&config.root, Some(&closed)).unwrap();
    let mut standing = Standing {
        marker_before: Some(Some(closed.clone())),
        ..Standing::default()
    };
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let (account, _) = roll_back(&config, &mut standing);
    assert!(account.contains("marker restored"), "{account}");
    assert_eq!(save_points::read_marker(&config.root), Some(closed.clone()));
    let mut standing = Standing {
        marker_before: Some(None),
        ..Standing::default()
    };
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let _ = roll_back(&config, &mut standing);
    assert_eq!(save_points::read_marker(&config.root), None);
    // **What stood before is recorded ahead of the write** (Codex on
    // #94, round 4): the root made unwritable, the open marker does not
    // write, the load refuses, and the standing still carries the closed
    // marker it found, so the rollback puts it back once the root
    // writes. Perturbation: record `marker_before` after the write and
    // the refused write records nothing.
    save_points::write_marker(&config.root, Some(&closed)).unwrap();
    let mut standing = Standing::default();
    let unwritable = Unwritable::new(&config.root);
    let refused = open_marker(&config.root, &mut standing, "r-1");
    drop(unwritable);
    assert!(matches!(refused, Err(LifecycleRefusal::BoundaryUnverified)));
    assert_eq!(standing.marker_before, Some(Some(closed.clone())));
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let _ = roll_back(&config, &mut standing);
    assert_eq!(save_points::read_marker(&config.root), Some(closed.clone()));
    let _ = std::fs::remove_file(config.coordination_socket());
    // A harness that never entered answers the forced leave
    // `OutOfOrder`: no `load` is on the trace, so the marker found is
    // put back. Perturbation: name the run whatever the leave answered
    // and this reads open.
    let _ = std::fs::remove_file(config.coordination_socket());
    let mut standing = Standing {
        entered: true,
        run_reference: Some("r-3".into()),
        marker_before: Some(Some(closed.clone())),
        ..Standing::default()
    };
    let worker = recording_worker(
        &config,
        vec![weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder)],
    );
    let _ = roll_back(&config, &mut standing);
    let _ = worker.join();
    assert_eq!(save_points::read_marker(&config.root), Some(closed));
}

/// **A rollback after `load` is on the trace leaves the marker open on the
/// run** (`weaver-admin-Spec` 3.0, the conclusion's row 1; section 4, K1):
/// a rollback whose forced leave is refused or answered `Left` undoes a run
/// that may have authored `load`, so the marker names it for the next
/// load's reset.
#[test]
fn the_rollback_after_load_leaves_the_marker_open() {
    let (config, _scratch) = scratch_config("marker-rollback-after");
    let closed = save_points::Marker::Closed { run: "r-0".into() };
    // **The run being undone leaves forced, and one that does not leave
    // keeps the marker open on it** (the #94 survey's S10): the worker
    // refuses the leave, so the trace holds this run's `load` and no
    // `unload`, and the marker names the run for the next load's reset.
    // Perturbations: direct an unforced leave and the directive says so;
    // restore the prior marker whatever the leave did and it reads
    // closed.
    let mut standing = Standing {
        entered: true,
        marker_before: Some(Some(closed)),
        run_reference: Some("r-1".into()),
        ..Standing::default()
    };
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let worker = recording_worker(
        &config,
        vec![weaver_types::Payload::Refusal(
            LifecycleRefusal::ActivityNotAtRest,
        )],
    );
    let _ = roll_back(&config, &mut standing);
    let directed = worker.join().unwrap();
    assert!(matches!(
        directed[0],
        weaver_types::Payload::Directive(LifecycleDirective::Leave { forced: true, .. })
    ));
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() })
    );
    let _ = std::fs::remove_file(config.coordination_socket());
    // **A run whose `load` is on the trace, its `Ready` never read,
    // leaves the marker open on it** (the operator's ruling of 2026-10-08
    // on #99, K1): an enter refused after `load`, or a `Ready` past the
    // load bound, leaves `marker_before` unset; the rollback's forced
    // leave answers `Left`, so the run was entered, and the marker names
    // it, never the closed marker found. Perturbation: write the marker
    // only where `marker_before` was set and it stays closed.
    let closed = save_points::Marker::Closed { run: "r-0".into() };
    save_points::write_marker(&config.root, Some(&closed)).unwrap();
    let mut standing = Standing {
        entered: true,
        run_reference: Some("r-2".into()),
        ..Standing::default()
    };
    let worker = recording_worker(
        &config,
        vec![weaver_types::Payload::Answer(LifecycleAnswer::Left {
            save_point: None,
            forced: true,
            no_state: false,
        })],
    );
    let (account, _) = roll_back(&config, &mut standing);
    let _ = worker.join();
    assert!(account.contains("left open on the run"), "{account}");
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-2".into() })
    );
}

/// Short bounds for the unload path, the production values being fixed.
pub(crate) const TEST_UNLOAD_BOUNDS: UnloadBounds = UnloadBounds {
    leave: std::time::Duration::from_secs(2),
    // No test declaration reads, so each is taken to save files.
    files: std::time::Duration::ZERO,
    after_left: std::time::Duration::from_millis(300),
    term: std::time::Duration::from_secs(2),
    kill: std::time::Duration::from_secs(2),
};

/// **`unload`'s leave, the wait after `left`, then the escalation**, per
/// Spec section 3: a worker observed `Idle` is directed to leave and
/// answers `Left`, but a constituent keeps the run lock past the wait, so
/// the escalation ends it and the verb answers once the lock is free. The
/// same path runs where the observation is refused, a refusal being
/// silence to `unload`. Perturbation: answer on `Left` alone and the holder
/// survives; propagate the observation's refusal and the second run
/// refuses `Malformed` with the holder standing.
#[test]
fn unload_leaves_waits_and_escalates() {
    if crate::test_isolation::isolated!(unload_leaves_waits_and_escalates) {
        return;
    }
    for (tag, observed) in [
        (
            "idle",
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Idle,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
        ),
        (
            "refused",
            weaver_types::Payload::Refusal(LifecycleRefusal::Malformed),
        ),
    ] {
        let (config, _scratch) = scratch_config(&format!("unload-leave-{tag}"));
        let mut holder = stand_in_holder(&config);
        let worker = answering_worker(
            &config,
            vec![
                observed,
                weaver_types::Payload::Answer(LifecycleAnswer::Left {
                    save_point: None,
                    forced: false,
                    no_state: true,
                }),
            ],
        );
        assert_eq!(
            unload_within(&config, TEST_UNLOAD_BOUNDS, false),
            Ok(LifecycleAnswer::State {
                state: weaver_types::AgentState::Unloaded,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            "{tag}"
        );
        let ended = ended_within(&mut holder, END_BOUND);
        assert!(signalled(ended), "{tag}: the holder was ended: {ended:?}");
        assert!(
            !start::run_lock_held(&config.run_directory()).unwrap(),
            "{tag}"
        );
        let _ = worker.join();
    }
}

/// **A load meeting a run whose worker refuses the observation answers
/// `AgentRunning`**, per Spec section 3: a refusal is an answer, so a run
/// stands, and the load touches nothing. Perturbation: propagate the
/// observation's refusal and the load answers `Malformed`.
#[test]
fn a_refused_observation_is_a_running_agent_to_a_load() {
    let (config, _scratch) = scratch_config("load-refused-observe");
    let mut holder = stand_in_holder(&config);
    let worker = answering_worker(
        &config,
        vec![weaver_types::Payload::Refusal(LifecycleRefusal::Malformed)],
    );
    let mut standing = Standing::default();
    assert_eq!(
        run_load(
            &config,
            &AgentName("alpha".into()),
            &mut standing,
            None,
            &mut None
        ),
        Err(LifecycleRefusal::AgentRunning)
    );
    assert!(holder.try_wait().unwrap().is_none(), "the run still stands");
    let _ = holder.kill();
    let _ = holder.wait();
    let _ = worker.join();
}

/// **A refused leave returns to the operator unchanged**, per Spec
/// section 3: `ActivityNotAtRest` answers and nothing is ended.
/// Perturbation: escalate on any leave failure and the busy run dies.
#[test]
fn a_refused_leave_ends_nothing() {
    let (config, _scratch) = scratch_config("unload-busy");
    let mut holder = stand_in_holder(&config);
    let worker = answering_worker(
        &config,
        vec![
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Active,
                load: None,
                constituents: Vec::new(),
                replay: None,
                changes: None,
            }),
            weaver_types::Payload::Refusal(LifecycleRefusal::ActivityNotAtRest),
        ],
    );
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        Err(LifecycleRefusal::ActivityNotAtRest)
    );
    assert!(holder.try_wait().unwrap().is_none(), "the busy run stands");
    let _ = holder.kill();
    let _ = holder.wait();
    let _ = worker.join();
}

/// **A failed dial is answered from the worker's own exit**, per Spec
/// section 6: a worker that already exited refuses `NoResidency`, its
/// status named on standard error, and one still running with no socket
/// is a bind that failed. Perturbation: drop the status read and the exited
/// worker reads as `BindFailed`.
#[test]
fn a_failed_dial_reads_the_worker_exit() {
    let mut exited = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 3"])
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::fs::read_to_string(format!("/proc/{}/stat", exited.id()))
        .map(|stat| {
            !stat
                .rsplit(')')
                .next()
                .unwrap_or("")
                .trim_start()
                .starts_with('Z')
        })
        .unwrap_or(false)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        refusal_from_worker(&mut exited),
        LifecycleRefusal::NoResidency
    );
    let mut running = std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .unwrap();
    assert_eq!(
        refusal_from_worker(&mut running),
        LifecycleRefusal::BindFailed
    );
    let _ = running.kill();
    let _ = running.wait();
}

/// **The reserved suffixes refuse at the name check**, per Spec section
/// 4: an agent named `x-relay` would share the relay account an agent `x`
/// laid before the trace streamed to Weaver Web still carries.
/// Perturbation: drop the suffix check and each name passes.
#[test]
fn a_reserved_suffix_refuses() {
    for reserved in [
        "x-state",
        "x-trace",
        "x-relay",
        "x-admin",
        "x-admincon",
        "x-gate",
        "x-shellcon",
    ] {
        assert!(!well_formed(reserved), "{reserved}");
        assert_eq!(
            load_service_config(&AgentName(reserved.into()), false, true).err(),
            Some(LifecycleRefusal::NoSuchAgent),
            "{reserved}"
        );
    }
    assert!(well_formed("x-relays"), "a suffix is matched whole");
    assert!(well_formed("x-gates"), "the gate's suffix is matched whole");
    assert!(
        well_formed("x-shellcons"),
        "shell-con's suffix is matched whole"
    );
    assert!(
        well_formed("x-runner"),
        "no account of this build ends in the earlier suffix"
    );
}

/// **The names `gatecon` and `admincon` refuse as a reserved suffix does**,
/// per Spec section 4 on the operator's ruling of 2026-11-10: the box's two
/// connector accounts are `weaver-gatecon` and `weaver-admincon`, so an agent
/// of either name would own one of them as its own identity. So it is with
/// `pair`, whose account the appliance runs its pairing under. The name is
/// matched whole, so a name that only contains one stays admissible.
/// Perturbation: drop the whole-name check and the names pass.
#[test]
fn a_box_account_name_refuses() {
    for reserved in ["gatecon", "admincon", "pair"] {
        assert!(!well_formed(reserved), "{reserved}");
        assert_eq!(
            load_service_config(&AgentName(reserved.into()), false, true).err(),
            Some(LifecycleRefusal::NoSuchAgent),
            "{reserved}"
        );
    }
    for admissible in ["gatecons", "xgatecon", "xadmincon", "gate", "con", "pairs"] {
        assert!(well_formed(admissible), "{admissible} is matched whole");
    }
}

/// **A name beginning `admin`, and `stack`, refuse as a box account's name
/// does**, per Spec section 4: the agent's own folder `/etc/weaver/<agent>/`
/// stands beside the config bases, every `/etc/weaver/admin*`, and the stack's
/// record, so `adminx` would lay a folder decommission reads as a config base.
/// `stack` is matched whole, and `admin` only at the start. Perturbation: drop
/// either check and its names pass.
#[test]
fn a_name_beside_the_config_bases_refuses() {
    for reserved in ["admin", "adminx", "admin-1", "admin_x", "stack"] {
        assert!(!well_formed(reserved), "{reserved}");
        assert_eq!(
            load_service_config(&AgentName(reserved.into()), false, true).err(),
            Some(LifecycleRefusal::NoSuchAgent),
            "{reserved}"
        );
    }
    for admissible in ["xadmin", "badmin", "stacks", "astack", "stack1", "adm"] {
        assert!(well_formed(admissible), "{admissible} is admissible");
    }
}

/// **A load never ends an existing run**, per Spec section 3: a held run
/// lock with no worker listening refuses `AgentRunning`, and the holder
/// still runs. Perturbation: let the load end what holds the lock and the
/// holder dies under it.
#[test]
fn a_load_never_ends_an_existing_run() {
    let (config, _scratch) = scratch_config("load-held");
    let mut holder = stand_in_holder(&config);
    let mut standing = Standing::default();
    assert_eq!(
        run_load(
            &config,
            &AgentName("alpha".into()),
            &mut standing,
            None,
            &mut None
        ),
        Err(LifecycleRefusal::AgentRunning)
    );
    assert!(holder.try_wait().unwrap().is_none(), "the run still stands");
    let _ = holder.kill();
    let _ = holder.wait();
}

/// **A silent worker is never reaped, and the observation is bounded**,
/// per Spec section 3: a held lock whose worker accepts and answers
/// nothing refuses the load `Unanswered` and `show` `Unanswered`, each
/// within the observation's bound, and the holder runs on. Perturbation:
/// drop the bound from the observation's read and the verb never returns;
/// read silence as no listener and the load answers `AgentRunning`.
#[test]
fn a_silent_run_is_bounded_and_never_reaped() {
    let (config, _scratch) = scratch_config("silent");
    let mut holder = stand_in_holder(&config);
    let _listener = silent_worker(&config);
    let started = std::time::Instant::now();
    let mut standing = Standing::default();
    assert_eq!(
        run_load(
            &config,
            &AgentName("alpha".into()),
            &mut standing,
            None,
            &mut None
        ),
        Err(LifecycleRefusal::Unanswered)
    );
    assert_eq!(show(&config), Err(LifecycleRefusal::Unanswered));
    assert!(
        started.elapsed() < OBSERVE_BOUND * 2 + std::time::Duration::from_secs(4),
        "both answered within their bounds"
    );
    assert!(
        holder.try_wait().unwrap().is_none(),
        "the silent run still stands"
    );
    let _ = holder.kill();
    let _ = holder.wait();
}

/// **`unload` ends a run that never entered**, per Spec section 3: a held
/// lock with no worker listening goes straight to the escalation, and the
/// verb answers once the lock is free. Perturbation: direct leave at the
/// unentered run and refuse on its answer, and the holder survives.
#[test]
fn unload_ends_a_run_that_never_entered() {
    if crate::test_isolation::isolated!(unload_ends_a_run_that_never_entered) {
        return;
    }
    let (config, _scratch) = scratch_config("unload-unentered");
    let mut holder = stand_in_holder(&config);
    assert_eq!(
        unload(&config),
        Ok(LifecycleAnswer::State {
            state: weaver_types::AgentState::Unloaded,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
        })
    );
    let ended = ended_within(&mut holder, END_BOUND);
    assert!(signalled(ended), "the holder was ended: {ended:?}");
    assert!(!start::run_lock_held(&config.run_directory()).unwrap());
}

/// **`show` answers a transition in flight**, per Spec section 3: another
/// process holding the invocation lock exclusively makes `show` answer
/// `InTransition` at once, without dialing. Perturbation: dial instead and
/// the answer is the observation's.
#[test]
fn show_answers_a_transition_in_flight() {
    let (config, _scratch) = scratch_config("in-transition");
    let path = config.run_directory().join("admin.lock");
    let (ready_read, ready_write) = nix::unistd::pipe().unwrap();
    // Built before the fork, so the child only calls what a fork of a
    // threaded process may.
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: the child calls only async-signal-safe functions.
    match unsafe { nix::unistd::fork() }.unwrap() {
        nix::unistd::ForkResult::Child => {
            start::close_inherited_except(Some(std::os::fd::AsRawFd::as_raw_fd(&ready_write)));
            // SAFETY: open, fcntl, write and pause are async-signal-safe.
            unsafe {
                let fd = nix::libc::open(
                    c_path.as_ptr(),
                    nix::libc::O_RDWR | nix::libc::O_CREAT,
                    0o600 as nix::libc::c_uint,
                );
                let lock = nix::libc::flock {
                    l_type: nix::libc::F_WRLCK as i16,
                    l_whence: nix::libc::SEEK_SET as i16,
                    l_start: 0,
                    l_len: 0,
                    l_pid: 0,
                };
                nix::libc::fcntl(fd, nix::libc::F_SETLK, &lock);
                nix::libc::write(
                    std::os::fd::AsRawFd::as_raw_fd(&ready_write),
                    [1u8].as_ptr().cast(),
                    1,
                );
                nix::libc::pause();
                nix::libc::_exit(0);
            }
        }
        nix::unistd::ForkResult::Parent { child } => {
            drop(ready_write);
            let mut byte = [0u8; 1];
            nix::unistd::read(&ready_read, &mut byte).unwrap();
            assert_eq!(
                show(&config),
                Ok(LifecycleAnswer::InTransition {
                    constituents: Vec::new(),
                })
            );
            // SAFETY: kill on the child this test forked.
            unsafe { nix::libc::kill(child.as_raw(), nix::libc::SIGKILL) };
            let _ = nix::sys::wait::waitpid(child, None);
        }
    }
}

/// **The member's territory is the member's own, and a load closes a
/// room that was left open rather than opening a closed one.**
///
/// Both halves matter and the second is the one issue #545 found: the
/// preparation ran on every load, so whatever the operator's
/// provisioning made the room, one load rewrote it to this crate's uid,
/// the parent's group, and `0750`. A member-owned `0700` room did not
/// survive a single load, which is why the charter's uid could not be
/// held by provisioning alone.
///
/// The account stood up is this process's own, which is what lets the
/// chown run without privilege: a test that named another account would
/// assert nothing off a root box.
///
/// Perturbation: restore `mode(0o750)`, the `set_permissions(0o750)`,
/// and the chown of the parent's group, and the fresh room reads `0750`
/// where `0700` is asserted. Watched failing 2026-09-15, at the first
/// assertion, which is where the run stops.
///
/// conforms: admin-member-territory-is-the-members-own
#[test]
fn the_territory_is_owned_by_the_member_and_closed_on_every_load() {
    use std::os::fd::AsFd;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("wt-territory-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("the operator-side directory");
    let member = inventory::MemberAccount {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };

    let root_fd = save_points::open_directory(&root).unwrap();
    let territory =
        prepare_territory(root_fd.as_fd(), &root, member).expect("the territory is made");
    let made = std::fs::metadata(&territory).expect("it stands");
    assert_eq!(
        made.mode() & 0o777,
        0o700,
        "the room the member is handed grants nobody else anything"
    );
    assert_eq!(made.uid(), member.uid, "and the member owns it");

    // A room widened between loads, which is the case the repair exists
    // for: the operator, another tool, or an earlier build of this crate.
    std::fs::set_permissions(&territory, std::fs::Permissions::from_mode(0o755)).expect("widen it");
    let again = prepare_territory(root_fd.as_fd(), &root, member).expect("the second load");
    assert_eq!(again, territory, "the same room, not a second one");
    assert_eq!(
        std::fs::metadata(&again).expect("it stands").mode() & 0o777,
        0o700,
        "a load closes a room that was left open"
    );
    // **A link at the room's name is refused and its target untouched**
    // (the custody audit's G13). Perturbation: make the room by path
    // again and the link's target is chowned and narrowed to 0700.
    std::fs::remove_dir(&territory).unwrap();
    let elsewhere = root.0.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &territory).unwrap();
    assert!(
        prepare_territory(root_fd.as_fd(), &root, member).is_none(),
        "a link at the room's name refuses the leg"
    );
    assert_eq!(
        std::fs::metadata(&elsewhere).unwrap().mode() & 0o777,
        0o755,
        "the link's target keeps its mode"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// **The member spawn drops to the member's account, driven through
/// `stand_state_member` itself** (#673 item 6). Needs euid 0, and runs
/// through `the_member_spawn_is_watched_inside_a_user_namespace` on a box
/// where that is not the invoking uid. A stand-in `weaver-state` beside
/// the worker records the identity it runs under into the territory the
/// real path prepared, and the reading is the kernel's own status after
/// exec: every uid the member's, every gid its group's, and the
/// supplementary set that group and the territory's access group alone,
/// none of root's, the access group riding the drop from the territory as
/// judged (Codex on #94, round 8). The member's end is read too, a socket
/// at the fixed number.
///
/// `drop_to`'s own instrument, in the inventory module, watches the order
/// of the three calls and the saved ids. This
/// one watches that the member's spawn takes the drop at all, which no
/// reading of `drop_to` can see.
///
/// Perturbations, each watched failing 2026-09-26 through the namespace
/// watch: remove `become_member` from the spawn's pre-exec and the member
/// runs as uid 0; hand `drop_to` root's group beside the member's and the
/// supplementary set carries 0. Watched failing 2026-12-29: take the `prctl`
/// out of `become_member` and `NoNewPrivs:` reads 0.
///
/// conforms: admin-member-spawn-drops-to-its-account
#[test]
#[ignore = "needs euid 0: run by the_member_spawn_is_watched_inside_a_user_namespace"]
fn the_member_spawn_lands_the_members_identity_as_root() {
    use std::os::unix::fs::PermissionsExt;
    assert!(
        nix::unistd::geteuid().is_root(),
        "this instrument needs euid 0"
    );
    /// Removes the tree however the reading ends. It runs as root in
    /// the namespace, the only party that can enter the member's room.
    struct Yard(std::path::PathBuf);
    impl Drop for Yard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let yard = Yard(std::env::temp_dir().join(format!("wt-member-spawn-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&yard.0);
    let bin = yard.0.join("bin");
    let agent_territory = yard.0.join("territory");
    for dir in [&bin, &agent_territory] {
        std::fs::create_dir_all(dir).expect("the yard's directories");
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))
            .expect("the member can traverse them");
    }
    std::fs::set_permissions(&yard.0, std::fs::Permissions::from_mode(0o755))
        .expect("and the yard");
    // The stand-in writes its reading whole and then renames it, so a
    // partial file is never what the poll below reads.
    let stand_in = bin.join("weaver-state");
    crate::test_isolation::write_executable(
        &stand_in,
        concat!(
            "#!/bin/sh
",
            "for a; do t=$a; done
",
            "/usr/bin/readlink /proc/self/fd/3 > \"$t/fd3\"\n",
            "/usr/bin/readlink /proc/self/fd/9 > \"$t/fd9\"\n",
            "/bin/cat /proc/self/status > \"$t/status.part\" && ",
            "/bin/mv \"$t/status.part\" \"$t/status\"\n",
        ),
        0o755,
    );

    let source = String::from(concat!(
        "session = \"s-1\"\n",
        "tool-set = []\n",
        "\n",
        "[spu-instruction.decoder]\n",
        "residual-readout-election = false\n",
        "tunable-values = {}\n",
        "\n",
        "[spu-instruction.decoder.model-binding]\n",
        "artifact = \"qwen3-4b-instruct\"\n",
        "devices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
        "\n",
        "[gate-instruction.access-rule]\n",
        "allowed-uids = [0]\n",
        "allowed-gids = []\n",
        "denied-uids = [1701]\n",
        "\n",
        "[state-store]\n",
        "engine = \"sqlite\"\n",
    ));
    let config = weaver_types::parse(&source).expect("the declaration parses");
    let gate_instruction = config
        .gate_instruction
        .clone()
        .expect("a serving declaration carries its instruction");
    let member = inventory::MemberAccount {
        uid: 4242,
        gid: 4243,
    };
    let inventory = inventory::Inventory {
        config,
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Serving {
            gate_instruction,
            shell: None,
            shell_con: None,
            turn_tool_seconds: 180,
        },
        lineage: None,
        land_changes: false,
        member_account: member,
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    let mut service = unread_config();
    // The territory's access group as judged, which no longer rides the
    // drop (the custody audit's G11), and the territory's descriptor, as
    // the judgment opens it, through which the room is made.
    service.access_gid = 4244;
    service.territory_fd = Some(save_points::open_directory(&agent_territory).unwrap());
    service.territory = agent_territory.clone();
    service.worker = bin.join("weaver-worker");
    let run_directory = agent_territory.join("run");
    std::fs::create_dir_all(&run_directory).unwrap();
    let run_lock = start::take_run_lock(&run_directory)
        .unwrap()
        .expect("a free run lock");

    // Stands in for `constituents/cgroup.procs`, which takes the move's `0`.
    let placement = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/null")
        .unwrap();
    let harness_end = stand_state_member(
        &service,
        "load",
        &inventory,
        &run_lock,
        None,
        std::os::fd::AsRawFd::as_raw_fd(&placement),
    );
    assert!(harness_end.is_some(), "the member stands");
    let territory = agent_territory.join("state");
    let status = territory.join("status");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !status.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let read = std::fs::read_to_string(&status).expect("the member recorded itself");
    let line = |key: &str| {
        read.lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|rest| rest.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };
    assert_eq!(
        line("Uid:"),
        "4242 4242 4242 4242",
        "every uid the member's"
    );
    assert_eq!(line("Gid:"), "4243 4243 4243 4243", "every gid its group's");
    assert_eq!(
        line("Groups:"),
        "4243",
        "its own group alone: not the access group, none of root's"
    );
    assert_eq!(line("NoNewPrivs:"), "1", "no new privileges");
    let fd3 = std::fs::read_to_string(territory.join("fd3")).expect("the end was read");
    assert!(
        fd3.starts_with("socket:"),
        "the member's end is a socket at the fixed number: {fd3}"
    );
    // **The member holds the run lock's description at 9**, per Spec
    // section 3. Perturbation: drop the placement from the member's
    // spawn and nothing stands at 9.
    let fd9 = std::fs::read_to_string(territory.join("fd9")).expect("the lock was read");
    assert_eq!(
        fd9.trim(),
        run_directory.join("run.lock").display().to_string(),
        "the member holds the run lock at its fixed number"
    );
}

/// **The worker's spawn, as root inside a user namespace**, per Spec
/// sections 6 and 10's third walk: the worker runs as the agent and holds
/// no group root left it, leads its own session with no signal ignored and
/// no new privileges, carries the fixed environment and nothing else, and
/// crosses the exec with exactly its allowlist of descriptors: standard
/// input at `/dev/null`, output and error at the worker log, and the run
/// lock at 9, the relay's write end at 8 having retired with the relay. A
/// stand-in worker, `sh -c`,
/// records itself and sleeps. Run by the watch below.
///
/// Perturbations: skip the supplementary narrowing and `Groups:` holds
/// root's; drop the run lock's placement and 9 is absent from the list;
/// keep a second descriptor past the seal and the list carries it; let the
/// caller's environment through and the environment carries more.
#[test]
#[ignore = "needs root; run inside a user namespace by the watch below"]
fn the_worker_spawn_lands_its_identity_and_allowlist_as_root() {
    use std::os::unix::fs::PermissionsExt;
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-worker-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o755)).unwrap();
    let run_directory = base.join("run");
    std::fs::create_dir_all(&run_directory).unwrap();
    let run_lock = start::take_run_lock(&run_directory).unwrap().unwrap();
    let card_cache = crate::card_cache::make(&run_directory).unwrap();
    let (leaky_read, _leaky_write) = nix::unistd::pipe2(nix::fcntl::OFlag::O_CLOEXEC).unwrap();
    let (log, _) = start::open_log(&base.join("worker.log"), None).unwrap();
    // **A descriptor the caller left inheritable**, as a root shell may:
    // without the seal it would cross the worker's exec.
    // SAFETY: F_DUPFD without the flag on a descriptor this test owns.
    let leaked = unsafe {
        nix::libc::fcntl(
            std::os::fd::AsRawFd::as_raw_fd(&leaky_read),
            nix::libc::F_DUPFD,
            50,
        )
    };
    assert!(leaked >= 50);
    // Stands in for the leaf's `cgroup.procs`: the child's move writes `0`
    // to it first, which `/dev/null` takes (the move's own instruments are
    // `containment`'s).
    let placement = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/null")
        .unwrap();
    let mut child = start::spawn_worker(start::WorkerStart {
        binary: std::path::Path::new("/bin/sleep"),
        arguments: vec!["30".to_string()],
        uid: 4242,
        gid: 4243,
        home: std::path::Path::new("/nonexistent/home/alpha"),
        library_path: Some(std::path::Path::new("/opt/weaver/lib")),
        log: &log,
        run_lock: &run_lock,
        card_cache: &card_cache,
        placement: std::os::fd::AsRawFd::as_raw_fd(&placement),
    })
    .expect("the worker spawns");
    // The stand-in is `sleep` itself, which changes nothing it inherited,
    // read from outside once its exec has landed.
    let pid = child.id();
    let proc = std::path::PathBuf::from(format!("/proc/{pid}"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::fs::read_to_string(proc.join("comm"))
        .map(|c| c.trim() != "sleep")
        .unwrap_or(true)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let status = std::fs::read_to_string(proc.join("status")).unwrap();
    let line = |key: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|rest| rest.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };
    assert_eq!(line("Uid:"), "4242 4242 4242 4242", "every uid the agent's");
    assert_eq!(line("Gid:"), "4243 4243 4243 4243", "every gid its group's");
    assert_eq!(line("Groups:"), "4243", "its group alone, none of root's");
    assert_eq!(line("SigIgn:"), "0000000000000000", "no signal ignored");
    assert_eq!(line("NoNewPrivs:"), "1", "no new privileges");
    assert_eq!(line("Umask:"), "0027", "a fixed file-creation mask");
    assert_eq!(
        std::fs::read_link(proc.join("cwd")).unwrap(),
        std::path::Path::new("/"),
        "a fixed working directory"
    );
    let stat = std::fs::read_to_string(proc.join("stat")).unwrap();
    let fields: Vec<&str> = stat
        .rsplit(')')
        .next()
        .unwrap()
        .split_whitespace()
        .collect();
    assert_eq!(fields[3], pid.to_string(), "it leads its own session");
    // **Read once the stand-in is actually sleeping**: `sleep` opens its
    // locale files for an instant after the exec, so the table is read
    // until it settles, within the bound, and the last reading is judged.
    let table = || {
        let mut fds: Vec<u32> = std::fs::read_dir(proc.join("fd"))
            .unwrap()
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
            .collect();
        fds.sort_unstable();
        fds
    };
    let settle = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut fds = table();
    while fds != [0, 1, 2, 9] && std::time::Instant::now() < settle {
        std::thread::sleep(std::time::Duration::from_millis(20));
        fds = table();
    }
    assert_eq!(
        fds,
        vec![0, 1, 2, 9],
        "exactly the allowlist crosses the exec"
    );
    assert_eq!(
        std::fs::read_link(proc.join("fd/0")).unwrap(),
        std::path::Path::new("/dev/null")
    );
    let lock_meta = std::fs::metadata(run_directory.join("run.lock")).unwrap();
    let held = std::fs::metadata(proc.join("fd/9")).unwrap();
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!((held.dev(), held.ino()), (lock_meta.dev(), lock_meta.ino()));
    }
    let environ = std::fs::read(proc.join("environ")).unwrap();
    let mut environment: Vec<String> = environ
        .split(|b| *b == 0)
        .filter(|v| !v.is_empty())
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .collect();
    environment.sort();
    assert_eq!(
        environment,
        vec![
            format!("CUDA_CACHE_MAXSIZE={}", 192 * 1024 * 1024),
            format!("CUDA_CACHE_PATH={}", card_cache.display()),
            "HOME=/nonexistent/home/alpha".to_string(),
            "LANG=C.UTF-8".to_string(),
            "LD_LIBRARY_PATH=/opt/weaver/lib".to_string(),
            "PATH=/usr/bin:/bin".to_string(),
        ],
        "the fixed environment and nothing else"
    );
    // **The card's cache is in memory, the agent's and closed, bounded, and
    // in the worker's view of the mounts alone** (Spec section 6).
    {
        use std::os::unix::fs::MetadataExt;
        let inside = proc
            .join("root")
            .join(card_cache.strip_prefix("/").unwrap());
        let seen = std::fs::metadata(&inside).unwrap();
        assert_eq!((seen.uid(), seen.gid()), (4242, 4243), "the agent's");
        assert_eq!(seen.mode() & 0o7777, 0o700, "closed to every other account");
        let held = nix::sys::statvfs::statvfs(&inside).unwrap();
        assert_eq!(held.blocks() * held.fragment_size(), 256 * 1024 * 1024);
        assert!(held.files() <= 4096, "{}", held.files());
        use nix::sys::statvfs::FsFlags;
        let shut = FsFlags::ST_NOEXEC | FsFlags::ST_NOSUID | FsFlags::ST_NODEV;
        assert!(held.flags().contains(shut), "{:?}", held.flags());
        // What the machine unmounts later goes from the worker's view too, so
        // a drive that was mounted at the load is not held by it.
        let root = |pid: &str| {
            let all = std::fs::read_to_string(format!("/proc/{pid}/mountinfo")).unwrap();
            let line = all.lines().find(|l| l.split(' ').nth(4) == Some("/"));
            line.unwrap().to_string()
        };
        if root("self").contains(" shared:") {
            let worker = root(&pid.to_string());
            assert!(worker.contains(" master:") && !worker.contains(" shared:"));
        }
        std::fs::write(inside.join("made"), b"for the card").unwrap();
    }
    let empty = || std::fs::read_dir(&card_cache).unwrap().next().is_none();
    assert!(empty(), "nothing of it reaches the machine's own view");
    let _ = child.kill();
    let _ = child.wait();
    assert!(
        empty() && !proc.join("root/proc").exists(),
        "gone with the worker"
    );
    crate::card_cache::remove(&run_directory).unwrap();
    assert!(!card_cache.exists());
    drop(leaky_read);
}

/// The watch for the worker spawn, the member's pattern: re-executes this
/// test binary inside `unshare --map-auto --map-root-user` and requires
/// the instrument above to report exactly one test passed. A box where the
/// namespace cannot be entered prints a SKIP naming why and passes.
#[test]
fn the_worker_spawn_is_watched_inside_a_user_namespace() {
    if nix::unistd::geteuid().is_root() {
        return the_worker_spawn_lands_its_identity_and_allowlist_as_root();
    }
    let exe = std::env::current_exe().expect("the test binary names itself");
    let ran = std::process::Command::new("unshare")
        .args(["--map-auto", "--map-root-user"])
        .arg(&exe)
        .args([
            "--exact",
            "tests::the_worker_spawn_lands_its_identity_and_allowlist_as_root",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(std::process::Stdio::null())
        .output();
    let output = match ran {
        Ok(output) => output,
        Err(e) => {
            diag!("SKIP worker spawn watch: unshare could not run: {e}");
            return;
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.starts_with("unshare:") {
        diag!(
            "SKIP worker spawn watch: no user namespace here: {}",
            stderr.trim()
        );
        return;
    }
    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "the worker spawn failed inside the namespace\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

/// **The watch that runs on an ordinary `cargo test`**, the store
/// probe's pattern: re-executes this test binary inside `unshare
/// --map-auto --map-root-user`, where the process is uid 0 over the
/// invoking user's subordinate ids, and requires the instrument above to
/// report exactly one test passed, so a filter matching nothing cannot
/// read as green. A box where the namespace cannot be entered prints a
/// SKIP naming why and passes, and has no watch.
///
/// Perturbation: as the instrument's, watched through this test.
#[test]
fn the_member_spawn_is_watched_inside_a_user_namespace() {
    if nix::unistd::geteuid().is_root() {
        return the_member_spawn_lands_the_members_identity_as_root();
    }
    let exe = std::env::current_exe().expect("the test binary names itself");
    let ran = std::process::Command::new("unshare")
        .args(["--map-auto", "--map-root-user"])
        .arg(&exe)
        .args([
            "--exact",
            "tests::the_member_spawn_lands_the_members_identity_as_root",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(std::process::Stdio::null())
        .output();
    let output = match ran {
        Ok(output) => output,
        Err(e) => {
            diag!("SKIP member spawn watch: unshare could not run: {e}");
            return;
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.starts_with("unshare:") {
        diag!(
            "SKIP member spawn watch: no user namespace here: {}",
            stderr.trim()
        );
        return;
    }
    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "the member spawn failed inside the namespace\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

/// **A part's look that read no list is judged for its one reader** (Spec
/// section 4, 77 (e)): no list passes; a filesystem keeping none is refused,
/// since the config laid there must carry weaver-admin's entry and the line
/// would otherwise fail after `gate-con adopt` ran; too many entries and any
/// other failure are refused. Perturbation: pass the filesystem keeping none,
/// as the custody look does, and the second assertion fails.
#[test]
fn a_part_on_a_filesystem_keeping_no_list_is_refused() {
    assert_eq!(reader_list_unread(nix::errno::Errno::ENODATA), Ok(()));
    assert!(reader_list_unread(nix::errno::Errno::EOPNOTSUPP).is_err());
    assert!(reader_list_unread(nix::errno::Errno::ERANGE).is_err());
    assert!(reader_list_unread(nix::errno::Errno::EIO).is_err());
}

/// **The access-control look fails closed** (#98; the custody audit's G16):
/// an entry is one, no attribute or no support is none, and any other error
/// is the look failing, never read as no entry. Perturbation: answer every
/// error `Ok(false)`, as the path look this replaced did, and the I/O error
/// passes.
#[test]
fn the_access_control_look_fails_closed() {
    assert_eq!(
        acl_entry_answer(12, nix::errno::Errno::UnknownErrno),
        Ok(true)
    );
    assert_eq!(acl_entry_answer(-1, nix::errno::Errno::ENODATA), Ok(false));
    assert_eq!(
        acl_entry_answer(-1, nix::errno::Errno::EOPNOTSUPP),
        Ok(false)
    );
    assert_eq!(
        acl_entry_answer(-1, nix::errno::Errno::EIO),
        Err(nix::errno::Errno::EIO)
    );
    assert_eq!(
        acl_entry_answer(-1, nix::errno::Errno::EACCES),
        Err(nix::errno::Errno::EACCES)
    );
}

/// **A listener that is not the worker is refused, the run untouched**
/// (#98; the custody audit's G3): with a run standing and a stranger at the
/// coordination socket, `unload` refuses `BoundaryUnverified` at its
/// observation, never escalating the run on a stranger's word, the marker
/// still open and the run lock's holder alive; `show` and `stop` refuse the
/// same, never reading the stranger as a silent run or telling the operator
/// that nothing runs. Perturbation: read the wrong peer as a silent run in
/// `observe`, and `show` answers by the ladder; map it to `NoResidency` in
/// `stop`, and stop says nothing runs.
#[test]
fn a_listener_that_is_not_the_worker_is_refused_and_the_run_untouched() {
    let (config, _scratch) = scratch_config("wrong-peer");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let mut holder = stand_in_holder(&config);
    let _listener = silent_worker(&config);
    TEST_WORKER_UID.with(|uid| uid.set(Some(nix::unistd::getuid().as_raw().wrapping_add(1))));
    let shown = show(&config);
    let unloaded = unload_within(&config, TEST_UNLOAD_BOUNDS, false);
    let stopped = stop(&config);
    TEST_WORKER_UID.with(|uid| uid.set(None));
    let alive = holder
        .try_wait()
        .map(|status| status.is_none())
        .unwrap_or(false);
    end(holder);
    assert_eq!(shown, Err(LifecycleRefusal::BoundaryUnverified));
    assert_eq!(unloaded, Err(LifecycleRefusal::BoundaryUnverified));
    assert_eq!(stopped, Err(LifecycleRefusal::BoundaryUnverified));
    assert!(alive, "the run lock's holder is never escalated");
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open { run: "r-1".into() }),
        "the marker stays open"
    );
}

// ------------------------------------------------------------- the agent's cgroup

/// The agent's cgroup made for `run` beneath a delegated scratch invoker,
/// its record in the config's run directory, as the start step makes it.
fn agent_cgroup_for(
    config: &ServiceConfig,
    tag: &str,
    run: &str,
) -> (containment::tests::ScratchCgroup, containment::Cgroup) {
    agent_cgroup_owned_for(
        config,
        tag,
        run,
        (
            nix::unistd::getuid().as_raw(),
            nix::unistd::getgid().as_raw(),
        ),
    )
}

/// [`agent_cgroup_for`], its files given to `owners`, shell-con's among
/// them where it names one.
fn agent_cgroup_owned_for(
    config: &ServiceConfig,
    tag: &str,
    run: &str,
    owners: impl Into<containment::Owners>,
) -> (containment::tests::ScratchCgroup, containment::Cgroup) {
    use std::os::fd::AsFd;
    let scratch = containment::tests::ScratchCgroup::new(tag);
    containment::tests::mark_delegated(&scratch.cgroup);
    let run_directory = agent_cgroup::open_run_directory(&config.run_directory()).unwrap();
    let made = agent_cgroup::make_beneath(
        containment::Cgroup::open(scratch.cgroup.relative()),
        run_directory.as_fd(),
        &config.agent,
        run,
        owners,
        nix::unistd::getuid().as_raw(),
    )
    .expect("the agent's cgroup is made");
    drop(made);
    let cgroup = scratch
        .cgroup
        .child(&agent_cgroup::cgroup_name(&config.agent))
        .unwrap();
    (scratch, cgroup)
}

/// **An `unload` over an ended run with a stray in `run/` answers `Unloaded`
/// only with the agent's cgroup gone** (`weaver-admin-Spec` 6.1, C2's
/// instrument; 3.0, S0d), and `show` names the stray until then (rung (iv)).
/// Perturbation: drop the run end from the ended run's conclusion, and the
/// unload answers `InTransition` naming the stray. **The act's record names
/// that run** (#1214): note it after the run end, and it names the marker's.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_an_unload_over_an_ended_run_ends_its_stray() {
    let (config, _report, _base) = territory_with_one_room_file("cg-unload");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-0".into() }),
    )
    .unwrap();
    let (scratch, agent) = agent_cgroup_for(&config, "cg-unload", "r-1");
    let mut stray = containment::tests::escaper_in(&agent.child("worker/run").unwrap());
    match show(&config) {
        Ok(LifecycleAnswer::InTransition { constituents }) => {
            assert!(constituents.contains(&stray.id()), "{constituents:?}");
        }
        other => panic!("show names the stray, not {other:?}"),
    }
    let _ = acts::ActStart::draw();
    assert_eq!(
        unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        unloaded()
    );
    assert_eq!(
        acts::noted_run().as_deref(),
        Some("r-1"),
        "the act names the run that it ended, and not the marker's"
    );
    assert!(stray.wait().is_ok(), "the stray is ended");
    assert!(
        scratch
            .cgroup
            .child(&agent_cgroup::cgroup_name(&config.agent))
            .is_err(),
        "the agent's cgroup is gone"
    );
    assert_eq!(show(&config), unloaded());
}

/// **A conclusion never ends another load's cgroup** (6.1, ownership is
/// the record's): a `Left` concluded for `r-1` while the record names `r-2`
/// leaves that cgroup and its stray, and answers by the ladder, naming the
/// stray, never `Unloaded`. Perturbation: conclude by the record's run, and
/// the stray dies.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_conclusion_never_ends_another_loads_cgroup() {
    let (config, _report, _base) = territory_with_one_room_file("cg-other");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let (_scratch, agent) = agent_cgroup_for(&config, "cg-other", "r-2");
    let mut stray = containment::tests::escaper_in(&agent.child("worker/run").unwrap());
    let left = Left {
        save_point: None,
        forced: true,
        no_state: false,
    };
    match conclude_answered(&config, LeaveDirected::Forced, Some("r-1"), &left) {
        Ok(LifecycleAnswer::InTransition { constituents }) => {
            assert!(constituents.contains(&stray.id()), "{constituents:?}");
        }
        other => panic!("the ladder names the stray, not {other:?}"),
    }
    assert!(
        stray.try_wait().unwrap().is_none(),
        "another load's stray runs on"
    );
    let _ = stray.kill();
    let _ = stray.wait();
}

/// **The escalation concludes the record's run, never the marker's** (6.1,
/// ownership is the record's; the Planner's grade of #165): a load killed
/// between its record and its marker leaves the marker open on `r-1` and
/// the record naming `r-2`, and a forced unload escalated past the leave's
/// bound ends `r-2`'s cgroup and its stray before it answers `Unloaded`.
/// Perturbation: conclude the marker's run, and the run end reads
/// `NotOwned`, the stray running on.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_the_escalation_concludes_the_records_run() {
    let (config, _report, _base) = territory_with_one_room_file("cg-escalated");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let (scratch, agent) = agent_cgroup_for(&config, "cg-escalated", "r-2");
    let mut stray = containment::tests::escaper_in(&agent.child("worker/run").unwrap());
    let holder = stand_in_holder(&config);
    let _worker = timed_worker(
        &config,
        vec![(std::time::Duration::ZERO, idle_declaring((None, None)))],
    );
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    end(holder);
    assert_eq!(answered, unloaded());
    assert!(stray.wait().is_ok(), "the stray is ended");
    assert!(
        scratch
            .cgroup
            .child(&agent_cgroup::cgroup_name(&config.agent))
            .is_err(),
        "the agent's cgroup is gone"
    );
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Forced { run: "r-1".into() })
    );
}

/// **A rollback answers why the run lock stayed held** (6.1; #990): a process
/// outside the agent's scope holds it, so nobody was signalled, and the answer
/// is `LockHolderUnknown`. `WorkerWouldNotExit` is a worker's that was
/// signalled and stayed. Perturbation: answer `WorkerWouldNotExit` for every
/// held lock, and a person looks for a worker that hangs where none does.
#[test]
fn a_rollback_names_why_the_run_lock_stayed_held() {
    let (config, _scratch) = scratch_config("rollback-outside-holder");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let _held = start::take_run_lock(&config.run_directory())
        .unwrap()
        .expect("the lock is free");
    // No process stands in this scope, so this one, the holder, is outside it.
    start::TEST_SCOPE.with(|named| {
        *named.borrow_mut() = Some("/weaver.slice/weaver-no-such-agent.scope".into());
    });
    let mut standing = Standing {
        forked: true,
        cgroup_run: Some("r-1".into()),
        ..Standing::default()
    };
    let (account, contained) = roll_back(&config, &mut standing);
    start::TEST_SCOPE.with(|named| *named.borrow_mut() = None);
    assert_eq!(
        contained,
        Err(LifecycleRefusal::LockHolderUnknown),
        "{account}"
    );
    assert!(
        account.contains("the run lock did not free, left for the next unload"),
        "{account}"
    );
}

/// **An unload whose escalation is refused still names the run** (#1214): no
/// worker listens, and the run lock's holder is outside the agent's scope.
/// Perturbation: note the run only where the escalation has ended it, and the
/// record names none.
#[test]
fn an_unload_that_may_not_end_the_holder_names_the_run() {
    let (config, _scratch) = scratch_config("unload-outside-holder");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let _held = start::take_run_lock(&config.run_directory())
        .unwrap()
        .expect("the lock is free");
    // No process stands in this scope, so this one, the holder, is outside it.
    start::TEST_SCOPE.with(|named| {
        *named.borrow_mut() = Some("/weaver.slice/weaver-no-such-agent.scope".into());
    });
    let _ = acts::ActStart::draw();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, false);
    start::TEST_SCOPE.with(|named| *named.borrow_mut() = None);
    assert_eq!(answered, Err(LifecycleRefusal::LockHolderUnknown));
    assert_eq!(acts::noted_run().as_deref(), Some("r-1"));
}

/// **An escalation that empties the agent's scope leaves the run it ended
/// named** (#1214): PID1 takes the cgroup with the scope's last process, so
/// after the escalation the record's cgroup is gone and the marker of a load
/// that died early still stands on the run before. The holder here takes the
/// cgroup away as it ends. Perturbation: note the run again after the
/// escalation, and the act names `r-0`.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_an_escalation_that_empties_the_scope_names_the_run_it_ended() {
    use std::io::Read;
    let (config, _report, _base) = territory_with_one_room_file("cg-emptied");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-0".into() }),
    )
    .unwrap();
    let (scratch, agent) = agent_cgroup_for(&config, "cg-emptied", "r-1");
    let lock = start::take_run_lock(&config.run_directory())
        .unwrap()
        .expect("the lock is free");
    // The lock's description is the child's standard input, and its own copy
    // here goes, so the lock frees as the child ends.
    // SAFETY: the lock outlives the borrow.
    let held = unsafe { std::os::fd::BorrowedFd::borrow_raw(lock.raw()) }
        .try_clone_to_owned()
        .unwrap();
    let mut holder = std::process::Command::new("python3")
        .args(["-I", "-c"])
        .arg(
            "import os, signal, sys\n\
             def end(*_):\n    \
                 [os.rmdir(d) for d, _, _ in os.walk(sys.argv[1], topdown=False)]\n    \
                 os._exit(0)\n\
             signal.signal(signal.SIGTERM, end)\n\
             print('ready', flush=True)\n\
             while True: signal.pause()",
        )
        .arg(format!("/sys/fs/cgroup{}", agent.relative()))
        .stdin(held)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(lock);
    let mut ready = [0; 5];
    holder
        .stdout
        .as_mut()
        .unwrap()
        .read_exact(&mut ready)
        .unwrap();
    let _ = acts::ActStart::draw();
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, false);
    assert!(holder.wait().unwrap().success(), "the holder took it away");
    assert!(
        scratch
            .cgroup
            .child(&agent_cgroup::cgroup_name(&config.agent))
            .is_err(),
        "the agent's cgroup is gone"
    );
    assert_eq!(answered, unloaded());
    assert_eq!(
        acts::noted_run().as_deref(),
        Some("r-1"),
        "the act names the run that it ended, and not the marker's"
    );
}

/// **A rollback whose escalation left the run lock held ends no cgroup**
/// (6.1, admin's run end runs once the run lock is free): the cgroup the
/// load made and its record are left for the next `unload`, and the
/// rollback refuses as the escalation did. Perturbation: run the run end
/// whether or not the lock freed, and the stray dies.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_rollback_with_the_lock_held_ends_no_cgroup() {
    use std::os::fd::AsFd;
    let (config, _report, _base) = territory_with_one_room_file("cg-held");
    let (_scratch, agent) = agent_cgroup_for(&config, "cg-held", "r-1");
    let mut stray = containment::tests::escaper_in(&agent.child("worker/run").unwrap());
    let (account, contained) = end_rolled_back_cgroup(
        &config,
        "load",
        "r-1",
        Err(LifecycleRefusal::WorkerWouldNotExit),
    );
    assert_eq!(
        contained,
        Err(LifecycleRefusal::WorkerWouldNotExit),
        "{account}"
    );
    assert!(stray.try_wait().unwrap().is_none(), "nothing is killed");
    let run_directory = agent_cgroup::open_run_directory(&config.run_directory()).unwrap();
    assert!(
        containment::read_record(run_directory.as_fd(), &config.agent)
            .unwrap()
            .is_some(),
        "the record is kept for the next unload"
    );
    let _ = stray.kill();
    let _ = stray.wait();
}

/// **A constituent that cannot move itself into its leaf never execs, and
/// the move comes before the privilege drop** (`weaver-admin-Spec` 6.1, C4;
/// the plan's first review focus): a placement descriptor the child cannot
/// write ends the worker's child in `pre_exec` with the write's own `EBADF`,
/// so the spawn fails and the load rolls back. Run unprivileged, a move
/// placed after the drop would meet the drop's `EPERM` first. Perturbations:
/// drop the move from the spawn, or move it after the drop, and the spawn
/// fails with `EPERM`.
#[test]
fn a_constituent_that_cannot_move_itself_never_execs() {
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-placement-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let run_directory = base.join("run");
    std::fs::create_dir_all(&run_directory).unwrap();
    let run_lock = start::take_run_lock(&run_directory).unwrap().unwrap();
    let card_cache = crate::card_cache::make(&run_directory).unwrap();
    let (log, _) = start::open_log(&base.join("worker.log"), None).unwrap();
    // Opened read-only: the child's write of `0` fails.
    let unwritable = std::fs::File::open("/dev/null").unwrap();
    let placement = std::os::fd::AsRawFd::as_raw_fd(&unwritable);
    let worker = start::spawn_worker(start::WorkerStart {
        binary: std::path::Path::new("/bin/sleep"),
        arguments: vec!["30".to_string()],
        uid: 4242,
        gid: 4243,
        home: std::path::Path::new("/nonexistent/home/alpha"),
        library_path: None,
        log: &log,
        run_lock: &run_lock,
        card_cache: &card_cache,
        placement,
    });
    assert_eq!(
        worker.err().and_then(|error| error.raw_os_error()),
        Some(nix::libc::EBADF),
        "the worker's child ends at its move"
    );
}

/// **A `Left` no marker names concludes the record's run** (6.1, ownership;
/// D2): the conclusion ends the recorded cgroup and its stray before it
/// prints, as the escalation's conclusion does. Perturbation: skip the run
/// end where no marker names the run, and the answer names the stray.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_left_no_marker_names_still_passes_the_run_end() {
    let (config, _report, _base) = territory_with_one_room_file("cg-no-marker");
    let (scratch, agent) = agent_cgroup_for(&config, "cg-no-marker", "r-1");
    let mut stray = containment::tests::escaper_in(&agent.child("worker/tools").unwrap());
    let left = Left {
        save_point: None,
        forced: true,
        no_state: false,
    };
    assert_eq!(
        conclude_answered(&config, LeaveDirected::Forced, None, &left),
        unloaded()
    );
    assert!(stray.wait().is_ok(), "the stray is ended");
    assert!(
        scratch
            .cgroup
            .child(&agent_cgroup::cgroup_name(&config.agent))
            .is_err(),
        "the agent's cgroup is gone"
    );
}

/// **A rollback whose run end refuses answers that refusal** (6.1, the run
/// end's failures, a rollback's included): a cgroup the layout does not
/// name beneath `tools/` makes the removal fail, and the rollback answers
/// `BoundaryUnverified`, the record kept. Perturbation: swallow the run
/// end's refusal into the account, and the rollback answers success.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_rollback_whose_run_end_refuses_answers_it() {
    use std::os::fd::AsFd;
    let (config, _report, _base) = territory_with_one_room_file("cg-rollback");
    let (_scratch, agent) = agent_cgroup_for(&config, "cg-rollback", "r-1");
    agent
        .child("worker/tools")
        .unwrap()
        .make_child("extra")
        .unwrap();
    let mut standing = Standing {
        cgroup_run: Some("r-1".into()),
        ..Standing::default()
    };
    let (account, contained) = roll_back(&config, &mut standing);
    assert_eq!(
        contained,
        Err(LifecycleRefusal::BoundaryUnverified),
        "{account}"
    );
    let run_directory = agent_cgroup::open_run_directory(&config.run_directory()).unwrap();
    assert!(
        containment::read_record(run_directory.as_fd(), &config.agent)
            .unwrap()
            .is_some(),
        "the record is kept for the next unload"
    );
}

/// **The shell's grant is built at the inventory where `sh` is elected, and
/// refuses where it cannot be** (#29, Spec sections 4 and 9): not elected is
/// no grant and no look at the root. Elected with no `shell-binary` refuses
/// `ConfigInvalid` with no field. Elected over a binary that does not judge
/// refuses `BoundaryUnverified`.
///
/// Perturbation: let `shell_grant` answer `None` for a missing key and the
/// second case passes.
#[test]
fn the_shells_grant_refuses_without_its_binary() {
    let run = PathBuf::from("/run/weaver.run/alpha");
    assert_eq!(
        shell_grant(false, None, &run, 0, 16_384).map(|g| g.is_none()),
        Ok(true)
    );
    assert_eq!(
        shell_grant(true, None, &run, 0, 16_384).err(),
        Some(LifecycleRefusal::ConfigInvalid { field: None })
    );
    let missing = std::path::Path::new("/nonexistent/busybox");
    assert_eq!(
        shell_grant(true, Some(missing), &run, 0, 16_384).err(),
        Some(LifecycleRefusal::BoundaryUnverified)
    );
}

/// **shell-con's grant is built at the inventory where `tool-set` elects
/// a shell-con tool, and refuses where it cannot be** (Spec sections 4 and 9):
/// not elected is no grant and no look at the root. Elected with no
/// `shell-con-binary` or `python-interpreter` refuses `ConfigInvalid` with no
/// field; elected over keys that do not judge refuses `BoundaryUnverified`.
/// Neither leaves a judged shell-con on the inventory.
///
/// Perturbation: let `grant_shell_con` answer `Ok` where the keys are absent,
/// and the second case passes.
#[test]
fn the_shell_cons_grant_refuses_without_its_keys() {
    let over = |tools: &str| inventory::Inventory {
        config: weaver_types::parse(&format!(
            "session = \"s-1\"\ntool-set = {tools}\n{}",
            concat!(
                "[spu-instruction.decoder]\nresidual-readout-election = false\n",
                "tunable-values = {}\n",
                "[spu-instruction.decoder.model-binding]\nartifact = \"a\"\ndevices = [0]\n",
                "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
                "file-type = \"bf16\"\n",
                "[gate-instruction.access-rule]\nallowed-uids = [0]\nallowed-gids = []\n",
                "denied-uids = []\n",
            )
        ))
        .expect("the declaration parses"),
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Diagnostic,
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    let mut config = unread_config();
    let mut inventory = over("[\"sh\"]");
    assert_eq!(
        grant_shell_con(&config, &mut inventory, shell_con::look_up),
        Ok(())
    );
    assert!(inventory.shell_con.is_none(), "not elected, nothing judged");
    let mut inventory = over("[\"run_python\"]");
    assert_eq!(
        grant_shell_con(&config, &mut inventory, shell_con::look_up),
        Err(LifecycleRefusal::ConfigInvalid { field: None })
    );
    assert!(inventory.shell_con.is_none());
    config.shell_con_binary = Some(PathBuf::from("/nonexistent/bin/weaver-shell-con"));
    config.python_interpreter = Some(PathBuf::from(
        "/nonexistent/lib/weaver-shell-con-python/bin/python3.10",
    ));
    assert_eq!(
        grant_shell_con(&config, &mut inventory, shell_con::look_up),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert!(inventory.shell_con.is_none());
}

/// A serving inventory electing `run_python`, its shell-con judged against a
/// scratch prefix, territory and run directory, with the account database
/// and the drive stood in: the agent `weaver-alpha` at uid and gid 980, the
/// member at 1, and shell-con the suite's own uid and gid.
struct ShellConFixture {
    _root: crate::scratch::Scratch,
    config: ServiceConfig,
    inventory: inventory::Inventory,
    prefix: PathBuf,
}

fn shell_con_fixture(tag: &str) -> ShellConFixture {
    use std::os::unix::fs::PermissionsExt;
    let root = shell_con::tests::scratch(&format!("main-{tag}"));
    let prefix = shell_con::tests::laid_prefix(&root);
    let territory = root.join("territory");
    std::fs::create_dir_all(territory.join(shell_con::FOLDER)).unwrap();
    std::fs::set_permissions(
        territory.join(shell_con::FOLDER),
        std::fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let mut config = unread_config();
    config.coordination_root = root.join("coordination");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let published = root.join("save-points");
    std::fs::create_dir_all(&published).unwrap();
    config.save_points = Some(save_points::open_directory(&published).unwrap());
    config.shell_con_binary = Some(prefix.join("bin/weaver-shell-con"));
    config.python_interpreter = Some(prefix.join("lib/weaver-shell-con-python/bin/python3.10"));
    config.territory_fd = Some(
        nix::fcntl::open(
            &territory,
            nix::fcntl::OFlag::O_RDONLY | nix::fcntl::OFlag::O_DIRECTORY,
            nix::sys::stat::Mode::empty(),
        )
        .unwrap(),
    );
    let declaration = weaver_types::parse(concat!(
        "session = \"s-1\"\ntool-set = [\"run_python\"]\n",
        "[spu-instruction.decoder]\nresidual-readout-election = false\ntunable-values = {}\n",
        "[spu-instruction.decoder.model-binding]\nartifact = \"a\"\ndevices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
        "[gate-instruction.access-rule]\nallowed-uids = [0]\nallowed-gids = []\ndenied-uids = []\n",
    ))
    .expect("the declaration parses");
    let gate_instruction = declaration.gate_instruction.clone().expect("serving");
    let inventory = inventory::Inventory {
        config: declaration,
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Serving {
            gate_instruction,
            shell: None,
            shell_con: None,
            turn_tool_seconds: 180,
        },
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    ShellConFixture {
        _root: root,
        config,
        inventory,
        prefix,
    }
}

/// The account database the fixture stands in.
fn fixture_accounts(name: &str) -> (Option<shell_con::Found>, Option<u32>) {
    let own = (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    );
    let (uid, gid) = match name {
        "weaver-alpha" => (980, 980),
        "weaver-alpha-shellcon" => own,
        _ => return (None, None),
    };
    (
        Some(shell_con::Found {
            uid,
            gid,
            shell: PathBuf::from("/usr/sbin/nologin"),
        }),
        Some(gid),
    )
}

/// **An agent of the earlier layout refuses where it elects a tool of
/// shell-con's, naming the folder** (Spec section 9): its territory holds
/// `runner/`. The refusal comes before the keys, which such a root holds
/// under their earlier names. With no such tool nothing is asked of it.
///
/// Perturbation: drop the `judge_layout` call, and the fixture, sound in all
/// else, is granted shell-con.
#[test]
fn an_agent_of_the_earlier_layout_refuses_only_with_a_tool() {
    let mut fixture = shell_con_fixture("earlier-layout");
    let territory = fixture._root.0.join("territory");
    std::fs::create_dir(territory.join("runner")).unwrap();
    let grant = |fixture: &mut ShellConFixture| {
        grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
    };
    assert_eq!(
        grant(&mut fixture),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert!(fixture.inventory.shell_con.is_none());
    fixture.config.shell_con_binary = None;
    fixture.config.python_interpreter = None;
    assert_eq!(
        grant(&mut fixture),
        Err(LifecycleRefusal::BoundaryUnverified),
        "the folder is judged before the keys"
    );
    fixture.inventory.config.tool_set = vec![weaver_types::ToolName("sh".into())];
    assert_eq!(grant(&mut fixture), Ok(()));
    let why = shell_con::judge_layout(std::os::fd::AsFd::as_fd(
        fixture.config.territory_fd.as_ref().unwrap(),
    ))
    .expect_err("the folder stands");
    assert!(
        why.starts_with("runner/ ") && why.contains("made anew"),
        "{why}"
    );
}

/// **An agent's root that still holds the earlier keys reads** (Spec section
/// 9): `runner-binary` and `runner-interpreter` are passed over, whatever
/// they say. Perturbation: read either as an optional path, and the relative
/// value fails the read.
#[test]
fn the_earlier_keys_in_a_root_are_passed_over() {
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-root-earlier-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&root);
    write_root(&root);
    std::fs::write(root.join("runner-binary"), "relative/path").unwrap();
    std::fs::write(root.join("runner-interpreter"), "relative/path").unwrap();
    let config = load_service_config_from(&root, "alpha").expect("the earlier keys are no refusal");
    assert_eq!(config.shell_con_binary, None);
    assert_eq!(config.python_interpreter, None);
    let _ = std::fs::remove_dir_all(&root);
}

/// **A serving inventory electing shell-con carries its grant on the
/// binding** (Spec sections 4 and 9, `weaver-types-Spec` section 2): the
/// tools, the socket in the run directory's `shell-con/`, shell-con's uid, the
/// canonical interpreter, the manifest's digest, and the clock maximum as the
/// declaration's `[shell-con]` table resolves it, a declared value and never
/// the default beside it, and the inventory keeps
/// shell-con as judged.
///
/// Perturbations: leave the grant off the serving binding, and the binding's
/// assertion fails; fill any of the four bounds from
/// `ShellConBounds::resolve(None)`, and the grant carries that key's default
/// where another value is declared; carry the default answer bound, and the
/// declared 2048 is lost.
#[test]
fn a_serving_inventory_carries_the_shell_cons_grant() {
    use sha2::Digest;
    let mut fixture = shell_con_fixture("grant");
    fixture.inventory.config.tool_answer_bytes = Some(2_048);
    fixture.inventory.config.shell_con = Some(weaver_types::ShellConBounds {
        clock_max_seconds: Some(77),
        python: Some(weaver_types::PythonBounds {
            processes: Some(17),
            ..Default::default()
        }),
        ..Default::default()
    });
    grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
        .expect("shell-con judges");
    let manifest =
        std::fs::read(fixture.prefix.join("lib/weaver-shell-con-python.manifest")).unwrap();
    let expected = weaver_types::ShellConGrant {
        tools: vec![weaver_types::ToolName("run_python".into())],
        socket: fixture
            .config
            .run_directory()
            .join("shell-con/shell-con.sock"),
        uid: nix::unistd::geteuid().as_raw(),
        python: Some(weaver_types::PythonGrant {
            interpreter: std::fs::canonicalize(
                fixture
                    .prefix
                    .join("lib/weaver-shell-con-python/bin/python3.10"),
            )
            .unwrap(),
            tree_sha256: sha2::Sha256::digest(&manifest)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            address_space_bytes: 4_294_967_296,
            processes: 17,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: 77,
        answer_bytes: 2_048,
    };
    match &fixture.inventory.binding {
        weaver_types::EnterBinding::Serving { shell_con, .. } => {
            assert_eq!(shell_con.as_ref(), Some(&expected));
        }
        other => panic!("the binding stays serving, not {other:?}"),
    }
    let judged = fixture
        .inventory
        .shell_con
        .as_ref()
        .expect("shell-con is kept");
    assert_eq!(judged.account.uid, nix::unistd::geteuid().as_raw());
}

/// **An agent with `write_file` alone loads where no tree stands** (Spec
/// sections 4 and 9): the root names no `python-interpreter` and the prefix
/// holds no tree, and the grant holds no `python`. The same machine refuses the
/// agent that elects `run_python`.
///
/// Perturbation: judge the interpreter or digest the manifest whatever is
/// elected, and the grant is refused.
#[test]
fn a_write_file_agent_is_granted_where_no_tree_stands() {
    let mut fixture = shell_con_fixture("no-tree");
    std::fs::remove_dir_all(fixture.prefix.join("lib")).unwrap();
    fixture.config.python_interpreter = None;
    let grant = |fixture: &mut ShellConFixture| {
        grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
    };
    assert_eq!(
        grant(&mut fixture),
        Err(LifecycleRefusal::ConfigInvalid { field: None }),
        "run_python needs the key"
    );
    fixture.inventory.config.tool_set = vec![weaver_types::ToolName("write_file".into())];
    assert_eq!(grant(&mut fixture), Ok(()));
    match &fixture.inventory.binding {
        weaver_types::EnterBinding::Serving {
            shell_con: Some(granted),
            ..
        } => assert_eq!(granted.python, None),
        other => panic!("shell-con's grant, not {other:?}"),
    }
}

/// **A shell-con sharing the agent's id refuses at the inventory** (Spec
/// section 9): the account database answering shell-con with the agent's
/// own group, its uid still the suite's own, which owns the folder, leaves
/// no grant and no shell-con. Only the ids' rule refuses here: the folder, the
/// keys and the account's shape all pass, as the serving fixture shows.
///
/// Perturbation: pass no accounts to `judge_account`, and the grant is built.
#[test]
fn a_shell_con_with_the_agents_group_refuses_at_the_inventory() {
    let mut fixture = shell_con_fixture("shared-gid");
    let shared = |name: &str| match name {
        "weaver-alpha-shellcon" => (
            Some(shell_con::Found {
                uid: nix::unistd::geteuid().as_raw(),
                gid: 980,
                shell: PathBuf::from("/usr/sbin/nologin"),
            }),
            Some(980),
        ),
        other => fixture_accounts(other),
    };
    assert_eq!(
        grant_shell_con(&fixture.config, &mut fixture.inventory, shared),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert!(fixture.inventory.shell_con.is_none());
}

/// **shell-con's owners reach the layout, and its socket folder is laid,
/// at a serving load alone** (Spec sections 6 and 6.1): with the grant on
/// the serving binding, `layout_owners` names shell-con's account and the
/// load lays the run directory's `shell-con/` at `2750`; the same judged shell-con
/// under a `Seeding` binding, which raises no gate, names none and lays none.
///
/// Perturbation: give `layout_owners` no shell-con, and the serving owners'
/// assertion fails; let a `Seeding` run stand shell-con, and the seeding
/// assertions fail.
#[test]
fn a_serving_load_alone_lays_the_shell_cons_parts() {
    let mut fixture = shell_con_fixture("laid");
    grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
        .expect("shell-con judges");
    let own = (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    );
    let account = AgentAccount {
        uid: 980,
        gid: own.1,
        gate_gid: 982,
        home: PathBuf::from("/nonexistent/home"),
    };
    let owners = |fixture: &ShellConFixture| layout_owners(&account, &fixture.inventory).shell_con;
    assert_eq!(
        owners(&fixture),
        Some(containment::ShellConOwner {
            uid: own.0,
            gid: own.1,
            memory_bytes: 8 << 30,
        })
    );
    fixture.inventory.config.shell_con = Some(weaver_types::ShellConBounds {
        memory_bytes: Some(9 << 30),
        ..Default::default()
    });
    assert_eq!(
        owners(&fixture).map(|owner| owner.memory_bytes),
        Some(9 << 30)
    );
    lay_shell_con_socket_folder(&fixture.config, &fixture.inventory, own.1).expect("laid");
    assert_eq!(
        shell_con::socket_folder_shape(&fixture.config.run_directory()).unwrap(),
        (own.0, own.1, shell_con::SOCKET_FOLDER_MODE)
    );
    shell_con::remove_socket_folder(&fixture.config.run_directory()).unwrap();
    fixture.inventory.binding = weaver_types::EnterBinding::Seeding {
        prompt: Some("p".into()),
        entries: None,
    };
    assert!(fixture.inventory.shell_con.is_some(), "still judged");
    assert_eq!(layout_owners(&account, &fixture.inventory).shell_con, None);
    lay_shell_con_socket_folder(&fixture.config, &fixture.inventory, own.1)
        .expect("nothing to lay");
    assert!(
        std::fs::symlink_metadata(
            fixture
                .config
                .run_directory()
                .join(shell_con::SOCKET_FOLDER)
        )
        .is_err(),
        "a seeding run lays no socket folder"
    );
}

/// **Every list a save point names is kept** (contract section 8.1): the
/// manifest holds a line of an unload, one of `save-point`, one recovered
/// from the room and one named by `restore`, each with a list of its own,
/// and the load writes the four to `keep`, sorted, `0640`. A second load
/// makes the file anew. A manifest that does not read refuses. After a removal
/// that keeps two save points, the two lists they name stand there alone.
///
/// Perturbation: leave out the recovered line or the restored one, and the
/// file is short; write over a standing file, and the write of a read-only
/// one refuses.
#[test]
fn every_list_a_save_point_names_is_kept() {
    use std::os::fd::AsFd;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let mut fixture = shell_con_fixture("keep");
    grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
        .expect("shell-con judges");
    let (uid, gid) = (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    );
    let mine = save_points::Owner { uid, gid };
    TEST_PUBLICATION.with(|cell| cell.set(Some((uid, mine))));
    let run_directory = fixture.config.run_directory();
    let keep = run_directory
        .join(shell_con::SOCKET_FOLDER)
        .join(shell_con::KEEP);
    let lay = |fixture: &ShellConFixture| {
        lay_shell_con_socket_folder(&fixture.config, &fixture.inventory, gid)
    };
    lay(&fixture).expect("an agent with no save point");
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), "");
    let lists: Vec<String> = ["d", "b", "c", "a"].iter().map(|c| c.repeat(64)).collect();
    let room = fixture._root.join("room");
    std::fs::create_dir_all(&room).unwrap();
    let published = fixture.config.save_points_fd().unwrap();
    let files: Vec<Vec<u8>> = lists
        .iter()
        .zip(1..)
        .map(|(list, ordinal)| save_points::tests::save_point_naming(list, ordinal))
        .collect();
    let digests: Vec<String> = files
        .iter()
        .map(|bytes| save_points::judge(bytes).unwrap().digest)
        .collect();
    let report = |at: usize| weaver_types::SavePointReport {
        idle_since: None,
        prompt: weaver_types::HeldPrompt::None,
        save_point: digests[at].clone(),
        name: format!("{}{}", digests[at], save_points::SUFFIX),
        run: weaver_types::RunId("r-1".into()),
        sequence: 1,
        turn: 1,
        event_run: weaver_types::RunId("r-1".into()),
        position: 1,
        entries: None,
        files: Some(lists[at].clone()),
    };
    // The unload's, `save-point`'s and a recovered one; the fourth is found
    // at a `restore`.
    for (at, bytes) in files.iter().take(3).enumerate() {
        std::fs::write(
            room.join(format!("{}{}", digests[at], save_points::SUFFIX)),
            bytes,
        )
        .unwrap();
    }
    save_points::publish(
        save_points::open_directory(&room).unwrap().as_fd(),
        uid,
        published,
        (uid, gid),
        mine,
        &[
            (report(0), save_points::Arrival::Leave),
            (report(1), save_points::Arrival::Demand),
        ],
    )
    .expect("publishes");
    let judged = save_points::judge(&files[3]).unwrap();
    let named = fixture
        ._root
        .join("save-points")
        .join(save_points::published_name(&judged));
    std::fs::write(&named, &files[3]).unwrap();
    std::fs::set_permissions(&named, std::fs::Permissions::from_mode(0o640)).unwrap();
    save_points::name_at_restore(published, (uid, gid), &digests[3], mine, 0).expect("named");
    let arrived: Vec<_> = save_points::read_manifest(published, mine)
        .unwrap()
        .iter()
        .map(|line| line.arrived)
        .collect();
    for arrival in [
        save_points::Arrival::Leave,
        save_points::Arrival::Demand,
        save_points::Arrival::Recovered,
        save_points::Arrival::Restore,
    ] {
        assert!(arrived.contains(&arrival), "{arrival:?} in {arrived:?}");
    }
    std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o666)).unwrap();
    lay(&fixture).expect("laid");
    let expected: String = ["a", "b", "c", "d"]
        .iter()
        .map(|c| format!("{}\n", c.repeat(64)))
        .collect();
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), expected);
    let metadata = std::fs::symlink_metadata(&keep).unwrap();
    assert_eq!(
        (metadata.uid(), metadata.gid(), metadata.mode() & 0o7777),
        (uid, gid, 0o640)
    );
    // **A removal takes its save points' lists out of the next load's `keep`**,
    // and the lines that stay hold theirs.
    let newest = |count: usize| -> String {
        let lines = save_points::read_manifest(published, mine).unwrap();
        let mut lists: Vec<_> = lines[lines.len() - count..]
            .iter()
            .map(|line| format!("{}\n", line.stamp.files.as_deref().unwrap()))
            .collect();
        lists.sort();
        lists.concat()
    };
    let stay = newest(2);
    let two = weaver_types::kept::Kept {
        keep: 2,
        ..Default::default()
    };
    save_points::kept::remove_past_the_newest(published, mine, &two, &mut |_| ());
    lay(&fixture).expect("laid after a removal");
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), stay);
    // A file standing at the name is replaced, never written over.
    std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o400)).unwrap();
    shell_con::write_keep(&run_directory, &Default::default(), gid).expect("made anew");
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), "");
    std::fs::write(
        fixture
            ._root
            .join("save-points")
            .join(save_points::MANIFEST),
        "not a line\n",
    )
    .unwrap();
    assert_eq!(
        lay(&fixture),
        Err(LifecycleRefusal::BoundaryUnverified),
        "a manifest that does not read"
    );
    TEST_PUBLICATION.with(|cell| cell.set(None));
}

/// **An agent with a tool of shell-con's lands no changes** (Spec section 4):
/// its files are as the save point left them, so its state is too. **Nor does
/// one whose save point names files**, since the tools may have been taken away
/// after the run that left the changes. An agent with neither lands what the
/// last run did not save, as before.
///
/// Perturbations: drop the tool-set's question, and the first two cases land;
/// drop the line's, and the last does.
#[test]
fn an_agent_with_a_tool_of_shell_cons_lands_no_changes() {
    let fixture = shell_con_fixture("lands");
    let room = fixture._root.join("territory").join(save_points::ROOM);
    std::fs::create_dir_all(&room).unwrap();
    std::fs::write(room.join("changes-3"), "a turn").unwrap();
    let lands = |tools: &[&str], files: Option<&str>| {
        let tools: Vec<_> = tools
            .iter()
            .map(|tool| weaver_types::ToolName((*tool).into()))
            .collect();
        let line = save_points::ManifestLine {
            idle_since: None,
            prompt: save_points::LinePrompt::Absent,
            ordinal: 1,
            digest: "ab".into(),
            name: "x".into(),
            stamp: save_points::Stamp {
                run: "r-1".into(),
                sequence: 5,
                turn: 1,
                schema: String::new(),
                files: files.map(str::to_string),
                wall_ns: 0,
            },
            position: None,
            arrived: save_points::Arrival::Leave,
            entries: None,
            changes_given_up: 0,
        };
        lands_changes(&fixture.config, &tools, Some(&line))
    };
    assert_eq!(lands(&["run_python"], None), Ok(false));
    assert_eq!(lands(&["sh", "write_file"], None), Ok(false));
    assert_eq!(lands(&["sh"], None), Ok(true));
    assert_eq!(lands(&[], None), Ok(true));
    assert_eq!(lands(&["sh"], Some("cd")), Ok(false));
}

/// **`show` reads shell-con's facts as a stranger's** (contract section 6): a
/// loaded agent with a shell-con has `files`, rendered anew from the five
/// members. A link, a FIFO, another owner's file, one over 1 KiB, a member
/// more, one fewer, one twice or one of another kind leaves `files` out, and
/// `show` still answers. No `files` without a shell-con, nor of an agent
/// that is down.
///
/// Perturbation: drop any one judgment of `read_facts`, and its case has
/// `files`; follow the link, and the link's has.
#[test]
fn show_reads_the_shell_cons_facts_as_a_strangers() {
    let fixture = shell_con_fixture("facts");
    let run_directory = fixture.config.run_directory();
    let uid = nix::unistd::geteuid().as_raw();
    let folder = run_directory.join(shell_con::SOCKET_FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(shell_con::FACTS);
    let loaded = LifecycleAnswer::State {
        state: weaver_types::AgentState::Idle,
        load: None,
        constituents: Vec::new(),
        changes: None,
        replay: None,
    };
    let shown = |owner: u32| shown_files(&fixture.config, &loaded, true, || Some(owner));
    let list = "a".repeat(64);
    let good = format!("{{\"list\":\"{list}\",\"folder\":1,\"store\":2,\"limit\":3,\"room\":4}}");
    std::fs::write(&path, format!("{good}\n")).unwrap();
    assert_eq!(shown(uid), vec![("files", good.clone())]);
    let line: serde_json::Value =
        serde_json::from_str(&render_shown(&loaded, &shown(uid))).unwrap();
    assert_eq!(line["kind"], "state");
    assert_eq!(line["files"]["room"], 4);
    let empty = good.replace(&format!("\"{list}\""), "null");
    std::fs::write(&path, &empty).unwrap();
    assert_eq!(shown(uid), vec![("files", empty)]);
    assert!(shown(uid + 1).is_empty(), "another account's");
    for (case, bytes) in [
        ("over 1 KiB", format!("{good}{}", " ".repeat(1024))),
        ("a member more", good.replace('}', ",\"next\":5}")),
        ("a member fewer", good.replace(",\"room\":4", "")),
        ("a member twice", good.replace('}', ",\"room\":4}")),
        ("a count that is text", good.replace(":4", ":\"4\"")),
        ("a count below zero", good.replace(":4", ":-4")),
        ("a short list", good.replace(&list, "abc")),
        ("another member", good.replace("\"room\"", "\"rooms\"")),
        ("no object", "[1,2,3,4,5]".to_string()),
    ] {
        std::fs::write(&path, bytes).unwrap();
        assert!(shown(uid).is_empty(), "{case}");
    }
    std::fs::remove_file(&path).unwrap();
    assert!(shown(uid).is_empty(), "no file");
    let elsewhere = fixture._root.join("elsewhere");
    std::fs::write(&elsewhere, &good).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
    assert!(shown(uid).is_empty(), "a link");
    std::fs::remove_file(&path).unwrap();
    nix::unistd::mkfifo(&path, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();
    assert!(shown(uid).is_empty(), "a FIFO");
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, &good).unwrap();
    let down = LifecycleAnswer::InTransition {
        constituents: Vec::new(),
    };
    assert!(shown_files(&fixture.config, &down, true, || Some(uid)).is_empty());
}

/// **Files that are not laid are said** (Spec section 4): where the latest
/// save point names a list and the declaration elects no tool of
/// shell-con's, `show` has `files_not_laid` with the list's digest and a
/// load writes its line to `admin.log`. Neither says it where a tool is
/// elected, where the latest names no list, or where the declaration does
/// not read.
///
/// Perturbation: take any line that names a list rather than the latest, and
/// the last case has it; drop the tool-set's question, and the elected cases
/// do.
#[test]
fn files_that_are_not_laid_are_said() {
    use std::os::fd::AsFd;
    use std::os::unix::fs::PermissionsExt;
    let mut fixture = shell_con_fixture("not-laid");
    let (uid, gid) = (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    );
    let mine = save_points::Owner { uid, gid };
    TEST_PUBLICATION.with(|cell| cell.set(Some((uid, mine))));
    let territory = fixture._root.join("territory");
    fixture.config.territory = territory.clone();
    fixture.config.access_gid = gid;
    let declare = |tools: &str| {
        let path = territory.join("agent.toml");
        let source = format!(
            "session = \"s-1\"\ntool-set = [{tools}]\n\
             [spu-instruction.decoder]\nresidual-readout-election = false\ntunable-values = {{}}\n\
             [spu-instruction.decoder.model-binding]\nartifact = \"a\"\ndevices = [0]\n\
             sha256 = \"{}\"\nfile-type = \"bf16\"\n\
             [gate-instruction.access-rule]\nallowed-uids = [0]\nallowed-gids = []\ndenied-uids = []\n",
            "0".repeat(64)
        );
        std::fs::write(&path, source).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    };
    let down = LifecycleAnswer::State {
        state: weaver_types::AgentState::Unloaded,
        load: None,
        constituents: Vec::new(),
        changes: None,
        replay: None,
    };
    let shown = |fixture: &ShellConFixture| shown_files(&fixture.config, &down, false, || None);
    let room = fixture._root.join("room");
    std::fs::create_dir_all(&room).unwrap();
    let publish = |bytes: Vec<u8>| {
        let digest = save_points::judge(&bytes).unwrap().digest;
        std::fs::write(room.join(format!("{digest}{}", save_points::SUFFIX)), bytes).unwrap();
        save_points::publish(
            save_points::open_directory(&room).unwrap().as_fd(),
            uid,
            fixture.config.save_points_fd().unwrap(),
            (uid, gid),
            mine,
            &[],
        )
        .expect("publishes")
        .remove(0)
    };
    declare("\"sh\"");
    assert!(shown(&fixture).is_empty(), "no save point");
    let list = "b".repeat(64);
    let line = publish(save_points::tests::save_point_naming(&list, 1));
    assert_eq!(
        shown(&fixture),
        vec![("files_not_laid", format!("\"{list}\""))]
    );
    let log = || std::fs::read_to_string(territory.join("admin.log")).unwrap_or_default();
    let said = "the agent has files that are not laid, since its declaration elects no tool \
                that works with them; its save points keep them";
    say_files_not_laid(
        &fixture.config,
        "load",
        &[weaver_types::ToolName("write_file".into())],
        &line,
    );
    assert!(!log().contains(said), "{}", log());
    say_files_not_laid(&fixture.config, "load", &[], &line);
    assert_eq!(log().matches(said).count(), 1, "{}", log());
    declare("\"run_python\"");
    assert!(shown(&fixture).is_empty(), "a tool is elected");
    std::fs::write(territory.join("agent.toml"), "not a declaration").unwrap();
    assert!(shown(&fixture).is_empty(), "the declaration does not read");
    declare("\"sh\"");
    // A later save point naming no list: nothing is left unlaid.
    let line = publish(save_points::tests::save_point(
        "r-1",
        2,
        2,
        1_759_788_000_000_000_000,
        b"later",
    ));
    assert!(shown(&fixture).is_empty(), "the latest names none");
    say_files_not_laid(&fixture.config, "load", &[], &line);
    assert_eq!(log().matches(said).count(), 1, "{}", log());
    TEST_PUBLICATION.with(|cell| cell.set(None));
}

/// **The run end removes shell-con's socket folder beside `commands/`**
/// (Spec section 6, step 1): the helper every run end calls after the
/// agent's cgroup takes the run directory's `shell-con/` with what shell-con
/// bound in it, and a run directory holding neither is left as it was.
///
/// Perturbation: drop the socket folder's removal from the helper, and the
/// folder stands after it.
#[test]
fn the_run_end_removes_the_shell_cons_socket_folder() {
    let base = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-run-end-shell-con-{}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&base);
    let mut config = unread_config();
    config.coordination_root = base.0.clone();
    let folder = config.run_directory().join(shell_con::SOCKET_FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(shell_con::SOCKET), b"bound").unwrap();
    let cache = card_cache::make(&config.run_directory()).unwrap();
    assert_eq!(card_cache::make(&config.run_directory()).unwrap(), cache);
    remove_commands(&config, "unload");
    assert!(!cache.exists(), "the empty folder of the card's cache too");
    assert!(
        std::fs::symlink_metadata(&folder).is_err(),
        "the socket folder is removed"
    );
    assert!(config.run_directory().is_dir(), "the run directory stays");
    remove_commands(&config, "unload");
}

/// The pinned busybox copied into `base` with its applet list beside it.
fn laid_busybox(base: &std::path::Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let binary = base.join("busybox");
    crate::test_isolation::copy_executable(
        std::env::var_os("WEAVER_BUSYBOX").expect("WEAVER_BUSYBOX names the pinned build"),
        &binary,
        0o755,
    );
    let applets = "ls\ncat\nhead\ntail\nwc\ngrep\nsort\nuniq\ncut\ntr\ndate\necho\npwd\nmktemp\n";
    std::fs::write(shell::applets_path(&binary), applets).unwrap();
    std::fs::set_permissions(
        shell::applets_path(&binary),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    binary
}

/// **The grant names the judged busybox and the run directory's
/// `commands/`** (#29, Spec section 4): over the stack's build, the grant's
/// binary is the canonical path and its commands are `<run>/commands`, and
/// the judged list is the build's.
#[test]
#[ignore = "judges a built busybox: needs WEAVER_BUSYBOX"]
fn the_shells_grant_names_the_judged_binary_and_commands() {
    use std::os::unix::fs::PermissionsExt;
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-grant-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o755)).unwrap();
    let binary = laid_busybox(&base);
    let run = PathBuf::from("/run/weaver.run/alpha");
    let owner = nix::unistd::geteuid().as_raw();
    let (judged, grant) = shell_grant(true, Some(&binary), &run, owner, 16_384)
        .expect("the build judges")
        .expect("elected");
    assert_eq!(grant.binary, std::fs::canonicalize(&binary).unwrap());
    assert_eq!(grant.commands, run.join("commands"));
    assert_eq!(grant.answer_bytes, 16_384);
    assert_eq!(judged.applets.len(), 14);
}

/// **The shell's grant carries the declaration's `tool-answer-bytes`, with no
/// shell-con elected** (Spec section 4, the operator's approval of 2026-12-25):
/// the inventory electing `sh` alone puts the resolved number on the serving
/// binding, 16384 where the declaration is silent and the declared one where
/// it is not.
///
/// Perturbation: pass `grant_shell` the default whatever is declared, and the
/// second case fails.
#[test]
#[ignore = "judges a built busybox: needs WEAVER_BUSYBOX"]
fn an_inventory_electing_the_shell_alone_carries_the_answer_bound() {
    let mut fixture = shell_con_fixture("shell-answer");
    let base = fixture.config.run_directory();
    fixture.config.shell_binary = Some(laid_busybox(&base));
    fixture.inventory.config.tool_set = vec![weaver_types::ToolName("sh".into())];
    for (declared, carried) in [(None, 16_384), (Some(61_440), 61_440)] {
        fixture.inventory.config.tool_answer_bytes = declared;
        grant_shell(&fixture.config, &mut fixture.inventory).expect("the build judges");
        match &fixture.inventory.binding {
            weaver_types::EnterBinding::Serving {
                shell, shell_con, ..
            } => {
                assert_eq!(
                    shell.as_ref().map(|grant| grant.answer_bytes),
                    Some(carried)
                );
                assert_eq!(*shell_con, None);
            }
            other => panic!("the binding stays serving, not {other:?}"),
        }
    }
}

/// A run directory of the test's own for the start step's making. The
/// floor's refusals the seam's tests read come before it writes anything.
fn seam_run_directory(name: &str) -> (crate::scratch::Scratch, std::os::fd::OwnedFd) {
    let path = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-seam-{name}-{}", std::process::id())),
    );
    std::fs::create_dir(&path).unwrap();
    let directory = agent_cgroup::open_run_directory(&path).unwrap();
    (path, directory)
}

/// **The root instruments' seam** (Spec 6.1, the root instruments' making):
/// set, the start step's making stands the agent's cgroup beneath the cgroup
/// the test runs in and never reaches the scope step's request. The suite's
/// own cgroup is not root's, so here the floor refuses it, naming that
/// cgroup. As root the seam stands the cgroup, which the root lane's
/// composition instruments read. Perturbation: drop the seam, and the making
/// reaches production's request, which the suite refuses.
#[test]
fn the_instruments_seam_makes_beneath_the_tests_own_cgroup() {
    use std::os::fd::AsFd;
    if nix::unistd::geteuid().is_root() {
        eprintln!(
            "SKIP the instruments' seam: as root it stands the cgroup, read by the root lane"
        );
        return;
    }
    let (_scratch, directory) = seam_run_directory("set");
    let own = containment::own_cgroup().unwrap();
    TEST_BENEATH_OWN_CGROUP.with(|seam| seam.set(true));
    let made = start_agent_cgroup(
        directory.as_fd(),
        "seam-fixture",
        "seam-run".into(),
        (0, 0).into(),
    );
    TEST_BENEATH_OWN_CGROUP.with(|seam| seam.set(false));
    match made {
        Err(agent_cgroup::StartRefused::Unverified(why)) => {
            assert!(
                why.contains(&format!("cgroup {own}")),
                "the floor names the test's own cgroup {own}: {why}"
            );
            assert!(!why.contains("never asks the system's PID1"), "{why}");
        }
        Err(other) => panic!("the floor refuses BoundaryUnverified, not {other:?}"),
        Ok(_) => panic!("a cgroup the suite's account owns is never the agent's scope"),
    }
}

/// **The suite never asks the system's PID1 for a scope** (Spec 6.1, the
/// root instruments' making): without the seam the start step's making
/// reaches production's request, and the suite's refuses, so a test that
/// forgets the seam is refused, never answered by PID1. The scope's path is
/// this test's own agent's and absent, so the step goes on to the request.
/// Perturbation: make the suite's request answer as PID1 does, and the step
/// waits out the bound for a move that never comes.
#[test]
fn without_the_seam_productions_request_is_refused_in_the_suite() {
    use std::os::fd::AsFd;
    let (_scratch, directory) = seam_run_directory("unset");
    let agent = format!("seam-fixture-{}", std::process::id());
    match start_agent_cgroup(directory.as_fd(), &agent, "seam-run".into(), (0, 0).into()) {
        Err(agent_cgroup::StartRefused::Unverified(why)) => assert!(
            why.contains("never asks the system's PID1"),
            "production's request is refused in the suite: {why}"
        ),
        Err(other) => panic!("the request's refusal is BoundaryUnverified, not {other:?}"),
        Ok(_) => panic!("the suite never stands the agent's scope"),
    }
}

/// **Only a serving binding looks for the loop**, per Spec section 4: a
/// diagnostic binding carries no wire file and looks at nothing, so a root
/// with no folder two levels above it, which a serving binding refuses,
/// passes untouched. Perturbation: drop the binding's guard, and the
/// diagnostic inventory refuses.
#[test]
fn only_a_serving_binding_looks_for_the_loop() {
    let declaration = weaver_types::parse(concat!(
        "session = \"s-1\"\n",
        "tool-set = []\n",
        "\n",
        "[spu-instruction.decoder]\n",
        "residual-readout-election = false\n",
        "tunable-values = {}\n",
        "\n",
        "[spu-instruction.decoder.model-binding]\n",
        "artifact = \"qwen3-4b-instruct\"\n",
        "devices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
        "\n",
        "[gate-instruction.access-rule]\n",
        "allowed-uids = [0]\n",
        "allowed-gids = []\n",
        "denied-uids = [1701]\n",
    ))
    .expect("the declaration parses");
    let gate_instruction = declaration
        .gate_instruction
        .clone()
        .expect("a serving declaration");
    let mut config = unread_config();
    config.root = PathBuf::from("alpha");
    let inventory_with = |binding| inventory::Inventory {
        config: declaration.clone(),
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding,
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    let mut diagnostic = inventory_with(weaver_types::EnterBinding::Diagnostic);
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut diagnostic),
        Ok(())
    );
    assert_eq!(diagnostic.wires, None);
    let mut serving = inventory_with(weaver_types::EnterBinding::Serving {
        gate_instruction,
        shell: None,
        shell_con: None,
        turn_tool_seconds: 180,
    });
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut serving),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
}

/// **The agent's folder is vouched for by its ancestors**, per Spec section
/// 4, as the territory is: where the folder stands, an ancestor writable by
/// others refuses `BoundaryUnverified`, and the same layout with that
/// ancestor closed reaches the folder and refuses `ConfigInvalid` naming
/// `loop`, no loop being laid. The inventory names this uid's own group, so
/// the control passes the group's resolution and reaches the folder.
/// Skipped, naming why, where the scratch's own ancestors cannot be vouched
/// for. Perturbation: drop the ancestors' judgment, and the row refuses
/// naming `loop`.
#[test]
fn an_agents_folder_under_an_ancestor_others_can_write_refuses() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-loop-ancestors-{}",
        std::process::id()
    )));
    let base = scratch.0.join("etc");
    std::fs::create_dir_all(base.join("admin/alpha")).unwrap();
    std::fs::create_dir_all(base.join("alpha")).unwrap();
    for dir in [&scratch.0, &base, &base.join("admin"), &base.join("alpha")] {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    if judge_ancestors(&base, &[nix::unistd::geteuid().as_raw(), 0]).is_err() {
        eprintln!(
            "SKIP an_agents_folder_under_an_ancestor_others_can_write_refuses: the scratch's own \
             ancestors cannot be vouched for here"
        );
        return;
    }
    let group = nix::unistd::Group::from_gid(nix::unistd::getegid())
        .ok()
        .flatten()
        .expect("this uid's group resolves");
    let declaration = weaver_types::parse(concat!(
        "session = \"s-1\"\n",
        "tool-set = []\n",
        "\n",
        "[spu-instruction.decoder]\n",
        "residual-readout-election = false\n",
        "tunable-values = {}\n",
        "\n",
        "[spu-instruction.decoder.model-binding]\n",
        "artifact = \"qwen3-4b-instruct\"\n",
        "devices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
        "\n",
        "[gate-instruction.access-rule]\n",
        "allowed-uids = [0]\n",
        "allowed-gids = []\n",
        "denied-uids = [1701]\n",
    ))
    .expect("the declaration parses");
    let gate_instruction = declaration
        .gate_instruction
        .clone()
        .expect("a serving declaration");
    let mut config = unread_config();
    config.root = base.join("admin/alpha");
    let mut inventory = inventory::Inventory {
        config: declaration,
        identity: group.name,
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Serving {
            gate_instruction,
            shell: None,
            shell_con: None,
            turn_tool_seconds: 180,
        },
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    // The control: every ancestor closed, the folder holding no loop/.
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("loop".into())),
        })
    );
    assert_eq!(inventory.wires, None);
    // The row: the folder's parent writable by others, with no sticky bit.
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o777)).unwrap();
    let refused = judge_loop(&config, &AgentName("alpha".into()), &mut inventory);
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(refused, Err(LifecycleRefusal::BoundaryUnverified));
}

/// **A serving binding with no loop laid refuses `ConfigInvalid` naming
/// `loop`**, per Spec section 4, on the operator's ruling of 2026-11-29 that
/// every serving agent runs a Python loop: the agent's folder absent, and the
/// folder standing with no `loop/`, each refuse and carry none, and the
/// control, a wire file laid in its shape, carries its election. The
/// inventory names this uid's own group, so each row passes the group's
/// resolution and reaches the folder. Skipped, naming why, where the
/// scratch's own ancestors cannot be vouched for. Perturbation: carry the
/// judgment's absence as before, and both rows pass; refuse with any other
/// refusal, and both rows name it.
#[test]
fn a_serving_binding_with_no_loop_laid_refuses_naming_loop() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-loop-none-{}", std::process::id())),
    );
    let base = scratch.0.join("etc");
    std::fs::create_dir_all(base.join("admin/alpha")).unwrap();
    for dir in [&scratch.0, &base, &base.join("admin")] {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    if judge_ancestors(&base, &[nix::unistd::geteuid().as_raw(), 0]).is_err() {
        eprintln!(
            "SKIP a_serving_binding_with_no_loop_laid_refuses_naming_loop: the scratch's own \
             ancestors cannot be vouched for here"
        );
        return;
    }
    let group = nix::unistd::Group::from_gid(nix::unistd::getegid())
        .ok()
        .flatten()
        .expect("this uid's group resolves");
    let declaration = weaver_types::parse(concat!(
        "session = \"s-1\"\n",
        "tool-set = []\n",
        "\n",
        "[spu-instruction.decoder]\n",
        "residual-readout-election = false\n",
        "tunable-values = {}\n",
        "\n",
        "[spu-instruction.decoder.model-binding]\n",
        "artifact = \"qwen3-4b-instruct\"\n",
        "devices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
        "\n",
        "[gate-instruction.access-rule]\n",
        "allowed-uids = [0]\n",
        "allowed-gids = []\n",
        "denied-uids = [1701]\n",
    ))
    .expect("the declaration parses");
    let gate_instruction = declaration
        .gate_instruction
        .clone()
        .expect("a serving declaration");
    let mut config = unread_config();
    config.root = base.join("admin/alpha");
    let fresh = || inventory::Inventory {
        config: declaration.clone(),
        identity: group.name.clone(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Serving {
            gate_instruction: gate_instruction.clone(),
            shell: None,
            shell_con: None,
            turn_tool_seconds: 180,
        },
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    let refused = LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName("loop".into())),
    };
    // The agent's folder absent.
    let mut inventory = fresh();
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Err(refused.clone()),
        "the agent's folder absent"
    );
    assert_eq!(inventory.wires, None);
    // The folder standing, with no loop/.
    let folder = base.join("alpha");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut inventory = fresh();
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Err(refused),
        "the folder standing with no loop/"
    );
    assert_eq!(inventory.wires, None);
    // A loop/ that stands and holds no loop.
    let laid = folder.join("loop");
    std::fs::create_dir(&laid).unwrap();
    std::fs::set_permissions(&laid, std::fs::Permissions::from_mode(0o750)).unwrap();
    let mut inventory = fresh();
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("loop".into())),
        }),
        "a loop/ holding no loop"
    );
    let lay = |name: &str, text: &[u8], cap: &[u8]| {
        for (file, bytes) in [(format!("{name}.py"), text), (format!("{name}.cap"), cap)] {
            std::fs::write(laid.join(&file), bytes).unwrap();
            std::fs::set_permissions(laid.join(&file), std::fs::Permissions::from_mode(0o640))
                .unwrap();
        }
    };
    // The retired layout's one wire file refuses by name, carrying none.
    std::fs::write(laid.join("wires.py"), b"abc").unwrap();
    std::fs::set_permissions(
        laid.join("wires.py"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    let mut inventory = fresh();
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Err(LifecycleRefusal::BoundaryUnverified),
        "wires.py is the retired layout"
    );
    assert_eq!(inventory.wires, None);
    std::fs::remove_file(laid.join("wires.py")).unwrap();
    // The control: loops laid in their shape are carried, every one in name
    // order, and the composer is the first by name where `default` is not
    // laid.
    lay("zeta", b"abd", b"2\n");
    lay("beta", b"abc", b"8\n");
    let mut inventory = fresh();
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Ok(())
    );
    let carried: Vec<(String, u8)> = inventory
        .loops
        .iter()
        .map(|one| (one.name.clone(), one.max_decodes))
        .collect();
    assert_eq!(carried, vec![("beta".into(), 8), ("zeta".into(), 2)]);
    assert_eq!(
        inventory.wires.as_ref().map(|wires| wires.sha256.clone()),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into()),
        "the composer is the first by name, beta, carrying its digest"
    );
    assert_eq!(
        inventory.wires.as_ref().map(|wires| wires.file.clone()),
        Some(laid.join("beta.py").display().to_string())
    );
    // `default`, where laid, is the composer whatever its place by name.
    lay("default", b"abc def", b"8\n");
    let mut inventory = fresh();
    assert_eq!(
        judge_loop(&config, &AgentName("alpha".into()), &mut inventory),
        Ok(())
    );
    assert_eq!(inventory.loops.len(), 3);
    assert_eq!(
        inventory.wires.map(|wires| wires.file),
        Some(laid.join("default.py").display().to_string()),
        "default is the composer where it is laid"
    );
}

/// **`install-state` is the loop judgment's one exception** (Spec section
/// 4, step 2, the planning seat's answer of 2026-12-04): the same
/// declaration, its agent's folder standing with no `loop/`, refuses
/// `ConfigInvalid` naming `loop` as a load's inventory, and passes as
/// `install-state`'s, which becomes the `Seeding` binding with the prompt
/// and carries no loop. It drives the inventory's last judgment, the one
/// the two verbs differ in: the room's inventory before it needs the
/// member's account, which a test box does not carry. Skipped, naming why,
/// where the scratch's own ancestors cannot be vouched for. Perturbation:
/// judge the loop before the binding becomes `Seeding`, and the seed case
/// refuses naming `loop`.
#[test]
fn a_seeding_inventory_passes_with_no_loop_and_a_serving_one_refuses() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-loop-seed-{}", std::process::id())),
    );
    let base = scratch.0.join("etc");
    std::fs::create_dir_all(base.join("admin/alpha")).unwrap();
    std::fs::create_dir_all(base.join("alpha")).unwrap();
    for dir in [&scratch.0, &base, &base.join("admin"), &base.join("alpha")] {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    if judge_ancestors(&base, &[nix::unistd::geteuid().as_raw(), 0]).is_err() {
        eprintln!(
            "SKIP a_seeding_inventory_passes_with_no_loop_and_a_serving_one_refuses: the scratch's own \
             ancestors cannot be vouched for here"
        );
        return;
    }
    let group = nix::unistd::Group::from_gid(nix::unistd::getegid())
        .ok()
        .flatten()
        .expect("this uid's group resolves");
    // **The laid schema is the inventory's last judgment** (Spec section 4,
    // the inventory): template 1 laid in the territory and declared, so the
    // seed's inventory passes past it.
    let template = include_bytes!("../../weaver-types/tests/fixtures/schema-template-1.toml");
    let territory = scratch.0.join("territory");
    std::fs::create_dir_all(&territory).unwrap();
    std::fs::write(territory.join("schema.toml"), template).unwrap();
    std::fs::set_permissions(
        territory.join("schema.toml"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    let declaration = weaver_types::parse(&format!(
        "{}\n[state-schema]\nsha256 = \"{}\"\nversion = 1\norigin = \"sv-1\"\n",
        concat!(
            "session = \"s-1\"\n",
            "tool-set = []\n",
            "\n",
            "[spu-instruction.decoder]\n",
            "residual-readout-election = false\n",
            "tunable-values = {}\n",
            "\n",
            "[spu-instruction.decoder.model-binding]\n",
            "artifact = \"qwen3-4b-instruct\"\n",
            "devices = [0]\n",
            "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
            "file-type = \"bf16\"\n",
            "\n",
            "[gate-instruction.access-rule]\n",
            "allowed-uids = [0]\n",
            "allowed-gids = []\n",
            "denied-uids = [1701]\n",
        ),
        loop_folder::hex_digest(template),
    ))
    .expect("the declaration parses");
    let gate_instruction = declaration
        .gate_instruction
        .clone()
        .expect("a serving declaration");
    let mut config = unread_config();
    config.root = base.join("admin/alpha");
    config.access_gid = group.gid.as_raw();
    config.territory_fd = Some(save_points::open_directory(&territory).unwrap());
    let fresh = || inventory::Inventory {
        config: declaration.clone(),
        identity: group.name.clone(),
        declaration: String::new(),
        binding: weaver_types::EnterBinding::Serving {
            gate_instruction: gate_instruction.clone(),
            shell: None,
            shell_con: None,
            turn_tool_seconds: 180,
        },
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount {
            uid: 4242,
            gid: 4242,
        },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    let agent = AgentName("alpha".into());
    assert_eq!(
        judged_inventory(&config, &agent, fresh(), None).err(),
        Some(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("loop".into())),
        }),
        "the load's inventory refuses naming loop"
    );
    // **The loop's judgment comes before the schema's**: an agent holding
    // neither, as a new agent does, refuses naming `loop`, the answer
    // create-agent.sh's closing probe owes.
    let mut neither = fresh();
    neither.config.state_schema = None;
    assert_eq!(
        judged_inventory(&config, &agent, neither, None).err(),
        Some(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("loop".into())),
        }),
        "no loop and no schema refuses naming loop"
    );
    let seeded = judged_inventory(&config, &agent, fresh(), Some((Some("You are Ada."), None)))
        .expect("seed's inventory passes with no loop laid");
    assert_eq!(
        seeded.binding,
        weaver_types::EnterBinding::Seeding {
            prompt: Some("You are Ada.".into()),
            entries: None,
        }
    );
    assert_eq!(seeded.wires, None);
    let schema = seeded.schema.as_ref().expect("the laid schema is judged");
    assert_eq!(schema.table[0].name, "entries");
    assert_eq!(
        Some(seeded.election()),
        schema.election.clone(),
        "the election is the laid schema's"
    );
    // **A serving load hands every channel's conversation on the enter**
    // (Spec section 4, a channel's conversation): with a loop laid, the
    // serving inventory carries the territory's file, and a seeding one
    // carries none. Perturbation: read the file under no binding, and the
    // serving inventory carries none.
    let laid = base.join("alpha/loop");
    std::fs::create_dir(&laid).unwrap();
    std::fs::set_permissions(&laid, std::fs::Permissions::from_mode(0o750)).unwrap();
    for (file, bytes) in [("default.py", &b"abc"[..]), ("default.cap", &b"8\n"[..])] {
        std::fs::write(laid.join(file), bytes).unwrap();
        std::fs::set_permissions(laid.join(file), std::fs::Permissions::from_mode(0o640)).unwrap();
    }
    let kept = vec![weaver_types::conversation::ConversationLine {
        channel: 2,
        conversation: "c-2".into(),
        uid: 1000,
    }];
    conversations::write(config.territory_fd().unwrap(), config.file_owner(), &kept).unwrap();
    let serving = judged_inventory(&config, &agent, fresh(), None).expect("a serving inventory");
    assert_eq!(serving.conversations, kept, "the serving load carries them");
    let seeded = judged_inventory(&config, &agent, fresh(), Some((Some("You are Ada."), None)))
        .expect("seed's inventory");
    assert!(
        seeded.conversations.is_empty(),
        "a Seeding run carries none"
    );
}

/// **The laid schema is judged under a serving or `Seeding` binding and
/// never under a diagnostic one** (Spec section 4, the inventory): a
/// diagnostic inventory opens nothing, even with no territory open, and
/// resolves the default election; a serving or `Seeding` inventory whose
/// declaration names no schema, or names one not laid, refuses
/// `ConfigInvalid` naming `state-schema`; one laid and declared fills the
/// inventory's schema, and the election is the file's `[election]`, or the
/// default where the file has none. Perturbation: return early for every
/// binding, and the refusals pass; judge a diagnostic binding, and it
/// refuses `BoundaryUnverified` with no territory open.
#[test]
fn the_laid_schema_is_judged_under_serving_and_seeding_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-schema-judged-{}", std::process::id())),
    );
    std::fs::create_dir_all(&scratch.0).unwrap();
    let template = include_bytes!("../../weaver-types/tests/fixtures/schema-template-1.toml");
    let declaration = |schema: &str| {
        weaver_types::parse(&format!(
            concat!(
                "session = \"s-1\"\ntool-set = []\n\n",
                "[spu-instruction.decoder]\nresidual-readout-election = false\ntunable-values = {{}}\n\n",
                "[spu-instruction.decoder.model-binding]\nartifact = \"a\"\ndevices = [0]\n",
                "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
                "file-type = \"bf16\"\n\n",
                "[gate-instruction.access-rule]\nallowed-uids = [0]\nallowed-gids = []\ndenied-uids = []\n\n",
                "{}",
            ),
            schema
        ))
        .expect("the declaration parses")
    };
    let key = |bytes: &[u8]| {
        format!(
            "\n[state-schema]\nsha256 = \"{}\"\nversion = 1\norigin = \"sv-1\"\n",
            loop_folder::hex_digest(bytes)
        )
    };
    let inventory_of = |config: weaver_types::AgentConfig, binding| inventory::Inventory {
        config,
        identity: "weaver-alpha".into(),
        declaration: String::new(),
        binding,
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    let serving = || weaver_types::EnterBinding::Serving {
        gate_instruction: declaration("")
            .gate_instruction
            .expect("a serving declaration"),
        shell: None,
        shell_con: None,
        turn_tool_seconds: 180,
    };
    let seeding = || weaver_types::EnterBinding::Seeding {
        prompt: Some("You are Ada.".into()),
        entries: None,
    };
    let state_schema = Some(LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName("state-schema".into())),
    });

    // A diagnostic binding opens nothing: no territory is open here.
    let mut config = unread_config();
    let mut diagnostic = inventory_of(declaration(""), weaver_types::EnterBinding::Diagnostic);
    judge_laid_schema(&config, &mut diagnostic).expect("a diagnostic binding names no schema");
    assert_eq!(diagnostic.schema, None);
    assert_eq!(
        diagnostic.election(),
        weaver_types::StateElection::default()
    );

    config.access_gid = nix::unistd::getegid().as_raw();
    config.territory_fd = Some(save_points::open_directory(&scratch.0).unwrap());
    for binding in [serving(), seeding()] {
        let mut unnamed = inventory_of(declaration(""), binding.clone());
        assert_eq!(
            judge_laid_schema(&config, &mut unnamed).err(),
            state_schema,
            "no schema named"
        );
        let mut unlaid = inventory_of(declaration(&key(template)), binding.clone());
        assert_eq!(
            judge_laid_schema(&config, &mut unlaid).err(),
            state_schema,
            "named and not laid"
        );
    }
    let put = |bytes: &[u8]| {
        std::fs::write(scratch.0.join("schema.toml"), bytes).unwrap();
        std::fs::set_permissions(
            scratch.0.join("schema.toml"),
            std::fs::Permissions::from_mode(0o640),
        )
        .unwrap();
    };
    put(template);
    for binding in [serving(), seeding()] {
        let mut laid = inventory_of(declaration(&key(template)), binding);
        judge_laid_schema(&config, &mut laid).expect("laid and declared");
        let file = laid.schema.clone().expect("the schema is filled");
        assert_eq!(file.table[0].name, "entries");
        assert_eq!(Some(laid.election()), file.election, "the file's election");
        assert_ne!(laid.election(), weaver_types::StateElection::default());
    }
    // A schema with no `[election]` resolves the default.
    let bare = b"[[table]]\nname = \"notes\"\nkey = \"id\"\n\n[[table.column]]\nname = \"id\"\ntype = \"text\"\nrequired = true\n";
    weaver_types::parse_schema(bare).expect("the bare schema parses");
    put(bare);
    let mut laid = inventory_of(declaration(&key(bare)), seeding());
    judge_laid_schema(&config, &mut laid).expect("laid and declared");
    assert_eq!(laid.election(), weaver_types::StateElection::default());
    // **What the rules read stands beside the operator's election**
    // (`state-management-spec-16` TF-CARRY), whose `keys` are the file's own,
    // the default's none where the file has no `[election]`. Perturbation:
    // leave `carried` as the file's election holds it, and both are empty.
    let ruled = std::str::from_utf8(include_bytes!(
        "../../weaver-types/tests/fixtures/schema-one-rule.toml"
    ))
    .unwrap();
    let carried = vec![weaver_types::ElectedKindConfig {
        kind: "turn.started".into(),
        paths: vec!["loop".into(), "request".into()],
    }];
    let keys = vec![weaver_types::ElectedKindConfig {
        kind: "turn.started".into(),
        paths: vec!["request".into()],
    }];
    let elected = format!(
        "[election]\nall-kinds = false\nkeys = [{{ kind = \"turn.started\", paths = [\"request\"] }}]\n\n{ruled}"
    );
    for (source, all_kinds, keys) in [(ruled, true, Vec::new()), (&elected, false, keys)] {
        put(source.as_bytes());
        for binding in [serving(), seeding()] {
            let mut laid = inventory_of(declaration(&key(source.as_bytes())), binding);
            judge_laid_schema(&config, &mut laid).expect("laid and declared");
            assert_eq!(
                laid.election(),
                weaver_types::StateElection {
                    all_kinds,
                    keys: keys.clone(),
                    carried: carried.clone(),
                }
            );
        }
    }
}

/// `read-loop`'s line asking for the loop `default`.
const DEFAULT_READ: &[u8] = b"{\"name\":\"default\"}\n";

/// A scratch configuration whose agent's folder, `<base>/alpha`, sits beside
/// its config base, `<base>/admin`, and does not stand.
fn loop_config(tag: &str) -> (ServiceConfig, crate::scratch::Scratch) {
    let (mut config, base) = scratch_config(tag);
    config.root = base.join("admin").join("alpha");
    std::fs::create_dir_all(&config.root).unwrap();
    (config, base)
}

/// A frame of `abc` as the service writes it, for the loop `default`.
fn abc_frame() -> Vec<u8> {
    let mut frame = format!(
        "{{\"length\":3,\"sha256\":\"{}\",\"name\":\"default\"}}\n",
        crate::loop_folder::hex_digest(b"abc")
    )
    .into_bytes();
    frame.extend_from_slice(b"abc");
    frame
}

/// **`install-loop` takes the invocation lock** (Spec section 4): beside
/// another command holding it, the install refuses `InvocationInFlight`,
/// lays nothing and names nothing laid. Perturbation: lay without the lock,
/// and this answers otherwise.
#[test]
fn an_install_refuses_beside_another_command() {
    let (config, _base) = loop_config("install-lock");
    let holder = holding_as(&config, "load");
    let mut laid = None;
    let answered = install_loop(
        &config,
        &AgentName("alpha".into()),
        &abc_frame()[..],
        &mut laid,
    );
    end(holder);
    assert_eq!(answered, Err(LifecycleRefusal::InvocationInFlight));
    assert_eq!(laid, None);
}

/// **An install's input is judged before its lock** (Spec section 4, step
/// 1): a frame out of its form refuses `LoopRefused` naming `frame` even
/// beside a holder. Perturbation: take the lock first, and this answers
/// `InvocationInFlight`.
#[test]
fn an_installs_input_is_judged_before_its_lock() {
    let (config, _base) = loop_config("install-input");
    let holder = holding_as(&config, "load");
    let mut laid = None;
    let answered = install_loop(&config, &AgentName("alpha".into()), &b"abc"[..], &mut laid);
    end(holder);
    assert_eq!(
        answered,
        Err(LifecycleRefusal::LoopRefused {
            cause: weaver_types::LoopInput::Frame
        })
    );
}

/// **`read-loop` takes no lock** (Spec section 4): beside another command
/// holding the invocation lock it answers at once, here `NoLoop` for an
/// agent's folder that does not stand. Perturbation: take the lock, shared
/// or not, and this refuses or waits.
#[test]
fn a_read_answers_beside_another_command_at_once() {
    let (config, _base) = loop_config("read-lock");
    let holder = holding_as(&config, "load");
    let started = std::time::Instant::now();
    let answered = read_loop(&config, &AgentName("alpha".into()), DEFAULT_READ);
    end(holder);
    assert_eq!(answered, Ok(Said::from(LifecycleAnswer::NoLoop)));
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
}

/// **`read-loop` answers `NoLoop` where `loop/` does not stand**, before the
/// agent's group is resolved (Spec section 4): the agent's folder stands,
/// the test's own, with no `loop/`, and no group of the agent's name exists.
/// Perturbation: look only at the agent's folder, and this refuses
/// `BoundaryUnverified` at the group.
#[test]
fn a_read_answers_no_loop_where_the_loop_folder_does_not_stand() {
    let (config, base) = loop_config("read-no-loop");
    std::fs::create_dir_all(base.join("alpha")).unwrap();
    let answered = read_loop(&config, &AgentName("alpha".into()), DEFAULT_READ);
    assert_eq!(answered, Ok(Said::from(LifecycleAnswer::NoLoop)));
}

/// **`read-loop` reads its one line before anything else** (Spec section 4,
/// several loops, by name): a line that is not exactly `{"name":"<name>"}`
/// or `{"list":{}}`, the name under its grammar, or more than 128 bytes,
/// refuses `LoopRefused` naming `input`, even where the agent's folder would
/// refuse. Perturbation: judge the folder first, and the last row answers
/// `BoundaryUnverified`.
#[test]
fn a_reads_line_is_judged_before_anything_else() {
    use std::os::unix::fs::PermissionsExt as _;
    let (config, base) = loop_config("read-input");
    let refused = Err(LifecycleRefusal::LoopRefused {
        cause: weaver_types::LoopInput::Input,
    });
    let long = format!("{{\"name\":\"{}\"}}\n", "a".repeat(130));
    for line in [
        &b""[..],
        b"\n",
        b"{\"name\":\"Default\"}\n",
        b"{\"list\":{}}\n{\"list\":{}}\n",
        b"{\"name\":\"default\",\"max_decodes\":8}\n",
        long.as_bytes(),
    ] {
        assert_eq!(
            read_loop(&config, &AgentName("alpha".into()), line),
            refused,
            "{:?}",
            String::from_utf8_lossy(line)
        );
    }
    let folder = base.join("alpha");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(
        read_loop(&config, &AgentName("alpha".into()), &b"{\"list\":[]}\n"[..]),
        refused
    );
}

/// **A list where no loop is laid is an empty list** (Spec section 4,
/// several loops, by name): the agent's folder absent, and standing with no
/// `loop/`, each answer `LoopsListed` with no loop, where a read by name
/// answers `NoLoop`. Perturbation: answer the list `NoLoop`, and this fails.
#[test]
fn a_list_where_no_loop_is_laid_is_empty() {
    let (config, base) = loop_config("list-none");
    let list = &b"{\"list\":{}}\n"[..];
    let empty = Ok(Said::from(LifecycleAnswer::LoopsListed {
        loops: Vec::new(),
    }));
    assert_eq!(read_loop(&config, &AgentName("alpha".into()), list), empty);
    std::fs::create_dir_all(base.join("alpha")).unwrap();
    assert_eq!(read_loop(&config, &AgentName("alpha".into()), list), empty);
}

/// **`remove-loop` takes the invocation lock** (Spec section 4,
/// `remove-loop`): beside another command holding it, the removal refuses
/// `InvocationInFlight` and names nothing removed. Perturbation: remove
/// without the lock, and this answers `NoLoop`.
#[test]
fn a_removal_refuses_beside_another_command() {
    let (config, _base) = loop_config("remove-lock");
    let holder = holding_as(&config, "load");
    let mut laid = None;
    let answered = remove_loop(&config, &AgentName("alpha".into()), DEFAULT_READ, &mut laid);
    end(holder);
    assert_eq!(answered, Err(LifecycleRefusal::InvocationInFlight));
    assert_eq!(laid, None);
}

/// **A removal's line is judged before its lock** (Spec section 4,
/// `remove-loop`): a line that is not exactly `{"name":"<name>"}`, the list's
/// line, the reserved name `wires` and a line past 128 bytes each refuse
/// `LoopRefused` naming `input` even beside a holder. Perturbation: take the
/// lock first, and each answers `InvocationInFlight`; admit the list's line,
/// and its row answers otherwise.
#[test]
fn a_removals_line_is_judged_before_its_lock() {
    let (config, _base) = loop_config("remove-input");
    let holder = holding_as(&config, "load");
    let long = format!("{{\"name\":\"{}\"}}\n", "a".repeat(130));
    for line in [
        &b""[..],
        b"{\"list\":{}}\n",
        b"{\"name\":\"wires\"}\n",
        b"{\"name\":\"Default\"}\n",
        b"{\"name\":\"default\",\"max_decodes\":8}\n",
        long.as_bytes(),
    ] {
        let mut laid = None;
        assert_eq!(
            remove_loop(&config, &AgentName("alpha".into()), line, &mut laid),
            Err(LifecycleRefusal::LoopRefused {
                cause: weaver_types::LoopInput::Input,
            }),
            "{:?}",
            String::from_utf8_lossy(line)
        );
        assert_eq!(laid, None);
    }
    end(holder);
}

/// **A removal where `loop/` does not stand answers `NoLoop`** (Spec section
/// 4, `remove-loop`), before the agent's group is resolved, as a read does:
/// the agent's folder absent, then standing with no `loop/`, and no group of
/// the agent's name exists. Perturbation: resolve the group first, and this
/// refuses `BoundaryUnverified`.
#[test]
fn a_removal_answers_no_loop_where_the_loop_folder_does_not_stand() {
    let (config, base) = loop_config("remove-no-loop");
    let mut laid = None;
    let agent = AgentName("alpha".into());
    assert_eq!(
        remove_loop(&config, &agent, DEFAULT_READ, &mut laid),
        Ok(LifecycleAnswer::NoLoop)
    );
    std::fs::create_dir_all(base.join("alpha")).unwrap();
    assert_eq!(
        remove_loop(&config, &agent, DEFAULT_READ, &mut laid),
        Ok(LifecycleAnswer::NoLoop)
    );
    assert_eq!(laid, None);
}

/// **A removal names what it removed for its `admin.log` line** (Spec
/// section 4, `remove-loop`, step 5, and section 8): past the agent's group,
/// `laid` names the removed wire file's sha256 and byte count, and a name not
/// laid leaves it empty; the line read notes the loop's name, with no cap,
/// for the final line. The log's rendering of both is
/// `a_removals_line_names_the_loop_and_the_removed_digest`; the dispatch's
/// handoff of `laid` to the final line, shared with `install-loop`, is read.
/// Perturbations: drop `*laid = Some(removed)`, or `note_named`, and a line
/// below fails.
#[test]
fn a_removal_names_what_it_removed_for_its_log_line() {
    use std::os::unix::fs::PermissionsExt as _;
    let (config, base) = loop_config("remove-named");
    let folder = base.join("alpha");
    let loop_path = folder.join("loop");
    std::fs::create_dir_all(&loop_path).unwrap();
    for (dir, mode) in [(&*base, 0o755), (&folder, 0o755), (&loop_path, 0o750)] {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    for (file, bytes) in [("default.py", &b"abc"[..]), ("default.cap", b"8\n")] {
        std::fs::write(loop_path.join(file), bytes).unwrap();
        std::fs::set_permissions(loop_path.join(file), std::fs::Permissions::from_mode(0o640))
            .unwrap();
    }
    let group = nix::unistd::getegid().as_raw();
    let mut laid = None;
    assert_eq!(
        remove_named(&folder, group, "default".into(), &mut laid),
        Ok(LifecycleAnswer::LoopRemoved {
            name: "default".into()
        })
    );
    assert_eq!(
        laid,
        Some((crate::loop_folder::hex_digest(b"abc"), 3)),
        "the removed file's digest and byte count"
    );
    let mut laid = None;
    assert_eq!(
        remove_named(&folder, group, "default".into(), &mut laid),
        Ok(LifecycleAnswer::NoLoop)
    );
    assert_eq!(laid, None);
    // The name is noted once the line reads, whatever follows: here the
    // agent's group does not resolve past the lock.
    let _ = crate::loop_folder::take_named();
    let _ = remove_loop(
        &config,
        &AgentName("alpha".into()),
        &b"{\"name\":\"triage\"}\n"[..],
        &mut laid,
    );
    assert_eq!(
        crate::loop_folder::take_named(),
        Some(("triage".to_string(), None))
    );
}

/// **The binary's input takes one byte past the frame from the descriptor,
/// and no more** (Spec section 4, step 1): a frame followed by more bytes, on
/// a pipe read through `input_of`, the binary's own construction, is
/// refused `frame`, and every byte but the one past the count is still in the
/// pipe. Perturbation: read the descriptor through a buffer, as
/// `std::io::stdin()` does, and the pipe is drained.
#[test]
fn the_binarys_input_takes_one_byte_past_the_frame_and_no_more() {
    use std::io::Read as _;
    use std::os::fd::AsFd as _;
    let (read_end, write_end) = nix::unistd::pipe().expect("a pipe");
    let mut sent = abc_frame();
    sent.extend_from_slice(&[b'#'; 1000]);
    nix::unistd::write(&write_end, &sent).expect("the frame");
    drop(write_end);
    assert_eq!(
        crate::loop_folder::read_loop_frame(input_of(
            read_end.as_fd(),
            &surface::Request::InstallLoop(AgentName("alpha".into()))
        ))
        .map(|_| ()),
        Err(weaver_types::LoopInput::Frame)
    );
    let mut left = Vec::new();
    std::fs::File::from(read_end)
        .read_to_end(&mut left)
        .expect("the rest");
    assert_eq!(left.len(), 999, "one byte past the count was taken");
}

/// **`read-loop` judges the agent's folder before it answers `NoLoop`**
/// (Spec section 4), as the load does: an agent's folder writable by others,
/// with no `loop/`, refuses, so a read tells why a load would refuse.
/// Perturbation: look for `loop/` before the folder's judge, and this answers
/// `NoLoop`.
#[test]
fn a_read_judges_the_agents_folder_before_it_answers_no_loop() {
    use std::os::unix::fs::PermissionsExt as _;
    let (config, base) = loop_config("read-judged-first");
    let folder = base.join("alpha");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(
        read_loop(&config, &AgentName("alpha".into()), DEFAULT_READ),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
}

/// **A failed write of the answer and its bytes is an error** (Spec section
/// 4, `read-loop`), which the binary exits non-zero on: the bytes are the
/// answer, and a cut answer is never a whole one. Perturbation: discard the
/// bytes' write error, and this answers `Ok`.
#[test]
fn a_failed_write_of_the_answer_is_an_error() {
    struct Cut(usize);
    impl std::io::Write for Cut {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.0 == 0 {
                return Err(std::io::ErrorKind::BrokenPipe.into());
            }
            let n = bytes.len().min(self.0);
            self.0 -= n;
            Ok(n)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let answer = LifecycleAnswer::NoLoop;
    let line = surface::render_answer(&answer).len() + 1;
    assert!(write_said(&mut Cut(line), &answer, b"abc").is_err());
    assert!(write_said(&mut Cut(line + 3), &answer, b"abc").is_ok());
}

// ---- gate-con's enrollment (Spec section 4) ----

/// **`gate-request` takes the invocation lock before it reads anything**
/// (Spec section 4): beside another command holding it, it refuses
/// `InvocationInFlight` though the root holds no key. Perturbation: read
/// the keys first, and this refuses `ConfigInvalid`.
#[test]
fn a_gate_request_refuses_beside_another_command() {
    let (config, _base) = scratch_config("gate-request-lock");
    let holder = holding_as(&config, "load");
    let answered = gate_request_with(&config, || unreachable!("no account is resolved"));
    end(holder);
    assert_eq!(answered, Err(LifecycleRefusal::InvocationInFlight));
}

/// **A root holding no gate-con key refuses either line `ConfigInvalid`
/// naming `gate-con-binary`** (Spec section 4). Perturbation: default the
/// keys, and this reaches the account.
#[test]
fn a_gate_line_without_its_keys_names_the_binary_key() {
    let (config, _base) = scratch_config("gate-request-keys");
    assert_eq!(
        gate_request_with(&config, || unreachable!("no account is resolved")),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("gate-con-binary".into()))
        })
    );
}

/// **`gate-adopt` judges its answer before its lock, then takes the lock**
/// (Spec section 4): beside a holder, an input out of its form refuses
/// `GateRefused` naming `frame`, and a whole one `InvocationInFlight`.
/// Perturbation: take the lock first, and the first answers
/// `InvocationInFlight`.
#[test]
fn a_gate_adopts_answer_is_judged_before_its_lock() {
    let (config, _base) = scratch_config("gate-adopt-lock");
    let holder = holding_as(&config, "load");
    let (mut laid, mut after) = (None, Vec::new());
    let early = gate_adopt_with(
        &config,
        &b"{}"[..],
        || unreachable!("no account is resolved"),
        gate_con::AfterCommit::REAL,
        &mut laid,
        &mut after,
    );
    let whole = gate_adopt_with(
        &config,
        &gate_con::tests::frame(gate_con::tests::ANSWER.as_bytes())[..],
        || unreachable!("no account is resolved"),
        gate_con::AfterCommit::REAL,
        &mut laid,
        &mut after,
    );
    end(holder);
    assert_eq!(
        early,
        Err(LifecycleRefusal::GateRefused {
            cause: weaver_types::GateCause::Frame,
            exit: None,
            reason: None,
        })
    );
    assert_eq!(whole, Err(LifecycleRefusal::InvocationInFlight));
    assert_eq!(laid, None);
}

/// **An adopt through the root's keys lays the agent's own gate socket, and
/// hands the outcome's `admin.log` line what it laid and what failed after
/// its commit** (Spec sections 4 and 8). Perturbation: drop either
/// hand-back, or append another socket, and an assertion fails.
#[test]
fn a_gate_adopt_names_the_agents_socket_and_what_it_laid() {
    let (config, _base) = scratch_config("gate-adopt-laid");
    let box_ = gate_con::tests::ready("adopt-through-root");
    box_.write_keys(&config.root);
    box_.requested();
    let (mut laid, mut after) = (None, Vec::new());
    let failing = gate_con::AfterCommit {
        sync_folder: |_| Err(std::io::Error::from_raw_os_error(nix::libc::EIO)),
        remove_request: gate_con::AfterCommit::REAL.remove_request,
    };
    let answered = gate_adopt_with(
        &config,
        &gate_con::tests::frame(gate_con::tests::ANSWER.as_bytes())[..],
        || Ok(box_.who.clone()),
        failing,
        &mut laid,
        &mut after,
    );
    let config_bytes = std::fs::read(&box_.keys.config).unwrap();
    assert!(
        String::from_utf8_lossy(&config_bytes).ends_with(&format!(
            "gate_socket = \"{}\"\n",
            config.gate_socket().display()
        )),
        "{}",
        String::from_utf8_lossy(&config_bytes)
    );
    let sha256 = crate::loop_folder::hex_digest(&config_bytes);
    assert!(
        matches!(&answered, Ok(LifecycleAnswer::GateAdopted { sha256: s, .. }) if *s == sha256),
        "{answered:?}"
    );
    assert_eq!(laid, Some((sha256, config_bytes.len() as u64)));
    assert_eq!(after.len(), 1, "{after:?}");
}

/// A config whose territory is `territory`, admin.log's group the suite's own.
pub(crate) fn log_config(tag: &str) -> (ServiceConfig, crate::scratch::Scratch) {
    let (mut config, base) = scratch_config(tag);
    config.territory = base.join("territory");
    std::fs::create_dir_all(&config.territory).unwrap();
    config.access_gid = nix::unistd::getegid().as_raw();
    (config, base)
}

const AFTER: [&str; 2] = [
    "the config's folder did not sync (EIO)",
    "the kept request did not remove (EIO)",
];

fn record_after(config: &ServiceConfig) -> String {
    let mut lost = Vec::new();
    record_laid_into(
        config,
        "gate-adopt",
        "{\"ok\":true}",
        None,
        None,
        None,
        AFTER.iter().map(|s| s.to_string()).collect(),
        None,
        None,
        &mut lost,
    );
    String::from_utf8(lost).unwrap()
}

/// **What failed after a commit outlives a lost log line** (Spec section
/// 4, the adopt's step 5): where admin.log takes the line, nothing goes to standard error;
/// where the territory is unjudged or admin.log does not open, each `after`
/// line goes to standard error. Perturbation: drop the `after` lines from
/// the lost line's words, and the open failure and the unjudged territory
/// name none.
#[test]
fn the_after_lines_outlive_a_log_that_does_not_open() {
    let (config, _base) = log_config("after-logged");
    assert_eq!(record_after(&config), "", "the line went to admin.log");
    let logged = std::fs::read_to_string(config.admin_log()).unwrap();
    assert!(AFTER.iter().all(|line| logged.contains(line)), "{logged}");

    let (mut config, _base) = log_config("after-no-open");
    std::fs::create_dir(config.admin_log()).unwrap();
    let lost = record_after(&config);
    assert!(lost.contains("admin.log did not open"), "{lost}");
    assert!(AFTER.iter().all(|line| lost.contains(line)), "{lost}");

    config.territory_unjudged = true;
    let lost = record_after(&config);
    assert!(lost.contains("admin.log not written"), "{lost}");
    assert!(AFTER.iter().all(|line| lost.contains(line)), "{lost}");
}

/// **And outlive a log that opens and does not take the line**: under a
/// file size limit of zero, with the limit's signal ignored, the write
/// fails `EFBIG`, and each `after` line goes to standard error. Run in a
/// child of its own, since the limit is process-wide. Perturbation: discard
/// the record's error, and nothing goes to standard error.
#[test]
fn the_after_lines_outlive_a_log_that_does_not_take_the_line() {
    if crate::test_isolation::isolated!(the_after_lines_outlive_a_log_that_does_not_take_the_line) {
        return;
    }
    let (config, _base) = log_config("after-no-record");
    let limit = nix::libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: this child's own signal disposition and file size limit.
    unsafe {
        nix::libc::signal(nix::libc::SIGXFSZ, nix::libc::SIG_IGN);
        assert_eq!(nix::libc::setrlimit(nix::libc::RLIMIT_FSIZE, &limit), 0);
    }
    let lost = record_after(&config);
    assert!(
        lost.contains("admin.log did not take the gate-adopt line"),
        "{lost}"
    );
    assert!(AFTER.iter().all(|line| lost.contains(line)), "{lost}");
}

/// **`read-prompt` and `list-save-points` take no lock and make nothing**
/// (Spec section 4, as `read-loop`): dispatched against a coordination root
/// this suite's uid owns, which `prepare_run_directory` refuses as not
/// root's, each answers from the judged territory, no manifest standing,
/// and no run directory is made. Each is recorded in admin.log as every verb
/// is, the listing by its count alone.
///
/// Perturbation: drop either verb from the no-lock arm in `dispatch_said`,
/// and it refuses `BoundaryUnverified` at the coordination root.
#[test]
fn the_two_reads_take_no_lock_and_make_nothing() {
    let (mut config, _base) = log_config("two-reads");
    std::fs::remove_dir_all(config.run_directory()).unwrap();
    std::fs::create_dir_all(config.territory.join("save-points")).unwrap();
    config.territory_fd = Some(save_points::open_directory(&config.territory).unwrap());
    config.save_points =
        Some(save_points::open_directory(&config.territory.join("save-points")).unwrap());
    let agent = AgentName("alpha".into());
    assert_eq!(
        dispatch_said(
            &config,
            surface::Request::ReadPrompt(agent.clone()),
            std::io::empty(),
            &acts::ActStart::draw(),
        ),
        Ok(Said::from(LifecycleAnswer::NoPrompt))
    );
    assert_eq!(
        dispatch(&config, surface::Request::ListSavePoints(agent)),
        Ok(LifecycleAnswer::SavePoints {
            keep: Some(10),
            lines: Vec::new(),
            cut: None
        })
    );
    assert!(!config.run_directory().exists(), "no run directory is made");
    let log = std::fs::read_to_string(config.admin_log()).unwrap();
    assert!(log.contains("read-prompt"), "{log}");
    assert!(log.contains("list-save-points"), "{log}");
    // Perturbation: record the listing as rendered, and its `lines` member
    // lands in the log.
    assert!(log.contains("listed"), "the listing is counted: {log}");
    assert!(
        !log.contains("lines"),
        "and its lines are not copied: {log}"
    );
}

/// **admin.log counts a listing's lines and copies none** (Spec section 4,
/// `list-save-points` writes nothing), so a caller listing often grows the
/// log by one short line a call. Every other answer is recorded as rendered.
///
/// Perturbation: record `SavePoints` as rendered, and the line names appear.
#[test]
fn admin_log_counts_a_listing_and_copies_no_line() {
    let line = weaver_types::SavePointLine {
        marks: Vec::new(),
        name: "20261204T010203Z-ab.save-point".into(),
        sha256: "a".repeat(64),
        ordinal: 7,
        taken: "2026-12-04T01:02:03Z".into(),
        how: weaver_types::SavePointHow::Published,
        prompt: None,
        loadable: weaver_types::Loadable::Yes,
    };
    let listed = LifecycleAnswer::SavePoints {
        keep: None,
        lines: vec![line.clone(), line],
        cut: Some(3),
    };
    assert_eq!(
        logged_answer(&listed),
        r#"{"kind":"save_points","listed":2,"cut":3}"#
    );
    assert_eq!(
        logged_answer(&LifecycleAnswer::NoPrompt),
        surface::render_answer(&LifecycleAnswer::NoPrompt)
    );
}

/// A serving inventory whose binding carries `shell` and `shell_con`.
pub(crate) fn serving_with(
    shell: Option<weaver_types::ShellGrant>,
    shell_con: Option<weaver_types::ShellConGrant>,
) -> inventory::Inventory {
    let mut inventory = seeding_over("fixture-session", "a prompt");
    inventory.binding = weaver_types::EnterBinding::Serving {
        gate_instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: [1000].into(),
                allowed_gids: [].into(),
                denied_uids: [].into(),
            },
        },
        shell,
        shell_con,
        turn_tool_seconds: 55,
    };
    inventory
}

/// A shell's grant and a shell-con's naming both its tools, each number away
/// from its default.
fn both_grants() -> (weaver_types::ShellGrant, weaver_types::ShellConGrant) {
    let shell = weaver_types::ShellGrant {
        binary: "/nonexistent/busybox".into(),
        commands: "/nonexistent/commands".into(),
        answer_bytes: 2_048,
    };
    let shell_con = weaver_types::ShellConGrant {
        tools: vec![
            weaver_types::ToolName("write_file".into()),
            weaver_types::ToolName("run_python".into()),
        ],
        socket: "/nonexistent/shell-con.sock".into(),
        uid: 1234,
        python: Some(weaver_types::PythonGrant {
            interpreter: "/nonexistent/python3".into(),
            tree_sha256: "ab".repeat(32),
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: 77,
        answer_bytes: 2_048,
    };
    (shell, shell_con)
}

/// A driver's folder of the test's own with one card, named by the
/// configuration as a root's `driver-folder` names one, so a whole start asks
/// nothing of the machine's.
pub(crate) fn stand_in_driver(config: &mut ServiceConfig, base: &std::path::Path) {
    let driver = base.join("nvidia");
    std::fs::create_dir_all(driver.join("gpus/0")).unwrap();
    std::fs::write(driver.join("version"), "stand-in\n").unwrap();
    config.driver_folder = driver;
}

/// **`validate` answers the text of the tools its inventory grants**
/// (`weaver-admin-Spec` section 3, the operator's ruling of 2026-12-25): the
/// floor's text of the very grants a load's enter would carry, with this
/// agent's own numbers, and no member for an agent that elects no tool or is
/// diagnostic.
///
/// Perturbations: answer the text of default grants, or of the default turn's
/// time, and the numbers are not this agent's; answer an empty text for no tool, and the last rows carry
/// the member.
#[test]
fn validate_answers_the_text_of_the_tools_it_grants() {
    let (config, _base) = log_config("validate-tool-text");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let agent = AgentName("alpha".into());
    let answered = |inventory: inventory::Inventory| {
        TEST_INVENTORIES.with(|queued| *queued.borrow_mut() = vec![inventory]);
        validate(&config, &agent).expect("the inventory stands")
    };
    let (shell, shell_con) = both_grants();
    let LifecycleAnswer::Validated {
        tool_text: Some(text),
    } = answered(serving_with(Some(shell.clone()), Some(shell_con.clone())))
    else {
        panic!("an agent with tools is answered their text");
    };
    assert_eq!(
        Some(&text),
        weaver_types::GrantedTools::granted_by(Some(&shell), Some(&shell_con), 55)
            .text()
            .as_ref()
    );
    assert_eq!(text.lines().count(), 3);
    for number in ["2048 bytes", "60000 bytes"] {
        assert!(text.contains(number), "{number}: {text}");
    }
    // The call's clock and the turn's total beside it, this agent's own: the
    // program's 77 s is stated as the turn's 55, which no call outlasts.
    for (line, own) in text.lines().zip([30, 55, 30]) {
        let clocks =
            format!("killed after {own} seconds, or sooner where the 55 seconds that one turn's");
        assert!(line.contains(&clocks), "{clocks}: {line}");
    }
    let alone = answered(serving_with(Some(shell), None));
    assert!(surface::render_answer(&alone).contains(r#"\"name\":\"sh\""#));

    let mut diagnostic = serving_with(None, None);
    diagnostic.binding = weaver_types::EnterBinding::Diagnostic;
    for none in [serving_with(None, None), diagnostic] {
        assert_eq!(
            surface::render_answer(&answered(none)),
            r#"{"kind":"validated"}"#
        );
    }
}

/// **admin.log names a validate's tool text and holds none of it** (Spec
/// section 8): its sha256 and its byte count, the line's `kind` as before,
/// and the unit answer where there is no text.
///
/// Perturbation: record `Validated` as rendered, and the text appears.
#[test]
fn admin_log_names_a_tool_text_and_copies_none() {
    let (shell, shell_con) = both_grants();
    let text = weaver_types::GrantedTools::granted_by(Some(&shell), Some(&shell_con), 55)
        .text()
        .expect("three tools");
    let logged = logged_answer(&LifecycleAnswer::Validated {
        tool_text: Some(text.clone()),
    });
    assert_eq!(
        logged,
        format!(
            r#"{{"kind":"validated","tool_text_sha256":"{}","tool_text_bytes":{}}}"#,
            acts::digest(text.as_bytes()),
            text.len()
        )
    );
    assert_eq!(
        logged_answer(&LifecycleAnswer::Validated { tool_text: None }),
        r#"{"kind":"validated"}"#
    );
}

/// A `Seeding` inventory over a declaration naming `session`, carrying the
/// prompt `prompt` (#743). The enter carries the declaration's digest, 64
/// characters whatever the file's size, so what a declaration can widen it by
/// is the members its parse hands on: the session's name above all, which the
/// grammar does not bound.
pub(crate) fn seeding_over(session: &str, prompt: &str) -> inventory::Inventory {
    let source = format!(
        concat!(
            "session = \"{}\"\n",
            "tool-set = []\n",
            "binding-kind = \"diagnostic\"\n",
            "\n",
            "[spu-instruction.decoder]\n",
            "residual-readout-election = false\n",
            "tunable-values = {{}}\n",
            "\n",
            "[spu-instruction.decoder.model-binding]\n",
            "artifact = \"/models/decoder.gguf\"\n",
            "devices = [0]\n",
            "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
            "file-type = \"bf16\"\n",
        ),
        session
    );
    let parsed = weaver_types::parse(&source).expect("the declaration parses");
    let mut inventory = inventory::Inventory {
        config: parsed,
        identity: "weaver-alpha".into(),
        declaration: inventory::declaration_digest(&source),
        binding: weaver_types::EnterBinding::Diagnostic,
        lineage: None,
        land_changes: false,
        member_account: inventory::MemberAccount { uid: 1, gid: 1 },
        shell: None,
        shell_con: None,
        loops: Vec::new(),
        wires: None,
        schema_bytes: None,
        schema: None,
        conversations: Vec::new(),
    };
    prompt_seed::seeding_inventory(&mut inventory, Some(prompt), None);
    inventory
}

/// A config whose paths are an installed stack's, with a library path, so
/// the enter is rendered at a deployment's width.
fn installed_config() -> ServiceConfig {
    let mut config = unread_config();
    config.worker = PathBuf::from("/opt/weaver/bin/weaver-coordinator-worker");
    config.spu = PathBuf::from("/opt/weaver/bin/weaver-spu");
    config.gate = PathBuf::from("/opt/weaver/bin/weaver-gate");
    config.library_path = Some(PathBuf::from("/opt/weaver/lib"));
    config
}

/// **A prompt at the escaped bound fits one enter** (#743,
/// `weaver-admin-Spec` section 4, step 2): 16384 quotes, the worst escape a
/// prompt admits, are 32768 bytes escaped, and the widest enter carrying them
/// renders within 64 KiB, the prompt adding exactly its escaped length. The
/// measured size is printed for the act's body, and the widest is never
/// narrower than an enter the start step sends. Perturbations: render the
/// stack's digests empty, and the widest is narrower than a sent enter; count
/// the prompt raw, and the difference is 16384.
#[test]
fn a_prompt_at_the_escaped_bound_fits_one_enter() {
    let config = installed_config();
    let agent = AgentName("alpha".into());
    let session = "fixture-session";
    let prompt = "\"".repeat(weaver_types::PROMPT_ESCAPED_BOUND / 2);
    assert_eq!(
        weaver_types::prompt_escaped_length(&prompt),
        weaver_types::PROMPT_ESCAPED_BOUND
    );
    let (size, fits) = seeding_enter_fits(&config, &agent, &seeding_over(session, &prompt))
        .expect("the enter renders");
    let (empty, _) =
        seeding_enter_fits(&config, &agent, &seeding_over(session, "")).expect("the enter renders");
    eprintln!(
        "the widest Seeding enter at the bound: {size} bytes of {}",
        weaver_types::MAX_ENVELOPE_BYTES
    );
    assert!(fits, "{size} bytes");
    assert_eq!(size - empty, weaver_types::PROMPT_ESCAPED_BOUND);
    // **The widest is never narrower than an enter the start step sends**:
    // the same inventory, a run minted now, the first ordinal, no reset, and
    // the four binaries a run with a member hands, each with a real digest's
    // 64 characters.
    let run = channel::mint_run_reference(&agent.0).expect("a run reference");
    let stack = [
        "weaver-coordinator-worker",
        "weaver-state",
        "weaver-spu",
        "weaver-gate",
    ]
    .iter()
    .map(|name| (name.to_string(), "f".repeat(64)))
    .collect();
    let sent = enter_envelope(
        &config,
        &seeding_over(session, &prompt),
        1,
        &run,
        None,
        stack,
        None,
    )
    .expect("the enter builds");
    let sent = serde_json::to_vec(&sent).expect("renders").len();
    assert!(size >= sent, "the widest {size} against a sent {sent}");
}

/// The first `conversations` member anywhere in `value`.
fn find_conversations(value: &serde_json::Value) -> Option<serde_json::Value> {
    match value {
        serde_json::Value::Object(members) => members
            .get("conversations")
            .cloned()
            .or_else(|| members.values().find_map(find_conversations)),
        serde_json::Value::Array(items) => items.iter().find_map(find_conversations),
        _ => None,
    }
}

/// **The enter carries every channel's conversation the inventory read**
/// (`weaver-admin-Spec` section 4, a channel's conversation): the lines in
/// their order as the enter's `conversations`, and none as an empty array.
/// Perturbation: render no line, and the two lines go missing.
#[test]
fn the_enter_carries_the_conversations_the_inventory_read() {
    let config = installed_config();
    let agent = AgentName("alpha".into());
    let run = channel::mint_run_reference(&agent.0).expect("a run reference");
    let rendered = |conversations: Vec<weaver_types::conversation::ConversationLine>| {
        let mut inventory = seeding_over("fixture-session", "You are Ada.");
        inventory.conversations = conversations;
        let sent = enter_envelope(&config, &inventory, 1, &run, None, Default::default(), None)
            .expect("the enter builds");
        let sent = serde_json::to_value(&sent).expect("renders");
        let found = find_conversations(&sent);
        found.expect("the enter carries conversations")
    };
    let lines = vec![
        weaver_types::conversation::ConversationLine {
            channel: 0,
            conversation: "planning".into(),
            uid: 1000,
        },
        weaver_types::conversation::ConversationLine {
            channel: 3,
            conversation: "review".into(),
            uid: 1001,
        },
    ];
    assert_eq!(
        rendered(lines),
        serde_json::json!([
            {"channel": 0, "conversation": "planning", "uid": 1000},
            {"channel": 3, "conversation": "review", "uid": 1001},
        ])
    );
    assert_eq!(rendered(Vec::new()), serde_json::json!([]));
}

/// **The enter carries every laid loop the inventory judged**
/// (`weaver-admin-Spec` section 4, several loops, by name): each by name,
/// file, digest and cap, in the inventory's order, and no member where none
/// is laid. Perturbation: carry no loop, and the two go missing.
#[test]
fn the_enter_carries_the_loops_the_inventory_judged() {
    fn find_loops(value: &serde_json::Value) -> Option<serde_json::Value> {
        match value {
            serde_json::Value::Object(members) => members
                .get("loops")
                .cloned()
                .or_else(|| members.values().find_map(find_loops)),
            serde_json::Value::Array(items) => items.iter().find_map(find_loops),
            _ => None,
        }
    }
    let config = installed_config();
    let agent = AgentName("alpha".into());
    let run = channel::mint_run_reference(&agent.0).expect("a run reference");
    let rendered = |loops: Vec<weaver_types::laid_loop::LaidLoop>| {
        let mut inventory = seeding_over("fixture-session", "You are Ada.");
        inventory.loops = loops;
        let sent = enter_envelope(&config, &inventory, 1, &run, None, Default::default(), None)
            .expect("the enter builds");
        find_loops(&serde_json::to_value(&sent).expect("renders"))
    };
    let laid = |name: &str, cap: u8| weaver_types::laid_loop::LaidLoop {
        name: name.into(),
        file: format!("/etc/weaver/alpha/loop/{name}.py"),
        sha256: "ab".repeat(32),
        max_decodes: cap,
    };
    assert_eq!(
        rendered(vec![laid("default", 8), laid("triage", 3)]),
        Some(serde_json::json!([
            {"name": "default", "file": "/etc/weaver/alpha/loop/default.py",
             "sha256": "ab".repeat(32), "max_decodes": 8},
            {"name": "triage", "file": "/etc/weaver/alpha/loop/triage.py",
             "sha256": "ab".repeat(32), "max_decodes": 3},
        ]))
    );
    assert_eq!(rendered(Vec::new()), None, "none laid writes no member");
}

/// **Under the state form the enter is judged with its `entries` member at
/// its widest** (`weaver-admin-Spec` section 4, step 2): a 64-hex digest and
/// a count of 32, whatever the seed's own count, so a seed of no entries and
/// one of 32 are judged at one size, wider than the prompt form's by exactly
/// the member. Perturbation: render the seed's own count, and the two sizes
/// differ.
#[test]
fn a_state_forms_enter_is_judged_at_its_widest_entries() {
    let config = installed_config();
    let agent = AgentName("alpha".into());
    let session = "fixture-session";
    let with = |count: u64| {
        let mut inventory = seeding_over(session, "You are Ada.");
        prompt_seed::seeding_inventory(
            &mut inventory,
            Some("You are Ada."),
            Some(&weaver_types::SeedEntries {
                sha256: "a".repeat(64),
                count,
            }),
        );
        seeding_enter_fits(&config, &agent, &inventory)
            .expect("the enter renders")
            .0
    };
    let (prompt_form, _) =
        seeding_enter_fits(&config, &agent, &seeding_over(session, "You are Ada."))
            .expect("the enter renders");
    assert_eq!(with(0), with(32));
    let member = format!(r#","entries":{{"sha256":"{}","count":32}}"#, "0".repeat(64));
    assert_eq!(with(0) - prompt_form, member.len());
}

/// **A declaration whose session carries the enter past one envelope
/// refuses `frame` before any lock, with nothing laid** (#743, Spec section
/// 4, step 2): the grammar does not bound the session's name, which the
/// enter carries, so `judge_seeding`, which `install-state` calls before
/// the invocation lock and again on the inventory taken under the run lock,
/// answers `PromptRefused` naming `frame` for a prompt within its bound
/// under a session of 64 KiB, writes nothing, and passes the same prompt
/// under a short session. Perturbation: drop the render check, and the long
/// row passes.
#[test]
fn a_declaration_whose_session_carries_the_enter_past_one_envelope_refuses_frame() {
    let (mut config, _base) = log_config("seed-enter-past");
    config.worker = installed_config().worker;
    let agent = AgentName("alpha".into());
    let prompt = "You are Ada.";
    let long = "s".repeat(weaver_types::MAX_ENVELOPE_BYTES);
    let before = std::fs::read_dir(config.run_directory())
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(
        prompt_seed::judge_seeding(
            &config,
            &agent,
            &seeding_over(&long, prompt),
            prompt,
            None,
            prompt_seed::InstallWord::InstallState
        ),
        Err(LifecycleRefusal::PromptRefused {
            cause: weaver_types::PromptInput::Frame
        })
    );
    assert_eq!(
        prompt_seed::judge_seeding(
            &config,
            &agent,
            &seeding_over("fixture-session", prompt),
            prompt,
            None,
            prompt_seed::InstallWord::InstallState
        ),
        Ok(())
    );
    let after = std::fs::read_dir(config.run_directory())
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(before, after, "no lock file is made");
    assert!(
        !config.territory.join("prompts").exists(),
        "nothing is laid"
    );
}

/// **The enter carries the laid schema's election** (the planning seat's
/// review of #795, Spec section 4, the inventory): an inventory holding
/// template 1, whose `[election]` names payload paths, builds an enter whose
/// `state-election` is that election and not the default, and one holding no
/// schema carries the default. Perturbation: build the enter's election as
/// the default, and template 1's paths are lost.
#[test]
fn the_enter_carries_the_laid_schemas_election() {
    let config = installed_config();
    let agent = AgentName("alpha".into());
    let run = channel::mint_run_reference(&agent.0).expect("a run reference");
    let carried = |inventory: &inventory::Inventory| {
        let envelope = enter_envelope(
            &config,
            inventory,
            1,
            &run,
            None,
            std::collections::BTreeMap::new(),
            None,
        )
        .expect("the enter builds");
        fn find(value: &serde_json::Value) -> Option<serde_json::Value> {
            match value {
                serde_json::Value::Object(map) => map
                    .get("state-election")
                    .cloned()
                    .or_else(|| map.values().find_map(find)),
                serde_json::Value::Array(list) => list.iter().find_map(find),
                _ => None,
            }
        }
        find(&serde_json::to_value(&envelope).expect("renders"))
            .expect("the enter names an election")
    };
    let mut inventory = seeding_over("fixture-session", "You are Ada.");
    assert_eq!(
        carried(&inventory),
        serde_json::to_value(weaver_types::StateElection::default()).unwrap(),
        "no schema carries the default"
    );
    let template = weaver_types::parse_schema(include_bytes!(
        "../../weaver-types/tests/fixtures/schema-template-1.toml"
    ))
    .expect("template 1 parses");
    let elected = template.election.clone().expect("template 1 elects");
    assert_ne!(elected, weaver_types::StateElection::default());
    inventory.schema = Some(template);
    assert_eq!(carried(&inventory), serde_json::to_value(&elected).unwrap());
}

/// **The enter names the laid schema the inventory judged**
/// (`weaver-admin-coordinator-contract` section 3, `weaver-types-Spec` section
/// 4.2): the sha256 and byte count of the bytes read, and the declaration's
/// `version` and `origin`, and an inventory that judged none, as a diagnostic
/// one, names no `schema`. Perturbations: build the member as `None`, and the
/// judged inventory names none; count the bytes from the declaration's digest
/// string, and the count is wrong.
#[test]
fn the_enter_names_the_laid_schema_the_inventory_judged() {
    let config = installed_config();
    let agent = AgentName("alpha".into());
    let run = channel::mint_run_reference(&agent.0).expect("a run reference");
    let named = |inventory: &inventory::Inventory| {
        let envelope = enter_envelope(
            &config,
            inventory,
            1,
            &run,
            None,
            std::collections::BTreeMap::new(),
            None,
        )
        .expect("the enter builds");
        let weaver_types::Payload::Directive(LifecycleDirective::Enter { payload }) =
            envelope.payload
        else {
            panic!("an enter");
        };
        payload.schema
    };
    let mut inventory = seeding_over("fixture-session", "You are Ada.");
    assert_eq!(named(&inventory), None, "no schema judged, none named");
    let bytes = include_bytes!("../../weaver-types/tests/fixtures/schema-template-1.toml");
    let sha256 = loop_folder::hex_digest(bytes);
    inventory.config.state_schema = Some(weaver_types::StateSchema {
        sha256: sha256.clone(),
        version: 7,
        origin: "template-1".into(),
    });
    inventory.schema = Some(weaver_types::parse_schema(bytes).expect("template 1 parses"));
    inventory.schema_bytes = Some(bytes.to_vec());
    assert_eq!(
        named(&inventory),
        Some(weaver_types::EnterSchema {
            sha256,
            bytes: bytes.len() as u64,
            version: 7,
            origin: "template-1".into(),
        })
    );
}

/// **The seed's judgment makes the rows judgment** (the planning seat's
/// review of #795, Spec section 4, step 2): `judge_seeding`, which
/// `install-state` calls before the invocation lock and the load again on
/// the inventory taken under the run lock, refuses `PromptRefused` naming
/// `entries` for an entry keyed by template 1's table that is not its rows,
/// with no lock file made and nothing laid, and passes rows that are.
/// Perturbation: drop the rows judgment from `judge_seeding`, and the
/// string passes.
#[test]
fn the_seeds_judgment_judges_a_declared_tables_rows() {
    let (mut config, _base) = log_config("seed-rows");
    config.worker = installed_config().worker;
    let agent = AgentName("alpha".into());
    let prompt = "You are Ada.";
    let mut inventory = seeding_over("fixture-session", prompt);
    inventory.schema = Some(
        weaver_types::parse_schema(include_bytes!(
            "../../weaver-types/tests/fixtures/schema-template-1.toml"
        ))
        .expect("template 1 parses"),
    );
    let entries = |spelling: &str| {
        prompt_seed::StateEntries::of(vec![weaver_types::write_grammar::SeedEntry {
            key: "entries".into(),
            spelling: spelling.into(),
        }])
    };
    let before = std::fs::read_dir(config.run_directory())
        .map(|entries| entries.count())
        .unwrap_or(0);
    let judge = |spelling: &str| {
        prompt_seed::judge_seeding(
            &config,
            &agent,
            &inventory,
            prompt,
            Some(&entries(spelling)),
            prompt_seed::InstallWord::InstallState,
        )
    };
    assert_eq!(
        judge(r#""a note""#),
        Err(LifecycleRefusal::PromptRefused {
            cause: weaver_types::PromptInput::Entries
        })
    );
    assert_eq!(judge("[]"), Ok(()), "the table with no row");
    let after = std::fs::read_dir(config.run_directory())
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(before, after, "no lock file is made");
    assert!(
        !config.territory.join("prompts").exists(),
        "nothing is laid"
    );
}

/// A scratch agent `alpha` whose declaration is `declaration`, read as the
/// verbs read it, its run directory under a scratch coordination root.
fn check_model_config(tag: &str, declaration: &str) -> (ServiceConfig, crate::scratch::Scratch) {
    use std::os::unix::fs::PermissionsExt;
    let me = nix::unistd::getuid().as_raw();
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-check-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base.0);
    let root = base.0.join("alpha");
    let territory = write_root(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(territory.join("agent.toml"), declaration).unwrap();
    let mut config =
        load_service_config_at(&base.0, "alpha", me, nix::unistd::getegid().as_raw()).unwrap();
    config.coordination_root = base.0.join("coordination");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    (config, base)
}

/// A serving declaration whose decode binding names `artifact`.
fn check_model_declaration(artifact: &str) -> String {
    format!(
        concat!(
            "session = \"s-1\"\n",
            "tool-set = []\n",
            "\n",
            "[spu-instruction.decoder]\n",
            "residual-readout-election = false\n",
            "tunable-values = {{}}\n",
            "\n",
            "[spu-instruction.decoder.model-binding]\n",
            "artifact = \"{}\"\n",
            "devices = [0]\n",
            "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
            "file-type = \"bf16\"\n",
            "\n",
            "[gate-instruction.access-rule]\n",
            "allowed-uids = [0]\n",
            "allowed-gids = []\n",
            "denied-uids = [1701]\n",
        ),
        artifact
    )
}

/// **`check-model` is answered only while the agent is down** (Spec
/// section 4, the model's check at pairing, and section 3's table): while a
/// run holds the run lock it refuses `AgentRunning` before the declaration
/// is read. Perturbation: drop the run lock's probe and it reads on.
#[test]
fn check_model_refuses_while_a_run_holds_the_run_lock() {
    let (config, _base) =
        check_model_config("running", &check_model_declaration("/elsewhere/x.gguf"));
    let mut holder = stand_in_holder(&config);
    let answered = model_check::run(&config, &AgentName("alpha".into()));
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered, Err(LifecycleRefusal::AgentRunning));
}

/// **`check-model` refuses `InvocationInFlight` while an invocation holds
/// the lock** (section 3's table). Perturbation: take no invocation lock and
/// it reads on.
#[test]
fn check_model_refuses_while_an_invocation_holds_the_lock() {
    let (config, _base) =
        check_model_config("in-flight", &check_model_declaration("/elsewhere/x.gguf"));
    let holder = holding_as(&config, "load");
    let answered = model_check::run(&config, &AgentName("alpha".into()));
    end(holder);
    assert_eq!(answered, Err(LifecycleRefusal::InvocationInFlight));
}

/// **A declaration that does not parse refuses `ConfigInvalid` as the parse
/// names it** (step 1), and one whose artifact lies off both models roots
/// refuses `ModelUnread` with the reason `off-mount` (step 2), before any
/// account is looked up, so it answers alike on a box with no agent account.
/// Perturbation: look the account up first and the second refuses
/// `BoundaryUnverified` here.
#[test]
fn check_model_judges_the_declaration_before_anything_is_read() {
    let (config, _base) = check_model_config("parse", "session = \"s-1\"\n");
    assert!(matches!(
        model_check::run(&config, &AgentName("alpha".into())),
        Err(LifecycleRefusal::ConfigInvalid { field: Some(_) })
    ));
    let (config, _base) =
        check_model_config("off-mount", &check_model_declaration("/elsewhere/x.gguf"));
    assert_eq!(
        model_check::run(&config, &AgentName("alpha".into())),
        Err(LifecycleRefusal::ModelUnread {
            path: "/elsewhere/x.gguf".into(),
            reason: "off-mount".into(),
        })
    );
}

/// **The artifact is read beneath the root's models root or the stack's
/// `<prefix>/models`** (step 2): with no `models-root` the plural mount
/// admits an artifact and the singular one is off-mount, and a named root
/// admits beneath itself alone, the default then off-mount. An admitted
/// artifact reads on to the account's lookup, which this box's absent
/// account refuses `BoundaryUnverified`. Perturbations: keep the singular
/// mount, and the first row is off-mount; read the default whatever the
/// root names, and the named row is off-mount; judge no root at
/// check-model, and the last rows read on.
#[test]
fn check_model_reads_beneath_the_configured_models_root() {
    let agent = AgentName("alpha".into());
    let off = |path: &str| {
        Err(LifecycleRefusal::ModelUnread {
            path: path.into(),
            reason: "off-mount".into(),
        })
    };
    let (config, _base) = check_model_config(
        "plural",
        &check_model_declaration("/mnt/weaver/models/base.gguf"),
    );
    assert_eq!(
        model_check::run(&config, &agent),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    let (config, _base) = check_model_config(
        "singular",
        &check_model_declaration("/mnt/weaver/model/base.gguf"),
    );
    assert_eq!(
        model_check::run(&config, &agent),
        off("/mnt/weaver/model/base.gguf")
    );
    let (mut config, _base) = check_model_config(
        "named",
        &check_model_declaration("/srv/weaver-models/base.gguf"),
    );
    assert_eq!(
        model_check::run(&config, &agent),
        off("/srv/weaver-models/base.gguf")
    );
    config.models_root = Ok(Some("/srv/weaver-models".into()));
    assert_eq!(
        model_check::run(&config, &agent),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    let (mut config, _base) = check_model_config(
        "named-default",
        &check_model_declaration("/mnt/weaver/models/base.gguf"),
    );
    config.models_root = Ok(Some("/srv/weaver-models".into()));
    assert_eq!(
        model_check::run(&config, &agent),
        off("/mnt/weaver/models/base.gguf")
    );
    // A root out of shape, empty, unread or over a guarded tree refuses
    // check-model `ConfigInvalid` naming no field, before any lock.
    for read in [
        Ok(Some(String::new())),
        Ok(Some("/srv/weaver-models/".into())),
        Ok(Some("/etc".into())),
        Err("the service configuration's models-root does not read".into()),
    ] {
        config.models_root = read.clone();
        assert_eq!(
            model_check::run(&config, &agent),
            Err(LifecycleRefusal::ConfigInvalid { field: None }),
            "{read:?}"
        );
    }
}

/// **A diagnostic declaration refuses `ConfigInvalid` naming
/// `binding-kind`** before any file is looked at, though its parse admits
/// both members: the check confirms a serving binding alone (operator
/// contract section 8.13). Perturbation: drop the kind's judgment and it
/// reads on to `off-mount`.
#[test]
fn check_model_refuses_a_diagnostic_declaration() {
    let declaration = check_model_declaration("/elsewhere/x.gguf");
    let gate = declaration.find("[gate-instruction.access-rule]").unwrap();
    let diagnostic = format!("binding-kind = \"diagnostic\"\n{}", &declaration[..gate]);
    let (config, _base) = check_model_config("diagnostic", &diagnostic);
    assert_eq!(
        model_check::run(&config, &AgentName("alpha".into())),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("binding-kind".into())),
        })
    );
}

/// **The line is `check-model <agent>`, with no further argument** (Spec
/// section 2), and an agent other than the root's refuses `NoSuchAgent` at
/// the dispatch. Perturbation: drop the parse arm and the line is
/// `Malformed`.
#[test]
fn check_model_parses_as_its_line_alone() {
    assert_eq!(
        surface::parse_arguments(["check-model".to_string(), "alpha".to_string()]),
        Ok(surface::Request::CheckModel(AgentName("alpha".into())))
    );
    assert_eq!(
        surface::parse_arguments(["check-model".to_string()]),
        Err(LifecycleRefusal::Malformed)
    );
    assert_eq!(
        surface::parse_arguments(["check-model", "alpha", "/elsewhere/x.gguf"].map(String::from)),
        Err(LifecycleRefusal::Malformed)
    );
    let (config, _base) =
        check_model_config("other", &check_model_declaration("/elsewhere/x.gguf"));
    assert_eq!(
        dispatch(
            &config,
            surface::Request::CheckModel(AgentName("bravo".into()))
        ),
        Err(LifecycleRefusal::NoSuchAgent)
    );
}

/// **Only an `unload`'s graceful leave signals shell-con** (Spec 6.1, the
/// shell-con's signal, on the operator's approval of 2026-12-21): its grace
/// is shell-con's own 15 s bound; a forced leave, though its conclusion is
/// logged as `unload`'s, and `force-unload` and `install-state` take the
/// kill alone.
///
/// Perturbation: grant a grace to every verb, and `force-unload`'s
/// assertion fails; key it on the verb alone, and the forced leave's does.
#[test]
fn only_unload_signals_the_shell_con_before_the_kill() {
    assert_eq!(
        shell_con_grace("unload", LeaveDirected::Graceful),
        Some(std::time::Duration::from_secs(15))
    );
    assert_eq!(
        agent_cgroup::SHELL_CON_GRACE,
        std::time::Duration::from_secs(15)
    );
    assert_eq!(shell_con_grace("unload", LeaveDirected::Forced), None);
    for verb in ["force-unload", "install-state", "load"] {
        for directed in [LeaveDirected::Graceful, LeaveDirected::Forced] {
            assert_eq!(shell_con_grace(verb, directed), None, "{verb} {directed:?}");
        }
    }
}

/// **A force-unload answered `Left` kills shell-con with no signal, and an
/// unload's graceful `Left` signals it first** (Spec 6, at an unload; 6.1,
/// shell-con's signal, G3): the verb's own leave, answered by a stand-in
/// worker, concludes the run, and shell-con standing in `shell-con/serve/`
/// ends by `SIGKILL` under the force and by `SIGTERM` under the unload. **An
/// unload whose graceful leave turned forced**, which its `Left` says (I2),
/// kills with no signal too.
///
/// Perturbation: conclude the forced leave as graceful, and the force's
/// shell-con ends by `SIGTERM`; go by the directive alone, and the turned
/// leave's does.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_forced_left_kills_the_shell_con_with_no_signal() {
    for (forced, ended_forced, by) in [
        (true, true, nix::libc::SIGKILL),
        (false, false, nix::libc::SIGTERM),
        (false, true, nix::libc::SIGKILL),
    ] {
        use std::os::unix::process::ExitStatusExt;
        let tag = format!("cg-left-{forced}-{ended_forced}");
        let (config, _report, _base) = territory_with_one_room_file(&tag);
        let (uid, gid) = (
            nix::unistd::getuid().as_raw(),
            nix::unistd::getgid().as_raw(),
        );
        let (_scratch, agent) = agent_cgroup_owned_for(
            &config,
            &tag,
            "r-1",
            containment::Owners {
                uid,
                gid,
                shell_con: Some(containment::ShellConOwner {
                    uid,
                    gid,
                    memory_bytes: 2 << 30,
                }),
            },
        );
        let mut shell_con =
            containment::tests::escaper_in(&agent.child("shell-con/serve").unwrap());
        let answered = concluded_by(
            &config,
            forced,
            LifecycleAnswer::Left {
                save_point: None,
                forced: ended_forced,
                no_state: true,
            },
        );
        let ended = shell_con.wait().ok().and_then(|status| status.signal());
        assert!(answered.is_ok(), "{tag}: {answered:?}");
        assert_eq!(ended, Some(by), "{tag}");
    }
}

/// **A joined force's conclusion kills shell-con with no signal** (Spec 6.1,
/// the other ends; G3): the force joins an `unload` that ended after `Left`
/// without concluding, concludes by its own forced `Left`, and shell-con
/// standing in `shell-con/serve/` ends by `SIGKILL`.
///
/// Perturbation: conclude the joined force as graceful, and shell-con ends
/// by `SIGTERM`.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_joined_force_kills_the_shell_con_with_no_signal() {
    use std::os::unix::process::ExitStatusExt;
    let (config, _report, _base) = territory_with_one_room_file("cg-join-shell-con");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let (uid, gid) = (
        nix::unistd::getuid().as_raw(),
        nix::unistd::getgid().as_raw(),
    );
    let (_scratch, agent) = agent_cgroup_owned_for(
        &config,
        "cg-join-shell-con",
        "r-1",
        containment::Owners {
            uid,
            gid,
            shell_con: Some(containment::ShellConOwner {
                uid,
                gid,
                memory_bytes: 2 << 30,
            }),
        },
    );
    let mut shell_con = containment::tests::escaper_in(&agent.child("shell-con/serve").unwrap());
    let run = stand_in_holder(&config);
    let holder = holding_as(&config, "unload");
    let worker = recording_worker(&config, vec![left_forced()]);
    let ender = std::thread::spawn(move || {
        let _ = worker.join();
        end(run);
        end(holder);
    });
    let answered = unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    ender.join().unwrap();
    let ended = shell_con.wait().ok().and_then(|status| status.signal());
    assert_eq!(answered, unloaded());
    assert_eq!(ended, Some(nix::libc::SIGKILL));
}

/// **shell-con's stand, up to its fork** (Spec section 6): a run that
/// stands no shell-con forks nothing and opens nothing; a serving one opens
/// shell-con's cgroup, whose absence refuses `BoundaryUnverified`. The fork
/// and the readiness wait run as root (the root lane, R3.9).
///
/// Perturbation: stand a shell-con for a `Seeding` binding, and the first
/// case refuses.
#[test]
fn the_shell_cons_stand_opens_its_cgroup_for_a_serving_run_alone() {
    let mut fixture = shell_con_fixture("stand");
    fixture.config.territory = fixture.prefix.parent().unwrap().join("territory");
    grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
        .expect("shell-con judges");
    let account = AgentAccount {
        uid: 980,
        gid: nix::unistd::getegid().as_raw(),
        gate_gid: 982,
        home: PathBuf::from("/nonexistent/home"),
    };
    let absent = "/nonexistent-cgroup/weaver-alpha";
    let mut seeding = fixture.inventory.clone();
    seeding.binding = weaver_types::EnterBinding::Seeding {
        prompt: Some("p".into()),
        entries: None,
    };
    let last = || {
        let log = std::fs::read_to_string(fixture.config.admin_log()).unwrap();
        log.lines().last().unwrap().to_owned()
    };
    assert_eq!(
        stand_shell_con(&fixture.config, "load", &seeding, absent, &account),
        Ok(false)
    );
    assert_eq!(
        stand_shell_con(
            &fixture.config,
            "load",
            &fixture.inventory,
            absent,
            &account
        ),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert!(last().contains("its cgroup does not open"), "{}", last());
}

/// A serving declaration electing `tools`.
fn declaration_electing(tools: &str) -> String {
    format!(
        "session = \"s-1\"\ntool-set = {tools}\n{}",
        concat!(
            "[spu-instruction.decoder]\nresidual-readout-election = false\ntunable-values = {}\n",
            "[spu-instruction.decoder.model-binding]\nartifact = \"a\"\ndevices = [0]\n",
            "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
            "file-type = \"bf16\"\n",
            "[gate-instruction.access-rule]\n",
            "allowed-uids = [0]\nallowed-gids = []\ndenied-uids = []\n",
        )
    )
}

/// **The waits grow by the files' bound for an agent that elects a tool of
/// shell-con, and for no other** (`weaver-admin-Spec` section 3): a
/// declaration that does not read is taken to elect one. Perturbations: take
/// an unreadable one to elect none; ask `sh` as a tool of shell-con.
#[test]
fn a_declaration_electing_a_shell_con_tool_waits_for_the_files() {
    for (tools, saves) in [
        ("[]", false),
        ("[\"sh\"]", false),
        ("[\"run_python\"]", true),
        ("[\"sh\", \"write_file\"]", true),
    ] {
        let source = declaration_electing(tools);
        assert_eq!(
            declares_shell_con(Some(source.as_bytes())),
            saves,
            "{tools}"
        );
    }
    assert!(declares_shell_con(None));
    assert!(declares_shell_con(Some(b"not a declaration = [")));
    let (config, _scratch) = scratch_config("leave-bound");
    assert_eq!(leave_bound(&config), std::time::Duration::from_secs(270));
}

/// **An edit of the declaration does not shorten the wait of a run that has a
/// shell-con** (`weaver-admin-Spec` section 3): its cgroup stands until the run
/// ends. Perturbation: ask the declaration alone.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_standing_shell_con_keeps_the_longer_wait() {
    let (config, _report, _base) = territory_with_one_room_file("cg-files");
    let (_scratch, agent) = agent_cgroup_for(&config, "cg-files", "r-1");
    let declaration = config.territory.join("agent.toml");
    std::fs::write(&declaration, declaration_electing("[]")).unwrap();
    std::fs::set_permissions(
        &declaration,
        std::os::unix::fs::PermissionsExt::from_mode(0o640),
    )
    .unwrap();
    assert!(!runs_shell_con(&config), "none was laid");
    assert_eq!(leave_bound(&config), std::time::Duration::from_secs(150));
    agent.make_child(containment::SHELL_CON).unwrap();
    assert!(runs_shell_con(&config));
    assert_eq!(leave_bound(&config), std::time::Duration::from_secs(270));
    nix::unistd::unlinkat(
        std::os::fd::AsFd::as_fd(&agent.fd()),
        containment::SHELL_CON,
        nix::unistd::UnlinkatFlags::RemoveDir,
    )
    .unwrap();
}

/// **A forced leave with no save point says that the files go back**, once in
/// `admin.log` and only where the run had a shell-con (`weaver-admin-Spec`
/// 3.0). Perturbations: say it for every run; say nothing.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_a_forced_leave_says_that_the_files_go_back() {
    for had_files in [true, false] {
        let label = if had_files { "cg-back" } else { "cg-back-none" };
        let (config, _report, _base) = territory_with_one_room_file(label);
        let (_scratch, agent) = agent_cgroup_for(&config, label, "r-1");
        if had_files {
            agent.make_child(containment::SHELL_CON).unwrap();
        }
        let open = save_points::Marker::Open { run: "r-1".into() };
        save_points::write_marker(&config.root, Some(&open)).unwrap();
        let left = Left {
            save_point: None,
            forced: true,
            no_state: false,
        };
        assert_eq!(
            conclude_answered(&config, LeaveDirected::Graceful, Some("r-1"), &left),
            Ok(unloaded_answer())
        );
        let log = std::fs::read_to_string(config.territory.join("admin.log")).unwrap_or_default();
        assert_eq!(
            log.matches(FILES_GO_BACK).count(),
            usize::from(had_files),
            "{log}"
        );
    }
}

/// **The forced unload's sum is 352 seconds where the files are saved and
/// 232 where not**: dial and answer, dial, leave, escalation and run end.
/// Perturbation: give the production bounds no `files`.
#[test]
fn the_unloads_bounds_hold_the_files_save() {
    let secs = std::time::Duration::from_secs;
    assert_eq!(UNLOAD_BOUNDS.leave, secs(150));
    assert_eq!(UNLOAD_BOUNDS.files, secs(120));
    let rest = secs(1 + 5 + 1 + 45 + 30);
    assert_eq!(rest + UNLOAD_BOUNDS.leave, secs(232));
    assert_eq!(rest + UNLOAD_BOUNDS.leave + UNLOAD_BOUNDS.files, secs(352));
}

/// **The enter waits for the lay where it grants shell-con** and no longer
/// where it does not. Perturbation: give every enter the load bound alone.
#[test]
fn the_enter_waits_for_the_lay_where_shell_con_is_granted() {
    let secs = std::time::Duration::from_secs;
    let mut fixture = shell_con_fixture("enter-bound");
    assert_eq!(
        enter_bound(secs(900), &fixture.inventory.binding),
        secs(900)
    );
    grant_shell_con(&fixture.config, &mut fixture.inventory, fixture_accounts)
        .expect("shell-con judges");
    assert_eq!(
        enter_bound(secs(900), &fixture.inventory.binding),
        secs(1020)
    );
    assert_eq!(
        enter_bound(secs(900), &weaver_types::EnterBinding::Diagnostic),
        secs(900)
    );
}

/// **An unload's leave is waited on past the base bound** where the agent may
/// save files: a force against a silent worker escalates only once both have
/// passed. Perturbation: leave the verb's bounds as they were passed.
#[test]
fn a_forced_unload_waits_for_the_files_save() {
    let (config, _scratch) = scratch_config("files-unload");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open { run: "r-1".into() }),
    )
    .unwrap();
    let holder = stand_in_holder(&config);
    let worker = silent_worker(&config);
    let bounds = UnloadBounds {
        files: std::time::Duration::from_secs(4),
        ..TEST_UNLOAD_BOUNDS
    };
    let began = std::time::Instant::now();
    let _ = unload_within(&config, bounds, true);
    let took = began.elapsed();
    drop(worker);
    end(holder);
    // The observation's own five seconds, then the leave's two and four.
    assert!(took >= std::time::Duration::from_secs(11), "{took:?}");
}

/// **`required-at-load` refuses every verb where it stands and does not read
/// or parse, naming the key**, and `driver-folder` is read as the other
/// optional paths are. Perturbations: read a failing file as absent, or keep a
/// relative `driver-folder`, and a row fails.
#[test]
fn the_required_list_and_the_drivers_folder_are_read() {
    let root = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-required-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&root);
    write_root(&root);
    let read = || load_service_config_from(&root, "alpha");
    let config = read().unwrap();
    assert_eq!(config.required, None);
    assert_eq!(config.driver_folder, PathBuf::from("/proc/driver/nvidia"));
    assert_eq!(config.bus, PathBuf::from("/sys/bus/pci/devices"));
    let file = root.join("required-at-load");
    std::fs::write(&file, "").unwrap();
    assert_eq!(read().unwrap().required, Some(ready::Disks::default()));
    std::fs::write(&file, "state_disk /s\nmodels_disk /m\n").unwrap();
    assert_eq!(
        read().unwrap().required,
        Some(ready::Disks {
            state: Some("/s".into()),
            models: Some("/m".into()),
        })
    );
    let refused = |what: &str| {
        let failure = read().err().unwrap_or_default();
        assert!(failure.contains("required-at-load"), "{what}: {failure:?}");
    };
    for text in [
        "cards nvidia\n",
        "state_disk /s\nstate_disk /s\n",
        "models_disk m\n",
    ] {
        std::fs::write(&file, text).unwrap();
        refused(text);
    }
    std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
    refused("not UTF-8");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    refused("a directory");
    std::fs::remove_dir(&file).unwrap();

    std::fs::write(root.join("driver-folder"), "/var/lib/stand-in\n").unwrap();
    assert_eq!(
        read().unwrap().driver_folder,
        PathBuf::from("/var/lib/stand-in")
    );
    std::fs::write(root.join("driver-folder"), "stand-in\n").unwrap();
    assert!(read().err().unwrap_or_default().contains("driver-folder"));
}

/// **The state disk is asked before the territory is judged**, and not of
/// `show`, `unload` or `force-unload`. The root's files are judged closed, the
/// list among them. Perturbations: judge the territory first and the answer is
/// `boundary_unverified`; drop a verb from the three and its row fails.
#[test]
fn the_state_disk_is_asked_before_the_territory() {
    use std::os::unix::fs::PermissionsExt;
    let base = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-state-disk-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("alpha");
    let territory = write_root(&root);
    let away = base.join("away");
    std::fs::create_dir(&away).unwrap();
    std::fs::set_permissions(&away, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        root.join("required-at-load"),
        format!("state_disk {}\n", away.display()),
    )
    .unwrap();
    std::fs::remove_dir_all(&territory).unwrap();
    let me = nix::unistd::getuid().as_raw();
    let groups = TerritoryGroups {
        access: nix::unistd::getegid().as_raw(),
        state: nix::unistd::getegid().as_raw(),
    };
    let load =
        |asked| load_service_config_judged(&base, "alpha", me, Some(groups), false, asked).err();
    assert_eq!(
        load(true),
        Some(LifecycleRefusal::NotReady {
            missing: weaver_types::NotReadyPart::StateDisk,
            needed: None,
            found: None,
        })
    );
    assert_eq!(load(false), Some(LifecycleRefusal::BoundaryUnverified));
    std::fs::set_permissions(
        root.join("required-at-load"),
        std::fs::Permissions::from_mode(0o664),
    )
    .unwrap();
    assert_eq!(load(true), Some(LifecycleRefusal::BoundaryUnverified));

    let agent = || AgentName("alpha".into());
    assert!(!asks_state_disk(&surface::Request::Show(agent())));
    assert!(!asks_state_disk(&surface::Request::Unload(agent())));
    assert!(!asks_state_disk(&surface::Request::ForceUnload(agent())));
    assert!(asks_state_disk(&surface::Request::Load(agent())));
    assert!(asks_state_disk(&surface::Request::Validate(agent())));
    assert!(asks_state_disk(&surface::Request::Stop(agent())));
}

/// **A start asks for the disk, the driver and the cards, and `validate` for
/// the disk alone**, since it starts no model and answers on a machine with no
/// card just now. A root with no list says once that no mounts were asked for,
/// and an empty list says nothing. Perturbations: put the cards' judgment into
/// `validate`, and its rows with the driver away fail; drop either call, and a
/// row goes on past what is missing; ask a start for the cards first, and it
/// answers `driver` for the disk; say the line for an empty list, and the count
/// is wrong.
#[test]
fn a_start_asks_for_the_card_and_validate_for_the_disk_alone() {
    let (mut config, base) = log_config("not-ready");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let agent = AgentName("alpha".into());
    let queue =
        || TEST_INVENTORIES.with(|queued| *queued.borrow_mut() = vec![serving_with(None, None)]);
    let said = |config: &ServiceConfig| {
        std::fs::read_to_string(config.admin_log())
            .unwrap_or_default()
            .matches("no mounts were asked for")
            .count()
    };
    let missing = |missing, counts: Option<(u32, u32)>| {
        Some(LifecycleRefusal::NotReady {
            missing,
            needed: counts.map(|(needed, _)| needed),
            found: counts.map(|(_, found)| found),
        })
    };
    let validated = |config: &ServiceConfig| {
        queue();
        validate(config, &agent).err()
    };
    let loaded = |config: &ServiceConfig| {
        queue();
        load(config, &agent).err()
    };
    config.driver_folder = base.join("nvidia");

    assert_eq!(validated(&config), None);
    assert_eq!(said(&config), 1);
    assert_eq!(
        loaded(&config),
        missing(weaver_types::NotReadyPart::Driver, None)
    );
    assert_eq!(said(&config), 2);

    // The bus is there and holds no card, so the card is what is missing.
    config.required = Some(ready::Disks::default());
    config.bus = base.join("bus");
    std::fs::create_dir_all(&config.bus).unwrap();
    assert_eq!(validated(&config), None);
    let no_card = missing(weaver_types::NotReadyPart::Card, Some((1, 0)));
    assert_eq!(loaded(&config), no_card);

    std::fs::create_dir_all(&config.driver_folder).unwrap();
    std::fs::write(config.driver_folder.join("version"), "").unwrap();
    assert_eq!(validated(&config), None);
    assert_eq!(loaded(&config), no_card);
    assert_eq!(said(&config), 2);

    std::fs::remove_file(config.driver_folder.join("version")).unwrap();
    config.required = Some(ready::Disks {
        state: None,
        models: Some(base.join("models")),
    });
    let disk = missing(weaver_types::NotReadyPart::ModelsDisk, None);
    assert_eq!(validated(&config), disk);
    assert_eq!(loaded(&config), disk);
}

/// **A join whose dial fails at once waits before the next one**: the fault
/// comes back before any wait of the dial's own, and the join dials until the
/// leave's bound. The path here is one no Unix address holds.
///
/// Perturbation: leave the wait out and the thread spends the bound on the
/// processor.
#[test]
fn a_join_whose_dial_fails_at_once_waits_before_the_next() {
    let processor_ns = || -> u64 {
        std::fs::read_to_string("/proc/thread-self/schedstat")
            .expect("the thread's own times")
            .split(' ')
            .next()
            .expect("the time on the processor")
            .parse()
            .expect("nanoseconds")
    };
    let mut config = unread_config();
    config.coordination_root = PathBuf::from(format!("/nonexistent/{}", "x".repeat(150)));
    let short = std::time::Duration::from_millis(10);
    let bounds = UnloadBounds {
        leave: std::time::Duration::from_secs(2),
        files: std::time::Duration::ZERO,
        after_left: short,
        term: short,
        kill: short,
    };
    let (began, wall) = (processor_ns(), std::time::Instant::now());
    let outcome = join_within(&config, bounds, &None);
    let spent = std::time::Duration::from_nanos(processor_ns() - began);
    assert!(
        spent < std::time::Duration::from_millis(500),
        "the join spent {spent:?} of processor time in {:?} ({outcome:?})",
        wall.elapsed()
    );
    assert!(
        wall.elapsed() < std::time::Duration::from_secs(4),
        "the wait stays inside the leave's bound: {:?}",
        wall.elapsed()
    );
}
