//! **A config** (`weaver-shell-con-Spec` section 3): what shell-con needs to
//! know of one tool that runs a program. It is code: the declaration elects it
//! by the tool's name and sets its limits, and nothing names a program of the
//! operator's choice. `run_python` and `bash` are configs. `write_file` runs no
//! program and has none.
//!
//! Every name that belongs to Python or to the shell stands here or in
//! [`crate::tree`], so the serve loop, the walls, the start and the spawn read
//! a config and know no program of their own.

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use crate::confine::Sockets;
use crate::layout::Layout;
use crate::tree::{Tree, judge_file, judge_tree};

/// The tools that run a program, by the names the model calls.
pub const TOOL: &str = "run_python";
pub const SHELL_TOOL: &str = "bash";
pub const TOOLS: [&str; 2] = [TOOL, SHELL_TOOL];

/// The tree's place beneath shell-con's prefix, and the interpreter in it
/// (section 3). The prefix is read from shell-con's own binary, never from
/// the key.
pub const TREE: &str = "lib/weaver-shell-con-python";
pub const INTERPRETER: &str = "lib/weaver-shell-con-python/bin/python3.10";

/// The shell's two files beneath shell-con's prefix, each static, so that no
/// loader is among the files a command may start.
pub const BASH: &str = "lib/weaver-shell-con-bash/bash";
pub const BUSYBOX: &str = "lib/weaver-shell-con-bash/busybox";

/// The vector's options that name a config's files.
pub const PATH_FLAG: &str = "--interpreter";
pub const BASH_FLAG: &str = "--bash";
pub const BUSYBOX_FLAG: &str = "--busybox";

/// The vector's four limits of each config, each with its range, both ends
/// inclusive (`weaver-types-Spec` section 2's ranges). The shell's ranges are
/// `run_python`'s.
pub const LIMITS: [(&str, u64, u64); 4] = [
    ("--python-address-space-bytes", 268_435_456, 68_719_476_736),
    ("--python-processes", 16, 4_096),
    ("--python-open-files", 64, 65_536),
    ("--python-file-size-bytes", 1_048_576, 17_179_869_184),
];
pub const BASH_LIMITS: [(&str, u64, u64); 4] = [
    ("--bash-address-space-bytes", LIMITS[0].1, LIMITS[0].2),
    ("--bash-processes", LIMITS[1].1, LIMITS[1].2),
    ("--bash-open-files", LIMITS[2].1, LIMITS[2].2),
    ("--bash-file-size-bytes", LIMITS[3].1, LIMITS[3].2),
];

/// Whether `tool` is a tool that runs a program.
pub fn is_tool(tool: &str) -> bool {
    TOOLS.contains(&tool)
}

/// Whether `flag` is one of a config's options.
pub fn is_flag(flag: &str) -> bool {
    [PATH_FLAG, BASH_FLAG, BUSYBOX_FLAG].contains(&flag)
        || LIMITS
            .iter()
            .chain(&BASH_LIMITS)
            .any(|(name, ..)| *name == flag)
}

/// One program's four limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub address_space_bytes: u64,
    pub processes: u64,
    pub open_files: u64,
    pub file_size_bytes: u64,
}

/// The files a config's vector names, each the fixed path under the prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Files {
    /// `run_python`'s: the pinned interpreter's.
    Interpreter(PathBuf),
    /// `bash`'s two.
    Shell { bash: PathBuf, busybox: PathBuf },
}

/// **One config's values as the vector carries them** (section 2), before
/// anything of its files is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Values {
    pub files: Files,
    pub limits: Limits,
}

impl Values {
    /// **Each config's options, all or none** (section 2): each required where
    /// its tool is among `tools`, and none taken where it is not. A fault
    /// names the option. `value` answers an option's text where the vector
    /// gave it. Answers the elected configs' values, `run_python`'s first
    /// whatever order `tools` names them in.
    pub fn parse<'a>(
        value: impl Fn(&str) -> Option<&'a str>,
        tools: &[&str],
        prefix: &Path,
        decimal: impl Fn(&str) -> Option<u64>,
    ) -> Result<Vec<Values>, String> {
        let mut out = Vec::new();
        let options = Options {
            value,
            tools,
            prefix,
            decimal,
        };
        if let Some(([interpreter], limits)) =
            options.of(TOOL, [(PATH_FLAG, INTERPRETER)], LIMITS)?
        {
            out.push(Values {
                files: Files::Interpreter(interpreter),
                limits,
            });
        }
        if let Some(([bash, busybox], limits)) = options.of(
            SHELL_TOOL,
            [(BASH_FLAG, BASH), (BUSYBOX_FLAG, BUSYBOX)],
            BASH_LIMITS,
        )? {
            out.push(Values {
                files: Files::Shell { bash, busybox },
                limits,
            });
        }
        Ok(out)
    }

    /// **Start step 7 for one config**: its files judged, every one of
    /// `owner`, and the config made of them.
    pub fn judge(&self, prefix: &Path, owner: u32, layout: &Layout) -> Result<Config, String> {
        Ok(match &self.files {
            Files::Interpreter(interpreter) => {
                let tree = judge_tree(prefix, owner)?;
                run_python(interpreter, self.limits, tree, layout)
            }
            Files::Shell { bash, busybox } => {
                let shell = judge_file(bash, owner)?;
                let beside = judge_file(busybox, owner)?;
                self::bash(bash, self.limits, shell, beside, layout)
            }
        })
    }
}

/// What the vector's options are read against.
struct Options<'t, V, D> {
    value: V,
    tools: &'t [&'t str],
    prefix: &'t Path,
    decimal: D,
}

impl<'a, V: Fn(&str) -> Option<&'a str>, D: Fn(&str) -> Option<u64>> Options<'_, V, D> {
    /// `tool`'s options: its files', each a flag and its fixed place, and its
    /// four limits.
    fn of<const N: usize>(
        &self,
        tool: &str,
        files: [(&str, &str); N],
        ranges: [(&str, u64, u64); 4],
    ) -> Result<Option<([PathBuf; N], Limits)>, String> {
        let flags = files
            .iter()
            .map(|(flag, _)| *flag)
            .chain(ranges.iter().map(|(flag, ..)| *flag));
        if !self.tools.contains(&tool) {
            return match flags.into_iter().find(|flag| (self.value)(flag).is_some()) {
                Some(flag) => Err(format!("{flag} is given and --tools does not hold {tool}")),
                None => Ok(None),
            };
        }
        let get = |flag: &str| (self.value)(flag).ok_or_else(|| format!("{flag} is missing"));
        let mut limits = [0u64; 4];
        for (slot, (flag, low, high)) in limits.iter_mut().zip(ranges) {
            let limit =
                (self.decimal)(get(flag)?).ok_or_else(|| format!("{flag} is not decimal"))?;
            if !(low..=high).contains(&limit) {
                return Err(format!("{flag} {limit} is outside {low} to {high}"));
            }
            *slot = limit;
        }
        let mut paths = [const { PathBuf::new() }; N];
        for (slot, (flag, place)) in paths.iter_mut().zip(files) {
            let path = PathBuf::from(get(flag)?);
            let fixed = self.prefix.join(place);
            if path != fixed {
                return Err(format!(
                    "{flag} {} is not {}",
                    path.display(),
                    fixed.display()
                ));
            }
            *slot = path;
        }
        let [address_space_bytes, processes, open_files, file_size_bytes] = limits;
        let limits = Limits {
            address_space_bytes,
            processes,
            open_files,
            file_size_bytes,
        };
        Ok(Some((paths, limits)))
    }
}

/// The variables every program has, around its own `PATH`.
fn variables(layout: &Layout, path: OsString) -> Vec<(&'static str, OsString)> {
    vec![
        ("HOME", layout.work.clone().into_os_string()),
        ("TMPDIR", layout.tmp.clone().into_os_string()),
        ("PATH", path),
        ("LANG", OsString::from("C.UTF-8")),
    ]
}

/// **`run_python`'s config**, from the vector's values, the tree start step 7
/// judged and the places the request works in: the one constructor.
pub fn run_python(interpreter: &Path, limits: Limits, tree: Tree, layout: &Layout) -> Config {
    let bin = interpreter
        .parent()
        .expect("the interpreter is under bin/")
        .as_os_str()
        .to_owned();
    Config {
        tool: TOOL,
        argument: "code",
        starts: vec![tree.interpreter, tree.loader],
        reads: tree.libraries,
        reads_beneath: vec![tree.root],
        listed: None,
        program: interpreter.to_owned(),
        options: &["-I"],
        text: Text::File(".weaver-request.py"),
        variables: variables(layout, bin),
        limits,
        sockets: Sockets::Local,
        sums: vec![("tree", tree.manifest_sha256)],
    }
}

/// **`bash`'s config**, from the two files start step 7 judged, each with its
/// SHA-256: the one constructor. `PATH` is the folder of command names, which
/// step 8 opens and the request's domain lets bash read.
pub fn bash(
    path: &Path,
    limits: Limits,
    shell: (OwnedFd, String),
    beside: (OwnedFd, String),
    layout: &Layout,
) -> Config {
    Config {
        tool: SHELL_TOOL,
        argument: "command",
        starts: vec![shell.0, beside.0],
        reads: Vec::new(),
        reads_beneath: Vec::new(),
        listed: Some(layout.names.clone()),
        program: path.to_owned(),
        // After `--` a command that starts with `-` or `+` is a command still.
        options: &["--noprofile", "--norc", "-c", "--"],
        text: Text::Argument,
        variables: variables(layout, layout.names.clone().into_os_string()),
        limits,
        sockets: Sockets::Refused,
        sums: vec![("bash", shell.1), ("busybox", beside.1)],
    }
}

/// **How a program's text reaches it**, as the last argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    /// Written to a file of this name beneath `/tmp`, and the file's path is
    /// the argument.
    File(&'static str),
    /// The text itself is the argument, and no file is written. An argument
    /// cannot hold a NUL, so such a text is refused at its parse.
    Argument,
}

/// The most one argument may hold with its closing NUL, the kernel's
/// `MAX_ARG_STRLEN`: every text a request line can carry fits, so no exec
/// fails for a text's length.
const ARGUMENT_MOST: usize = 128 * 1024;
const _: () = assert!(crate::lines::REQUEST_BOUND < ARGUMENT_MOST);

/// **One tool that runs a program.** The files are held open for shell-con's
/// life, and both domains are built from them.
#[derive(Debug)]
pub struct Config {
    /// The tool's name, and the one member of the model's arguments it takes:
    /// the program's text.
    pub tool: &'static str,
    pub argument: &'static str,
    /// The files it may start: executed and read.
    pub starts: Vec<OwnedFd>,
    /// What it may read beside the work places: files one by one, and folders
    /// with everything beneath them.
    pub reads: Vec<OwnedFd>,
    pub reads_beneath: Vec<OwnedFd>,
    /// A folder it lists and reads that start step 8 opens, and adds to
    /// `reads_beneath`.
    pub listed: Option<PathBuf>,
    /// **How the arguments become a command**: `program` is run with
    /// `options` and then the program's text as `text` says.
    pub program: PathBuf,
    pub options: &'static [&'static str],
    pub text: Text,
    /// The environment, whole.
    pub variables: Vec<(&'static str, OsString)>,
    pub limits: Limits,
    /// The sockets its request's filter lets it make.
    pub sockets: Sockets,
    /// The SHA-256 of what the start judged, each under its name, for the
    /// start line.
    pub sums: Vec<(&'static str, String)>,
}

#[cfg(test)]
mod tests;
