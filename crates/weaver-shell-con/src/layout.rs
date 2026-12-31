//! **Every path shell-con serves, from one value** (`weaver-shell-con-Spec`
//! section 9). The binary's is [`Layout::fixed`], the namespace's own paths of
//! contract section 8.1. A test builds its own through the `cfg(test)`
//! constructor in `scratch.rs`, as the gate's `Shell::bare` is: scratch
//! folders for the namespace's, a stood-in file for each `/proc` fact, and a
//! scratch cgroup beneath a delegated scope.

use std::path::PathBuf;

/// The places shell-con reads, opens and serves.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The folder, `/run/work`.
    pub work: PathBuf,
    /// The socket's folder, `/run/serve`.
    pub serve: PathBuf,
    /// The folder of command names, `/run/bin`, opened only where the shell
    /// is elected.
    pub names: PathBuf,
    /// The private `/tmp` and `/dev/shm`.
    pub tmp: PathBuf,
    pub shm: PathBuf,
    pub null: PathBuf,
    pub urandom: PathBuf,
    /// `/proc/self/status`, read for the capability sets (step 3).
    pub status: PathBuf,
    /// `/proc/self/cgroup`, read for shell-con's own cgroup (step 5).
    pub own_cgroup: PathBuf,
    /// `/proc/self/oom_score_adj`, held open and written (step 6).
    pub oom_score_adj: PathBuf,
    /// `/proc/self/attr/current`, read for the SELinux domain a program's own
    /// is built from.
    pub own_domain: PathBuf,
    /// The cgroup filesystem's root, `/sys/fs/cgroup`.
    pub cgroup_root: PathBuf,
    /// The uid every entry of the tree, its manifest and its closure is
    /// owned by: root.
    pub owner: u32,
    /// The secure bits, stood in by a test's layout; `None` reads them by
    /// `PR_GET_SECUREBITS` (step 4).
    #[cfg(test)]
    pub securebits: Option<i32>,
    /// Read granted beneath each, in a test's layout alone: the machine's own
    /// interpreter's library, which the scratch tree stands over.
    #[cfg(test)]
    pub extra_read: Vec<PathBuf>,
}

impl Layout {
    /// **The binary's layout**: shell-con's mount namespace (contract
    /// section 8.1) and its own `/proc` entries.
    pub fn fixed() -> Layout {
        Layout {
            work: PathBuf::from("/run/work"),
            serve: PathBuf::from("/run/serve"),
            names: PathBuf::from("/run/bin"),
            tmp: PathBuf::from("/tmp"),
            shm: PathBuf::from("/dev/shm"),
            null: PathBuf::from("/dev/null"),
            urandom: PathBuf::from("/dev/urandom"),
            status: PathBuf::from("/proc/self/status"),
            own_cgroup: PathBuf::from("/proc/self/cgroup"),
            oom_score_adj: PathBuf::from("/proc/self/oom_score_adj"),
            own_domain: PathBuf::from("/proc/self/attr/current"),
            cgroup_root: PathBuf::from("/sys/fs/cgroup"),
            owner: 0,
            #[cfg(test)]
            securebits: None,
            #[cfg(test)]
            extra_read: Vec::new(),
        }
    }

    /// The socket, `shell-con.sock` in the socket's folder.
    pub fn socket(&self) -> PathBuf {
        self.serve.join("shell-con.sock")
    }
}
