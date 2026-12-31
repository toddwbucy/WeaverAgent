//! Gate-con's enrollment, per `weaver-admin-Spec` section 4. **No test
//! reaches a privileged program**: gate-con is a stub script of the test's
//! own, written per test with only shell builtins, since it runs with an
//! empty environment, and the account the adopt runs as is the suite's own.

use super::*;

/// The request line the default stub prints.
pub(crate) const REQUEST_LINE: &str = r#"{"event":"request","request":"-----BEGIN CERTIFICATE REQUEST-----\nMIIB\n-----END CERTIFICATE REQUEST-----\n"}"#;
/// The PEM that line carries.
pub(crate) const PEM: &str =
    "-----BEGIN CERTIFICATE REQUEST-----\nMIIB\n-----END CERTIFICATE REQUEST-----\n";
/// The config the default stub's adopt writes.
pub(crate) const WRITTEN: &str = "server = \"console:7443\"\nagent = \"alpha\"\n";
/// The answer the tests send.
pub(crate) const ANSWER: &str = r#"{"gate":{"certificate":"c","authority":"a"}}"#;

/// The default stub's request: refuse a key that stands, as `gate-con
/// request` makes its key new, then make it and print the line.
pub(crate) const REQUEST_OK: &str = r#"[ -e "$key" ] && { printf 'gate-con request: the key stands\n' >&2; exit 2; }
: > "$key"
printf '%s\n' '@LINE@'
exit 0"#;

/// The default stub's adopt: keep what it was handed, write the config and
/// print `adopted`.
pub(crate) const ADOPT_OK: &str = r#"IFS= read -r a < "$answer"; printf '%s\n' "$a" > '@W@.answer'
IFS= read -r r < "$request"; printf '%s\n' "$r" > '@W@.request'
printf 'server = "console:7443"\nagent = "alpha"\n' > "$out"
printf '%s\n' '{"event":"adopted","agent":"alpha","agent_id":"a-1","plane":"gate"}'
exit 0"#;

/// **One test's box**: a scratch folder holding the stub at `bin/gate-con`,
/// the config's folder `etc/` and the key's folder `keys/`, each the
/// test's own at 0755, the three keys naming them, the suite's own identity,
/// and the witness file every run of the stub appends its arguments and its
/// `HOME` to, which an empty environment leaves unset (bash sets a `PATH` of
/// its own where none is given).
pub(crate) struct Fixture {
    pub base: crate::scratch::Scratch,
    pub keys: Keys,
    pub who: Enrollment,
    pub witness: PathBuf,
}

impl Fixture {
    /// What the stub recorded, empty where it never ran.
    pub(crate) fn witnessed(&self) -> String {
        std::fs::read_to_string(&self.witness).unwrap_or_default()
    }

    /// A key and a kept request laid by hand.
    pub(crate) fn requested(&self) {
        std::fs::write(&self.keys.key, b"key").unwrap();
        std::fs::write(self.keys.request(), format!("{REQUEST_LINE}\n")).unwrap();
    }

    /// The three keys written into `root`.
    pub(crate) fn write_keys(&self, root: &Path) {
        std::fs::write(root.join(BINARY_KEY), self.keys.binary.to_str().unwrap()).unwrap();
        std::fs::write(root.join(CONFIG_KEY), self.keys.config.to_str().unwrap()).unwrap();
        std::fs::write(root.join(KEY_KEY), self.keys.key.to_str().unwrap()).unwrap();
    }
}

fn mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A box whose stub answers `request` and `adopt` with the two bodies,
/// `$key`, `$request`, `$answer` and `$out` bound to their arguments.
pub(crate) fn fixture(tag: &str, request_body: &str, adopt_body: &str) -> Fixture {
    let base = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-admin-gate-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    let _ = std::fs::remove_dir_all(&*base);
    for (folder, at) in [("", 0o755), ("bin", 0o755), ("etc", 0o750), ("keys", 0o750)] {
        std::fs::create_dir_all(base.join(folder)).unwrap();
        mode(&base.join(folder), at);
    }
    let witness = base.join("witness");
    let script = format!(
        "#!/bin/sh\nprintf '%s HOME=%s\\n' \"$*\" \"${{HOME-unset}}\" >> '{w}'\ncase \"$1\" in\nrequest)\nkey=\"$3\"\n{request}\n;;\nadopt)\nrequest=\"$3\"; answer=\"$5\"; key=\"$7\"; out=\"$9\"\n{adopt}\n;;\nesac\nexit 9\n",
        w = witness.display(),
        request = request_body,
        adopt = adopt_body,
    )
    .replace("@LINE@", REQUEST_LINE)
    .replace("@W@", &witness.display().to_string());
    let binary = base.join("bin").join("gate-con");
    // Written by a child process (#497), so no parallel test's fork holds
    // its write description and refuses its exec `ETXTBSY`.
    crate::test_isolation::write_executable(&binary, script, 0o755);
    let keys = Keys {
        binary,
        config: base.join("etc").join("gate-con.toml"),
        key: base.join("keys").join("gate.key"),
    };
    let who = Enrollment {
        owner: nix::unistd::geteuid().as_raw(),
        account_uid: nix::unistd::geteuid().as_raw(),
        account_gid: nix::unistd::getegid().as_raw(),
        account_groups: vec![nix::unistd::getegid().as_raw()],
        reader_uid: READER_UID,
        bound: Duration::from_secs(10),
    };
    Fixture {
        base,
        keys,
        who,
        witness,
    }
}

/// The uid the fixture's enrollment names as weaver-admin's: any uid the
/// suite's own files may name in an entry.
const READER_UID: u32 = 65_534;

const ACCESS: &std::ffi::CStr = c"system.posix_acl_access";
const DEFAULT: &std::ffi::CStr = c"system.posix_acl_default";
const UNDEFINED: u32 = u32::MAX;
const USER_OBJ: u16 = 0x01;
const USER: u16 = 0x02;
const GROUP_OBJ: u16 = 0x04;
const GROUP: u16 = 0x08;
const MASK: u16 = 0x10;
const OTHER: u16 = 0x20;

fn c_path(path: &Path) -> std::ffi::CString {
    std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap()
}

/// Lays an access or default list on `path` as the suite's own uid.
fn set_list(path: &Path, name: &std::ffi::CStr, entries: &[(u16, u16, u32)]) {
    let mut list = 2u32.to_le_bytes().to_vec();
    for (tag, perm, id) in entries {
        list.extend_from_slice(&tag.to_le_bytes());
        list.extend_from_slice(&perm.to_le_bytes());
        list.extend_from_slice(&id.to_le_bytes());
    }
    let path = c_path(path);
    // SAFETY: NUL-terminated names and a buffer of its stated length.
    let set = unsafe {
        nix::libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            list.as_ptr().cast(),
            list.len(),
            0,
        )
    };
    assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
}

fn remove_list(path: &Path, name: &std::ffi::CStr) {
    let path = c_path(path);
    // SAFETY: NUL-terminated names.
    assert_eq!(
        unsafe { nix::libc::removexattr(path.as_ptr(), name.as_ptr()) },
        0
    );
}

/// The access list on `path` as entries, `None` where it carries none.
fn read_list(path: &Path) -> Option<Vec<(u16, u16, u32)>> {
    let mut buf = [0u8; 4 + 8 * 32];
    let path = c_path(path);
    // SAFETY: NUL-terminated names and a buffer of its stated length.
    let n = unsafe {
        nix::libc::getxattr(
            path.as_ptr(),
            ACCESS.as_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    if n < 0 {
        assert_eq!(nix::errno::Errno::last(), nix::errno::Errno::ENODATA);
        return None;
    }
    Some(
        buf[4..n as usize]
            .chunks_exact(8)
            .map(|e| {
                (
                    u16::from_le_bytes([e[0], e[1]]),
                    u16::from_le_bytes([e[2], e[3]]),
                    u32::from_le_bytes([e[4], e[5], e[6], e[7]]),
                )
            })
            .collect(),
    )
}

/// The default box.
pub(crate) fn ready(tag: &str) -> Fixture {
    fixture(tag, REQUEST_OK, ADOPT_OK)
}

/// A frame of `bytes` as the service writes it.
pub(crate) fn frame(bytes: &[u8]) -> Vec<u8> {
    let mut framed = format!(
        "{{\"length\":{},\"sha256\":\"{}\"}}\n",
        bytes.len(),
        crate::loop_folder::hex_digest(bytes)
    )
    .into_bytes();
    framed.extend_from_slice(bytes);
    framed
}

fn gate_refused(cause: GateCause, exit: Option<i32>, reason: Option<&str>) -> LifecycleRefusal {
    LifecycleRefusal::GateRefused {
        cause,
        exit,
        reason: reason.map(str::to_string),
    }
}

fn cause_of<T>(answered: &Result<T, LifecycleRefusal>) -> Option<GateCause> {
    match answered {
        Err(LifecycleRefusal::GateRefused { cause, .. }) => Some(*cause),
        _ => None,
    }
}

pub(crate) const SOCKET: &str = "/run/weaver/weaver.run/alpha/gate/gate.sock";

fn adopt_default(f: &Fixture) -> Result<Adopted, LifecycleRefusal> {
    adopt(
        &f.keys,
        &f.who,
        ANSWER.as_bytes(),
        Path::new(SOCKET),
        AfterCommit::REAL,
    )
}

// ---- the keys ----

/// **A root holding none of the three keys names `gate-con-binary`, and one
/// holding some names the first missing** (Spec section 4). Perturbation:
/// read the keys in another order, or default a missing one, and this
/// answers otherwise.
#[test]
fn the_keys_refuse_naming_the_first_missing() {
    let f = ready("keys-missing");
    let root = f.base.join("root");
    std::fs::create_dir(&root).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(BINARY_KEY)));
    std::fs::write(root.join(KEY_KEY), "/k").unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(BINARY_KEY)));
    std::fs::write(root.join(BINARY_KEY), "/b").unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(CONFIG_KEY)));
    std::fs::write(root.join(CONFIG_KEY), "/c").unwrap();
    assert_eq!(
        read_keys(&root),
        Ok(Keys {
            binary: "/b".into(),
            config: "/c".into(),
            key: "/k".into(),
        })
    );
}

/// **Every key names an absolute path to a file, and the config differs
/// from the key and its request** (Spec section 9). Perturbation: drop the
/// absolute check, or the distinctness check, and a case reads.
#[test]
fn the_keys_name_absolute_distinct_files() {
    let f = ready("keys-shape");
    let root = f.base.join("root");
    std::fs::create_dir(&root).unwrap();
    f.write_keys(&root);
    assert!(read_keys(&root).is_ok());
    std::fs::write(root.join(CONFIG_KEY), "etc/gate-con.toml").unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(CONFIG_KEY)));
    std::fs::write(root.join(CONFIG_KEY), f.keys.key.to_str().unwrap()).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(CONFIG_KEY)));
    std::fs::write(root.join(CONFIG_KEY), f.keys.request().to_str().unwrap()).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(CONFIG_KEY)));
    std::fs::write(root.join(CONFIG_KEY), f.keys.config.to_str().unwrap()).unwrap();
    std::fs::write(root.join(KEY_KEY), "/").unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(KEY_KEY)));
}

/// **No key names another's file or the adopt's run folder** (Spec section
/// 4): root removes the key and its request and replaces the config, so a
/// binary named by either, or a config or key named `.gate-adopt`, would
/// have root remove or replace it. Perturbation: drop either check, and a
/// case reads.
#[test]
fn the_keys_name_none_of_each_others_files() {
    let f = ready("keys-overlap");
    let root = f.base.join("root");
    std::fs::create_dir(&root).unwrap();
    f.write_keys(&root);
    let binary = f.keys.binary.to_str().unwrap();
    std::fs::write(root.join(CONFIG_KEY), binary).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(BINARY_KEY)));
    f.write_keys(&root);
    std::fs::write(root.join(KEY_KEY), binary).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(BINARY_KEY)));
    // Inside the run folder, which an adopt removes whole: the key, or the
    // binary.
    let inside = f.base.join("etc").join(RUN_FOLDER);
    f.write_keys(&root);
    std::fs::write(
        root.join(KEY_KEY),
        inside.join("gate.key").to_str().unwrap(),
    )
    .unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(KEY_KEY)));
    f.write_keys(&root);
    std::fs::write(
        root.join(BINARY_KEY),
        inside.join("gate-con").to_str().unwrap(),
    )
    .unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(BINARY_KEY)));
    f.write_keys(&root);
    let run = f.base.join("etc").join(RUN_FOLDER);
    std::fs::write(root.join(CONFIG_KEY), run.to_str().unwrap()).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(CONFIG_KEY)));
    f.write_keys(&root);
    let run = f.base.join("keys").join(RUN_FOLDER);
    std::fs::write(root.join(KEY_KEY), run.to_str().unwrap()).unwrap();
    assert_eq!(read_keys(&root), Err(config_invalid(KEY_KEY)));
}

/// **Each key is spelled one way, and no key names another's temporary
/// file** (Spec section 4): a trailing `/`, or a `.` or `..` component,
/// refuses the key, since the names are compared as spelled; a key or a
/// binary naming the config's or the request's `.<name>.partial` refuses
/// the key that file follows from. Perturbation: drop the spelling check,
/// or the temporary names, and a case reads.
#[test]
fn the_keys_are_spelled_one_way_and_name_no_temporary_file() {
    let f = ready("keys-spelled");
    let root = f.base.join("root");
    std::fs::create_dir(&root).unwrap();
    let key = f.keys.key.to_str().unwrap().to_string();
    let etc = f.base.join("etc");
    let keys = f.base.join("keys");
    for (name, value) in [
        (KEY_KEY, format!("{key}/")),
        (KEY_KEY, format!("{}/./gate.key", keys.display())),
        (BINARY_KEY, format!("{}/../bin/gate-con", etc.display())),
    ] {
        f.write_keys(&root);
        std::fs::write(root.join(name), &value).unwrap();
        assert_eq!(read_keys(&root), Err(config_invalid(name)), "{value}");
    }
    let config_partial = etc.join(".gate-con.toml.partial");
    let request_partial = keys.join(".gate.key.request.partial");
    for (name, value, refused) in [
        (KEY_KEY, &config_partial, CONFIG_KEY),
        (CONFIG_KEY, &request_partial, CONFIG_KEY),
        (BINARY_KEY, &config_partial, BINARY_KEY),
        (BINARY_KEY, &request_partial, BINARY_KEY),
    ] {
        f.write_keys(&root);
        std::fs::write(root.join(name), value.to_str().unwrap()).unwrap();
        assert_eq!(
            read_keys(&root),
            Err(config_invalid(refused)),
            "{name} {}",
            value.display()
        );
    }
    f.write_keys(&root);
    assert!(read_keys(&root).is_ok());
}

/// **An account that does not resolve refuses `BoundaryUnverified`**, a box
/// the deploy scripts did not lay. Perturbation: default the identity, and
/// this answers an enrollment.
#[test]
fn an_account_that_does_not_resolve_is_refused() {
    assert_eq!(
        account_enrollment("weaver-no-such-account-x", "root"),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
}

/// **Weaver-admin's account is resolved by name too**, the part's one
/// reader (Spec section 4): one that does not resolve refuses
/// `BoundaryUnverified`. Root, which every box resolves with its own group
/// as its primary, stands as both accounts in the control. Perturbation:
/// default the reader's uid, and the first answers an enrollment.
#[test]
fn a_reader_that_does_not_resolve_is_refused() {
    assert_eq!(
        account_enrollment("root", "weaver-no-such-reader-x"),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert_eq!(account_enrollment("root", "root").unwrap().reader_uid, 0);
}

// ---- gate-request ----

/// **`gate-request` removes a request no adopt took, runs the command with
/// an empty environment, and keeps its line beside the key** (Spec section
/// 4, steps 2 to 5): `root:<gate-con's group> 0640`, the line as printed,
/// and the answer names the PEM. Perturbation: skip step 2, and the stub
/// refuses the standing key; keep the PEM rather than the line, or another
/// mode, and an assertion fails.
#[test]
fn a_request_replaces_a_stale_one_and_keeps_its_line() {
    let f = ready("request");
    f.requested();
    let answered = request(&f.keys, &f.who);
    assert_eq!(
        answered,
        Ok(LifecycleAnswer::GateRequest {
            request: PEM.to_string()
        })
    );
    let kept = f.keys.request();
    assert_eq!(
        std::fs::read_to_string(&kept).unwrap(),
        format!("{REQUEST_LINE}\n")
    );
    let metadata = std::fs::metadata(&kept).unwrap();
    assert_eq!(metadata.mode() & 0o7777, 0o640);
    assert_eq!(metadata.gid(), f.who.account_gid);
    assert!(f.keys.key.exists(), "the stub's key stands");
    let witnessed = f.witnessed();
    assert!(
        witnessed.contains(&format!(
            "request --key-file {} --group root HOME=unset",
            f.keys.key.display()
        )),
        "{witnessed}"
    );
}

/// **Admin gives the key to gate-con's group, and the command does not**
/// (Spec section 4, step 3): the program that also opens the network then
/// needs no right to change a file's owner. The key is left in another group
/// by the command here, one that the suite's account holds. Perturbation:
/// leave the group as the command made it.
#[test]
fn admin_gives_the_key_to_the_connectors_group() {
    let mut f = ready("request-group");
    let own = nix::unistd::getegid();
    let other = nix::unistd::getgroups().unwrap();
    let other = other.into_iter().find(|group| *group != own);
    f.who.account_gid = other
        .expect("the suite's account holds a second group")
        .as_raw();
    let answered = request(&f.keys, &f.who);
    assert!(answered.is_ok(), "{answered:?}");
    let key = std::fs::metadata(&f.keys.key).unwrap();
    assert_eq!(key.gid(), f.who.account_gid);
}

/// **A key that is a link is refused, and what it names keeps its group**.
/// Perturbation: follow it.
#[test]
fn a_key_that_is_a_link_is_given_to_nobody() {
    let f = ready("request-link");
    let folder = std::fs::File::open(f.keys.key.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&f.witness, &f.keys.key).unwrap();
    std::fs::write(&f.witness, "").unwrap();
    let gid = nix::unistd::getegid().as_raw();
    let name = Path::new(f.keys.key.file_name().unwrap());
    let refused = hand_key_to_group(&folder.into(), name, gid).unwrap_err();
    assert!(
        refused.contains("cannot be given to gate-con's group"),
        "{refused}"
    );
}

/// **An enrolled agent is refused, and nothing is touched** (Spec section
/// 4, step 1): the command never runs and a key that stands stays.
/// Perturbation: check the config after step 2, and the key is gone.
#[test]
fn a_request_refuses_an_enrolled_agent() {
    let f = ready("request-enrolled");
    f.requested();
    std::fs::write(&f.keys.config, "server = 1\n").unwrap();
    assert_eq!(
        request(&f.keys, &f.who),
        Err(LifecycleRefusal::GateEnrolled)
    );
    assert_eq!(f.witnessed(), "");
    assert_eq!(std::fs::read(&f.keys.key).unwrap(), b"key");
}

/// **A command that ends otherwise refuses `GateRefused` `request` with its
/// exit and its reason, and a key it left is removed** (Spec section 4,
/// step 3). Perturbation: leave the key, or drop the stderr reason, and an
/// assertion fails.
#[test]
fn a_failed_request_names_its_exit_and_reason_and_leaves_no_key() {
    let f = fixture(
        "request-fails",
        r#": > "$key"
printf 'gate-con request: the group does not resolve\n' >&2
printf '{"event":"usage"}\n'
exit 2"#,
        ADOPT_OK,
    );
    assert_eq!(
        request(&f.keys, &f.who),
        Err(gate_refused(
            GateCause::Request,
            Some(2),
            Some("gate-con request: the group does not resolve")
        ))
    );
    assert!(!f.keys.key.exists());
    assert!(!f.keys.request().exists());
}

/// **A key or request that cannot be removed refuses `GateRefused`
/// `request`, and nothing runs** (Spec section 4, step 2): here a folder
/// holds the key's name. Perturbation: give the removal another cause,
/// and the cause reads otherwise.
#[test]
fn a_key_that_cannot_be_removed_refuses_before_the_command() {
    let f = ready("request-unremovable");
    std::fs::create_dir(&f.keys.key).unwrap();
    std::fs::write(f.keys.key.join("x"), b"x").unwrap();
    let answered = request(&f.keys, &f.who);
    assert_eq!(
        cause_of(&answered),
        Some(GateCause::Request),
        "{answered:?}"
    );
    assert_eq!(f.witnessed(), "");
    assert!(f.keys.key.join("x").exists());
}

/// **A command that does not end within its bound is killed and refused
/// `GateRefused` `command`, its key removed** (Spec section 4).
/// Perturbation: wait without a deadline, and this test hangs.
#[test]
fn a_request_past_its_bound_is_killed() {
    let mut f = fixture(
        "request-bound",
        r#": > "$key"
while :; do :; done"#,
        ADOPT_OK,
    );
    f.who.bound = Duration::from_millis(300);
    let started = std::time::Instant::now();
    let answered = request(&f.keys, &f.who);
    assert_eq!(
        cause_of(&answered),
        Some(GateCause::Command),
        "{answered:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(!f.keys.key.exists());
}

/// **A command writing past 16 KiB on its standard output is killed and
/// refused `command`** (Spec section 4). Perturbation: drop the cap, and
/// this reads a request.
#[test]
fn a_request_writing_past_its_bound_is_refused() {
    let f = fixture(
        "request-output",
        r#": > "$key"
i=0; while [ $i -lt 2000 ]; do printf '0123456789'; i=$((i+1)); done
printf '\n%s\n' '@LINE@'
exit 0"#,
        ADOPT_OK,
    );
    let answered = request(&f.keys, &f.who);
    assert_eq!(
        cause_of(&answered),
        Some(GateCause::Command),
        "{answered:?}"
    );
}

/// **The group's leader is held unreaped until its pipes close** (Spec
/// section 4, the bound's kill by the group's id): the stub's leader ends at
/// once while a member of its group holds the output open across several of
/// the reader's turns, then reads the leader's state and prints the line.
/// The leader reads a zombie, the line is read, and the command answers.
/// Perturbations: drop WNOWAIT, and the leader is reaped, `child.wait`
/// fails and the request is refused; reap with `try_wait` instead, and the
/// member reads the leader gone.
#[test]
fn the_groups_leader_is_held_until_its_pipes_close() {
    let f = fixture(
        "request-leader",
        r#": > "$key"
leader=$$
(
  n=0
  while [ $n -lt 2000 ]; do
    s=gone; read -r _ _ s _ 2>/dev/null < "/proc/$leader/stat" || s=gone
    [ "$s" = Z ] || [ "$s" = gone ] && break
    n=$((n+1))
  done
  j=0; while [ $j -lt 40000 ]; do j=$((j+1)); done
  s=gone; read -r _ _ s _ 2>/dev/null < "/proc/$leader/stat" || s=gone
  printf '%s
' "$s" > '@W@.leader'
  printf '%s
' '@LINE@'
) &
exit 0"#,
        ADOPT_OK,
    );
    let answered = request(&f.keys, &f.who);
    assert_eq!(
        answered,
        Ok(LifecycleAnswer::GateRequest {
            request: PEM.to_string()
        })
    );
    assert_eq!(
        std::fs::read_to_string(format!("{}.leader", f.witness.display())).unwrap(),
        "Z\n",
        "the leader stayed unreaped while its group held the output"
    );
}

/// **The binary run is the binary judged** (Spec section 4): a key spelled
/// through a linked folder is resolved once, and the resolved path is what
/// both commands run, never the spelling. The stub records the path it was
/// run by (`$0`). Perturbation: run the key's spelling, and the stub names
/// the link.
#[test]
fn the_binary_run_is_the_resolved_path_judged() {
    let mut f = ready("binary-resolved");
    let via = f.base.join("via");
    std::os::unix::fs::symlink(f.base.join("bin"), &via).unwrap();
    let real = f.keys.binary.clone();
    f.keys.binary = via.join("gate-con");
    let script = std::fs::read_to_string(&real).unwrap().replacen(
        "#!/bin/sh\n",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$0\" >> '{}.run'\n",
            f.witness.display()
        ),
        1,
    );
    std::fs::remove_file(&real).unwrap();
    crate::test_isolation::write_executable(&real, script, 0o755);
    assert_eq!(
        request(&f.keys, &f.who),
        Ok(LifecycleAnswer::GateRequest {
            request: PEM.to_string()
        })
    );
    assert!(adopt_default(&f).is_ok());
    let resolved = std::fs::canonicalize(&real).unwrap();
    assert_eq!(
        std::fs::read_to_string(format!("{}.run", f.witness.display())).unwrap(),
        format!("{0}\n{0}\n", resolved.display()),
        "both commands ran the resolved path"
    );
}

/// **An end seen at or past the deadline is refused** (Spec section 4, the
/// command's bound): the pass reads the clock before it takes an end, so an
/// end observed late is the bound passed, never a run. A command that ends
/// at once under a bound of zero is refused every time. Perturbation: take
/// the end before reading the clock, and the late end is taken.
#[test]
fn an_end_seen_past_the_deadline_is_refused() {
    let now = std::time::Instant::now();
    let later = now + Duration::from_millis(1);
    assert_eq!(pass_verdict(true, later, now), Pass::Late);
    assert_eq!(pass_verdict(true, now, now), Pass::Late);
    assert_eq!(pass_verdict(false, later, now), Pass::Late);
    assert_eq!(pass_verdict(true, now, later), Pass::Ended);
    assert_eq!(pass_verdict(false, now, later), Pass::Again);
    let f = ready("bound-zero");
    for _ in 0..5 {
        let mut command = std::process::Command::new(&f.keys.binary);
        command.arg("probe");
        assert!(matches!(
            run_bounded(command, Duration::ZERO),
            Err(NotRan::Bound(_))
        ));
    }
}

/// **The gate socket's path is written as TOML writes a string** (Spec
/// section 4, the adopt's step 5): an ordinary path and one holding U+007F,
/// which TOML wants escaped and a JSON encoder leaves bare, each parse back
/// equal, and an adopt naming the second lays its config. Perturbation:
/// encode with `serde_json`, and the second does not parse and the adopt is
/// refused `config`.
#[test]
fn the_gate_socket_is_written_as_a_toml_string() {
    for path in [
        "/run/weaver/alpha/gate/gate.sock",
        "/run/weaver/al\u{7f}pha/gate.sock",
    ] {
        let text = format!("gate_socket = {}\n", toml_string(path));
        let parsed = text
            .parse::<toml::Table>()
            .unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(parsed["gate_socket"].as_str(), Some(path), "{text}");
    }
    let f = ready("socket-escaped");
    f.requested();
    let socket = "/run/weaver/al\u{7f}pha/gate.sock";
    let adopted = adopt(
        &f.keys,
        &f.who,
        ANSWER.as_bytes(),
        Path::new(socket),
        AfterCommit::REAL,
    );
    assert!(adopted.is_ok(), "{adopted:?}");
    let laid = std::fs::read_to_string(&f.keys.config).unwrap();
    let parsed = laid.parse::<toml::Table>().unwrap();
    assert_eq!(parsed["gate_socket"].as_str(), Some(socket));
}

/// **The run folder is 0700 whatever the umask** (Spec section 4, the
/// adopt's step 3): under a umask of 0100 the folder's creation alone
/// leaves it 0600, which neither this process (unless root) nor the
/// account can traverse; its mode is set through its descriptor. The stub
/// records the folder's mode as the account met it, so the case holds as
/// root too, whom a 0600 folder does not stop (#705's review, second
/// round). Run in a child of its own, since a umask is process-wide.
/// Perturbation: drop the `fchmod`, and the adopt is refused, or as root
/// the mode reads 600.
#[test]
fn the_run_folder_is_0700_whatever_the_umask() {
    if crate::test_isolation::isolated!(the_run_folder_is_0700_whatever_the_umask) {
        return;
    }
    let f = fixture(
        "run-folder-umask",
        REQUEST_OK,
        &format!("stat -c %a \"${{answer%/*}}\" > '@W@.mode'\n{ADOPT_OK}"),
    );
    f.requested();
    nix::sys::stat::umask(Mode::from_bits_truncate(0o100));
    let adopted = adopt_default(&f);
    assert!(adopted.is_ok(), "{adopted:?}");
    assert_eq!(
        std::fs::read_to_string(format!("{}.answer", f.witness.display())).unwrap(),
        format!("{ANSWER}\n"),
        "the account read the run folder"
    );
    assert_eq!(
        std::fs::read_to_string(format!("{}.mode", f.witness.display())).unwrap(),
        "700\n",
        "the run folder's mode as the account met it"
    );
}

/// Whether this process is root, **which a test that asks for an account that is
/// not says on the terminal**: written to the descriptor, past the harness's
/// capture, since a test that returns early otherwise reads as one that passed.
fn left_out_as_root(test: &str) -> bool {
    use std::io::Write as _;
    let root = nix::unistd::geteuid().is_root();
    if root {
        let _ = writeln!(
            std::io::stderr(),
            "NOT RUN as root: gate_con::tests::{test}"
        );
    }
    root
}

/// **The adopt's command runs under no new privileges** (Spec section 4,
/// the adopt's step 3): a probe reading `NoNewPrivs` from its own status
/// reads 1 under the account's pre-exec, and the control, run without it
/// from this process, reads 0. Perturbation: drop the `prctl`, and the probe
/// reads 0.
#[test]
fn the_adopts_command_runs_under_no_new_privileges() {
    if left_out_as_root("the_adopts_command_runs_under_no_new_privileges") {
        return;
    }
    let f = ready("no-new-privs");
    let probe = f.base.join("bin").join("probe");
    crate::test_isolation::write_executable(
        &probe,
        "#!/bin/sh\nwhile IFS= read -r line; do\n  case $line in NoNewPrivs:*) printf '%s\\n' \"${line##*[!0-9]}\" ;; esac\ndone < /proc/self/status\nexit 0\n",
        0o755,
    );
    let read = |account: bool| {
        let mut command = std::process::Command::new(&probe);
        if account {
            as_account(&mut command, &f.who);
        }
        let ran = run_bounded(command, Duration::from_secs(5)).unwrap();
        assert_eq!(ran.exit, Some(0));
        String::from_utf8(ran.stdout).unwrap()
    };
    // A runner that already holds the flag (a sandbox, a unit with
    // NoNewPrivileges=) hands it to every child, so the control cannot read
    // unset there and the test cannot tell the pre-exec's call apart.
    if read(false) != "0\n" {
        eprintln!("SKIP: this test process already holds no_new_privs");
        return;
    }
    assert_eq!(read(true), "1\n", "the account's command runs with it set");
}

/// **The request's command runs under no new privileges too**, though it runs
/// as root (`weaver-admin-Spec` section 12.3): the stub writes its own status
/// line. Perturbation: drop the call in `request`, and it reads 0.
#[test]
fn the_requests_command_runs_under_no_new_privileges() {
    let own = std::fs::read_to_string("/proc/self/status").unwrap();
    if own.contains("NoNewPrivs:\t1") {
        eprintln!("SKIP: this test process already holds no_new_privs");
        return;
    }
    let status = "/usr/bin/grep NoNewPrivs /proc/self/status >> '@W@'\nexit 1";
    let f = fixture("request-nnp", status, "exit 1");
    assert!(
        request(&f.keys, &f.who).is_err(),
        "the stub makes no request"
    );
    assert!(
        f.witnessed().contains("NoNewPrivs:\t1"),
        "{}",
        f.witnessed()
    );
}

/// **The binary is judged as the organ binaries are, and the folders as the
/// install's** (Spec section 4): a binary or a folder its group may write,
/// or a folder that does not stand, refuses `BoundaryUnverified`, nothing
/// runs and no folder is made. Perturbation: drop either judgment, and the
/// stub runs.
#[test]
fn the_binary_and_the_folders_are_judged_before_anything_runs() {
    let f = ready("request-judged");
    mode(&f.keys.binary, 0o775);
    assert_eq!(
        request(&f.keys, &f.who),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    mode(&f.keys.binary, 0o755);
    mode(&f.base.join("bin"), 0o775);
    assert_eq!(
        request(&f.keys, &f.who),
        Err(LifecycleRefusal::BoundaryUnverified),
        "the binary's folder its group may write"
    );
    mode(&f.base.join("bin"), 0o755);
    mode(&f.base.join("keys"), 0o775);
    assert_eq!(
        request(&f.keys, &f.who),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    mode(&f.base.join("keys"), 0o750);
    std::fs::remove_dir(f.base.join("etc")).unwrap();
    assert_eq!(
        request(&f.keys, &f.who),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert!(!f.base.join("etc").exists(), "no folder is made");
    assert_eq!(f.witnessed(), "");
}

/// **The config's and the key's folders are judged by gate-con's own
/// rule**, open to no other (Spec section 4), so the root program never lays
/// a config gate-con then refuses to start on: a folder others may read or
/// pass through refuses `BoundaryUnverified`, and nothing runs, while one
/// its group may read and pass through is taken. Perturbation: judge
/// `0o022` alone, and the 0755 folder is taken.
#[test]
fn a_folder_open_to_others_is_refused_as_gate_con_refuses_it() {
    for (folder, at) in [("keys", 0o755), ("keys", 0o751), ("etc", 0o754)] {
        let f = ready(&format!("folder-{folder}-{at:o}"));
        mode(&f.base.join(folder), at);
        assert_eq!(
            request(&f.keys, &f.who),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{folder} {at:o}"
        );
        assert_eq!(f.witnessed(), "", "{folder} {at:o}");
    }
    let f = ready("folder-group");
    assert!(request(&f.keys, &f.who).is_ok(), "0750 is taken");
}

/// **A part folder admits weaver-admin's one `r-x` entry and no other**
/// (Spec section 4, the operator's ruling of 2026-11-26, 77 (e)): the
/// entry is taken; another uid's, weaver-admin's at another permission,
/// weaver-admin's beside another's, weaver-admin's twice, or a named
/// group's refuses
/// `BoundaryUnverified`, and nothing runs. Perturbation: drop the uid's
/// test, the permission's, the duplicate's or the named group's refusal,
/// and a case runs.
#[test]
fn a_folder_admits_weaver_admins_one_entry_and_no_other() {
    let f = ready("reader-entry");
    let keys = f.base.join("keys");
    let reader = f.who.reader_uid;
    let other = reader - 1;
    // The kernel keeps a list sorted by tag: named users after the owner,
    // named groups after the owning group.
    let with = |users: &[(u16, u32)], groups: &[(u16, u32)]| {
        let mut list = vec![(USER_OBJ, 7, UNDEFINED)];
        list.extend(users.iter().map(|&(perm, id)| (USER, perm, id)));
        list.push((GROUP_OBJ, 5, UNDEFINED));
        list.extend(groups.iter().map(|&(perm, id)| (GROUP, perm, id)));
        list.extend([(MASK, 5, UNDEFINED), (OTHER, 0, UNDEFINED)]);
        list
    };
    set_list(&keys, ACCESS, &with(&[(5, reader)], &[]));
    assert_eq!(std::fs::metadata(&keys).unwrap().mode() & 0o7777, 0o750);
    assert!(
        request(&f.keys, &f.who).is_ok(),
        "weaver-admin's one r-x is taken"
    );
    for (what, list) in [
        ("another uid", with(&[(5, other)], &[])),
        ("weaver-admin at r--", with(&[(4, reader)], &[])),
        (
            "weaver-admin beside another",
            with(&[(5, other), (5, reader)], &[]),
        ),
        ("weaver-admin twice", with(&[(5, reader), (5, reader)], &[])),
        ("a named group", with(&[(5, reader)], &[(5, reader)])),
    ] {
        set_list(&keys, ACCESS, &list);
        assert_eq!(
            request(&f.keys, &f.who),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{what}"
        );
    }
    assert_eq!(f.witnessed().lines().count(), 1, "only the control ran");
}

/// **No default list on a part folder or any folder above it** (Spec
/// section 4), so nothing laid there inherits an entry: one on the key's
/// folder, or on the folder above it, refuses `BoundaryUnverified` and
/// nothing runs. Perturbation: drop either look, and its case runs.
#[test]
fn a_default_list_on_the_folder_or_above_is_refused() {
    let f = ready("default-list");
    let list = [
        (USER_OBJ, 7, UNDEFINED),
        (GROUP_OBJ, 5, UNDEFINED),
        (OTHER, 0, UNDEFINED),
    ];
    for at in [f.base.join("keys"), f.base.to_path_buf()] {
        set_list(&at, DEFAULT, &list);
        assert_eq!(
            request(&f.keys, &f.who),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{}",
            at.display()
        );
        remove_list(&at, DEFAULT);
    }
    assert!(request(&f.keys, &f.who).is_ok(), "the control");
    assert_eq!(f.witnessed().lines().count(), 1, "only the control ran");
}

/// **The adopt lays the config with weaver-admin's one `r--` entry, and
/// the key and the kept request carry none** (Spec section 4, 77 (c) and
/// (e)): the config's list is exactly the owner's, weaver-admin's, the
/// group's, the mask's and others', its mode still 0640. Perturbation: lay
/// the config with no entry, or the request with one, and an assertion
/// fails.
#[test]
fn the_config_carries_weaver_admins_one_entry_and_the_key_none() {
    let f = ready("config-entry");
    request(&f.keys, &f.who).unwrap();
    assert_eq!(read_list(&f.keys.request()), None, "the kept request");
    assert_eq!(read_list(&f.keys.key), None, "the key");
    adopt_default(&f).unwrap();
    assert_eq!(
        read_list(&f.keys.config),
        Some(vec![
            (USER_OBJ, 6, UNDEFINED),
            (USER, 4, f.who.reader_uid),
            (GROUP_OBJ, 4, UNDEFINED),
            (MASK, 4, UNDEFINED),
            (OTHER, 0, UNDEFINED),
        ])
    );
    assert_eq!(
        std::fs::metadata(&f.keys.config).unwrap().mode() & 0o7777,
        0o640
    );
    assert_eq!(read_list(&f.keys.key), None, "the key after the adopt");
}

/// **The folders are of a group gate-con's account holds**, since open to
/// no other it passes them by that group alone (Spec section 4): a folder
/// whose group the account does not hold refuses `BoundaryUnverified` and
/// nothing runs. Perturbation: drop the group's judgment, and the request
/// runs.
#[test]
fn a_folder_of_a_group_the_account_does_not_hold_is_refused() {
    let mut f = ready("folder-not-held");
    f.who.account_groups = vec![f.who.account_gid.wrapping_add(1)];
    assert_eq!(
        request(&f.keys, &f.who),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    assert_eq!(f.witnessed(), "");
}

/// **Every folder above the binary and the folders is held closed** (Spec
/// section 4, section 9's walk): one its group may write refuses
/// `BoundaryUnverified`, and nothing runs. Perturbation: drop either walk,
/// and its case runs.
#[test]
fn a_folder_above_them_open_to_writing_is_refused() {
    let f = ready("above-open");
    for (up, rel) in [("upb", "bin"), ("upk", "keys")] {
        std::fs::create_dir(f.base.join(up)).unwrap();
        std::fs::rename(f.base.join(rel), f.base.join(up).join(rel)).unwrap();
    }
    let keys = Keys {
        binary: f.base.join("upb/bin/gate-con"),
        config: f.keys.config.clone(),
        key: f.base.join("upk/keys/gate.key"),
    };
    assert!(request(&keys, &f.who).is_ok(), "the control: held closed");
    for up in ["upb", "upk"] {
        mode(&f.base.join(up), 0o775);
        assert_eq!(
            request(&keys, &f.who),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{up} its group may write"
        );
        mode(&f.base.join(up), 0o755);
    }
    assert_eq!(f.witnessed().lines().count(), 1, "only the control ran");
}

// ---- the answer ----

/// **The answer is judged as a frame at 64 KiB, then as one JSON object**,
/// and its members are not (Spec section 4, the adopt's step 1).
/// Perturbation: read at the loop's bound, or drop the object check, and a
/// case reads.
#[test]
fn the_answer_is_one_json_object_within_its_bound() {
    assert_eq!(
        read_answer(&frame(ANSWER.as_bytes())[..]),
        Ok(ANSWER.as_bytes().to_vec())
    );
    assert_eq!(
        read_answer(&frame(br#"{"anything":[1,2]}"#)[..]),
        Ok(br#"{"anything":[1,2]}"#.to_vec()),
        "the members are not judged"
    );
    let big = format!("{{\"a\":\"{}\"}}", "x".repeat(65_536));
    assert_eq!(
        cause_of(&read_answer(&frame(big.as_bytes())[..])),
        Some(GateCause::Frame)
    );
    let mut wrong = frame(ANSWER.as_bytes());
    *wrong.last_mut().unwrap() = b']';
    assert_eq!(cause_of(&read_answer(&wrong[..])), Some(GateCause::Digest));
    for bytes in [
        &b"[1,2]"[..],
        b"{\"a\":1} {}",
        b"{\"a\":\"\0\"}",
        b"not json",
    ] {
        assert_eq!(
            cause_of(&read_answer(&frame(bytes)[..])),
            Some(GateCause::Encoding),
            "{bytes:?}"
        );
    }
    assert_eq!(cause_of(&read_answer(&b"{}"[..])), Some(GateCause::Frame));
}

// ---- gate-adopt ----

/// **An adopt runs `gate-con adopt` over the answer and the kept request,
/// then lays its config with `gate_socket` appended**, `root:<gate-con's
/// group> 0640`, removes the kept request and its private folder, and
/// answers `GateAdopted` with the config's sha256 (Spec section 4, steps 3
/// to 6). Perturbation: drop the append, the request's removal, the run
/// folder's removal, or set another mode, and an assertion fails.
#[test]
fn an_adopt_lays_the_config_with_the_gate_socket_appended() {
    let f = ready("adopt");
    f.requested();
    let adopted = adopt_default(&f).unwrap();
    let laid = std::fs::read(&f.keys.config).unwrap();
    let expected = format!("{WRITTEN}gate_socket = \"{SOCKET}\"\n");
    assert_eq!(String::from_utf8(laid.clone()).unwrap(), expected);
    let sha256 = crate::loop_folder::hex_digest(&laid);
    assert_eq!(
        adopted.answer,
        LifecycleAnswer::GateAdopted {
            agent: "alpha".into(),
            agent_id: "a-1".into(),
            sha256: sha256.clone(),
        }
    );
    assert_eq!(adopted.laid, (sha256, laid.len() as u64));
    assert!(adopted.after.is_empty(), "{:?}", adopted.after);
    let metadata = std::fs::metadata(&f.keys.config).unwrap();
    assert_eq!(metadata.mode() & 0o7777, 0o640);
    assert_eq!(metadata.gid(), f.who.account_gid);
    assert!(!f.keys.request().exists(), "the kept request is removed");
    assert!(f.keys.key.exists(), "the key stays");
    assert!(!f.base.join("etc").join(RUN_FOLDER).exists());
    assert_eq!(
        std::fs::read_to_string(format!("{}.answer", f.witness.display())).unwrap(),
        format!("{ANSWER}\n"),
        "the answer crossed untouched"
    );
    assert_eq!(
        std::fs::read_to_string(format!("{}.request", f.witness.display())).unwrap(),
        format!("{REQUEST_LINE}\n")
    );
    assert!(f.witnessed().contains("HOME=unset"), "{}", f.witnessed());
}

/// **An adopt refuses an enrolled agent, and one with no request standing**
/// (Spec section 4, the adopt's step 2), the command never run.
/// Perturbation: drop either check, and the stub runs.
#[test]
fn an_adopt_reads_the_enrollments_state_first() {
    let f = ready("adopt-state");
    assert_eq!(
        adopt_default(&f).map(|a| a.answer),
        Err(LifecycleRefusal::GateNotRequested)
    );
    std::fs::write(&f.keys.key, b"key").unwrap();
    assert_eq!(
        adopt_default(&f).map(|a| a.answer),
        Err(LifecycleRefusal::GateNotRequested),
        "a key with no request"
    );
    std::fs::remove_file(&f.keys.key).unwrap();
    std::fs::write(f.keys.request(), REQUEST_LINE).unwrap();
    assert_eq!(
        adopt_default(&f).map(|a| a.answer),
        Err(LifecycleRefusal::GateNotRequested),
        "a request with no key"
    );
    f.requested();
    std::fs::write(&f.keys.config, "server = 1\n").unwrap();
    assert_eq!(
        adopt_default(&f).map(|a| a.answer),
        Err(LifecycleRefusal::GateEnrolled)
    );
    assert_eq!(f.witnessed(), "");
}

/// **Gate-con's refusal of the answer is `GateRefused` `answer` naming its
/// reason, and leaves the key and the request for a retry** (Spec section
/// 4, step 3, and the refusal paragraph). Perturbation: remove the request
/// on a refusal, or drop the reason, and an assertion fails.
#[test]
fn a_refused_answer_names_gate_cons_reason_and_lays_nothing() {
    let f = fixture(
        "adopt-refused",
        REQUEST_OK,
        r#"printf '%s\n' '{"event":"refused","reason":"key_mismatch"}'
exit 4"#,
    );
    f.requested();
    assert_eq!(
        adopt_default(&f).map(|a| a.answer),
        Err(gate_refused(
            GateCause::Answer,
            Some(4),
            Some("key_mismatch")
        ))
    );
    assert!(!f.keys.config.exists());
    assert!(f.keys.key.exists() && f.keys.request().exists());
    assert!(!f.base.join("etc").join(RUN_FOLDER).exists());
}

/// **Any other end is `GateRefused` `adopt`, with its exit and its reason**
/// (Spec section 4, step 3). Perturbation: read exit 1 as a refusal of the
/// answer, and this answers `answer`.
#[test]
fn an_adopt_ending_otherwise_is_refused_adopt() {
    let f = fixture(
        "adopt-fault",
        REQUEST_OK,
        r#"printf 'gate-con adopt: the request does not read\n' >&2
printf '{"event":"fault"}\n'
exit 1"#,
    );
    f.requested();
    assert_eq!(
        adopt_default(&f).map(|a| a.answer),
        Err(gate_refused(
            GateCause::Adopt,
            Some(1),
            Some("gate-con adopt: the request does not read")
        ))
    );
    assert!(!f.keys.config.exists());
}

/// **The config gate-con wrote is judged before anything is laid** (Spec
/// section 4, step 4): one naming `gate_socket`, bare or quoted, an empty
/// one, one with no final newline, and none at all each refuse
/// `GateRefused` `config`. Perturbation: drop a check, and that case lays
/// a config.
#[test]
fn the_config_written_is_judged() {
    for (tag, write) in [
        (
            "socket",
            r#"printf 'server = 1\n  gate_socket = "/x"\n' > "$out""#,
        ),
        ("quoted", r#"printf '"gate_socket"="/x"\n' > "$out""#),
        ("empty", r#": > "$out""#),
        ("newline", r#"printf 'server = 1' > "$out""#),
        (
            "table",
            r#"printf 'server = 1\n[tls]\ncert = "c"\n' > "$out""#,
        ),
        ("dotted", r#"printf 'gate_socket.x = 1\n' > "$out""#),
        (
            "escaped",
            r#"printf '"gate\\u005fsocket" = "/x"\n' > "$out""#,
        ),
        ("unclosed", r#"printf 'server = """\n' > "$out""#),
        ("absent", ":"),
    ] {
        let f = fixture(
            &format!("adopt-config-{tag}"),
            REQUEST_OK,
            &format!(
                "{write}\nprintf '%s\\n' '{{\"event\":\"adopted\",\"agent\":\"alpha\",\"agent_id\":\"a-1\"}}'\nexit 0"
            ),
        );
        f.requested();
        let answered = adopt_default(&f).map(|a| a.answer);
        assert_eq!(
            cause_of(&answered),
            Some(GateCause::Config),
            "{tag}: {answered:?}"
        );
        assert!(!f.keys.config.exists(), "{tag}");
        assert!(f.keys.request().exists(), "{tag}");
    }
}

/// **The kept request is read within the bound of a command's output**
/// (Spec section 4, the adopt's step 2): one of exactly 16 KiB is handed to
/// the command, and one a byte past it refuses `GateNotRequested`, the
/// command never run. Perturbation: drop the bound's check, and the longer
/// one is adopted.
#[test]
fn a_kept_request_past_its_bound_is_refused() {
    for (tag, length, refused) in [
        ("at", OUTPUT_BOUND, false),
        ("past", OUTPUT_BOUND + 1, true),
    ] {
        let f = ready(&format!("adopt-kept-{tag}"));
        f.requested();
        let mut kept = format!("{REQUEST_LINE}\n").into_bytes();
        kept.resize(length, b'x');
        std::fs::write(f.keys.request(), &kept).unwrap();
        let answered = adopt_default(&f).map(|a| a.answer);
        if refused {
            assert_eq!(answered, Err(LifecycleRefusal::GateNotRequested), "{tag}");
            assert!(!f.witnessed().contains("adopt"), "{tag}: the command ran");
            assert!(!f.keys.config.exists(), "{tag}");
        } else {
            assert!(answered.is_ok(), "{tag}: {answered:?}");
        }
    }
}

/// **The config gate-con writes is read within its bound** (Spec section 4,
/// the adopt's step 4): one of exactly 64 KiB is laid, and one a byte past
/// it refuses `config` and lays nothing. Perturbation: drop the bound's
/// check, and the longer one is laid.
#[test]
fn a_config_past_its_bound_is_refused() {
    let head = "server = 1\n#";
    for (tag, length, refused) in [
        ("at", CONFIG_BOUND as usize, false),
        ("past", CONFIG_BOUND as usize + 1, true),
    ] {
        let width = length - head.len() - 1;
        let f = fixture(
            &format!("adopt-config-bound-{tag}"),
            REQUEST_OK,
            &format!(
                "printf 'server = 1\\n#%0{width}d\\n' 0 > \"$out\"\nprintf '%s\\n' '{{\"event\":\"adopted\",\"agent\":\"alpha\",\"agent_id\":\"a-1\"}}'\nexit 0"
            ),
        );
        f.requested();
        let answered = adopt_default(&f).map(|a| a.answer);
        if refused {
            assert_eq!(
                cause_of(&answered),
                Some(GateCause::Config),
                "{tag}: {answered:?}"
            );
            assert!(!f.keys.config.exists(), "{tag}");
        } else {
            assert!(answered.is_ok(), "{tag}: {answered:?}");
            assert!(f.keys.config.exists(), "{tag}");
        }
    }
}

/// **A laying that fails before its rename refuses `GateRefused` `laying`,
/// lays no config and leaves the request** (Spec section 4, step 5): here a
/// directory squats the temporary file's name. Perturbation: answer
/// adopted past a failed laying, and this reads a config.
#[test]
fn a_laying_that_fails_before_its_rename_is_refused() {
    let f = ready("adopt-laying");
    f.requested();
    let squat = f.base.join("etc").join(".gate-con.toml.partial");
    std::fs::create_dir(&squat).unwrap();
    std::fs::write(squat.join("x"), b"x").unwrap();
    let answered = adopt_default(&f).map(|a| a.answer);
    assert_eq!(cause_of(&answered), Some(GateCause::Laying), "{answered:?}");
    assert!(!f.keys.config.exists());
    assert!(f.keys.request().exists());
}

/// **From the rename on the adopt is committed** (Spec section 4, steps 5
/// and 6): a folder sync that fails and a request that does not remove
/// refuse nothing, the answer is `GateAdopted`, and each failure is named
/// for the `admin.log` line. Perturbation: refuse on either failure, and
/// this answers a refusal over a config that stands.
#[test]
fn an_adopt_is_committed_at_its_rename() {
    let f = ready("adopt-commit");
    f.requested();
    let failing = AfterCommit {
        sync_folder: |_| Err(std::io::Error::from_raw_os_error(nix::libc::EIO)),
        remove_request: |_, _| Err(Errno::EACCES),
    };
    let adopted = adopt(
        &f.keys,
        &f.who,
        ANSWER.as_bytes(),
        Path::new(SOCKET),
        failing,
    )
    .unwrap();
    assert!(matches!(
        adopted.answer,
        LifecycleAnswer::GateAdopted { .. }
    ));
    assert!(f.keys.config.exists());
    assert_eq!(adopted.after.len(), 2, "{:?}", adopted.after);
    assert!(
        adopted.after[0].contains("did not sync"),
        "{:?}",
        adopted.after
    );
    assert!(
        adopted.after[1].contains("did not remove"),
        "{:?}",
        adopted.after
    );
}

/// **The adopt's command runs as gate-con's account, never as this
/// process**: under no new privileges, and a process that is neither root
/// nor already the account does not run it at all. Perturbation: drop the
/// account's pre-exec, and the stub runs as the suite.
#[test]
fn the_adopts_command_does_not_run_as_another_account() {
    if left_out_as_root("the_adopts_command_does_not_run_as_another_account") {
        return;
    }
    let mut f = ready("adopt-account");
    f.who.account_uid = nix::unistd::geteuid().as_raw() + 1;
    let mut command = std::process::Command::new(&f.keys.binary);
    command.arg("adopt");
    as_account(&mut command, &f.who);
    assert!(matches!(
        run_bounded(command, Duration::from_secs(5)),
        Err(NotRan::Started(_))
    ));
    assert_eq!(f.witnessed(), "");
    // Under the account's own uid it runs, with no new privileges.
    f.who.account_uid = nix::unistd::geteuid().as_raw();
    let mut command = std::process::Command::new(&f.keys.binary);
    command.arg("probe");
    as_account(&mut command, &f.who);
    let ran = run_bounded(command, Duration::from_secs(5)).unwrap();
    assert_eq!(ran.exit, Some(9));
    assert!(f.witnessed().starts_with("probe HOME=unset"));
}

/// **An adopt whose run folder cannot be handed to the account refuses
/// `adopt` and runs nothing**, and leaves no folder behind. Perturbation:
/// ignore the hand-over's failure, and the stub runs.
#[test]
fn an_adopt_that_cannot_hand_its_folder_over_runs_nothing() {
    if left_out_as_root("an_adopt_that_cannot_hand_its_folder_over_runs_nothing") {
        return;
    }
    let mut f = ready("adopt-handover");
    f.requested();
    f.who.account_uid = nix::unistd::geteuid().as_raw() + 1;
    let answered = adopt_default(&f).map(|a| a.answer);
    assert_eq!(cause_of(&answered), Some(GateCause::Adopt), "{answered:?}");
    assert_eq!(f.witnessed(), "");
    assert!(!f.base.join("etc").join(RUN_FOLDER).exists());
}

/// **A stale private folder is removed before the run**, so a killed adopt
/// does not hold the next. Perturbation: make the folder without removing
/// a stale one, and the adopt refuses.
#[test]
fn a_stale_run_folder_is_removed() {
    let f = ready("adopt-stale");
    f.requested();
    let stale = f.base.join("etc").join(RUN_FOLDER);
    std::fs::create_dir(&stale).unwrap();
    std::fs::write(stale.join("config"), b"old").unwrap();
    assert!(adopt_default(&f).is_ok());
    assert!(!stale.exists());
}

/// **A stale run folder that cannot be removed refuses `GateRefused`
/// `adopt` naming it, and nothing runs**: here a file holds the folder's
/// name. Perturbation: drop the removal's result, and the refusal names
/// the folder's making instead.
#[test]
fn a_stale_run_folder_that_cannot_be_removed_is_named() {
    let f = ready("adopt-stale-file");
    f.requested();
    let stale = f.base.join("etc").join(RUN_FOLDER);
    std::fs::write(&stale, b"old").unwrap();
    let answered = adopt_default(&f).map(|a| a.answer);
    let Err(LifecycleRefusal::GateRefused {
        cause: GateCause::Adopt,
        reason: Some(reason),
        ..
    }) = &answered
    else {
        panic!("{answered:?}");
    };
    assert!(reason.contains("stale run folder"), "{reason}");
    assert_eq!(f.witnessed(), "");
    assert_eq!(std::fs::read(&stale).unwrap(), b"old");
    assert!(f.keys.request().exists());
}

/// **A gate socket whose path is not UTF-8 refuses `GateRefused`
/// `laying`, and no config is laid**: its line would name another file.
/// Perturbation: render the path lossily, and a config is laid.
#[test]
fn a_gate_socket_that_is_not_utf8_lays_nothing() {
    use std::os::unix::ffi::OsStrExt;
    let f = ready("adopt-socket-bytes");
    f.requested();
    let socket = Path::new(std::ffi::OsStr::from_bytes(b"/run/g\xff.sock"));
    let answered = adopt(
        &f.keys,
        &f.who,
        ANSWER.as_bytes(),
        socket,
        AfterCommit::REAL,
    )
    .map(|a| a.answer);
    assert_eq!(cause_of(&answered), Some(GateCause::Laying), "{answered:?}");
    assert!(!f.keys.config.exists());
    assert!(f.keys.request().exists());
}
