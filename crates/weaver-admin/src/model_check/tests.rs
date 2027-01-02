//! The instruments of `weaver-admin-Spec` section 4 (the model's check at
//! pairing), each perturbation-verified by removing its check, run over a
//! scratch root standing for a models root: the scratch directory is where
//! the ancestors are judged from, and this process's uid stands for root.

use super::*;
use crate::scratch::Scratch;
use std::os::unix::fs::{PermissionsExt, symlink};
use weaver_types::{ArtifactRef, DeviceOrdinal};

/// A scratch directory holding a models root, `models/`.
struct Fixture {
    scratch: Scratch,
    root: PathBuf,
}

fn fixture(tag: &str) -> Fixture {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "weaver-model-check-{tag}-{}-{nanos}",
        std::process::id()
    )));
    std::fs::create_dir(&scratch.0).unwrap();
    std::fs::set_permissions(&scratch.0, std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = scratch.0.join("models");
    std::fs::create_dir(&root).unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    Fixture { scratch, root }
}

impl Fixture {
    fn roots(&self) -> Roots {
        Roots {
            roots: vec![self.root.clone()],
            root_owner: nix::unistd::geteuid().as_raw(),
            ancestors_from: self.scratch.0.clone(),
        }
    }

    /// A file beneath the root, its directories made, mode 0644.
    fn write(&self, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        path
    }

    fn check(
        &self,
        artifact: &Path,
        digest: BaseDigest,
        file_type: FileType,
    ) -> Result<LifecycleAnswer, LifecycleRefusal> {
        check(
            &binding(artifact, digest, file_type),
            &self.roots(),
            &stranger(),
        )
    }
}

/// An account that holds nothing here.
fn stranger() -> Account {
    let uid = nix::unistd::geteuid().as_raw().wrapping_add(4242);
    Account {
        uid,
        gids: vec![uid],
    }
}

fn binding(artifact: &Path, digest: BaseDigest, file_type: FileType) -> ModelBinding {
    ModelBinding {
        artifact: ArtifactRef(artifact.display().to_string()),
        devices: vec![DeviceOrdinal(0)],
        sha256: Some(digest),
        file_type: Some(file_type),
        adapter: None,
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn one(bytes: &[u8]) -> BaseDigest {
    BaseDigest::File(sha(bytes))
}

fn list(files: &[&[u8]]) -> BaseDigest {
    BaseDigest::Shards(files.iter().map(|bytes| sha(bytes)).collect())
}

fn gguf_string(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

/// **A GGUF the way the engine lays one out**: magic, version 3, no tensors,
/// `general.architecture`, an array of strings standing for the tokenizer's,
/// `general.file_type` where given, then a split's keys where given, then
/// bytes standing for the weights.
fn gguf(file_type: Option<u32>, split: Option<(u16, u16)>) -> Vec<u8> {
    gguf_of("llama", Some(SERVED), file_type, split)
}

/// SmolLM2's chat form, the shortest served one, whose text the SPU's
/// fixtures hold.
const SERVED: &str = include_str!(
    "../../../weaver-spu/tests/fixtures/chat_forms/872be49dbb638044ad01b60388f48d469ff2980e5f0dccdc22ec907db54d0788.jinja"
);

/// [`gguf`] of a named kind and chat form, the form after the precision.
fn gguf_of(
    kind: &str,
    form: Option<&str>,
    file_type: Option<u32>,
    split: Option<(u16, u16)>,
) -> Vec<u8> {
    let mut keys = 2 + u64::from(form.is_some()) + u64::from(file_type.is_some());
    if split.is_some() {
        keys += 2;
    }
    let mut out = b"GGUF".to_vec();
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&keys.to_le_bytes());
    gguf_string(&mut out, "general.architecture");
    out.extend_from_slice(&GGUF_STRING.to_le_bytes());
    gguf_string(&mut out, kind);
    gguf_string(&mut out, "tokenizer.ggml.tokens");
    out.extend_from_slice(&GGUF_ARRAY.to_le_bytes());
    out.extend_from_slice(&GGUF_STRING.to_le_bytes());
    out.extend_from_slice(&3u64.to_le_bytes());
    for token in ["<s>", "</s>", "hello"] {
        gguf_string(&mut out, token);
    }
    if let Some(value) = file_type {
        gguf_string(&mut out, "general.file_type");
        out.extend_from_slice(&GGUF_U32.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    if let Some(form) = form {
        gguf_string(&mut out, "tokenizer.chat_template");
        out.extend_from_slice(&GGUF_STRING.to_le_bytes());
        gguf_string(&mut out, form);
    }
    if let Some((index, count)) = split {
        gguf_string(&mut out, "split.no");
        out.extend_from_slice(&GGUF_U16.to_le_bytes());
        out.extend_from_slice(&index.to_le_bytes());
        gguf_string(&mut out, "split.count");
        out.extend_from_slice(&GGUF_U16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
    }
    out.extend_from_slice(b"weights standing for tensor data");
    out
}

/// **A safetensors shard**: one tensor per `dtype` given, and metadata.
fn safetensors(dtypes: &[&str]) -> Vec<u8> {
    let mut header = serde_json::Map::new();
    header.insert("__metadata__".into(), serde_json::json!({"format": "pt"}));
    for (index, dtype) in dtypes.iter().enumerate() {
        header.insert(
            format!("tensor.{index}"),
            serde_json::json!({"dtype": dtype, "shape": [1], "data_offsets": [index * 2, index * 2 + 2]}),
        );
    }
    let text = serde_json::to_vec(&header).unwrap();
    let mut out = (text.len() as u64).to_le_bytes().to_vec();
    out.extend_from_slice(&text);
    out.extend(std::iter::repeat_n(7u8, dtypes.len() * 2));
    out
}

fn checked(answer: Result<LifecycleAnswer, LifecycleRefusal>, files: u64, artifact: &Path) {
    assert_eq!(
        answer,
        Ok(LifecycleAnswer::ModelChecked {
            file_type: FileType::Bf16,
            files,
            artifact: artifact.display().to_string(),
        })
    );
}

fn refused_unread(answer: Result<LifecycleAnswer, LifecycleRefusal>, path: &Path, reason: Reason) {
    assert_eq!(
        answer,
        Err(LifecycleRefusal::ModelUnread {
            path: path.display().to_string(),
            reason: reason.word().to_owned(),
        })
    );
}

fn refused_mismatch(
    answer: Result<LifecycleAnswer, LifecycleRefusal>,
    check: ModelCheck,
    declared: &str,
    found: &str,
    path: &Path,
) {
    assert_eq!(
        answer,
        Err(LifecycleRefusal::ModelMismatch {
            check,
            declared: declared.to_owned(),
            found: found.to_owned(),
            path: path.display().to_string(),
        })
    );
}

/// **A fixture that matches answers `ModelChecked`**, naming the file type,
/// the count and the artifact: the baseline every refusal below departs
/// from.
#[test]
fn a_matching_file_answers_model_checked() {
    let fixture = fixture("match");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    checked(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        1,
        &artifact,
    );
}

/// **A directory's files are its regular files in the canonical walk's
/// order**, sidecars and a subdirectory's files included, dot-entries aside,
/// each held to its own digest, the safetensors container read for its
/// `dtype`s (`BF16` with `F32` beside it). Perturbation: leave dot-entries
/// in and the count no longer matches.
#[test]
fn a_matching_directory_answers_model_checked() {
    let fixture = fixture("directory");
    let config = b"{\"architectures\":[\"x\"]}".to_vec();
    let model = safetensors(&["BF16", "F32"]);
    let vocab = b"vocab".to_vec();
    fixture.write("snap/config.json", &config);
    fixture.write("snap/model.safetensors", &model);
    fixture.write("snap/tokenizer/vocab.txt", &vocab);
    fixture.write("snap/.cache/lock", b"bookkeeping");
    let artifact = fixture.root.join("snap");
    checked(
        fixture.check(&artifact, list(&[&config, &model, &vocab]), FileType::Bf16),
        3,
        &artifact,
    );
}

/// **A fixture under a declared `file-type` it does not carry refuses
/// `ModelMismatch` naming `file-type`**, the header's value found as decimal
/// text. Perturbation: skip `judge_gguf` and it answers `ModelChecked`.
#[test]
fn a_file_type_the_header_does_not_carry_refuses() {
    let fixture = fixture("file-type");
    let bytes = gguf(Some(1), None);
    let artifact = fixture.write("base.gguf", &bytes);
    refused_mismatch(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        ModelCheck::FileType,
        "bf16",
        "1",
        &artifact,
    );
}

/// **A GGUF with no `general.file_type` is found `absent`.** Perturbation:
/// answer a missing key as a match and it answers `ModelChecked`.
#[test]
fn a_gguf_without_file_type_is_found_absent() {
    let fixture = fixture("absent");
    let bytes = gguf(None, None);
    let artifact = fixture.write("base.gguf", &bytes);
    refused_mismatch(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        ModelCheck::FileType,
        "bf16",
        "absent",
        &artifact,
    );
}

/// **A `file-type` mismatch outranks a digest mismatch** (the election's
/// point 4): the digests are compared after the last file. Perturbation:
/// compare each digest as its read ends, before the header's judgment, and
/// this refuses `base-sha256`.
#[test]
fn a_file_type_mismatch_outranks_a_digest_mismatch() {
    let fixture = fixture("outranks");
    let sidecar = b"sidecar".to_vec();
    let model = gguf(Some(7), None);
    fixture.write("dir/a.json", &sidecar);
    let container = fixture.write("dir/b.gguf", &model);
    let wrong = BaseDigest::Shards(vec!["0".repeat(64), sha(&model)]);
    refused_mismatch(
        fixture.check(&fixture.root.join("dir"), wrong, FileType::Bf16),
        ModelCheck::FileType,
        "bf16",
        "7",
        &container,
    );
}

/// **A fixture under a `sha256` one byte off refuses `ModelMismatch` naming
/// `base-sha256`**, both digests and the file. Perturbation: skip the digest
/// comparison and it answers `ModelChecked`.
#[test]
fn a_digest_one_byte_off_refuses() {
    let fixture = fixture("digest");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    let actual = sha(&bytes);
    let declared = format!(
        "{}{}",
        &actual[..63],
        if actual.ends_with('0') { '1' } else { '0' }
    );
    refused_mismatch(
        fixture.check(
            &artifact,
            BaseDigest::File(declared.clone()),
            FileType::Bf16,
        ),
        ModelCheck::BaseSha256,
        &declared,
        &actual,
        &artifact,
    );
}

/// **One digest where the artifact is split, and a list where it is one
/// file, refuse by count**, before any byte is read, the two counts as
/// decimal text (the election's point 3). Perturbation: drop the shape check
/// and the first answers `ModelChecked` on its first file alone.
#[test]
fn a_digest_of_the_wrong_shape_refuses_by_count() {
    let fixture = fixture("shape");
    let first = gguf(Some(32), Some((0, 2)));
    let second = gguf(None, Some((1, 2)));
    let shard = fixture.write("split/m-00001-of-00002.gguf", &first);
    fixture.write("split/m-00002-of-00002.gguf", &second);
    refused_mismatch(
        fixture.check(&shard, one(&first), FileType::Bf16),
        ModelCheck::BaseSha256,
        "1",
        "2",
        &shard,
    );
    let single = gguf(Some(32), None);
    let file = fixture.write("one.gguf", &single);
    refused_mismatch(
        fixture.check(&file, list(&[&single]), FileType::Bf16),
        ModelCheck::BaseSha256,
        "1",
        "1",
        &file,
    );
}

/// **A split GGUF whose later shard has no `general.file_type` answers
/// `ModelChecked`**, named by its later shard: the split's later shards
/// carry its `split.*` keys alone, confirmed by their digests. Perturbation:
/// read every GGUF shard's header and the later shard is found `absent`.
#[test]
fn a_split_gguf_whose_later_shard_has_no_file_type_answers_checked() {
    let fixture = fixture("split");
    let first = gguf(Some(32), Some((0, 2)));
    let second = gguf(None, Some((1, 2)));
    fixture.write("split/m-00001-of-00002.gguf", &first);
    let named = fixture.write("split/m-00002-of-00002.gguf", &second);
    checked(
        fixture.check(&named, list(&[&first, &second]), FileType::Bf16),
        2,
        &named,
    );
}

/// **A relative path, one with `..`, and one off both roots refuse
/// `off-mount`.** Perturbation: resolve the path rather than judge its
/// components and the `..` case reads the file.
#[test]
fn a_path_off_both_roots_refuses_off_mount() {
    let fixture = fixture("off-mount");
    let bytes = gguf(Some(32), None);
    let inside = fixture.write("base.gguf", &bytes);
    let outside = fixture.scratch.0.join("base.gguf");
    std::fs::write(&outside, &bytes).unwrap();
    let dotted = fixture.root.join("..").join("base.gguf");
    for artifact in [Path::new("models/base.gguf"), &dotted, &outside] {
        refused_unread(
            fixture.check(artifact, one(&bytes), FileType::Bf16),
            artifact,
            Reason::OffMount,
        );
    }
    checked(
        fixture.check(&inside, one(&bytes), FileType::Bf16),
        1,
        &inside,
    );
}

/// **An absolute link refuses `off-root`**, even one naming a file beneath
/// the root. The route refuses it before the open: perturbation, drop
/// `judge_route`'s refusal of an absolute target and it reads on, to the
/// open's own refusal, which names the same reason, so the perturbation is
/// the route and the absolute target together. The kernel flags are watched
/// by `the_open_beneath_the_root_refuses_a_link_off_it`, which calls the open
/// alone.
#[test]
fn an_absolute_link_refuses_off_root() {
    let fixture = fixture("absolute");
    let bytes = gguf(Some(32), None);
    let target = fixture.write("real.gguf", &bytes);
    let link = fixture.root.join("link.gguf");
    symlink(&target, &link).unwrap();
    refused_unread(
        fixture.check(&link, one(&bytes), FileType::Bf16),
        &link,
        Reason::OffRoot,
    );
}

/// **A link inside the artifact whose target lies off the root refuses
/// `off-root`.** The route refuses it before the open: perturbation, drop
/// `judge_route`'s refusal of a `..` at the root and it reads on. The kernel
/// flags are watched by `the_open_beneath_the_root_refuses_a_link_off_it`.
#[test]
fn a_link_leading_off_the_root_refuses() {
    let fixture = fixture("escape");
    std::fs::write(fixture.scratch.0.join("outside.json"), b"outside").unwrap();
    let model = safetensors(&["BF16"]);
    fixture.write("dir/model.safetensors", &model);
    let link = fixture.root.join("dir/config.json");
    symlink("../../outside.json", &link).unwrap();
    refused_unread(
        fixture.check(
            &fixture.root.join("dir"),
            list(&[b"outside", &model]),
            FileType::Bf16,
        ),
        &link,
        Reason::OffRoot,
    );
}

/// **A file the agent's account owns, or can write by its group or as
/// others, refuses `custody`**, and so does such a directory of the
/// artifact. The owner case owns the root too, the fixture having one
/// owner, so it refuses at the root, the first directory its route passes.
/// Perturbation: answer `false` from `held_by` and each answers.
#[test]
fn a_file_the_agent_holds_refuses_custody() {
    let fixture = fixture("custody");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    let me = nix::unistd::geteuid().as_raw();
    let group = nix::unistd::getegid().as_raw();
    let binding = binding(&artifact, one(&bytes), FileType::Bf16);
    let owner = Account {
        uid: me,
        gids: vec![],
    };
    refused_unread(
        check(&binding, &fixture.roots(), &owner),
        &fixture.root,
        Reason::Custody,
    );
    std::fs::set_permissions(&artifact, std::fs::Permissions::from_mode(0o664)).unwrap();
    let grouped = Account {
        uid: stranger().uid,
        gids: vec![group],
    };
    refused_unread(
        check(&binding, &fixture.roots(), &grouped),
        &artifact,
        Reason::Custody,
    );
    std::fs::set_permissions(&artifact, std::fs::Permissions::from_mode(0o646)).unwrap();
    refused_unread(
        check(&binding, &fixture.roots(), &stranger()),
        &artifact,
        Reason::Custody,
    );
    std::fs::set_permissions(&artifact, std::fs::Permissions::from_mode(0o644)).unwrap();
    let directory = fixture.root.join("dir");
    fixture.write("dir/base.gguf", &bytes);
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o757)).unwrap();
    refused_unread(
        fixture.check(&directory, one(&bytes), FileType::Bf16),
        &directory,
        Reason::Custody,
    );
}

/// **A directory above the root that is not root's, or that its group or
/// others can write, refuses `custody`**, so no other account can redirect
/// the path to the root. Perturbation: skip the ancestors' judgment and it
/// answers.
#[test]
fn an_ancestor_another_account_could_write_refuses_custody() {
    let fixture = fixture("ancestor");
    let above = fixture.scratch.0.join("above");
    let root = above.join("models");
    std::fs::create_dir_all(&root).unwrap();
    let bytes = gguf(Some(32), None);
    let artifact = root.join("base.gguf");
    std::fs::write(&artifact, &bytes).unwrap();
    std::fs::set_permissions(&artifact, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::set_permissions(&above, std::fs::Permissions::from_mode(0o775)).unwrap();
    let roots = Roots {
        roots: vec![root.clone()],
        ..fixture.roots()
    };
    let binding = binding(&artifact, one(&bytes), FileType::Bf16);
    refused_unread(
        check(&binding, &roots, &stranger()),
        &above,
        Reason::Custody,
    );
    std::fs::set_permissions(&above, std::fs::Permissions::from_mode(0o755)).unwrap();
    let elsewhere = Roots {
        root_owner: stranger().uid,
        ..roots.clone()
    };
    refused_unread(
        check(&binding, &elsewhere, &stranger()),
        &fixture.scratch.0,
        Reason::Custody,
    );
    checked(check(&binding, &roots, &stranger()), 1, &artifact);
}

/// **An access ACL on a file of the artifact refuses `custody`**, since the
/// mode bits cannot speak for it (the election's point 7). The ACL is laid
/// as the kernel's extended attribute, one named user granted read.
/// Perturbation: answer `Ok(false)` from `has_access_acl` and it answers.
#[test]
fn an_access_acl_refuses_custody() {
    let fixture = fixture("acl");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    // posix_acl_xattr: version 2, then (tag, perm, id) entries in tag order.
    let mut acl = 2u32.to_le_bytes().to_vec();
    for (tag, perm, id) in [
        (0x01u16, 6u16, u32::MAX),
        (0x02, 4, stranger().uid),
        (0x04, 4, u32::MAX),
        (0x10, 4, u32::MAX),
        (0x20, 4, u32::MAX),
    ] {
        acl.extend_from_slice(&tag.to_le_bytes());
        acl.extend_from_slice(&perm.to_le_bytes());
        acl.extend_from_slice(&id.to_le_bytes());
    }
    let path = std::ffi::CString::new(artifact.as_os_str().as_bytes()).unwrap();
    // SAFETY: a path and a buffer this test owns, valid for the call.
    let set = unsafe {
        nix::libc::setxattr(
            path.as_ptr(),
            c"system.posix_acl_access".as_ptr(),
            acl.as_ptr().cast(),
            acl.len(),
            0,
        )
    };
    assert_eq!(
        set,
        0,
        "the scratch filesystem takes an access ACL: {}",
        Errno::last()
    );
    refused_unread(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        &artifact,
        Reason::Custody,
    );
}

/// **A device node refuses `not-regular`** before any open that could act
/// on it: `/dev/null` beneath `/dev` as the root, root's own. Perturbation:
/// drop the regular-file judgment and the device is opened, refusing
/// `custody` on its mode.
#[test]
fn a_device_node_refuses_not_regular() {
    let roots = Roots {
        roots: vec![PathBuf::from("/dev")],
        root_owner: 0,
        ancestors_from: PathBuf::from("/"),
    };
    let null = Path::new("/dev/null");
    let binding = binding(null, BaseDigest::File(sha(b"")), FileType::Bf16);
    refused_unread(
        check(&binding, &roots, &stranger()),
        null,
        Reason::NotRegular,
    );
}

/// **A named pipe refuses `not-regular`**, before an open that could act on
/// it. Perturbation: as above, and the pipe is opened and read, refusing
/// `header-unparsed`.
#[test]
fn a_named_pipe_refuses_not_regular() {
    let fixture = fixture("fifo");
    let pipe = fixture.root.join("base.gguf");
    nix::unistd::mkfifo(&pipe, nix::sys::stat::Mode::from_bits_truncate(0o644)).unwrap();
    refused_unread(
        fixture.check(&pipe, BaseDigest::File(sha(b"")), FileType::Bf16),
        &pipe,
        Reason::NotRegular,
    );
}

/// **A directory link back to its ancestor refuses `loop`.** Perturbation:
/// drop the stack's check and the walk descends until a name is too long.
#[test]
fn a_directory_link_back_to_its_ancestor_refuses_loop() {
    let fixture = fixture("loop");
    let model = safetensors(&["BF16"]);
    fixture.write("dir/sub/model.safetensors", &model);
    let back = fixture.root.join("dir/sub/back");
    symlink("..", &back).unwrap();
    refused_unread(
        fixture.check(&fixture.root.join("dir"), one(&model), FileType::Bf16),
        &back,
        Reason::Loop,
    );
}

/// **A file with a second hard link refuses `custody`** before its bytes
/// are read. Perturbation: drop the link count's check and it answers.
#[test]
fn a_file_with_a_second_hard_link_refuses_custody() {
    let fixture = fixture("hard-link");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    std::fs::hard_link(&artifact, fixture.scratch.0.join("elsewhere")).unwrap();
    refused_unread(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        &artifact,
        Reason::Custody,
    );
}

/// **A sidecar added after the walk listed its directory refuses
/// `changed`**, naming it. Perturbation: skip both later listings and
/// it answers.
#[test]
fn a_sidecar_added_after_the_listing_refuses_changed() {
    let fixture = fixture("added");
    let model = safetensors(&["BF16"]);
    fixture.write("dir/model.safetensors", &model);
    let directory = fixture.root.join("dir");
    let added = directory.join("added.json");
    let mut add = |at: At| {
        if let At::Digested = at {
            std::fs::write(&added, b"late").unwrap();
        }
    };
    refused_unread(
        check_watched(
            &binding(&directory, one(&model), FileType::Bf16),
            &fixture.roots(),
            &stranger(),
            &mut add,
        ),
        &added,
        Reason::Changed,
    );
}

/// **An object put in another's place under the same name refuses
/// `replaced`**: the file renamed over after its read. Perturbation: skip
/// the final resolutions and it answers.
#[test]
fn a_file_replaced_under_its_name_refuses_replaced() {
    let fixture = fixture("replaced");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    let swap = fixture.write("swap.gguf", &bytes);
    let mut replace = |at: At| {
        if let At::Digested = at {
            std::fs::rename(&swap, &artifact).unwrap();
        }
    };
    refused_unread(
        check_watched(
            &binding(&artifact, one(&bytes), FileType::Bf16),
            &fixture.roots(),
            &stranger(),
            &mut replace,
        ),
        &artifact,
        Reason::Replaced,
    );
}

/// **A file added to a directory already listed again refuses `changed`**
/// (#754), naming it: the writer waits until the first directory is past its
/// second listing and the next one is not. Perturbation: list each directory
/// again once, and it answers.
#[test]
fn a_sidecar_added_between_two_relistings_refuses_changed() {
    let fixture = fixture("between");
    let model = safetensors(&["BF16"]);
    fixture.write("dir/model.safetensors", &model);
    fixture.write("dir/more/side.json", b"{}");
    let directory = fixture.root.join("dir");
    let added = directory.join("added.json");
    let mut add = |at: At| {
        if let At::Relisted = at
            && !added.exists()
        {
            std::fs::write(&added, b"late").unwrap();
        }
    };
    refused_unread(
        check_watched(
            &binding(&directory, list(&[&model, b"{}"]), FileType::Bf16),
            &fixture.roots(),
            &stranger(),
            &mut add,
        ),
        &added,
        Reason::Changed,
    );
}

/// **The file that is opened is the one whose route was judged** (#759): a
/// directory of the route, judged and then changed for one that the agent
/// can write, is not followed, and the name refuses `replaced`.
/// Perturbation: open the file by its path from the root again, and the file
/// that nobody judged answers.
#[test]
fn a_directory_changed_after_its_judgment_is_not_followed() {
    let fixture = fixture("swap");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("a/base.gguf", &bytes);
    fixture.write("open/base.gguf", &bytes);
    let open = fixture.root.join("open");
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    let (a, aside) = (fixture.root.join("a"), fixture.root.join("aside"));
    let mut swap = |at: At| {
        if let At::Judged = at {
            std::fs::rename(&a, &aside).unwrap();
            std::fs::rename(&open, &a).unwrap();
        }
    };
    let answer = check_watched(
        &binding(&artifact, one(&bytes), FileType::Bf16),
        &fixture.roots(),
        &stranger(),
        &mut swap,
    );
    assert!(aside.exists(), "the directory was changed");
    refused_unread(answer, &artifact, Reason::Replaced);
}

/// **The judged file is held until the opened one is compared with it**, so
/// its inode number can not pass to a file put in its place meanwhile. No test
/// can make every file system give a number out again, so this one looks for
/// the descriptor at that moment. Perturbation: drop the pin where the route
/// ends, and none is found.
#[test]
fn the_judged_file_is_held_until_it_is_compared() {
    use std::os::unix::fs::MetadataExt;
    let fixture = fixture("held");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("a/base.gguf", &bytes);
    let judged = std::fs::metadata(&artifact).unwrap();
    let mut first = None;
    let mut look = |at: At| {
        if let (At::Judged, None) = (at, first) {
            first = Some(std::fs::read_dir("/proc/self/fd").unwrap().any(|entry| {
                entry
                    .and_then(|entry| std::fs::metadata(entry.path()))
                    .is_ok_and(|held| (held.dev(), held.ino()) == (judged.dev(), judged.ino()))
            }));
        }
    };
    let answer = check_watched(
        &binding(&artifact, one(&bytes), FileType::Bf16),
        &fixture.roots(),
        &stranger(),
        &mut look,
    );
    assert!(answer.is_ok(), "{answer:?}");
    assert_eq!(first, Some(true), "a descriptor holds the judged file");
}

/// **A directory whose top level holds two containers that are not one
/// split refuses `ambiguous`**, naming the directory. Perturbation: take the
/// first container and it answers.
#[test]
fn two_containers_not_one_split_refuse_ambiguous() {
    let fixture = fixture("ambiguous");
    let a = gguf(Some(32), None);
    let b = gguf(Some(32), None);
    fixture.write("dir/a.gguf", &a);
    fixture.write("dir/b.gguf", &b);
    let directory = fixture.root.join("dir");
    refused_unread(
        fixture.check(&directory, list(&[&a, &b]), FileType::Bf16),
        &directory,
        Reason::Ambiguous,
    );
}

/// **A safetensors header past the bound refuses `header-bound`**, from its
/// length alone. Perturbation: drop the length's bound and the cursor's and
/// it waits for bytes that never come, refusing `header-unparsed` at the
/// end.
#[test]
fn a_safetensors_header_past_the_bound_refuses() {
    let fixture = fixture("bound");
    let mut bytes = (HEADER_BOUND + 1).to_le_bytes().to_vec();
    bytes.extend_from_slice(b"{}");
    let artifact = fixture.write("model.safetensors", &bytes);
    refused_unread(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        &artifact,
        Reason::HeaderBound,
    );
}

/// **A split safetensors artifact named by its first shard with an `F16`
/// tensor in a later shard refuses `ModelMismatch`**, naming the later
/// shard. Perturbation: read the first shard's header alone and it answers.
#[test]
fn an_f16_tensor_in_a_later_safetensors_shard_refuses() {
    let fixture = fixture("st-split");
    let first = safetensors(&["BF16"]);
    let second = safetensors(&["BF16", "F16"]);
    let named = fixture.write("st/model-00001-of-00002.safetensors", &first);
    let later = fixture.write("st/model-00002-of-00002.safetensors", &second);
    refused_mismatch(
        fixture.check(&named, list(&[&first, &second]), FileType::Bf16),
        ModelCheck::FileType,
        "bf16",
        "BF16,F16",
        &later,
    );
}

/// **A GGUF cache snapshot whose files are relative links into a blob store
/// under the root, its names carrying the split pattern and its targets
/// none, answers `ModelChecked`, with renames running beside the walk.** The
/// links' `..` components meet the renames, which the kernel answers with
/// `EAGAIN`, retried. Perturbations: take a link's target name for the split
/// pattern and the blob names carry none, so it refuses by count, and retry
/// no `EAGAIN` and it refuses `unreadable` (both measured 2026-12-10, and
/// fifty runs as written all answered).
#[test]
fn a_cache_snapshot_of_links_into_blobs_answers_beside_renames() {
    let fixture = fixture("cache");
    let first = gguf(Some(32), Some((0, 2)));
    let second = gguf(None, Some((1, 2)));
    let repository = "models--org--base";
    fixture.write(&format!("{repository}/blobs/{}", sha(&first)), &first);
    fixture.write(&format!("{repository}/blobs/{}", sha(&second)), &second);
    let snapshot = fixture.root.join(repository).join("snapshots/0123abcd");
    std::fs::create_dir_all(&snapshot).unwrap();
    for (name, bytes) in [
        ("base-00001-of-00002.gguf", &first),
        ("base-00002-of-00002.gguf", &second),
    ] {
        symlink(format!("../../blobs/{}", sha(bytes)), snapshot.join(name)).unwrap();
    }
    let a = fixture.root.join("churn-a");
    let b = fixture.root.join("churn-b");
    std::fs::create_dir(&a).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let churn = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = std::fs::rename(&a, &b);
                let _ = std::fs::rename(&b, &a);
            }
        })
    };
    let artifact = snapshot.join("base-00001-of-00002.gguf");
    let answer = fixture.check(&artifact, list(&[&first, &second]), FileType::Bf16);
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    churn.join().unwrap();
    checked(answer, 2, &artifact);
}

/// **A declaration that omits a member refuses `ConfigInvalid` naming it**,
/// as a diagnostic one may: the check cannot run without both.
/// Perturbation: default a missing digest and it reads on.
#[test]
fn a_binding_without_a_member_refuses_config_invalid() {
    let fixture = fixture("member");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("base.gguf", &bytes);
    let named = |path: &str| {
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName(path.to_owned())),
        })
    };
    let mut without = binding(&artifact, one(&bytes), FileType::Bf16);
    without.sha256 = None;
    assert_eq!(
        check(&without, &fixture.roots(), &stranger()),
        named("spu-instruction.decoder.model-binding.sha256")
    );
    let mut without = binding(&artifact, one(&bytes), FileType::Bf16);
    without.file_type = None;
    assert_eq!(
        check(&without, &fixture.roots(), &stranger()),
        named("spu-instruction.decoder.model-binding.file-type")
    );
}

/// **The reasons are one closed list of distinct kebab-case words**, the
/// list `weaver-admin-operator-contract` section 8.13 names.
#[test]
fn the_reasons_are_distinct_words() {
    let words: BTreeSet<&str> = Reason::ALL.iter().map(|reason| reason.word()).collect();
    assert_eq!(words.len(), Reason::ALL.len());
    assert!(
        words
            .iter()
            .all(|word| word.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'))
    );
}

/// **A filesystem mounted beneath the root refuses `off-root`**: the
/// instrument, run as uid 0 inside a user and mount namespace, where it
/// mounts a tmpfs beneath the root. Perturbation: open without
/// `RESOLVE_NO_XDEV` and it reads the file on the mount.
#[test]
#[ignore = "run inside a user and mount namespace by the watch below"]
fn a_filesystem_mounted_beneath_the_root_refuses_as_root() {
    let fixture = fixture("mount");
    let mounted = fixture.root.join("mounted");
    std::fs::create_dir(&mounted).unwrap();
    let target = std::ffi::CString::new(mounted.as_os_str().as_bytes()).unwrap();
    // SAFETY: C strings this test owns, valid for the call.
    let rc = unsafe {
        nix::libc::mount(
            c"tmpfs".as_ptr(),
            target.as_ptr(),
            c"tmpfs".as_ptr(),
            0,
            std::ptr::null(),
        )
    };
    assert_eq!(rc, 0, "the namespace mounts a tmpfs: {}", Errno::last());
    let bytes = gguf(Some(32), None);
    let artifact = mounted.join("base.gguf");
    std::fs::write(&artifact, &bytes).unwrap();
    std::fs::set_permissions(&artifact, std::fs::Permissions::from_mode(0o644)).unwrap();
    let answer = fixture.check(&artifact, one(&bytes), FileType::Bf16);
    // Unmounted before the judgment, so the scratch is removed whole.
    // SAFETY: a C string this test owns, valid for the call.
    assert_eq!(unsafe { nix::libc::umount2(target.as_ptr(), 0) }, 0);
    // The route meets the mount at its mount point and names it.
    refused_unread(answer, &mounted, Reason::OffRoot);
}

/// **The watch that runs on an ordinary `cargo test`**: re-executes the
/// instrument above inside `unshare --map-auto --map-root-user --mount` and
/// requires exactly one test passed. A box where the namespace cannot be
/// entered prints a SKIP naming why, as the inventory's identity watch does.
#[test]
fn a_filesystem_mounted_beneath_the_root_is_watched_inside_a_namespace() {
    let exe = std::env::current_exe().expect("the test binary names itself");
    let ran = std::process::Command::new("unshare")
        .args(["--map-auto", "--map-root-user", "--mount"])
        .arg(&exe)
        .args([
            "--exact",
            "model_check::tests::a_filesystem_mounted_beneath_the_root_refuses_as_root",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(std::process::Stdio::null())
        .output();
    let output = match ran {
        Ok(output) => output,
        Err(e) => {
            diag!("SKIP mount-beneath watch: unshare could not run: {e}");
            return;
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.starts_with("unshare:") {
        diag!(
            "SKIP mount-beneath watch: no namespace here: {}",
            stderr.trim()
        );
        return;
    }
    assert!(
        output.status.success() && stdout.contains("test result: ok. 1 passed"),
        "the mount-beneath instrument failed inside the namespace\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

/// **Every directory the path's resolution passes is judged for custody**:
/// the root itself, a directory between the root and the file, and the
/// directory a link's target is reached through, each one the agent's
/// account could write by its mode bits, refuses `custody` naming it, since
/// a rename there would put another file under the confirmed name.
/// Perturbation: drop `judge_route` from `resolve` and each answers.
#[test]
fn a_directory_on_the_route_the_agent_can_write_refuses_custody() {
    let fixture = fixture("route");
    let bytes = gguf(Some(32), None);
    let mode = |path: &Path, bits: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
    };
    let artifact = fixture.write("org/base.gguf", &bytes);
    let org = fixture.root.join("org");
    checked(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        1,
        &artifact,
    );
    mode(&fixture.root, 0o757);
    refused_unread(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        &fixture.root,
        Reason::Custody,
    );
    mode(&fixture.root, 0o755);
    mode(&org, 0o757);
    refused_unread(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        &org,
        Reason::Custody,
    );
    mode(&org, 0o755);
    fixture.write("blobs/one", &bytes);
    let blobs = fixture.root.join("blobs");
    let link = org.join("linked.gguf");
    symlink("../blobs/one", &link).unwrap();
    checked(fixture.check(&link, one(&bytes), FileType::Bf16), 1, &link);
    mode(&blobs, 0o757);
    refused_unread(
        fixture.check(&link, one(&bytes), FileType::Bf16),
        &blobs,
        Reason::Custody,
    );
}

/// **A name whose split fields would be cut inside a character is no
/// split**, and the check answers for it rather than panic: the pattern's
/// fixed offsets fall inside the two bytes of U+00E9 in each name below.
/// Perturbation: slice with `split_at` and the test panics.
#[test]
fn a_name_cut_inside_a_character_is_no_split() {
    for name in [
        "aaaaaaaaaaaa\u{e9}12345678.gguf",
        "abc\u{e9}1234-of-00002.gguf",
    ] {
        assert_eq!(split_pattern(Path::new(name)), None, "{name}");
    }
    let fixture = fixture("character");
    let bytes = gguf(Some(32), None);
    let artifact = fixture.write("aaaaaaaaaaaa\u{e9}12345678.gguf", &bytes);
    checked(
        fixture.check(&artifact, one(&bytes), FileType::Bf16),
        1,
        &artifact,
    );
}

/// **The kernel's own wall, without the route's walk**: `open_beneath` from
/// the root's descriptor refuses `EXDEV` for a relative link whose `..`
/// leaves the root and for an absolute link, and opens a file inside. The
/// route refuses both first in a check, so this calls the open alone.
/// Perturbation: drop `RESOLVE_BENEATH` and the relative link opens, and
/// drop it with `RESOLVE_NO_XDEV` and the absolute one opens too (either
/// flag alone refuses the absolute link, since the jump to `/` crosses
/// filesystems here).
#[test]
fn the_open_beneath_the_root_refuses_a_link_off_it() {
    let fixture = fixture("beneath");
    let outside = fixture.scratch.0.join("outside.gguf");
    std::fs::write(&outside, b"x").unwrap();
    symlink("../outside.gguf", fixture.root.join("up.gguf")).unwrap();
    symlink(&outside, fixture.root.join("absolute.gguf")).unwrap();
    fixture.write("inside.gguf", b"x");
    let root = open_root(&fixture.root, &fixture.roots()).unwrap();
    for name in ["up.gguf", "absolute.gguf"] {
        assert_eq!(
            open_beneath(root.as_fd(), Path::new(name), OFlag::O_PATH).err(),
            Some(Errno::EXDEV),
            "{name}"
        );
    }
    assert!(open_beneath(root.as_fd(), Path::new("inside.gguf"), OFlag::O_PATH).is_ok());
}

/// **The read stops at the size `fstat` gave**: a file that holds a byte
/// past that size, or ends before it, changed during the read and refuses
/// `changed`, so a file another account keeps appending to cannot hold the
/// invocation lock. Perturbation: read to the end of the file, and the two
/// short and long sizes answer the whole file's digest.
#[test]
fn the_read_stops_at_the_size_fstat_gave() {
    let fixture = fixture("bound");
    let bytes = b"0123456789".to_vec();
    let path = fixture.write("sidecar", &bytes);
    let open = || std::fs::File::open(&path).unwrap();
    assert_eq!(
        read_once(&mut open(), 10, Role::Bytes, &path),
        Ok((sha(&bytes), None))
    );
    for size in [9, 11] {
        assert_eq!(
            read_once(&mut open(), size, Role::Bytes, &path),
            Err(unread(&path, Reason::Changed)),
            "{size}"
        );
    }
}

/// **The canonical walk orders each directory's names as bytes, one
/// directory at a time**, so `a/b` is read before `a-c`, where a sort of
/// whole paths puts `a-c` first (`-` sorts before `/`). The runbook's digest
/// command is held to the same layout and order in `deploy/test_plans.py`.
/// Perturbation: sort the walk's files by whole path and the list in
/// walk order refuses.
#[test]
fn the_walk_reads_each_directory_s_names_in_byte_order() {
    let fixture = fixture("order");
    let container = gguf(Some(32), None);
    fixture.write("dir/a/b", b"b");
    fixture.write("dir/a-c", b"c");
    fixture.write("dir/base.gguf", &container);
    fixture.write("dir/.hidden", b"h");
    let artifact = fixture.root.join("dir");
    checked(
        fixture.check(&artifact, list(&[b"b", b"c", &container]), FileType::Bf16),
        3,
        &artifact,
    );
    refused_mismatch(
        fixture.check(&artifact, list(&[b"c", b"b", &container]), FileType::Bf16),
        ModelCheck::BaseSha256,
        &sha(b"c"),
        &sha(b"b"),
        &artifact.join("a/b"),
    );
}

/// **The custody gids hold the group of the agent's name**, the one the
/// start step runs the worker under, beside the passwd primary and the
/// supplementary set. Perturbation: leave the named gid out of the join and
/// a file the worker's group can write passes custody.
#[test]
fn the_custody_gids_hold_the_named_group() {
    assert_eq!(account_gids(100, 2001, &[100, 300]), vec![100, 300, 2001]);
    assert_eq!(account_gids(2001, 2001, &[]), vec![2001]);
}

/// **A split's later shard whose header is of the other format refuses
/// `header-unparsed`**: the first container fixes the format, either way.
/// Perturbations: let each header set the format and the GGUF bytes behind a
/// `.safetensors` name are judged as GGUF and the check answers, and read a
/// later GGUF shard's bytes with no magic and the safetensors bytes behind a
/// `.gguf` name answer.
#[test]
fn a_shard_of_the_other_format_refuses_header_unparsed() {
    let fixture = fixture("mixed");
    let first = safetensors(&["BF16"]);
    let second = gguf(Some(32), None);
    let named = fixture.write("m-00001-of-00002.safetensors", &first);
    let later = fixture.write("m-00002-of-00002.safetensors", &second);
    refused_unread(
        fixture.check(&named, list(&[&first, &second]), FileType::Bf16),
        &later,
        Reason::HeaderUnparsed,
    );
    let first = gguf(Some(32), Some((0, 2)));
    let second = safetensors(&["BF16"]);
    let named = fixture.write("g-00001-of-00002.gguf", &first);
    let later = fixture.write("g-00002-of-00002.gguf", &second);
    refused_unread(
        fixture.check(&named, list(&[&first, &second]), FileType::Bf16),
        &later,
        Reason::HeaderUnparsed,
    );
    let short = b"GG".to_vec();
    let later = fixture.write("g-00002-of-00002.gguf", &short);
    refused_unread(
        fixture.check(&named, list(&[&first, &short]), FileType::Bf16),
        &later,
        Reason::HeaderUnparsed,
    );
}

/// **A reference with a trailing slash names a directory**, as the SPU's
/// look reads it: a file named so refuses `unresolved`, and a directory
/// named so is checked. Perturbation: drop the slash's judgment and the
/// file is checked.
#[test]
fn a_trailing_slash_names_a_directory() {
    let fixture = fixture("slash");
    let bytes = gguf(Some(32), None);
    let file = fixture.write("base.gguf", &bytes);
    let slashed = PathBuf::from(format!("{}/", file.display()));
    refused_unread(
        fixture.check(&slashed, one(&bytes), FileType::Bf16),
        &slashed,
        Reason::Unresolved,
    );
    fixture.write("dir/base.gguf", &bytes);
    let directory = PathBuf::from(format!("{}/", fixture.root.join("dir").display()));
    checked(
        fixture.check(&directory, one(&bytes), FileType::Bf16),
        1,
        &directory,
    );
}

/// **A directory holding one shard of a larger split refuses `unresolved`
/// at a shard it lacks**, as the SPU's pin does. Perturbation: take the one
/// container as the whole base and the check answers.
#[test]
fn a_directory_holding_part_of_a_split_refuses() {
    let fixture = fixture("partial");
    let bytes = gguf(Some(32), Some((0, 2)));
    fixture.write("dir/m-00001-of-00002.gguf", &bytes);
    refused_unread(
        fixture.check(&fixture.root.join("dir"), one(&bytes), FileType::Bf16),
        &fixture.root.join("dir/m-00002-of-00002.gguf"),
        Reason::Unresolved,
    );
}

/// **A `dtype` outside the format's spelling, or more distinct `dtype`s than
/// the bound, refuses `header-unparsed`**, so `found` stays within the
/// service's answer. Perturbation: drop the token rule and the long `dtype`
/// refuses `ModelMismatch` naming it whole, or drop the bound and the
/// seventeen refuse `ModelMismatch`.
#[test]
fn a_dtype_out_of_its_spelling_refuses_header_unparsed() {
    let fixture = fixture("dtype");
    let long = "X".repeat(17);
    let model = safetensors(&[long.as_str()]);
    let artifact = fixture.write("long.safetensors", &model);
    refused_unread(
        fixture.check(&artifact, one(&model), FileType::Bf16),
        &artifact,
        Reason::HeaderUnparsed,
    );
    let names: Vec<String> = (0..17).map(|index| format!("T{index}")).collect();
    let spelled: Vec<&str> = names.iter().map(String::as_str).collect();
    let model = safetensors(&spelled);
    let artifact = fixture.write("many.safetensors", &model);
    refused_unread(
        fixture.check(&artifact, one(&model), FileType::Bf16),
        &artifact,
        Reason::HeaderUnparsed,
    );
    let model = safetensors(&["BF16", "F8_E4M3"]);
    let artifact = fixture.write("short.safetensors", &model);
    refused_mismatch(
        fixture.check(&artifact, one(&model), FileType::Bf16),
        ModelCheck::FileType,
        "bf16",
        "BF16,F8_E4M3",
        &artifact,
    );
}

/// **The deepest root that holds the artifact judges it** (Spec section 4,
/// step 2): where the agent's `models-root` holds `<prefix>/models` beneath
/// it, an artifact beneath the stack's root is read relative to that root,
/// whichever order the roots come in. Perturbation: take the first root that
/// holds it, and the nested row names the outer root.
#[test]
fn the_deepest_root_holding_the_artifact_judges_it() {
    let outer = PathBuf::from("/opt/weaver");
    let inner = PathBuf::from("/opt/weaver/models");
    for roots in [
        vec![outer.clone(), inner.clone()],
        vec![inner.clone(), outer.clone()],
    ] {
        assert_eq!(
            beneath_a_root("/opt/weaver/models/base.gguf", &roots),
            Some((inner.clone(), PathBuf::from("base.gguf"))),
            "{roots:?}"
        );
        assert_eq!(
            beneath_a_root("/opt/weaver/other/base.gguf", &roots),
            Some((outer.clone(), PathBuf::from("other/base.gguf"))),
            "{roots:?}"
        );
    }
    assert_eq!(beneath_a_root("/srv/base.gguf", &[outer, inner]), None);
}

/// **A chat form this agent was not tested with refuses, naming the kind and
/// the form** (Spec section 4): an unlisted text, a listed one that differs by
/// a line feed, one under another kind, and none at all.
///
/// Perturbation: leave the judgment out and each answers `ModelChecked`.
#[test]
fn an_untested_chat_form_refuses_naming_the_kind_and_the_form() {
    let fixture = fixture("chat-form");
    let longer = format!("{SERVED}\n");
    for (kind, form, word) in [
        ("granite", Some("{{ messages }}"), sha(b"{{ messages }}")),
        ("llama", Some(longer.as_str()), sha(longer.as_bytes())),
        ("qwen2", Some(SERVED), sha(SERVED.as_bytes())),
        ("llama", None, "absent".to_owned()),
    ] {
        let bytes = gguf_of(kind, form, Some(1), None);
        let artifact = fixture.write("base.gguf", &bytes);
        assert_eq!(
            fixture.check(&artifact, one(&bytes), FileType::F16),
            Err(LifecycleRefusal::ChatFormUntested {
                architecture: kind.to_owned(),
                form: word,
            })
        );
    }
}

/// **A digest mismatch outranks the chat form**: a file that is not the one
/// named says so first.
///
/// Perturbation: judge the form as the header is read and this refuses
/// `ChatFormUntested`.
#[test]
fn a_digest_mismatch_outranks_the_chat_form() {
    let fixture = fixture("chat-form-order");
    let bytes = gguf_of("granite", Some("{{ messages }}"), Some(1), None);
    let artifact = fixture.write("base.gguf", &bytes);
    refused_mismatch(
        fixture.check(&artifact, one(b"another"), FileType::F16),
        ModelCheck::BaseSha256,
        &sha(b"another"),
        &sha(&bytes),
        &artifact,
    );
}

/// **An artifact of more files than the soft limit of open files is checked**:
/// every file stays open to the check's end, and the limit a root shell begins
/// with is 1024.
///
/// Perturbation: leave the limit as it is and a readable file answers
/// `unreadable`.
#[test]
fn an_artifact_of_more_files_than_the_soft_limit_is_checked() {
    let mut limit = nix::libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit and setrlimit read and write one rlimit.
    unsafe {
        assert_eq!(
            0,
            nix::libc::getrlimit(nix::libc::RLIMIT_NOFILE, &mut limit)
        );
        limit.rlim_cur = 1024;
        assert_eq!(0, nix::libc::setrlimit(nix::libc::RLIMIT_NOFILE, &limit));
    }
    let fixture = fixture("many");
    let model = safetensors(&["BF16"]);
    fixture.write("dir/model.safetensors", &model);
    let sidecar = b"s".to_vec();
    let mut files: Vec<&[u8]> = vec![&model];
    for n in 0..1100 {
        fixture.write(&format!("dir/z{n:04}.json"), &sidecar);
        files.push(&sidecar);
    }
    let directory = fixture.root.join("dir");
    let answer = fixture.check(&directory, list(&files), FileType::Bf16);
    assert!(
        matches!(
            answer,
            Ok(LifecycleAnswer::ModelChecked { files: 1101, .. })
        ),
        "a readable artifact of 1101 files answered {answer:?}"
    );
}
