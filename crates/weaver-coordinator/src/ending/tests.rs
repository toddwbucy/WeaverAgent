use super::*;

/// A folder of the two counts, each at one kill.
fn counts(name: &str) -> (crate::scratch::Scratch, PathBuf, PathBuf) {
    let folder = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-ending-{name}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0).unwrap();
    let (agents, machines) = (folder.0.join("memory.events"), folder.0.join("vmstat"));
    std::fs::write(&agents, "low 0\noom 3\noom_kill 1\noom_group_kill 0\n").unwrap();
    std::fs::write(&machines, "pgfault 9\noom_kill 1\n").unwrap();
    (folder, agents, machines)
}

/// A child of this process that a test leaves for the code to look at.
#[expect(clippy::zombie_processes, reason = "the code under test looks at it")]
pub(crate) fn ended(script: &str) -> Pid {
    let child = std::process::Command::new("/bin/sh")
        .args(["-c", script])
        .spawn()
        .expect("a child");
    Pid::from_raw(child.id() as i32)
}

/// A child whose end has closed, which is when the code under test looks
/// (#1121). The kernel writes a core before it closes what the process held, so
/// a dump costs the look no time. Perturbation: look at once, and a slow dump
/// outlasts the look.
#[expect(clippy::zombie_processes, reason = "the code under test looks at it")]
fn closed(script: &str) -> Pid {
    use std::io::Read;
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", script])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("a child");
    let mut end = child.stdout.take().expect("its end");
    end.read_to_end(&mut Vec::new()).expect("closes");
    Pid::from_raw(child.id() as i32)
}

fn told(script: &str, kills: &Kills) -> serde_json::Value {
    let pid = closed(script);
    PLANTED.with(|planted| *planted.borrow_mut() = Some(kills.clone()));
    let mut account = serde_json::json!({});
    tell(&mut account, pid);
    PLANTED.with(|planted| *planted.borrow_mut() = None);
    // The part is still there to reap.
    assert!(nix::sys::wait::waitpid(pid, None).is_ok(), "{script}");
    account
}

/// **The agent's own count is read where it stands, and the machine's
/// otherwise**, and only a rise since the load says anything. Perturbations:
/// read the machine's first; say it with no rise.
#[test]
fn the_agents_own_count_goes_before_the_machines() {
    let (folder, agents, machines) = counts("counts");
    let own = Kills::from(Some(&folder.0), &machines).expect("reads");
    let machine = Kills::from(None, &machines).expect("reads");
    let absent = Kills::from(Some(&folder.0.join("absent")), &machines).expect("reads");
    assert!(own.agents && !machine.agents && !absent.agents);
    assert_eq!(
        (own.words(None), machine.words(None)),
        (None, None),
        "no rise"
    );
    std::fs::write(&machines, "oom_kill 2\n").unwrap();
    assert_eq!(own.words(None), None, "another's kill is not this agent's");
    std::fs::write(&agents, "oom_kill 2\n").unwrap();
    let line = "The kernel's line: journalctl -k --grep 'Killed process";
    assert_eq!(
        own.words(Some(Pid::from_raw(42))).unwrap(),
        format!("oom_kill in memory.events of this agent: 1 at the load, 2 now. {line} 42 '")
    );
    assert_eq!(
        machine.words(None).unwrap(),
        format!("oom_kill in /proc/vmstat of this machine: 1 at the load, 2 now. {line}'")
    );
    assert!(Kills::from(None, &folder.0.join("absent")).is_none());
}

/// **What is said is what was read**: a signal by its name, an exit status by
/// its number, and the count beside a `SIGKILL` alone and only where the count rose. Perturbations: say
/// the memory beside any signal; say it with no rise; reap in the look.
#[test]
fn an_ending_is_told_as_far_as_it_is_known() {
    let (_folder, _agents, machines) = counts("told");
    let quiet = Kills::from(None, &machines).expect("reads");
    let mut rose = quiet.clone();
    rose.before = 0;
    for (script, kills, wanted) in [
        (
            "kill -9 $$",
            &quiet,
            serde_json::json!({"signal": "SIGKILL"}),
        ),
        (
            "kill -9 $$",
            &rose,
            serde_json::json!({"signal": "SIGKILL", "memory": "the count"}),
        ),
        (
            "kill -11 $$",
            &rose,
            serde_json::json!({"signal": "SIGSEGV"}),
        ),
        ("exit 3", &rose, serde_json::json!({"exit_status": 3})),
        ("exit 0", &rose, serde_json::json!({"exit_status": 0})),
    ] {
        let mut said = told(script, kills);
        if let Some(memory) = said.get_mut("memory") {
            assert!(memory.as_str().unwrap().starts_with("oom_kill in /proc"));
            *memory = "the count".into();
        }
        assert_eq!(said, wanted, "{script}");
    }
}

/// **A part that is not gone in the bound says nothing**, and neither does a
/// process that is no child. Perturbation: wait for the end with no bound, and
/// this waits a minute.
#[test]
fn a_part_that_lingers_says_nothing() {
    let pid = ended("exec sleep 60");
    let mut account = serde_json::json!({});
    let started = Instant::now();
    tell(&mut account, pid);
    assert!(started.elapsed() < Duration::from_secs(20));
    nix::sys::signal::kill(pid, Signal::SIGKILL).unwrap();
    nix::sys::wait::waitpid(pid, None).unwrap();
    tell(&mut account, pid);
    assert_eq!(account, serde_json::json!({}));
    assert_eq!(phrase(pid), None);
}
