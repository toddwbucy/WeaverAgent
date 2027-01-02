use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use sha2::Digest as _;
use weaver_types::{LifecycleAnswer, LifecycleRefusal};

use super::{Kept, PROMPT_BOUND, PROMPT_READ_BOUND, lay_copy, read_kept, read_prompt};
use crate::save_points::{Owner, open_directory};

/// A territory with `save-points/` in a scratch directory, under this test's
/// own uid and gid, which stand for root and the access group.
struct Territory {
    _scratch: crate::scratch::Scratch,
    root: PathBuf,
    mine: Owner,
}

impl Territory {
    fn new(tag: &str) -> Territory {
        let root =
            std::env::temp_dir().join(format!("weaver-admin-prompts-{tag}-{}", std::process::id()));
        let scratch = crate::scratch::Scratch(root.clone());
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("save-points")).unwrap();
        Territory {
            _scratch: scratch,
            root,
            mine: Owner {
                uid: nix::unistd::getuid().as_raw(),
                gid: nix::unistd::getgid().as_raw(),
            },
        }
    }

    fn file_owner(&self) -> (u32, u32) {
        (self.mine.uid, self.mine.gid)
    }

    /// The manifest, one line per `(ordinal, prompt member)`, a member of
    /// `None` left out.
    fn manifest(&self, lines: &[(u64, Option<serde_json::Value>)]) {
        let mut text = String::new();
        for (ordinal, prompt) in lines {
            let mut line = serde_json::json!({
                "ordinal": ordinal,
                "digest": "ab",
                "name": format!("n{ordinal}.save-point"),
                "stamp": {"run": "r", "sequence": 1, "turn": 0, "schema": ""},
                "taken": {"wall_ns": "0"},
                "arrived": "leave",
            });
            if let Some(prompt) = prompt {
                line["prompt"] = prompt.clone();
            }
            text.push_str(&format!("{line}\n"));
        }
        let path = self.root.join("save-points").join("save-points.manifest");
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }

    /// `prompts/` at `mode`, holding `bytes` as the copy named by their
    /// digest at `file_mode`. Answers the digest.
    fn keep(&self, bytes: &[u8], mode: u32, file_mode: u32) -> String {
        let digest = sha(bytes);
        let directory = self.root.join("prompts");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o750)).unwrap();
        let copy = directory.join(&digest);
        std::fs::write(&copy, bytes).unwrap();
        std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(file_mode)).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(mode)).unwrap();
        digest
    }

    fn read(&self) -> Result<(LifecycleAnswer, Vec<u8>), LifecycleRefusal> {
        let save_points = open_directory(&self.root.join("save-points")).unwrap();
        let territory = open_directory(&self.root).unwrap();
        read_prompt(
            save_points.as_fd(),
            territory.as_fd(),
            self.file_owner(),
            self.mine,
        )
    }

    fn lay(&self, bytes: &[u8]) -> Result<(), LifecycleRefusal> {
        let territory = open_directory(&self.root).unwrap();
        lay_copy(territory.as_fd(), self.file_owner(), &sha(bytes), bytes)
    }

    fn kept(&self, sha256: &str) -> Result<Kept, LifecycleRefusal> {
        let territory = open_directory(&self.root).unwrap();
        read_kept(territory.as_fd(), self.file_owner(), sha256)
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// **`read-prompt` answers what the latest line holds**, per
/// `weaver-admin-Spec` section 4: no manifest is `NoPrompt`; a latest line
/// holding `null` is `NoPrompt`; one with no member is `PromptUnknown` naming
/// it; a digest whose copy is not kept is `PromptUnkept`; and one whose copy
/// stands is `PromptHeld`, its bytes following. The latest is the line of
/// highest ordinal, whatever an older line holds.
///
/// Perturbations: read the first line rather than the latest, and the second
/// case answers `PromptUnkept` for the older digest; answer `NoPrompt` for a
/// line with no member, and the third case reads `NoPrompt`.
#[test]
fn read_prompt_answers_what_the_latest_line_holds() {
    let t = Territory::new("latest");
    assert_eq!(
        t.read(),
        Ok((LifecycleAnswer::NoPrompt, Vec::new())),
        "no manifest"
    );
    let prompt = b"You are Karl.";
    let digest = sha(prompt);
    t.manifest(&[
        (1, Some(serde_json::json!(digest))),
        (2, Some(serde_json::Value::Null)),
    ]);
    assert_eq!(
        t.read(),
        Ok((LifecycleAnswer::NoPrompt, Vec::new())),
        "a latest null"
    );
    t.manifest(&[(1, Some(serde_json::json!(digest))), (2, None)]);
    assert_eq!(
        t.read(),
        Ok((
            LifecycleAnswer::PromptUnknown {
                save_point: "n2.save-point".into()
            },
            Vec::new()
        )),
        "a latest line with no member"
    );
    t.manifest(&[(1, None), (2, Some(serde_json::json!(digest)))]);
    assert_eq!(
        t.read(),
        Ok((
            LifecycleAnswer::PromptUnkept {
                sha256: digest.clone(),
                save_point: "n2.save-point".into()
            },
            Vec::new()
        )),
        "no prompts/ stands"
    );
    t.keep(prompt, 0o750, 0o640);
    assert_eq!(
        t.read(),
        Ok((
            LifecycleAnswer::PromptHeld {
                sha256: digest.clone(),
                bytes: prompt.len() as u64,
                save_point: "n2.save-point".into()
            },
            prompt.to_vec()
        )),
        "the copy stands"
    );
    std::fs::remove_file(t.root.join("prompts").join(&digest)).unwrap();
    assert!(
        matches!(t.read(), Ok((LifecycleAnswer::PromptUnkept { .. }, _))),
        "prompts/ stands and the copy does not"
    );
}

/// **A copy is judged as a published save point is**, per
/// `weaver-admin-Spec` sections 4 and 9, and one that stands and does not
/// judge refuses `BoundaryUnverified`: bytes that do not digest to the name,
/// a copy or a `prompts/` at another mode, a copy that is a link, a
/// `prompts/` that is a link, and a copy past the bound. A name that is no
/// sha256 never reaches the directory.
///
/// Perturbations: drop the digest comparison, the copy's mode, the
/// directory's mode or the bound, and the matching case reads `Held`.
#[test]
fn a_kept_copy_that_does_not_judge_refuses() {
    let t = Territory::new("judge");
    let prompt = b"You are Ada.";
    let digest = t.keep(prompt, 0o750, 0o640);
    assert_eq!(t.kept(&digest), Ok(Kept::Held(prompt.to_vec())));
    let copy = t.root.join("prompts").join(&digest);
    let refused = |t: &Territory, what: &str| {
        assert_eq!(
            t.kept(&digest),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{what}"
        );
    };

    std::fs::write(&copy, b"other bytes").unwrap();
    refused(&t, "bytes that do not digest to the name");
    std::fs::write(&copy, prompt).unwrap();

    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o644)).unwrap();
    refused(&t, "a copy at 0644");
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o640)).unwrap();

    let directory = t.root.join("prompts");
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    refused(&t, "a prompts/ at 0755");
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o750)).unwrap();
    assert_eq!(t.kept(&digest), Ok(Kept::Held(prompt.to_vec())), "restored");

    let aside = t.root.join("aside");
    std::fs::rename(&copy, &aside).unwrap();
    std::os::unix::fs::symlink(&aside, &copy).unwrap();
    refused(&t, "a copy that is a link");
    std::fs::remove_file(&copy).unwrap();
    std::fs::rename(&aside, &copy).unwrap();

    let elsewhere = t.root.join("elsewhere");
    std::fs::rename(&directory, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &directory).unwrap();
    refused(&t, "a prompts/ that is a link");
    std::fs::remove_file(&directory).unwrap();
    std::fs::rename(&elsewhere, &directory).unwrap();

    // The bound is the Spec's number, written out, so a test built from
    // the constant cannot move with it.
    assert_eq!(PROMPT_BOUND, 32_768);
    assert_eq!(PROMPT_READ_BOUND, 262_144);
    let large = vec![b'a'; 262_145];
    let large_digest = t.keep(&large, 0o750, 0o640);
    assert_eq!(
        t.kept(&large_digest),
        Err(LifecycleRefusal::BoundaryUnverified),
        "a copy past the bound"
    );
    let at_bound = vec![b'b'; 262_144];
    let at_digest = t.keep(&at_bound, 0o750, 0o640);
    assert_eq!(
        t.kept(&at_digest),
        Ok(Kept::Held(at_bound)),
        "a copy at the bound"
    );

    for name in ["../save-points", "AB", ""] {
        assert_eq!(
            t.kept(name),
            Err(LifecycleRefusal::BoundaryUnverified),
            "{name:?} is no sha256"
        );
    }
}

/// **`install-state`'s copy is laid atomically and kept**, per
/// `weaver-admin-Spec` section 4, step 4: `prompts/` made where it does not
/// stand, at `0750`; the copy at `0640`, its bytes digesting to its name,
/// and read back `Held`; a second lay of the same digest keeps the copy
/// standing (the same inode); a stale `.partial` a killed `install-state`
/// left is removed; and a `prompts/` or a copy that stands and does not
/// judge refuses `BoundaryUnverified`, the copy left as it stood.
///
/// Perturbations: lay the copy at `0644`, and the read back refuses; replace
/// a standing copy, and its inode changes; drop the stale removal, and the
/// lay over a `.partial` refuses.
#[test]
fn seeds_copy_is_laid_atomically_and_kept() {
    use std::os::unix::fs::MetadataExt;
    let t = Territory::new("lay");
    let prompt = b"You are Ada.";
    let digest = sha(prompt);
    assert_eq!(t.lay(prompt), Ok(()));
    let directory = t.root.join("prompts");
    let copy = directory.join(&digest);
    assert_eq!(
        std::fs::metadata(&directory).unwrap().permissions().mode() & 0o7777,
        0o750
    );
    assert_eq!(
        std::fs::metadata(&copy).unwrap().permissions().mode() & 0o7777,
        0o640
    );
    assert_eq!(t.kept(&digest), Ok(Kept::Held(prompt.to_vec())));
    let inode = std::fs::metadata(&copy).unwrap().ino();
    assert_eq!(t.lay(prompt), Ok(()), "the same digest again");
    assert_eq!(
        std::fs::metadata(&copy).unwrap().ino(),
        inode,
        "kept, not replaced"
    );

    let other = b"You are Karl.";
    std::fs::write(directory.join(".partial"), b"a killed seed's bytes").unwrap();
    assert_eq!(t.lay(other), Ok(()), "a stale .partial is removed");
    assert!(!directory.join(".partial").exists());
    assert_eq!(t.kept(&sha(other)), Ok(Kept::Held(other.to_vec())));

    let changed = b"You are Grace.";
    std::fs::write(directory.join(sha(changed)), b"not those bytes").unwrap();
    std::fs::set_permissions(
        directory.join(sha(changed)),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    assert_eq!(
        t.lay(changed),
        Err(LifecycleRefusal::BoundaryUnverified),
        "a standing copy that does not digest to its name"
    );
    assert_eq!(
        std::fs::read(directory.join(sha(changed))).unwrap(),
        b"not those bytes",
        "and it is left as it stood"
    );
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        t.lay(b"You are Lin."),
        Err(LifecycleRefusal::BoundaryUnverified),
        "a prompts/ at 0755"
    );
}

/// **`prompts/` is made under a temporary name and renamed into place**, so
/// a `install-state` killed while making it leaves no `prompts/` of the
/// wrong shape: a stale `.prompts.partial` it left, of any mode, is
/// removed, and the lay stands `prompts/` at `0750` with the copy in it.
///
/// Perturbation: drop the stale removal, and the lay refuses at the make.
#[test]
fn prompts_is_made_by_a_rename_and_a_stale_one_is_removed() {
    let t = Territory::new("made");
    let stale = t.root.join(".prompts.partial");
    std::fs::create_dir(&stale).unwrap();
    std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o700)).unwrap();
    let prompt = b"You are Ada.";
    assert_eq!(t.lay(prompt), Ok(()));
    assert!(!stale.exists(), "the stale temporary is gone");
    assert_eq!(
        std::fs::metadata(t.root.join("prompts"))
            .unwrap()
            .permissions()
            .mode()
            & 0o7777,
        0o750
    );
    assert_eq!(t.kept(&sha(prompt)), Ok(Kept::Held(prompt.to_vec())));
}
