//! **The model's check at pairing**, per `weaver-admin-Spec` section 4 (the
//! model's check at pairing) and `weaver-admin-operator-contract` section
//! 8.13, on the operator's ruling of 2026-12-09, who chose "admin-con checks
//! at pairing as root, with a new ask, overriding the #456 rule for this one
//! check".
//!
//! [`check`] confirms the serving decode binding's base against the binding's
//! `file-type` and `sha256` (`weaver-types-Spec` section 2), reading as root
//! beneath one models root alone. It is a function of its roots, the owner
//! standing for root, the directory the ancestors are judged from, and the
//! agent account's ids, so its instruments run with a scratch root: the verb
//! passes the agent's models root and `<prefix>/models`, uid 0, `/` and the
//! agent account, and no
//! environment variable reaches the root program (the Spec election of
//! 2026-12-10, point 5).
//!
//! **The SPU's resolution is duplicated here**, its split pattern, container
//! selection and canonical walk (`weaver-spu-Spec` section 3, `artifact.rs`
//! in the SPU crate), since this crate links no organ (the election's point
//! 8). Names come from the entries as written, as the SPU's do.
//!
//! **The order of its refusals** (the election's point 4): the walk, with
//! custody judged on every file and directory before any byte is read, then
//! the digest's shape against the count of files, then one read of each file
//! in order, a header's precision judged from that read's opening bytes and
//! refusing at once, the digests compared after the last file, then the
//! later listings and the final resolutions.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use nix::errno::Errno;
use nix::fcntl::{OFlag, OpenHow, ResolveFlag, openat2, readlinkat};
use nix::sys::stat::{FileStat, SFlag, fstat};
use sha2::{Digest as _, Sha256};
use weaver_types::{
    BaseDigest, FileType, LifecycleAnswer, LifecycleRefusal, ModelBinding, ModelCheck,
};

/// **`check-model`, steps 1 to 5 of Spec section 4**: under the invocation
/// lock, with the agent down, the declaration read and parsed alone, then the
/// check over the serving decode binding, reading beneath the agent's models
/// root (its root's `models-root`, judged here alone) or the stack's own
/// `<prefix>/models`, `<prefix>` the worker's (the
/// election's point 6), judged against the agent's own account.
pub(crate) fn run(
    config: &crate::ServiceConfig,
    agent: &weaver_types::AgentName,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    // **The models root is judged here alone** (Spec section 9): a file out
    // of shape refuses this verb before any lock, and no other verb reads it.
    let models_root = crate::models_root(&config.models_root, &config.models_root_guarded())
        .map_err(|failure| {
            diag!("weaver-admin: check-model: {failure}");
            LifecycleRefusal::ConfigInvalid { field: None }
        })?;
    let run_directory = config.run_directory();
    let _invocation = crate::start::take_invocation_lock(
        &run_directory,
        crate::verb_table::HolderVerb::CheckModel,
    )?;
    // The run lock is probed and let go: held means the agent stands, and a
    // read of the whole base must not hold the invocation lock against its
    // unload (Spec section 7's table, `check-model`).
    if crate::start::take_run_lock(&run_directory)?.is_none() {
        return Err(LifecycleRefusal::AgentRunning);
    }
    crate::require_unloaded(config)?;
    let source = crate::read_declaration(config)?;
    let declaration = crate::inventory::parse_declaration(&source)?;
    // A diagnostic declaration has no serving decode binding to confirm
    // (operator contract section 8.13, not opened), though its parse admits
    // both members. Absence of the kind means serving.
    if matches!(
        declaration.binding_kind,
        Some(weaver_types::BindingKind::Diagnostic)
    ) {
        diag!(
            "weaver-admin: check-model: the declaration is diagnostic, and the check confirms a serving binding alone"
        );
        return Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("binding-kind".into())),
        });
    }
    let binding = &declaration.spu_instruction.decoder.model_binding;
    let roots = Roots {
        roots: models_roots(&models_root, &config.worker),
        root_owner: 0,
        ancestors_from: PathBuf::from("/"),
    };
    // The judgments on the declaration alone come before the account is
    // looked up, so a path off both roots refuses as such on any box.
    admit(binding, &roots)?;
    let account = agent_account(&crate::inventory::identity_for(agent))?;
    check(binding, &roots, &account)
}

/// The two models roots: the agent's root's `models-root` (Spec section 9),
/// and `<prefix>/models` where the worker is `<prefix>/bin/worker`, as the
/// start step finds the loop's grant beside it.
fn models_roots(models_root: &Path, worker: &Path) -> Vec<PathBuf> {
    let mut roots = vec![models_root.to_path_buf()];
    if let Some(prefix) = worker.parent().and_then(Path::parent) {
        roots.push(prefix.join("models"));
    }
    roots
}

/// **The agent's account by name**, its uid, the group of its own name the
/// start step runs the worker under, its passwd primary group and every
/// supplementary group. An account or a named group that does not resolve
/// refuses `BoundaryUnverified`, since custody cannot be judged without it:
/// a gid too few admits a file the worker can write.
fn agent_account(name: &str) -> Result<Account, LifecycleRefusal> {
    let unresolved = |what: &str| {
        diag!("weaver-admin: check-model: the account {name} {what}");
        LifecycleRefusal::BoundaryUnverified
    };
    let user = nix::unistd::User::from_name(name)
        .ok()
        .flatten()
        .ok_or_else(|| unresolved("does not resolve"))?;
    let c_name = std::ffi::CString::new(name).map_err(|_| unresolved("is not a name"))?;
    let held = nix::unistd::getgrouplist(&c_name, user.gid)
        .map_err(|_| unresolved("has groups that do not read"))?;
    let named = nix::unistd::Group::from_name(name)
        .ok()
        .flatten()
        .ok_or_else(|| unresolved("has no group of its name"))?;
    let held: Vec<u32> = held.into_iter().map(|gid| gid.as_raw()).collect();
    Ok(Account {
        uid: user.uid.as_raw(),
        gids: account_gids(user.gid.as_raw(), named.gid.as_raw(), &held),
    })
}

/// The gids custody is judged against: the passwd primary, the named group
/// the worker runs under, and the supplementary set, sorted and distinct.
/// Apart from the lookups so the join is watched.
fn account_gids(primary: u32, named: u32, held: &[u32]) -> Vec<u32> {
    let mut gids = vec![primary, named];
    gids.extend_from_slice(held);
    gids.sort_unstable();
    gids.dedup();
    gids
}

/// **The models root where the agent's root names none**, the model mount
/// of `weaver-admin-Spec-vm-environment` section 1 (Spec section 9).
pub(crate) const MODELS_ROOT_DEFAULT: &str = "/mnt/weaver/models";

/// **The header read's bound**, the safetensors format's own header bound,
/// held on either format (Spec section 4, step 3).
pub(crate) const HEADER_BOUND: u64 = 100_000_000;

/// How many times an `EAGAIN` from `openat2` is retried before it counts as a
/// failure (Spec section 4, step 2): the kernel answers it on a `..`
/// component when a rename or a mount moved during the lookup.
const EAGAIN_RETRIES: u32 = 8;

/// The read's chunk.
const CHUNK: usize = 1 << 20;

/// The links one route may follow, the kernel's own bound (`MAXSYMLINKS`).
const ROUTE_HOPS: u32 = 40;

/// **Why a file of the artifact could not be read as root**: the closed list
/// `weaver-admin-operator-contract` section 8.13 names (the election's point
/// 2), each one `ModelUnread`'s `reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The artifact path is relative, holds `.` or `..`, or lies off both
    /// models roots.
    OffMount,
    /// A directory above the root is not root's or is writable by its group
    /// or others, a file has a second hard link, or the agent's account owns
    /// or can write a file or directory of the artifact, or one carries an
    /// access ACL.
    Custody,
    /// A path does not resolve.
    Unresolved,
    /// A file is not a regular file.
    NotRegular,
    /// A path leads off the root: an escape, a crossed mount, or an absolute
    /// link.
    OffRoot,
    /// A link loops, or a directory of the walk is one already open on its
    /// path.
    Loop,
    /// A file resolved and could not be opened or read.
    Unreadable,
    /// An entry was added, removed or renamed in a directory of the walk
    /// between its two listings.
    Changed,
    /// A path the check resolved no longer names the object it opened.
    Replaced,
    /// A header runs past [`HEADER_BOUND`].
    HeaderBound,
    /// A header does not parse.
    HeaderUnparsed,
    /// A directory's top level holds no container, or several that are not
    /// one split.
    Ambiguous,
}

impl Reason {
    /// Every reason, in the contract's order.
    #[cfg(test)]
    pub(crate) const ALL: [Reason; 12] = [
        Reason::OffMount,
        Reason::Custody,
        Reason::Unresolved,
        Reason::NotRegular,
        Reason::OffRoot,
        Reason::Loop,
        Reason::Unreadable,
        Reason::Changed,
        Reason::Replaced,
        Reason::HeaderBound,
        Reason::HeaderUnparsed,
        Reason::Ambiguous,
    ];

    /// The word the refusal carries.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Reason::OffMount => "off-mount",
            Reason::Custody => "custody",
            Reason::Unresolved => "unresolved",
            Reason::NotRegular => "not-regular",
            Reason::OffRoot => "off-root",
            Reason::Loop => "loop",
            Reason::Unreadable => "unreadable",
            Reason::Changed => "changed",
            Reason::Replaced => "replaced",
            Reason::HeaderBound => "header-bound",
            Reason::HeaderUnparsed => "header-unparsed",
            Reason::Ambiguous => "ambiguous",
        }
    }
}

/// **Where the check may read, and whose custody it judges.** The verb passes
/// the root's `models-root` and the stack's `<prefix>/models`, uid 0 and `/`.
#[derive(Debug, Clone)]
pub(crate) struct Roots {
    /// The models roots, absolute.
    pub(crate) roots: Vec<PathBuf>,
    /// The owner every directory above a root must have.
    pub(crate) root_owner: u32,
    /// The directory the ancestors are judged from, itself included: `/`.
    pub(crate) ancestors_from: PathBuf,
}

/// **The agent's own account**, whose custody of a file refuses it.
#[derive(Debug, Clone)]
pub(crate) struct Account {
    pub(crate) uid: u32,
    /// The primary group and every supplementary group.
    pub(crate) gids: Vec<u32>,
}

fn unread(path: &Path, reason: Reason) -> LifecycleRefusal {
    diag!(
        "weaver-admin: check-model: {} could not be read as root ({})",
        path.display(),
        reason.word()
    );
    LifecycleRefusal::ModelUnread {
        path: path.display().to_string(),
        reason: reason.word().to_owned(),
    }
}

fn mismatch(check: ModelCheck, declared: String, found: String, path: &Path) -> LifecycleRefusal {
    diag!(
        "weaver-admin: check-model: {} differs from the binding: declared {declared}, found {found}",
        path.display()
    );
    LifecycleRefusal::ModelMismatch {
        check,
        declared,
        found,
        path: path.display().to_string(),
    }
}

/// A missing member of the binding, which a diagnostic declaration may omit
/// and the check cannot run without.
fn missing(member: &str) -> LifecycleRefusal {
    LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName(format!(
            "spu-instruction.decoder.model-binding.{member}"
        ))),
    }
}

/// **The check, steps 2 to 5 of Spec section 4** over a parsed binding.
pub(crate) fn check(
    binding: &ModelBinding,
    roots: &Roots,
    account: &Account,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    check_watched(binding, roots, account, &mut |_| {})
}

/// **This process's soft limit of open files becomes its hard one**: the walk
/// holds every file and folder of the artifact open to the check's end, and a
/// root shell begins with room for 1024. A limit that does not move is no
/// fault of its own, since the walk answers for a file it cannot open.
fn raise_open_files() {
    use nix::libc::{RLIMIT_NOFILE, getrlimit, rlimit, setrlimit};
    let mut limit = rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit and setrlimit write and read the one rlimit here.
    unsafe {
        if getrlimit(RLIMIT_NOFILE, &mut limit) == 0 && limit.rlim_cur < limit.rlim_max {
            limit.rlim_cur = limit.rlim_max;
            setrlimit(RLIMIT_NOFILE, &limit);
        }
    }
}

/// A point of the check that the instruments change an entry at.
enum At {
    /// The path's every directory was judged, and its object is not yet open.
    Judged,
    /// The last digest is read, and no directory is listed again yet.
    Digested,
    /// One directory was listed again, and the next one not yet. The
    /// artifact's own is the first.
    Relisted,
}

/// [`check`], with `watch` run at each [`At`].
fn check_watched(
    binding: &ModelBinding,
    roots: &Roots,
    account: &Account,
    watch: &mut dyn FnMut(At),
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let Admitted {
        digest,
        file_type,
        root,
        relative,
    } = admit(binding, roots)?;
    raise_open_files();
    let artifact = Path::new(&binding.artifact.0);
    let root_fd = open_root(&root, roots)?;
    let mut walk = Walk {
        root: root_fd.as_fd(),
        root_path: &root,
        account,
        files: Vec::new(),
        directories: Vec::new(),
        watch,
    };
    let top = walk.resolve(&relative)?;
    // A reference written with a trailing slash names a directory: the SPU's
    // look at it refuses `NotADirectory` as unresolvable where it is a file,
    // though the components as written carry no slash.
    if binding.artifact.0.ends_with('/') && matches!(top, Resolved::File(_)) {
        return Err(unread(artifact, Reason::Unresolved));
    }
    let plan = match top {
        Resolved::Directory(directory) => {
            let mut stack = vec![directory.identity];
            walk.list(directory, &mut stack)?;
            walk.directory_plan(&relative)?
        }
        Resolved::File(file) => walk.file_plan(&relative, file)?,
    };
    // The digest's shape against the count of files, before any byte is read.
    let digests = digest.digests();
    let shaped = match digest {
        BaseDigest::File(_) => walk.files.len() == 1,
        BaseDigest::Shards(list) => walk.files.len() > 1 && list.len() == walk.files.len(),
    };
    if !shaped {
        return Err(mismatch(
            ModelCheck::BaseSha256,
            digests.len().to_string(),
            walk.files.len().to_string(),
            artifact,
        ));
    }
    // Steps 3 and 4: one read of each file, the header from its opening bytes.
    let mut found = Vec::with_capacity(walk.files.len());
    let mut format = None;
    let mut wanted_seen = false;
    let mut chat = None;
    let mut all_dtypes = BTreeSet::new();
    for (index, file) in walk.files.iter_mut().enumerate() {
        let role = plan.role(index, format);
        let path = root.join(&file.relative);
        let size = file.size;
        let (sha256, header) = read_once(&mut file.read, size, role, &path)?;
        // The first container's header fixes the format, and a later shard
        // whose header is of the other format is no shard of that split.
        let this = match &header {
            Some(Header::Gguf(_)) => Some(Format::Gguf),
            Some(Header::Safetensors(_)) => Some(Format::Safetensors),
            None => None,
        };
        if this.is_some() && format.is_some() && this != format {
            return Err(unread(&path, Reason::HeaderUnparsed));
        }
        match header {
            Some(Header::Gguf(keys)) => {
                format = Some(Format::Gguf);
                judge_gguf(file_type, keys.file_type, &path)?;
                chat = Some((keys, path));
            }
            Some(Header::Safetensors(dtypes)) => {
                format = Some(Format::Safetensors);
                wanted_seen |= judge_safetensors(file_type, &dtypes, &path)?;
                all_dtypes.extend(dtypes);
            }
            None => {}
        }
        found.push(sha256);
    }
    if format == Some(Format::Safetensors) && !wanted_seen {
        let first = plan
            .containers
            .first()
            .map(|index| root.join(&walk.files[*index].relative));
        return Err(mismatch(
            ModelCheck::FileType,
            file_type.name().to_owned(),
            dtype_text(&all_dtypes),
            first.as_deref().unwrap_or(artifact),
        ));
    }
    for ((file, declared), sha256) in walk.files.iter().zip(&digests).zip(&found) {
        if *declared != sha256 {
            return Err(mismatch(
                ModelCheck::BaseSha256,
                (*declared).to_owned(),
                sha256.clone(),
                &root.join(&file.relative),
            ));
        }
    }
    // The digests hold, so this is the file the operator named: now whether
    // the agent was tested with its chat form.
    if let Some((keys, path)) = chat {
        judge_chat_form(keys, &path)?;
    }
    // Step 4, last. Each directory is listed again twice, and the final
    // resolutions stand between: where neither pass finds a difference, every
    // directory and every name stood as the check read them at one moment.
    (walk.watch)(At::Digested);
    walk.relist()?;
    walk.resolve_again(&relative, top_identity(&walk, &relative))?;
    walk.relist()?;
    Ok(LifecycleAnswer::ModelChecked {
        file_type,
        files: walk.files.len() as u64,
        artifact: binding.artifact.0.clone(),
    })
}

/// What the declaration alone admits: both members, and the artifact's root
/// and its path beneath it.
struct Admitted<'a> {
    digest: &'a BaseDigest,
    file_type: FileType,
    root: PathBuf,
    relative: PathBuf,
}

/// **The judgments on the binding alone**: both members present (step 1),
/// then the artifact absolute and beneath one models root, judged on its
/// components as written (step 2), else `off-mount`.
fn admit<'a>(binding: &'a ModelBinding, roots: &Roots) -> Result<Admitted<'a>, LifecycleRefusal> {
    let digest = binding.sha256.as_ref().ok_or_else(|| missing("sha256"))?;
    let file_type = binding.file_type.ok_or_else(|| missing("file-type"))?;
    let (root, relative) = beneath_a_root(&binding.artifact.0, &roots.roots)
        .ok_or_else(|| unread(Path::new(&binding.artifact.0), Reason::OffMount))?;
    Ok(Admitted {
        digest,
        file_type,
        root,
        relative,
    })
}

/// The artifact's own identity, from the walk's record of it.
fn top_identity(walk: &Walk<'_>, relative: &Path) -> Identity {
    walk.directories
        .iter()
        .find(|directory| directory.relative == relative)
        .map(|directory| directory.identity)
        .or_else(|| {
            walk.files
                .iter()
                .find(|file| file.relative == relative)
                .map(|file| file.identity)
        })
        .expect("the walk recorded the artifact it resolved")
}

/// **The artifact's root and its path beneath it**, judged on the components
/// as written: absolute, no `.` or `..`, and strictly beneath one root.
fn beneath_a_root(artifact: &str, roots: &[PathBuf]) -> Option<(PathBuf, PathBuf)> {
    let parts = written_components(artifact)?;
    // **The deepest root that holds the artifact**: the configured root may
    // hold `<prefix>/models` beneath it, and an artifact beneath that is
    // judged from it, the stack's own root.
    roots
        .iter()
        .filter_map(|root| {
            let root_parts = written_components(root.to_str()?)?;
            (parts.len() > root_parts.len() && parts[..root_parts.len()] == root_parts[..]).then(
                || {
                    (
                        root_parts.len(),
                        root.clone(),
                        parts[root_parts.len()..].iter().collect::<PathBuf>(),
                    )
                },
            )
        })
        .max_by_key(|(depth, _, _)| *depth)
        .map(|(_, root, relative)| (root, relative))
}

/// A path's components as written, or nothing where it is relative or holds
/// `.` or `..`. Empty components, a doubled slash's, are no component.
fn written_components(path: &str) -> Option<Vec<&str>> {
    let rest = path.strip_prefix('/')?;
    let parts: Vec<&str> = rest.split('/').filter(|part| !part.is_empty()).collect();
    (!parts.iter().any(|part| *part == "." || *part == "..")).then_some(parts)
}

/// **The root's descriptor**, opened from [`Roots::ancestors_from`] one
/// component at a time with no link followed, every directory above the root
/// judged owned by the root owner and writable by neither its group nor
/// others. The root itself is opened as a directory, which triggers an
/// automount where one stands, and may be written by the pull's account.
fn open_root(root: &Path, roots: &Roots) -> Result<OwnedFd, LifecycleRefusal> {
    let from = roots.ancestors_from.to_str().and_then(written_components);
    let to = root.to_str().and_then(written_components);
    let (Some(from), Some(to)) = (from, to) else {
        return Err(unread(root, Reason::OffMount));
    };
    if to.len() <= from.len() || to[..from.len()] != from[..] {
        return Err(unread(root, Reason::OffMount));
    }
    let flags = OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC;
    let how = || {
        OpenHow::new()
            .flags(flags)
            .resolve(ResolveFlag::RESOLVE_NO_SYMLINKS)
    };
    let opened = |path: &Path, result: nix::Result<OwnedFd>| {
        result.map_err(|errno| {
            unread(
                path,
                match errno {
                    Errno::ENOENT | Errno::ENOTDIR => Reason::Unresolved,
                    // A link on the way to the root is a path another
                    // account could redirect.
                    Errno::ELOOP => Reason::Custody,
                    _ => Reason::Unreadable,
                },
            )
        })
    };
    let mut path = roots.ancestors_from.clone();
    let mut fd = opened(&path, openat2(nix::fcntl::AT_FDCWD, &path, how()))?;
    for component in &to[from.len()..] {
        let stat = fstat(&fd).map_err(|_| unread(&path, Reason::Unreadable))?;
        if stat.st_uid != roots.root_owner || stat.st_mode & 0o022 != 0 {
            return Err(unread(&path, Reason::Custody));
        }
        path.push(component);
        fd = opened(&path, openat2(&fd, *component, how()))?;
    }
    Ok(fd)
}

/// A file or directory's identity, by `st_dev` and `st_ino`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    dev: u64,
    ino: u64,
}

impl Identity {
    fn of(stat: &FileStat) -> Identity {
        Identity {
            dev: stat.st_dev,
            ino: stat.st_ino,
        }
    }
}

/// One file of the artifact, opened read-only once its custody was judged.
struct ArtifactFile {
    relative: PathBuf,
    identity: Identity,
    /// The size `fstat` gave at the open the bytes are read through, where
    /// the read stops.
    size: u64,
    read: std::fs::File,
}

/// One directory of the walk, its first listing kept for the second.
struct Directory {
    relative: PathBuf,
    identity: Identity,
    listing: nix::dir::Dir,
    names: Vec<OsString>,
}

enum Resolved {
    File(ArtifactFile),
    Directory(Directory),
}

/// What a judged path ended at.
enum RouteEnd {
    /// A directory, open to be listed, its custody judged.
    Directory(OwnedFd, Identity),
    /// Anything else: its name, its directory's descriptor, whose custody was
    /// judged, and what the name stood for then, held so that its inode number
    /// passes to nothing else.
    Other {
        parent: OwnedFd,
        name: OsString,
        pinned: OwnedFd,
        stat: FileStat,
    },
}

/// The container's format, by the first container's header: `GGUF`, else
/// safetensors, as the SPU's header read decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Gguf,
    Safetensors,
}

/// The containers, indices into [`Walk::files`] in split order: the files
/// whose headers say the precision.
struct Plan {
    containers: Vec<usize>,
}

/// What a file's read parses from its opening bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// No header: a sidecar.
    Bytes,
    /// A container, whose format its first bytes say.
    Container,
    /// A later shard of a GGUF split: its header is not parsed, since it
    /// carries the split's keys alone, but its first four bytes must be the
    /// GGUF magic, so a shard of the other format is no shard of the split.
    LaterGguf,
}

impl Plan {
    /// **Whose header a read parses**: the first container's, which says the
    /// format, then every later shard's of a safetensors split. A GGUF's
    /// precision is read from its first shard alone, since a split's later
    /// shards carry its `split.*` keys alone, and is confirmed for them by
    /// their digests, each later shard's magic read to hold the format. The
    /// walk's order reads the first shard before the
    /// later ones, their zero-padded names sorting in split order.
    fn role(&self, index: usize, format: Option<Format>) -> Role {
        let first = self.containers.first() == Some(&index);
        let later = !first && self.containers.contains(&index);
        if first || (later && format == Some(Format::Safetensors)) {
            Role::Container
        } else if later && format == Some(Format::Gguf) {
            Role::LaterGguf
        } else {
            Role::Bytes
        }
    }
}

struct Walk<'a> {
    root: BorrowedFd<'a>,
    root_path: &'a Path,
    account: &'a Account,
    /// The files in the order the weights hash reads them.
    files: Vec<ArtifactFile>,
    /// The directories the walk listed, the artifact's first.
    directories: Vec<Directory>,
    watch: &'a mut dyn FnMut(At),
}

impl Walk<'_> {
    fn path(&self, relative: &Path) -> PathBuf {
        self.root_path.join(relative)
    }

    /// **One path beneath the root, resolved and judged**: its route judged,
    /// then a directory listed, or a regular file opened read-only and judged
    /// for custody before it is read. **Each is opened from the directory that
    /// the judgment ended in**, and never by its path again, so what is opened
    /// is what was judged.
    fn resolve(&mut self, relative: &Path) -> Result<Resolved, LifecycleRefusal> {
        let path = self.path(relative);
        let end = self.judge_route(relative)?;
        (self.watch)(At::Judged);
        // `_pinned` stands until the opened file is compared with the judged one.
        let (parent, name, _pinned, stat) = match end {
            RouteEnd::Directory(fd, identity) => {
                let listing =
                    nix::dir::Dir::from_fd(fd).map_err(|_| unread(&path, Reason::Unreadable))?;
                return Ok(Resolved::Directory(Directory {
                    relative: relative.to_path_buf(),
                    identity,
                    listing,
                    names: Vec::new(),
                }));
            }
            RouteEnd::Other {
                parent,
                name,
                pinned,
                stat,
            } => (parent, name, pinned, stat),
        };
        if SFlag::from_bits_truncate(stat.st_mode & SFlag::S_IFMT.bits()) != SFlag::S_IFREG {
            return Err(unread(&path, Reason::NotRegular));
        }
        // A hard link carries another file's inode beneath the root, and no
        // path rule sees it.
        if stat.st_nlink > 1 {
            return Err(unread(&path, Reason::Custody));
        }
        let fd = open_beneath(
            parent.as_fd(),
            Path::new(&name),
            OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK,
        )
        .map_err(|errno| unread(&path, reason_of(errno)))?;
        let opened = fstat(&fd).map_err(|_| unread(&path, Reason::Unreadable))?;
        if Identity::of(&opened) != Identity::of(&stat) {
            return Err(unread(&path, Reason::Replaced));
        }
        self.judge_custody(&opened, fd.as_fd(), &path)?;
        Ok(Resolved::File(ArtifactFile {
            relative: relative.to_path_buf(),
            identity: Identity::of(&opened),
            size: opened.st_size as u64,
            read: std::fs::File::from(fd),
        }))
    }

    /// **Every directory the path's resolution passes, judged for custody**:
    /// the root, each directory between it and the file, and each directory
    /// a link's target is reached through, so no directory the agent's
    /// account can write lets it put another file under a name the check
    /// confirmed. The path is resolved by hand one component at a time
    /// beneath the root, each relative link's target read and resolved in
    /// its place, up to [`ROUTE_HOPS`] links. A `..` that would leave the
    /// root refuses `off-root`, as do an absolute link and a crossed mount.
    /// Answers what the path ended at.
    fn judge_route(&self, relative: &Path) -> Result<RouteEnd, LifecycleRefusal> {
        let root = open_beneath(
            self.root,
            Path::new("."),
            OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NONBLOCK,
        )
        .map_err(|errno| unread(self.root_path, reason_of(errno)))?;
        let stat = fstat(&root).map_err(|_| unread(self.root_path, Reason::Unreadable))?;
        self.judge_custody(&stat, root.as_fd(), self.root_path)?;
        let mut chain = vec![(root, PathBuf::new(), Identity::of(&stat))];
        let mut pending: std::collections::VecDeque<OsString> = relative
            .components()
            .map(|component| component.as_os_str().to_owned())
            .collect();
        let mut hops = 0;
        while let Some(name) = pending.pop_front() {
            if name == "." {
                continue;
            }
            let (here_fd, here, _) = chain.last().expect("the root stays on the chain");
            if name == ".." {
                if chain.len() == 1 {
                    return Err(unread(&self.path(relative), Reason::OffRoot));
                }
                chain.pop();
                continue;
            }
            let at = here.join(&name);
            let path = self.path(&at);
            let pinned = open_beneath(
                here_fd.as_fd(),
                Path::new(&name),
                OFlag::O_PATH | OFlag::O_NOFOLLOW,
            )
            .map_err(|errno| unread(&path, reason_of(errno)))?;
            let stat = fstat(&pinned).map_err(|_| unread(&path, Reason::Unreadable))?;
            let kind = SFlag::from_bits_truncate(stat.st_mode & SFlag::S_IFMT.bits());
            if kind == SFlag::S_IFLNK {
                hops += 1;
                if hops > ROUTE_HOPS {
                    return Err(unread(&path, Reason::Loop));
                }
                let target =
                    readlinkat(&pinned, "").map_err(|_| unread(&path, Reason::Unreadable))?;
                let target = PathBuf::from(target);
                if target.is_absolute() {
                    return Err(unread(&path, Reason::OffRoot));
                }
                for component in target.components().rev() {
                    pending.push_front(component.as_os_str().to_owned());
                }
            } else if kind == SFlag::S_IFDIR {
                let fd = open_beneath(
                    pinned.as_fd(),
                    Path::new("."),
                    OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NONBLOCK,
                )
                .map_err(|errno| unread(&path, reason_of(errno)))?;
                let opened = fstat(&fd).map_err(|_| unread(&path, Reason::Unreadable))?;
                if Identity::of(&opened) != Identity::of(&stat) {
                    return Err(unread(&path, Reason::Replaced));
                }
                self.judge_custody(&opened, fd.as_fd(), &path)?;
                chain.push((fd, at, Identity::of(&opened)));
            } else if pending.is_empty() {
                let (parent, _, _) = chain.pop().expect("the root stays on the chain");
                return Ok(RouteEnd::Other {
                    parent,
                    name,
                    pinned,
                    stat,
                });
            } else {
                return Err(unread(&path, Reason::Unresolved));
            }
        }
        let (fd, _, identity) = chain.pop().expect("the root stays on the chain");
        Ok(RouteEnd::Directory(fd, identity))
    }

    /// **The agent's own account must not hold it** (Spec section 4, step 2):
    /// owned by the agent's uid, or writable by it, one of its groups or
    /// others, refuses, and so does an access ACL, which the mode bits cannot
    /// speak for (the election's point 7).
    fn judge_custody(
        &self,
        stat: &FileStat,
        fd: BorrowedFd<'_>,
        path: &Path,
    ) -> Result<(), LifecycleRefusal> {
        if held_by(stat, self.account) {
            return Err(unread(path, Reason::Custody));
        }
        match has_access_acl(fd) {
            Ok(false) => Ok(()),
            Ok(true) => Err(unread(path, Reason::Custody)),
            Err(()) => Err(unread(path, Reason::Unreadable)),
        }
    }

    /// **The canonical walk** (`weaver-spu-Spec` section 3): every regular
    /// file beneath the directory in sorted name order, dot-entries and all
    /// under them aside, links followed and their targets read under the
    /// link's name. A directory already open on the walk's path refuses as a
    /// loop.
    fn list(
        &mut self,
        mut directory: Directory,
        stack: &mut Vec<Identity>,
    ) -> Result<(), LifecycleRefusal> {
        let path = self.path(&directory.relative);
        let names =
            entries(&mut directory.listing).map_err(|_| unread(&path, Reason::Unreadable))?;
        directory.names = names.clone();
        let relative = directory.relative.clone();
        self.directories.push(directory);
        for name in names {
            let entry = relative.join(&name);
            match self.resolve(&entry)? {
                Resolved::File(file) => self.files.push(file),
                Resolved::Directory(inner) => {
                    if stack.contains(&inner.identity) {
                        return Err(unread(&self.path(&entry), Reason::Loop));
                    }
                    stack.push(inner.identity);
                    self.list(inner, stack)?;
                    stack.pop();
                }
            }
        }
        Ok(())
    }

    /// **A directory's containers**, selected as the SPU's resolution selects
    /// them: at its top level, the regular files whose names end `.gguf` or
    /// `.safetensors`, one, or the shards of one split. Any other set is
    /// ambiguous.
    fn directory_plan(&self, relative: &Path) -> Result<Plan, LifecycleRefusal> {
        let top: Vec<usize> = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, file)| file.relative.parent() == Some(relative))
            .filter(|(_, file)| {
                file.relative
                    .extension()
                    .is_some_and(|extension| extension == "gguf" || extension == "safetensors")
            })
            .map(|(index, _)| index)
            .collect();
        let ambiguous = || unread(&self.path(relative), Reason::Ambiguous);
        let containers = match top.len() {
            0 => return Err(ambiguous()),
            // One shard of a larger split is a partial set, which the SPU's
            // pin refuses as unresolvable at the missing shard.
            1 => match split_pattern(&self.files[top[0]].relative) {
                Some((stem, count, suffix, position)) if count > 1 => {
                    let missing = if position == 1 { 2 } else { 1 };
                    let name = shard_name(&stem, missing, count, suffix);
                    return Err(unread(&self.path(&name), Reason::Unresolved));
                }
                _ => top,
            },
            _ => {
                let mut shards = Vec::with_capacity(top.len());
                for index in &top {
                    let split =
                        split_pattern(&self.files[*index].relative).ok_or_else(ambiguous)?;
                    shards.push((split, *index));
                }
                let ((stem, count, suffix, _), _) = &shards[0];
                let (stem, count, suffix) = (stem.clone(), *count, *suffix);
                if !shards
                    .iter()
                    .all(|((s, c, x, _), _)| *s == stem && *c == count && *x == suffix)
                    || shards.len() != count as usize
                {
                    return Err(ambiguous());
                }
                shards.sort_by_key(|((_, _, _, position), _)| *position);
                shards.into_iter().map(|(_, index)| index).collect()
            }
        };
        Ok(Plan { containers })
    }

    /// **A file reference's files**: the file, or where its name carries the
    /// split pattern, every shard of its split in split order, each judged as
    /// the file was.
    fn file_plan(&mut self, relative: &Path, file: ArtifactFile) -> Result<Plan, LifecycleRefusal> {
        match split_pattern(relative) {
            None => self.files.push(file),
            Some((stem, count, suffix, _)) => {
                drop(file);
                for position in 1..=count {
                    let name = shard_name(&stem, position, count, suffix);
                    match self.resolve(&name)? {
                        Resolved::File(shard) => self.files.push(shard),
                        Resolved::Directory(_) => {
                            return Err(unread(&self.path(&name), Reason::NotRegular));
                        }
                    }
                }
            }
        }
        Ok(Plan {
            containers: (0..self.files.len()).collect(),
        })
    }

    /// **One listing more** of each directory the walk listed, through its
    /// own descriptor: an entry added, removed or renamed since the first
    /// refuses naming it.
    fn relist(&mut self) -> Result<(), LifecycleRefusal> {
        for directory in &mut self.directories {
            let path = self.root_path.join(&directory.relative);
            let again =
                entries(&mut directory.listing).map_err(|_| unread(&path, Reason::Unreadable))?;
            let before: BTreeSet<&OsString> = directory.names.iter().collect();
            let after: BTreeSet<&OsString> = again.iter().collect();
            if let Some(name) = before.symmetric_difference(&after).next() {
                return Err(unread(&path.join(name), Reason::Changed));
            }
            (self.watch)(At::Relisted);
        }
        Ok(())
    }

    /// **Every path the check resolved, resolved again** from the root's
    /// descriptor: the artifact's, each directory's the walk listed, and each
    /// file's, every shard and every link's target included. Each must name
    /// the object the check opened.
    fn resolve_again(&self, relative: &Path, artifact: Identity) -> Result<(), LifecycleRefusal> {
        let named = std::iter::once((relative, artifact))
            .chain(
                self.directories
                    .iter()
                    .map(|directory| (directory.relative.as_path(), directory.identity)),
            )
            .chain(
                self.files
                    .iter()
                    .map(|file| (file.relative.as_path(), file.identity)),
            );
        for (relative, identity) in named {
            let still = open_beneath(self.root, relative, OFlag::O_PATH)
                .ok()
                .and_then(|fd| fstat(&fd).ok())
                .map(|stat| Identity::of(&stat));
            if still != Some(identity) {
                return Err(unread(&self.path(relative), Reason::Replaced));
            }
        }
        Ok(())
    }
}

/// **One path opened beneath the root**, by `openat2` with
/// `RESOLVE_BENEATH`, `RESOLVE_NO_MAGICLINKS` and `RESOLVE_NO_XDEV`, an
/// `EAGAIN` retried up to [`EAGAIN_RETRIES`] times.
fn open_beneath(root: BorrowedFd<'_>, relative: &Path, flags: OFlag) -> nix::Result<OwnedFd> {
    let resolve = ResolveFlag::RESOLVE_BENEATH
        | ResolveFlag::RESOLVE_NO_MAGICLINKS
        | ResolveFlag::RESOLVE_NO_XDEV;
    let mut retries = 0;
    loop {
        let how = OpenHow::new()
            .flags(flags | OFlag::O_CLOEXEC)
            .resolve(resolve);
        match openat2(root, relative, how) {
            Err(Errno::EAGAIN) if retries < EAGAIN_RETRIES => retries += 1,
            other => return other,
        }
    }
}

/// An open's failure as a reason.
fn reason_of(errno: Errno) -> Reason {
    match errno {
        Errno::ENOENT | Errno::ENOTDIR => Reason::Unresolved,
        Errno::EXDEV => Reason::OffRoot,
        Errno::ELOOP => Reason::Loop,
        _ => Reason::Unreadable,
    }
}

/// Whether the account owns the file, or can write it by its mode bits.
fn held_by(stat: &FileStat, account: &Account) -> bool {
    let mode = stat.st_mode;
    stat.st_uid == account.uid
        || (account.gids.contains(&stat.st_gid) && mode & 0o020 != 0)
        || mode & 0o002 != 0
}

/// Whether the file carries an access ACL, `system.posix_acl_access`. A
/// filesystem that keeps no extended attributes carries none.
fn has_access_acl(fd: BorrowedFd<'_>) -> Result<bool, ()> {
    let name = c"system.posix_acl_access";
    // SAFETY: a size query, no buffer written, on a descriptor this function
    // borrows for the call.
    let size =
        unsafe { nix::libc::fgetxattr(fd.as_raw_fd(), name.as_ptr(), std::ptr::null_mut(), 0) };
    if size >= 0 {
        return Ok(true);
    }
    match Errno::last() {
        Errno::ENODATA | Errno::EOPNOTSUPP => Ok(false),
        _ => Err(()),
    }
}

/// A directory's entries but dot-entries, sorted by name as bytes, the
/// stream rewound after so a later listing reads it whole again.
fn entries(listing: &mut nix::dir::Dir) -> nix::Result<Vec<OsString>> {
    let mut names = Vec::new();
    for entry in listing.iter() {
        let entry = entry?;
        let name = OsStr::from_bytes(entry.file_name().to_bytes());
        if name.as_bytes().first() == Some(&b'.') {
            continue;
        }
        names.push(name.to_os_string());
    }
    names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    Ok(names)
}

/// What a container's opening bytes said.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Header {
    /// What a GGUF's keys say.
    Gguf(GgufKeys),
    /// A safetensors shard's tensor `dtype`s.
    Safetensors(BTreeSet<String>),
}

/// The three facts read from a GGUF's keys, each nothing where the file
/// carries none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct GgufKeys {
    /// `general.file_type`.
    file_type: Option<u64>,
    /// `general.architecture`, the kind of model.
    architecture: Option<String>,
    /// The SHA-256 of `tokenizer.chat_template`, the chat form, over its
    /// bytes as they stand.
    form: Option<String>,
}

/// **One read of a file**: its SHA-256, and where it is a container, the
/// header parsed from the read's opening bytes, so the precision and the
/// digest describe one read of the same bytes.
fn read_once(
    file: &mut std::fs::File,
    size: u64,
    role: Role,
    path: &Path,
) -> Result<(String, Option<Header>), LifecycleRefusal> {
    let mut hasher = Sha256::new();
    let mut opening = Vec::new();
    let mut header = None;
    let mut buffer = vec![0u8; CHUNK];
    let mut remaining = size;
    // **Read to the size `fstat` gave and no further**: a file that ends
    // before it, or holds a byte past it, changed during the read and
    // refuses, so a file its writer keeps appending to cannot hold the
    // invocation lock.
    loop {
        let want = if remaining == 0 {
            1
        } else {
            remaining.min(CHUNK as u64) as usize
        };
        let read = match file.read(&mut buffer[..want]) {
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(unread(path, Reason::Unreadable)),
        };
        match (remaining, read) {
            (0, 0) => break,
            (0, _) | (_, 0) => return Err(unread(path, Reason::Changed)),
            _ => remaining -= read as u64,
        }
        hasher.update(&buffer[..read]);
        if role == Role::LaterGguf && opening.len() < 4 {
            let take = (4 - opening.len()).min(read);
            opening.extend_from_slice(&buffer[..take]);
            if opening.len() == 4 && opening != b"GGUF" {
                return Err(unread(path, Reason::HeaderUnparsed));
            }
        }
        if role == Role::Container && header.is_none() {
            opening.extend_from_slice(&buffer[..read]);
            match parse_header(&opening) {
                Parse::Done(found) => {
                    header = Some(found);
                    opening = Vec::new();
                }
                Parse::Incomplete => {
                    if opening.len() as u64 > HEADER_BOUND {
                        return Err(unread(path, Reason::HeaderBound));
                    }
                }
                Parse::Bound => return Err(unread(path, Reason::HeaderBound)),
                Parse::Bad => return Err(unread(path, Reason::HeaderUnparsed)),
            }
        }
    }
    if (role == Role::Container && header.is_none())
        || (role == Role::LaterGguf && opening.len() < 4)
    {
        return Err(unread(path, Reason::HeaderUnparsed));
    }
    Ok((format!("{:x}", hasher.finalize()), header))
}

/// A header parse over the bytes read so far.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Parse {
    Done(Header),
    /// More bytes are needed.
    Incomplete,
    /// The header runs past [`HEADER_BOUND`].
    Bound,
    Bad,
}

/// The header, by its magic: GGUF, else safetensors.
fn parse_header(bytes: &[u8]) -> Parse {
    if bytes.len() < 4 {
        return Parse::Incomplete;
    }
    if &bytes[..4] == b"GGUF" {
        parse_gguf(bytes)
    } else {
        parse_safetensors(bytes)
    }
}

/// A cursor over the opening bytes, whose reads past what was read answer
/// incomplete and past the bound answer the bound.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: u64,
}

enum Short {
    Incomplete,
    Bound,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, count: u64) -> Result<&'a [u8], Short> {
        let end = self.at.checked_add(count).ok_or(Short::Bound)?;
        if end > HEADER_BOUND {
            return Err(Short::Bound);
        }
        if end > self.bytes.len() as u64 {
            return Err(Short::Incomplete);
        }
        let taken = &self.bytes[self.at as usize..end as usize];
        self.at = end;
        Ok(taken)
    }

    fn u32(&mut self) -> Result<u32, Short> {
        self.take(4)
            .map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")))
    }

    fn u64(&mut self) -> Result<u64, Short> {
        self.take(8)
            .map(|b| u64::from_le_bytes(b.try_into().expect("eight bytes")))
    }
}

/// GGUF's value types.
const GGUF_U8: u32 = 0;
const GGUF_I8: u32 = 1;
const GGUF_U16: u32 = 2;
const GGUF_I16: u32 = 3;
const GGUF_U32: u32 = 4;
const GGUF_I32: u32 = 5;
const GGUF_F32: u32 = 6;
const GGUF_BOOL: u32 = 7;
const GGUF_STRING: u32 = 8;
const GGUF_ARRAY: u32 = 9;
const GGUF_U64: u32 = 10;
const GGUF_I64: u32 = 11;
const GGUF_F64: u32 = 12;

/// The fixed width of a GGUF scalar type, or nothing for a string or array.
fn gguf_width(kind: u32) -> Option<u64> {
    match kind {
        GGUF_U8 | GGUF_I8 | GGUF_BOOL => Some(1),
        GGUF_U16 | GGUF_I16 => Some(2),
        GGUF_U32 | GGUF_I32 | GGUF_F32 => Some(4),
        GGUF_U64 | GGUF_I64 | GGUF_F64 => Some(8),
        _ => None,
    }
}

/// **A GGUF's keys**: magic, version, the tensor and key counts, then every
/// key in order, walking no tensor data. The chat form stands after the word
/// list in the files met, so the walk runs to the last key. A version other
/// than 2 or 3, an unknown type, or a value of `general.file_type` that is
/// not a non-negative integer does not parse.
fn parse_gguf(bytes: &[u8]) -> Parse {
    let mut cursor = Cursor { bytes, at: 4 };
    let walked = (|| -> Result<Result<GgufKeys, ()>, Short> {
        let version = cursor.u32()?;
        if version != 2 && version != 3 {
            return Ok(Err(()));
        }
        let _tensors = cursor.u64()?;
        let keys = cursor.u64()?;
        let mut found = GgufKeys::default();
        for _ in 0..keys {
            let length = cursor.u64()?;
            let key = cursor.take(length)?.to_vec();
            let kind = cursor.u32()?;
            if key == b"general.file_type" {
                let Some(width) = gguf_width(kind) else {
                    return Ok(Err(()));
                };
                let raw = cursor.take(width)?;
                let value: i128 = match kind {
                    GGUF_U8 => i128::from(raw[0]),
                    GGUF_I8 => i128::from(raw[0] as i8),
                    GGUF_U16 => i128::from(u16::from_le_bytes([raw[0], raw[1]])),
                    GGUF_I16 => i128::from(i16::from_le_bytes([raw[0], raw[1]])),
                    GGUF_U32 => i128::from(u32::from_le_bytes(raw.try_into().expect("four"))),
                    GGUF_I32 => i128::from(i32::from_le_bytes(raw.try_into().expect("four"))),
                    GGUF_U64 => i128::from(u64::from_le_bytes(raw.try_into().expect("eight"))),
                    GGUF_I64 => i128::from(i64::from_le_bytes(raw.try_into().expect("eight"))),
                    _ => return Ok(Err(())),
                };
                let Ok(value) = u64::try_from(value) else {
                    return Ok(Err(()));
                };
                found.file_type = Some(value);
                continue;
            }
            if kind == GGUF_STRING
                && (key == b"general.architecture" || key == b"tokenizer.chat_template")
            {
                let length = cursor.u64()?;
                let text = cursor.take(length)?;
                if key == b"general.architecture" {
                    let Ok(text) = std::str::from_utf8(text) else {
                        return Ok(Err(()));
                    };
                    found.architecture = Some(text.to_owned());
                } else {
                    found.form = Some(format!("{:x}", Sha256::digest(text)));
                }
                continue;
            }
            if skip_gguf_value(&mut cursor, kind, 0)?.is_err() {
                return Ok(Err(()));
            }
        }
        Ok(Ok(found))
    })();
    match walked {
        Ok(Ok(found)) => Parse::Done(Header::Gguf(found)),
        Ok(Err(())) => Parse::Bad,
        Err(Short::Incomplete) => Parse::Incomplete,
        Err(Short::Bound) => Parse::Bound,
    }
}

/// Skip one GGUF value, an array's elements included. Arrays nest no deeper
/// than the format's own use, two levels, before it refuses.
fn skip_gguf_value(
    cursor: &mut Cursor<'_>,
    kind: u32,
    depth: u32,
) -> Result<Result<(), ()>, Short> {
    if let Some(width) = gguf_width(kind) {
        cursor.take(width)?;
        return Ok(Ok(()));
    }
    match kind {
        GGUF_STRING => {
            let length = cursor.u64()?;
            cursor.take(length)?;
            Ok(Ok(()))
        }
        GGUF_ARRAY if depth < 2 => {
            let inner = cursor.u32()?;
            let count = cursor.u64()?;
            if let Some(width) = gguf_width(inner) {
                cursor.take(width.checked_mul(count).ok_or(Short::Bound)?)?;
                return Ok(Ok(()));
            }
            for _ in 0..count {
                if skip_gguf_value(cursor, inner, depth + 1)?.is_err() {
                    return Ok(Err(()));
                }
            }
            Ok(Ok(()))
        }
        _ => Ok(Err(())),
    }
}

/// **A safetensors shard's `dtype`s**: an eight-byte little-endian length,
/// at most [`HEADER_BOUND`], then that many bytes of a JSON object whose
/// members but `__metadata__` are tensors, each naming its `dtype`.
fn parse_safetensors(bytes: &[u8]) -> Parse {
    let mut cursor = Cursor { bytes, at: 0 };
    let length = match cursor.u64() {
        Ok(length) => length,
        Err(Short::Incomplete) => return Parse::Incomplete,
        Err(Short::Bound) => return Parse::Bound,
    };
    if length > HEADER_BOUND {
        return Parse::Bound;
    }
    let text = match cursor.take(length) {
        Ok(text) => text,
        Err(Short::Incomplete) => return Parse::Incomplete,
        Err(Short::Bound) => return Parse::Bound,
    };
    let Ok(object) = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(text)
    else {
        return Parse::Bad;
    };
    let mut dtypes = BTreeSet::new();
    for (name, tensor) in &object {
        if name == "__metadata__" {
            continue;
        }
        let Some(dtype) = tensor.get("dtype").and_then(serde_json::Value::as_str) else {
            return Parse::Bad;
        };
        if !dtype_token(dtype) {
            return Parse::Bad;
        }
        dtypes.insert(dtype.to_owned());
        if dtypes.len() > DTYPES_BOUND {
            return Parse::Bad;
        }
    }
    Parse::Done(Header::Safetensors(dtypes))
}

/// **How many distinct `dtype`s one shard's header may name**, so `found`,
/// which lists them, stays far within the service's 64 KiB answer: at most
/// 16 tokens of at most 16 bytes. The safetensors format names fewer than 20.
const DTYPES_BOUND: usize = 16;

/// **A `dtype` as the format spells one**: 1 to 16 bytes of ASCII capitals,
/// digits and `_`. Any other string does not parse as a header.
fn dtype_token(dtype: &str) -> bool {
    (1..=16).contains(&dtype.len())
        && dtype
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// **A GGUF's precision against the binding's name**: `general.file_type`
/// must be the value the name stands for, and a GGUF carrying none is found
/// `absent`.
fn judge_gguf(declared: FileType, found: Option<u64>, path: &Path) -> Result<(), LifecycleRefusal> {
    match found {
        Some(value) if value == declared.gguf_file_type() => Ok(()),
        other => Err(mismatch(
            ModelCheck::FileType,
            declared.name().to_owned(),
            other.map_or_else(|| "absent".to_owned(), |value| value.to_string()),
            path,
        )),
    }
}

/// **A GGUF's chat form against the list this agent was tested with**
/// (`weaver_types::chat_forms`), the judgment the SPU makes at the load, so a
/// person learns it when the agent is made. A safetensors model's form
/// stands in files beside its weights and is judged at the load alone.
fn judge_chat_form(keys: GgufKeys, path: &Path) -> Result<(), LifecycleRefusal> {
    let Some(architecture) = keys.architecture else {
        return Err(unread(path, Reason::HeaderUnparsed));
    };
    let form = keys
        .form
        .unwrap_or_else(|| weaver_types::FORM_ABSENT.to_owned());
    if weaver_types::chat_forms::served_form(&architecture, &form).is_some() {
        return Ok(());
    }
    diag!(
        "weaver-admin: check-model: {} is of the kind {architecture}, and its chat form is not \
         one this agent was tested with ({form})",
        path.display()
    );
    Err(LifecycleRefusal::ChatFormUntested { architecture, form })
}

/// **A safetensors shard's precision against the binding's name**: every
/// tensor carries the name's spelling or `F32`, and a name with no spelling
/// refuses. Answers whether the shard carried the spelling, since at least one
/// tensor of the split must.
fn judge_safetensors(
    declared: FileType,
    dtypes: &BTreeSet<String>,
    path: &Path,
) -> Result<bool, LifecycleRefusal> {
    let refused = || {
        mismatch(
            ModelCheck::FileType,
            declared.name().to_owned(),
            dtype_text(dtypes),
            path,
        )
    };
    let wanted = declared.safetensors_dtype().ok_or_else(refused)?;
    if dtypes.iter().any(|dtype| dtype != wanted && dtype != "F32") {
        return Err(refused());
    }
    Ok(dtypes.contains(wanted))
}

/// `dtype`s as `found` writes them: sorted, distinct, comma-joined, and
/// `absent` where there are none (the election's point 3).
fn dtype_text(dtypes: &BTreeSet<String>) -> String {
    if dtypes.is_empty() {
        return "absent".to_owned();
    }
    dtypes.iter().cloned().collect::<Vec<_>>().join(",")
}

/// **The split pattern in a name**, `<stem>-NNNNN-of-NNNNN.<container>`, as
/// the SPU's `split_pattern` reads it: the stem, the count, the suffix and
/// the named position, or nothing for an unsplit name.
fn split_pattern(path: &Path) -> Option<(PathBuf, u32, &'static str, u32)> {
    let name = path.file_name()?.to_str()?;
    let (rest, suffix) = if let Some(rest) = name.strip_suffix(".gguf") {
        (rest, ".gguf")
    } else if let Some(rest) = name.strip_suffix(".safetensors") {
        (rest, ".safetensors")
    } else {
        return None;
    };
    if rest.len() < 15 {
        return None;
    }
    let (head, of_part) = rest.split_at_checked(rest.len() - 9)?;
    let count_digits = of_part.strip_prefix("-of-")?;
    if !count_digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let count: u32 = count_digits.parse().ok()?;
    if head.len() < 6 {
        return None;
    }
    let (stem_dash, index_digits) = head.split_at_checked(head.len() - 5)?;
    if !index_digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let stem = stem_dash.strip_suffix('-')?;
    if stem.is_empty() || count == 0 {
        return None;
    }
    let index: u32 = index_digits.parse().ok()?;
    if index == 0 || index > count {
        return None;
    }
    Some((path.with_file_name(stem), count, suffix, index))
}

/// One shard's name from the split's stem and suffix.
fn shard_name(stem: &Path, index: u32, count: u32, suffix: &str) -> PathBuf {
    let mut name = stem.as_os_str().to_os_string();
    name.push(format!("-{index:05}-of-{count:05}{suffix}"));
    PathBuf::from(name)
}

#[cfg(test)]
mod tests;
