//! **A repository's identity, a commit and a file's path in it** (Spec
//! 2.15): what the cache is laid by, on the server and on an appliance. No
//! network and no token stand here.

/// **A repository's identity**, `<owner>/<name>`. Each half is 1 to 96
/// characters of letters, digits, `-`, `_` and `.`, neither starts nor ends
/// with `-` or `.`, and neither holds `--` or `..`, Hugging Face's own rule,
/// which also keeps the cache's `models--<owner>--<name>` one name per
/// repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoId {
    owner: String,
    name: String,
}

pub fn is_repo_half(half: &str) -> bool {
    (1..=96).contains(&half.len())
        && half
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !half.starts_with(['-', '.'])
        && !half.ends_with(['-', '.'])
        && !half.contains("--")
        && !half.contains("..")
}

impl RepoId {
    pub fn parse(text: &str) -> Option<RepoId> {
        let (owner, name) = text.split_once('/')?;
        (is_repo_half(owner) && is_repo_half(name)).then(|| RepoId {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl std::fmt::Display for RepoId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// A commit: forty lowercase hex digits.
pub fn is_commit(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// **A file's path inside a repository**, the first of a pull's six steps
/// (Spec 2.15): 1 to 1024 bytes, `/`-separated, no empty component, no `.`
/// or `..` component, no absolute path, no backslash and no control
/// character, NUL among them. A path that passes names a place under its
/// snapshot and nowhere else.
pub fn is_repo_path(text: &str) -> bool {
    (1..=1024).contains(&text.len())
        && !text.bytes().any(|b| b.is_ascii_control() || b == b'\\')
        && text
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != "..")
}

/// One file of a repository at a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoFile {
    pub path: String,
    pub size: u64,
    /// The git blob id, forty lowercase hex digits.
    pub blob_id: String,
    /// The file's SHA-256 where it is known: the one Hugging Face publishes
    /// for a file kept in LFS, and for a file kept in git the console's own,
    /// once a pull verifies it. Whether it is set says nothing of how the
    /// file is kept, which [`RepoFile::lfs`] says (#138).
    pub sha256: Option<String>,
    /// Whether Hugging Face keeps the file in LFS, its listing's own flag. The
    /// blob's name and the way a file is verified are read from it.
    pub lfs: bool,
}
