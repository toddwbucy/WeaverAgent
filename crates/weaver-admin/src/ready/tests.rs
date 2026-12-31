use std::path::PathBuf;

use weaver_types::{DeviceOrdinal, LifecycleRefusal, NotReadyPart};

use super::*;

/// A folder of the test's own, removed when it goes.
fn scratch(tag: &str) -> crate::scratch::Scratch {
    let folder = crate::scratch::Scratch(
        std::env::temp_dir().join(format!("weaver-admin-ready-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn declaring(devices: &[u32]) -> AgentConfig {
    let mut config = crate::tests::serving_with(None, None).config;
    config.spu_instruction.decoder.model_binding.devices =
        devices.iter().copied().map(DeviceOrdinal).collect();
    config
}

fn card(needed: u32, found: u32) -> Result<(), LifecycleRefusal> {
    Err(LifecycleRefusal::NotReady {
        missing: NotReadyPart::Card,
        needed: Some(needed),
        found: Some(found),
    })
}

/// Perturbations: let a second line replace the first, take a relative path,
/// or skip an unknown word, and a row is accepted. Keep the path as it is
/// written, and its slash stays.
#[test]
fn the_list_holds_the_two_disks_each_once() {
    assert_eq!(parse(""), Ok(Disks::default()));
    let both = Disks {
        state: Some("/a b".into()),
        models: Some("/m".into()),
    };
    assert_eq!(parse("models_disk /m\nstate_disk /a b"), Ok(both));
    // By the bytes, since two paths compare equal with and without the slash.
    for (given, kept) in [("/m/", "/m"), ("/m//", "/m"), ("/m/.", "/m"), ("/", "/")] {
        let disks = parse(&format!("models_disk {given}")).expect(given);
        assert_eq!(disks.models.unwrap().as_os_str(), kept, "{given}");
    }
    for (text, said) in [
        ("cards nvidia", "unknown word cards"),
        ("state_disks /a", "unknown word state_disks"),
        ("state_disk /a\nstate_disk /b", "names state_disk twice"),
        ("models_disk /a\nmodels_disk /a", "names models_disk twice"),
        ("state_disk a/b", "not absolute"),
        ("models_disk", "not absolute"),
    ] {
        let failure = parse(text).expect_err(text);
        assert!(failure.contains(said), "{text:?}: {failure}");
    }
}

/// Perturbations: drop the mask's look, the attribute's, or the filesystem's,
/// and a row is accepted.
#[test]
fn a_mount_is_a_known_root_that_is_not_autofs() {
    let root = nix::libc::STATX_ATTR_MOUNT_ROOT as u64;
    let ext4 = 0xef53;
    assert_eq!(judge_mount(root, root, ext4), Ok(()));
    assert!(judge_mount(root, 0, ext4).unwrap_err().contains("kernel"));
    assert!(
        judge_mount(0, root, ext4)
            .unwrap_err()
            .contains("not the root")
    );
    let autofs = nix::libc::AUTOFS_SUPER_MAGIC;
    assert!(
        judge_mount(root, root, autofs)
            .unwrap_err()
            .contains("autofs")
    );
}

/// `/proc` is the one path every machine has a mount at. Perturbation: answer
/// that a disk stands wherever the path does, and the plain folder passes.
#[test]
fn a_disk_is_there_where_a_mount_stands() {
    let folder = scratch("disk");
    assert_eq!(disk_stands(Path::new("/proc")), Ok(()));
    assert!(disk_stands(&folder).unwrap_err().contains("not the root"));
    assert!(disk_stands(&folder.join("gone")).is_err());
    let disks = |state: &str| Disks {
        state: Some(state.into()),
        models: None,
    };
    assert_eq!(judge_state_disk(None), Ok(()));
    assert_eq!(judge_state_disk(Some(&Disks::default())), Ok(()));
    assert_eq!(judge_state_disk(Some(&disks("/proc"))), Ok(()));
    assert_eq!(
        judge_state_disk(Some(&disks(folder.to_str().unwrap()))),
        Err(not_ready(NotReadyPart::StateDisk))
    );
}

/// Perturbations: count the files of `gpus/` too, take the number of devices
/// for the highest ordinal, leave the classifier's or a consult's out, or
/// refuse on more cards than needed, and a row fails.
#[test]
fn the_cards_are_the_highest_ordinal_plus_one() {
    let folder = scratch("cards");
    let base: PathBuf = folder.join("nvidia");
    // No bus to read, so a driver that is away is what is named.
    let ready = |config: &AgentConfig| judge_cards(config, &base, &folder.join("bus"));
    let no_driver = Err(not_ready(NotReadyPart::Driver));
    assert_eq!(ready(&declaring(&[0])), no_driver);
    std::fs::create_dir_all(base.join("gpus/0")).unwrap();
    assert_eq!(ready(&declaring(&[0])), no_driver);
    std::fs::write(base.join("version"), "NVRM\n").unwrap();
    std::fs::write(base.join("gpus/note"), "").unwrap();
    assert_eq!(ready(&declaring(&[0])), Ok(()));
    assert_eq!(ready(&declaring(&[1])), card(2, 1));
    let mut classified = declaring(&[0]);
    let mut binding = classified.spu_instruction.decoder.model_binding.clone();
    binding.devices = vec![DeviceOrdinal(2)];
    let mut consulting = declaring(&[0]);
    consulting.spu_instruction.consults.insert(
        "second".to_string(),
        weaver_types::ConsultInstruction {
            model_binding: binding.clone(),
            tunable_values: Default::default(),
        },
    );
    assert_eq!(ready(&consulting), card(3, 1));
    classified.spu_instruction.classify = Some(weaver_types::ClassifyInstruction {
        max_tokens: None,
        model_binding: binding,
    });
    assert_eq!(ready(&classified), card(3, 1));
    std::fs::create_dir(base.join("gpus/1")).unwrap();
    std::fs::create_dir(base.join("gpus/2")).unwrap();
    assert_eq!(ready(&classified), Ok(()));
    assert_eq!(ready(&declaring(&[0])), Ok(()));
    std::fs::remove_dir_all(base.join("gpus")).unwrap();
    assert_eq!(ready(&declaring(&[0])), card(1, 0));
    // No device named asks for no card and no driver.
    let none = folder.join("none");
    assert_eq!(judge_cards(&declaring(&[]), &none, &none), Ok(()));
}

/// **A machine with no card says that the card is missing**, though its driver
/// is away too, and one whose card the driver did not take names the driver.
///
/// Perturbation: name the driver whatever the bus holds, count a device of
/// another vendor or another class, or name the card where the bus does not
/// read, and a row fails.
#[test]
fn a_machine_with_no_card_misses_the_card_and_not_its_driver() {
    let folder = scratch("no-card");
    let bus = folder.join("bus");
    let ready = || judge_cards(&declaring(&[0]), &folder.join("nvidia"), &bus);
    let no_driver = Err(not_ready(NotReadyPart::Driver));
    let device = |name: &str, vendor: &str, class: &str| {
        let at = bus.join(name);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("vendor"), format!("{vendor}\n")).unwrap();
        std::fs::write(at.join("class"), format!("{class}\n")).unwrap();
    };
    assert_eq!(ready(), no_driver);
    device("0000:00:01.0", "0x1234", "0x030000");
    device("0000:01:00.1", "0x10de", "0x040300");
    assert_eq!(ready(), card(1, 0));
    device("0000:01:00.0", "0x10de", "0x030000");
    assert_eq!(ready(), no_driver);
    device("0000:01:00.0", "0x10de", "0x030200");
    assert_eq!(ready(), no_driver);
}
