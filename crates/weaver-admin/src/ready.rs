//! **What must stand before a start** (`weaver-admin-Spec-vm-environment`
//! section 1): the disks the agent's root lists in `required-at-load`, and the
//! driver and cards the declaration's `devices` ask for. A machine may be up
//! before any of them is, and each missing one refuses `not_ready`. A start
//! asks for all of it, in the order state disk, models disk, driver, card.
//!
//! It only looks. Nothing here mounts, loads a driver or waits.

use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use weaver_types::{AgentConfig, LifecycleRefusal, NotReadyPart};

/// Where the driver says what it holds, unless the root's `driver-folder`
/// names another, which a machine with a stand-in for the driver does.
pub(crate) const DRIVER_FOLDER: &str = "/proc/driver/nvidia";

/// The devices on the machine's bus, each a folder with its `vendor` and
/// `class`.
pub(crate) const BUS: &str = "/sys/bus/pci/devices";

/// The disks `required-at-load` lists. An empty file lists neither.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Disks {
    pub state: Option<PathBuf>,
    pub models: Option<PathBuf>,
}

/// **The file's lines**, `state_disk <path>` and `models_disk <path>`, each at
/// most once and in any order. The text says what is wrong; the caller names
/// the key.
pub(crate) fn parse(text: &str) -> Result<Disks, String> {
    let mut disks = Disks::default();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (word, path) = line.split_once(' ').unwrap_or((line, ""));
        let slot = match word {
            "state_disk" => &mut disks.state,
            "models_disk" => &mut disks.models,
            _ => return Err(format!("holds the unknown word {word}")),
        };
        // Its parts alone: an `open` of a path with a slash at its end mounts an
        // automount that stands there, and the look must not.
        let path: PathBuf = Path::new(path).components().collect();
        if !path.is_absolute() {
            return Err(format!("gives {word} a path that is not absolute"));
        }
        if slot.replace(path).is_some() {
            return Err(format!("names {word} twice"));
        }
    }
    Ok(disks)
}

fn not_ready(missing: NotReadyPart) -> LifecycleRefusal {
    LifecycleRefusal::NotReady {
        missing,
        needed: None,
        found: None,
    }
}

/// **The state disk**, asked before the territory is opened, since the
/// territory lies on it.
pub(crate) fn judge_state_disk(disks: Option<&Disks>) -> Result<(), LifecycleRefusal> {
    judge_disk(
        disks.and_then(|disks| disks.state.as_deref()),
        NotReadyPart::StateDisk,
    )
}

/// **The models disk**, which a start is asked for before its cards.
pub(crate) fn judge_models_disk(disks: Option<&Disks>) -> Result<(), LifecycleRefusal> {
    judge_disk(
        disks.and_then(|disks| disks.models.as_deref()),
        NotReadyPart::ModelsDisk,
    )
}

fn judge_disk(path: Option<&Path>, missing: NotReadyPart) -> Result<(), LifecycleRefusal> {
    let Some(path) = path else { return Ok(()) };
    disk_stands(path).map_err(|why| {
        diag!(
            "weaver-admin: not ready: no disk is mounted at {}: {why}",
            path.display()
        );
        not_ready(missing)
    })
}

/// **A disk is there where its path is the root of a mount**, and what is
/// mounted there is not `autofs`, which stands in for a disk not yet up. A
/// bind mount of a folder is a mount. One descriptor answers both questions,
/// and opening it starts no automount at the path itself. A folder above it is
/// walked as in any path.
fn disk_stands(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let at = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_PATH)
        .open(path)
        .map_err(|e| e.to_string())?;
    // SAFETY: all zeroes is a `statx` the kernel fills.
    let mut said: nix::libc::statx = unsafe { std::mem::zeroed() };
    // SAFETY: a descriptor held open, an empty C string and a `statx` to fill.
    let answered = unsafe {
        nix::libc::statx(
            at.as_raw_fd(),
            c"".as_ptr(),
            nix::libc::AT_EMPTY_PATH | nix::libc::AT_NO_AUTOMOUNT,
            nix::libc::STATX_TYPE,
            &mut said,
        )
    };
    if answered != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let filesystem = nix::sys::statfs::fstatfs(&at)
        .map_err(|e| e.to_string())?
        .filesystem_type();
    judge_mount(
        said.stx_attributes,
        said.stx_attributes_mask,
        filesystem.0 as i64,
    )
    .map_err(str::to_string)
}

/// The judgment of what the kernel said of one path.
fn judge_mount(attributes: u64, mask: u64, filesystem: i64) -> Result<(), &'static str> {
    let root = nix::libc::STATX_ATTR_MOUNT_ROOT as u64;
    if mask & root == 0 {
        return Err("this kernel does not say whether a path is the root of a mount");
    }
    if attributes & root == 0 {
        return Err("it is not the root of a mount");
    }
    if filesystem == nix::libc::AUTOFS_SUPER_MAGIC {
        return Err("what is mounted there is autofs");
    }
    Ok(())
}

/// **The cards a declaration needs**: the highest number in any model's
/// `devices`, plus one. None where every `devices` is empty.
fn cards_needed(config: &AgentConfig) -> Option<u32> {
    let spu = &config.spu_instruction;
    std::iter::once(&spu.decoder.model_binding)
        .chain(spu.classify.iter().map(|classify| &classify.model_binding))
        .chain(spu.consults.values().map(|consult| &consult.model_binding))
        .flat_map(|binding| &binding.devices)
        .map(|device| device.0.saturating_add(1))
        .max()
}

/// **The NVIDIA display devices on the bus**, by the vendor and the two
/// classes that `weaver-setup` counts a card by. None where the bus does not
/// read.
fn cards_on_the_bus(bus: &Path) -> Option<u32> {
    let holds = |folder: &Path, name: &str, starts: &[&str]| {
        std::fs::read_to_string(folder.join(name))
            .is_ok_and(|text| starts.iter().any(|start| text.trim().starts_with(start)))
    };
    let count = std::fs::read_dir(bus)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|folder| {
            holds(folder, "vendor", &["0x10de"]) && holds(folder, "class", &["0x0300", "0x0302"])
        })
        .count();
    Some(u32::try_from(count).unwrap_or(u32::MAX))
}

/// **The driver and then the cards**, asked where a model starts. The driver
/// is there where its folder holds `version`, and each card is a folder in its
/// `gpus/`. More cards than are needed is fine.
///
/// **A machine with no card has no driver either**, since the driver does not
/// stay loaded without one. So where the driver is away and the bus holds no
/// card at all, the card is what is missing, and the refusal says so.
pub(crate) fn judge_cards(
    config: &AgentConfig,
    driver: &Path,
    bus: &Path,
) -> Result<(), LifecycleRefusal> {
    let Some(needed) = cards_needed(config) else {
        return Ok(());
    };
    let version = driver.join("version");
    if let Err(why) = std::fs::metadata(&version) {
        if cards_on_the_bus(bus) == Some(0) {
            diag!(
                "weaver-admin: not ready: the declaration needs {needed} cards and this machine \
                 has none"
            );
            return Err(LifecycleRefusal::NotReady {
                missing: NotReadyPart::Card,
                needed: Some(needed),
                found: Some(0),
            });
        }
        diag!(
            "weaver-admin: not ready: the card's driver is not there: {}: {why}",
            version.display()
        );
        return Err(not_ready(NotReadyPart::Driver));
    }
    let gpus = driver.join("gpus");
    let found = match std::fs::read_dir(&gpus) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .count(),
        Err(why) => {
            diag!("weaver-admin: {} does not read: {why}", gpus.display());
            0
        }
    };
    let found = u32::try_from(found).unwrap_or(u32::MAX);
    if found < needed {
        diag!(
            "weaver-admin: not ready: the declaration needs {needed} cards and {} holds {found}",
            gpus.display()
        );
        return Err(LifecycleRefusal::NotReady {
            missing: NotReadyPart::Card,
            needed: Some(needed),
            found: Some(found),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
