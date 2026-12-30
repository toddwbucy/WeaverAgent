//! **The suite's scratch places** (`weaver-shell-con-Spec` section 9): folders
//! beneath the test's own temporary folder, each removed when dropped.

use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use nix::fcntl::OFlag;
use nix::sys::stat::Mode;

use crate::empty::empty;

pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    pub(crate) fn new(tag: &str) -> Folder {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("weaver-shell-con-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Folder(path)
    }

    pub(crate) fn fd(&self) -> OwnedFd {
        nix::fcntl::open(
            &self.0,
            OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .unwrap()
    }
}

impl Folder {
    /// The descriptor of a folder another value removes.
    pub(crate) fn fd_and_forget(self) -> OwnedFd {
        let fd = self.fd();
        std::mem::forget(self);
        fd
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A test that failed part way may leave a folder it closed.
        let _ = empty(&self.fd(), Instant::now() + Duration::from_secs(10));
        let _ = std::fs::remove_dir(&self.0);
    }
}

// ------------------------------------------------------------ the machine's interpreter

/// The machine's own interpreter, which a scratch tree stands over: its file,
/// its loader and libraries as `ldd` resolves them, and its standard library's
/// folders, which a test's layout grants read beneath.
pub(crate) struct Machine {
    pub(crate) interpreter: PathBuf,
    pub(crate) loader: PathBuf,
    pub(crate) libraries: Vec<PathBuf>,
    pub(crate) stdlib: Vec<PathBuf>,
}

pub(crate) fn machine() -> &'static Machine {
    static MACHINE: std::sync::OnceLock<Machine> = std::sync::OnceLock::new();
    MACHINE.get_or_init(|| {
        let interpreter = std::fs::canonicalize("/usr/bin/python3")
            .expect("the suite stands a scratch tree over the machine's /usr/bin/python3");
        let ldd = std::process::Command::new("ldd")
            .arg(&interpreter)
            .output()
            .expect("ldd runs");
        let text = String::from_utf8(ldd.stdout).expect("ldd's output is text");
        let mut loader = None;
        let mut libraries = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if let Some((_, path)) = line.split_once(" => ") {
                let path = path.split(" (").next().unwrap_or_default();
                if path.starts_with('/') {
                    libraries.push(std::fs::canonicalize(path).unwrap());
                }
            } else if line.starts_with('/') {
                let path = line.split(" (").next().unwrap_or_default();
                loader = Some(std::fs::canonicalize(path).unwrap());
            }
        }
        libraries.sort();
        libraries.dedup();
        let paths = std::process::Command::new(&interpreter)
            .args(["-I", "-c", "import sys; print('\\n'.join(sys.path))"])
            .output()
            .expect("the machine's interpreter runs");
        let mut stdlib: Vec<PathBuf> = String::from_utf8(paths.stdout)
            .unwrap()
            .lines()
            .filter(|line| std::path::Path::new(line).is_dir())
            .map(|line| std::fs::canonicalize(line).unwrap())
            .collect();
        stdlib.sort();
        stdlib.dedup();
        Machine {
            interpreter,
            loader: loader.expect("ldd names the loader"),
            libraries,
            stdlib,
        }
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// **A scratch prefix**: `lib/weaver-shell-con-python/` with `bin/python3.10` a
/// copy of the machine's interpreter, its manifest and its closure, every
/// entry the suite's own uid's.
pub(crate) struct Prefix {
    pub(crate) folder: Folder,
}

impl Prefix {
    pub(crate) fn new() -> Prefix {
        Prefix::with_mode(0o755)
    }

    /// A prefix whose interpreter's mode, and its row's, is `mode`.
    pub(crate) fn with_mode(mode: u32) -> Prefix {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("prefix");
        let tree = folder.0.join(crate::config::TREE);
        std::fs::create_dir_all(tree.join("bin")).unwrap();
        std::fs::create_dir_all(folder.0.join("bin")).unwrap();
        let interpreter = tree.join("bin/python3.10");
        std::fs::copy(&machine().interpreter, &interpreter).unwrap();
        for (path, mode) in [
            (folder.0.join("lib"), 0o755),
            (tree.clone(), 0o755),
            (tree.join("bin"), 0o755),
            (interpreter.clone(), mode),
        ] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let digest = sha256_hex(&std::fs::read(&interpreter).unwrap());
        let manifest = format!(
            "# weaver shell-con interpreter 1\n# python 3.10.22\n# lock {}\ndir\t-\t0755\tbin\nfile\t{digest}\t{mode:04o}\tbin/python3.10\n",
            "0".repeat(64)
        );
        let prefix = Prefix { folder };
        prefix.write_lib("weaver-shell-con-python.manifest", &manifest, 0o644);
        prefix.write_lib("weaver-shell-con-python.closure", &closure_text(), 0o644);
        prefix
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        &self.folder.0
    }

    pub(crate) fn write_lib(&self, name: &str, text: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let path = self.folder.0.join("lib").join(name);
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    pub(crate) fn interpreter(&self) -> PathBuf {
        self.folder.0.join(crate::config::INTERPRETER)
    }

    pub(crate) fn bash(&self) -> PathBuf {
        self.folder.0.join(crate::config::BASH)
    }

    pub(crate) fn busybox(&self) -> PathBuf {
        self.folder.0.join(crate::config::BUSYBOX)
    }

    pub(crate) fn exe(&self) -> PathBuf {
        self.folder.0.join("bin/weaver-shell-con")
    }
}

/// The machine's closure in the closure file's grammar, sorted by path.
pub(crate) fn closure_text() -> String {
    let machine = machine();
    let mut rows: Vec<(String, &str)> = machine
        .libraries
        .iter()
        .map(|path| (path.display().to_string(), "read"))
        .collect();
    rows.push((machine.loader.display().to_string(), "exec"));
    rows.sort();
    let mut text = String::from("# weaver shell-con closure 1\n");
    for (path, kind) in rows {
        text.push_str(&format!("{kind}\t{path}\n"));
    }
    text
}

/// A program with `bash`'s config over no file, as [`python_program`].
pub(crate) fn bash_program() -> crate::start::Program {
    let null = || OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    let limits = python_program().config.limits;
    let path = PathBuf::from("/opt/weaver").join(crate::config::BASH);
    let file = || (null(), "0".repeat(64));
    let layout = crate::layout::Layout::fixed();
    crate::start::Program {
        config: crate::config::bash(&path, limits, file(), file(), &layout),
        domain: null(),
        selinux: None,
    }
}

/// **A static program that stands in for bash and for busybox**, built at
/// `path` from the suite's own source. Built by the compiler there, so this
/// process never holds it open for writing.
fn stand_in(path: &std::path::Path) {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/src/scratch/stand_in.c");
    let built = std::process::Command::new("gcc")
        .args(["-static", "-O1", "-Wall", "-Werror", "-o"])
        .arg(path)
        .arg(source)
        .output()
        .expect("the shell's instruments build their stand-in with gcc");
    assert!(
        built.status.success(),
        "the stand-in needs gcc and a static C library: {}",
        String::from_utf8_lossy(&built.stderr)
    );
}

/// A program with `run_python`'s config over no tree, for the judgments that
/// open nothing: every descriptor is `/dev/null`'s.
pub(crate) fn python_program() -> crate::start::Program {
    let null = || OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    let limits = crate::config::Limits {
        address_space_bytes: 4_294_967_296,
        processes: 1_024,
        open_files: 1_024,
        file_size_bytes: 1_073_741_824,
    };
    let tree = crate::tree::Tree {
        manifest_sha256: "0".repeat(64),
        root: null(),
        interpreter: null(),
        loader: null(),
        libraries: vec![null()],
    };
    let interpreter = PathBuf::from("/opt/weaver").join(crate::config::INTERPRETER);
    let layout = crate::layout::Layout::fixed();
    crate::start::Program {
        config: crate::config::run_python(&interpreter, limits, tree, &layout),
        domain: null(),
        selinux: None,
    }
}

// ------------------------------------------------------------ a scratch cgroup

/// **A scratch `shell-con/` with `serve/` and `request/`**, beneath the
/// delegated scope the suite runs in, one per test, killed and removed when
/// dropped. Outside a delegated scope it fails naming why, never passing by
/// skip.
pub(crate) struct ScratchCgroup {
    pub(crate) top: PathBuf,
    /// shell-con's path as `/proc/self/cgroup` names it, from the root.
    pub(crate) shell_con: String,
}

pub(crate) const DELEGATED: &str = "shell-con's instruments need a delegated scope this account owns: run them as \
     `systemd-run --user --scope -p Delegate=yes cargo test -p weaver-shell-con --locked -- --ignored`";

/// The leaf of the suite's scope its processes stand in, so the scope can
/// enable a controller for the scratch cgroups beside it.
const SUITE_LEAF: &str = "weaver-suite";

/// **The suite's scope with the memory controller enabled for its children**,
/// as admin enables it on an agent's: the kernel does so only where the scope
/// holds no process, so every process of the suite's moves into a leaf first,
/// once. Answers the scope's path as `/proc/self/cgroup` names it.
fn offering_scope() -> &'static str {
    use std::os::unix::fs::MetadataExt;
    static SCOPE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SCOPE.get_or_init(|| {
        let own = std::fs::read_to_string("/proc/self/cgroup")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("0::"))
                    .map(|own| own.trim().trim_end_matches('/').to_string())
            })
            .expect("/proc/self/cgroup names a unified cgroup");
        let own = own
            .strip_suffix(&format!("/{SUITE_LEAF}"))
            .unwrap_or(&own)
            .to_string();
        let scope = PathBuf::from(format!("/sys/fs/cgroup{own}"));
        assert!(
            std::fs::metadata(&scope)
                .is_ok_and(|meta| meta.uid() == nix::unistd::getuid().as_raw())
                && scope.join("cgroup.procs").exists(),
            "{DELEGATED}; {own} is not one"
        );
        // A scope a harness made for the suite, as the mapped-root lane does,
        // is offered no memory until the cgroup above it offers it.
        if let Some(above) = scope.parent() {
            let _ = std::fs::write(above.join("cgroup.subtree_control"), "+memory");
        }
        let leaf = scope.join(SUITE_LEAF);
        let _ = std::fs::create_dir(&leaf);
        let mut enabled = Ok(());
        // A process forked while the others move is moved on the next pass.
        for _ in 0..20 {
            let procs = std::fs::read_to_string(scope.join("cgroup.procs")).unwrap_or_default();
            for pid in procs.lines() {
                let _ = std::fs::write(leaf.join("cgroup.procs"), pid);
            }
            enabled = std::fs::write(scope.join("cgroup.subtree_control"), "+memory");
            if enabled.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        enabled.expect("memory is enabled on the suite's scope");
        own
    })
}

impl ScratchCgroup {
    pub(crate) fn new() -> ScratchCgroup {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let own = offering_scope();
        let parent = PathBuf::from(format!("/sys/fs/cgroup{own}"));
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("weaver-shell-con-test-{}-{n}", std::process::id());
        let top = parent.join(&name);
        for leaf in ["", "shell-con", "shell-con/serve", "shell-con/request"] {
            std::fs::create_dir(top.join(leaf)).expect("a scratch cgroup is made");
        }
        for enabled in ["", "shell-con"] {
            std::fs::write(top.join(enabled).join("cgroup.subtree_control"), "+memory")
                .expect("memory is enabled in the scratch cgroup");
        }
        ScratchCgroup {
            top,
            shell_con: format!("{own}/{name}/shell-con"),
        }
    }

    pub(crate) fn request(&self) -> PathBuf {
        self.top.join("shell-con/request")
    }
}

impl Drop for ScratchCgroup {
    fn drop(&mut self) {
        let request = self.request();
        let _ = std::fs::write(request.join("cgroup.kill"), "1");
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline
            && !std::fs::read_to_string(request.join("cgroup.events"))
                .is_ok_and(|text| text.contains("populated 0"))
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        for leaf in ["shell-con/request", "shell-con/serve", "shell-con", ""] {
            let _ = std::fs::remove_dir(self.top.join(leaf));
        }
    }
}

// ------------------------------------------------------------ a scratch shell-con

/// **A scratch shell-con's every place** (section 9): five folders for
/// `/run/work`, the store, `/run/serve`, `/tmp` and `/dev/shm`, a stood-in file for each
/// `/proc` fact, the scratch prefix, and the scratch cgroup where the test is
/// an instrument.
pub(crate) struct Scratch {
    /// Held for its drop, which removes every place.
    _places: Folder,
    pub(crate) prefix: Prefix,
    pub(crate) cgroup: Option<ScratchCgroup>,
    pub(crate) layout: crate::layout::Layout,
    /// The vector as flag and value, the agent's uid the suite's own.
    pub(crate) args: Vec<(String, String)>,
}

/// The uid the suite's shell-con names as its own, so the suite's own uid, the
/// client's, is the agent's.
pub(crate) const SHELL_CON_UID: u32 = u32::MAX - 7;

impl Scratch {
    /// Every place but the cgroup, whose root is a plain folder: the start
    /// refuses `cgroup` at step 5.
    pub(crate) fn plain() -> Scratch {
        Scratch::laid(None, Prefix::new())
    }

    /// Every place, the cgroup a scratch one beneath the delegated scope.
    pub(crate) fn delegated() -> Scratch {
        Scratch::with_prefix(Prefix::new())
    }

    pub(crate) fn with_prefix(prefix: Prefix) -> Scratch {
        Scratch::laid(Some(ScratchCgroup::new()), prefix)
    }

    fn laid(cgroup: Option<ScratchCgroup>, prefix: Prefix) -> Scratch {
        let places = Folder::new("places");
        let at = |name: &str| places.0.join(name);
        for folder in ["work", "store", "serve", "bin", "tmp", "shm", "cgroup-root"] {
            std::fs::create_dir(at(folder)).unwrap();
        }
        // Admin lays the lists to keep before shell-con starts.
        std::fs::write(at("serve").join("keep"), b"").unwrap();
        let zero = "0000000000000000";
        std::fs::write(
            at("status"),
            format!("Name:\tshell-con\nCapInh:\t{zero}\nCapPrm:\t{zero}\nCapEff:\t{zero}\nCapBnd:\t{zero}\nCapAmb:\t{zero}\n"),
        )
        .unwrap();
        std::fs::write(at("oom_score_adj"), "0\n").unwrap();
        let (own, root) = match &cgroup {
            Some(cgroup) => (
                format!("0::{}/serve\n", cgroup.shell_con),
                PathBuf::from("/sys/fs/cgroup"),
            ),
            None => {
                // A plain folder holding a cgroup's names, so step 5 meets
                // the filesystem's judgment rather than a missing folder.
                std::fs::create_dir_all(at("cgroup-root/a/shell-con/request")).unwrap();
                std::fs::write(
                    at("cgroup-root/a/shell-con/request/cgroup.events"),
                    "populated 0\n",
                )
                .unwrap();
                ("0::/a/shell-con/serve\n".to_string(), at("cgroup-root"))
            }
        };
        std::fs::write(at("own-cgroup"), own).unwrap();
        let layout = crate::layout::Layout {
            work: at("work"),
            serve: at("serve"),
            names: at("bin"),
            tmp: at("tmp"),
            shm: at("shm"),
            null: PathBuf::from("/dev/null"),
            urandom: PathBuf::from("/dev/urandom"),
            status: at("status"),
            own_cgroup: at("own-cgroup"),
            own_domain: at("own-domain"),
            oom_score_adj: at("oom_score_adj"),
            cgroup_root: root,
            owner: nix::unistd::getuid().as_raw(),
            securebits: Some(crate::start::SECURE_BITS),
            extra_read: machine().stdlib.clone(),
        };
        let own = nix::unistd::getuid().as_raw().to_string();
        let interpreter = prefix.interpreter().display().to_string();
        let args = [
            ("--clock-max-seconds", "240"),
            ("--answer-bytes", "16384"),
            ("--store-bytes", "17179869184"),
            ("--tools", "run_python,write_file"),
            ("--python-address-space-bytes", "4294967296"),
            ("--python-processes", "4096"),
            ("--python-open-files", "1024"),
            ("--python-file-size-bytes", "1073741824"),
            ("--interpreter", interpreter.as_str()),
            ("--agent-uid", own.as_str()),
        ]
        .iter()
        .map(|(flag, value)| (flag.to_string(), value.to_string()))
        .collect();
        Scratch {
            _places: places,
            prefix,
            cgroup,
            layout,
            args,
        }
    }

    /// Where the store stands, beside the folder.
    pub(crate) fn store(&self) -> PathBuf {
        self.layout.work.with_file_name("store")
    }

    /// The store as admin hands it over, or `None` where it is not there.
    pub(crate) fn store_fd(&self) -> Option<OwnedFd> {
        nix::fcntl::open(
            &self.store(),
            OFlag::O_PATH | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .ok()
    }

    /// The lists to keep, as admin lays them.
    pub(crate) fn keep(&self) -> PathBuf {
        self.layout.serve.join("keep")
    }

    /// The vector with `flag` set to `value`.
    pub(crate) fn set(&mut self, flag: &str, value: &str) {
        let slot = self
            .args
            .iter_mut()
            .find(|(at, _)| at == flag)
            .expect("a known flag");
        slot.1 = value.to_string();
    }

    /// **`bash` elected**, `tools` the vector's: the two files the stand-in,
    /// the folder of names holding `bash` and `sh`, and the vector's six
    /// options.
    pub(crate) fn elect_bash(&mut self, tools: &str) {
        use std::os::unix::fs::PermissionsExt;
        let (bash, busybox) = (self.prefix.bash(), self.prefix.busybox());
        std::fs::create_dir_all(bash.parent().unwrap()).unwrap();
        stand_in(&bash);
        stand_in(&busybox);
        for file in [&bash, &busybox] {
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        for name in ["bash", "sh"] {
            std::os::unix::fs::symlink(&bash, self.layout.names.join(name)).unwrap();
        }
        self.set("--tools", tools);
        let paths = [bash, busybox].map(|path| path.display().to_string());
        for (flag, value) in [
            ("--bash", paths[0].as_str()),
            ("--busybox", paths[1].as_str()),
            ("--bash-address-space-bytes", "2147483648"),
            ("--bash-processes", "2048"),
            ("--bash-open-files", "512"),
            ("--bash-file-size-bytes", "536870912"),
        ] {
            self.args.push((flag.to_string(), value.to_string()));
        }
    }

    /// The options of `run_python`'s config gone, and its tree with them.
    pub(crate) fn drop_python(&mut self) {
        let python = |flag: &str| {
            flag == crate::config::PATH_FLAG
                || crate::config::LIMITS.iter().any(|(name, ..)| *name == flag)
        };
        self.args.retain(|(flag, _)| !python(flag));
        std::fs::remove_dir_all(self.prefix.path().join(crate::config::TREE)).unwrap();
        for file in ["manifest", "closure"] {
            let name = format!("lib/weaver-shell-con-python.{file}");
            std::fs::remove_file(self.prefix.path().join(name)).unwrap();
        }
    }

    /// **An agent with `write_file` alone**: each config's options gone from
    /// the vector, and no tree, manifest or closure beneath the prefix.
    pub(crate) fn without_python(&mut self) {
        self.args.retain(|(flag, _)| !crate::config::is_flag(flag));
        self.set("--tools", "write_file");
        std::fs::remove_dir_all(self.prefix.path().join("lib")).unwrap();
    }

    pub(crate) fn argv(&self) -> Vec<String> {
        self.args
            .iter()
            .flat_map(|(flag, value)| [flag.clone(), value.clone()])
            .collect()
    }

    /// Steps 1 to 11 alone, on the calling thread: the domain restricts it,
    /// so a caller runs this in a thread of its own.
    pub(crate) fn start_in_thread(&self) -> Result<(), (crate::start::Word, String)> {
        let args = self.argv();
        let exe = self.prefix.exe();
        let (layout, store) = (self.layout.clone(), self.store_fd());
        std::thread::spawn(move || {
            crate::start::start(&args, Some(&exe), SHELL_CON_UID, layout, store).map(|_| ())
        })
        .join()
        .expect("the start's thread")
    }
}
