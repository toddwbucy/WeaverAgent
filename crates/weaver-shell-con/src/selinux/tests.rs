use super::*;

fn from(context: Option<&str>) -> Option<Change> {
    let folder = crate::scratch::Folder::new("selinux");
    let at = folder.0.join("current");
    if let Some(context) = context {
        std::fs::write(&at, context).unwrap();
    }
    Change::read(&at)
}

/// The context a change asks for, read back out of its `lsm_ctx`.
fn asked(change: &Change) -> String {
    let word = |at: usize| u64::from_ne_bytes(change.named[at..at + 8].try_into().unwrap());
    assert_eq!((word(0), word(8)), (ID_SELINUX, 0));
    assert_eq!(word(16) as usize, change.named.len());
    let held = &change.named[32..32 + word(24) as usize];
    let (zero, context) = held.split_last().unwrap();
    assert_eq!(*zero, 0);
    String::from_utf8(context.to_vec()).unwrap()
}

/// **The child asks for the shell's domain with shell-con's user, role and
/// level, and a shell-con in no domain of ours asks for nothing.**
/// Perturbations: build one from any domain; drop the level.
#[test]
fn a_change_is_built_from_a_domain_of_ours_alone() {
    for (own, wanted) in [
        (
            "system_u:system_r:weaver_shellcon_t:s0-s0:c0.c1023\0",
            "system_u:system_r:weaver_shell_t:s0-s0:c0.c1023",
        ),
        ("u:r:weaver_shellcon_t\n", "u:r:weaver_shell_t"),
    ] {
        let change = from(Some(own)).expect("a domain of ours");
        assert_eq!(asked(&change), wanted);
        assert_eq!(change.parent, "weaver_shellcon_t");
    }
    for own in [
        None,
        Some(""),
        Some("unconfined\n"),
        Some("unconfined_u:unconfined_r:unconfined_t:s0\0"),
    ] {
        assert_eq!(from(own), None, "{own:?}");
    }
}

/// **The kernel reads the name as built**: this thread's own context, asked
/// for again, is taken where SELinux is on. Perturbation: count the context
/// without its zero byte's place, or name another attribute.
#[test]
fn the_kernel_takes_the_name_as_built() {
    let Ok(own) = std::fs::read_to_string("/proc/thread-self/attr/current") else {
        eprintln!("SELinux is not on: nothing asked");
        return;
    };
    let own = own.trim_end_matches(['\0', '\n']);
    // Another security module's answer has no such form.
    if !std::path::Path::new("/sys/fs/selinux/enforce").exists() || own.split(':').count() < 3 {
        eprintln!("SELinux is not on: nothing asked");
        return;
    }
    let same = Change {
        parent: String::new(),
        named: lsm_ctx(own),
    };
    same.take().expect("its own context");
}

/// **The policy module lets shell-con's child enter that domain and no
/// other.** Perturbation: spell the type otherwise, or let it enter two.
#[test]
fn the_module_lets_shell_con_enter_the_shells_domain_alone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let module = std::fs::read_to_string(root.join("../../deploy/selinux/weaver.te")).unwrap();
    assert!(module.contains("\ndomain_dyntrans_type(weaver_shellcon_t)\n"));
    let entered: Vec<&str> = module
        .lines()
        .filter(|line| line.starts_with("dyntrans_pattern(weaver_shellcon_t,"))
        .collect();
    assert_eq!(
        entered,
        [format!("dyntrans_pattern(weaver_shellcon_t, {SHELL})")]
    );
}
