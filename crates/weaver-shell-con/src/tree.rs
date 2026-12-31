//! **What start step 7 judges**: the shell's two files ([`judge_file`]), and
//! the interpreter's tree, its manifest and its closure (`weaver-shell-con-
//! Spec` section 3): the manifest read whole and
//! its sha256 taken, the tree's root, `bin` and `bin/python3.10` checked
//! against their rows by type, owner and mode, and the closure file and every
//! row of it opened with no link followed at the last component. The sha256 of
//! every file is the install's to check, not each start's.

use std::io::Read;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use nix::libc;
use sha2::{Digest, Sha256};

use crate::confine::open_judged;

/// The manifest's three header lines, the third's value aside.
const MANIFEST_HEAD: [&str; 2] = ["# weaver shell-con interpreter 1", "# python 3.10.22"];
const LOCK_PREFIX: &str = "# lock ";
const CLOSURE_HEAD: &str = "# weaver shell-con closure 1";
/// A bound on what a start reads of either file: the baseline's tree is
/// 42,865 entries, under 8 MiB of rows.
const READ_BOUND: u64 = 64 << 20;

/// One manifest row's kind, with what it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Dir,
    File { sha256: String, mode: u32 },
    Link { target: String },
}

/// What step 7 opened and read: the descriptors the two domains are built
/// from, and the manifest's sha256 for the start line.
pub struct Tree {
    pub manifest_sha256: String,
    pub root: OwnedFd,
    pub interpreter: OwnedFd,
    pub loader: OwnedFd,
    pub libraries: Vec<OwnedFd>,
}

/// Is `path` a manifest path: components joined by `/`, each neither empty nor
/// `.` nor `..`, in printable ASCII with space allowed?
fn manifest_path(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|component| {
            !component.is_empty()
                && component != "."
                && component != ".."
                && component.bytes().all(|b| (0x20..0x7f).contains(&b))
        })
}

fn lower_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// **Parse a manifest whole**: its three header lines, then rows sorted by
/// path in C order with no path twice, each in its kind's shape. The rows come
/// back with their paths.
pub fn parse_manifest(text: &str) -> Result<Vec<(String, Row)>, String> {
    let mut lines = text.split_terminator('\n');
    for head in MANIFEST_HEAD {
        if lines.next() != Some(head) {
            return Err(format!("the manifest does not begin {head:?}"));
        }
    }
    match lines.next().and_then(|line| line.strip_prefix(LOCK_PREFIX)) {
        Some(lock) if lower_hex(lock, 64) => {}
        _ => return Err("the manifest's third line is not the lock's sha256".to_string()),
    }
    if !text.ends_with('\n') {
        return Err("the manifest does not end in a newline".to_string());
    }
    let mut rows: Vec<(String, Row)> = Vec::new();
    for (number, line) in lines.enumerate() {
        let fault = |why: &str| format!("manifest row {}: {why}", number + 1);
        let fields: Vec<&str> = line.split('\t').collect();
        let [kind, value, mode, path] = fields[..] else {
            return Err(fault("is not four tab-separated fields"));
        };
        if !manifest_path(path) {
            return Err(fault("its path is out of the grammar"));
        }
        let row = match (kind, value, mode) {
            ("dir", "-", "0755") => Row::Dir,
            ("file", sha256, "0755" | "0644") if lower_hex(sha256, 64) => Row::File {
                sha256: sha256.to_string(),
                mode: if mode == "0755" { 0o755 } else { 0o644 },
            },
            ("link", target, "-")
                if !target.is_empty()
                    && !target.starts_with('/')
                    && target.bytes().all(|b| (0x20..0x7f).contains(&b)) =>
            {
                Row::Link {
                    target: target.to_string(),
                }
            }
            _ => return Err(fault("is not a dir, file or link row in its shape")),
        };
        if let Some((last, _)) = rows.last()
            && last.as_bytes() >= path.as_bytes()
        {
            return Err(fault("is not after the row before it in C order"));
        }
        rows.push((path.to_string(), row));
    }
    Ok(rows)
}

/// **Parse a closure file whole**: its header, then rows sorted by path with
/// no path twice, exactly one `exec` row, each path absolute. Answers the
/// loader and the libraries.
pub fn parse_closure(text: &str) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let mut lines = text.split_terminator('\n');
    if lines.next() != Some(CLOSURE_HEAD) || !text.ends_with('\n') {
        return Err(format!("the closure file does not begin {CLOSURE_HEAD:?}"));
    }
    let mut loader = None;
    let mut libraries = Vec::new();
    let mut last: Option<&str> = None;
    for (number, line) in lines.enumerate() {
        let fault = |why: &str| format!("closure row {}: {why}", number + 1);
        let Some((kind, path)) = line.split_once('\t') else {
            return Err(fault("is not two tab-separated fields"));
        };
        if !path.starts_with('/') || path.contains('\t') || !manifest_path(&path[1..]) {
            return Err(fault("its path is not absolute in the grammar"));
        }
        if last.is_some_and(|last| last.as_bytes() >= path.as_bytes()) {
            return Err(fault("is not after the row before it in C order"));
        }
        last = Some(path);
        match kind {
            "exec" if loader.is_none() => loader = Some(PathBuf::from(path)),
            "exec" => return Err(fault("is a second exec row")),
            "read" => libraries.push(PathBuf::from(path)),
            _ => return Err(fault("is neither exec nor read")),
        }
    }
    let loader = loader.ok_or("the closure file has no exec row")?;
    Ok((loader, libraries))
}

/// A file read whole through a descriptor opened without following a link,
/// judged a regular file of `owner`, not group- or other-writable.
fn read_owned(path: &Path, owner: u32, mode: Option<u32>) -> Result<Vec<u8>, String> {
    let file = nix::fcntl::open(
        path,
        nix::fcntl::OFlag::O_RDONLY | nix::fcntl::OFlag::O_NOFOLLOW | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(|errno| format!("{} does not open: {errno}", path.display()))?;
    let stat = nix::sys::stat::fstat(&file)
        .map_err(|errno| format!("{}: fstat: {errno}", path.display()))?;
    judge(&stat, libc::S_IFREG, owner, mode).map_err(|why| format!("{} {why}", path.display()))?;
    let mut bytes = Vec::new();
    std::fs::File::from(file)
        .take(READ_BOUND + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{}: read: {error}", path.display()))?;
    if bytes.len() as u64 > READ_BOUND {
        return Err(format!("{} passes {READ_BOUND} bytes", path.display()));
    }
    Ok(bytes)
}

/// An entry's type, owner and mode against what its row says: `mode` exact
/// where given, else nothing group- or other-writable.
fn judge(
    stat: &libc::stat,
    kind: libc::mode_t,
    owner: u32,
    mode: Option<u32>,
) -> Result<(), String> {
    if stat.st_mode & libc::S_IFMT != kind {
        return Err("is not of its row's type".to_string());
    }
    if stat.st_uid != owner {
        return Err(format!("is owned by uid {}, not {owner}", stat.st_uid));
    }
    let bits = stat.st_mode & 0o7777;
    match mode {
        Some(mode) if bits != mode => Err(format!("is mode {bits:04o}, not {mode:04o}")),
        None if bits & 0o022 != 0 => Err(format!("is mode {bits:04o}, group- or other-writable")),
        _ => Ok(()),
    }
}

/// **Start step 7 for a program that is one static file**: opened with no link
/// followed at its last component, judged on that descriptor a regular file of
/// `owner`, not group- or other-writable and executable by every account, and
/// read whole. Answers the descriptor, which the domains grant, and the
/// SHA-256 of what it holds.
pub fn judge_file(path: &Path, owner: u32) -> Result<(OwnedFd, String), String> {
    let fault = |why: String| format!("{} {why}", path.display());
    // Not blocking, so a FIFO at the path is judged and not waited for.
    let file = nix::fcntl::open(
        path,
        nix::fcntl::OFlag::O_RDONLY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_NONBLOCK
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(|errno| fault(format!("does not open: {errno}")))?;
    let stat = nix::sys::stat::fstat(&file).map_err(|errno| fault(format!("fstat: {errno}")))?;
    if stat.st_mode & libc::S_IFMT != libc::S_IFREG {
        return Err(fault("is not a regular file".to_string()));
    }
    judge(&stat, libc::S_IFREG, owner, None).map_err(fault)?;
    if stat.st_mode & 0o111 != 0o111 {
        let bits = stat.st_mode & 0o7777;
        return Err(fault(format!(
            "is mode {bits:04o}, not executable by every account"
        )));
    }
    let mut file = std::fs::File::from(file);
    let mut hash = Sha256::new();
    let read = std::io::copy(&mut (&mut file).take(READ_BOUND + 1), &mut hash)
        .map_err(|error| fault(format!("read: {error}")))?;
    if read > READ_BOUND {
        return Err(fault(format!("passes {READ_BOUND} bytes")));
    }
    let sha256 = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((OwnedFd::from(file), sha256))
}

/// **Start step 7** under `prefix`, every entry of `owner` (root in
/// production): the manifest, the tree's root, `bin`, `bin/python3.10`, and the
/// closure with every row of it.
pub fn judge_tree(prefix: &Path, owner: u32) -> Result<Tree, String> {
    let lib = prefix.join("lib");
    let manifest = read_owned(&lib.join("weaver-shell-con-python.manifest"), owner, None)?;
    let manifest_sha256: String = Sha256::digest(&manifest)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let text =
        std::str::from_utf8(&manifest).map_err(|_| "the manifest is not text".to_string())?;
    let rows = parse_manifest(text)?;
    let row = |path: &str| {
        rows.iter()
            .find(|(at, _)| at == path)
            .map(|(_, row)| row.clone())
            .ok_or_else(|| format!("the manifest has no row for {path}"))
    };
    let tree_path = prefix.join(crate::config::TREE);
    let root = open_judged(&tree_path, |stat| {
        judge(stat, libc::S_IFDIR, owner, Some(0o755)).err()
    })?;
    if row("bin")? != Row::Dir {
        return Err("the manifest's bin is not a dir row".to_string());
    }
    open_judged(&tree_path.join("bin"), |stat| {
        judge(stat, libc::S_IFDIR, owner, Some(0o755)).err()
    })?;
    let Row::File { mode, .. } = row("bin/python3.10")? else {
        return Err("the manifest's bin/python3.10 is not a file row".to_string());
    };
    let interpreter = open_judged(&tree_path.join("bin/python3.10"), |stat| {
        judge(stat, libc::S_IFREG, owner, Some(mode)).err()
    })?;
    let closure = read_owned(
        &lib.join("weaver-shell-con-python.closure"),
        owner,
        Some(0o644),
    )?;
    let text = std::str::from_utf8(&closure).map_err(|_| "the closure is not text".to_string())?;
    let (loader_path, library_paths) = parse_closure(text)?;
    let regular = |stat: &libc::stat| {
        (stat.st_mode & libc::S_IFMT != libc::S_IFREG).then(|| "is not a regular file".to_string())
    };
    let loader = open_judged(&loader_path, regular)?;
    let libraries = library_paths
        .iter()
        .map(|path| open_judged(path, regular))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Tree {
        manifest_sha256,
        root,
        interpreter,
        loader,
        libraries,
    })
}

#[cfg(test)]
mod tests;
