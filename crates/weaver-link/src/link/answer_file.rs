//! **The answer file** (Spec 8.2): what the console's answer to a pairing or
//! to a loop's install becomes on the appliance, one form at both ends.

use super::frames::Plane;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// **The answer file** (Spec 8.2): what `pair` writes once the console
/// answers, and `adopt` reads: the address `pair` dialed, which is the
/// console's link address, and the answer's members. It holds certificates
/// alone, so it is readable by the connectors' accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerFile {
    pub server: String,
    pub server_name: String,
    pub agent: String,
    pub agent_id: String,
    #[serde(rename = "box")]
    pub r#box: String,
    pub authority: String,
    /// **Each plane's answer names its own certificate alone** (Spec 8.2):
    /// the pairing's carries `admin` and no `gate`, the loop install's
    /// carries `gate` and no `admin`, and `adopt` refuses as `usage` an
    /// answer lacking its plane's certificate or naming the other's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin: Option<String>,
}

/// The longest answer file `adopt` reads.
const ANSWER_BOUND: u64 = 64 * 1024;

impl AnswerFile {
    /// **The answer's text**, as `write_new` writes it and as the console
    /// hands the loop's install its gate answer (Spec 7.4): pretty JSON and
    /// a newline.
    pub fn text(&self) -> anyhow::Result<String> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    /// **Written new at `path`**, never through a link, mode 0644 whatever
    /// the umask, synced with its directory.
    pub fn write_new(&self, path: &Path) -> anyhow::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
            .map_err(|e| anyhow::anyhow!("creating {}: {e}", path.display()))?;
        file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
        file.write_all(self.text()?.as_bytes())?;
        file.sync_all()?;
        sync_parent(path)?;
        Ok(())
    }

    /// **Read from `path`**, never through a link, a regular file within its
    /// bound, every member in its shape.
    pub fn read(path: &Path) -> anyhow::Result<AnswerFile> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .map_err(|e| anyhow::anyhow!("opening {}: {e}", path.display()))?;
        if !file.metadata()?.file_type().is_file() {
            anyhow::bail!("{} is not a regular file", path.display());
        }
        let mut text = String::new();
        file.take(ANSWER_BOUND + 1).read_to_string(&mut text)?;
        if text.len() as u64 > ANSWER_BOUND {
            anyhow::bail!("{} passes {ANSWER_BOUND} bytes", path.display());
        }
        let answer: AnswerFile = serde_json::from_str(&text)
            .map_err(|_| anyhow::anyhow!("{} is not an answer pair wrote", path.display()))?;
        if !crate::link::names::is_agent_id(&answer.agent_id)
            || crate::link::names::well_formed(&answer.r#box, &answer.agent).is_err()
            || rustls::pki_types::ServerName::try_from(answer.server_name.as_str()).is_err()
            || answer.server.is_empty()
            || answer.server.bytes().any(|b| !(0x21..0x7f).contains(&b))
        {
            anyhow::bail!("{} names a member out of its shape", path.display());
        }
        Ok(answer)
    }

    /// The certificate the answer carries for `plane`, if it carries one.
    pub fn certificate(&self, plane: Plane) -> Option<&str> {
        match plane {
            Plane::Gate => self.gate.as_deref(),
            Plane::Admin => self.admin.as_deref(),
        }
    }
}

/// The directory that holds `path`, synced, so a new name survives a crash.
pub fn sync_parent(path: &Path) -> std::io::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::File::open(parent)?.sync_all()
}
