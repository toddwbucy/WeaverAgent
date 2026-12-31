//! Test-only: the save points an agent keeps, per `weaver-admin-Spec` section
//! 4 and `weaver-admin-operator-contract` section 8.22.

use super::*;
use crate::save_points::tests::save_point;
use crate::save_points::{
    ANSWER_BOUND, Arrival, LinePrompt, append_line, judge, list, next_ordinal, open_directory,
    publish, published_name, select,
};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use weaver_types::kept::{MARKS_HELD, SavePointMark};
use weaver_types::{Loadable, SavePointLine};

/// A scratch directory of published save points and their manifest.
struct Published {
    _scratch: crate::scratch::Scratch,
    dir: std::path::PathBuf,
    fd: OwnedFd,
    digests: Vec<String>,
}

fn mine() -> Owner {
    Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    }
}

fn owner() -> (u32, u32) {
    (mine().uid, mine().gid)
}

fn mark(save_point: &str, owner: &str) -> SavePointMark {
    SavePointMark {
        save_point: save_point.into(),
        owner: owner.into(),
    }
}

impl Published {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("weaver-admin-kept-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fd = open_directory(&dir).unwrap();
        Published {
            _scratch: crate::scratch::Scratch(dir.clone()),
            dir,
            fd,
            digests: Vec::new(),
        }
    }

    /// `count` save points more, each of a state of its own.
    fn with(mut self, count: usize) -> Self {
        for _ in 0..count {
            self.add(None);
        }
        self
    }

    /// One save point more, which counts with `idle_since`.
    fn add(&mut self, idle_since: Option<&str>) -> String {
        let at = self.digests.len() as u64 + 1;
        let bytes = save_point("r-1", at, 1, at * 1_000_000_000, format!("{at}").as_bytes());
        let judged = judge(&bytes).unwrap();
        let name = published_name(&judged);
        std::fs::write(self.dir.join(&name), &bytes).unwrap();
        std::fs::set_permissions(self.dir.join(&name), std::fs::Permissions::from_mode(0o640))
            .unwrap();
        let line = ManifestLine {
            ordinal: next_ordinal(&self.lines()),
            digest: judged.digest.clone(),
            name,
            stamp: judged.stamp,
            position: None,
            arrived: Arrival::Leave,
            prompt: LinePrompt::Absent,
            entries: None,
            changes_given_up: 0,
            idle_since: idle_since.map(str::to_string),
        };
        append_line(self.fd.as_fd(), mine(), &line).unwrap();
        self.digests.push(judged.digest.clone());
        judged.digest
    }

    fn lines(&self) -> Vec<ManifestLine> {
        read_manifest(self.fd.as_fd(), mine()).unwrap()
    }

    /// The places, from one, of the save points whose files stand.
    fn files(&self) -> Vec<usize> {
        let names: Vec<String> = std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        (1..=self.digests.len())
            .filter(|at| {
                names
                    .iter()
                    .any(|name| name.contains(&self.digests[at - 1]))
            })
            .collect()
    }

    /// The places of the save points the manifest lists.
    fn listed(&self) -> Vec<usize> {
        self.lines()
            .iter()
            .map(|line| self.place(&line.digest))
            .collect()
    }

    fn place(&self, digest: &str) -> usize {
        self.digests.iter().position(|d| d == digest).unwrap() + 1
    }

    /// The file of a place, gone as after a removal cut short.
    fn lose(&self, at: usize) {
        let line = self.lines().into_iter().find(|l| l.ordinal == at as u64);
        std::fs::remove_file(self.dir.join(line.unwrap().name)).unwrap();
    }

    fn remove(&self, kept: &Kept) -> Vec<String> {
        let mut said = Vec::new();
        remove_past_the_newest(self.fd.as_fd(), mine(), kept, &mut |line| {
            said.push(line.to_string())
        });
        said
    }

    fn list(&self, kept: &Kept) -> Vec<SavePointLine> {
        match list(self.fd.as_fd(), owner(), mine(), kept).unwrap() {
            LifecycleAnswer::SavePoints { lines, .. } => lines,
            other => panic!("a list, not {other:?}"),
        }
    }
}

/// **The newest ten stay and the older ones go, the oldest first**, one line
/// said for each, the manifest's lines with their files; an entry that no line
/// names is not touched, and the next ordinal goes on from the newest.
///
/// Perturbations: remove the newest first, and the lines said fail; keep nine,
/// and the files fail; leave the manifest whole, and the list fails; replace
/// it under another mode, and the manifest no longer reads.
#[test]
fn the_newest_ten_stay_and_the_oldest_goes_first() {
    let held = Published::new("ten").with(12);
    let foreign = format!("20261231T000000Z-{}{SUFFIX}", "f".repeat(64));
    std::fs::write(held.dir.join(&foreign), b"by hand").unwrap();
    let names: Vec<String> = held.lines()[..2].iter().map(|l| l.name.clone()).collect();
    let said = held.remove(&Kept::default());
    assert_eq!(
        said,
        names
            .iter()
            .map(|name| format!("removed the save point {name}, older than the newest 10"))
            .collect::<Vec<_>>()
    );
    assert_eq!(held.files(), (3..=12).collect::<Vec<_>>());
    assert_eq!(held.listed(), (3..=12).collect::<Vec<_>>());
    assert_eq!(next_ordinal(&held.lines()), 13);
    assert!(held.dir.join(&foreign).exists());
    assert!(!held.dir.join(MANIFEST_PARTIAL).exists());
    assert_eq!(held.remove(&Kept::default()), Vec::<String>::new());
    // An agent at its number, or under it, loses nothing.
    let few = Published::new("few").with(10);
    assert_eq!(few.remove(&Kept::default()), Vec::<String>::new());
    assert_eq!(few.files().len(), 10);
}

/// **Where nobody says that a run did nothing, its save point counts for
/// itself** (Spec section 4, the safe side): eleven whose reports were silent
/// are eleven, and one whose report names a save point that no line holds
/// counts for itself too. So a mistake keeps one too many and never takes one
/// that was asked for.
///
/// Perturbations: count two neighbours of one run and turn as one, and
/// nothing goes; take the name of a save point nobody lists, and the second
/// part fails.
#[test]
fn a_silent_report_counts_for_itself() {
    let held = Published::new("silent").with(11);
    assert_eq!(held.remove(&Kept::default()).len(), 1);
    assert_eq!(held.files(), (2..=11).collect::<Vec<_>>());
    assert_eq!(counts_with(&held.lines(), None), None);
    assert_eq!(counts_with(&held.lines(), Some(&"9".repeat(64))), None);
}

/// **Save points that only loads and unloads made count as one, and every
/// file of the one stays**: nine of a state of their own, then one with four
/// more after it that did nothing, are ten. A state more, and the oldest goes;
/// the state with five files goes whole once ten newer ones stand.
///
/// Perturbations: count each file, and the first part removes four; keep the
/// newest file of each alone, and it removes four too.
#[test]
fn loads_that_did_nothing_count_once_and_keep_every_file() {
    let mut held = Published::new("idle").with(10);
    let root = held.digests[9].clone();
    for _ in 0..4 {
        held.add(Some(&root));
    }
    assert_eq!(held.remove(&Kept::default()), Vec::<String>::new());
    assert_eq!(held.files().len(), 14);
    held.add(None);
    held.remove(&Kept::default());
    assert_eq!(held.files(), (2..=15).collect::<Vec<_>>());
    for _ in 0..9 {
        held.add(None);
    }
    held.remove(&Kept::default());
    assert_eq!(held.files(), (15..=24).collect::<Vec<_>>());
}

/// **A line takes what its report says of the load, and passes the first one
/// on**: a run that did nothing on the first, and a second that did nothing on
/// that, both count with the first; the line reads back, and a restore's line
/// names what its file counts with.
///
/// Perturbations: write the report's own word, and the second names the
/// first's follower; drop the member from the line, and nothing reads back.
#[test]
fn a_published_line_names_the_first_it_counts_with() {
    let scratch = Published::new("chain").with(1);
    let room = scratch.dir.join("room");
    std::fs::create_dir(&room).unwrap();
    let mut loaded = scratch.digests[0].clone();
    let mut digests = vec![loaded.clone()];
    for at in 2..=3u64 {
        let bytes = save_point("r-1", at, 1, at * 1_000_000_000, b"again");
        let digest = judge(&bytes).unwrap().digest;
        std::fs::write(room.join(format!("{digest}{SUFFIX}")), &bytes).unwrap();
        let report = weaver_types::SavePointReport {
            save_point: digest.clone(),
            name: format!("{digest}{SUFFIX}"),
            run: weaver_types::RunId("r-1".into()),
            sequence: at,
            turn: 1,
            event_run: weaver_types::RunId("r-1".into()),
            position: at,
            files: None,
            prompt: weaver_types::HeldPrompt::None,
            entries: None,
            idle_since: Some(loaded.clone()),
        };
        publish(
            open_directory(&room).unwrap().as_fd(),
            mine().uid,
            scratch.fd.as_fd(),
            owner(),
            mine(),
            &[(report, Arrival::Leave)],
        )
        .unwrap();
        loaded = digest.clone();
        digests.push(digest);
    }
    let since = |at: usize| scratch.lines()[at].idle_since.clone();
    assert_eq!(since(0), None);
    assert_eq!(since(1).as_deref(), Some(digests[0].as_str()));
    assert_eq!(since(2).as_deref(), Some(digests[0].as_str()));
    super::super::name_at_restore(scratch.fd.as_fd(), owner(), &digests[1], mine(), 0).unwrap();
    assert_eq!(since(3).as_deref(), Some(digests[0].as_str()));
}

/// **A marked save point stands beside the ten**: it is not counted and never
/// goes, under either kind of owner, and once its last mark is lifted it goes
/// as any other.
///
/// **A load of a marked one after which nothing was done counts no more than
/// the marked one does**: its file stays, and none of the ten goes for it.
///
/// Perturbations: count the marked ones, and the third goes; pass the marks
/// over, and the first goes; count what counts with a marked one, and the
/// second of the last part goes.
#[test]
fn a_marked_save_point_is_not_counted_and_never_goes() {
    let held = Published::new("marked").with(13);
    let mut kept = Kept {
        marks: vec![
            mark(&held.digests[0], "person"),
            mark(&held.digests[0], "tp-0123456789abcdef"),
            mark(&held.digests[7], "tp-0123456789abcdef"),
        ],
        ..Kept::default()
    };
    held.remove(&kept);
    let stand = [vec![1], (3..=13).collect()].concat();
    assert_eq!(held.files(), stand);
    assert_eq!(held.listed(), stand);
    kept.marks.remove(0);
    assert_eq!(held.remove(&kept), Vec::<String>::new());
    kept.marks.remove(0);
    held.remove(&kept);
    assert_eq!(held.files(), (3..=13).collect::<Vec<_>>());

    let mut held = Published::new("marked-idle").with(11);
    let root = held.digests[0].clone();
    held.add(Some(&root));
    let kept = Kept {
        marks: vec![mark(&root, "person")],
        ..Kept::default()
    };
    assert_eq!(held.remove(&kept), Vec::<String>::new());
    assert_eq!(held.files(), (1..=12).collect::<Vec<_>>());
}

/// **The one the next load restores never goes**, not at the smallest number,
/// and not where it is an old one that a person named again.
///
/// Perturbation: rank each by its oldest line, and the one named again goes.
#[test]
fn the_next_loads_save_point_never_goes() {
    let held = Published::new("next").with(5);
    let one = Kept {
        keep: 1,
        ..Kept::default()
    };
    super::super::name_at_restore(held.fd.as_fd(), owner(), &held.digests[1], mine(), 0).unwrap();
    held.remove(&one);
    assert_eq!(held.files(), [2]);
    assert_eq!(held.listed(), [2, 2], "both of its lines stay");
    let next = select(held.fd.as_fd(), owner(), mine()).unwrap().unwrap();
    assert_eq!(next.line.digest, held.digests[1]);
}

/// **A removal cut short leaves a list that is true** (the Planner's test of
/// 2026-12-31): the lines whose files are gone are listed as not loadable, a
/// load that is told nothing takes the newest, and the next clean unload drops
/// those lines without counting them. A line whose file went by itself, among
/// the ones that stay, stays in the list, which says so.
///
/// Perturbations: count the ones that are gone, and a third file stays; drop
/// every line whose file is gone, and the seventh is missing; drop none, and
/// the first two stay listed.
#[test]
fn a_removal_cut_short_leaves_a_list_that_is_true() {
    let held = Published::new("cut-short").with(14);
    held.lose(1);
    held.lose(2);
    held.lose(7);
    let listed = held.list(&Kept::default());
    for line in &listed {
        let gone = [1, 2, 7].contains(&line.ordinal);
        assert_eq!(line.loadable != Loadable::Yes, gone, "{line:?}");
    }
    assert_eq!(listed.len(), 14);
    let next = select(held.fd.as_fd(), owner(), mine()).unwrap().unwrap();
    assert_eq!(next.line.digest, held.digests[13]);
    assert_eq!(held.remove(&Kept::default()).len(), 1);
    assert_eq!(held.listed(), (4..=14).collect::<Vec<_>>());
    assert_eq!(held.files().len(), 10);
}

/// **A line that stays is written as it stood**: a member that a later build
/// wrote, and this one does not know, is still in it after a removal, and so
/// is the order of its members.
///
/// Perturbation: write the lines from what this build reads of them, and the
/// member is gone.
#[test]
fn a_line_that_stays_keeps_what_this_build_does_not_know() {
    let held = Published::new("as-it-stood").with(11);
    let manifest = held.dir.join(crate::save_points::MANIFEST);
    let later: Vec<String> = std::fs::read_to_string(&manifest)
        .unwrap()
        .lines()
        .map(|line| {
            format!(
                "{{\"later\":[1,{{\"b\":2,\"a\":1}}],{}",
                line.strip_prefix('{').unwrap()
            )
        })
        .collect();
    std::fs::write(&manifest, format!("{}\n", later.join("\n"))).unwrap();
    assert_eq!(held.remove(&Kept::default()).len(), 1);
    assert_eq!(
        std::fs::read_to_string(&manifest).unwrap(),
        format!("{}\n", later[1..].join("\n"))
    );
}

/// **A line takes only its own file with it**: one that names another entry
/// has nothing unlinked. A file that does not go stops the removal, the lines
/// whole, and is said.
///
/// Perturbations: unlink whatever a line names, and the other entry goes; go
/// on past a failure, and the second file goes.
#[test]
fn only_a_lines_own_file_goes_and_a_failure_stops() {
    let held = Published::new("own").with(12);
    let mut lines = held.lines();
    std::fs::write(held.dir.join("other.save-point"), b"x").unwrap();
    lines[0].name = "other.save-point".into();
    let texts: Vec<String> = lines
        .iter()
        .map(|line| crate::save_points::render_line(line).trim_end().to_string())
        .collect();
    replace_manifest(held.fd.as_fd(), mine(), &texts).unwrap();
    assert_eq!(held.remove(&Kept::default()).len(), 1);
    assert!(held.dir.join("other.save-point").exists());
    assert_eq!(held.listed(), [vec![1], (3..=12).collect()].concat());

    let held = Published::new("stops").with(12);
    let first = held.lines()[0].name.clone();
    held.lose(1);
    std::fs::create_dir(held.dir.join(&first)).unwrap();
    let said = held.remove(&Kept::default());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with(&format!("the save point {first} is not removed")),
        "{said:?}"
    );
    assert_eq!(held.listed().len(), 12);
    assert!(held.files().contains(&2));
}

/// **The list names the number and the marks, and a marked one stays in it
/// where it is cut**, by its newest line; the newest line stays too, and
/// `cut` counts what was left out. **A hundred marks fit in one answer.**
///
/// Perturbations: fill the answer from the newest alone, and the marked one
/// is missing; leave the marks off a line, and the owners fail.
#[test]
fn a_marked_save_point_stays_in_a_cut_list() {
    let held = Published::new("cut-list").with(9);
    let kept = Kept {
        keep: 7,
        marks: vec![
            mark(&held.digests[1], "person"),
            mark(&held.digests[1], "tp-0123456789abcdef"),
        ],
    };
    let lines = held.lines();
    let whole = super::super::list_within(held.fd.as_fd(), owner(), &lines, &kept, ANSWER_BOUND);
    let bound = serde_json::to_string(&whole.unwrap()).unwrap().len() * 5 / 9;
    let LifecycleAnswer::SavePoints { keep, lines, cut } =
        super::super::list_within(held.fd.as_fd(), owner(), &lines, &kept, bound).unwrap()
    else {
        panic!("a list");
    };
    assert_eq!(keep, Some(7));
    let ordinals: Vec<u64> = lines.iter().map(|line| line.ordinal).collect();
    assert_eq!(ordinals[0], 2, "{ordinals:?}");
    assert_eq!(ordinals.last(), Some(&9));
    assert!(ordinals.windows(2).all(|two| two[0] < two[1]));
    assert_eq!(cut, Some(9 - ordinals.len() as u64));
    assert_eq!(lines[0].marks, ["person", "tp-0123456789abcdef"]);
    assert!(lines[1..].iter().all(|line| line.marks.is_empty()));

    let many = Published::new("many-marks").with(MARKS_HELD + 40);
    let kept = Kept {
        keep: 10,
        marks: many.digests[..MARKS_HELD]
            .iter()
            .map(|digest| mark(digest, "tp-0123456789abcdef"))
            .collect(),
    };
    let listed = many.list(&kept);
    let marked = listed.iter().filter(|line| !line.marks.is_empty()).count();
    assert_eq!(marked, MARKS_HELD);
    assert_eq!(listed.last().unwrap().ordinal, 140);
}

/// An agent whose territory holds one published save point.
fn agent(tag: &str) -> (ServiceConfig, String, std::path::PathBuf) {
    let (config, report, base) = crate::tests::territory_with_one_room_file(tag);
    let room = config.territory.join(super::super::ROOM);
    publish(
        open_directory(&room).unwrap().as_fd(),
        mine().uid,
        config.save_points_fd().unwrap(),
        config.file_owner(),
        mine(),
        &[],
    )
    .unwrap();
    (config, report.save_point, base)
}

/// **The verb keeps the number and the marks**: each ask answers what stands
/// after it, the same ask twice the same, and the file reads back. A mark on a
/// save point that is not there, or whose file is gone or changed, answers so
/// and writes nothing; lifting a mark that does not stand is done. What does
/// not read, and the mark past the last, refuse with their word and change
/// nothing. A file that does not read refuses, and nothing is written over it.
///
/// Perturbations: mark what no line names, and `not here` fails; write before
/// the count is judged, and the last part fails; read a broken file as the
/// default, and the broken one is written over.
#[test]
fn the_verb_keeps_the_number_and_the_marks() {
    let (config, digest, base) = agent("keep-verb");
    let file = config.territory.join(FILE);
    let ask = |line: &str| keep(&config, mine(), line.as_bytes());
    let answer =
        |keep: u64, marks: Vec<SavePointMark>| Ok(LifecycleAnswer::SavePointsKept { keep, marks });
    let spelled = |word: &str, digest: &str| {
        format!("{{\"{word}\":{{\"save_point\":\"{digest}\",\"owner\":\"person\"}}}}\n")
    };
    let refused = |cause| Err(LifecycleRefusal::KeepRefused { cause });
    let read_back = || read(config.territory_fd().unwrap(), config.access_gid);

    assert_eq!(read_back(), Ok(Kept::default()));
    let not_here = Ok(LifecycleAnswer::SavePointNotHere {
        save_point: "a".repeat(64),
    });
    assert_eq!(ask(&spelled("mark", &"a".repeat(64))), not_here);
    assert!(!file.exists(), "nothing is written");
    assert_eq!(ask("{\"keep\":3}\n"), answer(3, vec![]));
    let one = vec![mark(&digest, "person")];
    assert_eq!(ask(&spelled("mark", &digest)), answer(3, one.clone()));
    assert_eq!(ask(&spelled("mark", &digest)), answer(3, one.clone()));
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o7777,
        0o640
    );
    for line in ["", "{\"keep\":0}\n", "{\"keep\":1001}\n", "{}\n", "x\n"] {
        assert_eq!(ask(line), refused(KeepInput::Input), "{line:?}");
    }
    assert_eq!(
        read_back(),
        Ok(Kept {
            keep: 3,
            marks: one.clone()
        })
    );
    // Its file gone, a new mark is refused as not here and the old one lifts.
    let published = crate::tests::manifest_lines(&config)[0].name.clone();
    let path = config.territory.join("save-points").join(&published);
    std::fs::remove_file(&path).unwrap();
    assert!(matches!(
        ask(&spelled("mark", &digest)),
        Ok(LifecycleAnswer::SavePointNotHere { .. })
    ));
    assert_eq!(ask(&spelled("unmark", &digest)), answer(3, vec![]));
    assert_eq!(ask(&spelled("unmark", &digest)), answer(3, vec![]));
    std::fs::write(&file, b"{\"keep\":3").unwrap();
    assert!(matches!(
        ask("{\"keep\":4}\n"),
        Err(LifecycleRefusal::ConfigInvalid { .. })
    ));
    assert_eq!(std::fs::read(&file).unwrap(), b"{\"keep\":3");
    let _ = std::fs::remove_dir_all(&base);

    let (config, digest, base) = agent("keep-count");
    let full = Kept {
        keep: 10,
        marks: (0..MARKS_HELD)
            .map(|at| mark(&format!("{at:064x}"), "person"))
            .collect(),
    };
    write(config.territory_fd().unwrap(), config.file_owner(), &full).unwrap();
    assert_eq!(
        keep(&config, mine(), spelled("mark", &digest).as_bytes()),
        refused(KeepInput::Count)
    );
    assert_eq!(
        read(config.territory_fd().unwrap(), config.access_gid),
        Ok(full)
    );
    let _ = std::fs::remove_dir_all(&base);
}
