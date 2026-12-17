use super::*;
use std::os::unix::fs::PermissionsExt;

/// **The loop every one-file row lays**: `default`, at the default cap, so
/// the rows written for the one wire file read the named layout unchanged.
const DEFAULT: &str = "default";
const WIRE_FILE: &str = "default.py";
const CAP_FILE: &str = "default.cap";
const PARTIAL: &str = ".default.py.partial";

fn named() -> Named {
    Named {
        name: DEFAULT.into(),
        max_decodes: DECODES_DEFAULT,
    }
}

fn judge(folder: &Path, owner: u32, group: u32) -> Result<Option<WiresElection>, String> {
    judge_named(folder, owner, group, DEFAULT).map(|judged| judged.map(|judged| judged.election))
}

fn judge_reading(folder: &Path, owner: u32, group: u32) -> Result<Option<Judged>, String> {
    judge_named(folder, owner, group, DEFAULT)
}

fn judge_reading_with(
    folder: &Path,
    owner: u32,
    group: u32,
    opened: impl FnMut(),
) -> Result<Option<Judged>, String> {
    judge_named_with(folder, owner, group, DEFAULT, opened)
}

fn read_frame(input: impl std::io::Read) -> Result<Frame, FrameFault> {
    read_frame_within(input, WIRE_FILE_BOUND)
}

/// sha256 of `abc`, the standard's own test vector, so the digest admin
/// carries is checked against a value this crate did not compute.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn ids() -> (u32, u32) {
    (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    )
}

/// The agent's folder `0755` holding `loop/` at `0750` and `default.py` at
/// `0640` holding `content`, all the test's own and its group's.
fn laid(tag: &str, content: &[u8]) -> crate::scratch::Scratch {
    let base = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-loop-folder-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    let folder = base.join("a1");
    std::fs::create_dir_all(folder.join(LOOP_FOLDER)).expect("the folders");
    std::fs::set_permissions(&*base, std::fs::Permissions::from_mode(0o755)).expect("base");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).expect("folder");
    std::fs::set_permissions(
        folder.join(LOOP_FOLDER),
        std::fs::Permissions::from_mode(0o750),
    )
    .expect("loop");
    let wire = folder.join(LOOP_FOLDER).join(WIRE_FILE);
    std::fs::write(&wire, content).expect("the wire file");
    std::fs::set_permissions(&wire, std::fs::Permissions::from_mode(0o640)).expect("wire");
    let cap = folder.join(LOOP_FOLDER).join(CAP_FILE);
    std::fs::write(&cap, b"8\n").expect("the cap file");
    std::fs::set_permissions(&cap, std::fs::Permissions::from_mode(0o640)).expect("cap");
    base
}

/// **The bound is 256 KiB**, as `weaver-admin-Spec` section 4 states it, so
/// a moved constant is caught here and not followed by the rows that use it.
#[test]
fn the_wire_files_bound_is_256_kib() {
    assert_eq!(WIRE_FILE_BOUND, 262_144);
}

/// **The agent's folder is the config base's parent joined with the name.**
#[test]
fn the_agents_folder_stands_beside_the_config_base() {
    assert_eq!(
        agent_folder(Path::new("/etc/weaver/admin/a1"), "a1"),
        Some(PathBuf::from("/etc/weaver/a1"))
    );
    assert_eq!(
        agent_folder(Path::new("/srv/x/admin-test/a1"), "a1"),
        Some(PathBuf::from("/srv/x/a1"))
    );
    assert_eq!(agent_folder(Path::new("a1"), "a1"), None);
}

/// **Where no loop folder stands, the judgment answers none**: an absent
/// agent's folder and an agent's folder with no `loop/` both answer none,
/// which `read-loop` answers `no_loop` and a serving load refuses naming
/// `loop`. Perturbation: refuse an absent folder, and its row fails.
#[test]
fn no_loop_folder_is_no_election() {
    let (owner, group) = ids();
    let base = laid("none", b"abc");
    assert_eq!(judge(&base.join("absent"), owner, group), Ok(None));
    std::fs::remove_dir_all(base.join("a1").join(LOOP_FOLDER)).expect("remove loop");
    assert_eq!(judge(&base.join("a1"), owner, group), Ok(None));
}

/// **Admin's half of the two digests**: the election names the wire file
/// and carries the sha256 of the bytes admin read, which the relay compares
/// with the runner's `hello`. Perturbation: digest anything but the bytes
/// read, or name another path, and this fails.
#[test]
fn the_election_names_the_file_and_the_digest_of_its_bytes() {
    let (owner, group) = ids();
    let base = laid("digest", b"abc");
    let folder = base.join("a1");
    let election = judge(&folder, owner, group)
        .expect("judged")
        .expect("an election");
    assert_eq!(
        election.file,
        folder.join("loop/default.py").to_str().expect("utf-8")
    );
    assert_eq!(election.sha256, ABC);
}

/// **A laid change takes effect at the next load alone**: the judgment
/// reads the file at each call and keeps nothing, so an election already
/// made carries what was read, and the next one carries the change.
/// Perturbation: cache the first read, and the second election is stale.
#[test]
fn a_change_is_read_at_the_next_judgment_alone() {
    let (owner, group) = ids();
    let base = laid("change", b"abc");
    let folder = base.join("a1");
    let first = judge(&folder, owner, group)
        .expect("judged")
        .expect("an election");
    std::fs::write(folder.join("loop/default.py"), b"abd").expect("the change");
    let second = judge(&folder, owner, group)
        .expect("judged")
        .expect("an election");
    assert_eq!(first.sha256, ABC);
    assert_ne!(second.sha256, ABC);
    assert_eq!(second.file, first.file);
}

/// **Each piece out of its shape refuses, naming it**, the folder read
/// through the descriptor already judged. Perturbation: drop any one
/// check, and its row is admitted.
#[test]
fn each_piece_out_of_its_shape_refuses() {
    let (owner, group) = ids();
    type Spoil = fn(&Path);
    let rows: &[(&str, Spoil, &str)] = &[
        (
            "folder-link",
            |f| {
                std::fs::rename(f, f.with_file_name("real")).expect("move");
                std::os::unix::fs::symlink(f.with_file_name("real"), f).expect("link");
            },
            "the agent's folder",
        ),
        (
            "folder-writable",
            |f| {
                std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o775)).expect("mode");
            },
            "writable by its group or by others",
        ),
        (
            "loop-link",
            |f| {
                std::fs::rename(f.join("loop"), f.join("real")).expect("move");
                std::os::unix::fs::symlink(f.join("real"), f.join("loop")).expect("link");
            },
            "loop folder",
        ),
        (
            "loop-file",
            |f| {
                std::fs::remove_dir_all(f.join("loop")).expect("remove");
                std::fs::write(f.join("loop"), b"").expect("file");
            },
            "is not a directory",
        ),
        (
            "loop-mode",
            |f| {
                std::fs::set_permissions(f.join("loop"), std::fs::Permissions::from_mode(0o755))
                    .expect("mode");
            },
            "is not mode 0750",
        ),
        (
            "cap-absent",
            |f| {
                std::fs::remove_file(f.join("loop/default.cap")).expect("remove");
            },
            "holds default.py with no default.cap",
        ),
        (
            "cap-mode",
            |f| {
                std::fs::set_permissions(
                    f.join("loop/default.cap"),
                    std::fs::Permissions::from_mode(0o644),
                )
                .expect("mode");
            },
            "the cap file",
        ),
        (
            "cap-link",
            |f| {
                std::fs::rename(f.join("loop/default.cap"), f.join("loop/real.txt")).expect("move");
                std::os::unix::fs::symlink(f.join("loop/real.txt"), f.join("loop/default.cap"))
                    .expect("link");
            },
            "is a link",
        ),
        (
            "cap-zero",
            |f| std::fs::write(f.join("loop/default.cap"), b"0\n").expect("cap"),
            "holds no decode cap from 1 to 63",
        ),
        (
            "cap-past",
            |f| std::fs::write(f.join("loop/default.cap"), b"64\n").expect("cap"),
            "holds no decode cap from 1 to 63",
        ),
        (
            "cap-leading-zero",
            |f| std::fs::write(f.join("loop/default.cap"), b"08\n").expect("cap"),
            "holds no decode cap from 1 to 63",
        ),
        (
            "cap-no-newline",
            |f| std::fs::write(f.join("loop/default.cap"), b"8").expect("cap"),
            "holds no decode cap from 1 to 63",
        ),
        (
            "cap-bound",
            |f| std::fs::write(f.join("loop/default.cap"), b"8\n\n\n").expect("cap"),
            "holds more than 3 bytes",
        ),
        (
            "wires-link",
            |f| {
                std::fs::rename(f.join("loop/default.py"), f.join("loop/real.txt")).expect("move");
                std::os::unix::fs::symlink(f.join("loop/real.txt"), f.join("loop/default.py"))
                    .expect("link");
            },
            "is a link",
        ),
        (
            "wires-directory",
            |f| {
                std::fs::remove_file(f.join("loop/default.py")).expect("remove");
                std::fs::create_dir(f.join("loop/default.py")).expect("dir");
                std::fs::set_permissions(
                    f.join("loop/default.py"),
                    std::fs::Permissions::from_mode(0o640),
                )
                .expect("mode");
            },
            "is not a regular file",
        ),
        (
            "wires-fifo",
            |f| {
                std::fs::remove_file(f.join("loop/default.py")).expect("remove");
                nix::unistd::mkfifo(
                    &f.join("loop/default.py"),
                    nix::sys::stat::Mode::from_bits_truncate(0o640),
                )
                .expect("fifo");
            },
            "is not a regular file",
        ),
        (
            "wires-mode",
            |f| {
                std::fs::set_permissions(
                    f.join("loop/default.py"),
                    std::fs::Permissions::from_mode(0o644),
                )
                .expect("mode");
            },
            "is not mode 0640",
        ),
        (
            "wires-bound",
            |f| {
                std::fs::write(
                    f.join("loop/default.py"),
                    vec![b'#'; WIRE_FILE_BOUND as usize + 1],
                )
                .expect("grow");
            },
            "holds more than 262144 bytes",
        ),
    ];
    for (tag, spoil, said) in rows {
        let base = laid(tag, b"abc");
        let folder = base.join("a1");
        spoil(&folder);
        let refused = judge(&folder, owner, group).expect_err(tag);
        assert!(refused.contains(said), "{tag}: {refused}");
    }
    // A wire file of exactly the bound is admitted.
    let base = laid("at-bound", &vec![b'#'; WIRE_FILE_BOUND as usize]);
    assert!(
        judge(&base.join("a1"), owner, group)
            .expect("judged")
            .is_some()
    );
}

/// **Owned or grouped by another refuses**: every piece is root's, and the
/// loop folder and the wire file the agent's group's. Asked here as an
/// owner or a group the fixture's files do not carry. Perturbation: drop
/// the owner or the group check, and its row is admitted.
#[test]
fn another_owner_or_group_refuses() {
    let (owner, group) = ids();
    let base = laid("owner", b"abc");
    let folder = base.join("a1");
    let refused = judge(&folder, owner.wrapping_add(1), group).expect_err("owner");
    assert!(
        refused.contains("the agent's folder") && refused.contains("is not root's"),
        "{refused}"
    );
    let refused = judge(&folder, owner, group.wrapping_add(1)).expect_err("group");
    assert!(
        refused.contains("loop folder") && refused.contains("is not grouped to the agent's group"),
        "{refused}"
    );
}

/// **The wire file grouped to another group refuses**, the loop folder
/// standing in its shape: set to another of this uid's own groups, and
/// skipped, naming why, where it holds none (as the declaration's group case
/// in `src/tests.rs` is). Perturbation: drop the wire file's group check, and
/// it is admitted.
#[test]
fn a_wire_file_of_another_group_refuses() {
    let (owner, group) = ids();
    let egid = nix::unistd::getegid();
    let Some(other) = nix::unistd::getgroups()
        .unwrap_or_default()
        .into_iter()
        .find(|g| *g != egid)
    else {
        eprintln!(
            "skipped: this uid holds one group, so the wire file's group cannot be set apart"
        );
        return;
    };
    let base = laid("wire-group", b"abc");
    let wire = base.join("a1/loop/default.py");
    nix::unistd::chown(&wire, None, Some(other)).expect("chgrp to another of this uid's groups");
    let refused = judge(&base.join("a1"), owner, group).expect_err("another group");
    assert!(
        refused.contains("the wire file")
            && refused.contains("is not grouped to the agent's group"),
        "{refused}"
    );
}

/// **An access-control entry beyond the mode refuses, on each piece**, a row
/// each: the agent's folder, the loop folder and the wire file, each given a
/// named user's read entry that leaves its mode as it was, so the judgment
/// reaches the entry's check. Skipped, naming why, where setfacl cannot set
/// an entry here. Perturbation: drop any piece's entry check, and its row is
/// admitted.
#[test]
fn an_access_entry_on_any_piece_refuses() {
    let (owner, group) = ids();
    for (row, piece, named) in [
        ("the agent's folder", "a1", "the agent's folder"),
        ("the loop folder", "a1/loop", "the loop folder"),
        ("the wire file", "a1/loop/default.py", "the wire file"),
    ] {
        let base = laid("acl", b"abc");
        let path = base.join(piece);
        let set = std::process::Command::new("setfacl")
            .args(["-m", "u:nobody:r"])
            .arg(&path)
            .status();
        if !set.is_ok_and(|status| status.success()) {
            eprintln!(
                "SKIP an_access_entry_on_any_piece_refuses: setfacl could not set an entry here"
            );
            return;
        }
        let refused = judge(&base.join("a1"), owner, group).expect_err(row);
        assert_eq!(
            refused,
            format!(
                "{named} {} carries an access-control entry beyond its mode",
                path.display()
            ),
            "{row}"
        );
    }
    // The control: the same layout with no entry is elected.
    let base = laid("acl-control", b"abc");
    assert!(judge(&base.join("a1"), owner, group).unwrap().is_some());
}

/// A frame as the service writes it: the line naming `bytes`' count and
/// `sha256`, then `bytes`.
fn framed(bytes: &[u8], sha256: &str) -> Vec<u8> {
    let mut frame =
        format!("{{\"length\":{},\"sha256\":\"{sha256}\"}}\n", bytes.len()).into_bytes();
    frame.extend_from_slice(bytes);
    frame
}

/// **A frame is its line, then exactly its bytes** (`weaver-admin-Spec`
/// section 4, step 1): the digest the line names is the standard's own
/// vector, and the bytes are carried untouched, the bound itself admitted.
#[test]
fn a_frame_reads_its_line_then_exactly_its_bytes() {
    let frame = read_frame(&framed(b"abc", ABC)[..]).expect("a frame");
    assert_eq!(frame.sha256, ABC);
    assert_eq!(frame.bytes, b"abc");
    let whole = vec![b'#'; WIRE_FILE_BOUND as usize];
    let frame = read_frame(&framed(&whole, &hex_digest(&whole))[..]).expect("the bound");
    assert_eq!(frame.bytes.len() as u64, WIRE_FILE_BOUND);
}

/// **Every frame out of its one form refuses `frame`**: the line's bound,
/// its newline, its exact members and their forms, the count's range, and
/// bytes short of the count or past it. Perturbations: read `length` bytes
/// with no look past them, admit a leading zero, or admit a member beyond
/// the two, and a case here passes.
#[test]
fn each_frame_out_of_its_form_refuses_frame() {
    let line = |text: &str| -> Vec<u8> {
        let mut bytes = text.as_bytes().to_vec();
        bytes.extend_from_slice(b"abc");
        bytes
    };
    let mut long = format!("{{\"length\":3,\"sha256\":\"{ABC}\"}}");
    long.push_str(&" ".repeat(4096));
    long.push('\n');
    let over = vec![b'#'; WIRE_FILE_BOUND as usize + 1];
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "no newline",
            format!("{{\"length\":3,\"sha256\":\"{ABC}\"}}").into_bytes(),
        ),
        ("a line past its bound", long.into_bytes()),
        (
            "a leading zero",
            line(&format!("{{\"length\":03,\"sha256\":\"{ABC}\"}}\n")),
        ),
        (
            "a count of zero",
            format!("{{\"length\":0,\"sha256\":\"{ABC}\"}}\n").into_bytes(),
        ),
        ("a count past the bound", framed(&over, &hex_digest(&over))),
        (
            "an uppercase digest",
            line(&format!(
                "{{\"length\":3,\"sha256\":\"{}\"}}\n",
                ABC.to_uppercase()
            )),
        ),
        (
            "a short digest",
            line(&format!("{{\"length\":3,\"sha256\":\"{}\"}}\n", &ABC[1..])),
        ),
        (
            "a member beyond the two",
            line(&format!("{{\"length\":3,\"sha256\":\"{ABC}\",\"x\":1}}\n")),
        ),
        (
            "the members reordered",
            line(&format!("{{\"sha256\":\"{ABC}\",\"length\":3}}\n")),
        ),
        (
            "a space",
            line(&format!("{{\"length\": 3,\"sha256\":\"{ABC}\"}}\n")),
        ),
        (
            "a wrapper",
            line(&format!(
                "{{\"install_loop\":{{\"length\":3,\"sha256\":\"{ABC}\"}}}}\n"
            )),
        ),
        (
            "bytes short of the count",
            framed(b"abc", ABC)[..framed(b"abc", ABC).len() - 1].to_vec(),
        ),
        ("a byte past the count", {
            let mut f = framed(b"abc", ABC);
            f.push(b'\n');
            f
        }),
        ("nothing", Vec::new()),
    ];
    for (case, input) in cases {
        assert_eq!(
            read_frame(&input[..]).map(|_| ()),
            Err(FrameFault::Frame),
            "{case}"
        );
    }
}

/// **A digest that differs refuses `digest`, and text that is not UTF-8 or
/// holds a NUL refuses `encoding`**, each judged only once the frame stands.
/// Perturbations: skip the digest's comparison, or the NUL's look, and a
/// case here passes.
#[test]
fn a_digest_that_differs_or_text_that_is_not_text_refuses() {
    let other = hex_digest(b"abd");
    assert_eq!(
        read_frame(&framed(b"abc", &other)[..]).map(|_| ()),
        Err(FrameFault::Digest)
    );
    for bytes in [&b"a\xffc"[..], &b"a\0c"[..]] {
        assert_eq!(
            read_frame(&framed(bytes, &hex_digest(bytes))[..]).map(|_| ()),
            Err(FrameFault::Encoding),
            "{bytes:?}"
        );
    }
}

/// The agent's folder `0755`, the test's own, with no `loop/` in it.
fn bare(tag: &str) -> crate::scratch::Scratch {
    let base = laid(tag, b"");
    std::fs::remove_dir_all(base.join("a1").join(LOOP_FOLDER)).expect("remove loop");
    base
}

fn frame_of(bytes: &[u8]) -> Frame {
    Frame {
        sha256: hex_digest(bytes),
        bytes: bytes.to_vec(),
    }
}

/// **An install lays `loop/` and the wire file in their shapes** (section 4,
/// steps 2 and 3): `loop/` made `0750`, the wire file `0640`, both the
/// owner's and grouped to the agent's group, holding the bytes, the load's
/// own judge admitting the result, and no temporary file left. Perturbation:
/// leave the made folder at `0700`, or the file at `0600`, and the judge
/// refuses here.
#[test]
fn an_install_lays_the_folder_and_the_file_in_their_shapes() {
    use std::os::unix::fs::MetadataExt as _;
    let (owner, group) = ids();
    let base = bare("install-shape");
    let folder = base.join("a1");
    install(&folder, owner, group, &frame_of(b"abc"), &named()).expect("installed");
    let loop_path = folder.join(LOOP_FOLDER);
    let made = std::fs::metadata(&loop_path).expect("loop/");
    assert_eq!(
        (made.uid(), made.gid(), made.mode() & 0o7777),
        (owner, group, 0o750)
    );
    let file = std::fs::metadata(loop_path.join(WIRE_FILE)).expect("wires.py");
    assert_eq!(
        (file.uid(), file.gid(), file.mode() & 0o7777),
        (owner, group, 0o640)
    );
    assert_eq!(
        std::fs::read(loop_path.join(WIRE_FILE)).expect("read"),
        b"abc"
    );
    assert_eq!(
        judge(&folder, owner, group)
            .expect("judged")
            .expect("laid")
            .sha256,
        ABC
    );
    assert!(!loop_path.join(PARTIAL).exists(), "no temporary file left");
}

/// **An install replaces a standing wire file by a rename** (section 4, step
/// 3): the new bytes stand under a new inode, so a reader holding the old
/// file read it whole, and no temporary file is left. Perturbation: write the
/// wire file in place, and its inode does not change.
#[test]
fn an_install_replaces_a_standing_file_by_a_rename() {
    use std::os::unix::fs::MetadataExt as _;
    let (owner, group) = ids();
    let base = laid("install-replace", b"old");
    let folder = base.join("a1");
    let wire = folder.join(LOOP_FOLDER).join(WIRE_FILE);
    let held = std::fs::File::open(&wire).expect("the old file held open");
    let before = std::fs::metadata(&wire).expect("old").ino();
    install(&folder, owner, group, &frame_of(b"new text"), &named()).expect("installed");
    assert_eq!(std::fs::read(&wire).expect("read"), b"new text");
    assert_ne!(
        std::fs::metadata(&wire).expect("new").ino(),
        before,
        "a new inode"
    );
    let mut old = String::new();
    std::io::Read::read_to_string(&mut &held, &mut old).expect("the old file reads");
    assert_eq!(old, "old", "the old file stays whole for its reader");
    assert!(!folder.join(LOOP_FOLDER).join(PARTIAL).exists());
}

/// **An install never makes the agent's folder, and a folder out of shape
/// refuses before a byte is laid** (section 4, step 2). Perturbation: make
/// the agent's folder where it does not stand, or skip `loop/`'s mode check,
/// and a case here installs.
#[test]
fn an_install_refuses_before_laying_where_a_folder_does_not_judge() {
    let (owner, group) = ids();
    let base = bare("install-refuse");
    let absent = base.join("absent");
    let refused = install(&absent, owner, group, &frame_of(b"abc"), &named()).expect_err("refused");
    assert!(!refused.laid);
    assert!(!absent.exists(), "the agent's folder is never made");

    let base = laid("install-open", b"old");
    let folder = base.join("a1");
    std::fs::set_permissions(
        folder.join(LOOP_FOLDER),
        std::fs::Permissions::from_mode(0o755),
    )
    .expect("open loop/");
    let refused = install(&folder, owner, group, &frame_of(b"abc"), &named()).expect_err("refused");
    assert!(!refused.laid);
    assert!(refused.why.contains("0750"), "{}", refused.why);
    assert_eq!(
        std::fs::read(folder.join(LOOP_FOLDER).join(WIRE_FILE)).expect("read"),
        b"old"
    );
}

/// **A stale temporary file is removed first, never followed** (section 4,
/// step 3): a link planted at its name is removed and its target untouched,
/// and the install lays. Perturbation: open the temporary file without
/// `O_EXCL` or removing it first, and the link's target is written or the
/// install refuses.
#[test]
fn a_stale_temporary_file_is_removed_and_never_followed() {
    let (owner, group) = ids();
    let base = laid("install-stale", b"old");
    let folder = base.join("a1");
    let target = base.join("target");
    std::fs::write(&target, b"untouched").expect("target");
    std::os::unix::fs::symlink(&target, folder.join(LOOP_FOLDER).join(PARTIAL)).expect("link");
    install(&folder, owner, group, &frame_of(b"abc"), &named()).expect("installed");
    assert_eq!(std::fs::read(&target).expect("target"), b"untouched");
    assert_eq!(
        std::fs::read(folder.join(LOOP_FOLDER).join(WIRE_FILE)).expect("read"),
        b"abc"
    );
}

/// **A read is the judge with what it read** (section 4, `read-loop`): the
/// bytes, their digest and the modification time from the judged
/// descriptor, the time rendered in UTC to the second. It writes nothing:
/// the folders' listings and times stand. Perturbations: digest anything but
/// the bytes read, or take the time from another file, and this fails.
#[test]
fn a_read_answers_the_bytes_their_digest_and_the_time_and_writes_nothing() {
    use std::os::unix::fs::MetadataExt as _;
    let (owner, group) = ids();
    let base = laid("read", b"abc");
    let folder = base.join("a1");
    let wire = folder.join(LOOP_FOLDER).join(WIRE_FILE);
    let pinned = std::fs::FileTimes::new()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_795_651_199));
    std::fs::File::options()
        .write(true)
        .open(&wire)
        .expect("open")
        .set_times(pinned)
        .expect("pin");
    let look = |path: &Path| {
        let m = std::fs::metadata(path).expect("look");
        let mut names: Vec<_> = std::fs::read_dir(path)
            .expect("list")
            .map(|e| e.expect("entry").file_name())
            .collect();
        names.sort();
        (m.mtime(), m.mtime_nsec(), names)
    };
    let before = (look(&folder), look(&folder.join(LOOP_FOLDER)));
    let judged = judge_reading(&folder, owner, group)
        .expect("judged")
        .expect("laid");
    assert_eq!(judged.bytes, b"abc");
    assert_eq!(judged.election.sha256, ABC);
    assert_eq!(judged.modified, 1_795_651_199);
    assert_eq!(judged.laid(), "2026-11-25T23:59:59Z");
    assert_eq!(
        (look(&folder), look(&folder.join(LOOP_FOLDER))),
        before,
        "nothing written"
    );
}

/// **A read that loses the race with an install's rename reads again, once**
/// (Spec section 4: `read-loop` takes no lock): a wire file renamed over the
/// one the read has open, which then stands at link count 0, is read again
/// and the new file answered; a file replaced under both reads is refused.
/// Perturbation: refuse the first loss, and the first case is refused.
#[test]
fn a_read_that_loses_the_race_with_a_rename_reads_again_once() {
    let (owner, group) = ids();
    let base = laid("read-race", b"old");
    let folder = base.join("a1");
    let wire = folder.join(LOOP_FOLDER).join(WIRE_FILE);
    let replace = |with: &[u8]| {
        let partial = folder.join(LOOP_FOLDER).join(PARTIAL);
        std::fs::write(&partial, with).expect("write");
        std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o640)).expect("mode");
        std::fs::rename(&partial, &wire).expect("rename");
    };
    let mut renames = 0;
    let judged = judge_reading_with(&folder, owner, group, || {
        if renames == 0 {
            replace(b"abc");
        }
        renames += 1;
    })
    .expect("read again")
    .expect("laid");
    assert_eq!(renames, 2, "read twice");
    assert_eq!(judged.bytes, b"abc");
    assert_eq!(judged.election.sha256, ABC);

    let mut renames = 0;
    let Err(refused) = judge_reading_with(&folder, owner, group, || {
        replace(if renames % 2 == 0 { b"one" } else { b"two" });
        renames += 1;
    }) else {
        panic!("a file replaced under both reads is refused");
    };
    assert_eq!(renames, 2, "read twice, not more");
    assert!(
        refused.contains("was replaced while it was read"),
        "{refused}"
    );
}

/// **The time's rendering**, against values this crate did not compute.
#[test]
fn the_laid_time_is_utc_to_the_second() {
    assert_eq!(rfc3339_seconds(0), "1970-01-01T00:00:00Z");
    assert_eq!(rfc3339_seconds(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(rfc3339_seconds(1_795_651_199), "2026-11-25T23:59:59Z");
}

/// **An install's file carries the time it was laid** (section 4, step 3).
#[test]
fn an_install_sets_the_time_it_laid() {
    let (owner, group) = ids();
    let base = laid("install-time", b"old");
    let folder = base.join("a1");
    let wire = folder.join(LOOP_FOLDER).join(WIRE_FILE);
    let old = std::fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH);
    std::fs::File::options()
        .write(true)
        .open(&wire)
        .expect("open")
        .set_times(old)
        .expect("old");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("now")
        .as_secs() as i64;
    install(&folder, owner, group, &frame_of(b"abc"), &named()).expect("installed");
    let judged = judge_reading(&folder, owner, group)
        .expect("judged")
        .expect("laid");
    assert!(
        (judged.modified - now).abs() <= 5,
        "laid {} against {now}",
        judged.modified
    );
}

/// **The second judge refuses with the file laid** (section 4, steps 4 and
/// 5): a wire file disturbed between the rename and the judge is refused,
/// and the refusal says the old file was replaced, so the outcome's log line
/// names what stands. Perturbation: skip the second judge, and this installs.
#[test]
fn the_second_judge_refuses_with_the_file_laid() {
    let (owner, group) = ids();
    let base = laid("install-second", b"old");
    let folder = base.join("a1");
    let wire = folder.join(LOOP_FOLDER).join(WIRE_FILE);
    let refused = install_with(
        &folder,
        owner,
        group,
        &frame_of(b"abc"),
        &named(),
        |_| {},
        || {},
        || {
            std::fs::set_permissions(&wire, std::fs::Permissions::from_mode(0o644))
                .expect("disturb");
        },
    )
    .expect_err("refused at the second judge");
    assert!(refused.laid, "the old file was replaced");
    assert!(refused.why.contains("0640"), "{}", refused.why);
}

/// A reader that counts the bytes taken from it.
struct Counted<'a> {
    bytes: &'a [u8],
    taken: std::rc::Rc<std::cell::Cell<usize>>,
}

impl std::io::Read for Counted<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = std::io::Read::read(&mut self.bytes, buffer)?;
        self.taken.set(self.taken.get() + n);
        Ok(n)
    }
}

/// **The install takes nothing past the one byte the Spec allows** (section
/// 4, step 1): a frame followed by more input is refused `frame` having
/// taken the line, the count and one byte. Perturbation: read through a
/// buffer of the default size, and the reader is drained.
#[test]
fn a_frame_takes_one_byte_past_its_count_and_no_more() {
    let mut input = framed(b"abc", ABC);
    let whole = input.len();
    input.extend_from_slice(&[b'#'; 10_000]);
    let taken = std::rc::Rc::new(std::cell::Cell::new(0));
    let reader = Counted {
        bytes: &input,
        taken: taken.clone(),
    };
    assert_eq!(read_frame(reader).map(|_| ()), Err(FrameFault::Frame));
    assert_eq!(taken.get(), whole + 1);
}

/// **A `loop/` the install made is removed where it refuses before the
/// rename** (Spec section 4): two rows, the made folder's owner refused (a
/// group the test does not hold, a row not run where this process may chown
/// to it), and the made folder refused by the loop
/// folder's judge (its mode disturbed once it is shaped). Either way the
/// agent's folder is left as it stood, with no `loop/` to refuse a later
/// install, load or read. Perturbation: keep the made folder in either
/// branch, and its row finds it.
#[test]
fn a_loop_folder_the_install_made_is_removed_where_it_refuses() {
    let (owner, _) = ids();
    let held: Vec<u32> = nix::unistd::getgroups()
        .expect("groups")
        .iter()
        .map(|g| g.as_raw())
        .collect();
    let foreign = (0..65_534)
        .find(|g| !held.contains(g) && *g != nix::unistd::getegid().as_raw())
        .expect("a group the test does not hold");
    let base = bare("install-made-owner");
    let folder = base.join("a1");
    // **The first row needs a chown to that group to fail**, which a process
    // holding CAP_CHOWN (a run as root) does not meet: probed on a file of
    // the test's own, and the row named as not run rather than failed.
    let probe = base.join("chown-probe");
    std::fs::write(&probe, b"").expect("the probe");
    let chowns = std::os::unix::fs::chown(&probe, None, Some(foreign)).is_ok();
    std::fs::remove_file(&probe).expect("the probe removed");
    if chowns {
        eprintln!("NOT RUN the owner row: this process may chown to group {foreign}");
    } else {
        let refused =
            install(&folder, owner, foreign, &frame_of(b"abc"), &named()).expect_err("refused");
        assert!(!refused.laid);
        assert!(refused.why.contains("owner"), "{}", refused.why);
        assert!(
            !folder.join(LOOP_FOLDER).exists(),
            "the made loop/ is removed: {}",
            refused.why
        );
    }

    let (_, group) = ids();
    let base = bare("install-made-judged");
    let folder = base.join("a1");
    let refused = install_with(
        &folder,
        owner,
        group,
        &frame_of(b"abc"),
        &named(),
        |made| {
            std::fs::set_permissions(made, std::fs::Permissions::from_mode(0o700))
                .expect("disturb");
        },
        || {},
        || {},
    )
    .expect_err("refused");
    assert!(!refused.laid);
    assert!(
        refused.why.starts_with("the loop folder") && refused.why.contains("0750"),
        "the loop folder's judge refused it: {}",
        refused.why
    );
    assert!(
        !folder.join(LOOP_FOLDER).exists(),
        "the made loop/ is removed: {}",
        refused.why
    );
}

/// **An empty wire file refuses** (Spec section 4's table: 1 byte to 256
/// KiB), since the frame that would carry it back holds 1 to 262144 bytes.
/// Perturbation: admit an empty read, and this answers an election.
#[test]
fn an_empty_wire_file_refuses() {
    let (owner, group) = ids();
    let base = laid("empty", b"");
    let refused = judge(&base.join("a1"), owner, group).expect_err("refused");
    assert!(refused.ends_with("is empty"), "{refused}");
}

/// **A wire file with a link count other than 1 refuses** (Spec section 4's
/// table): a second name for the bytes is a second way to change them.
/// Perturbation: drop the link count's check, and this answers an election.
#[test]
fn a_wire_file_with_another_link_refuses() {
    let (owner, group) = ids();
    let base = laid("links", b"abc");
    std::fs::hard_link(
        base.join("a1").join(LOOP_FOLDER).join(WIRE_FILE),
        base.join("elsewhere"),
    )
    .expect("a second link");
    let refused = judge(&base.join("a1"), owner, group).expect_err("refused");
    assert!(
        refused.ends_with("has a link count other than 1"),
        "{refused}"
    );
}

/// **An input not ended within its bound refuses `frame`** (Spec section 4,
/// step 1): a whole frame whose writer stays open, and half a line whose
/// writer stays open, each refused once the bound passes, never waited on:
/// no sooner than its 300 ms and within 2 seconds of the read's start.
/// Perturbations: read without the poll, and the read waits for an end that
/// never comes, so the receive misses its 10 seconds; hold the bound tenfold,
/// and the refusal misses its 2; refuse at once, and it comes before 300 ms.
#[test]
fn an_input_not_ended_within_its_bound_refuses_frame() {
    for (row, sent) in [
        ("a whole frame", framed(b"abc", ABC)),
        ("half a line", b"{\"length\":3,".to_vec()),
    ] {
        let (read_end, write_end) = nix::unistd::pipe().expect("a pipe");
        nix::unistd::write(&write_end, &sent).expect("the frame");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let input = Input::new(read_end.as_fd(), std::time::Duration::from_millis(300));
            let _ = tx.send((read_frame(input).map(|_| ()), started.elapsed()));
        });
        let (answered, took) = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("{row}: the read waited past its bound"));
        assert_eq!(answered, Err(FrameFault::Frame), "{row}");
        assert!(
            took >= std::time::Duration::from_millis(300)
                && took < std::time::Duration::from_secs(2),
            "{row}: refused after {took:?}, not near its 300 ms"
        );
        drop(write_end);
    }
}

/// A loop `name` laid by hand beside `default` in a `laid` folder: its wire
/// file holding `text` and its cap file `cap`, both mode 0640.
fn lay_by_hand(folder: &Path, name: &str, text: &[u8], cap: &[u8]) {
    let loop_path = folder.join(LOOP_FOLDER);
    for (file, bytes) in [(wire_file(name), text), (cap_file(name), cap)] {
        std::fs::write(loop_path.join(&file), bytes).expect("laid by hand");
        std::fs::set_permissions(
            loop_path.join(&file),
            std::fs::Permissions::from_mode(0o640),
        )
        .expect("mode");
    }
}

/// **An install's line names the loop and may name its cap** (VB-LOOP at the
/// laying, `weaver-admin-Spec` section 4, several loops, by name): the name
/// under `[a-z0-9-]{1,64}` and the cap the decimal 1 to 63 with no leading
/// zero, 8 where absent; a line of another shape is `frame`, then a name out
/// of its grammar `name`, then a cap out of its range `cap`. Perturbation:
/// admit a cap of 0 or 64, or an upper-case name, and its row is admitted.
#[test]
fn a_loop_frame_names_its_loop_and_its_cap() {
    let read = |line: &str| {
        let mut input = format!("{line}\n").into_bytes();
        input.extend_from_slice(b"abc");
        read_loop_frame(&input[..]).map(|(frame, named)| (frame.bytes, named))
    };
    let head = format!(r#"{{"length":3,"sha256":"{ABC}""#);
    let named = |name: &str, max_decodes: u8| Named {
        name: name.into(),
        max_decodes,
    };
    assert_eq!(
        read(&format!(r#"{head},"name":"triage"}}"#)),
        Ok((b"abc".to_vec(), named("triage", 8)))
    );
    assert_eq!(
        read(&format!(r#"{head},"name":"t-2","max_decodes":1}}"#)),
        Ok((b"abc".to_vec(), named("t-2", 1)))
    );
    assert_eq!(
        read(&format!(
            r#"{head},"name":"{}","max_decodes":63}}"#,
            "a".repeat(64)
        )),
        Ok((b"abc".to_vec(), named(&"a".repeat(64), 63)))
    );
    for (line, cause) in [
        (format!("{head}}}"), LoopInput::Frame),
        (
            format!(r#"{head},"max_decodes":3,"name":"t"}}"#),
            LoopInput::Frame,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":}}"#),
            LoopInput::Frame,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":"3"}}"#),
            LoopInput::Frame,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":3,"x":1}}"#),
            LoopInput::Frame,
        ),
        (format!(r#"{head}, "name":"t"}}"#), LoopInput::Frame),
        (format!(r#"{head},"name":"Triage"}}"#), LoopInput::Name),
        (format!(r#"{head},"name":""}}"#), LoopInput::Name),
        (format!(r#"{head},"name":"wires"}}"#), LoopInput::Name),
        (
            format!(r#"{head},"name":"{}"}}"#, "a".repeat(65)),
            LoopInput::Name,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":0}}"#),
            LoopInput::Cap,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":64}}"#),
            LoopInput::Cap,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":08}}"#),
            LoopInput::Cap,
        ),
        (
            format!(r#"{head},"name":"t","max_decodes":99999999999999999999}}"#),
            LoopInput::Cap,
        ),
        // A name out of its grammar outranks a cap out of its range.
        (
            format!(r#"{head},"name":"T","max_decodes":0}}"#),
            LoopInput::Name,
        ),
    ] {
        assert_eq!(read(&line).map(|_| ()), Err(cause), "{line}");
    }
    // The bytes are judged after the line, as every frame's are.
    let mut input = format!(r#"{head},"name":"t"}}"#).into_bytes();
    input.extend_from_slice(b"\nabd");
    assert_eq!(
        read_loop_frame(&input[..]).map(|_| ()),
        Err(LoopInput::Digest)
    );
}

/// **An install lays one named loop beside its cap and leaves every other
/// laid loop as it stood** (Spec section 4): `triage` at cap 3 beside
/// `default`, each file root's (the test's), grouped, mode 0640, the cap
/// file `3` and a newline, and `default`'s two files untouched; the read
/// answers each by name with its cap, and a name not laid answers none.
/// Perturbation: lay the cap file with no newline, or replace another
/// name's files, and this fails.
#[test]
fn an_install_lays_a_named_loop_beside_its_cap() {
    let (owner, group) = ids();
    let base = laid("install-named", b"abc");
    let folder = base.join("a1");
    let loop_path = folder.join(LOOP_FOLDER);
    let before = std::fs::read(loop_path.join(WIRE_FILE)).expect("default");
    install(
        &folder,
        owner,
        group,
        &frame_of(b"triage text"),
        &Named {
            name: "triage".into(),
            max_decodes: 3,
        },
    )
    .expect("installed");
    for file in ["triage.py", "triage.cap"] {
        let metadata = std::fs::metadata(loop_path.join(file)).expect(file);
        assert_eq!(metadata.permissions().mode() & 0o7777, 0o640, "{file}");
        assert_eq!(metadata.gid(), group, "{file}");
    }
    assert_eq!(std::fs::read(loop_path.join("triage.cap")).unwrap(), b"3\n");
    assert_eq!(std::fs::read(loop_path.join(WIRE_FILE)).unwrap(), before);
    assert_eq!(std::fs::read(loop_path.join(CAP_FILE)).unwrap(), b"8\n");
    let triage = judge_named(&folder, owner, group, "triage")
        .expect("judged")
        .expect("laid");
    assert_eq!((triage.name.as_str(), triage.max_decodes), ("triage", 3));
    assert_eq!(triage.bytes, b"triage text");
    assert_eq!(
        triage.election.file,
        loop_path.join("triage.py").to_str().unwrap()
    );
    let default = judge_reading(&folder, owner, group)
        .expect("judged")
        .expect("laid");
    assert_eq!(default.max_decodes, 8);
    assert!(
        judge_named(&folder, owner, group, "absent")
            .expect("judged")
            .is_none()
    );
}

/// **A ninth name is refused before a byte is laid, and a laid name is
/// replaced alone** (Spec section 4, `LOOPS_LAID`): with eight laid, a ninth
/// name refuses naming `count` and lays neither of its files, and an
/// install of a laid name replaces its text and its cap. Perturbation: count
/// the cap files, or admit the ninth, and this fails.
#[test]
fn a_ninth_name_is_refused_and_a_laid_name_replaced() {
    let (owner, group) = ids();
    let base = laid("install-ninth", b"abc");
    let folder = base.join("a1");
    for n in 1..LOOPS_LAID {
        lay_by_hand(&folder, &format!("loop-{n}"), b"text", b"8\n");
    }
    // A stray cap, an install killed between its renames, is no loop.
    lay_by_hand(&folder, "stray", b"x", b"8\n");
    std::fs::remove_file(folder.join("loop/stray.py")).unwrap();
    let ninth = Named {
        name: "ninth".into(),
        max_decodes: 8,
    };
    let refused = install(&folder, owner, group, &frame_of(b"abc"), &ninth).expect_err("ninth");
    assert!(refused.count && !refused.laid, "{refused:?}");
    assert!(!folder.join("loop/ninth.py").exists());
    assert!(!folder.join("loop/ninth.cap").exists());
    install(
        &folder,
        owner,
        group,
        &frame_of(b"new"),
        &Named {
            name: "loop-3".into(),
            max_decodes: 12,
        },
    )
    .expect("a laid name is replaced");
    let replaced = judge_named(&folder, owner, group, "loop-3")
        .expect("judged")
        .expect("laid");
    assert_eq!(
        (replaced.bytes.as_slice(), replaced.max_decodes),
        (&b"new"[..], 12)
    );
    // The stray's name lays over its cap once a slot is free.
    std::fs::remove_file(folder.join("loop/loop-1.py")).unwrap();
    std::fs::remove_file(folder.join("loop/loop-1.cap")).unwrap();
    install(
        &folder,
        owner,
        group,
        &frame_of(b"abc"),
        &Named {
            name: "stray".into(),
            max_decodes: 2,
        },
    )
    .expect("the stray's name is laid");
    assert_eq!(
        std::fs::read(folder.join("loop/stray.cap")).unwrap(),
        b"2\n"
    );
}

/// **The laid loops are listed in name order, at most eight** (Spec section
/// 4): every `<name>.py` under the grammar beside its cap, a stray cap and
/// any other entry not read; a ninth laid by hand refuses, and so does
/// `wires.py`, the retired layout's one wire file, by name, and a wire file
/// with no cap. Perturbation: read the listing's own order, or drop the
/// retired file's refusal, and this fails.
#[test]
fn the_laid_loops_are_listed_in_name_order() {
    let (owner, group) = ids();
    let base = laid("list", b"abc");
    let folder = base.join("a1");
    lay_by_hand(&folder, "zeta", b"z", b"1\n");
    lay_by_hand(&folder, "alpha", b"a", b"63\n");
    std::fs::write(folder.join("loop/README"), b"not a loop").unwrap();
    std::fs::write(folder.join("loop/Upper.py"), b"not a loop").unwrap();
    std::fs::write(folder.join("loop/orphan.cap"), b"8\n").unwrap();
    let listed = judge_laid(&folder, owner, group)
        .expect("judged")
        .expect("a folder");
    let names: Vec<(&str, u8)> = listed
        .iter()
        .map(|one| (one.name.as_str(), one.max_decodes))
        .collect();
    assert_eq!(names, vec![("alpha", 63), ("default", 8), ("zeta", 1)]);
    for n in 0..6 {
        lay_by_hand(&folder, &format!("more-{n}"), b"m", b"8\n");
    }
    let refused = judge_laid(&folder, owner, group).expect_err("nine");
    assert!(refused.contains("holds more than 8 loops"), "{refused}");
    assert!(
        judge_reading(&folder, owner, group).is_err(),
        "a read refuses as the load does"
    );

    let base = laid("retired", b"abc");
    let folder = base.join("a1");
    std::fs::write(folder.join("loop/wires.py"), b"old").unwrap();
    std::fs::set_permissions(
        folder.join("loop/wires.py"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    let refused = judge_laid(&folder, owner, group).expect_err("retired");
    assert!(
        refused.contains("wires.py, the retired layout"),
        "{refused}"
    );
    let refused = install(&folder, owner, group, &frame_of(b"abc"), &named()).expect_err("install");
    assert!(
        refused.why.contains("retired layout") && !refused.laid,
        "{refused:?}"
    );
    // **Beside a cap of its own it still refuses** (the planning seat's
    // review of 2026-12-17 on #834): `wires` is no loop's name, so a
    // `wires.cap` laid by hand never makes the retired file a loop.
    std::fs::write(folder.join("loop/wires.cap"), b"8\n").unwrap();
    std::fs::set_permissions(
        folder.join("loop/wires.cap"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    let refused = judge_laid(&folder, owner, group).expect_err("retired beside a cap");
    assert!(
        refused.contains("wires.py, the retired layout"),
        "{refused}"
    );
    // An empty loop/ holds no loop.
    let base = bare("empty-loop");
    let folder = base.join("a1");
    std::fs::create_dir_all(folder.join(LOOP_FOLDER)).unwrap();
    std::fs::set_permissions(
        folder.join(LOOP_FOLDER),
        std::fs::Permissions::from_mode(0o750),
    )
    .unwrap();
    assert_eq!(
        judge_laid(&folder, owner, group)
            .expect("judged")
            .map(|v| v.len()),
        Some(0)
    );
}

/// **A removal takes the named loop's wire file and cap, and nothing else**
/// (`weaver-admin-Spec` section 4, `remove-loop`): it names the removed wire
/// file's sha256 and byte count, leaves every other loop and a stray cap as
/// they stand, answers none for a name not laid, removes the last loop and
/// leaves `loop/` standing, and a folder the load would refuse removes
/// nothing. Perturbations: leave the cap, and the cap reads back; skip the
/// look at the laid names, which refuses the retired file, and `default` is
/// removed beside it.
#[test]
fn a_removal_takes_the_named_loop_alone() {
    let (owner, group) = ids();
    let base = laid("remove", b"abc");
    let folder = base.join("a1");
    let loop_path = folder.join(LOOP_FOLDER);
    lay_by_hand(&folder, "alpha", b"a", b"63\n");
    std::fs::write(loop_path.join("orphan.cap"), b"8\n").unwrap();
    std::fs::set_permissions(
        loop_path.join("orphan.cap"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    assert_eq!(
        remove(&folder, owner, group, "alpha").expect("judged"),
        Some((hex_digest(b"a"), 1))
    );
    assert!(!loop_path.join("alpha.py").exists());
    assert!(!loop_path.join("alpha.cap").exists(), "the cap is removed");
    let names: Vec<String> = judge_laid(&folder, owner, group)
        .expect("judged")
        .expect("a folder")
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(names, vec!["default".to_string()]);
    assert_eq!(
        remove(&folder, owner, group, "alpha").expect("judged"),
        None
    );
    assert_eq!(
        remove(&folder, owner, group, "orphan").expect("judged"),
        None
    );
    assert!(
        loop_path.join("orphan.cap").exists(),
        "a stray cap is no loop"
    );
    // The last loop is removed, and `loop/` stands empty of loops.
    assert_eq!(
        remove(&folder, owner, group, "default").expect("judged"),
        Some((ABC.to_string(), 3))
    );
    assert!(loop_path.is_dir());
    assert_eq!(
        judge_laid(&folder, owner, group)
            .expect("judged")
            .map(|v| v.len()),
        Some(0)
    );
    // **A folder the load would refuse removes nothing**: the retired
    // layout's file beside `default` refuses, and `default` still stands.
    let base = laid("remove-retired", b"abc");
    let folder = base.join("a1");
    std::fs::write(folder.join("loop/wires.py"), b"old").unwrap();
    std::fs::set_permissions(
        folder.join("loop/wires.py"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    let refused = remove(&folder, owner, group, "default").expect_err("retired");
    assert!(refused.contains("retired layout"), "{refused}");
    assert!(folder.join("loop/default.py").exists());
    assert!(folder.join("loop/default.cap").exists());
    // No `loop/` is no loop.
    let base = bare("remove-bare");
    assert_eq!(
        remove(&base.join("a1"), owner, group, "default").expect("judged"),
        None
    );
}

/// **A laid loop out of its shape refuses its removal and keeps both
/// files** (`weaver-admin-Spec` section 4, `remove-loop`, step 4, the
/// planning seat's review of 2026-12-17, m2): a wire file with a second link,
/// one writable by others, and one that is a symlink each refuse, and the
/// wire file and its cap still stand. Perturbation: unlink where the loop's
/// judge refuses, and each row's files are gone.
#[test]
fn a_loop_out_of_its_shape_refuses_its_removal() {
    let (owner, group) = ids();
    let base = laid("remove-shape", b"abc");
    let folder = base.join("a1");
    let loop_path = folder.join(LOOP_FOLDER);
    type Spoil = fn(&Path, &Path);
    let rows: [(&str, Spoil); 3] = [
        ("a second link", |loop_path, base| {
            std::fs::hard_link(loop_path.join("alpha.py"), base.join("alpha-link")).unwrap();
        }),
        ("writable by others", |loop_path, _| {
            std::fs::set_permissions(
                loop_path.join("alpha.py"),
                std::fs::Permissions::from_mode(0o646),
            )
            .unwrap();
        }),
        ("a symlink", |loop_path, base| {
            std::fs::write(base.join("alpha-elsewhere"), b"a").unwrap();
            std::fs::remove_file(loop_path.join("alpha.py")).unwrap();
            std::os::unix::fs::symlink(base.join("alpha-elsewhere"), loop_path.join("alpha.py"))
                .unwrap();
        }),
    ];
    for (row, spoil) in rows {
        lay_by_hand(&folder, "alpha", b"a", b"8\n");
        let _ = std::fs::remove_file(base.join("alpha-link"));
        spoil(&loop_path, &base);
        let refused = remove(&folder, owner, group, "alpha");
        assert!(refused.is_err(), "{row}: {refused:?}");
        assert!(
            std::fs::symlink_metadata(loop_path.join("alpha.py")).is_ok(),
            "{row}: the wire file stands"
        );
        assert!(
            loop_path.join("alpha.cap").exists(),
            "{row}: the cap stands"
        );
        std::fs::remove_file(loop_path.join("alpha.py")).unwrap();
        std::fs::remove_file(loop_path.join("alpha.cap")).unwrap();
    }
}

/// **A wire file that is not laid puts the cap back** (Spec section 4): an
/// install whose wire file cannot be laid, once its cap is renamed, leaves a
/// laid name's old cap and removes a new name's, and answers not laid.
/// Perturbation: drop the put-back, and the old cap reads the new value.
#[test]
fn a_wire_file_not_laid_puts_the_cap_back() {
    let (owner, group) = ids();
    let base = laid("cap-back", b"abc");
    let folder = base.join("a1");
    let block = || {
        // A directory where the wire file's temporary file goes, which the
        // stale-file removal cannot take.
        std::fs::create_dir(folder.join("loop").join(PARTIAL)).expect("block");
    };
    let refused = install_with(
        &folder,
        owner,
        group,
        &frame_of(b"new"),
        &Named {
            name: DEFAULT.into(),
            max_decodes: 5,
        },
        |_| {},
        block,
        || {},
    )
    .expect_err("the wire file is not laid");
    assert!(!refused.laid, "{refused:?}");
    assert_eq!(
        std::fs::read(folder.join("loop").join(CAP_FILE)).unwrap(),
        b"8\n"
    );
    assert_eq!(
        std::fs::read(folder.join("loop").join(WIRE_FILE)).unwrap(),
        b"abc"
    );
    std::fs::remove_dir(folder.join("loop").join(PARTIAL)).unwrap();
    let refused = install_with(
        &folder,
        owner,
        group,
        &frame_of(b"new"),
        &Named {
            name: "fresh".into(),
            max_decodes: 5,
        },
        |_| {},
        || std::fs::create_dir(folder.join("loop/.fresh.py.partial")).expect("block"),
        || {},
    )
    .expect_err("the wire file is not laid");
    assert!(!refused.laid, "{refused:?}");
    assert!(
        !folder.join("loop/fresh.cap").exists(),
        "a new name's cap is removed"
    );
}

/// **The install's read-back carries the cap it laid** (Spec section 4,
/// install-loop step 4): a cap changed between the wire file's rename and
/// the second judge refuses, the file laid, and so does the same disturbance
/// left in place. Perturbation: compare the digest alone, and the install
/// answers installed.
#[test]
fn an_install_whose_cap_reads_back_otherwise_refuses() {
    let (owner, group) = ids();
    let base = laid("cap-read-back", b"abc");
    let folder = base.join("a1");
    let refused = install_with(
        &folder,
        owner,
        group,
        &frame_of(b"new"),
        &Named {
            name: DEFAULT.into(),
            max_decodes: 5,
        },
        |_| {},
        || {},
        || std::fs::write(folder.join("loop").join(CAP_FILE), b"6\n").expect("disturb"),
    )
    .expect_err("the cap read back is not the install's");
    assert!(refused.laid, "{refused:?}");
    assert!(
        refused
            .why
            .contains("does not carry the install's digest and cap"),
        "{}",
        refused.why
    );
    install(
        &folder,
        owner,
        group,
        &frame_of(b"new"),
        &Named {
            name: DEFAULT.into(),
            max_decodes: 6,
        },
    )
    .expect("the same install undisturbed lays");
}
