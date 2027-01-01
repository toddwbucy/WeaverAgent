use super::*;
use std::path::PathBuf;

/// A folder standing for the kernel's, with `context` as this thread's own.
struct Attributes(PathBuf);

impl Attributes {
    fn of(name: &str, context: Option<&str>) -> Self {
        let folder =
            std::env::temp_dir().join(format!("weaver-domain-{}-{name}", std::process::id()));
        // The value stands first, so a failure below removes the folder too.
        let made = Attributes(folder);
        let folder = &made.0;
        std::fs::create_dir_all(folder).unwrap();
        if let Some(context) = context {
            std::fs::write(folder.join("current"), context).unwrap();
        }
        std::fs::write(folder.join("exec"), "").unwrap();
        made
    }

    /// What was written last, over a file that a shorter write does not cut.
    fn named(&self) -> String {
        std::fs::read_to_string(self.0.join("exec")).unwrap()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const ADMIN: &str = "system_u:system_r:weaver_admin_t:s0-s0:c0.c1023\0";

/// **The child's domain is named while the start runs and cleared after it**,
/// with the parent's user, role and level. Perturbations: write after the
/// start, or leave out the clearing.
#[test]
fn the_name_stands_for_the_start_alone() {
    let at = Attributes::of("alone", Some(ADMIN));
    let during = start_through(&at.0, Domain::State, Path::new("/p/weaver-state"), || {
        Ok(at.named())
    })
    .unwrap();
    assert_eq!(during, "system_u:system_r:weaver_state_t:s0-s0:c0.c1023");
    assert!(at.named().starts_with('\n'), "{:?}", at.named());
    // A policy with no levels has three parts.
    let bare = Attributes::of("bare", Some("system_u:system_r:weaver_gate_t"));
    let during = start_through(&bare.0, Domain::Shell, Path::new("/p/busybox"), || {
        Ok(bare.named())
    });
    assert_eq!(during.unwrap(), "system_u:system_r:weaver_shell_t");
}

/// **A parent in no domain of ours names nothing**, and its start's own error
/// crosses as it came: SELinux off, another module's answer, a shell's domain.
/// Perturbation: name from any domain.
#[test]
fn a_parent_in_no_domain_of_ours_names_nothing() {
    for (name, context) in [
        ("off", None),
        ("empty", Some("\0")),
        ("other", Some("unconfined\n")),
        ("shell", Some("unconfined_u:unconfined_r:unconfined_t:s0\0")),
    ] {
        let at = Attributes::of(name, context);
        let answer: io::Result<()> =
            start_through(&at.0, Domain::Agent, Path::new("/p/worker"), || {
                Err(io::Error::from_raw_os_error(13))
            });
        assert_eq!(answer.unwrap_err().raw_os_error(), Some(13), "{name}");
        assert_eq!(at.named(), "", "{name}");
    }
}

/// **A refusal names the program, the two domains and the rule**, and a name
/// the kernel does not take starts nothing. Perturbation: start on after a
/// name that was not taken.
#[test]
fn a_refused_start_names_its_program_and_its_rule() {
    let at = Attributes::of("refused", Some(ADMIN));
    for (errno, says) in [
        (
            1,
            "weaver_admin_t weaver_shellcon_t:process2 nnp_transition",
        ),
        (13, "weaver_admin_t weaver_shellcon_t:process transition"),
        (22, "load the module `weaver`"),
    ] {
        let answer: io::Result<()> = start_through(
            &at.0,
            Domain::ShellCon,
            Path::new("/p/weaver-shell-con"),
            || Err(io::Error::from_raw_os_error(errno)),
        );
        let said = answer.unwrap_err().to_string();
        assert!(said.contains("/p/weaver-shell-con"), "{said}");
        assert!(said.contains(says), "{said}");
        assert!(
            at.named().starts_with('\n'),
            "a failed start is cleared too"
        );
    }
    std::fs::remove_file(at.0.join("exec")).unwrap();
    let mut ran = false;
    let answer = start_through(
        &at.0,
        Domain::ShellCon,
        Path::new("/p/weaver-shell-con"),
        || {
            ran = true;
            Ok(())
        },
    );
    assert!(
        answer
            .unwrap_err()
            .to_string()
            .contains("weaver_shellcon_t")
    );
    assert!(!ran);
}

/// **A child's own change writes the whole name into its own `current`**, with
/// the parent's user, role and level, and names nothing for an exec. A parent
/// in no domain of ours builds none. A change that is not taken says which two
/// rules it needs. Perturbations: write the name for the exec; build one from
/// any domain; name the rules of a start.
#[test]
fn a_childs_own_change_is_written_as_its_current_domain() {
    let gate = "system_u:system_r:weaver_gate_t:s0-s0:c0.c1023\0";
    let at = Attributes::of("change", Some(gate));
    let change = change_in(&at.0, Domain::Shell).expect("a gate of ours");
    std::fs::write(at.0.join("current"), "").unwrap();
    change.take().unwrap();
    assert_eq!(
        std::fs::read_to_string(at.0.join("current")).unwrap(),
        "system_u:system_r:weaver_shell_t:s0-s0:c0.c1023"
    );
    assert_eq!(at.named(), "");
    std::fs::remove_file(at.0.join("current")).unwrap();
    let error = change.take().unwrap_err();
    assert_eq!(error.raw_os_error(), Some(2));
    let error = io::Error::from_raw_os_error(13);
    let said = change.refused(Path::new("/p/busybox"), error).to_string();
    for part in [
        "/p/busybox",
        "allow weaver_gate_t self:process setcurrent",
        "allow weaver_gate_t weaver_shell_t:process dyntransition",
    ] {
        assert!(said.contains(part), "{said}");
    }
    for (name, context) in [
        ("change-off", None),
        ("change-other", Some("unconfined\n")),
        (
            "change-user",
            Some("unconfined_u:unconfined_r:unconfined_t:s0\0"),
        ),
    ] {
        let at = Attributes::of(name, context);
        assert!(change_in(&at.0, Domain::Shell).is_none(), "{name}");
    }
}

/// **Every type named here is a domain of the module**, and the module lets a
/// parent start it so. Perturbation: spell one type otherwise.
#[test]
fn every_named_domain_is_the_modules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let module = std::fs::read_to_string(root.join("../../deploy/selinux/weaver.te")).unwrap();
    for domain in [
        Domain::Agent,
        Domain::State,
        Domain::Spu,
        Domain::Gate,
        Domain::Loop,
        Domain::Shell,
        Domain::ShellCon,
        Domain::GateCon,
    ] {
        let name = domain.type_name();
        assert!(is_ours(name));
        assert!(
            module.contains(&format!("\npermissive {name};\n")),
            "{name}"
        );
        assert!(
            module.lines().any(|line| {
                line.starts_with("weaver_start(") && line.ends_with(&format!(" {name})"))
                    || line.starts_with("allow ") && line.contains(&format!(" {name}:process2 "))
                    || line.starts_with("dyntrans_pattern(") && line.ends_with(&format!(" {name})"))
            }),
            "{name}"
        );
    }
}
