//! conforms: web-the-transfer-lays-the-picks-into-models-dir-on-the-steps-of-setup-pull
//!
//! **The transfer, admin-con's side** (Spec 8.3): when the server's
//! `transfer` frame arrives on the live admin connection, admin-con lays the
//! plan's files into the models place its config names, on the steps of
//! `setup pull` (`link::setup_pull`), each file asked on a connection of its
//! own by the frame's ticket, and answers `transfer_done` with one entry per
//! path.
//!
//! - **What admin-con offers** ([`offer`]): the place stands, a directory,
//!   reached without a link at any component, admin-con's own user's; else
//!   one word why.
//! - **One transfer at a time** ([`TransferSlot`]), ended with the
//!   connection that carried it; an orderly stop keeps its partials, which
//!   the next transfer resumes.
//! - **Progress** each [`TRANSFER_PROGRESS_SECS`] where any byte moved.
//! - **The modes**: folders made 0755, a partial made 0600 and set 0644
//!   before its rename, a found blob of another mode set 0644, whatever the
//!   umask. A folder below the place that stands already on the way to a
//!   blob or a path gets read and search for all, before any blob is looked
//!   at.
//! - **The memory** (`link::verified`) in the place itself.
//! - Names outside the plan are left alone: the box never removes a file it
//!   did not write.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;

use crate::hugging_face::cache::{Cache, Hasher};
use crate::link::client::{FrameSender, Link, LinkConfig};
use crate::link::dir_at::{Dir, Make};
use crate::link::frames::{
    Described, FromClient, Refusal, TRANSFER_PROGRESS_SECS, TransferFile, no_transfer,
    transfer_result,
};
use crate::link::setup_pull::{
    Fetched, Found, Pace, Place, Progress, Source, Unplanned, blobs_rel, fetch, found,
    held_blocking, link_at, lock_place, make_in, need, open_to_readers, partial_again, place_free,
    plan, present_again,
};
use crate::link::verified::Verified;

/// **Whether admin-con offers the transfer** (Spec 8.3), read at each
/// hello: the cache at `models_dir`, setting the transfer's modes, or the
/// [`no_transfer`] word saying why not. A path that is not absolute counts
/// as none named, since a box fact is never resolved against admin-con's
/// working directory.
pub fn offer(models_dir: Option<&Path>) -> Result<Cache, &'static str> {
    let Some(dir) = models_dir else {
        return Err(no_transfer::NOT_CONFIGURED);
    };
    if !dir.is_absolute() {
        tracing::warn!(
            "models_dir {} is not an absolute path; no transfer is offered",
            dir.display()
        );
        return Err(no_transfer::NOT_CONFIGURED);
    }
    // **A place with no `..` component** (#276's review): one named
    // through `..` counts as none named, as a relative path does.
    if crate::link::dir_at::through_parent(dir) {
        tracing::warn!(
            "models_dir {} names a place through `..`, which is not taken; no transfer is offered",
            dir.display()
        );
        return Err(no_transfer::NOT_CONFIGURED);
    }
    // **Each component reached without following a link, the last one
    // classified from that walk** (#276's review), so a link with a
    // trailing slash reads as a link, and a parent that is a link as one.
    let st = match crate::link::dir_at::stat_place(dir) {
        Ok(Some(st)) => st,
        Ok(None) => return Err(no_transfer::MISSING),
        Err(e)
            if e.downcast_ref::<crate::link::dir_at::NotADirectory>()
                .is_some() =>
        {
            return Err(no_transfer::A_LINK);
        }
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
        {
            return Err(no_transfer::MISSING);
        }
        Err(e) => {
            tracing::warn!(
                "models_dir {}: {e:#}; no transfer is offered",
                dir.display()
            );
            return Err(no_transfer::MISSING);
        }
    };
    match st.st_mode & libc::S_IFMT {
        libc::S_IFDIR => {}
        libc::S_IFLNK => return Err(no_transfer::A_LINK),
        _ => return Err(no_transfer::NOT_A_DIRECTORY),
    }
    // SAFETY: `geteuid` reads the process's effective user and cannot fail.
    if st.st_uid != unsafe { libc::geteuid() } {
        return Err(no_transfer::NOT_OWN);
    }
    Cache::at(dir)
        .map(Cache::with_modes)
        .map_err(|_| no_transfer::MISSING)
}

/// **admin-con's one transfer** (Spec 8.3): the config the hello last used,
/// so a file's connection carries the credential in hand, and the running
/// transfer's task, aborted with the connection that carried it.
pub struct TransferSlot {
    models_dir: Option<PathBuf>,
    link: Mutex<Option<LinkConfig>>,
    running: Mutex<Option<(String, tokio::task::JoinHandle<()>)>>,
    pace: Pace,
}

impl TransferSlot {
    /// The slot for the place `models_dir` names, its files asked at
    /// `pace`.
    pub fn paced(models_dir: Option<PathBuf>, pace: Pace) -> Self {
        TransferSlot {
            models_dir,
            link: Mutex::new(None),
            running: Mutex::new(None),
            pace,
        }
    }

    /// **The hello's capability or its word**, and the config it dials
    /// with, kept for the next transfer.
    pub fn at_hello(&self, link: &LinkConfig) -> Result<(), &'static str> {
        *self.link.lock().unwrap() = Some(link.clone());
        offer(self.models_dir.as_deref()).map(|_| ())
    }

    /// **A transfer asked**: refused at once, its end sent, where one
    /// already runs, where the place no longer offers one, or where no
    /// config is in hand; else run in a task of its own, its frames sent on
    /// `tx`, the connection's write path.
    pub async fn start(
        &self,
        tx: FrameSender,
        transfer: String,
        ticket: String,
        described: Described,
    ) {
        let refused = |why: String| FromClient::TransferDone {
            transfer: transfer.clone(),
            outcome: "failed".to_owned(),
            reason: Some(why),
            files: Vec::new(),
        };
        let busy = self
            .running
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|(_, task)| !task.is_finished());
        if busy {
            let _ = tx
                .send(refused(
                    "a transfer already runs on this admin-con".to_owned(),
                ))
                .await;
            return;
        }
        let cache = match offer(self.models_dir.as_deref()) {
            Ok(cache) => cache,
            Err(word) => {
                let _ = tx
                    .send(refused(format!("models_dir offers no transfer: {word}")))
                    .await;
                return;
            }
        };
        let config = self.link.lock().unwrap().clone();
        let link = match config.map(Link::new) {
            Some(Ok(link)) => link,
            Some(Err(e)) => {
                let _ = tx.send(refused(format!("the link: {e:#}"))).await;
                return;
            }
            None => {
                let _ = tx.send(refused("no hello was said".to_owned())).await;
                return;
            }
        };
        let pace = self.pace;
        let id = transfer.clone();
        let task = tokio::spawn(async move {
            let progress = Arc::new(Progress::default());
            // **The ticker goes with the transfer's task** (the fix round
            // of 2026-11-30): it holds a sender of the connection's write
            // path, which the connection's close waits on, so it is aborted
            // when the task's future is dropped, an abort at the link's end
            // included, and it ends of itself once that path is closed.
            let ticker = {
                let progress = progress.clone();
                let tx = tx.clone();
                let transfer = transfer.clone();
                AbortOnDrop(tokio::spawn(async move {
                    let mut every =
                        tokio::time::interval(Duration::from_secs(TRANSFER_PROGRESS_SECS));
                    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                    loop {
                        every.tick().await;
                        if tx.is_closed() || !tick(&progress, &tx, &transfer) {
                            return;
                        }
                    }
                }))
            };
            let agent = link.config().agent.clone();
            let done = lay(
                &link, &agent, &cache, &transfer, &ticket, &described, pace, &progress,
            )
            .await;
            drop(ticker);
            if let Some(files) = progress.take_changed() {
                let _ = tx.try_send(FromClient::TransferProgress {
                    transfer: transfer.clone(),
                    files,
                });
            }
            let _ = tx.send(done).await;
        });
        *self.running.lock().unwrap() = Some((id, task));
    }

    /// **The connection that carried the transfer ended**: the transfer
    /// ends with it, its partials kept for the next.
    pub fn end(&self) {
        if let Some((transfer, task)) = self.running.lock().unwrap().take()
            && !task.is_finished()
        {
            task.abort();
            tracing::info!("{transfer} ends with its connection; its partials are kept");
        }
    }
}

/// **One tick of the transfer's ticker**: the progress, where any changed,
/// sent without waiting on the connection's write path. **A snapshot the
/// full path refused is marked changed again** (#276's review), so a later
/// tick sends the progress though no byte moved since. False where the
/// path is closed, which ends the ticker.
pub(crate) fn tick(progress: &Progress, tx: &FrameSender, transfer: &str) -> bool {
    let Some(files) = progress.take_changed() else {
        return true;
    };
    match tx.try_send(FromClient::TransferProgress {
        transfer: transfer.to_owned(),
        files,
    }) {
        Ok(()) => true,
        Err(mpsc::error::TrySendError::Full(_)) => {
            progress.changed_again();
            true
        }
        Err(mpsc::error::TrySendError::Closed(_)) => false,
    }
}

/// **A task aborted when this is dropped**, so a task spawned apart ends
/// with the future that holds it.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// A blob looked at again on step 4, apart: its state and whether it
/// changed since step 2.
type Look = Box<dyn FnOnce(&Cache, &Dir) -> Result<(Found, bool), String> + Send>;

/// One path's result.
fn entry(
    wanted: &crate::link::setup_pull::Wanted,
    blob: &str,
    result: Result<&str, String>,
) -> TransferFile {
    let (result, reason) = match result {
        Ok(result) => (result.to_owned(), None),
        Err(why) => (transfer_result::FAILED.to_owned(), Some(why)),
    };
    TransferFile {
        path: wanted.path.clone(),
        blob: blob.to_owned(),
        bytes: wanted.bytes,
        sha256: Some(wanted.sha256.clone()),
        result,
        reason,
    }
}

/// **The transfer laid** (Spec 8.3): `setup pull`'s six steps into the
/// models place, each file asked by `ticket`. Answers `transfer_done`, one
/// entry per path of the plan, `done` only where every path is `found` or
/// `pulled`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn lay(
    link: &Link,
    agent: &str,
    cache: &Cache,
    transfer: &str,
    ticket: &str,
    described: &Described,
    pace: Pace,
    progress: &Progress,
) -> FromClient {
    let ended = |reason: Option<String>, files: Vec<TransferFile>| {
        let every_right =
            !files.is_empty() && files.iter().all(|f| f.result != transfer_result::FAILED);
        FromClient::TransferDone {
            transfer: transfer.to_owned(),
            outcome: if every_right { "done" } else { "failed" }.to_owned(),
            reason: if every_right { None } else { reason },
            files,
        }
    };
    // 1. The plan, every path and blob checked before any byte.
    let blobs = match plan(described) {
        Ok(blobs) => blobs,
        Err(Unplanned::NotVerified(why) | Unplanned::Fault(why)) => {
            return ended(Some(why), Vec::new());
        }
        Err(Unplanned::NotPicked) => {
            return ended(Some("no model is picked".to_owned()), Vec::new());
        }
    };
    // **One writer in the place at a time**, as `setup pull` takes it
    // (#258's review), so a pull run by hand and a transfer never write one
    // partial together.
    let place: Place = match lock_place(cache.root()) {
        Ok(place) => Arc::new(place),
        Err(why) => return ended(Some(why), Vec::new()),
    };
    // **Every name is reached from the locked place's descriptor**
    // (#258's second review), as `setup pull` reaches it: no folder on
    // the way is followed through a link, nor resolved by its path again.
    let root = match Dir::of(&place) {
        Ok(root) => root,
        Err(e) => return ended(Some(format!("the models place: {e}")), Vec::new()),
    };
    // The folders that stand already are opened to the agent's account
    // before anything is read or written under them.
    if cache.modes()
        && let Err(why) = open_to_readers(cache, &root, &blobs)
    {
        return ended(Some(why), Vec::new());
    }
    let memory = Verified::read(cache.root());

    // 2. What stands, **off the runtime, the place's lock held** (#276's
    // review): a blob the memory does not know, or a partial, is hashed to
    // its end, which for a cold part of many GiB holds a thread for long.
    let scan = match root.try_clone() {
        Ok(at) => {
            let (cache, blobs) = (cache.clone(), blobs.clone());
            held_blocking(&place, move || {
                #[cfg(any(test, feature = "stand-ins"))]
                crate::link::setup_pull::before_scan(cache.root());
                let mut memory = memory;
                let states: Vec<Result<Found, String>> = blobs
                    .iter()
                    .map(|blob| {
                        let free = blob.paths.iter().try_for_each(|wanted| {
                            place_free(&cache, &at, &blob.repository, wanted)
                        });
                        free.and_then(|()| {
                            // No link on the way to the blob before a partial
                            // is read or removed (#258's reviews): walked,
                            // never made.
                            let dir =
                                blobs_rel(&cache, blob).and_then(|rel| at.walk(&rel, Make::No))?;
                            found(&cache, dir.as_ref(), blob, Some(&mut memory))
                        })
                        .map_err(|e| format!("{e:#}"))
                    })
                    .collect();
                (states, memory)
            })
            .await
        }
        Err(e) => Err(format!("the models place: {e}")),
    };
    let (states, mut memory) = match scan {
        Ok(scanned) => scanned,
        Err(why) => return ended(Some(why), Vec::new()),
    };
    for (blob, state) in blobs.iter().zip(&states) {
        let done = match state {
            Ok(Found::Present(_)) => blob.bytes,
            Ok(Found::Partial(held, ..)) => *held,
            _ => 0,
        };
        progress.set(&blob.name, blob.bytes, done);
    }

    // 3. The room, before any byte.
    let left: u64 = blobs
        .iter()
        .zip(&states)
        .map(|(blob, state)| state.as_ref().map_or(0, |state| need(blob, state)))
        .sum();
    // Every blob to fetch has its folder made, an empty one's too, though
    // it adds nothing to the room; the room is read on the place's own
    // descriptor where bytes are left.
    let made = blobs
        .iter()
        .zip(&states)
        .filter(|(_, state)| matches!(state, Ok(Found::Partial(..) | Found::Missing)))
        .try_for_each(|(blob, _)| {
            blobs_rel(cache, blob)
                .and_then(|rel| root.walk(&rel, make_in(cache)))
                .map(|_| ())
        });
    let short: Option<String> = match made {
        Err(e) => Some(format!("{e:#}")),
        Ok(()) if left == 0 => None,
        Ok(()) => match root.free_space() {
            Ok(free) if free >= left => None,
            Ok(free) => Some(format!(
                "the models place has {free} bytes free and the transfer has {left} left to write; nothing was written"
            )),
            Err(e) => Some(format!("the models place's free space: {e}")),
        },
    };

    // 4 to 6. Each blob, then its paths.
    let mut files = Vec::new();
    let mut stopped: Option<String> = None;
    let mut first_failure: Option<String> = None;
    // What each blob still needed at step 3, for the room of a blob found
    // present and gone by its turn (#258's third review).
    let needs: Vec<u64> = blobs
        .iter()
        .zip(&states)
        .map(|(blob, state)| state.as_ref().map_or(0, |state| need(blob, state)))
        .collect();
    for (i, (blob, state)) in blobs.iter().zip(states).enumerate() {
        // **A found blob or partial is looked at again before it is
        // linked or resumed** (#258's third and fourth reviews), as `setup
        // pull`'s step 4 looks: earlier blobs may have taken hours since
        // step 2. One changed since is checked against the room with every
        // later blob's need; its folder is made at the fetch below.
        // Looked at off the runtime, the place's lock held, as step 2.
        let again = |look: Look| {
            let (cache, place) = (cache.clone(), place.clone());
            let at = root.try_clone();
            async move {
                let at = at.map_err(|e| format!("the models place: {e}"))?;
                held_blocking(&place, move || {
                    #[cfg(any(test, feature = "stand-ins"))]
                    crate::link::setup_pull::before_recheck(cache.root());
                    look(&cache, &at)
                })
                .await?
            }
        };
        let looked = match state {
            Err(why) => Err(why),
            Ok(Found::Missing) => Ok((Found::Missing, false)),
            Ok(Found::Present(seen)) => {
                let blob = blob.clone();
                again(Box::new(move |cache, at| {
                    present_again(cache, at, &blob, seen)
                        .map(|state| {
                            let same = matches!(state, Found::Present(now) if now == seen);
                            (state, !same)
                        })
                        .map_err(|e| format!("{e:#}"))
                }))
                .await
            }
            Ok(Found::Partial(held, hasher, seen)) => {
                let blob = blob.clone();
                again(Box::new(move |cache, at| {
                    partial_again(cache, at, &blob, held, hasher, seen)
                        .map(|state| {
                            let same = matches!(&state, Found::Partial(h, _, now) if *h == held && *now == seen);
                            (state, !same)
                        })
                        .map_err(|e| format!("{e:#}"))
                }))
                .await
            }
        };
        let state = looked.and_then(|(state, changed)| {
            let need = need(blob, &state);
            if changed && need > 0 {
                let left = needs[i + 1..]
                    .iter()
                    .try_fold(need, |sum, later| sum.checked_add(*later))
                    .ok_or_else(|| "the bytes left pass a u64".to_owned())?;
                let free = root
                    .free_space()
                    .map_err(|e| format!("the models place's free space: {e}"))?;
                if free < left {
                    return Err(format!(
                        "it is gone or changed since step 2, and the models place has {free} bytes free with {left} left to write; it was not fetched again"
                    ));
                }
            }
            Ok(state)
        });
        let outcome: Result<&str, String> = match (state, &short, &stopped) {
            (Err(why), _, _) => Err(why),
            (Ok(Found::Present(_)), _, _) => Ok(transfer_result::FOUND),
            (Ok(_), Some(why), _) => Err(why.clone()),
            (Ok(_), None, Some(why)) => Err(format!("not attempted: {why}")),
            (Ok(state), None, None) => {
                let from = match state {
                    Found::Partial(held, hasher, _) => (held, *hasher),
                    _ => (0, Hasher::new(blob.bytes, false)),
                };
                let source = Source::Ticket(ticket.to_owned());
                // The folder made where it went since step 3 (#258's fourth
                // review), its room checked at step 3 or above.
                let dir =
                    match blobs_rel(cache, blob).and_then(|rel| root.walk(&rel, make_in(cache))) {
                        Ok(Some(dir)) => Ok(dir),
                        Ok(None) => Err("the blobs folder could not be made".to_owned()),
                        Err(e) => Err(format!("{e:#}")),
                    };
                let fetched = match &dir {
                    Ok(dir) => {
                        fetch(
                            link,
                            agent,
                            cache,
                            &place,
                            dir,
                            blob,
                            from,
                            pace,
                            &source,
                            Some(progress),
                        )
                        .await
                    }
                    Err(why) => Fetched::Fault(why.clone(), 0),
                };
                match fetched {
                    Fetched::Placed(_) => {
                        if let Ok(dir) = &dir
                            && let Ok(at) = cache.blob(&blob.repository, &blob.name)
                            && let Ok(file) =
                                dir.open(&blob.name, libc::O_RDONLY | libc::O_NONBLOCK, 0)
                            && let Ok(meta) = file.metadata()
                        {
                            memory.remember(&at, &meta, &blob.sha256);
                        }
                        Ok(transfer_result::PULLED)
                    }
                    Fetched::Mismatch(_, None) => Err(
                        "its bytes do not hash to the plan's SHA-256; the partial is removed"
                            .to_owned(),
                    ),
                    Fetched::Mismatch(_, Some(e)) => Err(format!(
                        "its bytes do not hash to the plan's SHA-256; its partial remains: {e}"
                    )),
                    Fetched::Refused(reason, _) => {
                        let why = format!("the console refused it {reason}");
                        if matches!(reason, Refusal::NoTicket | Refusal::NotLive) {
                            stopped = Some(why.clone());
                        }
                        Err(why)
                    }
                    Fetched::Unreachable(why, _) => {
                        stopped = Some(format!("the console is unreachable ({why})"));
                        Err(format!("the console is unreachable ({why})"))
                    }
                    Fetched::Fault(why, _) => Err(why),
                }
            }
        };
        for wanted in &blob.paths {
            let result = match &outcome {
                Ok(result) => place_free(cache, &root, &blob.repository, wanted)
                    .and_then(|()| link_at(cache, &root, blob, wanted))
                    .map(|()| *result)
                    .map_err(|e| format!("linking it: {e:#}")),
                Err(why) => Err(why.clone()),
            };
            if let Err(why) = &result {
                first_failure.get_or_insert_with(|| format!("{}: {why}", wanted.path));
            }
            files.push(entry(wanted, &blob.name, result));
        }
    }
    if let Err(e) = memory.write() {
        tracing::warn!(
            "{}: {e}; the next transfer hashes again",
            crate::link::verified::NAME
        );
    }
    ended(first_failure, files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::fake_server::FakeServer;
    use crate::link::frames::{DescribedFile, DescribedModel, Plane};
    use crate::link::setup_pull::MODES_FAIL;
    use std::os::unix::fs::PermissionsExt;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
    /// The SHA-256 of `abc`.
    const SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// One model of one file, `abc`, in a snapshot's folder `sub`.
    fn one_file() -> Described {
        let file = DescribedFile {
            path: format!("models--org--m/snapshots/{COMMIT}/sub/m.gguf"),
            blob: SHA.to_owned(),
            bytes: 3,
            sha256: Some(SHA.to_owned()),
        };
        let model = DescribedModel {
            repository: "org/m".to_owned(),
            commit: COMMIT.to_owned(),
            artifact: file.path.clone(),
            files: vec![file],
            pull: "verified".to_owned(),
        };
        Described {
            agent: "karl".to_owned(),
            agent_id: "ag-0000000000000000".to_owned(),
            replacement: false,
            models: Some([("decoder".to_owned(), model)].into_iter().collect()),
            bytes: 0,
            laying: None,
            ssh_keys: Vec::new(),
        }
    }

    fn set(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o7777
    }

    /// `one_file` laid into `cache`. A blob that stands asks the console for
    /// nothing.
    async fn laid(cache: &Cache) -> (String, Option<String>, Vec<TransferFile>) {
        let server = FakeServer::start().await;
        let link = Link::new(server.link(Plane::Admin)).unwrap();
        let done = lay(
            &link,
            "karl",
            cache,
            "tr-1",
            "ticket",
            &one_file(),
            Pace::default(),
            &Progress::default(),
        )
        .await;
        match done {
            FromClient::TransferDone {
                outcome,
                reason,
                files,
                ..
            } => (outcome, reason, files),
            other => panic!("not a transfer's end: {other:?}"),
        }
    }

    /// **Folders that stand already are opened to readers** (Spec 8.3):
    /// each one below the place on the way to the blob and to its path gets
    /// read and search for all, loses no bit, and the place keeps its mode.
    ///
    /// Perturbation: leave the standing folders as they are, and they keep
    /// their modes.
    #[tokio::test]
    async fn folders_that_stand_already_are_opened_to_readers() {
        let dir = crate::test_dir::tempdir().unwrap();
        let cache = Cache::under(dir.path()).with_modes();
        let repo = cache.root().join("models--org--m");
        let blobs = repo.join("blobs");
        let snapshots = repo.join("snapshots");
        let commit = snapshots.join(COMMIT);
        let sub = commit.join("sub");
        std::fs::create_dir_all(&blobs).unwrap();
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(blobs.join(SHA), b"abc").unwrap();
        let folders = [
            (&repo, 0o700, 0o755),
            (&blobs, 0o710, 0o755),
            (&snapshots, 0o1770, 0o1775),
            (&commit, 0o700, 0o755),
            (&sub, 0o700, 0o755),
        ];
        for (folder, before, _) in folders {
            set(folder, before);
        }
        set(cache.root(), 0o700);
        let (outcome, reason, _) = laid(&cache).await;
        assert_eq!(outcome, "done", "{reason:?}");
        for (folder, _, after) in folders {
            assert_eq!(mode(folder), after, "{}", folder.display());
        }
        assert_eq!(mode(cache.root()), 0o700);
    }

    /// **A folder that cannot be opened to readers ends the transfer**, by a
    /// reason naming it below the place, before any path is linked.
    ///
    /// Perturbation: pass over a mode that cannot be set, and the transfer
    /// is done.
    #[tokio::test]
    async fn a_folder_that_cannot_be_opened_to_readers_ends_the_transfer() {
        let dir = crate::test_dir::tempdir().unwrap();
        let cache = Cache::under(dir.path()).with_modes();
        let blobs = cache.root().join("models--org--m/blobs");
        std::fs::create_dir_all(&blobs).unwrap();
        std::fs::write(blobs.join(SHA), b"abc").unwrap();
        set(&blobs, 0o700);
        MODES_FAIL.lock().unwrap().push(blobs.clone());
        let (outcome, reason, files) = laid(&cache).await;
        assert_eq!(outcome, "failed");
        let reason = reason.expect("a reason");
        assert!(
            reason.starts_with("the folder models--org--m/blobs in the models place cannot"),
            "{reason}"
        );
        assert!(files.is_empty());
        assert!(!cache.root().join("models--org--m/snapshots").exists());
    }

    /// **No link is followed to open a folder to readers**: a repository's
    /// folder that is a link leaves what it points at as it was.
    ///
    /// Perturbation: set each folder's mode by its path, and the folders
    /// past the link are changed.
    #[tokio::test]
    async fn a_linked_folder_is_not_followed_to_open_it_to_readers() {
        let dir = crate::test_dir::tempdir().unwrap();
        let cache = Cache::under(dir.path()).with_modes();
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(outside.join("blobs")).unwrap();
        set(&outside.join("blobs"), 0o700);
        set(&outside, 0o700);
        std::os::unix::fs::symlink(&outside, cache.root().join("models--org--m")).unwrap();
        let (outcome, reason, _) = laid(&cache).await;
        assert_eq!(outcome, "failed", "{reason:?}");
        assert_eq!(mode(&outside), 0o700);
        assert_eq!(mode(&outside.join("blobs")), 0o700);
    }

    /// **A snapshot the full write path refused is sent at a later tick**
    /// (#276's review): with the path full, a tick takes the progress and
    /// cannot send it; once the path drains, the next tick sends it, though
    /// no byte moved between; with the path closed a tick ends the ticker.
    ///
    /// Perturbation: mark nothing changed again on a full path, and the
    /// later tick sends nothing.
    #[test]
    fn a_snapshot_the_full_path_refused_is_sent_at_a_later_tick() {
        let progress = Progress::default();
        let (tx, mut rx) = FrameSender::detached(1);
        tx.try_send(FromClient::TransferProgress {
            transfer: "filler".to_owned(),
            files: Vec::new(),
        })
        .unwrap();
        progress.set("b", 10, 3);
        assert!(tick(&progress, &tx, "tr-1"), "a full path ends nothing");
        assert!(matches!(
            rx.try_recv().map(|queued| queued.frame),
            Ok(FromClient::TransferProgress { transfer, .. }) if transfer == "filler"
        ));
        assert!(tick(&progress, &tx, "tr-1"));
        match rx.try_recv().map(|queued| queued.frame) {
            Ok(FromClient::TransferProgress { transfer, files }) => {
                assert_eq!(transfer, "tr-1");
                assert_eq!(
                    files,
                    vec![crate::link::frames::TransferProgress {
                        blob: "b".to_owned(),
                        bytes: 10,
                        done: 3,
                    }]
                );
            }
            other => panic!("the refused snapshot was not sent again: {other:?}"),
        }
        assert!(
            tick(&progress, &tx, "tr-1"),
            "nothing changed, nothing sent"
        );
        assert!(rx.try_recv().is_err());
        drop(rx);
        progress.set("b", 10, 4);
        assert!(
            !tick(&progress, &tx, "tr-1"),
            "a closed path ends the ticker"
        );
    }
}
