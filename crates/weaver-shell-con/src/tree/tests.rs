use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::scratch::Prefix;

const HEAD: &str = "# weaver shell-con interpreter 1\n# python 3.10.22\n# lock 0000000000000000000000000000000000000000000000000000000000000000\n";

fn own() -> u32 {
    nix::unistd::getuid().as_raw()
}

#[test]
fn a_manifest_parses_in_its_grammar() {
    let sha = "a".repeat(64);
    let text = format!(
        "{HEAD}dir\t-\t0755\tbin\nlink\tpython3.10\t-\tbin/python3\nfile\t{sha}\t0755\tbin/python3.10\nfile\t{sha}\t0644\tlib/a b.py\n"
    );
    let rows = parse_manifest(&text).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], ("bin".to_string(), Row::Dir));
    assert_eq!(
        rows[1].1,
        Row::Link {
            target: "python3.10".to_string()
        }
    );
    assert_eq!(
        rows[2],
        (
            "bin/python3.10".to_string(),
            Row::File {
                sha256: sha.clone(),
                mode: 0o755
            }
        )
    );
    let bad_rows = [
        "dir\t-\t0700\tbin\n".to_string(),
        format!("file\t{sha}\t0777\tbin/x\n"),
        format!("file\t{}\t0644\tbin/x\n", "A".repeat(64)),
        "link\t/usr/bin/python3\t-\tbin/x\n".to_string(),
        "dir\t-\t0755\t../x\n".to_string(),
        "dir\t-\t0755\ta//b\n".to_string(),
        "dir\t-\t0755\t/abs\n".to_string(),
        "dir\t-\t0755\ta\tb\n".to_string(),
        "fifo\t-\t-\tx\n".to_string(),
        "dir\t-\t0755\tb\ndir\t-\t0755\ta\n".to_string(),
        "dir\t-\t0755\ta\ndir\t-\t0755\ta\n".to_string(),
    ];
    for rows in bad_rows {
        assert!(
            parse_manifest(&format!("{HEAD}{rows}")).is_err(),
            "{rows:?}"
        );
    }
    assert!(parse_manifest("# weaver shell-con interpreter 2\n").is_err());
    assert!(parse_manifest(&HEAD.replace("3.10.22", "3.10.21")).is_err());
    assert!(parse_manifest(&HEAD.replace("# lock 0", "# lock ")).is_err());
    assert!(
        parse_manifest(&format!("{HEAD}dir\t-\t0755\tbin")).is_err(),
        "no newline at the end"
    );
}

#[test]
fn a_closure_names_one_loader_and_its_libraries() {
    let text =
        "# weaver shell-con closure 1\nexec\t/lib64/ld-linux-x86-64.so.2\nread\t/lib64/libc.so.6\n";
    let (loader, libraries) = parse_closure(text).unwrap();
    assert_eq!(loader, Path::new("/lib64/ld-linux-x86-64.so.2"));
    assert_eq!(libraries, [PathBuf::from("/lib64/libc.so.6")]);
    for bad in [
        "# weaver shell-con closure 1\nread\t/lib64/libc.so.6\n",
        "# weaver shell-con closure 1\nexec\t/a\nexec\t/b\n",
        "# weaver shell-con closure 1\nexec\tlib/ld.so\n",
        "# weaver shell-con closure 1\nexec\t/b\nread\t/a\n",
        "# weaver shell-con closure 1\nload\t/a\n",
        "# weaver shell-con closure 2\nexec\t/a\n",
    ] {
        assert!(parse_closure(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_whole_tree_is_judged_and_named_by_its_manifest() {
    let prefix = Prefix::new();
    let tree = judge_tree(prefix.path(), own()).unwrap();
    let manifest =
        std::fs::read(prefix.path().join("lib/weaver-shell-con-python.manifest")).unwrap();
    let digest: String = Sha256::digest(&manifest)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(tree.manifest_sha256, digest);
    assert!(!tree.libraries.is_empty());
}

/// Perturbation: drop the owner check and a tree of another uid's stands.
#[test]
fn a_tree_out_of_its_shape_refuses() {
    let prefix = Prefix::new();
    let refused = judge_tree(prefix.path(), own() + 1).err().unwrap();
    assert!(refused.contains("owned by uid"), "{refused}");

    let lib = prefix.path().join("lib");
    let tree = prefix.path().join(crate::config::TREE);
    std::fs::set_permissions(&tree, std::fs::Permissions::from_mode(0o775)).unwrap();
    assert!(
        judge_tree(prefix.path(), own())
            .err()
            .unwrap()
            .contains("mode 0775")
    );
    std::fs::set_permissions(&tree, std::fs::Permissions::from_mode(0o755)).unwrap();

    let interpreter = prefix.interpreter();
    std::fs::set_permissions(&interpreter, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(
        judge_tree(prefix.path(), own())
            .err()
            .unwrap()
            .contains("not 0755")
    );
    std::fs::remove_file(&interpreter).unwrap();
    std::os::unix::fs::symlink(&crate::scratch::machine().interpreter, &interpreter).unwrap();
    assert!(
        judge_tree(prefix.path(), own())
            .err()
            .unwrap()
            .contains("is a link")
    );

    let fresh = Prefix::new();
    fresh.write_lib(
        "weaver-shell-con-python.closure",
        "# weaver shell-con closure 1\nexec\t/nonexistent-loader\n",
        0o644,
    );
    assert!(
        judge_tree(fresh.path(), own())
            .err()
            .unwrap()
            .contains("does not open")
    );
    fresh.write_lib(
        "weaver-shell-con-python.closure",
        &format!("# weaver shell-con closure 1\nexec\t{}\n", lib.display()),
        0o644,
    );
    assert!(
        judge_tree(fresh.path(), own())
            .err()
            .unwrap()
            .contains("not a regular file")
    );
    fresh.write_lib(
        "weaver-shell-con-python.closure",
        &crate::scratch::closure_text(),
        0o664,
    );
    assert!(
        judge_tree(fresh.path(), own())
            .err()
            .unwrap()
            .contains("mode 0664")
    );
}

/// **Each of the shell's files is judged as the interpreter is**: no link at
/// its last component, a regular file, its owner's, not writable by group or
/// others, and executable; and its SHA-256 is that of what it holds.
///
/// Perturbations: drop any one judgment and its case opens; follow the link;
/// hash anything else.
#[test]
fn a_static_programs_file_is_judged_on_each_fact() {
    use std::os::unix::fs::PermissionsExt;
    let folder = crate::scratch::Folder::new("static");
    let path = folder.0.join("bash");
    let own = nix::unistd::getuid().as_raw();
    let mode = |mode| {
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let fault = |path: &std::path::Path, owner| judge_file(path, owner).expect_err("refused");
    assert!(fault(&path, own).contains("does not open: ENOENT"));
    std::fs::write(&path, b"abc").unwrap();
    for good in [0o755, 0o555, 0o511 | 0o044] {
        mode(good);
        let (_, sha256) = judge_file(&path, own).unwrap();
        assert_eq!(
            sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "{good:o}"
        );
    }
    mode(0o755);
    let other = fault(&path, own + 1);
    assert!(other.contains("is owned by uid"), "{other}");
    for writable in [0o775, 0o757] {
        mode(writable);
        let why = fault(&path, own);
        assert!(why.contains("group- or other-writable"), "{why}");
    }
    for closed in [0o644, 0o744, 0o754] {
        mode(closed);
        let why = fault(&path, own);
        assert!(why.contains("not executable by every account"), "{why}");
    }
    mode(0o755);
    let link = folder.0.join("link");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let why = fault(&link, own);
    assert!(why.contains("does not open: ELOOP"), "{why}");
    let sub = folder.0.join("sub");
    std::fs::create_dir(&sub).unwrap();
    assert!(fault(&sub, own).contains("is not a regular file"));
    let fifo = folder.0.join("fifo");
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::from_bits_truncate(0o755)).unwrap();
    assert!(fault(&fifo, own).contains("is not a regular file"));
}
