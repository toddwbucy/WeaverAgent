//! **A config** (`weaver-shell-con-Spec` section 3): what shell-con needs to
//! know of one tool that runs a program. It is code: the declaration elects it
//! by the tool's name and sets its limits, and nothing names a program of the
//! operator's choice. `write_file` runs no program and has none.
//!
//! Every name that belongs to Python stands here or in [`crate::tree`], so the
//! serve loop, the walls, the start and the spawn read a config and know no
//! program of their own.

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use crate::confine::Sockets;
use crate::layout::Layout;
use crate::tree::Tree;

/// The tool, by the name the model calls.
pub const TOOL: &str = "run_python";

/// The tree's place beneath shell-con's prefix, and the interpreter in it
/// (section 3). The prefix is read from shell-con's own binary, never from
/// the key.
pub const TREE: &str = "lib/weaver-shell-con-python";
pub const INTERPRETER: &str = "lib/weaver-shell-con-python/bin/python3.10";

/// The vector's option that names the interpreter's file.
pub const PATH_FLAG: &str = "--interpreter";

/// The vector's four limits of the config, each with its range, both ends
/// inclusive (`weaver-types-Spec` section 2's ranges).
pub const LIMITS: [(&str, u64, u64); 4] = [
    ("--python-address-space-bytes", 268_435_456, 68_719_476_736),
    ("--python-processes", 16, 4_096),
    ("--python-open-files", 64, 65_536),
    ("--python-file-size-bytes", 1_048_576, 17_179_869_184),
];

/// Whether `flag` is one of the config's five options.
pub fn is_flag(flag: &str) -> bool {
    flag == PATH_FLAG || LIMITS.iter().any(|(name, ..)| *name == flag)
}

/// **The config's values as the vector carries them** (section 2), before
/// anything of the tree is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Values {
    /// The pinned interpreter's file, the fixed path under the prefix.
    pub interpreter: PathBuf,
    pub address_space_bytes: u64,
    pub processes: u64,
    pub open_files: u64,
    pub file_size_bytes: u64,
}

impl Values {
    /// **The five options, all or none** (section 2): each required where the
    /// tool is elected, and none taken where it is not. A fault names the
    /// option. `value` answers an option's text where the vector gave it.
    pub fn parse<'a>(
        value: impl Fn(&str) -> Option<&'a str>,
        elected: bool,
        prefix: &Path,
        decimal: impl Fn(&str) -> Option<u64>,
    ) -> Result<Option<Values>, String> {
        let flags = std::iter::once(PATH_FLAG).chain(LIMITS.iter().map(|(flag, ..)| *flag));
        if !elected {
            return match flags.into_iter().find(|flag| value(flag).is_some()) {
                Some(flag) => Err(format!("{flag} is given and --tools does not hold {TOOL}")),
                None => Ok(None),
            };
        }
        let get = |flag: &str| value(flag).ok_or_else(|| format!("{flag} is missing"));
        let mut limits = [0u64; 4];
        for (slot, (flag, low, high)) in limits.iter_mut().zip(LIMITS) {
            let limit = decimal(get(flag)?).ok_or_else(|| format!("{flag} is not decimal"))?;
            if !(low..=high).contains(&limit) {
                return Err(format!("{flag} {limit} is outside {low} to {high}"));
            }
            *slot = limit;
        }
        let interpreter = PathBuf::from(get(PATH_FLAG)?);
        let fixed = prefix.join(INTERPRETER);
        if interpreter != fixed {
            return Err(format!(
                "{PATH_FLAG} {} is not {}",
                interpreter.display(),
                fixed.display()
            ));
        }
        let [address_space_bytes, processes, open_files, file_size_bytes] = limits;
        Ok(Some(Values {
            interpreter,
            address_space_bytes,
            processes,
            open_files,
            file_size_bytes,
        }))
    }

    /// **`run_python`'s config**, from the vector's values, the tree start step
    /// 7 judged and the places the request works in: the one constructor.
    pub fn config(self, tree: Tree, layout: &Layout) -> Config {
        let bin = self
            .interpreter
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
            program: self.interpreter,
            options: &["-I"],
            text: Text::File(".weaver-request.py"),
            variables: vec![
                ("HOME", layout.work.clone().into_os_string()),
                ("TMPDIR", layout.tmp.clone().into_os_string()),
                ("PATH", bin),
                ("LANG", OsString::from("C.UTF-8")),
            ],
            address_space_bytes: self.address_space_bytes,
            processes: self.processes,
            open_files: self.open_files,
            file_size_bytes: self.file_size_bytes,
            sockets: Sockets::Local,
            sums: vec![("tree", tree.manifest_sha256)],
        }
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
    /// **How the arguments become a command**: `program` is run with
    /// `options` and then the program's text as `text` says.
    pub program: PathBuf,
    pub options: &'static [&'static str],
    pub text: Text,
    /// The environment, whole.
    pub variables: Vec<(&'static str, OsString)>,
    pub address_space_bytes: u64,
    pub processes: u64,
    pub open_files: u64,
    pub file_size_bytes: u64,
    /// The sockets its request's filter lets it make.
    pub sockets: Sockets,
    /// The SHA-256 of what the start judged, each under its name, for the
    /// start line.
    pub sums: Vec<(&'static str, String)>,
}

#[cfg(test)]
mod tests;
