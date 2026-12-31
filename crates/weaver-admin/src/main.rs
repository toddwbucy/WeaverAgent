//! conforms: admin-no-library-surface
//! conforms: admin-one-floor-link-types-config
//! conforms: admin-no-direct-traits-line
//! conforms: admin-no-runtime-no-bus-no-logging
//! conforms: admin-descriptors-owned-types
//! conforms: admin-runs-as-root-or-performs-nothing
//! conforms: admin-answer-and-exit-status-agree
//! conforms: admin-residency-is-not-lifecycle-state
//! conforms: admin-preload-name-follows-the-kind
//! conforms: admin-cloexec-atomic-at-creation
//! conforms: admin-publishes-only-on-ready
//! conforms: admin-validate-starts-no-process
//! conforms: admin-inventory-one-function
//! conforms: admin-unload-answers-after-confirmed-stop
//! conforms: admin-failed-dial-consults-unit-state
//!
//! `weaver-admin`: the lifecycle tool the admin role runs with root. One
//! binary and no library surface, per `weaver-admin-Spec` section 1 - nothing
//! links admin, and a library target would be an API for a consumer the
//! topology forbids.
//!
//! **One invocation, one verb, then exit.** The operator socket, its
//! accept-time predicate, and the fleet map retired with the service account
//! on 2026-08-05, and what replaces them is the process boundary the operating
//! system already draws around an executed program, per section 2.

/// **A diagnostic line on standard error that can never end the verb**, per
/// `weaver-admin-Spec` section 2: the invocation ignores `SIGPIPE`, so a write
/// to a closed or broken standard error fails with `EPIPE` instead of killing
/// the process, and `eprintln!` would panic on that failure part way through a
/// verb. This writes and discards the error, the line being diagnostics no
/// caller parses.
macro_rules! diag {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod acts;
mod agent_cgroup;
mod card_cache;
mod channel;
mod conclusion;
mod containment;
mod conversations;
mod fork;
mod gate_con;
mod held_turn;
mod inventory;
mod log;
mod loop_folder;
mod model_check;
mod name_rule;
mod prompt_seed;
mod prompts;
mod random;
mod ready;
mod replay;
mod restore_input;
mod save_points;
mod scope;
mod shell_con;
// Dormant root lifecycle composition; selected only with the qualified worker.
mod schema_lay;
#[allow(dead_code)]
mod serving_capture_window;
#[allow(dead_code)]
mod serving_leave;
#[allow(dead_code)]
mod serving_observe;
#[allow(dead_code)]
mod serving_plan;
mod stop_exchange;
mod tables_install;
// Complete replacement component, inactive until FOUNDATION-TRANSITION cutover.
#[allow(dead_code)]
mod seed;
mod shell;
mod sink;
mod stack;
mod start;
mod surface;
mod verb_table;
mod verbs;

/// A path under the temp directory for this crate's tests, removed when the
/// test ends, pass or fail: the guard drops on the unwind a failed assertion
/// takes as on a clean return, so no run leaves a directory behind (#690
/// item C2.9).
#[cfg(test)]
mod scratch;
#[cfg(test)]
mod test_isolation;

use std::path::PathBuf;

use weaver_types::{AgentName, FieldName, LifecycleAnswer, LifecycleDirective, LifecycleRefusal};

/// One agent's operator-installed configuration, read from that agent's own
/// root, per Spec section 9: the coordination root, the agent's binaries, the
/// optional values, the agent's territory and the operator's uid. **These
/// are deployment facts the operator installs** -
/// crossing no seam, and **none of them discovered at runtime by searching**.
/// Admin is one agent's organ, on the operator's ruling of 2026-10-01, so it
/// reads this agent's root and nothing shared.
struct ServiceConfig {
    /// The agent this configuration is, named by the root it was read from.
    agent: String,
    coordination_root: PathBuf,
    worker: PathBuf,
    spu: PathBuf,
    gate: PathBuf,
    headroom_bytes: Option<String>,
    /// The engine libraries' directory, judged as the root is, per section 6.
    library_path: Option<PathBuf>,
    /// **The shell's static busybox**, per section 9 (#29): required where
    /// the declaration elects `sh`, judged at the inventory (section 4).
    shell_binary: Option<PathBuf>,
    /// **shell-con and its pinned interpreter**, per section 9: required
    /// where the declaration elects `run_python` or `write_file`, judged at
    /// the inventory (section 4).
    shell_con_binary: Option<PathBuf>,
    python_interpreter: Option<PathBuf>,
    /// The bound on the enter's answer, per section 2: 900 seconds, or the
    /// root's `load-bound-seconds`.
    load_bound: std::time::Duration,
    /// **The root's `models-root` as read, judged by `check-model` alone**
    /// (section 9, on the planning seat's ruling of 2026-12-12): absent,
    /// its trimmed text, or why it did not read. [`models_root`] judges it
    /// where `check-model` reads beneath it (section 4), so a file out of
    /// shape refuses that verb and never an unload.
    models_root: Result<Option<String>, String>,
    /// **The disks the root's `required-at-load` lists**, `None` where no
    /// such file stands, which only an agent made before the key has.
    required: Option<ready::Disks>,
    /// The driver's folder, `/proc/driver/nvidia` unless the root's
    /// `driver-folder` names another.
    driver_folder: PathBuf,
    /// The devices on the machine's bus, always [`ready::BUS`] outside a test.
    bus: PathBuf,
    /// **The agent's territory**, root-owned, canonical as judged, per
    /// section 9 on the operator's ruling of 2026-10-07 on #1: it holds
    /// `agent.toml`, the prompt draft, `admin.log`, `worker.log`,
    /// `save-points/`, the trace and the member's room, the whole agent in
    /// one directory under one ownership.
    territory: PathBuf,
    /// **The territory as opened at its judgment**, held for the verb's life,
    /// per section 9: the declaration is read through it and never through
    /// the path again (Codex on #94, round 7). `None` only in a test's unread
    /// configuration, where every use refuses `BoundaryUnverified`.
    territory_fd: Option<std::os::fd::OwnedFd>,
    /// **`save-points/` in the territory as opened at the judgment**, through
    /// the territory's descriptor: section 6's publication, the manifest and
    /// the `restore` verb's judgment go through it, so nothing this root
    /// process writes is reached through a path after the judgment.
    save_points: Option<std::os::fd::OwnedFd>,
    /// **Set only for `force-unload` whose territory did not judge** (the
    /// operator's ruling of 2026-10-08 on #99, K5): the force still ends the
    /// run, but nothing is written into or read from the unjudged territory,
    /// no `admin.log` line and no publication, and the marker closes forced
    /// where the force ends a run (3.0, the conclusion's row 2).
    territory_unjudged: bool,
    /// The operator's uid, the box's own fact about whose data defines the
    /// agent, per section 9, carried on the enter.
    operator: u32,
    /// The access group's gid, the group of the files beneath the territory
    /// (the territory's own is the state group), which the declaration, the
    /// logs and the published save points take so the operator and the connector read
    /// them and nothing else does, per sections 6 and 8.
    access_gid: u32,
    /// The agent's config root as judged, where the clean-unload marker is
    /// written under this crate's own custody, per Spec section 4.
    root: PathBuf,
}

/// The enter's bound where the root names none, per Spec section 2.
const DEFAULT_LOAD_BOUND: std::time::Duration = std::time::Duration::from_secs(900);

impl ServiceConfig {
    /// The per-agent socket the harness binds inside the agent's runtime
    /// directory. Admin resolves the same name to dial it, which is the one
    /// value that reaches two crates and the reason the operator's file is
    /// where they agree.
    fn coordination_socket(&self) -> PathBuf {
        start::runtime_directory(&self.coordination_root, &self.agent).join("coordination.sock")
    }

    /// The agent's root-owned run directory of section 3.
    fn run_directory(&self) -> PathBuf {
        start::run_directory(&self.coordination_root, &self.agent)
    }

    /// The gate's socket in its door, section 6, which admin hands the worker.
    fn gate_socket(&self) -> PathBuf {
        start::gate_socket(&self.run_directory())
    }

    /// The operations log, per section 8.
    fn admin_log(&self) -> PathBuf {
        self.territory.join("admin.log")
    }

    /// The judged territory's descriptor, per section 9.
    fn territory_fd(&self) -> Result<std::os::fd::BorrowedFd<'_>, LifecycleRefusal> {
        use std::os::fd::AsFd;
        self.territory_fd
            .as_ref()
            .map(|fd| fd.as_fd())
            .ok_or_else(|| {
                diag!("weaver-admin: the territory was not opened at the judgment");
                LifecycleRefusal::BoundaryUnverified
            })
    }

    /// The judged territory's `save-points/` descriptor, per section 9.
    fn save_points_fd(&self) -> Result<std::os::fd::BorrowedFd<'_>, LifecycleRefusal> {
        use std::os::fd::AsFd;
        self.save_points
            .as_ref()
            .map(|fd| fd.as_fd())
            .ok_or_else(|| {
                diag!(
                    "weaver-admin: the territory's save-points directory was not opened at the judgment"
                );
                LifecycleRefusal::BoundaryUnverified
            })
    }

    /// The worker's own log, per section 6, never the operations log.
    fn worker_log(&self) -> PathBuf {
        self.territory.join("worker.log")
    }

    /// shell-con's standard error, per section 8, beside `worker.log`.
    fn shell_con_log(&self) -> PathBuf {
        self.territory.join("shell-con.log")
    }

    /// **The owner of what this crate writes in the territory**: this
    /// process's uid, root in production and the suite's own under test, and
    /// the access group, so the logs and the published save points are root's
    /// files in root's directory that the group reads, per sections 6 and 8.
    fn file_owner(&self) -> (u32, u32) {
        (nix::unistd::geteuid().as_raw(), self.access_gid)
    }
}

/// The one answer object on standard output, written and flushed with the
/// error discarded, so a closed or broken standard output leaves the exit
/// status, which still agrees with the object, as the answer's carrier.
fn say(object: &str) {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{object}");
    let _ = out.flush();
}

fn main() {
    // **The first instruction ignores every catchable terminating signal**,
    // per Spec section 2, so a caller cancelling, timing out or hanging up,
    // which sudo relays, cannot end a verb part way.
    start::ignore_terminating_signals();
    let outcome = run();
    finish_said(outcome)
}

/// **An answer and what follows it on standard output**: nothing, but for
/// `read-loop`'s `LoopLaid`, which exactly the bytes it read follow (Spec
/// section 4).
#[derive(Debug, PartialEq)]
struct Said {
    answer: LifecycleAnswer,
    after: Vec<u8>,
    /// Members the answer's object gains beside the floor's, each rendered:
    /// what `show` says of the agent's files.
    shown: Vec<(&'static str, String)>,
}

impl From<LifecycleAnswer> for Said {
    fn from(answer: LifecycleAnswer) -> Said {
        Said {
            answer,
            after: Vec::new(),
            shown: Vec::new(),
        }
    }
}

/// The answer's line, then the bytes that follow it. **The bytes are the
/// answer**, so where the write fails the program exits non-zero: a reader
/// never takes a cut answer for a whole one.
fn finish_said(outcome: Result<Said, LifecycleRefusal>) -> ! {
    match outcome {
        Ok(Said { answer, after, .. }) if !after.is_empty() => {
            match write_said(&mut std::io::stdout().lock(), &answer, &after) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    diag!("weaver-admin: the answer was not written ({e})");
                    std::process::exit(surface::EXIT_REFUSED);
                }
            }
        }
        Ok(Said { answer, shown, .. }) if !shown.is_empty() => {
            say(&render_shown(&answer, &shown));
            std::process::exit(0);
        }
        Ok(Said { answer, .. }) => finish_command(Ok(answer)),
        Err(refusal) => {
            say(&fork::with_cut(surface::render_refusal(&refusal)));
            std::process::exit(surface::EXIT_REFUSED);
        }
    }
}

/// The answer's line and the bytes after it, written and flushed, the first
/// error returned.
fn write_said(
    out: &mut impl std::io::Write,
    answer: &LifecycleAnswer,
    after: &[u8],
) -> std::io::Result<()> {
    writeln!(out, "{}", surface::render_answer(answer))?;
    out.write_all(after)?;
    out.flush()
}

/// The answer's object with `shown`'s members after its own.
fn render_shown(answer: &LifecycleAnswer, shown: &[(&'static str, String)]) -> String {
    with_members(surface::render_answer(answer), shown)
}

fn with_members(mut line: String, shown: &[(&'static str, String)]) -> String {
    let end = line.pop();
    debug_assert_eq!(end, Some('}'), "the floor renders one object");
    for (name, value) in shown {
        line.push_str(&format!(",\"{name}\":{value}"));
    }
    line.push('}');
    line
}

fn finish_command(outcome: Result<LifecycleAnswer, LifecycleRefusal>) -> ! {
    // **The answer is one JSON object on standard output and the exit status
    // agrees with it.** Zero exits an answer and a non-zero status exits a
    // refusal, so a shell reads the status and a tool reads the object and the
    // two never disagree.
    match outcome {
        Ok(answer) => {
            // The answer's write is discarded on failure, a caller that went
            // away leaving the verb's outcome in `admin.log`, per Spec section 2.
            say(&surface::render_answer(&answer));
            std::process::exit(0);
        }
        Err(refusal) => {
            say(&surface::render_refusal(&refusal));
            std::process::exit(surface::EXIT_REFUSED);
        }
    }
}

/// Who asked for this invocation's change, per `weaver-types-Spec` section
/// 3.1 and `weaver-admin-Spec` section 2: the uid sudo reports and nothing
/// else. `run` has already refused a malformed `SUDO_UID` before any verb, so
/// the read here cannot fail on the same environment.
fn invocation_cause() -> weaver_types::Cause {
    cause_from(std::env::var_os("SUDO_UID").as_deref())
        .expect("run refuses a malformed SUDO_UID before any verb")
}

/// **`SUDO_UID` parsed strictly as a decimal uid**, per `weaver-admin-Spec`
/// section 2: ASCII digits only, no sign, no space and no leading zero, within
/// `u32`. Absent, it is a root shell and the cause is uid 0. Malformed, it
/// refuses `Malformed` and never falls back, because a fallback would record
/// a cause nobody gave.
fn cause_from(sudo_uid: Option<&std::ffi::OsStr>) -> Result<weaver_types::Cause, LifecycleRefusal> {
    let Some(value) = sudo_uid else {
        return Ok(weaver_types::Cause { uid: 0 });
    };
    let bytes = value.as_encoded_bytes();
    let canonical = !bytes.is_empty()
        && bytes.iter().all(u8::is_ascii_digit)
        && (bytes == b"0" || bytes[0] != b'0');
    if !canonical {
        return Err(LifecycleRefusal::Malformed);
    }
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|digits| digits.parse::<u32>().ok())
        .map(|uid| weaver_types::Cause { uid })
        .ok_or(LifecycleRefusal::Malformed)
}

fn run() -> Result<Said, LifecycleRefusal> {
    run_arguments(std::env::args().skip(1).collect(), false)
}

/// Replacement command entry, held with the paired serving dispatcher. The
/// active binary calls run above; this is not an alternate runtime switch.
#[allow(dead_code)]
fn run_foundation_arguments(arguments: Vec<String>) -> Result<LifecycleAnswer, LifecycleRefusal> {
    run_arguments(arguments, true).map(|said| said.answer)
}

fn run_arguments(arguments: Vec<String>, foundation: bool) -> Result<Said, LifecycleRefusal> {
    // **Authorization is the kernel's, and what this crate checks is the
    // name.** The invocation runs as root or performs nothing: no predicate,
    // no allow set, and no deny set, the operator being the party the kernel
    // already admitted. This refusal is enacted before any verb touches
    // anything.
    if !surface::running_as_root() {
        return Err(LifecycleRefusal::Unauthorized);
    }
    // **The act's start, before the agent's root is admitted** (Spec section
    // 8, the two clocks).
    let start = acts::ActStart::draw();
    // The cause is judged before any verb, so a malformed one refuses having
    // touched nothing.
    let cause = cause_from(std::env::var_os("SUDO_UID").as_deref())?;
    let request = if foundation {
        surface::parse_foundation_arguments(arguments).inspect_err(|_| {
            diag!("{}", surface::FOUNDATION_HELP);
        })?
    } else {
        surface::parse_arguments(arguments)?
    };
    if matches!(request, surface::Request::PlanUpdate(_)) && cause.uid != 0 {
        return Err(LifecycleRefusal::Unauthorized);
    }
    // **A refusal before the agent's root is admitted has no admin.log to
    // reach**, per Spec section 8: it goes to standard error alone.
    let forced = matches!(request, surface::Request::ForceUnload(_));
    let config = load_service_config(request.agent(), forced, asks_state_disk(&request))
        .inspect_err(|refusal| {
            diag!(
                "weaver-admin: refused before admission: {}",
                surface::render_refusal(refusal)
            );
        })?;
    use std::os::fd::AsFd as _;
    let standard_input = std::io::stdin();
    let input = input_of(standard_input.as_fd(), &request);
    dispatch_said(&config, request, serving_plan::update, input, &start)
}

/// **Whether a verb waits for the state disk.** Every verb opens the
/// territory, which lies on it. `show` and `unload`, and the force, stay as
/// they are, so a run can still be seen and ended.
fn asks_state_disk(request: &surface::Request) -> bool {
    !matches!(
        request,
        surface::Request::Show(_) | surface::Request::Unload(_) | surface::Request::ForceUnload(_)
    )
}

/// **The verb's input, read straight from `fd`**, standard input's
/// descriptor in the binary, never through `std::io::stdin()`'s own buffer:
/// so the install takes at most one byte past its frame from the
/// descriptor, and waits for it at most 30 seconds (Spec section 4), but for
/// `replay`'s, which has bounds of its own (section 4.2).
fn input_of<'a>(
    fd: std::os::fd::BorrowedFd<'a>,
    request: &surface::Request,
) -> loop_folder::Input<'a> {
    match request {
        surface::Request::Replay(_) | surface::Request::Fork(_) => {
            loop_folder::Input::standing_still(fd, replay::STILL_BOUND, replay::INPUT_BOUND)
        }
        _ => loop_folder::Input::new(fd, loop_folder::INPUT_BOUND),
    }
}

#[cfg(test)]
fn dispatch(
    config: &ServiceConfig,
    request: surface::Request,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    dispatch_with_plan(config, request, serving_plan::update)
}

#[cfg(test)]
fn dispatch_with_plan(
    config: &ServiceConfig,
    request: surface::Request,
    plan: impl FnOnce(&ServiceConfig, &AgentName) -> Result<LifecycleAnswer, LifecycleRefusal>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    dispatch_said(
        config,
        request,
        plan,
        std::io::empty(),
        &acts::ActStart::draw(),
    )
    .map(|said| said.answer)
}

/// **One verb, dispatched and recorded**, with `input` the standard input
/// the lines that read it read (Spec section 2): `install-loop`,
/// `read-loop`, `remove-loop`, `gate-adopt`, `install-state`, `seed`,
/// `install-tables`, `lay-schema`, the held turn's two, `set-conversation`,
/// `keep-save-points`, `restore` and `replay`.
fn dispatch_said(
    config: &ServiceConfig,
    request: surface::Request,
    plan: impl FnOnce(&ServiceConfig, &AgentName) -> Result<LifecycleAnswer, LifecycleRefusal>,
    input: impl std::io::Read,
    start: &acts::ActStart,
) -> Result<Said, LifecycleRefusal> {
    admissible(config, request.agent())?;
    // **What the act reads on standard input is tallied** for its record's
    // `stdin` (Spec section 8).
    let tally = std::rc::Rc::new(std::cell::RefCell::new(acts::Tally::default()));
    let input = acts::Tallied::new(input, tally.clone());
    // **The run directory is made before either lock is taken**, every verb's
    // first act after the root's admission, per Spec section 3, under a
    // coordination root judged closed first. `read-loop`, `read-prompt` and
    // `list-save-points` take no lock and make nothing. **Its refusal is the
    // act's**: the root is admitted, so the act's final line and its record
    // are written as any refusal's are (Spec section 8).
    if !matches!(
        request,
        surface::Request::PlanUpdate(_)
            | surface::Request::ReadLoop(_)
            | surface::Request::ReadPrompt(_)
            | surface::Request::ListSavePoints(_)
    ) && let Err(refusal) = prepare_run_directory(config, 0)
    {
        record_final(
            config,
            request.verb(),
            &Err(refusal.clone()),
            Final {
                laid: None,
                schema: None,
                entries: None,
                after: Vec::new(),
                start,
                stdin: None,
            },
        );
        return Err(refusal);
    }
    let mut laid = None;
    let mut schema_wrote = None;
    let mut entries_laid = None;
    let mut after = Vec::new();
    let (verb, outcome): (&'static str, Result<Said, LifecycleRefusal>) = match request {
        surface::Request::InstallLoop(agent) => (
            "install-loop",
            install_loop(config, &agent, input, &mut laid).map(Said::from),
        ),
        surface::Request::InstallState(agent) => (
            "install-state",
            prompt_seed::seed(
                config,
                &agent,
                prompt_seed::InstallWord::InstallState,
                input,
                &mut laid,
                &mut entries_laid,
            )
            .map(Said::from),
        ),
        surface::Request::Seed(agent) => (
            "seed",
            prompt_seed::seed(
                config,
                &agent,
                prompt_seed::InstallWord::Seed,
                input,
                &mut laid,
                &mut entries_laid,
            )
            .map(Said::from),
        ),
        surface::Request::ReleaseTurn(_) => (
            "release-turn",
            held_turn::answer(config, weaver_types::HoldAnswer::Release, input).map(Said::from),
        ),
        surface::Request::RefuseTurn(_) => (
            "refuse-turn",
            held_turn::answer(config, weaver_types::HoldAnswer::Refuse, input).map(Said::from),
        ),
        surface::Request::SetConversation(_) => (
            "set-conversation",
            conversations::set(config, input).map(Said::from),
        ),
        surface::Request::KeepSavePoints(_) => (
            "keep-save-points",
            save_points::kept::keep(config, save_points::ROOT, input).map(Said::from),
        ),
        surface::Request::InstallTables(agent) => (
            "install-tables",
            tables_install::install(config, &agent, input, &mut entries_laid).map(Said::from),
        ),
        surface::Request::Replay(agent) => (
            "replay",
            replay::run(config, &agent, input, &mut laid).map(Said::from),
        ),
        surface::Request::Fork(agent) => (
            "fork",
            fork::fork(config, &agent, input, &mut laid).map(Said::from),
        ),
        surface::Request::EndFork(_) => ("end-fork", fork::end(config).map(Said::from)),
        surface::Request::LaySchema(_) => (
            "lay-schema",
            schema_lay::lay(config, input, &mut laid, &mut schema_wrote).map(Said::from),
        ),
        surface::Request::GateKey(_) => ("gate-request", gate_request(config).map(Said::from)),
        surface::Request::GateAdopt(_) => (
            "gate-adopt",
            gate_adopt(config, input, &mut laid, &mut after).map(Said::from),
        ),
        surface::Request::ReadLoop(agent) => ("read-loop", read_loop(config, &agent, input)),
        surface::Request::RemoveLoop(agent) => (
            "remove-loop",
            remove_loop(config, &agent, input, &mut laid).map(Said::from),
        ),
        surface::Request::ReadPrompt(_) => ("read-prompt", read_prompt(config)),
        surface::Request::ListSavePoints(_) => {
            ("list-save-points", list_save_points(config).map(Said::from))
        }
        surface::Request::Restore(agent) => {
            ("restore", restore(config, &agent, input).map(Said::from))
        }
        surface::Request::Show(_) => ("show", show_said(config)),
        other => {
            let (verb, outcome) = dispatch_answer(config, other, plan);
            let said = |answer| Said {
                shown: fork::cut_member(),
                ..Said::from(answer)
            };
            (verb, outcome.map(said))
        }
    };
    let answered = outcome
        .as_ref()
        .map(|said| said.answer.clone())
        .map_err(Clone::clone);
    record_final(
        config,
        verb,
        &answered,
        Final {
            laid,
            schema: schema_wrote,
            entries: entries_laid,
            after,
            start,
            stdin: acts::Tally::input(&tally),
        },
    );
    outcome
}

/// What an act's final line carries beside its verb and outcome.
struct Final<'a> {
    laid: Option<(String, u64)>,
    schema: Option<log::SchemaLogged>,
    entries: Option<weaver_types::SeedEntries>,
    after: Vec<String>,
    start: &'a acts::ActStart,
    stdin: Option<weaver_types::admin_act::ActInput>,
}

/// **An act's final line and its record, by the one call** (Spec section 8):
/// both clocks read directly before the line, then the record composed and
/// queued, every verb's but the four reads', and the line written with the
/// act's time and, where the record was not queued, why. A queue failure
/// never changes the act's answer.
fn record_final(
    config: &ServiceConfig,
    verb: &'static str,
    outcome: &Result<LifecycleAnswer, LifecycleRefusal>,
    act: Final<'_>,
) {
    let end = acts::ActEnd::read();
    let command = format!("weaver-admin {verb} {}", config.agent);
    let queued = (!weaver_types::admin_act::READ_VERBS.contains(&verb)).then(|| {
        let composed = acts::compose(
            verb,
            command.clone(),
            invocation_cause().uid,
            act.start,
            &end,
            act.stdin.clone(),
            outcome,
        );
        match composed {
            Err(why) => acts::Queuing::Unqueued(why),
            Ok(_) if config.territory_unjudged => {
                acts::Queuing::Unqueued("the territory did not judge".into())
            }
            Ok(record) => match config.territory_fd() {
                Ok(territory) => acts::queue(territory, config.file_owner(), &record.render()),
                Err(_) => acts::Queuing::Unqueued("the territory was not opened".into()),
            },
        }
    });
    record_laid_into(
        config,
        verb,
        &fork::with_cut(match outcome {
            Ok(answer) => logged_answer(answer),
            Err(refusal) => surface::render_refusal(refusal),
        }),
        act.laid,
        act.schema,
        act.entries,
        act.after,
        Some(log::Timed {
            act: act.start.act.clone().ok(),
            started_ms: act.start.wall_ms,
            elapsed_ms: acts::elapsed_ms(act.start, &end),
            ended_wall_ms: end.wall_ms,
        }),
        queued,
        &mut std::io::stderr(),
    );
}

/// **The answer as admin.log records it**: the answer's own rendering, but
/// for `SavePoints`, whose lines are counted rather than copied, so a caller
/// that lists often does not grow the log by up to 64 KiB a call, **and
/// `Validated`'s tool text, named by sha256 and byte count and never copied**
/// (Spec section 8): the verb is asked often and prints the same text each
/// time.
fn logged_answer(answer: &LifecycleAnswer) -> String {
    match answer {
        LifecycleAnswer::SavePoints { lines, cut, .. } => format!(
            "{{\"kind\":\"save_points\",\"listed\":{},\"cut\":{}}}",
            lines.len(),
            cut.unwrap_or(0)
        ),
        LifecycleAnswer::Validated {
            tool_text: Some(text),
        } => format!(
            "{{\"kind\":\"validated\",\"tool_text_sha256\":\"{}\",\"tool_text_bytes\":{}}}",
            acts::digest(text.as_bytes()),
            text.len()
        ),
        // **How a replay or a fork's feeding ended is named and what it found
        // is not copied**: a divergence holds the text of two tokens, which is
        // the trace's.
        LifecycleAnswer::State {
            replay: Some(_), ..
        }
        | LifecycleAnswer::State { fork: Some(_), .. }
        | LifecycleAnswer::ForkEnded { .. } => {
            let mut rendered = serde_json::to_value(answer).expect("the floor's wire types render");
            for at in ["/outcome", "/replay/outcome", "/fork/outcome"] {
                if let Some(outcome) = rendered.pointer_mut(at)
                    && let Some(kind) = outcome.get("kind").cloned()
                {
                    *outcome = kind;
                }
            }
            rendered.to_string()
        }
        other => surface::render_answer(other),
    }
}

/// The verbs whose answer is their whole output.
fn dispatch_answer(
    config: &ServiceConfig,
    request: surface::Request,
    plan: impl FnOnce(&ServiceConfig, &AgentName) -> Result<LifecycleAnswer, LifecycleRefusal>,
) -> (&'static str, Result<LifecycleAnswer, LifecycleRefusal>) {
    match request {
        surface::Request::Validate(agent) => ("validate", validate(config, &agent)),
        surface::Request::Load(agent) => ("load", load(config, &agent)),
        surface::Request::Unload(_) => ("unload", unload(config)),
        surface::Request::Stop(_) => ("stop", stop(config)),
        surface::Request::Show(_) => ("show", show(config)),
        surface::Request::SavePoint(agent) => ("save-point", save_point(config, &agent)),
        surface::Request::ForceUnload(_) => ("force-unload", force_unload(config)),
        surface::Request::PlanUpdate(agent) => ("plan-update", plan(config, &agent)),
        surface::Request::CheckModel(agent) => ("check-model", model_check::run(config, &agent)),
        surface::Request::InstallLoop(_)
        | surface::Request::InstallState(_)
        | surface::Request::Seed(_)
        | surface::Request::InstallTables(_)
        | surface::Request::ReleaseTurn(_)
        | surface::Request::RefuseTurn(_)
        | surface::Request::SetConversation(_)
        | surface::Request::KeepSavePoints(_)
        | surface::Request::Replay(_)
        | surface::Request::Fork(_)
        | surface::Request::EndFork(_)
        | surface::Request::LaySchema(_)
        | surface::Request::Restore(_)
        | surface::Request::ReadLoop(_)
        | surface::Request::RemoveLoop(_)
        | surface::Request::ReadPrompt(_)
        | surface::Request::ListSavePoints(_)
        | surface::Request::GateKey(_)
        | surface::Request::GateAdopt(_) => {
            unreachable!("dispatch_said answers the lines that read their input")
        }
    }
}

/// **The agent's own folder and group, for the loop's two lines**: the
/// folder beside the config base, its ancestors judged where it stands, and
/// the agent's own group, which the loop folder and the wire file are
/// grouped to (Spec section 4, the loop folder).
fn loop_place(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<(PathBuf, u32), LifecycleRefusal> {
    let Some(folder) = loop_folder::agent_folder(&config.root, &agent.0) else {
        diag!(
            "weaver-admin: the agent's root {} has no folder two levels above it",
            config.root.display()
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    };
    if std::fs::symlink_metadata(&folder).is_ok() {
        judge_ancestors(&folder, &[nix::unistd::geteuid().as_raw(), 0])?;
    }
    let identity = inventory::identity_for(agent);
    let group = nix::unistd::Group::from_name(&identity)
        .ok()
        .flatten()
        .ok_or_else(|| {
            diag!("weaver-admin: the agent's group {identity} does not resolve");
            LifecycleRefusal::BoundaryUnverified
        })?;
    Ok((folder, group.gid.as_raw()))
}

/// **`install-loop`**, per Spec section 4 (several loops, by name): the
/// frame on `input` judged first, its line naming the loop and its cap, then
/// the invocation lock, then the install of that one loop. From the wire
/// file's replace on, `laid` names what stands, for the outcome's
/// `admin.log` line, which names the loop and its cap.
fn install_loop(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl std::io::Read,
    laid: &mut Option<(String, u64)>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let (frame, named) = loop_folder::read_loop_frame(input).map_err(|cause| {
        diag!("weaver-admin: install-loop: the frame on standard input does not judge ({cause:?})");
        LifecycleRefusal::LoopRefused { cause }
    })?;
    loop_folder::note_named(&named.name, Some(named.max_decodes));
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::InstallLoop)?;
    let (folder, group) = loop_place(config, agent)?;
    let bytes = frame.bytes.len() as u64;
    match loop_folder::install(
        &folder,
        nix::unistd::geteuid().as_raw(),
        group,
        &frame,
        &named,
    ) {
        Ok(()) => {
            *laid = Some((frame.sha256.clone(), bytes));
            Ok(LifecycleAnswer::LoopInstalled {
                sha256: frame.sha256,
                bytes,
                name: named.name,
                max_decodes: named.max_decodes,
            })
        }
        Err(refused) => {
            diag!("weaver-admin: {}", refused.why);
            if refused.laid {
                *laid = Some((frame.sha256, bytes));
            }
            Err(if refused.count {
                LifecycleRefusal::LoopRefused {
                    cause: weaver_types::LoopInput::Count,
                }
            } else {
                LifecycleRefusal::BoundaryUnverified
            })
        }
    }
}

/// **`gate-request`**, per Spec section 4, gate-con's enrollment: the
/// invocation lock, then the root's three keys and the box's gate-con
/// account, then the request.
fn gate_request(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    gate_request_with(config, gate_con::box_enrollment)
}

fn gate_request_with(
    config: &ServiceConfig,
    who: impl FnOnce() -> Result<gate_con::Enrollment, LifecycleRefusal>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::GateRequest)?;
    let keys = gate_con::read_keys(&config.root)?;
    gate_con::request(&keys, &who()?)
}

/// **`gate-adopt`**, per Spec section 4: the answer on `input` judged first,
/// then the invocation lock, the keys and the account, then the adopt. From
/// its commit on, `laid` names the config laid and `after` what failed after
/// it, for the outcome's `admin.log` line.
fn gate_adopt(
    config: &ServiceConfig,
    input: impl std::io::Read,
    laid: &mut Option<(String, u64)>,
    after: &mut Vec<String>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    gate_adopt_with(
        config,
        input,
        gate_con::box_enrollment,
        gate_con::AfterCommit::REAL,
        laid,
        after,
    )
}

fn gate_adopt_with(
    config: &ServiceConfig,
    input: impl std::io::Read,
    who: impl FnOnce() -> Result<gate_con::Enrollment, LifecycleRefusal>,
    after_commit: gate_con::AfterCommit,
    laid: &mut Option<(String, u64)>,
    after: &mut Vec<String>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let answer = gate_con::read_answer(input)?;
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::GateAdopt)?;
    let keys = gate_con::read_keys(&config.root)?;
    let adopted = gate_con::adopt(&keys, &who()?, &answer, &config.gate_socket(), after_commit)?;
    *laid = Some(adopted.laid);
    *after = adopted.after;
    Ok(adopted.answer)
}

/// **`read-loop`'s line**: read to its end within its bound, or
/// `LoopRefused` naming `input`, said on standard error.
fn read_loop_input(
    verb: &str,
    mut input: impl std::io::Read,
) -> Result<weaver_types::laid_loop::LoopRead, LifecycleRefusal> {
    let refused = |why: &str| {
        diag!("weaver-admin: {verb}: the standard input names no loop: {why}");
        LifecycleRefusal::LoopRefused {
            cause: weaver_types::LoopInput::Input,
        }
    };
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 256];
    loop {
        match input.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() > weaver_types::laid_loop::READ_INPUT_BOUND {
                    return Err(refused("it passes 128 bytes"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(refused(&format!("it does not read ({e})"))),
        }
    }
    weaver_types::laid_loop::read_loop_line(&bytes).map_err(refused)
}

/// **Whether the agent's `loop/` stands**, for `read-loop` and `remove-loop`
/// (Spec section 4): the agent's folder judged first, as the load judges it,
/// so a read or a removal tells why a load would refuse. Then an agent's
/// folder or `loop/` that does not stand holds no loop, whatever the agent's
/// group.
fn loop_folder_stands(config: &ServiceConfig, agent: &AgentName) -> Result<bool, LifecycleRefusal> {
    let Some(folder) = loop_folder::agent_folder(&config.root, &agent.0) else {
        diag!(
            "weaver-admin: the agent's root {} has no folder two levels above it",
            config.root.display()
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    };
    if std::fs::symlink_metadata(&folder).is_ok() {
        judge_ancestors(&folder, &[nix::unistd::geteuid().as_raw(), 0])?;
    }
    loop_folder::loop_stands(&folder, nix::unistd::geteuid().as_raw()).map_err(|why| {
        diag!("weaver-admin: {why}");
        LifecycleRefusal::BoundaryUnverified
    })
}

/// **`remove-loop`**, per Spec section 4 (several loops, by name): its one
/// line, `{"name":"<name>"}` alone, read first as `read-loop`'s is, then
/// the invocation lock, then the removal of that one loop. `NoLoop` where
/// it is not laid; `LoopRemoved` naming it otherwise, with `laid` naming the
/// removed wire file's sha256 and byte count for the act's `admin.log`
/// line. Removing the last loop is allowed: a serving load then refuses, as
/// one with no loop laid does.
fn remove_loop(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl std::io::Read,
    laid: &mut Option<(String, u64)>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let weaver_types::laid_loop::LoopRead::Named(name) = read_loop_input("remove-loop", input)?
    else {
        diag!(
            "weaver-admin: remove-loop: the standard input asks the list, and a removal names one loop"
        );
        return Err(LifecycleRefusal::LoopRefused {
            cause: weaver_types::LoopInput::Input,
        });
    };
    loop_folder::note_named(&name, None);
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::RemoveLoop)?;
    if !loop_folder_stands(config, agent)? {
        return Ok(LifecycleAnswer::NoLoop);
    }
    let (folder, group) = loop_place(config, agent)?;
    remove_named(&folder, group, name, laid)
}

/// **The removal past the agent's group** (Spec section 4, `remove-loop`,
/// steps 3 to 5): the loop named removed from `folder` under `group`, `laid`
/// naming the removed wire file's sha256 and byte count for the act's
/// `admin.log` line where one was removed.
fn remove_named(
    folder: &std::path::Path,
    group: u32,
    name: String,
    laid: &mut Option<(String, u64)>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    match loop_folder::remove(folder, nix::unistd::geteuid().as_raw(), group, &name) {
        Ok(None) => Ok(LifecycleAnswer::NoLoop),
        Ok(Some(removed)) => {
            *laid = Some(removed);
            Ok(LifecycleAnswer::LoopRemoved { name })
        }
        Err(why) => {
            diag!("weaver-admin: {why}");
            Err(LifecycleRefusal::BoundaryUnverified)
        }
    }
}

/// **`read-loop`**, per Spec section 4 (several loops, by name): its one
/// line read first, then no lock, the load's own judge, and the bytes of the
/// loop named after the answer's line, or every laid loop listed with none.
fn read_loop(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl std::io::Read,
) -> Result<Said, LifecycleRefusal> {
    let asked = read_loop_input("read-loop", input)?;
    if let weaver_types::laid_loop::LoopRead::Named(name) = &asked {
        loop_folder::note_named(name, None);
    }
    let none = || match asked {
        weaver_types::laid_loop::LoopRead::Named(_) => LifecycleAnswer::NoLoop,
        weaver_types::laid_loop::LoopRead::List => {
            LifecycleAnswer::LoopsListed { loops: Vec::new() }
        }
    };
    if !loop_folder_stands(config, agent)? {
        return Ok(Said::from(none()));
    }
    let (folder, group) = loop_place(config, agent)?;
    let owner = nix::unistd::geteuid().as_raw();
    let refused = |why: String| {
        diag!("weaver-admin: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    match &asked {
        weaver_types::laid_loop::LoopRead::Named(name) => {
            match loop_folder::judge_named(&folder, owner, group, name).map_err(refused)? {
                None => Ok(Said::from(none())),
                Some(judged) => Ok(Said {
                    shown: Vec::new(),
                    answer: LifecycleAnswer::LoopLaid {
                        sha256: judged.election.sha256.clone(),
                        bytes: judged.bytes.len() as u64,
                        laid: judged.laid(),
                        name: judged.name.clone(),
                        max_decodes: judged.max_decodes,
                    },
                    after: judged.bytes,
                }),
            }
        }
        weaver_types::laid_loop::LoopRead::List => {
            let judged = loop_folder::judge_laid(&folder, owner, group).map_err(refused)?;
            Ok(Said::from(LifecycleAnswer::LoopsListed {
                loops: judged
                    .unwrap_or_default()
                    .iter()
                    .map(loop_folder::Judged::listed)
                    .collect(),
            }))
        }
    }
}

/// **`read-prompt`**, per Spec section 4: no lock and nothing written, the
/// manifest's latest line read through the judged `save-points/` and its copy
/// through the judged territory, the copy's bytes after the answer's line.
fn read_prompt(config: &ServiceConfig) -> Result<Said, LifecycleRefusal> {
    let (answer, after) = prompts::read_prompt(
        config.save_points_fd()?,
        config.territory_fd()?,
        config.file_owner(),
        save_points::ROOT,
    )?;
    Ok(Said {
        answer,
        after,
        shown: Vec::new(),
    })
}

/// **`list-save-points`**, per Spec section 4: no lock and nothing written,
/// every manifest line judged as the load judges the latest.
fn list_save_points(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    save_points::list(
        config.save_points_fd()?,
        config.file_owner(),
        save_points::ROOT,
        &save_points::kept::read(config.territory_fd()?, config.access_gid)?,
    )
}

/// **The coordination root is held closed before the run directory is made in
/// it**, per Spec section 3: the root itself owned by `owner`, uid 0 in
/// production, or by uid 0, and writable by no group or other, sticky or not,
/// since a sticky world-writable root would let any local user pre-create
/// `weaver.run` and squat the agent; every directory above it held closed by
/// section 9's ancestor rule. Otherwise the verb refuses `BoundaryUnverified`, since a
/// principal that could write the coordination root could rename `weaver.run/`
/// away and leave the next `load` a fresh `run.lock` while a run still holds
/// the old one. Then the run directory is made and judged, owned by `owner`.
fn prepare_run_directory(config: &ServiceConfig, owner: u32) -> Result<PathBuf, LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let root = &config.coordination_root;
    let metadata = std::fs::symlink_metadata(root).map_err(|_| {
        diag!(
            "weaver-admin: the coordination root {} does not exist",
            root.display()
        );
        LifecycleRefusal::BoundaryUnverified
    })?;
    let closed = metadata.mode() & 0o022 == 0;
    let held = metadata.uid() == owner || metadata.uid() == 0;
    if !metadata.is_dir() || !held || !closed {
        diag!(
            "weaver-admin: the coordination root {} is not a directory {owner} holds closed",
            root.display()
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    }
    let canonical = judge_ancestors(root, &[owner, 0])?;
    start::prepare_run_directory(&canonical, &config.agent, owner)
}

/// **`validate` is the load's front half**, and it stops at the report: it
/// touches no seam and starts no process, which is what makes `Validated`
/// mean an outcome rather than a transition. **Its answer carries the text of
/// the tools the inventory grants** (Spec section 3, the operator's ruling of
/// 2026-12-25), made by the floor from the very grants a load's enter
/// carries, for the operator or Weaver Web to seat in the system prompt.
fn validate(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::Validate)?;
    let inventory = take_inventory(config, agent)?;
    // The disk and no card: `validate` starts no model, and answers on a
    // machine that has none just now.
    judge_models_disk(config, "validate")?;
    Ok(LifecycleAnswer::Validated {
        tool_text: weaver_types::GrantedTools::of_binding(&inventory.binding).text(),
    })
}

/// **The models disk**, asked once the declaration is parsed, of a start and
/// of `validate`. A root with no `required-at-load` has no mount judged, and
/// each such verb says so once.
fn judge_models_disk(config: &ServiceConfig, verb: &'static str) -> Result<(), LifecycleRefusal> {
    if config.required.is_none() {
        let said = "no mounts were asked for: the agent was made without the list required-at-load";
        diag!("weaver-admin: {said}");
        record(config, verb, said);
    }
    ready::judge_models_disk(config.required.as_ref())
}

/// **The name is authorized before it reaches the filesystem**, and every verb
/// that builds a path from it calls this.
///
/// `AgentName` wraps a bare string, so a name carrying `/` or `..` would
/// otherwise be interpolated into a config path or a socket path and traverse
/// out of the directory the operator placed. A name that is not the agent this
/// configuration was read for refuses too, so what a verb may name has one
/// answer rather than one per verb.
fn admissible(config: &ServiceConfig, agent: &AgentName) -> Result<(), LifecycleRefusal> {
    if !well_formed(&agent.0) || agent.0 != config.agent {
        return Err(LifecycleRefusal::NoSuchAgent);
    }
    Ok(())
}

use name_rule::well_formed;

/// The one inventory, called by both `validate` and `load`, so the two cannot
/// drift.
/// Stands the state member for this load, per `weaver-coordinator-state-contract`
/// as ruled 2026-08-26 and `weaver-state-Spec` section 2: the custodian's
/// territory sits on the operator's side of the wall the worker's identity
/// cannot cross, so the party that opens the record's sink is the party that
/// stands the member, and that party now creates the first door's transport
/// too. This crate makes the socketpair, arms the member's end onto the fixed
/// number in the spawn path itself, and returns the harness's end for the
/// enter directive to courier, speaking on neither, per `weaver-admin-PRD`
/// section 2. The binary is discovered beside the worker's own. A `None`
/// return is the leg not standing, which the load refuses (Codex on #94),
/// every agent standing on its member.
/// The save point's descriptor in the member, per `weaver-state-Spec`
/// section 2: a fixed convention between this crate and the member.
const SAVE_POINT_FD: std::os::fd::RawFd = 4;

/// `state.log`'s owner: root's, and the member's group, `0640`, so the
/// member reads its own stderr and never writes past root's append.
fn state_log_owner(member: inventory::MemberAccount) -> (u32, u32) {
    (0, member.gid)
}

fn stand_state_member(
    config: &ServiceConfig,
    inventory: &inventory::Inventory,
    run_lock: &start::RunLock,
    save_point: Option<std::os::fd::OwnedFd>,
    placement: std::os::fd::RawFd,
) -> Option<std::os::fd::OwnedFd> {
    let binary_directory = config.worker.parent()?;
    let binary = binary_directory.join("weaver-state");
    if !binary.exists() {
        return None;
    }
    // The member's account, which section 4 required of every agent before
    // this load reached here.
    let member_account = inventory.member_account;
    let territory = prepare_territory(
        config.territory_fd().ok()?,
        &config.territory,
        member_account,
    )?;
    // **The first door is a socketpair this crate creates and speaks on
    // never**, per the operator's ruling of 2026-08-26: both ends
    // close-on-exec atomically at creation like every descriptor this crate
    // holds, and the member's end is re-armed onto the fixed number in the
    // spawn path itself, the one deliberate gift the third walk of
    // `weaver-admin-Spec` section 10 names.
    let (harness_end, member_end) = nix::sys::socket::socketpair(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::Stream,
        None,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
    )
    .ok()?;
    // **Opened as root in the member's own room, so never through a link**:
    // the member could otherwise aim root's append at any file, and a FIFO
    // could hold the load. Grouped to the member, so the scripts that read
    // it as the member find what it wrote (#99 area 2, K12).
    let log = log::open_append(
        &territory.join("state.log"),
        Some(state_log_owner(member_account)),
    );
    let mut member = std::process::Command::new(&binary);
    member
        .args(member_vector(&territory, &inventory.binding))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null());
    match log {
        Ok(log) => {
            member.stderr(log);
        }
        // The member stands with no log rather than with one this crate
        // could not vouch for (#98), and the refusal is named.
        Err(refused) => {
            diag!("weaver-admin: the member's state.log is not opened: {refused}");
            member.stderr(std::process::Stdio::null());
        }
    }
    // The member's end arrives at the fixed number `weaver-state` adopts, and
    // the run lock's description at 9. **Both sources are copied above 100
    // first**, so neither is a number the child places, the spawn placing
    // the standard streams onto 0 through 2 before any pre-exec runs and a
    // `dup2` onto its own number leaving the close-on-exec flag standing.
    let member_end = start::high({
        use std::os::fd::AsRawFd;
        member_end.as_raw_fd()
    })
    .ok()?;
    let lock = start::high(run_lock.raw()).ok()?;
    // **The save point the load restores rides at descriptor 4**, per Spec
    // section 6 and `weaver-state-Spec` section 2, copied high like the
    // others and placed at the spawn alone; absent, the number holds
    // nothing and the member stands empty.
    let save_point = match save_point {
        Some(fd) => Some(
            start::high({
                use std::os::fd::AsRawFd;
                fd.as_raw_fd()
            })
            .ok()?,
        ),
        None => None,
    };
    let (raw_member_end, raw_lock, raw_save_point) = {
        use std::os::fd::AsRawFd;
        (
            member_end.as_raw_fd(),
            lock.as_raw_fd(),
            save_point.as_ref().map(|fd| fd.as_raw_fd()),
        )
    };
    // SAFETY: every call below is async-signal-safe, run in the child
    // between fork and exec.
    unsafe {
        use std::os::unix::process::CommandExt;
        member.pre_exec(move || {
            // **The move into the agent's cgroup comes first** (6.1, C4),
            // before any descriptor is placed and before the privilege drop:
            // a failure ends the child before its exec.
            containment::place_self(placement)?;
            // **The member takes its own session and resets the invocation's
            // ignored signals**, per Spec section 6, and holds the run lock's
            // description for its life, per section 3.
            start::place(raw_lock, start::RUN_LOCK_FD)?;
            // The member's allowlist: its first door's end at 3, armed below,
            // the save point at 4 only where one is handed, so a descriptor
            // the invoking shell left at 4 never crosses as a save point,
            // and the run lock at 9.
            if let Some(raw) = raw_save_point {
                start::place(raw, SAVE_POINT_FD)?;
                start::seal_except(&[3, SAVE_POINT_FD, start::RUN_LOCK_FD])?;
            } else {
                start::seal_except(&[3, start::RUN_LOCK_FD])?;
            }
            start::detach_and_reset()?;
            become_member(member_account)?;
            arm_member_end(raw_member_end)
        });
    }
    use weaver_types::domain::{Domain, start_in};
    let spawned = match start_in(Domain::State, &binary, || member.spawn()) {
        Ok(_) => true,
        Err(why) => {
            diag!("weaver-admin: the state member does not start: {why}");
            false
        }
    };
    // This side's copy of the member's end closes either way: the member
    // holds the armed number, and a spawn that failed leaves no holder, the
    // harness end below then reading as the closed pair it is.
    drop(member_end);
    if !spawned {
        return None;
    }
    Some(harness_end)
}

/// **The member's territory, which the member owns.** One subdirectory of
/// the agent's territory, made if absent and
/// repaired if present, `0700` and owned by the member's own account, per
/// `weaver-state-PRD` section 4 and `weaver-admin-Spec` section 6.
///
/// **Owned rather than shared, as of 2026-09-15**, per issue #545. It stood
/// at `0750` with the territory's group and this crate's uid as owner,
/// which made the room admin's and the member a guest in it, and rewrote both
/// on every load - so a member-owned room did not survive one load, and the
/// charter's "a uid of its own over one subdirectory" was a sentence no
/// filesystem fact answered. The repair is unconditional for the same reason
/// the mode was: a room that widened between loads is a wall that stopped
/// being one, and this crate is the party that owns saying so.
///
/// The agent's uid is walled out twice over and neither wall rests on the
/// other: the territory, `0710` under the state group, denies it the search
/// bit, which section 4 verified before this ran, and this directory grants
/// it nothing through owner, group, or other.
///
/// **A failure here is the leg not standing**, which the load then refuses
/// where a member is elected: a member spawned into a room it cannot write
/// is worse than none.
///
/// conforms: admin-member-territory-is-the-members-own
fn prepare_territory(
    territory_fd: std::os::fd::BorrowedFd<'_>,
    root: &std::path::Path,
    member: inventory::MemberAccount,
) -> Option<std::path::PathBuf> {
    use std::os::fd::AsFd;
    // **Made, opened and handed over through the territory's descriptor**
    // (the custody audit's G13), per Spec section 9: the room is created
    // beneath the descriptor the judgment holds, at the mode it ends with so
    // it never stands wider, then opened without following a link and given
    // its owner and mode on that descriptor, so a link or a file at `state`
    // is refused and never has its target's owner or mode changed.
    match nix::sys::stat::mkdirat(
        territory_fd,
        save_points::ROOM,
        nix::sys::stat::Mode::from_bits_truncate(0o700),
    ) {
        Ok(()) | Err(nix::errno::Errno::EEXIST) => {}
        Err(_) => return None,
    }
    let room = nix::fcntl::openat(
        territory_fd,
        save_points::ROOM,
        nix::fcntl::OFlag::O_RDONLY
            | nix::fcntl::OFlag::O_DIRECTORY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .ok()?;
    nix::unistd::fchown(
        room.as_fd(),
        Some(nix::unistd::Uid::from_raw(member.uid)),
        Some(nix::unistd::Gid::from_raw(member.gid)),
    )
    .ok()?;
    nix::sys::stat::fchmod(
        room.as_fd(),
        nix::sys::stat::Mode::from_bits_truncate(0o700),
    )
    .ok()?;
    Some(root.join(save_points::ROOM))
}

/// **The privilege drop at the member's spawn**, run in the pre-exec while
/// the fork still holds this crate's root: the supplementary set becomes the
/// member's own group alone, then the gids, then the uids, each of the three
/// values set so no saved id survives for the member to return to. **It sets
/// `PR_SET_NO_NEW_PRIVS` first**, as the worker's start does, so nothing the
/// member runs gains a privilege by an exec. Both starts of the member pass
/// here, the load's and the seeding's.
///
/// **The order is not interchangeable.** `setgroups` and `setresgid` both
/// need the privilege `setresuid` gives away, so a drop that took the uid
/// first would fail its group call with `EPERM`, and the member would not
/// spawn. Issue #675 was that failure in the store probe.
///
/// Async-signal-safe throughout, per the pre-exec contract: four syscalls
/// and no allocation. A failure returns the error, which fails the spawn, so
/// a member this crate could not unprivilege does not run at all.
///
/// conforms: admin-member-spawn-drops-to-its-account
fn become_member(member: inventory::MemberAccount) -> std::io::Result<()> {
    // SAFETY: a prctl on the calling thread, async-signal-safe.
    if unsafe { nix::libc::prctl(nix::libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // The drop lives in `inventory::drop_to` since issue #675, so the order
    // described above is implemented once.
    inventory::drop_to(member.uid, &member_groups(member))
}

/// **The member's group set is its own group alone**, per Spec section 6 on
/// the operator's ruling of 2026-10-08 on #1 (the custody audit's G11): the
/// territory is `0710` under the state group, the member's own primary group,
/// so the member passes to its room by that group alone, and the access group, which
/// reads `admin.log`, `worker.log` and the published save points, is not
/// the member's. `drop_to` sets the supplementary set from this slice alone,
/// never from the account database, so no membership the account carries
/// reaches the member. The trace's group is not among them either, so the
/// member cannot read the record.
fn member_groups(member: inventory::MemberAccount) -> [nix::libc::gid_t; 1] {
    [member.gid as nix::libc::gid_t]
}

/// **The arming, the one deliberate gift**, per `weaver-admin-Spec` section
/// 6: `dup2` onto the member's fixed number, then an unconditional
/// close-on-exec clear, because `dup2` onto the same number is a no-op that
/// leaves the flag standing - the corner `weaver-coordinator-Spec` section 2.2
/// records - and a cleared flag on the armed number alone is what makes the
/// inheritance an act at one site while the atomic flag stands everywhere
/// else. Async-signal-safe throughout, per the pre-exec contract.
fn arm_member_end(raw_member_end: std::os::fd::RawFd) -> std::io::Result<()> {
    if raw_member_end != 3 && unsafe { nix::libc::dup2(raw_member_end, 3) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let flags = unsafe { nix::libc::fcntl(3, nix::libc::F_GETFD) };
    if flags < 0 {
        return Err(std::io::Error::last_os_error());
    }
    if unsafe { nix::libc::fcntl(3, nix::libc::F_SETFD, flags & !nix::libc::FD_CLOEXEC) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// **The member's vector, both directions this crate's alone**, per
/// `weaver-admin-Spec` section 6 as ruled 2026-08-26: the member's room,
/// `<territory>/state`, which the member calls its territory, and the
/// preload socket path exactly where the resolved kind is diagnostic, derived
/// as that room with a fixed leaf so no invocation input composes it. One
/// value on a serving load and two on a diagnostic one, the first door riding
/// no argument at all, its end inherited at the fixed number the spawn arms.
fn member_vector(
    territory: &std::path::Path,
    binding: &weaver_types::EnterBinding,
) -> Vec<std::ffi::OsString> {
    // **The territory leads and no flag rides**, per Spec section 6: the one
    // engine is the embedded one, so the engine flag left the vector with
    // the service engine on the operator's ruling of 2026-10-02 on #1.
    let mut vector: Vec<std::ffi::OsString> = vec![territory.as_os_str().to_owned()];
    // The door's name rides the vector under a diagnostic binding alone,
    // per Spec section 6: a serving load restores through descriptor 4
    // since A3.2 and binds no door, the record restore of issue #432 having
    // retired; the member binds the name only where this value is there,
    // and this crate names the door and dials it never.
    if matches!(binding, weaver_types::EnterBinding::Diagnostic) {
        vector.push(territory.join("preload.sock").into_os_string());
    }
    vector
}

/// The digests of the organ binaries this crate starts and hands the worker,
/// keyed by the binary's name, per `weaver-admin-coordinator-contract` section 3:
/// the worker the unit runs, the state member beside it where it stood, and
/// the agent's own SPU and the gate the worker forks from the paths section 6
/// hands it, per Spec section 9. Each is sha256 hex, and the empty string where
/// the file does not read. The names cannot collide, section 9's read having
/// refused a root naming two binaries under one file name.
fn stack_digests(
    config: &ServiceConfig,
    member_started: bool,
    classify: Option<&std::path::Path>,
) -> std::collections::BTreeMap<String, String> {
    let worker = config.worker.as_path();
    let member = worker
        .parent()
        .map(|directory| directory.join("weaver-state"))
        .unwrap_or_else(|| std::path::PathBuf::from("weaver-state"));
    let spu = config.spu.as_path();
    let mut binaries = vec![worker];
    if member_started {
        binaries.push(member.as_path());
    }
    binaries.push(spu);
    binaries.push(config.gate.as_path());
    // The classify arm's binary where it is handed, so a run that classifies
    // names the program that did.
    if let Some(classify) = classify {
        binaries.push(classify);
    }
    let mut stack = std::collections::BTreeMap::new();
    for binary in binaries {
        let name = binary
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        stack.insert(name, inventory::file_digest(binary));
    }
    stack
}

/// **The declaration is read through the territory's descriptor**, per Spec
/// section 9 (closing #95): `agent.toml` opened beneath the descriptor the
/// judgment holds, without following a link, judged on its own descriptor a
/// regular file of this process's uid, root in production, writable by no
/// group or other, and read; absent is `NoSuchAgent`, anything else that
/// fails is the provisioning, refusing `BoundaryUnverified`.
fn read_declaration(config: &ServiceConfig) -> Result<String, LifecycleRefusal> {
    use std::io::Read;
    let mut file = open_declaration(config.territory_fd()?, &config.territory, config.access_gid)?;
    let mut source = String::new();
    file.read_to_string(&mut source).map_err(|_| {
        diag!(
            "weaver-admin: the territory's agent.toml does not read as text, in {}",
            config.territory.display()
        );
        LifecycleRefusal::BoundaryUnverified
    })?;
    // The record's `declaration`, as the inventory read it (Spec section 8).
    acts::note_declaration(source.as_bytes());
    Ok(source)
}

/// **`agent.toml`'s bytes, opened and judged as [`read_declaration`] opens
/// and judges it, noting nothing**: a read after the act's own, which must
/// not stand as the declaration the act's record names (`lay-schema`'s
/// reads at its steps 6 and 7, `weaver-admin-Spec` section 4).
fn read_declaration_bytes(config: &ServiceConfig) -> Result<Vec<u8>, LifecycleRefusal> {
    use std::io::Read;
    let mut file = open_declaration(config.territory_fd()?, &config.territory, config.access_gid)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|_| {
        diag!(
            "weaver-admin: the territory's agent.toml does not read, in {}",
            config.territory.display()
        );
        LifecycleRefusal::BoundaryUnverified
    })?;
    Ok(bytes)
}

/// Open `agent.toml` beneath the territory's descriptor and judge it, as
/// `read_declaration` says; `directory` names the territory in the refusal.
/// **Root's, grouped to the access group, mode `0640` exactly**, on the
/// operator's ruling of 2026-10-08 on #1: the state group passes the
/// territory and the member holds it, so the declaration's own mode is its
/// wall, read by the access group alone and written by no one but root.
fn open_declaration(
    territory: std::os::fd::BorrowedFd<'_>,
    directory: &std::path::Path,
    access_gid: u32,
) -> Result<std::fs::File, LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let refuse = |what: &str| {
        diag!(
            "weaver-admin: the territory's agent.toml {what}, in {}",
            directory.display()
        );
        LifecycleRefusal::BoundaryUnverified
    };
    let fd = match nix::fcntl::openat(
        territory,
        "agent.toml",
        nix::fcntl::OFlag::O_RDONLY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_NONBLOCK
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(nix::errno::Errno::ENOENT) => return Err(LifecycleRefusal::NoSuchAgent),
        Err(nix::errno::Errno::ELOOP) => return Err(refuse("is a link")),
        Err(_) => return Err(refuse("does not open")),
    };
    let file = std::fs::File::from(fd);
    let metadata = file.metadata().map_err(|_| refuse("does not stat"))?;
    if !metadata.is_file() {
        return Err(refuse("is not a regular file"));
    }
    if metadata.uid() != nix::unistd::geteuid().as_raw() {
        return Err(refuse("is not root's"));
    }
    if metadata.gid() != access_gid {
        return Err(refuse("is not grouped to the access group"));
    }
    if metadata.mode() & 0o7777 != 0o640 {
        return Err(refuse(
            "is not mode 0640, root's and read by the access group alone",
        ));
    }
    // **And no access entry beyond its mode** (#99 area 2, H5; #107): an
    // entry granting the member read hides under the mask, which still
    // shows 0640.
    match carries_access_entries_fd(std::os::fd::AsFd::as_fd(&file)) {
        Ok(false) => Ok(file),
        Ok(true) => Err(refuse("carries an access-control entry beyond its mode")),
        Err(_) => Err(refuse(
            "does not say whether it carries an access-control entry",
        )),
    }
}

fn take_inventory(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<inventory::Inventory, LifecycleRefusal> {
    take_inventory_seeding(config, agent, None)
}

/// `take_inventory`, with `seeding` the prompt of `seed`'s run where the
/// verb is `seed` (Spec section 4, step 2).
fn take_inventory_seeding(
    config: &ServiceConfig,
    agent: &AgentName,
    seeding: Option<SeedingBinding<'_>>,
) -> Result<inventory::Inventory, LifecycleRefusal> {
    #[cfg(test)]
    if let Some(inventory) = TEST_INVENTORIES.with(|queued| {
        let mut queued = queued.borrow_mut();
        (!queued.is_empty()).then(|| queued.remove(0))
    }) {
        return Ok(inventory);
    }
    let inventory = room_inventory(config, agent)?;
    judged_inventory(config, agent, inventory, seeding)
}

/// **A replay's inventory** (Spec section 4.2, step 3): the declaration read
/// and judged as every load's is, made the replay's, and the record held to
/// it. Its shell, its shell-con, its loops, its laid schema and its channels'
/// conversations are not looked at, since the run uses none.
///
/// **One that plays on is a serving load's** and judged whole as that is, but
/// that its tools are elected by the ask before any grant is made.
fn replay_inventory(
    config: &ServiceConfig,
    agent: &AgentName,
    replay: &replay::Replay,
) -> Result<inventory::Inventory, LifecycleRefusal> {
    #[cfg(test)]
    let queued = TEST_INVENTORIES.with(|queued| {
        let mut queued = queued.borrow_mut();
        (!queued.is_empty()).then(|| queued.remove(0))
    });
    #[cfg(not(test))]
    let queued: Option<inventory::Inventory> = None;
    let mut inventory = match queued {
        Some(inventory) => inventory,
        None => {
            admissible(config, agent)?;
            let source = read_declaration(config)?;
            let mut inventory = take_inventory_from(config, agent, &source)?;
            replay.judge_binding(&inventory)?;
            if replay.go_on.is_some() {
                replay.elect_tools(&mut inventory.config);
                grant_shell(config, &mut inventory)?;
                grant_shell_con(config, &mut inventory, shell_con::look_up)?;
                inventory = judged_inventory(config, agent, inventory, None)?;
            }
            inventory
        }
    };
    replay.judge_binding(&inventory)?;
    replay.judge_declared(&inventory.config)?;
    replay.bind(&mut inventory);
    Ok(inventory)
}

/// **What a `Seeding` binding carries into the inventory**: the prompt's
/// text, and under the state form the digest and count the enter names the
/// entries' memfd by.
type SeedingBinding<'a> = (Option<&'a str>, Option<&'a weaver_types::SeedEntries>);

/// **The inventory's last judgment, the loop's**: the reader and the room's
/// inventory are judged before it, for every verb alike. Where the verb is
/// `seed`, the binding becomes `Seeding` first, so `judge_loop` passes it and
/// nothing of the loop folder is judged, the agent's folder beside the base,
/// its ancestors and `loop/` included (Spec section 4, step 2, the exception
/// named for `seed`): the `Seeding` run stands no loop and reads none, and an
/// agent with none laid seeds while its load still refuses naming `loop`.
fn judged_inventory(
    config: &ServiceConfig,
    agent: &AgentName,
    mut inventory: inventory::Inventory,
    seeding: Option<SeedingBinding<'_>>,
) -> Result<inventory::Inventory, LifecycleRefusal> {
    if let Some((prompt, entries)) = seeding {
        prompt_seed::seeding_inventory(&mut inventory, prompt, entries);
    }
    judge_loop(config, agent, &mut inventory)?;
    judge_laid_schema(config, &mut inventory)?;
    // **A serving load hands every channel's conversation on the enter**
    // (Spec section 4, a channel's conversation), read under the run lock
    // where the load takes it: a file that does not judge refuses
    // `ConfigInvalid` naming `conversations`.
    if matches!(
        inventory.binding,
        weaver_types::EnterBinding::Serving { .. }
    ) {
        inventory.conversations = conversations::read(config.territory_fd()?, config.access_gid)?;
    }
    Ok(inventory)
}

/// **The schema's judgment, the inventory's last** (Spec section 4, the
/// inventory): under a serving or `Seeding` binding the declaration names a
/// schema, `schema.toml` stands beneath the territory and judges, its
/// sha256 is the declared one and the floor's grammar takes it, each
/// failure but the file's own refusing `ConfigInvalid` naming
/// `state-schema`. A diagnostic binding names none, opens nothing and
/// keeps the default election. Nothing is cached between verbs.
fn judge_laid_schema(
    config: &ServiceConfig,
    inventory: &mut inventory::Inventory,
) -> Result<(), LifecycleRefusal> {
    if matches!(inventory.binding, weaver_types::EnterBinding::Diagnostic) {
        return Ok(());
    }
    let territory = config.territory_fd()?;
    let (bytes, file) = schema_lay::judge_schema(
        territory,
        config.access_gid,
        inventory.config.state_schema.as_ref(),
    )?;
    inventory.schema = Some(file);
    inventory.schema_bytes = Some(bytes);
    Ok(())
}

/// **The loops admin finds laid, judged by `validate` and `load`**, per Spec
/// section 4 (several loops, by name): under a serving binding the agent's
/// own folder beside the config base is looked in for `loop/`, and where it
/// stands in its shape the enter carries every laid loop, by name with its
/// path, digest and cap, and names in `wires` the one the run composes with
/// until the loop's routing lands: `default` where it is laid, else the
/// first by name. **Every serving agent runs a Python loop**, so where the
/// folder or `loop/` does not stand, or it holds no loop, the binding refuses
/// `ConfigInvalid` naming `loop`, said on standard error, and no run starts.
/// A piece out of its shape refuses `BoundaryUnverified`, said on standard
/// error. A diagnostic binding looks at nothing and carries none.
fn judge_loop(
    config: &ServiceConfig,
    agent: &AgentName,
    inventory: &mut inventory::Inventory,
) -> Result<(), LifecycleRefusal> {
    if !matches!(
        inventory.binding,
        weaver_types::EnterBinding::Serving { .. }
    ) {
        return Ok(());
    }
    let Some(folder) = loop_folder::agent_folder(&config.root, &agent.0) else {
        diag!(
            "weaver-admin: the agent's root {} has no folder two levels above it",
            config.root.display()
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    };
    // The folder's own ancestors are judged as the territory's are, where
    // the folder stands: none held or writable by another principal.
    if std::fs::symlink_metadata(&folder).is_ok() {
        judge_ancestors(&folder, &[nix::unistd::geteuid().as_raw(), 0])?;
    }
    let group = nix::unistd::Group::from_name(&inventory.identity)
        .ok()
        .flatten()
        .ok_or_else(|| {
            diag!(
                "weaver-admin: the agent's group {} does not resolve",
                inventory.identity
            );
            LifecycleRefusal::BoundaryUnverified
        })?;
    let judged =
        loop_folder::judge_laid(&folder, nix::unistd::geteuid().as_raw(), group.gid.as_raw())
            .map_err(|why| {
                diag!("weaver-admin: {why}");
                LifecycleRefusal::BoundaryUnverified
            })?
            .unwrap_or_default();
    let Some(composed) = judged
        .iter()
        .find(|one| one.name == weaver_types::laid_loop::DEFAULT_NAME)
        .or_else(|| judged.first())
    else {
        diag!(
            "weaver-admin: config invalid: no loop is laid in {}, and a serving agent runs one",
            folder.join("loop").display()
        );
        return Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("loop".into())),
        });
    };
    inventory.wires = Some(composed.election.clone());
    inventory.loops = judged.iter().map(loop_folder::Judged::laid_loop).collect();
    Ok(())
}

/// **The shell's grant, built at the inventory where the declaration elects
/// `sh`** (#29, Spec section 4): the root's `shell-binary` required, then
/// judged by `shell::judge`, and the grant names the judged binary and the
/// run directory's `commands/`, the gate reading no root of this crate's, and
/// carries the declaration's `tool-answer-bytes` as resolved. A
/// missing key refuses `ConfigInvalid` with no field, as every root value
/// that fails to read does (section 9). A judgment that fails refuses
/// `BoundaryUnverified`, said on standard error, nothing repaired.
fn grant_shell(
    config: &ServiceConfig,
    inventory: &mut inventory::Inventory,
) -> Result<(), LifecycleRefusal> {
    let elected = inventory
        .config
        .tool_set
        .iter()
        .any(|tool| tool.0 == weaver_types::SHELL_TOOL);
    let Some((judged, grant)) = shell_grant(
        elected,
        config.shell_binary.as_deref(),
        &config.run_directory(),
        nix::unistd::geteuid().as_raw(),
        inventory.config.resolved_tool_answer_bytes(),
    )?
    else {
        return Ok(());
    };
    if let weaver_types::EnterBinding::Serving { shell, .. } = &mut inventory.binding {
        *shell = Some(grant);
    }
    inventory.shell = Some(judged);
    Ok(())
}

/// **shell-con's grant, built at the inventory where `tool-set` elects
/// `run_python` or `write_file`** (Spec sections 4 and 9,
/// `weaver-gate-shell-con-contract` sections 6 and 9): the two keys judged and
/// of their one shape, the tree's manifest digested, the account
/// `weaver-<agent>-shellcon` judged, and the store `shell-con/` judged on its
/// descriptor beneath the territory's. Every failure refuses, nothing is
/// repaired, and the grant goes on a serving binding.
fn grant_shell_con(
    config: &ServiceConfig,
    inventory: &mut inventory::Inventory,
    look_up: impl Fn(&str) -> (Option<shell_con::Found>, Option<u32>),
) -> Result<(), LifecycleRefusal> {
    let tools = shell_con::elected(&inventory.config.tool_set);
    if tools.is_empty() {
        return Ok(());
    }
    // Before the keys: an agent of the earlier layout holds none under these
    // names, and its refusal is to name the folder. A territory that was not
    // opened is refused below, where the folder is judged.
    if let Some(territory) = &config.territory_fd {
        shell_con::judge_layout(std::os::fd::AsFd::as_fd(territory)).map_err(|why| {
            diag!("boundary unverified: {}/{why}", config.territory.display());
            LifecycleRefusal::BoundaryUnverified
        })?;
    }
    let owner = nix::unistd::geteuid().as_raw();
    let run_python = tools
        .iter()
        .any(|tool| tool.0 == weaver_types::RUN_PYTHON_TOOL);
    let (binary, interpreter) = shell_con::judge_keys(
        config.shell_con_binary.as_deref(),
        config.python_interpreter.as_deref(),
        run_python,
        owner,
    )?;
    let python = match interpreter {
        Some(interpreter) => Some(shell_con::JudgedPython {
            interpreter,
            tree_sha256: shell_con::manifest_digest(&binary, owner)?,
        }),
        None => None,
    };
    // **shell-con's ids are its own** (Spec section 9): none of the
    // agent's, whose uid is the gate's peer and whose own group holds
    // `shell-con/cgroup.kill`, nor the member's, whose uid owns the room.
    let (agent, agent_group) = look_up(&inventory.identity);
    let Some(agent) = agent
        .zip(agent_group)
        .map(|(found, gid)| shell_con::Account {
            uid: found.uid,
            gid,
        })
    else {
        diag!(
            "boundary unverified: the agent's account {} or its own group does not resolve",
            inventory.identity
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    };
    let member = shell_con::Account {
        uid: inventory.member_account.uid,
        gid: inventory.member_account.gid,
    };
    let name = shell_con::account_name(&inventory.identity);
    let (found, group) = look_up(&name);
    let account = shell_con::judge_account(
        &name,
        found,
        group,
        &[("the agent", agent), ("the state member", member)],
    )
    .map_err(|why| {
        diag!("boundary unverified: {why}");
        LifecycleRefusal::BoundaryUnverified
    })?;
    let store = shell_con::judge_store(config.territory_fd()?, account).map_err(|why| {
        diag!(
            "boundary unverified: shell-con's store {}/{} {why}",
            config.territory.display(),
            shell_con::FOLDER
        );
        LifecycleRefusal::BoundaryUnverified
    })?;
    let judged = shell_con::Judged {
        binary,
        python,
        account,
        store: std::sync::Arc::new(store),
    };
    let declared = inventory.config.shell_con.as_ref();
    let bounds = weaver_types::ShellConBounds::resolve(declared);
    let limits = weaver_types::ShellConBounds::resolve_python(declared);
    if let weaver_types::EnterBinding::Serving { shell_con, .. } = &mut inventory.binding {
        *shell_con = Some(shell_con::grant(
            tools,
            &config.run_directory(),
            &judged,
            &bounds,
            &limits,
            inventory.config.resolved_tool_answer_bytes(),
        ));
    }
    inventory.shell_con = Some(judged);
    Ok(())
}

/// **shell-con the start step lays and stands**: the judged shell-con where
/// the run raises a gate that holds its grant, a serving load, and `None`
/// otherwise. A `Seeding` run raises no gate, so nothing would dial the
/// shell-con, and it lays none of shell-con's parts (Spec section 6).
fn stood_shell_con(
    inventory: &inventory::Inventory,
) -> Option<(&shell_con::Judged, &weaver_types::ShellConGrant)> {
    match &inventory.binding {
        weaver_types::EnterBinding::Serving {
            shell_con: Some(grant),
            ..
        } => inventory.shell_con.as_ref().map(|judged| (judged, grant)),
        _ => None,
    }
}

/// **Who the agent's cgroup's delegated files go to** (Spec 6.1): the agent's
/// account, and shell-con's where [`stood_shell_con`] stands one, with the
/// limit on its memory.
fn layout_owners(account: &AgentAccount, inventory: &inventory::Inventory) -> containment::Owners {
    containment::Owners {
        uid: account.uid,
        gid: account.gid,
        shell_con: stood_shell_con(inventory).map(|(judged, _)| containment::ShellConOwner {
            uid: judged.account.uid,
            gid: judged.account.gid,
            memory_bytes: weaver_types::ShellConBounds::resolve(
                inventory.config.shell_con.as_ref(),
            )
            .memory_bytes,
        }),
    }
}

/// **shell-con's socket folder, laid empty at a load that stands the
/// shell-con** (Spec section 6, step 1), shell-con's and the agent's own
/// group's; a load that stands none lays none.
fn lay_shell_con_socket_folder(
    config: &ServiceConfig,
    inventory: &inventory::Inventory,
    agent_gid: u32,
) -> Result<(), LifecycleRefusal> {
    let Some((judged, _)) = stood_shell_con(inventory) else {
        return Ok(());
    };
    let refuse = |why: String| {
        diag!("weaver-admin: shell-con's socket folder: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    shell_con::lay_socket_folder(&config.run_directory(), judged.account.uid, agent_gid)
        .map_err(refuse)?;
    // **Every list a save point names is kept** (Spec section 4), since
    // `restore` can name any line of the manifest.
    let lines = manifest_lines(config)?;
    let lists = lines
        .iter()
        .filter_map(|line| line.stamp.files.as_deref())
        .collect();
    shell_con::write_keep(&config.run_directory(), &lists, judged.account.gid).map_err(refuse)
}

/// The manifest's lines, as the published room left them.
fn manifest_lines(
    config: &ServiceConfig,
) -> Result<Vec<save_points::ManifestLine>, LifecycleRefusal> {
    // #118: a test-only hook, kept beside the production code it observes:
    // the manifest's owner a test's publication wrote it as.
    #[cfg(test)]
    if let Some((_, owner)) = TEST_PUBLICATION.with(std::cell::Cell::get) {
        return save_points::read_manifest(config.save_points_fd()?, owner);
    }
    save_points::read_manifest(config.save_points_fd()?, save_points::ROOT)
}

/// **shell-con stood** (Spec section 6, its four parts), where
/// [`stood_shell_con`] stands one: the fork into `shell-con/serve/` with the
/// namespace, the credentials and the vector, then the wait for its line.
/// Answers whether a shell-con was forked. Every refusal is
/// `BoundaryUnverified`, said in `admin.log`; one past the fork first kills
/// shell-con's cgroup.
fn stand_shell_con(
    config: &ServiceConfig,
    verb: &'static str,
    inventory: &inventory::Inventory,
    agent_cgroup: &str,
    account: &AgentAccount,
) -> Result<bool, LifecycleRefusal> {
    use std::os::fd::{AsFd, AsRawFd};
    let Some((judged, grant)) = stood_shell_con(inventory) else {
        return Ok(false);
    };
    let refuse = |why: String| {
        diag!("weaver-admin: shell-con: {why}");
        record(config, verb, &format!("refused: shell-con: {why}"));
        LifecycleRefusal::BoundaryUnverified
    };
    let bounds = weaver_types::ShellConBounds::resolve(inventory.config.shell_con.as_ref());
    let shell_con_cgroup = containment::Cgroup::open(agent_cgroup)
        .and_then(|agent| agent.child(containment::SHELL_CON))
        .map_err(|why| refuse(format!("its cgroup does not open: {why}")))?;
    let placement = shell_con_cgroup
        .child(containment::SHELL_CON_SERVE)
        .and_then(|serve| serve.procs_for_placement())
        .map_err(|why| refuse(format!("its serve/ does not open: {why}")))?;
    let sockets =
        shell_con::spawn::open_sockets(&config.run_directory(), judged.account.uid, account.gid)
            .map_err(|why| refuse(format!("its socket folder {why}")))?;
    // **A refused `shell-con.log` leaves shell-con standing with standard
    // error at `/dev/null`**, the refusal named (Spec section 8).
    let log = match start::open_log(&config.shell_con_log(), Some(config.file_owner())) {
        Ok(log) => std::process::Stdio::from(log),
        Err(refused) => {
            diag!("weaver-admin: shell-con's shell-con.log is not opened: {refused}");
            std::process::Stdio::null()
        }
    };
    let store = shell_con::spawn::clone_store(judged.store.as_fd())
        .map_err(|why| refuse(format!("its store {why}")))?;
    let mut child = shell_con::spawn::spawn(shell_con::spawn::ShellConStart {
        binary: &judged.binary,
        vector: shell_con::stand::vector(grant, account.uid, bounds.store_bytes),
        uid: judged.account.uid,
        gid: judged.account.gid,
        placement: placement.as_raw_fd(),
        namespace: shell_con::spawn::Namespace::new(
            sockets.as_fd(),
            &bounds,
            judged.account.uid,
            judged.account.gid,
        ),
        store,
        log,
    })
    .map_err(&refuse)?;
    drop(placement);
    drop(sockets);
    let readiness = shell_con::spawn::wait_ready(&mut child, shell_con::stand::READINESS);
    if readiness == shell_con::stand::Readiness::Ready {
        record(
            config,
            verb,
            &format!("shell-con stands, pid {}", child.id()),
        );
        return Ok(true);
    }
    // **Either way the start step kills shell-con's cgroup** (Spec section
    // 6, item 4), and the load rolls back.
    let _ = shell_con_cgroup.kill();
    Err(refuse(shell_con::stand::said(&readiness)))
}

/// [`grant_shell`]'s judgment, of the values alone: `None` where the shell is
/// not elected, the judged busybox and the grant where it is.
fn shell_grant(
    elected: bool,
    shell_binary: Option<&std::path::Path>,
    run_directory: &std::path::Path,
    owner: u32,
    answer_bytes: u64,
) -> Result<Option<(shell::Judged, weaver_types::ShellGrant)>, LifecycleRefusal> {
    if !elected {
        return Ok(None);
    }
    let Some(binary) = shell_binary else {
        diag!(
            "weaver-admin: the declaration elects sh, and the service configuration has no shell-binary"
        );
        return Err(LifecycleRefusal::ConfigInvalid { field: None });
    };
    let judged = shell::judge(binary, owner).map_err(|why| {
        diag!("weaver-admin: shell-binary: {why}");
        LifecycleRefusal::BoundaryUnverified
    })?;
    let grant = weaver_types::ShellGrant {
        binary: judged.binary.clone(),
        commands: run_directory.join(shell::COMMANDS),
        answer_bytes,
    };
    Ok(Some((judged, grant)))
}

/// **The inventory a verb that starts nothing derives**, `restore`'s
/// (Codex on #94, at 9fa18b4): the name admitted and the declaration read,
/// and no loop judgment; `take_inventory` adds that judgment for the verbs
/// that start a run. The publication reads no declaration and takes no
/// inventory.
fn room_inventory(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<inventory::Inventory, LifecycleRefusal> {
    admissible(config, agent)?;
    let source = read_declaration(config)?;
    let inventory = take_inventory_from(config, agent, &source)?;
    // **Every inventory that reads a declaration electing `sh` carries its
    // grant** (#29): built here, so no path that takes an inventory, a
    // verb that starts nothing among them, holds a serving binding electing
    // the shell with no grant.
    let mut inventory = inventory;
    grant_shell(config, &mut inventory)?;
    grant_shell_con(config, &mut inventory, shell_con::look_up)?;
    Ok(inventory)
}

/// The inventory from the declaration's text, before the shell's grant.
fn take_inventory_from(
    config: &ServiceConfig,
    agent: &AgentName,
    source: &str,
) -> Result<inventory::Inventory, LifecycleRefusal> {
    let boundary = inventory_boundary(config, agent)?;
    inventory::take_inventory(agent, source, &boundary)
}

/// **The agent's own principal** for the routes' check
/// (`state-management-spec-15` VB-ROUTE): its uid and every group its worker
/// can hold, from the sources [`agent_gids`] reads, so a route naming any of
/// them refuses. An account that does not resolve refuses
/// `BoundaryUnverified`, as the boundary does, and so does a group lookup
/// that fails: [`agent_gids`] drops a failed source, the narrower set that
/// refuses more in the denial walk, but a narrower set here admits a route
/// naming a group the lookup missed ([`principal_gids`]).
pub(crate) fn agent_principal(
    agent: &AgentName,
) -> Result<prompt_seed::AgentPrincipal, LifecycleRefusal> {
    #[cfg(test)]
    if let Some(principal) = TEST_PRINCIPAL.with(|principal| principal.borrow().clone()) {
        return Ok(principal);
    }
    let user = nix::unistd::User::from_name(&inventory::identity_for(agent))
        .ok()
        .flatten()
        .ok_or(LifecycleRefusal::BoundaryUnverified)?;
    let named = nix::unistd::Group::from_name(&user.name)
        .map(|group| group.map(|group| group.gid.as_raw()))
        .map_err(drop);
    let supplementary = std::ffi::CString::new(user.name.as_str())
        .map_err(drop)
        .and_then(|name| nix::unistd::getgrouplist(&name, user.gid).map_err(drop))
        .map(|groups| groups.into_iter().map(|gid| gid.as_raw()).collect());
    let gids = principal_gids(user.gid.as_raw(), named, supplementary).ok_or_else(|| {
        diag!(
            "weaver-admin: the agent's groups did not read whole, so the routes' check of its own principal cannot be judged"
        );
        LifecycleRefusal::BoundaryUnverified
    })?;
    Ok(prompt_seed::AgentPrincipal {
        uid: user.uid.as_raw(),
        gids,
    })
}

/// **The agent's groups for the routes' check, or none where a source
/// failed**: the three sources [`agent_gids`] joins, but a failed lookup
/// answers no set rather than a narrower one, since the check refuses a route
/// only by a group it holds. A group named for the identity that does not
/// exist is no failure.
fn principal_gids(
    primary: u32,
    named: Result<Option<u32>, ()>,
    supplementary: Result<Vec<u32>, ()>,
) -> Option<Vec<u32>> {
    Some(merge_gids(primary, named.ok()?, &supplementary.ok()?))
}

/// Host facts shared by legacy and replacement authoring inventory.
fn inventory_boundary(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<inventory::Boundary, LifecycleRefusal> {
    let identity = inventory::identity_for(agent);
    // The home comes from the account database rather than from a constructed
    // path: an operator who placed the agent elsewhere would otherwise have
    // the boundary checked against a directory that is not the agent's.
    let user = nix::unistd::User::from_name(&identity)
        .ok()
        .flatten()
        .ok_or(LifecycleRefusal::BoundaryUnverified)?;
    let boundary = inventory::Boundary {
        agent_uid: user.uid.as_raw(),
        // Custody of the territory is held by this invocation under root,
        // the role's principal.
        admin_uid: nix::unistd::getuid().as_raw(),
        // **Every gid the worker will actually hold, not the passwd primary
        // alone.** The unit sets `Group={identity}`, so the running egid is
        // `weaver-<agent>` whatever passwd says - and where the operator
        // provisioned a shared primary group, which is the case the mode's
        // own justification cites, the two disagree. A denial walk reading
        // only passwd would pass a territory at `root:weaver-<agent>` mode
        // `0710` that the worker can traverse into and rewrite the save
        // points and the room admin holds custody of.
        //
        // Over-approximated on purpose: this asks what the agent could reach,
        // so a gid too many refuses a boundary that might have held, and a
        // gid too few admits one that does not.
        agent_gids: agent_gids(&user),
        home: user.dir.clone(),
        territory: config.territory.clone(),
        // The box fact the store rule reads, per Spec section 4: the member's
        // binary beside the worker's.
        member_binary: config
            .worker
            .parent()
            .map(|directory| directory.join("weaver-state"))
            // A binary and not a path: a directory or an unexecutable file
            // under that name would pass an existence look and fail at the
            // spawn, the leg then down under a declaration that never
            // declined it, which is the #381 class this rule exists to
            // refuse at the inventory.
            .filter(|binary| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::metadata(binary)
                    .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
            }),
        // **The member's own account, looked up from the derived name.** It
        // is read here rather than constructed, for the reason the home is:
        // the uid the spawn drops to and the uid that owns the territory are
        // the account database's fact and not this crate's. An absent account is a box
        // the provisioning has not finished, which section 4 refuses for
        // every agent.
        member_account: nix::unistd::User::from_name(&inventory::member_identity_for(agent))
            .ok()
            .flatten()
            .map(|user| inventory::MemberAccount {
                uid: user.uid.as_raw(),
                gid: user.gid.as_raw(),
            }),
        member_group: nix::unistd::Group::from_name(&inventory::member_identity_for(agent))
            .ok()
            .flatten()
            .map(|group| group.gid.as_raw()),
    };
    Ok(boundary)
}

/// Every gid the worker may run under: the group the unit sets, the passwd
/// primary, and the supplementary memberships the user holds.
///
/// `unreachable_peer` reads `Group::from_name(identity)` for the same
/// boundary, and the denial walk follows it rather than reading passwd alone.
///
/// conforms: admin-boundary-reads-every-gid-the-worker-holds
fn agent_gids(user: &nix::unistd::User) -> Vec<u32> {
    // The gid `--property=Group={identity}` gives the unit, which is what the
    // worker's egid actually is.
    let named = match nix::unistd::Group::from_name(&user.name) {
        Ok(Some(group)) => Some(group.gid.as_raw()),
        // A lookup that failed leaves the primary and the supplementary set,
        // which is the narrower answer and so the one that refuses more.
        _ => None,
    };
    // And whatever else the user is a member of, a supplementary group being
    // reachable by the running process too.
    let supplementary: Vec<u32> = std::ffi::CString::new(user.name.as_str())
        .ok()
        .and_then(|name| nix::unistd::getgrouplist(&name, user.gid).ok())
        .map(|groups| groups.into_iter().map(|gid| gid.as_raw()).collect())
        .unwrap_or_default();
    merge_gids(user.gid.as_raw(), named, &supplementary)
}

/// The three sources joined, deduped, with the passwd primary first.
///
/// **Separate from the host lookups so the join is watched.** The failure the
/// denial walk cannot survive is a gid dropped on the floor, and that is a
/// property of this merge rather than of `getgrnam_r`. Reading the host
/// inside the same function would have made any watch on it vacuous wherever
/// no agent is provisioned, which is this box and CI both.
fn merge_gids(primary: u32, named: Option<u32>, supplementary: &[u32]) -> Vec<u32> {
    let mut gids = vec![primary];
    for gid in named.into_iter().chain(supplementary.iter().copied()) {
        if !gids.contains(&gid) {
            gids.push(gid);
        }
    }
    gids
}

#[cfg(test)]
mod gid_tests;

/// The observation's bound, per Spec section 3: five seconds from the
/// `Observe`, after the dial's bound, which covers only the connect.
const OBSERVE_BOUND: std::time::Duration = std::time::Duration::from_secs(5);

/// The leave's own bound where the agent saves no files ([`leave_bound`] is
/// the agent's), per Spec section 3: 150 seconds from the
/// directive, past the harness's 120 for the save point's answer leg (the
/// operator's ruling of 2026-10-08 on #1) and its two-second legs, so admin
/// never gives up on a save point the harness is still waiting for. The
/// floor's `leave_bound_ms`, which the coordinator loop's shared deadline reads.
const LEAVE_BOUND: std::time::Duration =
    std::time::Duration::from_millis(weaver_types::leave_bound_ms(false));

/// The stop's bound, per Spec section 3: sixty seconds from the directive.
const STOP_BOUND: std::time::Duration = std::time::Duration::from_secs(60);

/// What an observation of a held run found, per Spec section 3. **Silence is
/// not evidence**: only `Unloaded` or no listener at all says no run entered.
enum Observation {
    State(weaver_types::AgentState, WorkerSaid),
    /// The worker answered `InTransition`: a leave is pending
    /// (`weaver-types-Spec` section 3.1).
    InTransition,
    /// No worker listens: no name bound, or the connection refused, through
    /// the dial's whole bound.
    NoListener,
    /// A worker accepted, or the backlog was full, and nothing answered
    /// inside the bounds: a busy run, never a stranded one.
    Silent,
}

// #118: a test-only hook, kept beside the production code it observes: the
// worker uid a test's dial expects where no account resolves, set to a uid
// the suite's stand-in listener is not, to stand a wrong peer.
#[cfg(test)]
thread_local! {
    static TEST_WORKER_UID: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// **Test-only: the inventories the next takes answer, in order**, in
    /// place of reading the agent's root, so a test drives a verb past its
    /// inventory on a scratch root, whose accounts the box does not hold.
    /// Empty, every take reads the root.
    pub(crate) static TEST_INVENTORIES: std::cell::RefCell<Vec<inventory::Inventory>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// **Test-only: the agent's principal**, answered in place of the
    /// account lookup where set.
    pub(crate) static TEST_PRINCIPAL: std::cell::RefCell<Option<prompt_seed::AgentPrincipal>> =
        const { std::cell::RefCell::new(None) };
    /// **Test-only: the load stands**, answering `Ok` at once where set, so
    /// a test reads what a verb does once its run stood.
    pub(crate) static TEST_LOAD_STANDS: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// **The coordination socket dialed, its peer judged the agent's worker**
/// (#98, #140; Spec section 7): the expected uid is the worker account's,
/// resolved by name as the start step resolves it, and the listening process
/// must hold the run lock in the agent's run directory. An account that does not resolve
/// stands no worker, and the dial is refused as one nothing could answer.
fn dial_worker(config: &ServiceConfig) -> Result<channel::Coordination, channel::ChannelFault> {
    let worker_uid = worker_uid(config)?;
    channel::dial(
        &config.coordination_socket(),
        worker_uid,
        &config.run_directory(),
    )
}

fn worker_uid(config: &ServiceConfig) -> Result<u32, channel::ChannelFault> {
    let identity = inventory::identity_for(&AgentName(config.agent.clone()));
    let worker_uid = match nix::unistd::User::from_name(&identity).ok().flatten() {
        Some(worker) => worker.uid.as_raw(),
        // #118: a test-only hook, kept beside the production code it observes:
        // the suite's stand-in workers listen under its own uid, no
        // `weaver-<agent>` account standing on a test box.
        #[cfg(test)]
        None => TEST_WORKER_UID
            .with(std::cell::Cell::get)
            .unwrap_or_else(|| nix::unistd::getuid().as_raw()),
        #[cfg(not(test))]
        None => {
            diag!(
                "weaver-admin: the worker account {identity} does not resolve, so the coordination socket is not dialed"
            );
            return Err(channel::ChannelFault::NotDialable);
        }
    };
    Ok(worker_uid)
}

/// **Observes the run through the harness's own word**, per Spec section 3
/// and `weaver-admin-coordinator-contract` section 3, within the dial's bound and
/// the observation's.
fn observe(config: &ServiceConfig) -> Result<Observation, LifecycleRefusal> {
    let mut coordination = match dial_worker(config) {
        Ok(coordination) => coordination,
        Err(channel::ChannelFault::NoListener) => return Ok(Observation::NoListener),
        // **A listener that is not the worker is no observation** (#98): its
        // word is not taken, and the verb refuses rather than reading the
        // run as silent.
        Err(channel::ChannelFault::WrongPeer { .. }) => {
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
        Err(_) => return Ok(Observation::Silent),
    };
    let ordinal = coordination.next_ordinal();
    if coordination
        .send_directive(ordinal, LifecycleDirective::Observe)
        .is_err()
    {
        return Ok(Observation::Silent);
    }
    match coordination.recv_within(OBSERVE_BOUND) {
        Ok(answer) => match answer.payload {
            weaver_types::Payload::Answer(LifecycleAnswer::State {
                state,
                load,
                replay,
                changes,
                fork,
                ..
            }) => Ok(Observation::State(
                state,
                WorkerSaid {
                    load,
                    replay,
                    changes,
                    fork,
                },
            )),
            // The harness's answer while a leave is pending, not a state.
            weaver_types::Payload::Answer(LifecycleAnswer::InTransition { .. }) => {
                Ok(Observation::InTransition)
            }
            weaver_types::Payload::Refusal(refusal) => Err(refusal),
            _ => Err(LifecycleRefusal::Malformed),
        },
        Err(_) => Ok(Observation::Silent),
    }
}

/// **What admin sees with the invocation lock its own** (`weaver-admin-Spec`
/// 3.0, the verb table; `verb_table`'s `Seen`): the run lock first, then,
/// where it is held, the worker's word to `Observe`. Answers beside it what
/// the worker said of its run, for `show`'s rung (i). A worker
/// that refuses the observation is the caller's to read: `show` answers the
/// refusal, `unload` reads it as silence.
fn see_run(config: &ServiceConfig) -> Result<(verb_table::Seen, WorkerSaid), LifecycleRefusal> {
    use verb_table::Seen;
    if !start::run_lock_held(&config.run_directory())? {
        return Ok((Seen::RunLockFree, WorkerSaid::default()));
    }
    let (worker, said) = worker_seen(observe(config)?);
    Ok((Seen::RunLockHeld(worker), said))
}

/// What a worker said of its run beside the agent's state: the load's facts,
/// where a replay or a fork stands, and how far behind the drive is.
#[derive(Debug, Default)]
struct WorkerSaid {
    load: Option<Box<weaver_types::LoadFacts>>,
    replay: Option<Box<weaver_types::replay_stream::ReplayStanding>>,
    changes: Option<Box<weaver_types::ChangesWaiting>>,
    fork: Option<Box<weaver_types::replay_stream::ForkStanding>>,
}

/// The worker's word as `verb_table` reads it, with what it said of its run.
fn worker_seen(observation: Observation) -> (verb_table::WorkerSeen, WorkerSaid) {
    use verb_table::WorkerSeen;
    match observation {
        Observation::State(weaver_types::AgentState::Idle, said) => (WorkerSeen::Idle, said),
        Observation::State(weaver_types::AgentState::Active, said) => (WorkerSeen::Active, said),
        // A worker answering that nothing is resident: a run never entered.
        Observation::State(
            weaver_types::AgentState::Unloaded | weaver_types::AgentState::Absent,
            _,
        ) => (WorkerSeen::Unloaded, WorkerSaid::default()),
        Observation::InTransition => (WorkerSeen::InTransition, WorkerSaid::default()),
        Observation::NoListener => (WorkerSeen::NoSocket, WorkerSaid::default()),
        Observation::Silent => (WorkerSeen::Silent, WorkerSaid::default()),
    }
}

/// What a load has stood up, for its rollback: the run lock it took, whether
/// it forked any constituent, and whether the enter reached the worker.
#[derive(Default)]
struct Standing {
    run_lock: Option<start::RunLock>,
    forked: bool,
    entered: bool,
    sink_opened: bool,
    /// The marker as it stood before this load wrote it open, once it did:
    /// restored by the rollback, per Spec section 4.
    marker_before: Option<Option<save_points::Marker>>,
    /// The run this load opened the marker for, which the rollback leaves
    /// the marker open on where the entered run did not leave.
    run_reference: Option<String>,
    /// The run writes no marker, so no rollback leaves one open on it.
    unmarked: bool,
    /// The run this load made the agent's cgroup for, once made: the
    /// rollback always ends that cgroup, whatever the marker says (6.1).
    cgroup_run: Option<String>,
    /// **The `prompt` of the save point a tables-form run restores**, as its
    /// manifest line holds it, which the run's own line keeps
    /// (`weaver-admin-operator-contract` section 8.18, step 6).
    restored_prompt: Option<save_points::LinePrompt>,
}

/// **`load` keeps one promise**, per Spec section 3 and the operator's ruling
/// of 2026-10-03 on #72: a run started by this load, or a refusal with nothing
/// changed. A held run lock refuses `AgentRunning`, or `Unanswered` where the
/// worker is silent, and a load never ends an existing run.
fn load(config: &ServiceConfig, agent: &AgentName) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::Load)?;
    let mut standing = Standing::default();
    match run_load(config, agent, &mut standing, None, &mut None) {
        Ok(()) => Ok(LifecycleAnswer::State {
            plan: None,
            state: weaver_types::AgentState::Idle,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
            fork: None,
        }),
        Err(refusal) => {
            let (account, contained) = roll_back(config, &mut standing);
            if !account.is_empty() {
                record(config, "load", &format!("rolled back: {account}"));
            }
            // **A rollback's run end that refuses is the load's answer** (6.1,
            // the run end's failures, a rollback's included): the operator
            // reads that the agent's cgroup still holds processes, or could
            // not be removed, rather than the load's first refusal.
            Err(contained.err().unwrap_or(refusal))
        }
    }
}

/// The load's order, per Spec section 3: the run lock taken by this
/// invocation before anything forks, then the inventory, the record's intake
/// (section 5), the runtime directory, the member and the worker, each child inheriting the
/// run lock's description, then the dial and the enter under its bound.
///
/// **`seeding` names the prompt of `seed`'s run** (Spec section 4, the prompt
/// and the save points, steps 3 to 5): the same order under the `Seeding`
/// binding, the room recovered first as the load recovers it, then the copy
/// laid in `prompts/` (`laid` set once it stands), no save point selected and
/// no lineage carried, no gate door, no commands directory and no loop.
fn run_load(
    config: &ServiceConfig,
    agent: &AgentName,
    standing: &mut Standing,
    seeding: Option<&Seeding<'_>>,
    laid: &mut Option<(String, u64)>,
) -> Result<(), LifecycleRefusal> {
    let stands = seeding.map_or(Stands::Load, Stands::Seeding);
    run_load_of(config, agent, standing, stands, laid)
}

/// **What a start step stands**: the declared load, an install's `Seeding`
/// run, or a replay from a page.
#[derive(Clone, Copy)]
enum Stands<'a> {
    Load,
    Seeding(&'a Seeding<'a>),
    /// **A replay leaves the agent as it was** (Spec section 4.2): no save
    /// point is published, no marker and no `conversations` is written. One
    /// alone stands no state member, selects no save point and lays no gate
    /// door. One that plays on does the three as a load does.
    Replay(&'a replay::Replay),
}

/// [`run_load`] for each of the three.
fn run_load_of(
    config: &ServiceConfig,
    agent: &AgentName,
    standing: &mut Standing,
    stands: Stands<'_>,
    laid: &mut Option<(String, u64)>,
) -> Result<(), LifecycleRefusal> {
    let (seeding, replay) = match stands {
        Stands::Load => (None, None),
        Stands::Seeding(seeding) => (Some(seeding), None),
        Stands::Replay(replay) => (None, Some(replay)),
    };
    #[cfg(test)]
    if TEST_LOAD_STANDS.with(std::cell::Cell::get) {
        return Ok(());
    }
    let verb = match stands {
        Stands::Load => "load",
        Stands::Seeding(seeding) => seeding.word.spelled(),
        Stands::Replay(_) => "replay",
    };
    let run_directory = config.run_directory();
    // **The marker is read before anything stands, and a marker that does
    // not read refuses the load** (the custody audit's G8): it is the reset
    // the enter carries, and read as absent it would load a run left open
    // without its `NoCleanUnload`. A replay records no reset and reads none.
    let prior_marker = match replay {
        None => read_marker_or_refuse(config)?,
        Some(_) => None,
    };
    let Some(run_lock) = start::take_run_lock(&run_directory)? else {
        // **Any answer, a refusal among them, is a run that stands**: only
        // silence is `Unanswered`, per Spec section 3 and 3.0's verb table.
        let worker = match observe(config) {
            Ok(observation) => worker_seen(observation).0,
            Err(_) => verb_table::WorkerSeen::Active,
        };
        let seen = verb_table::Seen::RunLockHeld(worker);
        // **`seed` refuses `AgentRunning` wherever the run lock is held**
        // (Spec section 4, step 3), and `replay` where `seed` does.
        if seeding.is_some() || replay.is_some() {
            return Err(LifecycleRefusal::AgentRunning);
        }
        return Err(
            match verb_table::act(verb_table::Verb::Load, verb_table::class_of(seen)) {
                verb_table::VerbAction::RefuseUnanswered => LifecycleRefusal::Unanswered,
                _ => LifecycleRefusal::AgentRunning,
            },
        );
    };
    let mut inventory = match replay {
        None => take_inventory_seeding(
            config,
            agent,
            seeding.map(|seeding| (seeding.text, seeding.entries.map(|entries| &entries.named))),
        )?,
        Some(replay) => replay_inventory(config, agent, replay)?,
    };
    // **A diagnostic run writes no marker**, a replay's and a declared one's
    // alike: it serves no turn and saves no state, so a dead run's marker, and
    // the changes that run left, still stand for the next load. Nor does one
    // that plays on, which keeps nothing either.
    let unmarked =
        replay.is_some() || matches!(inventory.binding, weaver_types::EnterBinding::Diagnostic);
    // The run opens the agent's gate and stands its state member.
    let serves = replay.is_none_or(|replay| replay.go_on.is_some());
    standing.unmarked = unmarked;
    // **What is not there yet refuses before anything starts.** A `Seeding`
    // run starts no model, so it asks for none of it.
    if seeding.is_none() {
        judge_models_disk(config, verb)?;
        ready::judge_cards(&inventory.config, &config.driver_folder, &config.bus)?;
    }
    // **The prompt is judged again on the inventory taken under the run
    // lock** (#743, Spec section 4, step 2), before the room is touched or
    // the copy laid: a declaration saved larger since step 2 would carry the
    // enter past one envelope.
    // The tables form's own judgment, the declaration's `routes`, the entries
    // and the checks, again here (`weaver-admin-operator-contract` section
    // 8.18, step 2).
    if let Some(seeding) = seeding {
        match seeding.text {
            Some(text) => prompt_seed::judge_seeding(
                config,
                agent,
                &inventory,
                text,
                seeding.entries,
                seeding.word,
            )?,
            None => tables_install::judge(agent, &inventory, seeding.entries)?,
        }
    }
    // **The publication opens the validate step, under the run lock**, per
    // Spec sections 3 and 6: what an unclean stop left in the room is
    // published now and selectable below.
    // Refused here only where the manifest or the directory refuses, which
    // the selection below would refuse too; a room with nothing to publish
    // is no refusal.
    let tables = seeding.is_some_and(|seeding| seeding.text.is_none());
    let selected = if let Some(replay) = replay {
        replay.select(|digest| select_save_point_of(config, digest))?
    } else if tables {
        Some(select_for_tables(config, agent, verb, standing)?)
    } else if seeding.is_some() {
        // **A `Seeding` run restores nothing** (Spec section 4, step 5): the
        // room is recovered as the load recovers it, and a room left
        // unpublished refuses as at the load, so no recovered save point
        // later outranks the seed's.
        let (_, deferred) = publish_from_room_noting(config, agent, &[])?;
        load_may_select_as(config, verb, deferred)?;
        // **The copy is laid once the room is recovered** (step 4), under
        // both locks.
        if let Some(frame) = seeding.and_then(|seeding| seeding.frame) {
            prompts::lay_copy(
                config.territory_fd()?,
                config.file_owner(),
                &frame.sha256,
                &frame.bytes,
            )?;
            *laid = Some((frame.sha256.clone(), frame.bytes.len() as u64));
        }
        None
    } else {
        let selected = publish_then_select(config, agent)?;
        // **A serving load settles an install's record** (Spec section 4, a
        // channel's conversation): the room is published whole and this
        // load holds the run lock, so nothing an earlier `Seeding` run took
        // can still become a later load's.
        conversations::settle(config);
        selected
    };
    if let Some(selected) = selected.as_ref() {
        record(
            config,
            verb,
            &format!(
                "restoring {} ordinal {} {}",
                selected.line.name,
                selected.line.ordinal,
                line_arrival(&selected.line)
            ),
        );
    }
    if seeding.is_none()
        && let Some(selected) = selected.as_ref()
    {
        say_files_not_laid(config, verb, &inventory.config.tool_set, &selected.line);
    }
    inventory.lineage = selected.as_ref().map(|selected| selected.lineage.clone());
    // **What the last run did not save lands on what is restored** (Spec
    // section 4), unless a `restore` gave it up. A text seed's run starts from
    // nothing, so nothing lands there, nor in a diagnostic run, whose member
    // reads no changes file.
    inventory.land_changes = (seeding.is_none() || tables)
        && !unmarked
        && lands_changes(
            config,
            &inventory.config.tool_set,
            selected.as_ref().map(|selected| &selected.line),
        )?;
    if inventory.land_changes {
        record(
            config,
            verb,
            "landing the changes the last run did not save",
        );
    }
    // **The record's intake is opened before anything forks** (Spec
    // section 5): no run starts without its custodian, the service.
    let sink = sink::open(agent)?;
    standing.sink_opened = true;
    let account = AgentAccount::resolve(&inventory.identity)?;
    start::prepare_runtime_directory(
        &config.coordination_root,
        &agent.0,
        account.uid,
        account.gid,
    )?;
    // **The gate's door is laid before any fork** (Spec section 6), as root,
    // grouped to the gate group the gate connector holds in place of the
    // agent's own group. A `Seeding` run and a replay alone raise no gate and
    // lay none.
    if seeding.is_none() && serves {
        start::prepare_gate_door(&config.run_directory(), &account)?;
    }
    let worker_log = start::open_log(&config.worker_log(), Some(config.file_owner()))
        .map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    // **An install's `Seeding` run empties the channels' conversations
    // directly before it stands** (Spec section 4, a channel's conversation),
    // every judgment and the selection passed: from here a save point the
    // run takes may become the next load's, published at its leave or
    // recovered later whatever the act answers, and its routes may number
    // the channels otherwise. A file that will not go refuses with no run
    // stood. A refusal before this point keeps every setting.
    if seeding.is_some() {
        conversations::mark_then_empty(config, verb)?;
    }
    // **The run is minted before the agent's cgroup is made**, per Spec
    // section 7 and 6.1: the record names the run its load made it for, and
    // is written before the first constituent fork. The reference is this
    // crate's, and a load that cannot read the randomness it rests on refuses
    // rather than carrying a reference that looks like the others and is not
    // guaranteed.
    let mut run_reference =
        channel::mint_run_reference(&agent.0).ok_or(LifecycleRefusal::BoundaryUnverified)?;
    // **A replay's run says so in its name** (operator contract section 8.21),
    // which every line of its trace carries.
    if let Some(replay) = replay {
        run_reference.0.push_str(replay.run_suffix());
    }
    // **The agent's cgroup is made holding both locks, before any
    // constituent forks** (Spec section 3, the order within a load; 6.1).
    let cgroup = make_agent_cgroup(
        config,
        verb,
        agent,
        agent_cgroup::ForRun {
            run: &run_reference.0,
            unmarked,
        },
        layout_owners(&account, &inventory),
    )?;
    standing.cgroup_run = Some(run_reference.0.clone());
    // **The act's record names the run from here** (Spec section 8): a load
    // refused after its cgroup stands still stood that run, and one refused
    // before it stood none.
    acts::note_run(&run_reference.0);
    // **The commands directory is rebuilt at every load where the shell is
    // granted** (#29, Spec section 6), after the agent's cgroup so the
    // rollback's run end removes it, and before any constituent forks. A
    // rebuild that fails refuses the load and stands nothing.
    if let Some(judged) = inventory.shell.as_ref() {
        shell::build_commands(&config.run_directory(), judged).map_err(|why| {
            diag!("weaver-admin: the shell's commands directory: {why}");
            LifecycleRefusal::BoundaryUnverified
        })?;
    }
    // **shell-con's socket folder is laid at every load where the
    // shell-con is elected, holding the lists to keep** (Spec section 6,
    // step 1), after the agent's
    // cgroup so the rollback's run end removes it, and before any
    // constituent forks.
    lay_shell_con_socket_folder(config, &inventory, account.gid)?;
    record(
        config,
        verb,
        &format!(
            "the agent's cgroup {} for run {}",
            cgroup.record.path, cgroup.record.run
        ),
    );
    let constituents_procs = {
        use std::os::fd::AsRawFd;
        cgroup.constituents_procs().as_raw_fd()
    };

    // **No relay stands**: the record is the service's, which the worker
    // writes into (Spec section 6). A replay alone stands no state member, so
    // nothing it does can reach the agent's state.
    let state_end = serves
        .then(|| {
            stand_state_member(
                config,
                &inventory,
                &run_lock,
                selected.map(|selected| selected.descriptor),
                constituents_procs,
            )
        })
        .flatten();
    standing.forked |= state_end.is_some();
    // **A member that does not stand refuses the load**: every agent stands
    // one (the operator's ruling of 2026-12-02), and the harness would
    // otherwise enter with no state end. `BindFailed` names it, and the
    // rollback ends what forked.
    if state_end.is_none() && serves {
        diag!(
            "weaver-admin: the state member did not stand, so the load does not go on without it"
        );
        return Err(LifecycleRefusal::BindFailed);
    }
    // **shell-con stands after the state member and before the worker**
    // (Spec section 6), so it is ready before the gate serves a call. One
    // that does not stand refuses the load, and the rollback's run end ends
    // what forked.
    if stand_shell_con(config, verb, &inventory, &cgroup.record.path, &account)? {
        standing.forked = true;
    }
    let classify = config
        .worker
        .parent()
        .map(|directory| directory.join("weaver-spu-classify"))
        .filter(|binary| binary.is_file());
    let stack = stack_digests(config, state_end.is_some(), classify.as_deref());
    // **The loop's launcher and grant file are handed where the enter will
    // carry a loop** (section 6), so a worker serving the compiled loop is
    // started with the arguments it was started with before.
    let loop_launch = match start::loop_launch_for(inventory.wires.is_some(), &config.worker) {
        Ok(found) => found,
        Err(why) => {
            diag!("weaver-admin: {why}");
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
    };
    let socket_path = config.coordination_socket();
    let card_cache = card_cache::make(&config.run_directory()).map_err(|why| {
        diag!("weaver-admin: the folder for the card's cache cannot be made: {why}");
        LifecycleRefusal::BoundaryUnverified
    })?;
    let mut worker = start::spawn_worker(start::WorkerStart {
        binary: &config.worker,
        arguments: start::worker_arguments(
            &socket_path,
            &config.spu,
            &config.gate,
            &config.gate_socket(),
            config.headroom_bytes.as_deref(),
            classify.as_deref(),
            loop_launch
                .as_ref()
                .map(|(launcher, grant)| (launcher.as_path(), grant.as_path())),
        ),
        uid: account.uid,
        gid: account.gid,
        home: &account.home,
        library_path: config.library_path.as_deref(),
        log: &worker_log,
        run_lock: &run_lock,
        placement: {
            use std::os::fd::AsRawFd;
            cgroup.run_procs().as_raw_fd()
        },
        card_cache: &card_cache,
    })
    .map_err(|why| {
        diag!("weaver-admin: the worker does not start: {why}");
        LifecycleRefusal::BindFailed
    })?;
    standing.forked = true;
    standing.run_lock = Some(run_lock);

    let mut coordination = match dial_worker(config) {
        Ok(coordination) => coordination,
        // Not the worker this load started (#98): the load refuses, and its
        // rollback ends what it stood.
        Err(channel::ChannelFault::WrongPeer { .. }) => {
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
        Err(_) => return Err(refusal_from_worker(&mut worker)),
    };
    let ordinal = coordination.next_ordinal();
    // **The session is read**, per Spec section 7: the operator's, declared
    // in the config and carried uninterpreted. The run was minted above.
    // Held before the enter goes, so a rollback after it names the run
    // whatever the answer was (K1).
    standing.run_reference = Some(run_reference.0.clone());
    // **A replay is handed no act record**, one that plays on neither: they
    // are the agent's own line's, and wait for its next load.
    let handing = match replay {
        None => hand_queue(config, &inventory.binding),
        Some(_) => None,
    };
    let acts_named = handing.as_ref().and_then(acts::Handing::named);
    let mut envelope = enter_envelope(
        config,
        &inventory,
        ordinal,
        &run_reference,
        save_points::reset_from(prior_marker.as_ref()),
        stack,
        acts_named.clone(),
    )?;
    if let weaver_types::Payload::Directive(LifecycleDirective::Enter { payload }) =
        &mut envelope.payload
    {
        payload.replay = replay.map(replay::Replay::named);
        // **A run that plays on may feed the recorded turns**, which it does
        // before its gate stands, and it takes no column.
        if payload.replay.is_some()
            && let Some(instruction) = payload.spu_instruction.as_mut()
        {
            instruction.decoder.refeed_permission = true;
        }
    }
    use std::os::fd::AsFd;
    send_enter(
        &coordination,
        &envelope,
        sink.as_fd(),
        state_end.as_ref().map(|end| end.as_fd()),
        seeding.and_then(|seeding| seeding.entries),
        inventory.schema_bytes.as_deref(),
        handing
            .as_ref()
            .filter(|_| acts_named.is_some())
            .map(|handing| handing.canonical.as_str()),
        replay.map(|replay| replay.bytes.as_slice()),
    )?;
    // **Admin's own copy of the intake closes once the worker holds it**
    // (Spec section 5 step 3): the descriptor in flight is the worker's, so
    // the intake ends when the worker's end closes.
    drop(sink);
    standing.entered = true;
    match coordination.recv_within(enter_bound(config.load_bound, &inventory.binding)) {
        Ok(answer) => match answer.payload {
            weaver_types::Payload::Answer(LifecycleAnswer::Ready) => {
                // **The marker is written only once the run stands**, per
                // Spec section 4 on A3.0 item 5: after the enter answers,
                // its prior state kept for the rollback of any later step,
                // so a load that never authored `load` never opened a run.
                let opened = if unmarked {
                    Ok(())
                } else {
                    open_marker(&config.root, standing, &run_reference.0)
                };
                if let Some(handing) = handing.as_ref() {
                    replace_handed(config, handing);
                }
                opened
            }
            weaver_types::Payload::Refusal(refusal) => Err(refusal),
            _ => Err(LifecycleRefusal::Malformed),
        },
        Err(_) => Err(LifecycleRefusal::NoResidency),
    }
}

/// **A serving or `Seeding` start step hands the oldest queued act records**
/// (Spec section 8, the handing): the queue read whole under its lock, the
/// lock released, each line judged, and each failing line logged `unhandled`
/// with its sha256 and length. A queue that does not read hands nothing and
/// refuses nothing, its reason logged. A diagnostic start step hands nothing.
fn hand_queue(
    config: &ServiceConfig,
    binding: &weaver_types::EnterBinding,
) -> Option<acts::Handing> {
    if matches!(binding, weaver_types::EnterBinding::Diagnostic) {
        return None;
    }
    let read = config
        .territory_fd()
        .map_err(|_| "the territory was not opened".to_string())
        .and_then(|territory| acts::take_for_handing(territory, config.file_owner()));
    match read {
        Ok(handing) => {
            for (sha256, bytes) in &handing.unhandled {
                record_laid(
                    config,
                    "acts",
                    "unhandled",
                    Some((sha256.clone(), *bytes)),
                    None,
                    Vec::new(),
                );
            }
            Some(handing)
        }
        Err(why) => {
            record(config, "acts", &format!("not handed: {why}"));
            None
        }
    }
}

/// **The handed records leave the queue on `Ready` alone** (Spec section 8):
/// the queue replaced by what was not handed and what was appended since,
/// the unhandled lines dropped. Called only once the enter answered `Ready`.
/// A replacement that fails leaves the records queued, to be handed again,
/// and refuses nothing, its reason logged. A handing that handed nothing and
/// dropped nothing replaces nothing.
fn replace_handed(config: &ServiceConfig, handing: &acts::Handing) {
    if handing.handed.is_empty() && handing.unhandled.is_empty() {
        return;
    }
    let replaced = config
        .territory_fd()
        .map_err(|_| acts::Unreplaced::Kept("the territory was not opened".into()))
        .and_then(|territory| acts::replace_after_ready(territory, config.file_owner(), handing));
    match replaced {
        Ok(()) => {}
        Err(acts::Unreplaced::Kept(why)) => {
            record(config, "acts", &format!("not replaced: {why}"));
        }
        Err(acts::Unreplaced::Unsynced(why)) => {
            record(
                config,
                "acts",
                &format!("replaced, its durability unconfirmed: {why}"),
            );
        }
    }
}

/// **What `seed` hands the start step**: the copy it lays, the prompt's text
/// and its own digest, the text the `Seeding` run enters, and under the state
/// form the entries the enter's memfd carries (Spec section 4, steps 4 and
/// 5).
struct Seeding<'a> {
    /// The prompt's copy and its text, or none in the tables form, which
    /// enters no prompt and keeps the restored one.
    frame: Option<&'a loop_folder::Frame>,
    text: Option<&'a str>,
    entries: Option<&'a prompt_seed::StateEntries>,
    /// The line the install was asked by, which the records name.
    word: prompt_seed::InstallWord,
}

/// **The enter crosses with its descriptors on one message** (Spec section
/// 4, step 5, and section 5): the sink, the state channel's end where the
/// member stands, under the state form the entries third, the laid schema's
/// bytes where the inventory judged them, and the handed act records last,
/// each in a memfd sealed before it is sent and closed here once it has
/// crossed. **A replay's stream is the last descriptor in the act records'
/// place**: a diagnostic enter hands none of those. A send that fails refuses
/// `DescriptorsUnusable`.
#[allow(clippy::too_many_arguments)]
fn send_enter(
    coordination: &channel::Coordination,
    envelope: &weaver_types::OrganEnvelope,
    sink: std::os::fd::BorrowedFd<'_>,
    state_end: Option<std::os::fd::BorrowedFd<'_>>,
    entries: Option<&prompt_seed::StateEntries>,
    schema: Option<&[u8]>,
    acts: Option<&str>,
    replay: Option<&[u8]>,
) -> Result<(), LifecycleRefusal> {
    use std::os::fd::AsFd;
    let memfd = entries
        .map(|entries| sealed_entries(&entries.canonical))
        .transpose()?;
    // **The laid schema's bytes ride after the entries** and before the act
    // records (`weaver-admin-coordinator-contract` section 3), sealed as theirs.
    let schema = schema
        .map(|bytes| {
            acts::sealed_memfd(c"weaver-laid-schema", bytes).map_err(|why| {
                diag!("weaver-admin: the laid schema's memfd: {why}");
                LifecycleRefusal::DescriptorsUnusable
            })
        })
        .transpose()?;
    // **The handed act records ride last** (`weaver-admin-coordinator-contract`
    // section 3), in a memfd sealed as the entries' is.
    let acts = acts
        .map(|canonical| {
            acts::sealed_memfd(c"weaver-admin-acts", canonical.as_bytes()).map_err(|why| {
                diag!("weaver-admin: the act records' memfd: {why}");
                LifecycleRefusal::DescriptorsUnusable
            })
        })
        .transpose()?;
    let stream = replay
        .map(|bytes| {
            acts::sealed_memfd(c"weaver-replay", bytes).map_err(|why| {
                diag!("weaver-admin: the replay's memfd: {why}");
                LifecycleRefusal::DescriptorsUnusable
            })
        })
        .transpose()?;
    coordination
        .send_with_sink(
            envelope,
            sink,
            state_end,
            memfd.as_ref().map(|memfd| memfd.as_fd()),
            schema.as_ref().map(|memfd| memfd.as_fd()),
            acts.or(stream).as_ref().map(|memfd| memfd.as_fd()),
        )
        .map_err(|_| LifecycleRefusal::DescriptorsUnusable)
}

/// **The entries' memfd** (Spec section 4, step 5): exactly their canonical
/// form, close-on-exec, then sealed against every write, growth and shrink
/// and against further seals before it is sent. One that cannot be made,
/// written or sealed refuses as a descriptor the enter cannot carry.
fn sealed_entries(canonical: &str) -> Result<std::os::fd::OwnedFd, LifecycleRefusal> {
    acts::sealed_memfd(c"weaver-seed-entries", canonical.as_bytes()).map_err(|why| {
        diag!("weaver-admin: the entries' memfd: {why}");
        LifecycleRefusal::DescriptorsUnusable
    })
}

/// **`seed` lets go of its run lock description, then leaves** (Spec
/// section 4, step 6): the start step's `standing` holds a copy of the run
/// lock, and the leave's wait reads the lock free only once every copy is
/// closed, so it is dropped first, as a load lets go by exiting. Kept, the
/// wait would pass its bound and every `seed` would refuse.
fn leave_letting_go(
    config: &ServiceConfig,
    standing: Standing,
    bounds: UnloadBounds,
    word: prompt_seed::InstallWord,
) -> Result<Option<weaver_types::SavePointReport>, LifecycleRefusal> {
    drop(standing);
    seed_leave_within(config, bounds, word)
}

/// **`seed`'s leave**, per Spec section 4, step 6, and section 3.0's
/// `Seeding` path: a graceful leave directed at once, the run having served
/// no turn, within the leave's bound, then the conclusion as an unload's, so
/// the save point is published. Answers the save point the `Left` reported
/// where the conclusion published it. The caller holds no copy of the run
/// lock's description, so the lock frees when the run's processes end.
///
/// **A run that does not leave cleanly publishes nothing new, and its
/// failure is named as `unload` names it** (`leave_within`'s graceful arms):
/// a refusal that follows the unwind waits for the run to end and leaves
/// the marker open; a refusal met with the run standing, `SavePointNotTaken`
/// above all, returns with the run left standing for the operator's
/// `unload` or `force-unload`; a listener that is not the worker refuses
/// `BoundaryUnverified`; silence ends the run by the escalation, the marker
/// written `Forced`. Where the `Left` reported a save point and its
/// conclusion refused, the refusal stands and the manifest says where the
/// save point is ([`seed_unconcluded`]): published already, and so the
/// latest, where the conclusion refused after its publication; else in the
/// member's room, which the next `load`, `unload` or `seed` publishes as
/// recovered, so the prompt may still become the latest.
fn seed_leave_within(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    word: prompt_seed::InstallWord,
) -> Result<Option<weaver_types::SavePointReport>, LifecycleRefusal> {
    let verb = word.spelled();
    let run_directory = config.run_directory();
    match direct_leave_within(config, bounds.leave, LeaveDirected::Graceful) {
        Ok(left) => {
            let concluded = end_after_left(&run_directory, bounds)
                .and_then(|()| open_run(config))
                .and_then(|run| {
                    conclude_answered_as(
                        config,
                        verb,
                        LeaveDirected::Graceful,
                        run.as_deref(),
                        &left,
                    )
                });
            match concluded {
                Ok(_) => Ok(left.save_point),
                Err(refusal) => {
                    if let Some(report) = left.save_point.as_ref() {
                        let published = config.save_points_fd().ok().and_then(|fd| {
                            save_points::read_manifest(fd, save_points::ROOT)
                                .ok()
                                .map(|lines| save_points::line_of(&lines, report).is_some())
                        });
                        let (said, logged) = seed_unconcluded(&report.name, published);
                        diag!("weaver-admin: {verb}: {said}");
                        record(config, verb, &logged);
                    }
                    Err(refusal)
                }
            }
        }
        Err(LeaveFault::Refused(refusal)) if follows_the_unwind(&refusal) => {
            diag!(
                "weaver-admin: {verb}: the Seeding run's leave was refused as it unwound ({}); nothing new is published",
                surface::render_refusal(&refusal)
            );
            end_after_left(&run_directory, bounds)?;
            Err(refusal)
        }
        Err(LeaveFault::Refused(refusal)) => {
            diag!(
                "weaver-admin: {verb}: the Seeding run's leave was refused ({}) and the run stands; unload or force-unload it",
                surface::render_refusal(&refusal)
            );
            record(
                config,
                verb,
                &format!(
                    "refused: the leave {}; the run stands",
                    surface::render_refusal(&refusal)
                ),
            );
            Err(refusal)
        }
        Err(LeaveFault::WrongPeer) => Err(LifecycleRefusal::BoundaryUnverified),
        Err(LeaveFault::Unanswered) => {
            diag!(
                "weaver-admin: {verb}: the Seeding run's leave went unanswered; it is ended and nothing new is published"
            );
            start::escalate_within(&run_directory, bounds.term, bounds.kill)?;
            let run = open_run(config)?;
            end_agent_cgroup(config, verb, agent_cgroup::Concluding::Recorded)?;
            write_by_rule(config, run.as_deref(), conclusion::MarkerWrite::Forced)?;
            Err(LifecycleRefusal::Unanswered)
        }
    }
}

/// **Write the run's open marker once the run stands**, per Spec section 4
/// on A3.0 item 5. **What stood before is recorded ahead of the write**
/// (Codex on #94, round 4): a replacement that lands and whose root does
/// not sync fails the write with the open marker in place, so the rollback
/// must know what to put back whether the write failed before or after the
/// rename. **A marker that cannot be written fails the load**: a run
/// standing with no open marker would stop unclean without its reset at the
/// next load, so the enter is rolled back instead, nothing standing that
/// the record would misname.
fn open_marker(
    root: &std::path::Path,
    standing: &mut Standing,
    run: &str,
) -> Result<(), LifecycleRefusal> {
    standing.marker_before = Some(save_points::load_marker(root).map_err(|why| {
        diag!(
            "weaver-admin: the clean-unload marker in {}: {why}",
            root.display()
        );
        LifecycleRefusal::BoundaryUnverified
    })?);
    standing.run_reference = Some(run.to_string());
    let marker = save_points::Marker::Open {
        run: run.to_string(),
    };
    if let Err(e) = save_points::write_marker(root, Some(&marker)) {
        diag!(
            "weaver-admin: the clean-unload marker in {} does not write: {e}",
            root.display()
        );
        return Err(LifecycleRefusal::BoundaryUnverified);
    }
    Ok(())
}

/// **The load's publication, its gate, then its selection, in that order**
/// (the #99 area 1 review, T2): the room is published under the run lock,
/// a publication that left any file refuses the load before anything is
/// selected, and only then is the save point selected, per Spec section 4:
/// the latest the manifest names, judged through the descriptor the member
/// will inherit.
/// **The tables form restores the save point the next load would seat**
/// (`weaver-admin-operator-contract` section 8.18, steps 3 and 4): the room
/// published as the load publishes it, a deferral refusing as there, then the
/// latest selected and its line's `prompt` kept in `standing` for the run's
/// own line, and `NoSavePoint` where none stands, since the first laying of
/// the tables is `install-state`'s.
fn select_for_tables(
    config: &ServiceConfig,
    agent: &AgentName,
    verb: &'static str,
    standing: &mut Standing,
) -> Result<save_points::Selected, LifecycleRefusal> {
    let (_, deferred) = publish_from_room_noting(config, agent, &[])?;
    load_may_select_as(config, verb, deferred)?;
    let Some(selected) = select_save_point(config)? else {
        diag!(
            "weaver-admin: {verb}: no save point stands to restore; the first laying of the tables is install-state's"
        );
        return Err(LifecycleRefusal::NoSavePoint);
    };
    standing.restored_prompt = Some(selected.line.prompt.clone());
    Ok(selected)
}

fn publish_then_select(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<Option<save_points::Selected>, LifecycleRefusal> {
    let (_, deferred) = publish_from_room_noting(config, agent, &[])?;
    load_may_select(config, deferred)?;
    select_save_point(config)
}

/// **A load selects only once the room is published whole** (Codex on #94,
/// at ab8acef): where the publication left room files for a later verb, past
/// the cap or the free space, a newer save point than the manifest's latest
/// may wait in the room, and a load that selected now would restore stale
/// state and let the next save point outrank the newer one waiting. It
/// refuses `BoundaryUnverified` instead, saying so; each load publishes up to
/// the cap more, so the room drains and a later load stands.
fn load_may_select(config: &ServiceConfig, deferred: bool) -> Result<(), LifecycleRefusal> {
    load_may_select_as(config, "load", deferred)
}

/// [`load_may_select`], `admin.log` naming `verb`, `seed`'s included.
fn load_may_select_as(
    config: &ServiceConfig,
    verb: &'static str,
    deferred: bool,
) -> Result<(), LifecycleRefusal> {
    if !deferred {
        return Ok(());
    }
    diag!(
        "weaver-admin: the room holds save points not yet published; this load published what it could and refuses. A later load continues where the cap or the free space stopped this one; a room file that fails its judgment at every copy stops every load until the operator clears it (the log above names it)"
    );
    record(
        config,
        verb,
        "refused: the room holds save points not yet published; a later load continues, unless a room file the log names fails at every copy",
    );
    Err(LifecycleRefusal::BoundaryUnverified)
}

/// **Select the save point this load restores**, per Spec section 4: the
/// manifest's latest, which the `restore` verb makes of a named one.
fn select_save_point(
    config: &ServiceConfig,
) -> Result<Option<save_points::Selected>, LifecycleRefusal> {
    // #118: a test-only hook, kept beside the production code it observes:
    // the manifest's owner a test's publication wrote it as.
    #[cfg(test)]
    if let Some((_, owner)) = TEST_PUBLICATION.with(std::cell::Cell::get) {
        return save_points::select(config.save_points_fd()?, config.file_owner(), owner);
    }
    save_points::select(
        config.save_points_fd()?,
        config.file_owner(),
        save_points::ROOT,
    )
}

/// **The save point a playing on names** by its digest (Spec section 4.2),
/// which changes nothing of what the next load selects.
fn select_save_point_of(
    config: &ServiceConfig,
    digest: &str,
) -> Result<Option<save_points::Selected>, LifecycleRefusal> {
    #[cfg(test)]
    if let Some((_, owner)) = TEST_PUBLICATION.with(std::cell::Cell::get) {
        let directory = config.save_points_fd()?;
        return save_points::select_digest(directory, config.file_owner(), owner, digest);
    }
    save_points::select_digest(
        config.save_points_fd()?,
        config.file_owner(),
        save_points::ROOT,
        digest,
    )
}

/// **A save point on demand**, the `save-point` verb, per Spec sections 2
/// and 6: valid while the run stands, one directive and one answer on the
/// coordination channel, the finished save point published at once with the
/// event's position the harness reported.
fn save_point(
    config: &ServiceConfig,
    agent: &AgentName,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let run_directory = config.run_directory();
    let _invocation =
        start::take_invocation_lock(&run_directory, verb_table::HolderVerb::SavePoint)?;
    // **By the verb table** (3.0): a save point is directed to a worker
    // that answers or is wedged; with none to take it (down, a leave
    // pending, a run never entered, the worker gone) it is out of order.
    let (seen, _) = see_run(config)?;
    match verb_table::act(verb_table::Verb::SavePoint, verb_table::class_of(seen)) {
        verb_table::VerbAction::DirectSavePoint => {}
        _ => {
            diag!("weaver-admin: no worker stands to take a save point");
            return Err(LifecycleRefusal::OutOfOrder);
        }
    }
    // **The run the save point is directed at, for its record** (Spec
    // section 8), read quietly from the marker as `stop` and the leave read
    // it, so a worker's refusal still names the run. The publication below
    // reads the marker again and refuses there as before.
    note_standing_run(config);
    let mut coordination = dial_worker(config).map_err(|fault| match fault {
        channel::ChannelFault::WrongPeer { .. } => LifecycleRefusal::BoundaryUnverified,
        _ => LifecycleRefusal::Unanswered,
    })?;
    let ordinal = coordination.next_ordinal();
    coordination
        .send_directive(
            ordinal,
            LifecycleDirective::SavePoint {
                cause: invocation_cause(),
            },
        )
        .map_err(|_| LifecycleRefusal::Unanswered)?;
    let report = match coordination.recv_within(leave_bound(config)) {
        Ok(answer) => match answer.payload {
            weaver_types::Payload::Answer(LifecycleAnswer::SavePointTaken { report }) => report,
            weaver_types::Payload::Refusal(refusal) => return Err(refusal),
            _ => return Err(LifecycleRefusal::Malformed),
        },
        Err(_) => return Err(LifecycleRefusal::Unanswered),
    };
    // **A report is accepted only for the open marker's run** (S17, the
    // operator's ruling of 2026-10-14 on #140; 3.0, the `save-point` verb's
    // publication): the worker runs as the agent's uid, so a report naming
    // another run is not this run's save point, and its file publishes as
    // recovered. A marker that reads other than `Open` is no match; **one
    // that does not read refuses** `BoundaryUnverified` before anything is
    // published, the file left in the room for the next verb, never minted
    // recovered on a read that failed.
    let this_run = open_run(config)?.as_deref() == Some(report.event_run.0.as_str());
    let reports = match conclusion::publication_of(this_run) {
        conclusion::Publication::Reported => {
            vec![(report.clone(), save_points::Arrival::Demand)]
        }
        conclusion::Publication::Recovered => {
            diag!(
                "weaver-admin: the save point {} reports run {}, not the run the marker stands open on; its file publishes as recovered",
                report.save_point,
                report.event_run.0
            );
            record(
                config,
                "save-point",
                "the report is not this run's; its file publishes as recovered",
            );
            Vec::new()
        }
    };
    // **The verb answers only a published save point of this run**: the
    // harness's report is answered once its file stands in the territory's
    // save-points under a manifest line, and a publication that refuses, or
    // does not reach this save point, refuses the verb `SavePointNotTaken`
    // naming `published`, as the unload names it (the #94 survey's S12), the
    // file standing in the room for the next verb and said so in the log.
    let published = publish_from_room(config, agent, &reports);
    let landed = matches!(&published, Ok(lines) if lines.iter().any(|line| line.digest == report.save_point));
    match conclusion::save_point_answer(this_run, landed) {
        conclusion::SavePointAnswer::Taken => Ok(LifecycleAnswer::SavePointTaken { report }),
        conclusion::SavePointAnswer::NotTakenPublished => {
            if this_run {
                diag!(
                    "weaver-admin: the save point {} was taken and not published; it stands in the member's room for the next verb",
                    report.save_point
                );
            }
            Err(LifecycleRefusal::SavePointNotTaken {
                missed: weaver_types::SavePointLeg::Published,
            })
        }
    }
}

/// **Name the save point the next load restores**, the `restore` verb, per
/// Spec sections 2 and 4: the one its standard input names
/// ([`restore_input::read`]), read before any lock, judged as a load judges
/// one and entered in the manifest as named at a restore, so a file that
/// arrived by no publication becomes loadable by this verb alone. **Only
/// while the agent is down** (3.0, the Planner's ruling of 2026-12-02 on
/// #715): the run lock held refuses `AgentRunning`, since the run's own leave
/// or the recovery after it would publish over the name; taken, the room's
/// finished save points are first published as recovered, refusing as a
/// load from there refuses, so no recovered save point outranks the name.
/// The live restore of a running agent waits on the loop act's `Reopen`;
/// until then a restore is this verb and then a load.
fn restore(
    config: &ServiceConfig,
    agent: &AgentName,
    input: impl std::io::Read,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let named = restore_input::read(input)?;
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::Restore)?;
    // The run lock before the declaration is read, as the load takes it, so a
    // running agent answers `AgentRunning` whatever its declaration holds.
    let Some(_run_lock) = start::take_run_lock(&config.run_directory())? else {
        diag!(
            "weaver-admin: restore: a run holds the run lock; nothing changes on a live agent, and its own leave would publish over the name"
        );
        return Err(LifecycleRefusal::AgentRunning);
    };
    // The laid schema judged as the load's inventory judges it (Spec
    // section 4, the inventory), so a serving agent with no schema laid
    // refuses naming `state-schema` here as its load would.
    let mut inventory = room_inventory(config, agent)?;
    judge_laid_schema(config, &mut inventory)?;
    name_recovering(config, agent, &named, save_points::ROOT)
}

/// **`restore` past its locks and its inventory**: the room's finished save
/// points published as recovered, as a load from S0d publishes them, a
/// publication left for later refusing as the load's would, and only then
/// the name judged and made the manifest's latest, so no recovered line
/// outranks it. `owner` is the manifest's, root's in production.
fn name_recovering(
    config: &ServiceConfig,
    agent: &AgentName,
    named: &str,
    owner: save_points::Owner,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let (_, deferred) = publish_from_room_noting(config, agent, &[])?;
    load_may_select_as(config, "restore", deferred)?;
    let line = save_points::name_at_restore(
        config.save_points_fd()?,
        config.file_owner(),
        named,
        owner,
        save_points::newest_changes(config.territory_fd()?)?,
    )?;
    // **The channels' conversations are emptied in the naming step** (Spec
    // section 4, a channel's conversation), once the name is the next
    // load's: a restore brings back the save point's routes, and a name
    // refused keeps every setting. A file that will not go refuses, said on
    // standard error with the name already made the latest; the emptying's
    // own line says whether the file went.
    conversations::empty(config).inspect_err(|_| {
        diag!(
            "weaver-admin: restore: {} is named for the next load, and the channels' conversations are not emptied as the line above says; set or clear each channel again",
            line.name
        );
    })?;
    Ok(LifecycleAnswer::RestoreNamed {
        save_point: line.digest,
        name: line.name,
    })
}

/// Whether a load on the manifest's latest `line` lands the changes the last
/// run left in the member's room (`weaver-admin-Spec` section 4). **It lands
/// none for an agent that elects a tool of shell-con, or whose save point
/// names files**: its state goes back to the save point, as its files do. The
/// second holds where the tools were taken away after the run that left the
/// changes: those turns may have worked on files that are gone. A run that has
/// files keeps no changes file at all (`weaver-state-Spec` section 3.1), so
/// one that never saved a list leaves none to land either.
fn lands_changes(
    config: &ServiceConfig,
    tool_set: &[weaver_types::ToolName],
    line: Option<&save_points::ManifestLine>,
) -> Result<bool, LifecycleRefusal> {
    if !shell_con::elected(tool_set).is_empty()
        || line.is_some_and(|line| line.stamp.files.is_some())
    {
        return Ok(false);
    }
    let newest = save_points::newest_changes(config.territory_fd()?)?;
    Ok(save_points::lands_changes(line, newest))
}

/// **What a refused conclusion of `seed` says of its save point**, by what
/// the manifest showed after it: `Some(true)` where the name is on it, the
/// conclusion having refused after the publication; `Some(false)` where it
/// is not; `None` where the manifest did not read, so nothing is claimed of
/// where it stands. Answers the standard-error line and the `admin.log`
/// line.
fn seed_unconcluded(name: &str, published: Option<bool>) -> (String, String) {
    match published {
        Some(true) => (
            format!(
                "the Seeding run's save point {name} is published and is the latest, so the next load seats the prompt, but the conclusion after it refused"
            ),
            format!("the save point {name} is published; the conclusion after it refused"),
        ),
        Some(false) => (
            format!(
                "the Seeding run took its save point {name} and it did not publish; it stays in the member's room, and the next load, unload or seed publishes it as recovered, so the prompt may still become the latest"
            ),
            format!("the save point {name} stays in the member's room, unpublished"),
        ),
        None => (
            format!(
                "the Seeding run took its save point {name} and its conclusion refused; the manifest does not read, so where the save point stands is not known"
            ),
            format!("the save point {name}'s conclusion refused; the manifest does not read"),
        ),
    }
}

/// **The enter a load or a `Seeding` run sends**, per `weaver-types-Spec`
/// section 4: built from the inventory, the run's reference, the ordinal the
/// coordination gives it, the marker's reset and the stack's digests. One
/// builder, so the widest enter `seed` renders before any lock (#743, Spec
/// section 4, step 2) is the enter the start step sends.
fn enter_envelope(
    config: &ServiceConfig,
    inventory: &inventory::Inventory,
    ordinal: u64,
    run_reference: &weaver_types::RunId,
    reset: Option<weaver_types::Reset>,
    stack: std::collections::BTreeMap<String, String>,
    acts: Option<weaver_types::HandedActs>,
) -> Result<weaver_types::OrganEnvelope, LifecycleRefusal> {
    Ok(weaver_types::OrganEnvelope {
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Admin,
            ordinal,
        },
        position: weaver_types::Position::Open,
        payload: weaver_types::Payload::Directive(LifecycleDirective::Enter {
            payload: Box::new(weaver_types::EnterPayload {
                session: inventory.config.session.clone(),
                run: run_reference.clone(),
                // The permission member is written from the resolved kind,
                // per `weaver-admin-Spec` section 7: granted under a
                // diagnostic enter and cleared under a serving one, never
                // read from the file, whose grant the inventory refused. A
                // `Seeding` run stands no SPU and carries none
                // (`weaver-types-Spec` section 4.2).
                spu_instruction: (!matches!(
                    inventory.binding,
                    weaver_types::EnterBinding::Seeding { .. }
                ))
                .then(|| {
                    let mut instruction = inventory.config.spu_instruction.clone();
                    let diagnostic =
                        matches!(inventory.binding, weaver_types::EnterBinding::Diagnostic);
                    instruction.decoder.refeed_permission = diagnostic;
                    instruction.decoder.column_permission = diagnostic;
                    instruction
                }),
                binding: inventory.binding.clone(),
                // The laid schema's `[election]`, or the default (Spec
                // section 4, the inventory).
                state_election: inventory.election(),
                state_store: inventory.config.state_store.clone().unwrap_or_default(),
                declaration: inventory.declaration.clone(),
                restore: inventory.lineage.clone(),
                // **The reset is the marker's**, per Spec section 4: the
                // prior run still open, or forced closed without its save
                // point, rides the enter beside the lineage.
                reset,
                stack,
                // The cause and the judged libraries, per `weaver-types-Spec`
                // section 4 as of 2026-10-03, which the harness records on
                // the load event.
                cause: invocation_cause(),
                // The operator's uid, the root's key, per `weaver-types-Spec`
                // section 4 on the ruling of 2026-10-06.
                operator: config.operator,
                library_path: config
                    .library_path
                    .as_ref()
                    .map(|path| path.display().to_string()),
                // **The bounds cross on the enter**, per `weaver-types-Spec`
                // section 2: the harness's only source for timing the drain
                // and the wind-down, read from the one parse admin made.
                drain_bound: inventory
                    .config
                    .lifecycle
                    .as_ref()
                    .and_then(|bounds| bounds.drain_bound),
                wind_down_bound: inventory
                    .config
                    .lifecycle
                    .as_ref()
                    .and_then(|bounds| bounds.wind_down_bound),
                // **The turn-context election crosses resolved** (#423,
                // `weaver-types-Spec` section 2): `continuous` where the
                // declaration is silent, so the harness, which holds no
                // declaration, never re-derives an absence.
                turn_context: inventory.config.turn_context.unwrap_or_default(),
                // **The loop admin found standing** (Spec section 4), judged
                // by the inventory above under a serving binding alone.
                wires: inventory.wires.clone(),
                loops: inventory.loops.clone(),
                // **The laid schema rides every enter whose inventory judged
                // one** (`weaver-admin-coordinator-contract` section 3): the
                // bytes' sha256 and count as read, and the declaration's
                // version and origin, which the `load` event names. A
                // diagnostic inventory judges none, so its enter names none.
                schema: enter_schema(inventory),
                acts,
                conversations: inventory.conversations.clone(),
                land_changes: inventory.land_changes,
                replay: None,
            }),
        }),
    })
}

/// **The enter's `schema` member** (`weaver-types-Spec` section 4.2): where
/// the inventory judged the laid schema, the sha256 and byte count of the
/// bytes it read, which the judgment found equal to the declaration's
/// digest, and the declaration's `version` and `origin`. `None` where it
/// judged none.
fn enter_schema(inventory: &inventory::Inventory) -> Option<weaver_types::EnterSchema> {
    let bytes = inventory.schema_bytes.as_ref()?;
    let declared = inventory.config.state_schema.as_ref()?;
    Some(weaver_types::EnterSchema {
        sha256: loop_folder::hex_digest(bytes),
        bytes: bytes.len() as u64,
        version: declared.version,
        origin: declared.origin.clone(),
    })
}

/// **Whether the widest enter a `Seeding` run of this inventory could send
/// fits one coordination envelope** (#743, `weaver-admin-Spec` section 4,
/// step 2), judged before any lock and before the copy is laid: the run's
/// reference stood in by one minted now, of the length every minted one has;
/// the ordinal at its widest; a reset naming a run of the same length for the
/// longer reason; and the stack naming every binary a run may hand, the
/// classify arm's included, each with a digest's 64 characters. Answers the
/// rendered size and whether it fits.
pub(crate) fn seeding_enter_fits(
    config: &ServiceConfig,
    agent: &AgentName,
    inventory: &inventory::Inventory,
) -> Result<(usize, bool), LifecycleRefusal> {
    let probe =
        channel::mint_run_reference(&agent.0).ok_or(LifecycleRefusal::BoundaryUnverified)?;
    let reset = Some(weaver_types::Reset {
        prior_run: probe.clone(),
        reason: weaver_types::ResetReason::NoCleanUnload,
    });
    let worker = config.worker.as_path();
    let beside = |name: &str| {
        worker
            .parent()
            .map(|directory| directory.join(name))
            .unwrap_or_else(|| std::path::PathBuf::from(name))
    };
    let stack = [
        worker.to_path_buf(),
        beside("weaver-state"),
        config.spu.clone(),
        config.gate.clone(),
        beside("weaver-spu-classify"),
    ]
    .iter()
    .map(|binary| {
        (
            binary
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            "0".repeat(64),
        )
    })
    .collect();
    // **Under the state form the `entries` member at its widest** (Spec
    // section 4, step 2): a 64-hex digest and a count of 32.
    let mut widest = inventory.clone();
    if let weaver_types::EnterBinding::Seeding {
        entries: Some(entries),
        ..
    } = &mut widest.binding
    {
        *entries = weaver_types::SeedEntries {
            sha256: "0".repeat(64),
            count: weaver_types::write_grammar::SEED_ENTRIES_BOUND as u64,
        };
    }
    // **And the act records' `acts` at its widest** (Spec section 8): a
    // 64-hex digest and a count of 256.
    let widest_acts = weaver_types::HandedActs {
        sha256: "0".repeat(64),
        count: weaver_types::admin_act::HANDED_ACTS_MAX,
    };
    let envelope = enter_envelope(
        config,
        &widest,
        u64::MAX,
        &probe,
        reset,
        stack,
        Some(widest_acts),
    )?;
    // A rendering that fails is no size: it refuses as the channel's send
    // would answer it, never as a prompt past the envelope.
    let size = serde_json::to_vec(&envelope)
        .map_err(|_| LifecycleRefusal::Malformed)?
        .len();
    Ok((size, size <= weaver_types::MAX_ENVELOPE_BYTES))
}

/// **A failed dial is answered from the worker's own exit**, per Spec
/// section 6: a worker that exited refuses naming its status on standard
/// error, and one still running with no socket is a bind that failed.
fn refusal_from_worker(worker: &mut std::process::Child) -> LifecycleRefusal {
    match worker.try_wait() {
        Ok(Some(status)) => {
            diag!("weaver-admin: the worker exited before binding: {status}");
            LifecycleRefusal::NoResidency
        }
        _ => LifecycleRefusal::BindFailed,
    }
}

/// **Rollback is the reap plus one directive, as data**, per Spec section 3:
/// leave where a run was entered, then this invocation's own copy of the run
/// lock's description closed and every constituent it started ended by the
/// escalation, which never signals this invocation, then the intake closed.
/// Answers the account, empty where nothing stood.
fn roll_back(
    config: &ServiceConfig,
    standing: &mut Standing,
) -> (String, Result<(), LifecycleRefusal>) {
    roll_back_as(config, "load", standing)
}

/// [`roll_back`], `admin.log` naming `verb`, `seed`'s included.
fn roll_back_as(
    config: &ServiceConfig,
    verb: &'static str,
    standing: &mut Standing,
) -> (String, Result<(), LifecycleRefusal>) {
    let mut account = Vec::new();
    let mut contained = Ok(());
    // **The run being undone leaves forced** (the #94 survey's S10): it
    // takes no save point, a run rolled back having nothing to keep, and
    // its `unload` says forced.
    let leave = standing
        .entered
        .then(|| direct_leave_within(config, leave_bound(config), LeaveDirected::Rollback));
    let left = matches!(leave, Some(Ok(_)));
    // **A run whose `load` is on the trace leaves the marker open on it**
    // (the #94 survey's S10, and the operator's ruling of 2026-10-08 on #99,
    // K1), whether or not this crate read its `Ready`: an enter refused
    // after `load`, or a `Ready` past the load bound, authored `load` all
    // the same, and the next load must record the reset. The rollback's
    // forced leave says which: `OutOfOrder` is a harness never entered, so
    // no `load`, and the marker stays as it was found; anything else, `Left`
    // or no answer, is a run that may have authored `load`, so the marker
    // names it, a conservative reset rather than a false clean one.
    let load_on_trace = match &leave {
        None => false,
        Some(Err(LeaveFault::Refused(LifecycleRefusal::OutOfOrder))) => false,
        Some(_) => true,
    };
    // The rollback's row of the outcome table (3.0, the conclusion's row 1):
    // a rollback's `Leave` is forced and takes no save point, so its row is
    // reached whatever the leave answered.
    let row = conclusion::classify(conclusion::Seen {
        rollback: Some(load_on_trace && !standing.unmarked),
        territory_judged: !config.territory_unjudged,
        forced: true,
        no_state: false,
        reported: None,
    })
    .map(conclusion::conclude);
    let write = match row {
        Ok(conclusion::Conclusion::Settled(outcome)) => outcome.marker,
        // Unreachable by the table: the conservative label, the run named.
        Ok(conclusion::Conclusion::Publish { .. }) | Err(_) => conclusion::MarkerWrite::Open,
    };
    let marker = match (&standing.run_reference, write) {
        (Some(run), conclusion::MarkerWrite::Open) => {
            Some(Some(save_points::Marker::Open { run: run.clone() }))
        }
        _ => standing.marker_before.take(),
    };
    if let Some(marker) = marker {
        let written = save_points::write_marker(&config.root, marker.as_ref()).is_ok();
        account.push(format!(
            "marker {}",
            match (load_on_trace, written) {
                (true, true) => "left open on the run",
                (false, true) => "restored",
                (_, false) => "not restored",
            }
        ));
    }
    if standing.entered {
        account.push(format!("leave {}", if left { "undone" } else { "held" }));
    }
    standing.run_lock = None;
    let mut lock_free = true;
    if standing.forked {
        let ended = start::escalate(&config.run_directory());
        lock_free = ended.is_ok();
        account.push(format!(
            "constituents {}",
            match ended {
                Ok(()) => "ended".to_string(),
                Err(refusal) => format!("held: {}", surface::render_refusal(&refusal)),
            }
        ));
    }
    // **The rollback always ends the cgroup its own load made** (6.1,
    // ownership is the record's), whatever the marker says.
    if let Some(run) = standing.cgroup_run.take() {
        let (said, ended) = end_rolled_back_cgroup(config, verb, &run, lock_free);
        account.push(said);
        contained = ended;
    }
    if standing.sink_opened {
        account.push("intake closed".to_string());
    }
    (account.join(", "), contained)
}

/// **The rollback's run end, once the run lock is free** (6.1, admin's run
/// end: when): an escalation that left the run lock held ended no run, so
/// the cgroup it made is left with its record for the next `unload`, and
/// the rollback refuses `WorkerWouldNotExit` as a run end past its bound
/// does. The account names which.
fn end_rolled_back_cgroup(
    config: &ServiceConfig,
    verb: &'static str,
    run: &str,
    lock_free: bool,
) -> (String, Result<(), LifecycleRefusal>) {
    if !lock_free {
        return (
            "cgroup held: the run lock did not free, left for the next unload".to_string(),
            Err(LifecycleRefusal::WorkerWouldNotExit),
        );
    }
    let contained = end_agent_cgroup(config, verb, agent_cgroup::Concluding::Run(run));
    let said = format!(
        "cgroup {}",
        match &contained {
            Ok(()) => "ended".to_string(),
            Err(refusal) => format!("held: {}", surface::render_refusal(refusal)),
        }
    );
    (said, contained)
}

/// **The start step's making of the agent's cgroup** (Spec 6.1), its
/// refusals named on standard error and in `admin.log`: an ended run's
/// leftovers refuse `AgentRunning`, naming them and killing nothing (I8),
/// and every other refusal is `BoundaryUnverified`, naming the cgroup and
/// which question failed.
fn make_agent_cgroup(
    config: &ServiceConfig,
    verb: &'static str,
    agent: &AgentName,
    run: agent_cgroup::ForRun<'_>,
    owners: containment::Owners,
) -> Result<agent_cgroup::Made, LifecycleRefusal> {
    use std::os::fd::AsFd;
    let run_directory = agent_cgroup::open_run_directory(&config.run_directory())
        .map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    start_agent_cgroup(
        run_directory.as_fd(),
        &agent.0,
        run,
        owners,
    )
    .map_err(|refused| match refused {
        agent_cgroup::StartRefused::RunLockHeld => LifecycleRefusal::AgentRunning,
        agent_cgroup::StartRefused::Leftovers(pids) => {
            let named = name_pids(&pids);
            diag!(
                "weaver-admin: the agent's cgroup holds an ended run's leftovers ({named}); unload ends them"
            );
            record(config, verb, &format!("refused: leftovers {named}"));
            LifecycleRefusal::AgentRunning
        }
        agent_cgroup::StartRefused::Unverified(why) => {
            diag!("weaver-admin: the agent's cgroup: {why}");
            record(config, verb, &format!("refused: {why}"));
            LifecycleRefusal::BoundaryUnverified
        }
    })
}

// #118: a test-only hook, kept beside the production code it observes: the
// root instruments' seam (Spec 6.1, the root instruments' making). A root
// instrument that drives the load sets it, and the start step's making then
// stands the agent's cgroup beneath the cgroup the instrument runs in, so no
// instrument asks the system's PID1 for a scope.
#[cfg(test)]
thread_local! {
    static TEST_BENEATH_OWN_CGROUP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// **The start step's making itself** (Spec 6.1): the scope step and then
/// the agent's cgroup beneath the scope, by [`agent_cgroup::make`], or,
/// under the root instruments' seam, beneath the instrument's own cgroup.
fn start_agent_cgroup(
    run_directory: std::os::fd::BorrowedFd<'_>,
    agent: &str,
    run: agent_cgroup::ForRun<'_>,
    owner: containment::Owners,
) -> Result<agent_cgroup::Made, agent_cgroup::StartRefused> {
    #[cfg(test)]
    if TEST_BENEATH_OWN_CGROUP.with(std::cell::Cell::get) {
        return agent_cgroup::make_beneath_own_cgroup(run_directory, agent, run, owner);
    }
    agent_cgroup::make(run_directory, agent, run, owner)
}

/// **The run end of the agent's cgroup** (Spec 6.1, admin's run end), under
/// the invocation lock once the run lock is free, before anything is
/// published, a marker written or a state answered. A kill that found
/// processes standing, and a record that did not remove, are said in
/// `admin.log`. Past the bound it refuses `WorkerWouldNotExit`, naming the
/// pids, and a removal or a record that fails refuses `BoundaryUnverified`.
/// **It takes the kill alone** (6.1, shell-con's signal): `force-unload`'s,
/// a joined force's, a rollback's, an ended run's (S0d) and a run that
/// answered no `Left`; [`end_agent_cgroup_after_left`] is the one that
/// signals shell-con first.
fn end_agent_cgroup(
    config: &ServiceConfig,
    verb: &'static str,
    concluding: agent_cgroup::Concluding<'_>,
) -> Result<(), LifecycleRefusal> {
    end_agent_cgroup_with(config, verb, concluding, None)
}

/// **The run end of a run that answered `Left`** (6.1, shell-con's signal,
/// on the operator's approval of 2026-12-21): at the conclusion of an
/// `unload` whose leave ended graceful shell-con is signalled `SIGTERM` and
/// given [`agent_cgroup::SHELL_CON_GRACE`] before the kill; a leave directed or
/// turned forced, a joined force and any other verb take the kill alone.
fn end_agent_cgroup_after_left(
    config: &ServiceConfig,
    verb: &'static str,
    directed: LeaveDirected,
    concluding: agent_cgroup::Concluding<'_>,
) -> Result<(), LifecycleRefusal> {
    end_agent_cgroup_with(config, verb, concluding, shell_con_grace(verb, directed))
}

/// The grace shell-con's signal waits: an `unload`'s graceful leave's
/// alone (6.1). The kind the leave ended in, not the verb `admin.log` names,
/// decides, since a forced leave's conclusion is logged as `unload`'s.
fn shell_con_grace(verb: &str, directed: LeaveDirected) -> Option<std::time::Duration> {
    (verb == "unload" && matches!(directed, LeaveDirected::Graceful))
        .then_some(agent_cgroup::SHELL_CON_GRACE)
}

fn end_agent_cgroup_with(
    config: &ServiceConfig,
    verb: &'static str,
    concluding: agent_cgroup::Concluding<'_>,
    shell_con_grace: Option<std::time::Duration>,
) -> Result<(), LifecycleRefusal> {
    use std::os::fd::AsFd;
    let run_directory = agent_cgroup::open_run_directory(&config.run_directory())
        .map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    match agent_cgroup::run_end(
        run_directory.as_fd(),
        &config.agent,
        concluding,
        shell_con_grace,
        containment::CONTAINMENT_BOUND,
    ) {
        Ok(agent_cgroup::Ended::Removed {
            standing,
            record_removed,
            shell_con,
        }) => {
            if let agent_cgroup::ShellConSignal::Outlived { standing } = &shell_con {
                record(
                    config,
                    verb,
                    &format!(
                        "shell-con outlived its signal's grace ({}); the kill contains it",
                        name_pids(standing)
                    ),
                );
            }
            if !standing.is_empty() {
                record(
                    config,
                    verb,
                    &format!(
                        "the run end's kill found {} still standing",
                        name_pids(&standing)
                    ),
                );
            }
            if !record_removed {
                record(
                    config,
                    verb,
                    "the agent's cgroup is removed and its record did not remove; it stands for the next load, unload or force-unload",
                );
            }
            remove_commands(config, verb);
            Ok(())
        }
        Ok(agent_cgroup::Ended::Stale { record_removed }) => {
            if !record_removed {
                record(
                    config,
                    verb,
                    "a stale cgroup record did not remove; it stands for the next load, unload or force-unload",
                );
            }
            remove_commands(config, verb);
            Ok(())
        }
        Ok(agent_cgroup::Ended::NoRecord) => {
            remove_commands(config, verb);
            Ok(())
        }
        // Another run's record: its `commands/` is that run's, left standing.
        Ok(agent_cgroup::Ended::NotOwned) => Ok(()),
        Err(agent_cgroup::EndRefused::WouldNotExit(pids)) => {
            let named = name_pids(&pids);
            diag!(
                "weaver-admin: the agent's cgroup did not empty within the containment bound ({named})"
            );
            record(config, verb, &format!("refused: would not exit {named}"));
            Err(LifecycleRefusal::WorkerWouldNotExit)
        }
        Err(agent_cgroup::EndRefused::Unverified(why)) => {
            diag!("weaver-admin: the agent's cgroup: {why}");
            record(config, verb, &format!("refused: {why}"));
            Err(LifecycleRefusal::BoundaryUnverified)
        }
    }
}

/// **The ladder's rung (iv)** (Spec section 3; 6.1, C2), the run lock free:
/// `Unloaded` where the agent's cgroup is absent or empty, `InTransition`
/// naming what it holds otherwise, naming none where it reads populated
/// and lists nothing, never `Unloaded` over a process of the agent. A record that does not read refuses `BoundaryUnverified`.
fn unloaded_by_ladder(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    use std::os::fd::AsFd;
    let run_directory = agent_cgroup::open_run_directory(&config.run_directory())
        .map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    match agent_cgroup::holds(run_directory.as_fd(), &config.agent) {
        Ok(None) => Ok(unloaded_answer()),
        // Named or not: a cgroup that does not read `populated 0` holds a
        // process of the agent, one mid-exit among them, and is never
        // `Unloaded`.
        Ok(Some(pids)) => Ok(LifecycleAnswer::InTransition {
            constituents: pids.into_iter().map(|pid| pid as u32).collect(),
        }),
        Err(why) => {
            diag!("weaver-admin: the agent's cgroup: {why}");
            Err(LifecycleRefusal::BoundaryUnverified)
        }
    }
}

/// Offline operations require the ladder's complete Unloaded judgment even
/// when their caller already holds the run lock. Surviving cgroup members can
/// outlive the process that held that lock.
fn require_unloaded(config: &ServiceConfig) -> Result<(), LifecycleRefusal> {
    match unloaded_by_ladder(config)? {
        LifecycleAnswer::State {
            state: weaver_types::AgentState::Unloaded,
            ..
        } => Ok(()),
        _ => Err(LifecycleRefusal::AgentRunning),
    }
}

/// Pids as `admin.log` names them.
fn name_pids(pids: &[i32]) -> String {
    let named: Vec<String> = pids.iter().map(i32::to_string).collect();
    format!("pids [{}]", named.join(", "))
}

/// The agent's account, resolved by name as the start step needs it: the
/// uid, the agent's own group by name, never a provisioned primary, and the
/// home, per Spec section 6.
struct AgentAccount {
    uid: u32,
    gid: u32,
    /// The gate group `weaver-<name>-gate`, which the gate's door is grouped
    /// to (Spec section 6).
    gate_gid: u32,
    home: PathBuf,
}

impl AgentAccount {
    fn resolve(identity: &str) -> Result<Self, LifecycleRefusal> {
        let user = nix::unistd::User::from_name(identity)
            .ok()
            .flatten()
            .ok_or(LifecycleRefusal::BoundaryUnverified)?;
        let group = nix::unistd::Group::from_name(identity)
            .ok()
            .flatten()
            .ok_or(LifecycleRefusal::BoundaryUnverified)?;
        // **An agent made before the gate group existed carries none**, and
        // refuses here naming it, so it is taken down and made again rather
        // than served by its old door (the operator's ruling of 2026-10-08).
        let gate_name = inventory::gate_group_of(identity);
        // A lookup that fails is told apart from a group that is absent, so
        // the remedy for an absent one is never given for an unreadable
        // group database.
        let gate = match nix::unistd::Group::from_name(&gate_name) {
            Ok(Some(gate)) => gate,
            Ok(None) => {
                diag!(
                    "weaver-admin: the group {gate_name} is not provisioned, so the gate's door cannot be laid"
                );
                return Err(LifecycleRefusal::BoundaryUnverified);
            }
            Err(error) => {
                diag!(
                    "weaver-admin: the group {gate_name} could not be looked up ({error}), so the gate's door cannot be laid"
                );
                return Err(LifecycleRefusal::BoundaryUnverified);
            }
        };
        Ok(AgentAccount {
            uid: user.uid.as_raw(),
            gid: group.gid.as_raw(),
            gate_gid: gate.gid.as_raw(),
            home: user.dir,
        })
    }
}

/// **`show` answers by the ladder** (`weaver-admin-Spec` section 3; 3.0,
/// the verb table's `show` column), holding the invocation lock shared:
/// (0) `InTransition` at once where an exclusive holder stands; (i) the
/// worker's word, `Idle` or `Active` with its facts, `InTransition` while a
/// leave is pending, and `InTransition` in place of an `Unloaded` while the
/// run lock is held; (ii) `Unanswered` where the worker accepts and says
/// nothing; (iii) `InTransition` where no worker listens and the run lock is
/// held; (iv) `Unloaded` without dialing where the run lock is free.
/// **Wherever a run holds the run lock, its constituents are named**
/// (toddwbucy/WeaverWeb#15), on the worker's word and on `InTransition`
/// alike; rung (0) names none, the holder being another invocation.
fn show(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    show_then(config, |answer| answer)
}

/// `show`'s answer, handed to `beside` **while the invocation lock is held**,
/// so what `beside` reads is of the same run: no load and no unload stands
/// between the two.
fn show_then<T>(
    config: &ServiceConfig,
    beside: impl FnOnce(LifecycleAnswer) -> T,
) -> Result<T, LifecycleRefusal> {
    use verb_table::{Seen, VerbAction, WorkerSeen};
    let run_directory = config.run_directory();
    let _shared = match start::take_shared_invocation_lock(&run_directory)? {
        start::Shared::Held(lock) => lock,
        start::Shared::InTransition => {
            return Ok(beside(LifecycleAnswer::InTransition {
                constituents: Vec::new(),
            }));
        }
    };
    let (
        seen,
        WorkerSaid {
            load,
            replay,
            changes,
            fork,
        },
    ) = see_run(config)?;
    // **The constituents are read after the run lock, so an empty read is
    // read against the lock again** (Codex on #126, round 4): the last
    // member or relay can let go during the observation's failed dial, and
    // `InTransition` naming nothing over a run that is down would be false.
    // The lock free, the run is down, rung (iv); still held, something holds
    // it that the inventory does not list, and `InTransition` naming none is
    // the truthful answer.
    let in_transition = || -> Result<LifecycleAnswer, LifecycleRefusal> {
        let pids = constituents(&run_directory);
        if pids.is_empty() && !start::run_lock_held(&run_directory)? {
            return unloaded_by_ladder(config);
        }
        Ok(LifecycleAnswer::InTransition { constituents: pids })
    };
    let answer = match verb_table::act(verb_table::Verb::Show, verb_table::class_of(seen)) {
        VerbAction::ShowUnloaded => unloaded_by_ladder(config)?,
        VerbAction::ShowWorkersWord => match seen {
            Seen::RunLockHeld(WorkerSeen::Idle) => LifecycleAnswer::State {
                plan: None,
                state: weaver_types::AgentState::Idle,
                load,
                constituents: constituents(&run_directory),
                replay,
                changes,
                fork,
            },
            Seen::RunLockHeld(WorkerSeen::Active) => LifecycleAnswer::State {
                plan: None,
                state: weaver_types::AgentState::Active,
                load,
                constituents: constituents(&run_directory),
                replay,
                changes,
                fork,
            },
            // A leave pending, the one other word the table answers.
            _ => in_transition()?,
        },
        VerbAction::ShowUnanswered => return Err(LifecycleRefusal::Unanswered),
        VerbAction::ShowInTransitionConstituents => in_transition()?,
        // Rung (0) above, and no other action answers `show`.
        _ => LifecycleAnswer::InTransition {
            constituents: Vec::new(),
        },
    };
    Ok(beside(answer))
}

/// `show`'s answer, and beside it what it says of the agent's files.
fn show_said(config: &ServiceConfig) -> Result<Said, LifecycleRefusal> {
    show_then(config, |answer| {
        let stands = runs_shell_con(config);
        let shown = shown_files(config, &answer, stands, || {
            let identity = inventory::identity_for(&AgentName(config.agent.clone()));
            let (found, _) = shell_con::look_up(&shell_con::account_name(&identity));
            found.map(|account| account.uid)
        });
        Said {
            shown,
            ..Said::from(answer)
        }
    })
}

/// **What `show` says of the agent's files** (Spec section 4): `files`, what
/// shell-con told of its store, where the agent is loaded with one; and
/// `files_not_laid`, the list the latest save point names, where the
/// declaration elects no tool that works with them. Neither refuses `show`.
fn shown_files(
    config: &ServiceConfig,
    answer: &LifecycleAnswer,
    stands: bool,
    account: impl FnOnce() -> Option<u32>,
) -> Vec<(&'static str, String)> {
    use weaver_types::AgentState;
    let LifecycleAnswer::State { state, .. } = answer else {
        return Vec::new();
    };
    let mut shown = Vec::new();
    if stands {
        if matches!(state, AgentState::Idle | AgentState::Active) {
            let facts = account()
                .ok_or_else(|| "has no account to be judged by".to_string())
                .and_then(|owner| shell_con::read_facts(&config.run_directory(), owner));
            match facts {
                Ok(facts) => shown.push(("files", facts)),
                Err(why) => diag!("weaver-admin: show: shell-con's facts file {why}"),
            }
        }
        return shown;
    }
    let declaration = read_declaration_bytes(config).ok();
    if !declares_shell_con(declaration.as_deref())
        && let Ok(lines) = manifest_lines(config)
        && let Some(list) = lines
            .into_iter()
            .max_by_key(|line| line.ordinal)
            .and_then(|line| line.stamp.files)
    {
        shown.push(("files_not_laid", format!("\"{list}\"")));
    }
    shown
}

/// **A load says where the agent's files are not laid** (Spec section 4):
/// the save point it restores names a list, and the declaration elects no
/// tool that works with them.
fn say_files_not_laid(
    config: &ServiceConfig,
    verb: &'static str,
    tool_set: &[weaver_types::ToolName],
    line: &save_points::ManifestLine,
) {
    if line.stamp.files.is_some() && shell_con::elected(tool_set).is_empty() {
        record(
            config,
            verb,
            "the agent has files that are not laid, since its declaration elects no tool that \
             works with them; its save points keep them",
        );
    }
}

/// The run's constituent pids, every holder of the run lock's description,
/// per toddwbucy/WeaverWeb#15, sorted and each named once.
fn constituents(run_directory: &std::path::Path) -> Vec<u32> {
    let mut pids: Vec<u32> = start::holders(run_directory)
        .into_iter()
        .map(|holder| holder.pid as u32)
        .collect();
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// **`unload` ends whatever holds the run lock**, per Spec section 3 and its
/// row in the 3.0 verb table: where the worker answers `Idle` or `Active`, or
/// is silent, it directs leave under the leave's bound; where it answers
/// `Unloaded`, or no worker listens, no run was entered and the escalation
/// ends it, the room then published; where a leave is pending it refuses
/// `OutOfOrder`. It answers provisioned-and-unloaded only once the lock is
/// free.
fn unload(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    unload_within(config, UNLOAD_BOUNDS, false)
}

/// **The forced unload**, per Spec 3.0 (the forced unload, sole and
/// joining): sole, it directs the leave with `forced`, the gate lowered at
/// once with no drain or wind-down, the leave save point still taken, and
/// concludes by its `Left`'s row (a save point of this run published closes
/// the marker `Closed`; one not taken writes `Forced`, the next load
/// recording `ForcedUnload`); beside an `unload` it joins lock-free, and
/// beside any other holder it refuses. Where the harness refuses the forced leave `OutOfOrder`,
/// a leave pending or a run never entered, the escalation ends the run and
/// the marker reads `Forced`; where no worker listens, or the run is already
/// down, the marker is left as it stands (3.0, S0d and S8b).
fn force_unload(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    unload_within(config, UNLOAD_BOUNDS, true)
}

/// **What the lay of the agent's files adds to the enter's wait**, where the
/// enter grants shell-con: the gate lays before it answers the raise
/// (`weaver-admin-Spec` section 3).
fn enter_bound(
    load_bound: std::time::Duration,
    binding: &weaver_types::EnterBinding,
) -> std::time::Duration {
    match binding {
        weaver_types::EnterBinding::Serving {
            shell_con: Some(_), ..
        } => load_bound.saturating_add(std::time::Duration::from_millis(
            weaver_types::FILES_BOUND_MS,
        )),
        _ => load_bound,
    }
}

/// **Whether the agent's declaration elects a tool of shell-con**, and so
/// whether its leave may save files. A declaration that does not read is
/// taken to: the longer wait is the one that abandons no save.
fn declares_shell_con(declaration: Option<&[u8]>) -> bool {
    declaration
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|source| inventory::parse_declaration(source).ok())
        .is_none_or(|declared| !shell_con::elected(&declared.tool_set).is_empty())
}

/// **Whether the run that stands was given a shell-con**: its cgroup is made
/// at the load where one is elected, beneath the one the record names.
fn runs_shell_con(config: &ServiceConfig) -> bool {
    use std::os::fd::AsFd;
    agent_cgroup::open_run_directory(&config.run_directory())
        .ok()
        .and_then(|at| containment::read_record(at.as_fd(), &config.agent).ok()?)
        .and_then(|record| containment::Cgroup::open_if_present(&record.path).ok()?)
        .is_some_and(|agent| agent.child(containment::SHELL_CON).is_ok())
}

/// What a forced leave with no save point says of an agent that had files.
const FILES_GO_BACK: &str = "the unload was forced and took no save point; the next load goes back \
     to the last save point, the agent's state and its files with it";

/// Whether a leave of this agent may save files. The declaration may have
/// been edited since the load, so the run that stands is asked beside it.
fn files_elected(config: &ServiceConfig) -> bool {
    declares_shell_con(read_declaration_bytes(config).ok().as_deref()) || runs_shell_con(config)
}

/// The floor's leave bound for this agent (`weaver-types-Spec` section 3).
fn leave_bound(config: &ServiceConfig) -> std::time::Duration {
    std::time::Duration::from_millis(weaver_types::leave_bound_ms(files_elected(config)))
}

/// The unload's waits, fixed in production by Spec section 3 and passed in
/// so a test can run the same path at a test's pace.
#[derive(Clone, Copy)]
struct UnloadBounds {
    leave: std::time::Duration,
    /// What the leave's bound grows by where the agent's files are saved.
    files: std::time::Duration,
    after_left: std::time::Duration,
    term: std::time::Duration,
    kill: std::time::Duration,
}

/// Spec section 3's values: the leave's 150 seconds, thirty after `left`,
/// ten from `SIGTERM` to `SIGKILL` and five for the last read. A forced
/// unload holds the invocation lock at most 232 seconds before its
/// publication: the observation's dial 1 and answer 5, the leave's dial 1,
/// the leave 150, the escalation 45 (thirty, ten and five) and the run end's
/// containment bound 30 (6.1); a graceful one those past its declared drain
/// and wind-down bounds, or without a deadline where either is undeclared.
/// Where the declaration elects a tool of shell-con the leave has 120 more
/// for the save of the files, so 270 and 352 in all. Numbers WeaverWeb
/// builds against.
const UNLOAD_BOUNDS: UnloadBounds = UnloadBounds {
    leave: LEAVE_BOUND,
    files: std::time::Duration::from_millis(weaver_types::FILES_BOUND_MS),
    after_left: start::AFTER_LEFT,
    term: start::TERM_GRACE,
    kill: start::KILL_GRACE,
};

fn unload_within(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    forced: bool,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let run_directory = config.run_directory();
    // **One leave's bound for every wait of this verb**, the join's and the
    // wait past the seal among them.
    let bounds = if files_elected(config) {
        UnloadBounds {
            leave: bounds.leave.saturating_add(bounds.files),
            ..bounds
        }
    } else {
        bounds
    };
    let _invocation = if forced {
        match take_or_join(config, bounds)? {
            Taken::Sole(lock) => lock,
            Taken::Joined(answer) => return Ok(*answer),
        }
    } else {
        start::take_invocation_lock(&run_directory, verb_table::HolderVerb::Unload)?
    };
    // **A refused observation is silence**, `unload`'s promise being to end
    // whatever holds the lock: it directs leave as for any silent run.
    let (seen, window) = if start::run_lock_held(&run_directory)? {
        let observed = match observe(config) {
            // **A graceful unload refuses a listener that is not the
            // worker** (#98), at its first look, the run left standing; a
            // force reads it as silence and ends the run on its lock.
            Err(LifecycleRefusal::BoundaryUnverified) if !forced => {
                return Err(LifecycleRefusal::BoundaryUnverified);
            }
            observed => observed.unwrap_or(Observation::Silent),
        };
        let (worker, said) = worker_seen(observed);
        (
            verb_table::Seen::RunLockHeld(worker),
            leave_window(bounds, forced, worker, said.load.as_deref())
                .saturating_add(fork::cut_bound(said.fork.as_deref())),
        )
    } else {
        (verb_table::Seen::RunLockFree, bounds.leave)
    };
    let verb = if forced {
        verb_table::Verb::ForceUnload
    } else {
        verb_table::Verb::Unload
    };
    match verb_table::act(verb, verb_table::class_of(seen)) {
        // **The marker as it stands** (3.0, S0d x force-unload): a force on
        // an agent already down ended nothing, so the next load records the
        // cause the marker holds.
        verb_table::VerbAction::PublishRoomThenUnloaded => conclude_ended(config),
        verb_table::VerbAction::DirectLeave | verb_table::VerbAction::DirectForcedLeave => {
            leave_within(config, bounds, window, forced, false)
        }
        // **A force on a pending leave or a run never entered directs its
        // forced leave first** (3.0, outside the envelope), and only where the
        // harness refuses it `OutOfOrder` ends the run by the escalation.
        verb_table::VerbAction::ForcedLeaveElseEscalateForced => {
            leave_within(config, bounds, bounds.leave, true, true)
        }
        // **No worker listens, or none entered** (3.0, S8b): the escalation
        // ends what holds the run lock, then the S0d path publishes the room
        // as recovered, the marker as it stands.
        verb_table::VerbAction::EndByEscalation => {
            start::escalate_within(&run_directory, bounds.term, bounds.kill)?;
            conclude_ended(config)
        }
        // **An unload meeting a pending leave directs nothing** (3.0, outside
        // the envelope): the leave finishes on its own, `force-unload` being
        // the recourse.
        verb_table::VerbAction::RefuseOutOfOrder => Err(LifecycleRefusal::OutOfOrder),
        // The invocation lock is this verb's, taken above, so no other
        // holder is seen: the arms below are the table's for other verbs.
        verb_table::VerbAction::Join
        | verb_table::VerbAction::RefuseInvocationInFlight
        | verb_table::VerbAction::RefuseAgentRunning
        | verb_table::VerbAction::RefuseUnanswered
        | verb_table::VerbAction::Start
        | verb_table::VerbAction::DirectSavePoint
        | verb_table::VerbAction::DirectPlanUpdate
        | verb_table::VerbAction::NameForNextLoad
        | verb_table::VerbAction::ShowUnloaded
        | verb_table::VerbAction::ShowWorkersWord
        | verb_table::VerbAction::ShowUnanswered
        | verb_table::VerbAction::ShowInTransition
        | verb_table::VerbAction::ShowInTransitionConstituents => {
            Err(LifecycleRefusal::InvocationInFlight)
        }
    }
}

/// **The leave's window, from its direction** (Spec section 3, the leave's
/// bound; 3.0, the bounds), run from the moment the leave is sent, the
/// observation having spent its own bound. A forced leave has the leave's
/// bound. A graceful one has it past the drain and wind-down bounds the run
/// holds, read from the observation's load facts, the harness's own (so the
/// two agree by construction), with no deadline where either is undeclared,
/// a joining force the recourse. **Where the observation taught no bounds**,
/// a silent harness or a leave pending, the leave's bound alone. The sum
/// saturates: a bound past the clock reads as no deadline.
fn leave_window(
    bounds: UnloadBounds,
    forced: bool,
    worker: verb_table::WorkerSeen,
    load: Option<&weaver_types::LoadFacts>,
) -> std::time::Duration {
    use verb_table::WorkerSeen;
    if forced {
        return bounds.leave;
    }
    match worker {
        WorkerSeen::Idle | WorkerSeen::Active => {
            match load.map(|facts| (facts.drain_bound, facts.wind_down_bound)) {
                Some((Some(drain), Some(wind_down))) => bounds
                    .leave
                    .saturating_add(std::time::Duration::from_secs(drain))
                    .saturating_add(std::time::Duration::from_secs(wind_down)),
                _ => std::time::Duration::MAX,
            }
        }
        WorkerSeen::Silent
        | WorkerSeen::InTransition
        | WorkerSeen::Unloaded
        | WorkerSeen::NoSocket => bounds.leave,
    }
}

/// What the force found at the invocation lock: the lock its own, a sole
/// force, or an `unload`'s leave joined and ended.
enum Taken {
    Sole(start::InvocationLock),
    Joined(Box<LifecycleAnswer>),
}

/// How often a join refused `OutOfOrder` is sent again, per Spec section 3.
const JOIN_RETRY: std::time::Duration = std::time::Duration::from_secs(1);

/// **The force takes the lock, or reads its holder's verb and joins**
/// (Spec section 3, the forced unload, sole and joining; 3.0's verb table;
/// I1): the lock taken, it is a sole force; held by an `unload`, it joins
/// lock-free; held by anything else, or by a holder whose record cannot be
/// read, it refuses `InvocationInFlight`. A `show`'s shared hold is waited
/// out by the take itself, and a take that readers starved refuses as every
/// verb's does. A lock that frees between the take and the read, a `show`
/// that takes it there, or a joined holder that gives way to another, is
/// judged afresh.
fn take_or_join(config: &ServiceConfig, bounds: UnloadBounds) -> Result<Taken, LifecycleRefusal> {
    take_or_join_reading(config, bounds, start::read_holder)
}

/// [`take_or_join`] over a holder read, so a test can stand a `show` in the
/// gap between the refused take and the read (#125).
fn take_or_join_reading(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    mut read_holder: impl FnMut(&std::path::Path) -> Result<start::LockHolder, LifecycleRefusal>,
) -> Result<Taken, LifecycleRefusal> {
    let run_directory = config.run_directory();
    loop {
        match start::take_invocation_lock_judged(
            &run_directory,
            verb_table::HolderVerb::ForceUnload,
        ) {
            Ok(lock) => return Ok(Taken::Sole(lock)),
            // The take waited out `show`'s bound before refusing: readers
            // starved it, and it refuses as every verb does.
            Err(start::TakeRefused::Starved) => {
                return Err(LifecycleRefusal::InvocationInFlight);
            }
            Err(start::TakeRefused::Other(LifecycleRefusal::InvocationInFlight)) => {}
            Err(start::TakeRefused::Other(refusal)) => return Err(refusal),
        }
        let seen = match read_holder(&run_directory)? {
            start::LockHolder::Free => continue,
            // **A `show` took the lock after the exclusive holder the take
            // met let go** (#125): the take refused at once and waited for no
            // reader, so it takes again, its wait for readers one bound.
            start::LockHolder::Shared => continue,
            start::LockHolder::Exclusive(verb) => verb_table::Seen::Holder(verb),
        };
        match verb_table::act(verb_table::Verb::ForceUnload, verb_table::class_of(seen)) {
            verb_table::VerbAction::Join => {
                // **The run the force ends is the one [`noted_run`] reads as
                // it joins**, the cgroup record's where it writes no marker,
                // else the one the marker stands open on, read holding nothing: the conclusion and
                // the escalation's `Forced` close that run only, a load that
                // takes the lock between the holder and the force having
                // opened another (section 4, the marker-write rule (c)).
                // A marker that does not read here is read again under the
                // lock, where the conclusion or the escalation writes.
                let run = noted_run(config).ok();
                if let Some(answer) = join_within(config, bounds, &run)? {
                    return Ok(Taken::Joined(Box::new(answer)));
                }
            }
            _ => return Err(LifecycleRefusal::InvocationInFlight),
        }
    }
}

/// **The join** (Spec section 3, the forced unload, joining): `JoinLeave`
/// over the socket, lock-free. Answered `Left`, or finding no socket past the
/// seal, the force waits for the unload's conclusion; refused `OutOfOrder`,
/// the unload not yet having directed its leave, it is sent again every
/// second while the holder's verb stays `unload`, and answers none where the
/// holder gave way, for the caller to judge afresh; unanswered within the
/// leave's bound, a silent harness, it escalates.
fn join_within(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    run: &Option<RunNoted>,
) -> Result<Option<LifecycleAnswer>, LifecycleRefusal> {
    let run_directory = config.run_directory();
    loop {
        // **The join's bound runs from each join sent**: a backlog full
        // behind the harness is a busy worker, not a silent one, and is
        // dialed again inside it.
        let deadline = std::time::Instant::now() + bounds.leave;
        let mut coordination = loop {
            match dial_worker(config) {
                Ok(coordination) => break coordination,
                Err(channel::ChannelFault::NoListener) => {
                    return wait_after_seal(config, bounds, run).map(Some);
                }
                // Not the worker: no join is directed through it, and the
                // force ends the run by the escalation (#98), which acts on
                // the run lock's holders, never on whoever answered.
                Err(channel::ChannelFault::WrongPeer { .. }) => {
                    return escalate_joined(config, bounds, run).map(Some);
                }
                Err(_) if std::time::Instant::now() < deadline => {}
                Err(_) => return escalate_joined(config, bounds, run).map(Some),
            }
        };
        let ordinal = coordination.next_ordinal();
        if coordination
            .send_directive(
                ordinal,
                LifecycleDirective::JoinLeave {
                    cause: invocation_cause(),
                },
            )
            .is_err()
        {
            return escalate_joined(config, bounds, run).map(Some);
        }
        match coordination
            .recv_within(deadline.saturating_duration_since(std::time::Instant::now()))
        {
            Ok(answer) => match LeaveAnswer::of(answer.payload) {
                LeaveAnswer::Left(left) => {
                    return wait_after_left(config, bounds, run, &left).map(Some);
                }
                LeaveAnswer::Refused(LifecycleRefusal::OutOfOrder) => {
                    std::thread::sleep(JOIN_RETRY);
                    if start::read_holder(&run_directory)?
                        != start::LockHolder::Exclusive(verb_table::HolderVerb::Unload)
                    {
                        return Ok(None);
                    }
                }
                // **A join refused past the seal, or answered out of form,
                // concludes as no answer**, as the holder's leave does: the
                // run's processes ended, the marker left as it stands, the
                // refusal returned (I3). An out-of-form answer reads as
                // `Malformed`, as the sole force's does (Codex on #126,
                // round 2).
                LeaveAnswer::Refused(refusal) if follows_the_unwind(&refusal) => {
                    end_after_left(&run_directory, bounds)?;
                    return Err(refusal);
                }
                LeaveAnswer::Other => {
                    end_after_left(&run_directory, bounds)?;
                    return Err(LifecycleRefusal::Malformed);
                }
                LeaveAnswer::Refused(refusal) => return Err(refusal),
            },
            Err(_) => return escalate_joined(config, bounds, run).map(Some),
        }
    }
}

/// **The joined force answered `Left` concludes behind the holder**
/// (Spec 3.0, the conclusion: "it takes the invocation lock first"): it
/// queues on the invocation lock behind the holder, which concludes first,
/// and only then, holding the lock, waits for the run lock (the after-left
/// wait, the processes ended where they outlive it) and concludes by its own
/// `Left`, finding the marker closed where the holder did and changing
/// nothing. **The lock comes first** (Codex on #126, round 1): a force that
/// waited on the run lock first left a gap after the holder let go, in
/// which a `load` could take the lock and start a run the force then
/// answered `Unloaded` over.
fn wait_after_left(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    run: &Option<RunNoted>,
    left: &Left,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let run_directory = config.run_directory();
    let _behind =
        start::take_invocation_lock_waiting(&run_directory, verb_table::HolderVerb::ForceUnload)?;
    let run = run_noted(config, run)?;
    if let Some(answer) = behind_another_run(config, bounds, &run)? {
        return answer;
    }
    end_after_left(&run_directory, bounds)?;
    conclude_answered(config, LeaveDirected::Forced, run.run.as_deref(), left)
}

/// **Behind the lock, another run's marker is left whole** (Spec 3.0, the
/// forced unload, joining; section 4, the marker-write rule (c); the
/// Planner's ruling of 2026-10-12 on #126): a `load` that wins the lock
/// between the holder and this force, outside the envelope, opens a run the
/// force did not join. Read under the lock before anything is ended: where
/// the marker stands open on another run, the force escalates nothing and
/// writes nothing, answering `Unloaded` where the run lock frees within the
/// after-left wait and `AgentRunning` where it is still held, a run standing
/// that is not the force's, never `Unloaded` over it. Answers none where the
/// marker is this run's, closed or absent, and the force goes on.
///
/// **A run that writes no marker is told by the cgroup's record**, whichever
/// of the two runs it is: the marker beside it is an earlier run's.
fn behind_another_run(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    noted: &RunNoted,
) -> Result<Option<Result<LifecycleAnswer, LifecycleRefusal>>, LifecycleRefusal> {
    let run = noted.run.as_deref();
    let recorded = recorded_run(config);
    let of_run = |recorded: &str| Some(recorded) == run;
    let unmarked = noted.unmarked
        || recorded
            .as_ref()
            .is_some_and(|(recorded, unmarked)| *unmarked && of_run(recorded));
    let by_record =
        recorded.is_some_and(|(recorded, others)| (others || unmarked) && !of_run(&recorded));
    let another = by_record
        || (!unmarked
            && matches!(
                read_marker_or_refuse(config)?,
                Some(save_points::Marker::Open { run: ref open }) if Some(open.as_str()) != run
            ));
    if !another {
        return Ok(None);
    }
    diag!(
        "weaver-admin: the force took the lock behind another run's load; it ends nothing of that run"
    );
    Ok(Some(
        if start::wait_free(&config.run_directory(), bounds.after_left) {
            unloaded_by_ladder(config)
        } else {
            Err(LifecycleRefusal::AgentRunning)
        },
    ))
}

/// The run the joined force noted as it joined, or, where the marker did
/// not read then, the marker read now, under the lock.
fn run_noted(
    config: &ServiceConfig,
    noted: &Option<RunNoted>,
) -> Result<RunNoted, LifecycleRefusal> {
    match noted {
        Some(run) => Ok(run.clone()),
        None => noted_run(config),
    }
}

/// **The joined force waits for the unload's conclusion** (Spec section 3,
/// the forced unload, joining; 3.0, S8a x force-unload), in two waits split
/// by the run lock: while it is held, at most the leave's bound from here,
/// then the escalation; once it is free, the holder publishing, for the
/// invocation lock with no deadline and no escalation. Its answer is the
/// ladder's `Unloaded`.
fn wait_after_seal(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    run: &Option<RunNoted>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let run_directory = config.run_directory();
    if !start::wait_free(&run_directory, bounds.leave) {
        return escalate_joined(config, bounds, run);
    }
    let _behind =
        start::take_invocation_lock_waiting(&run_directory, verb_table::HolderVerb::ForceUnload)?;
    let run = run_noted(config, run)?;
    if let Some(answer) = behind_another_run(config, bounds, &run)? {
        return answer;
    }
    unloaded_by_ladder(config)
}

/// **The joined force's escalation, in two phases** (Spec section 3, S11;
/// I3): (a) the run's processes ended without the invocation lock, the kill
/// never waiting on it; (b) the lock taken behind the concluding holder and
/// the marker written `Forced` by the marker-write rule, no `Left` being
/// held: a marker the holder closed for the run, or another run's, is left
/// alone.
fn escalate_joined(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    run: &Option<RunNoted>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let run_directory = config.run_directory();
    start::escalate_within(&run_directory, bounds.term, bounds.kill)?;
    let _behind =
        start::take_invocation_lock_waiting(&run_directory, verb_table::HolderVerb::ForceUnload)?;
    let run = run_noted(config, run)?;
    if let Some(answer) = behind_another_run(config, bounds, &run)? {
        return answer;
    }
    // **The run end before the marker** (6.1; 3.0, every row that prints
    // `Unloaded` passes the run end first), under the lock, never lock-free.
    // **The escalation concludes the record's run** (6.1, ownership is the
    // record's, never the marker's): what it ended is whatever held the run
    // lock, and the cgroup they ran in is the one the record names, a load
    // killed between its record and its marker leaving the marker on an
    // earlier run. Another load that stands is caught above, by the marker.
    end_agent_cgroup(config, "force-unload", agent_cgroup::Concluding::Recorded)?;
    write_by_rule(config, run.run.as_deref(), conclusion::MarkerWrite::Forced)?;
    unloaded_by_ladder(config)
}

/// **The leave directed and concluded**, per Spec section 3: `forced` names
/// the leave's kind, and `escalate_out_of_order` the force on a pending leave
/// or a run never entered, where an `OutOfOrder` refusal is answered by the
/// escalation and a `Forced` marker rather than returned.
fn leave_within(
    config: &ServiceConfig,
    bounds: UnloadBounds,
    window: std::time::Duration,
    forced: bool,
    escalate_out_of_order: bool,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let run_directory = config.run_directory();
    // **The run the leave is directed at is noted before it goes** (Spec
    // section 8, the act record's `run`), so a refused leave, which leaves the
    // run open, still names it. It is read as every other unload path and
    // `stop` read it (`noted_run`). What does not read here notes nothing and stops nothing: every conclusion below reads it
    // again and refuses as before.
    note_standing_run(config);
    match direct_leave_within(config, window, LeaveDirected::of_unload(forced)) {
        Ok(left) => {
            // **A leave whose lock outlives the after-left wait keeps its
            // save point** (the #94 survey's S7): the escalation ends the
            // holders, and the `Left` concludes by its row as on a lock that
            // freed, so `Unloaded` is never answered over a leave save
            // point left unpublished in the room.
            end_after_left(&run_directory, bounds)?;
            let run = open_run(config)?;
            return conclude_answered(
                config,
                LeaveDirected::of_unload(forced),
                run.as_deref(),
                &left,
            );
        }
        Err(LeaveFault::Refused(LifecycleRefusal::OutOfOrder)) if escalate_out_of_order => {}
        // **A leave refused in S7 concludes as no answer** (3.0, the
        // conclusion): `DescriptorsUnusable`, or any first refusal of an
        // unwind run whole, answered at the seal with the worker exiting,
        // publishes nothing and leaves the marker open, forced or not, the
        // run's processes ended by the escalation where they still stand,
        // and the refusal returned.
        Err(LeaveFault::Refused(refusal)) if follows_the_unwind(&refusal) => {
            end_after_left(&run_directory, bounds)?;
            return Err(refusal);
        }
        // A refusal met with the run standing returns to the operator
        // unchanged: `SavePointNotTaken` above all, on which the unload does
        // not complete, the run staying open with its lock (S9), so the
        // operator retries or forces.
        Err(LeaveFault::Refused(refusal)) => return Err(refusal),
        // **A graceful unload refuses a listener that is not the worker**
        // (#98), the run left standing; a force ends the run by the
        // escalation below, which acts on the run lock's holders and never
        // on whoever answered the socket.
        Err(LeaveFault::WrongPeer) if !forced => {
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
        // The leave went unanswered inside its bound: a worker that
        // would not exit, so the escalation follows.
        Err(LeaveFault::Unanswered | LeaveFault::WrongPeer) => {}
    }
    start::escalate_within(&run_directory, bounds.term, bounds.kill)?;
    // **No `Left` is held, so the escalation writes `Forced`** (3.0, S11;
    // section 4, the marker-write rule), whichever verb escalated: `Forced`
    // names how the run ended, not who ended it, and the next load records
    // `ForcedUnload`. The room's finished files are recovered at that load.
    // The escalation concludes the record's run, as `escalate_joined` says.
    let run = open_run(config)?;
    end_agent_cgroup(config, verb_of(forced), agent_cgroup::Concluding::Recorded)?;
    write_by_rule(config, run.as_deref(), conclusion::MarkerWrite::Forced)?;
    unloaded_by_ladder(config)
}

/// The verb `admin.log` names for an unload.
fn verb_of(forced: bool) -> &'static str {
    if forced { "force-unload" } else { "unload" }
}

/// The answer an unload gives where the run has ended.
fn unloaded_answer() -> LifecycleAnswer {
    LifecycleAnswer::State {
        plan: None,
        state: weaver_types::AgentState::Unloaded,
        load: None,
        constituents: Vec::new(),
        replay: None,
        changes: None,
        fork: None,
    }
}

/// The `Left` a leave answered, whole: the save point it names, and the
/// leave's state at its end (`forced`, `no_state`), which the conclusion
/// reads.
#[derive(Debug, Clone, PartialEq)]
struct Left {
    save_point: Option<weaver_types::SavePointReport>,
    forced: bool,
    no_state: bool,
}

/// What a leave's dialer was answered: its `Left`, a refusal, or anything
/// else, which is malformed.
enum LeaveAnswer {
    Left(Left),
    Refused(LifecycleRefusal),
    Other,
}

impl LeaveAnswer {
    fn of(payload: weaver_types::Payload) -> Self {
        match payload {
            weaver_types::Payload::Answer(LifecycleAnswer::Left {
                save_point,
                forced,
                no_state,
                fork_cut,
            }) => {
                fork::note_cut(fork_cut);
                LeaveAnswer::Left(Left {
                    save_point,
                    forced,
                    no_state,
                })
            }
            weaver_types::Payload::Refusal(refusal) => LeaveAnswer::Refused(refusal),
            _ => LeaveAnswer::Other,
        }
    }
}

/// **A refusal the harness answers after the unwind**, per Spec 3.0 (the
/// conclusion: a leave refused in S7) and `weaver-coordinator-Spec` section 6:
/// the unwind runs whole, `unload` included, and its first refusal (the
/// drain's `DescriptorsUnusable`, the lower's or a release's) is answered to
/// every dialer at the seal, the worker exiting. The refusals a leave meets
/// with the run standing are named: `OutOfOrder` (never entered, or a leave
/// pending), `SavePointNotTaken` (S9), `ActivityNotAtRest` and
/// `Unauthorized`; any other follows the unwind.
fn follows_the_unwind(refusal: &LifecycleRefusal) -> bool {
    !standing_leave_refusal(refusal)
}

fn standing_leave_refusal(refusal: &LifecycleRefusal) -> bool {
    matches!(
        refusal,
        LifecycleRefusal::OutOfOrder
            | LifecycleRefusal::SavePointNotTaken { .. }
            | LifecycleRefusal::ActivityNotAtRest
            | LifecycleRefusal::Unauthorized
    )
}

/// Paired serving capture accepts only the failed-unwind outcomes in ADMIN-SAVE.
/// FailedRun has no current worker producer; retain it as defensive evidence,
/// never as authority for the publisher's artifact identities or locations.
fn terminal_unwind_refusal(refusal: &weaver_types::state_flow::capture::CaptureRefusal) -> bool {
    use weaver_types::state_flow::capture::{CaptureRefusal, SaveRefusal};
    matches!(
        refusal,
        CaptureRefusal::Lifecycle(
            LifecycleRefusal::Malformed
                | LifecycleRefusal::DescriptorsUnusable
                | LifecycleRefusal::OrganRefused {
                    organ: weaver_types::RefusingOrgan::Gate,
                    ..
                }
        ) | CaptureRefusal::Save(SaveRefusal::FailedRun { .. })
    )
}

/// **The run's processes end within the after-left wait, or are ended**
/// (Spec section 3, the after-left wait; S11's phase (a), lock-free): the
/// worker exits after its answer, and whatever still holds the run lock past
/// the wait is escalated.
fn end_after_left(
    run_directory: &std::path::Path,
    bounds: UnloadBounds,
) -> Result<(), LifecycleRefusal> {
    if !start::wait_free(run_directory, bounds.after_left) {
        start::escalate_within(run_directory, bounds.term, bounds.kill)?;
    }
    Ok(())
}

/// **Any caller answered `Left` concludes, by rule** (Spec 3.0, the
/// conclusion and its outcome table; section 4, the marker-write rule; I1,
/// I2, I4), the invocation lock held and the run lock free. `run` is the run
/// the caller ended, the one the marker stood open on when it acted. **The
/// marker is read first**: open on another run, or closed for this one,
/// clean or forced, it is left alone and the caller answers `Unloaded`, so
/// the conclusion is idempotent per run. Otherwise the `Left` is classified
/// by the table's keys, the reported save point published where its row
/// orders it, and the marker written as its row gives. The rollback's row
/// is the load's (`roll_back`). `directed` is the leave's kind as the
/// caller directed it, which with the kind its `Left` ended in decides the
/// shell-con's signal (6.1).
fn conclude_answered(
    config: &ServiceConfig,
    directed: LeaveDirected,
    run: Option<&str>,
    left: &Left,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    conclude_answered_as(config, "unload", directed, run, left)
}

/// [`conclude_answered`], `admin.log` naming `verb`: `unload`'s, or `seed`'s
/// for its `Seeding` run's leave (Spec section 4, step 6).
fn conclude_answered_as(
    config: &ServiceConfig,
    verb: &'static str,
    directed: LeaveDirected,
    run: Option<&str>,
    left: &Left,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let directed = directed.as_ended(left);
    let held_files = runs_shell_con(config);
    // **A run no marker names concludes the record's** (6.1, ownership),
    // as the escalation's conclusion does, so this path too passes the run
    // end before it prints.
    let Some(run) = run else {
        end_agent_cgroup_after_left(config, verb, directed, agent_cgroup::Concluding::Recorded)?;
        return unloaded_by_ladder(config);
    };
    // **The run end comes first, under the lock, the run lock free** (6.1;
    // 3.0, the conclusion): it ends the cgroup only where the record names
    // it made for this run, and a refusal publishes nothing and writes no
    // marker. Where the marker-write rule leaves the marker alone, nothing
    // is published and the answer is the ladder's.
    end_agent_cgroup_after_left(config, verb, directed, agent_cgroup::Concluding::Run(run))?;
    if !matches!(
        read_marker_or_refuse(config)?,
        Some(save_points::Marker::Open { run: ref open }) if open == run
    ) {
        return unloaded_by_ladder(config);
    }
    let seen = conclusion::Seen {
        rollback: None,
        territory_judged: !config.territory_unjudged,
        forced: left.forced,
        no_state: left.no_state,
        reported: left.save_point.as_ref().map(|report| conclusion::Reported {
            this_run: report.event_run.0 == run,
        }),
    };
    let Ok(kind) = conclusion::classify(seen) else {
        // A `Left` the table lacks is a defect (section 10): nothing is
        // written, the marker standing open for the next load's reset.
        diag!("weaver-admin: the leave answered a Left the outcome table lacks: {left:?}");
        record(config, verb, "refused: a Left the outcome table lacks");
        return Err(LifecycleRefusal::Malformed);
    };
    // **The person is told that the files go back** (3.0): the answer is
    // `Unloaded`, which does not say it.
    if held_files && kind == conclusion::LeftKind::ForcedNotTaken {
        diag!("weaver-admin: {FILES_GO_BACK}");
        record(config, verb, FILES_GO_BACK);
    }
    let outcome = match conclusion::conclude(kind) {
        conclusion::Conclusion::Settled(outcome) => outcome,
        conclusion::Conclusion::Publish {
            this_run,
            publication,
        } => {
            // **A report of another run publishes as recovered** (S17, row
            // 5): the room is published with no report, so the file takes no
            // position and no leave arrival.
            let reports: Vec<_> = match publication {
                conclusion::Publication::Reported => left
                    .save_point
                    .iter()
                    .cloned()
                    .map(|report| (report, save_points::Arrival::Leave))
                    .collect(),
                conclusion::Publication::Recovered => Vec::new(),
            };
            let published = publish_from_room(config, &AgentName(config.agent.clone()), &reports);
            let landed = unpublished_leave(&reports, &published).is_none();
            if !this_run {
                diag!(
                    "weaver-admin: the leave reported a save point of another run than the one the marker stands open on; its file publishes as recovered and the marker stays open"
                );
                record(
                    config,
                    verb,
                    "the leave's save point is not this run's; its file publishes as recovered and the marker stays open",
                );
            }
            conclusion::after_publication(this_run, landed)
        }
    };
    write_by_rule(config, Some(run), outcome.marker)?;
    // **Save points are removed only here** (Spec section 4, the save points
    // kept): at a clean unload whose own save point is on the drive, which is
    // when the marker closes over a save point reported.
    if verb == "unload"
        && matches!(directed, LeaveDirected::Graceful)
        && left.save_point.is_some()
        && matches!(outcome.marker, conclusion::MarkerWrite::Closed)
    {
        remove_past_the_newest(config);
    }
    match outcome.printed {
        conclusion::Printed::Unloaded => unloaded_by_ladder(config),
        conclusion::Printed::SavePointNotTakenPublished => {
            diag!(
                "weaver-admin: the leave's save point did not publish; the marker stays open and the unload does not complete"
            );
            record(
                config,
                verb,
                "refused: the leave's save point did not publish",
            );
            Err(LifecycleRefusal::SavePointNotTaken {
                missed: weaver_types::SavePointLeg::Published,
            })
        }
        // The load's own row, never classified here.
        conclusion::Printed::LoadsOwnRefusal => Err(LifecycleRefusal::Malformed),
    }
}

/// **The save points past the newest ones, removed** (Spec section 4, the
/// save points kept). The unload is done by then, so nothing here refuses it:
/// what stopped the removal is one line of `admin.log`.
fn remove_past_the_newest(config: &ServiceConfig) {
    let mut said = |what: &str| record(config, "unload", what);
    let opened = config.territory_fd().and_then(|territory| {
        Ok((
            save_points::kept::read(territory, config.access_gid)?,
            config.save_points_fd()?,
        ))
    });
    let (kept, directory) = match opened {
        Ok(opened) => opened,
        Err(refusal) => {
            return said(&format!(
                "no save point is removed: {}",
                surface::render_refusal(&refusal)
            ));
        }
    };
    let owner = save_points::ROOT;
    // #118: a test-only hook, kept beside the production code it observes.
    #[cfg(test)]
    let owner = TEST_PUBLICATION
        .with(std::cell::Cell::get)
        .map_or(owner, |(_, owner)| owner);
    save_points::kept::remove_past_the_newest(directory, owner, &kept, &mut said);
}

/// **Section 4's marker-write rule**, for the writes that close a run: under
/// the invocation lock, the caller's; the marker read first; one naming
/// another run, or already closed for `run`, left alone; otherwise written.
/// `AsFound` and `LeaveOpen` write nothing, and `Open` is the rollback's, not
/// a close.
fn write_by_rule(
    config: &ServiceConfig,
    run: Option<&str>,
    write: conclusion::MarkerWrite,
) -> Result<(), LifecycleRefusal> {
    let marker = |run: &str| match write {
        conclusion::MarkerWrite::Closed => Some(save_points::Marker::Closed { run: run.into() }),
        conclusion::MarkerWrite::Forced => Some(save_points::Marker::Forced { run: run.into() }),
        conclusion::MarkerWrite::AsFound
        | conclusion::MarkerWrite::LeaveOpen
        | conclusion::MarkerWrite::Open => None,
    };
    let Some(run) = run else { return Ok(()) };
    let Some(marker) = marker(run) else {
        return Ok(());
    };
    match read_marker_or_refuse(config)? {
        Some(save_points::Marker::Open { run: open }) if open == run => {}
        _ => return Ok(()),
    }
    // **A marker that does not write refuses the verb**, at this end as at
    // the load's: the run is gone either way, and the operator reads that
    // the next load will record a reset the marker could not say, rather
    // than an unload answered as recorded.
    save_points::write_marker(&config.root, Some(&marker)).map_err(|e| {
        diag!(
            "weaver-admin: the clean-unload marker in {} does not write at the unload: {e}",
            config.root.display()
        );
        record(config, "marker", &format!("not written: {e}"));
        LifecycleRefusal::BoundaryUnverified
    })
}

/// **The run a verb acts on**, and whether it writes no clean-unload marker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct RunNoted {
    run: Option<String>,
    unmarked: bool,
}

impl RunNoted {
    /// A run whose marker stands or stood, as every serving run's does.
    fn marked(run: &str) -> RunNoted {
        RunNoted {
            run: Some(run.to_string()),
            unmarked: false,
        }
    }
}

/// **The run the agent's cgroup was made for**, by its record in the run
/// directory, and whether it writes no marker. None where no record stands,
/// the run directory not made included.
///
/// **A record that does not read is none here**, so the marker alone judges
/// and a force still ends the run by the run lock's holder. The run's end
/// reads the record for itself, and refuses `BoundaryUnverified` on one that
/// does not read, before a marker is written.
fn recorded_run(config: &ServiceConfig) -> Option<(String, bool)> {
    use std::os::fd::AsFd;
    let run_directory = config.run_directory();
    if !run_directory.exists() {
        return None;
    }
    agent_cgroup::open_run_directory(&run_directory)
        .map_err(|_| ())
        .and_then(|opened| containment::read_record(opened.as_fd(), &config.agent))
        .unwrap_or_else(|()| {
            diag!("weaver-admin: the cgroup record does not read, or names anything but this agent's cgroup; the run is told by the marker alone");
            None
        })
        .map(|record| (record.run, record.unmarked))
}

/// **The run that stands, or stood last** (section 4, the marker-write rule):
/// the cgroup record's where it says that its run writes no marker, since the
/// marker is then an earlier run's and that run is not this verb's to close;
/// else the run the marker stands open on.
fn noted_run(config: &ServiceConfig) -> Result<RunNoted, LifecycleRefusal> {
    let noted = match recorded_run(config) {
        Some((run, true)) => RunNoted {
            run: Some(run),
            unmarked: true,
        },
        _ => RunNoted {
            run: match read_marker_or_refuse(config)? {
                Some(save_points::Marker::Open { run }) => Some(run),
                _ => None,
            },
            unmarked: false,
        },
    };
    // The run a directed verb touches, the record's `run` (Spec section 8).
    if let Some(run) = noted.run.as_deref() {
        acts::note_run(run);
    }
    Ok(noted)
}

/// [`noted_run`]'s run alone.
fn open_run(config: &ServiceConfig) -> Result<Option<String>, LifecycleRefusal> {
    Ok(noted_run(config)?.run)
}

/// **The standing run noted for the act's record, quietly** (Spec section 8):
/// what does not read notes nothing and refuses nothing here.
fn note_standing_run(config: &ServiceConfig) {
    let run = match recorded_run(config) {
        Some((run, true)) => Some(run),
        _ => match save_points::load_marker(&config.root) {
            Ok(Some(save_points::Marker::Open { run })) => Some(run),
            _ => None,
        },
    };
    if let Some(run) = run {
        acts::note_run(&run);
    }
}

/// **An unload that finds the run already ended publishes the room first**
/// (the #94 survey's S11), per Spec section 3: after an unload refused
/// `SavePointNotTaken` naming `published`, the leave's save point stands in
/// the room and the operator retries, plainly or forced. A publication that
/// refuses or leaves a file refuses `published` again. **The marker is left
/// as it stands** (3.0, S0d and S8b x force-unload): with the run gone,
/// nothing tells a leave whose publication failed from a run that crashed,
/// and a force on a run already ended ended nothing, so the next load
/// records the cause the marker holds, `NoCleanUnload` on an open one: a
/// conservative label, never a false one. A retry after `published` may so
/// record a reset over a leave that did take its save point; the leave's
/// provenance in the marker is the lifecycle act's.
fn conclude_ended(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    // **An ended run's leftovers are killed whole first** (3.0, S0d; 6.1):
    // the run end of the run its record names, before the publication.
    end_agent_cgroup(config, "unload", agent_cgroup::Concluding::Recorded)?;
    let not_published = || {
        record(
            config,
            "unload",
            "refused: the room's save points did not publish",
        );
        LifecycleRefusal::SavePointNotTaken {
            missed: weaver_types::SavePointLeg::Published,
        }
    };
    let (_, deferred) = publish_from_room_noting(config, &AgentName(config.agent.clone()), &[])
        .map_err(|_| not_published())?;
    if deferred {
        return Err(not_published());
    }
    unloaded_by_ladder(config)
}

/// **The leave's save point that did not publish**, per Spec section 3: the
/// digest of a reported leave save point that is not among the lines the
/// publication answered, or none where no save point was reported (a forced
/// leave, or no member standing) or every reported one published.
fn unpublished_leave(
    reports: &[(weaver_types::SavePointReport, save_points::Arrival)],
    published: &Result<Vec<save_points::ManifestLine>, LifecycleRefusal>,
) -> Option<String> {
    reports
        .iter()
        .map(|(report, _)| &report.save_point)
        .find(|digest| {
            !matches!(published, Ok(lines) if lines.iter().any(|line| &line.digest == *digest))
        })
        .cloned()
}

/// **Publish the member's finished save points into the territory's
/// save-points directory**, per Spec section 6, from the room the territory
/// holds: the member's uid from the account database by its derived name and
/// the room through the territory's descriptor, the declaration never read.
/// The lines appended are logged.
fn publish_from_room(
    config: &ServiceConfig,
    agent: &AgentName,
    reports: &[(weaver_types::SavePointReport, save_points::Arrival)],
) -> Result<Vec<save_points::ManifestLine>, LifecycleRefusal> {
    publish_from_room_noting(config, agent, reports).map(|(lines, _)| lines)
}

/// `publish_from_room`, answering besides the lines whether the room still
/// holds save points the publication left for a later verb, past the cap or
/// the free space (Codex on #94, at ab8acef).
fn publish_from_room_noting(
    config: &ServiceConfig,
    agent: &AgentName,
    reports: &[(weaver_types::SavePointReport, save_points::Arrival)],
) -> Result<(Vec<save_points::ManifestLine>, bool), LifecycleRefusal> {
    // **The publication needs the member's uid and the room, and never the
    // declaration** (the #94 survey's S8): it runs after a run has ended,
    // at an unload and a `save-point`, where a declaration saved invalid
    // while the run stood, or a box step swapping a binary, would otherwise
    // strand the leave's save point. The member's uid is the account
    // database's, by the derived name; a member stands where its room does.
    admissible(config, agent)?;
    // **A force over an unjudged territory publishes nothing** (K5): the
    // room's files wait for a load, which judges the territory first.
    if config.territory_unjudged {
        return Ok((Vec::new(), false));
    }
    // #118: a test-only hook, kept beside the production code it observes.
    #[cfg(test)]
    if let Some((member, owner)) = TEST_PUBLICATION.with(std::cell::Cell::get) {
        return publish_room_as(config, member, owner, reports);
    }
    let member = match nix::unistd::User::from_name(&inventory::member_identity_for(agent)) {
        Ok(Some(user)) => user.uid.as_raw(),
        Ok(None) => return Ok((Vec::new(), false)),
        Err(e) => {
            diag!("weaver-admin: the member's account does not read ({e}); nothing is published");
            record(
                config,
                "publish",
                "refused: the member's account does not read",
            );
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
    };
    publish_room_as(config, member, save_points::ROOT, reports)
}

// The member and manifest owner a test's publication runs as, this box
// holding no agent accounts; production reads the account database.
// #118: a test-only hook, kept beside the production code it observes.
#[cfg(test)]
thread_local! {
    static TEST_PUBLICATION: std::cell::Cell<Option<(u32, save_points::Owner)>> =
        const { std::cell::Cell::new(None) };
}

/// The publication from the territory's room as the member `member`, the
/// uid production reads from the account database, with the manifest
/// `owner`'s, root's in production; a test sets both to its own.
fn publish_room_as(
    config: &ServiceConfig,
    member: u32,
    owner: save_points::Owner,
    reports: &[(weaver_types::SavePointReport, save_points::Arrival)],
) -> Result<(Vec<save_points::ManifestLine>, bool), LifecycleRefusal> {
    // The room is the territory's own entry, opened through the territory's
    // descriptor.
    let room = match config.territory_fd().and_then(save_points::open_room) {
        Ok(Some(room)) => room,
        Ok(None) => return Ok((Vec::new(), false)),
        Err(refusal) => {
            record(
                config,
                "publish",
                &format!("refused: {}", surface::render_refusal(&refusal)),
            );
            return Err(refusal);
        }
    };
    let directory = match config.save_points_fd() {
        Ok(directory) => directory,
        Err(refusal) => {
            record(
                config,
                "publish",
                &format!("refused: {}", surface::render_refusal(&refusal)),
            );
            return Err(refusal);
        }
    };
    let mut finished = None;
    let published = save_points::publish_counting(
        std::os::fd::AsFd::as_fd(&room),
        member,
        directory,
        config.file_owner(),
        owner,
        reports,
        &mut finished,
    );
    // **Every scan records the room's count** (S16, the operator's ruling of
    // 2026-10-14 on #140; Spec section 6), so the provisional bound can be
    // judged from what rooms hold.
    if let Some(count) = finished {
        record(config, "publish", &room_count_outcome(count));
    }
    match published {
        Ok((lines, deferred)) => {
            for line in &lines {
                record(
                    config,
                    "publish",
                    &format!(
                        "{} ordinal {} {}",
                        line.name,
                        line.ordinal,
                        line_arrival(line)
                    ),
                );
            }
            Ok((lines, deferred))
        }
        Err(refusal) => {
            record(
                config,
                "publish",
                &format!("refused: {}", surface::render_refusal(&refusal)),
            );
            Err(refusal)
        }
    }
}

/// The `publish` line's outcome naming the room's finished-name count, in the
/// one form the lifecycle verification reads: `the room holds <n> finished
/// names`, or `more than <bound>` where the scan refused past it.
fn room_count_outcome(count: usize) -> String {
    if count > save_points::ROOM_SCAN_BOUND {
        format!(
            "the room holds more than {} finished names",
            save_points::ROOM_SCAN_BOUND
        )
    } else {
        format!("the room holds {count} finished names")
    }
}

fn line_arrival(line: &save_points::ManifestLine) -> &'static str {
    match line.arrived {
        save_points::Arrival::Leave => "at the leave",
        save_points::Arrival::Demand => "on demand",
        save_points::Arrival::Recovered => "recovered from the room",
        save_points::Arrival::Restore => "named at a restore",
    }
}

/// **The marker, or the verb's refusal** (the custody audit's G8): a marker
/// that stands and does not read refuses `BoundaryUnverified` naming it, at
/// the load and at the unload alike, never read as no marker.
fn read_marker_or_refuse(
    config: &ServiceConfig,
) -> Result<Option<save_points::Marker>, LifecycleRefusal> {
    save_points::load_marker(&config.root).map_err(|why| {
        diag!(
            "weaver-admin: the clean-unload marker in {}: {why}",
            config.root.display()
        );
        record(config, "marker", &format!("does not read: {why}"));
        LifecycleRefusal::BoundaryUnverified
    })
}

/// Why a directed leave did not answer `Left`.
enum LeaveFault {
    Refused(LifecycleRefusal),
    Unanswered,
    /// The dial met a listener that is not the worker (#98): no leave was
    /// directed through it.
    WrongPeer,
}

/// **The three leaves admin directs**, each one wire shape: the graceful
/// unload's, the force's, and a load's rollback, forced by definition. A
/// rollback that is not forced is never sent, so it cannot be spelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LeaveDirected {
    Graceful,
    Forced,
    Rollback,
}

impl LeaveDirected {
    /// The verb's leave: forced where the operator forced it.
    fn of_unload(forced: bool) -> Self {
        if forced { Self::Forced } else { Self::Graceful }
    }

    /// **The leave as it ended**: a leave directed graceful can turn forced
    /// while it stands (a joined force), and its `Left` says so (I2).
    fn as_ended(self, left: &Left) -> Self {
        match self {
            Self::Graceful => Self::of_unload(left.forced),
            directed => directed,
        }
    }
}

/// Directs leave, graceful, forced or a rollback, and waits for its answer
/// `window` from the send, the dial spending nothing of it, `Duration::MAX`
/// waiting without a deadline. **The answer names
/// the leave's save point**, per `weaver-admin-coordinator-contract` section 3, none
/// where none was taken (a rollback, a run with no state to keep, or a forced
/// leave whose save point missed), so the publication that follows carries the
/// event's position.
fn direct_leave_within(
    config: &ServiceConfig,
    window: std::time::Duration,
    leave: LeaveDirected,
) -> Result<Left, LeaveFault> {
    let (forced, rollback) = match leave {
        LeaveDirected::Graceful => (false, false),
        LeaveDirected::Forced => (true, false),
        LeaveDirected::Rollback => (true, true),
    };
    let mut coordination = match dial_worker(config) {
        Ok(coordination) => coordination,
        Err(channel::ChannelFault::WrongPeer { .. }) => return Err(LeaveFault::WrongPeer),
        Err(_) => return Err(LeaveFault::Unanswered),
    };
    let ordinal = coordination.next_ordinal();
    coordination
        .send_directive(
            ordinal,
            LifecycleDirective::Leave {
                cause: invocation_cause(),
                forced,
                rollback,
            },
        )
        .map_err(|_| LeaveFault::Unanswered)?;
    match coordination.recv_within(window) {
        Ok(answer) => match LeaveAnswer::of(answer.payload) {
            LeaveAnswer::Left(left) => Ok(left),
            LeaveAnswer::Refused(refusal) => Err(LeaveFault::Refused(refusal)),
            LeaveAnswer::Other => Err(LeaveFault::Refused(LifecycleRefusal::Malformed)),
        },
        Err(_) => Err(LeaveFault::Unanswered),
    }
}

/// **`stop` is a conveyance and its answer is a relay**, per Spec section 3,
/// under the stop's own bound: a worker that accepts stop and answers nothing
/// is not ended, a stop being no unload, and the verb refuses `Unanswered`.
fn stop(config: &ServiceConfig) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let _invocation =
        start::take_invocation_lock(&config.run_directory(), verb_table::HolderVerb::Stop)?;
    // **The run a stop is directed at, for its record** (Spec section 8),
    // read quietly: the stop is a conveyance, and the marker refuses it
    // nothing.
    note_standing_run(config);
    let mut coordination = dial_worker(config).map_err(|fault| match fault {
        channel::ChannelFault::WrongPeer { .. } => LifecycleRefusal::BoundaryUnverified,
        _ => LifecycleRefusal::NoResidency,
    })?;
    stop_exchange::ask(&mut coordination, invocation_cause())
}

/// **One line of the operations log**, per Spec section 8: the wall time,
/// the command line, the caller's uid, what was asked, and the outcome. A
/// log that cannot open costs the line,
/// never the verb.
fn record(config: &ServiceConfig, verb: &'static str, outcome: &str) {
    record_laid(config, verb, outcome, None, None, Vec::new())
}

/// [`record`], with an install's laid sha256 and byte count.
fn record_laid(
    config: &ServiceConfig,
    verb: &'static str,
    outcome: &str,
    laid: Option<(String, u64)>,
    entries: Option<weaver_types::SeedEntries>,
    after: Vec<String>,
) {
    record_laid_into(
        config,
        verb,
        outcome,
        laid,
        None,
        entries,
        after,
        None,
        None,
        &mut std::io::stderr(),
    );
}

/// [`record_laid`], what the line cannot carry written to `lost`. **What
/// failed after a commit outlives a lost line** (Spec section 4, the adopt's
/// step 5): where
/// admin.log is not written, does not open or does not take the line, each
/// `after` line is written to `lost` (standard error), since it may be the
/// only word that a committed config is not yet durable. Standard output and
/// the answer are the caller's and do not change.
#[allow(clippy::too_many_arguments)]
fn record_laid_into(
    config: &ServiceConfig,
    verb: &'static str,
    outcome: &str,
    laid: Option<(String, u64)>,
    schema: Option<log::SchemaLogged>,
    entries: Option<weaver_types::SeedEntries>,
    after: Vec<String>,
    timed: Option<log::Timed>,
    queued: Option<acts::Queuing>,
    lost: &mut dyn std::io::Write,
) {
    let mut lose = |why: String| {
        let _ = writeln!(lost, "weaver-admin: {why}");
        for line in &after {
            let _ = writeln!(lost, "weaver-admin: {verb}: after the commit: {line}");
        }
    };
    // An unjudged territory is written nothing (K5): the line goes to
    // standard error alone.
    if config.territory_unjudged {
        lose(format!(
            "{verb}: {outcome} (the territory did not judge; admin.log not written)"
        ));
        return;
    }
    let Ok(mut operations) =
        log::OperationsLog::open(&config.admin_log(), Some(config.file_owner()))
    else {
        lose(format!("admin.log did not open; the {verb} line is lost"));
        return;
    };
    let recorded = operations.record(&log::Act {
        verb,
        agent: config.agent.clone(),
        command: format!("weaver-admin {verb} {}", config.agent),
        uid: invocation_cause().uid,
        outcome: outcome.to_string(),
        spu: (verb == "load").then(|| config.spu.display().to_string()),
        laid,
        entries,
        after: after.clone(),
        schema,
        // The final line alone takes the act's note, so an intermediate line
        // leaves it for the final one.
        emptied: timed.is_some() && conversations::take_emptied(),
        held: timed.as_ref().and_then(|_| held_turn::take_noted()),
        setting: timed.as_ref().and_then(|_| conversations::take_setting()),
        named: timed.as_ref().and_then(|_| loop_folder::take_named()),
        timed,
        queued,
    });
    if let Err(e) = recorded {
        lose(format!("admin.log did not take the {verb} line ({e})"));
    }
}

/// The base the agents' roots stand under where `WEAVER_ADMIN_CONFIG` is unset.
const DEFAULT_BASE: &str = "/etc/weaver/admin";

/// **One agent's configuration, from that agent's root and nothing shared**,
/// per Spec section 9 and the operator's ruling of 2026-10-01 that admin is
/// one agent's organ. `WEAVER_ADMIN_CONFIG` names the base, `/etc/weaver/admin`
/// where it is unset, and the agent's root is `<base>/<agent>/`. The name is
/// judged before the path is built, the root existing is the admission, and
/// the root must be root's and closed to every other writer before a value is
/// read from it, since what it names runs under the agent's identity.
fn load_service_config(
    agent: &AgentName,
    forced: bool,
    state_disk_asked: bool,
) -> Result<ServiceConfig, LifecycleRefusal> {
    if !well_formed(&agent.0) {
        return Err(LifecycleRefusal::NoSuchAgent);
    }
    let base = std::env::var_os("WEAVER_ADMIN_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BASE));
    // **The root existing is the admission, before anything is resolved**
    // (Spec section 9): a name with no root is no agent, and answers
    // `NoSuchAgent` at every verb, a force's included, rather than the
    // `BoundaryUnverified` its absent groups would answer below.
    admit_root(&base.join(&agent.0))?;
    // **The access group and the state group are resolved by name** (Codex
    // on #94, and the operator's ruling of 2026-10-08 on #1), as the trace
    // door and the reader's judgment resolve them: the territory's group is
    // judged against the state group and `save-points/`'s against the access
    // group, never taken as they stand.
    let group_name = format!("{}-admin", inventory::identity_for(agent));
    let state_name = inventory::member_identity_for(agent);
    let access = nix::unistd::Group::from_name(&group_name).ok().flatten();
    let state = nix::unistd::Group::from_name(&state_name).ok().flatten();
    let resolved = match (access, state) {
        (Some(access), Some(state)) => TerritoryGroups {
            access: access.gid.as_raw(),
            state: state.gid.as_raw(),
        }
        .distinct(),
        (None, _) => Err(format!("the access group {group_name} is not provisioned")),
        (_, None) => Err(format!("the state group {state_name} is not provisioned")),
    };
    let groups = match resolved {
        Ok(groups) => Some(groups),
        Err(cause) => {
            diag!("weaver-admin: {cause}");
            // **A force does not wait on the territory** (K5): without its
            // groups the territory cannot be judged, and the force goes on
            // without it.
            if !forced {
                return Err(LifecycleRefusal::BoundaryUnverified);
            }
            None
        }
    };
    load_service_config_judged(&base, &agent.0, 0, groups, forced, state_disk_asked)
}

/// **The territory's two groups**, on the operator's ruling of 2026-10-08 on
/// #1: the state group `weaver-<agent>-state`, the member's primary group,
/// which the territory is grouped to for passage, and the access group
/// `weaver-<agent>-admin`, which the files beneath it are grouped to for
/// reading. The agent's own uid holds neither.
#[derive(Debug, Clone, Copy)]
struct TerritoryGroups {
    access: u32,
    state: u32,
}

impl TerritoryGroups {
    /// **The two groups are two, and neither is root's** (#99 area 2, H2):
    /// one gid for both would let the member read the declaration, the logs
    /// and every published save point, every judgment still passing.
    fn distinct(self) -> Result<Self, String> {
        if self.access == self.state || self.access == 0 || self.state == 0 {
            return Err(format!(
                "the access group (gid {}) and the state group (gid {}) are not two \
                 groups apart from root's",
                self.access, self.state
            ));
        }
        Ok(self)
    }
}

/// The judgments under one group for both, as the suite's own uid holds no
/// second group it can rely on; a test of the two apart calls
/// `load_service_config_with`.
// #118: a test-only hook, kept beside the production code it observes.
#[cfg(test)]
fn load_service_config_at(
    base: &std::path::Path,
    agent: &str,
    owner: u32,
    access_gid: u32,
) -> Result<ServiceConfig, LifecycleRefusal> {
    load_service_config_with(
        base,
        agent,
        owner,
        TerritoryGroups {
            access: access_gid,
            state: access_gid,
        },
    )
}

/// The judgments in Spec section 9's order, against `owner` for the root's
/// files, which production fixes at uid 0 and a test sets to its own uid: the
/// root admitted and closed, its ancestors closed, its entries closed, its
/// values read, then the agent's territory judged against `groups`, which
/// production resolves by name and a test sets to its own, and
/// `library-path` judged as the root is.
// #118: a test-only hook, kept beside the production code it observes.
#[cfg(test)]
fn load_service_config_with(
    base: &std::path::Path,
    agent: &str,
    owner: u32,
    groups: TerritoryGroups,
) -> Result<ServiceConfig, LifecycleRefusal> {
    load_service_config_judged(base, agent, owner, Some(groups), false, true)
}

/// The judgments, with the territory's judgment required except for a
/// `force-unload` (the operator's ruling of 2026-10-08 on #99, K5): there a
/// territory that does not judge, or whose groups did not resolve, leaves
/// the configuration marked `territory_unjudged` rather than refusing, so
/// the force always ends the run. The root and its ancestors are judged for
/// every verb, the force's included: they name what this crate runs.
fn load_service_config_judged(
    base: &std::path::Path,
    agent: &str,
    owner: u32,
    groups: Option<TerritoryGroups>,
    forced: bool,
    state_disk_asked: bool,
) -> Result<ServiceConfig, LifecycleRefusal> {
    let root = base.join(agent);
    judge_root(&root, owner)?;
    let root = judge_ancestors(&root, &[owner, 0])?;
    // **The retired keys first** (#107): a retired name standing as a
    // directory or a link would otherwise meet `judge_entries`' generic
    // refusal and never be named.
    refuse_retired_keys(&root, agent)?;
    judge_entries(&root, owner)?;
    let mut config = load_service_config_from(&root, agent).map_err(|failure| {
        diag!("weaver-admin: {failure}");
        // A value of the root's failing names no field.
        LifecycleRefusal::ConfigInvalid { field: None }
    })?;
    // **Before the territory is opened or judged**: with its disk away the
    // territory is not there, which is no broken boundary.
    if state_disk_asked {
        ready::judge_state_disk(config.required.as_ref())?;
    }
    match groups
        .ok_or(LifecycleRefusal::BoundaryUnverified)
        .and_then(|groups| judge_territory(&config.territory, groups))
    {
        Ok(judged) => {
            config.territory = judged.canonical;
            config.access_gid = judged.access_gid;
            config.territory_fd = Some(judged.territory);
            config.save_points = Some(judged.save_points);
        }
        Err(_) if forced => {
            diag!(
                "weaver-admin: the territory {} does not judge; the force ends the run without it, publishing nothing, and the marker closes forced where it ends a run",
                config.territory.display()
            );
            config.territory_unjudged = true;
        }
        Err(refusal) => return Err(refusal),
    }
    if let Some(libraries) = &config.library_path {
        config.library_path = Some(judge_library_path(libraries, owner)?);
    }
    Ok(config)
}

/// **Every entry of the root is held closed**: a regular file, never a link,
/// owned by `owner` and writable by no group or other, since the values name
/// programs this invocation runs as root.
fn judge_entries(root: &std::path::Path, owner: u32) -> Result<(), LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let entries = std::fs::read_dir(root).map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    for entry in entries {
        let entry = entry.map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
        let metadata = std::fs::symlink_metadata(entry.path())
            .map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
        if !metadata.file_type().is_file()
            || metadata.uid() != owner
            || metadata.mode() & 0o022 != 0
        {
            diag!(
                "weaver-admin: {} in the agent's root is not a closed regular file",
                entry.path().display()
            );
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
    }
    Ok(())
}

/// **The root keys of layouts this build no longer reads**, each refused by
/// name (the operator's ruling of 2026-10-08 on #1: an agent of an older
/// layout is recreated, never migrated), with the layout each belonged to.
const RETIRED_ROOT_KEYS: [(&str, &str); 7] = [
    (
        "declaration-directory",
        "the layout of before 2026-10-07, the declaration in the operator's directory",
    ),
    (
        "agent.toml",
        "the layout of before #50, the declaration in the root",
    ),
    ("run-tool", "the layout of before #50, under systemd"),
    ("control-tool", "the layout of before #50, under systemd"),
    ("unit-properties", "the layout of before #50, under systemd"),
    ("log-path", "the layout of before #50, under systemd"),
    ("log-directory", "the layout of before #50, under systemd"),
];

/// **A root holding a retired key refuses by its name**, per Spec section
/// 9, for every verb: nothing of an older layout is read or tolerated, and
/// the agent is recreated with `deploy/create-agent.sh` after its take-down.
fn refuse_retired_keys(root: &std::path::Path, agent: &str) -> Result<(), LifecycleRefusal> {
    for (key, layout) in RETIRED_ROOT_KEYS {
        if std::fs::symlink_metadata(root.join(key)).is_ok() {
            diag!(
                "weaver-admin: {agent}'s root holds {key}, a key of {layout}. Nothing \
                 migrates it: recreate {agent} with deploy/create-agent.sh after its \
                 take-down by deploy/HowToDeployANewAgent.md section 7"
            );
            return Err(LifecycleRefusal::ConfigInvalid {
                field: Some(FieldName(key.to_string())),
            });
        }
    }
    Ok(())
}

/// **Every directory above a judged one is held closed**, as sshd's
/// StrictModes judges a path: resolved once to its canonical path, each
/// directory from its parent up to `/` owned by one of `owners` and writable
/// by no group or other unless its sticky bit is set. Answers the canonical
/// path, through which every later read goes.
fn judge_ancestors(
    path: &std::path::Path,
    owners: &[u32],
) -> Result<std::path::PathBuf, LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let canonical =
        std::fs::canonicalize(path).map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
    let mut above = canonical.parent();
    while let Some(directory) = above {
        let metadata = std::fs::symlink_metadata(directory)
            .map_err(|_| LifecycleRefusal::BoundaryUnverified)?;
        let held = owners.contains(&metadata.uid());
        let closed = metadata.mode() & 0o022 == 0 || metadata.mode() & 0o1000 != 0;
        if !held || !closed {
            diag!(
                "weaver-admin: {} above {} is held or writable by another principal, so it \
                 cannot be vouched for",
                directory.display(),
                path.display()
            );
            return Err(LifecycleRefusal::BoundaryUnverified);
        }
        above = directory.parent();
    }
    Ok(canonical)
}

/// **The agent's root is the admission**: no root, or one that is not a
/// directory, is no agent, and the look does not follow a link at the root
/// itself.
fn admit_root(root: &std::path::Path) -> Result<std::fs::Metadata, LifecycleRefusal> {
    let metadata = match std::fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(LifecycleRefusal::NoSuchAgent);
        }
        Err(_) => return Err(LifecycleRefusal::BoundaryUnverified),
    };
    if !metadata.is_dir() {
        return Err(LifecycleRefusal::NoSuchAgent);
    }
    Ok(metadata)
}

/// **The admitted root is root's and writable by no group or other.**
fn judge_root(root: &std::path::Path, owner: u32) -> Result<(), LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let metadata = admit_root(root)?;
    if metadata.uid() != owner || metadata.mode() & 0o022 != 0 {
        return Err(LifecycleRefusal::BoundaryUnverified);
    }
    Ok(())
}

/// **The territory's mode**, `0710`, on the operator's ruling of 2026-10-08
/// on #1, and the one `deploy/create-agent.sh` lays it out at, which
/// `the_territory_create_agent_lays_out_passes_both_judgments` holds equal.
const TERRITORY_MODE: u32 = 0o710;

/// What the territory's judgment answers: the canonical path, the two
/// descriptors held for the verb's life and the access group's gid.
struct JudgedTerritory {
    canonical: std::path::PathBuf,
    territory: std::os::fd::OwnedFd,
    save_points: std::os::fd::OwnedFd,
    access_gid: u32,
}

/// **The territory is judged before any value in it is read, on its
/// descriptor**, per Spec section 9 on the operator's ruling of 2026-10-07 on
/// #1: opened once with no link followed, a directory owned by this process's
/// uid, root in production and the suite's own under test, mode `0710`
/// exactly and grouped to the state group, judged by name, on the operator's
/// ruling of 2026-10-08 on #1: passage for the state group alone, which the
/// member holds as its primary group and the operator and the connector join,
/// and nothing for the agent's own uid, which holds neither group, so section
/// 4's denial of the territory holds; carrying
/// no access-control entry beyond its mode; every directory above it held
/// closed by root as the root's ancestors are. `save-points/` beneath it is
/// opened through that descriptor and judged the same way at mode `0750` and
/// the access group. The ancestors' walk and the access-control look
/// stay by path, being about the path; everything read after is through the
/// descriptors.
fn judge_territory(
    directory: &std::path::Path,
    groups: TerritoryGroups,
) -> Result<JudgedTerritory, LifecycleRefusal> {
    let access_gid = groups.access;
    use std::os::fd::AsFd;
    use std::os::unix::fs::MetadataExt;
    let refuse = |what: &str| {
        diag!("weaver-admin: the territory {} {what}", directory.display());
        LifecycleRefusal::BoundaryUnverified
    };
    let opened = save_points::open_directory(directory).map_err(|e| match e.raw_os_error() {
        Some(nix::libc::ENOENT) => refuse("does not exist"),
        Some(nix::libc::ENOTDIR) => refuse("is not a directory"),
        Some(nix::libc::ELOOP) => refuse("is a link"),
        _ => refuse("does not open"),
    })?;
    let stat = |fd: std::os::fd::BorrowedFd<'_>,
                what: &str|
     -> Result<std::fs::Metadata, LifecycleRefusal> {
        std::fs::File::from(nix::unistd::dup(fd).map_err(|_| refuse("does not duplicate"))?)
            .metadata()
            .map_err(|_| refuse(what))
    };
    let own = nix::unistd::geteuid().as_raw();
    let metadata = stat(opened.as_fd(), "does not stat")?;
    if !metadata.is_dir() {
        return Err(refuse("is not a directory"));
    }
    if metadata.uid() != own {
        return Err(refuse("is not root's"));
    }
    if metadata.mode() & 0o7777 != TERRITORY_MODE {
        return Err(refuse(
            "is not mode 0710, root's with passage for the state group alone",
        ));
    }
    // **On the descriptor, failing closed** (#98; the custody audit's G16):
    // a look that errs for any reason but the absence of an entry or of
    // support refuses, never reading as no entry.
    match carries_access_entries_fd(opened.as_fd()) {
        Ok(false) => {}
        Ok(true) => return Err(refuse("carries an access-control entry beyond its mode")),
        Err(_) => return Err(refuse("has access-control entries that cannot be read")),
    }
    // **Grouped to the state group by name, never taken as it stands**
    // (Codex on #94, and the operator's ruling of 2026-10-08 on #1): its
    // group is who passes, so a territory under any other group would pass
    // a principal the ruling did not name.
    if metadata.gid() != groups.state {
        return Err(refuse("is not grouped to the state group"));
    }
    let canonical = judge_ancestors(directory, &[own, 0])?;
    // **Named by its canonical path** (#99 area 2, H3): the territory is
    // opened by the key and the logs are made at the canonical path, so the
    // two must be one name.
    if canonical != directory {
        return Err(refuse("is not named by its canonical path"));
    }
    let save_points = nix::fcntl::openat(
        opened.as_fd(),
        "save-points",
        nix::fcntl::OFlag::O_RDONLY
            | nix::fcntl::OFlag::O_DIRECTORY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(|e| match e {
        nix::errno::Errno::ENOENT => refuse("holds no save-points directory"),
        nix::errno::Errno::ENOTDIR => refuse("holds a save-points that is not a directory"),
        nix::errno::Errno::ELOOP => refuse("holds a save-points that is a link"),
        _ => refuse("holds a save-points that does not open"),
    })?;
    let metadata = stat(
        save_points.as_fd(),
        "holds a save-points that does not stat",
    )?;
    if metadata.uid() != own {
        return Err(refuse("holds a save-points that is not root's"));
    }
    if metadata.gid() != access_gid {
        return Err(refuse(
            "holds a save-points not grouped to the access group",
        ));
    }
    if metadata.mode() & 0o7777 != 0o750 {
        return Err(refuse("holds a save-points that is not mode 0750"));
    }
    // **Judged for access-control entries as the territory is** (the custody
    // audit's G7), per Spec section 9's "judged the same way": a default
    // entry on `save-points/` would be inherited by every published copy
    // and the manifest, granting a principal outside the access group read.
    // Looked at on the descriptor, and a look that cannot answer refuses.
    match carries_access_entries_fd(save_points.as_fd()) {
        Ok(false) => {}
        Ok(true) => {
            return Err(refuse(
                "holds a save-points carrying an access-control entry beyond its mode",
            ));
        }
        Err(e) => {
            return Err(refuse(&format!(
                "holds a save-points whose access-control entries cannot be read ({e})"
            )));
        }
    }
    // **The declaration is judged where it is read, not here** (the #94
    // survey's S8): `validate`, `load` and `restore` read it through
    // `read_declaration`, which refuses an absent one `NoSuchAgent` and one
    // that is not root's at the access group's `0640` the provisioning's;
    // `unload`, `force-unload`, `stop`, `show` and `save-point` end or read a
    // run and never parse the declaration, so one saved invalid while the
    // run stood does not strand the run.
    Ok(JudgedTerritory {
        canonical,
        territory: opened,
        save_points,
        access_gid,
    })
}

/// **Whether a directory or a file carries an access-control entry, on its
/// descriptor** (the custody audit's G7; #99 area 2, H5): either ACL
/// attribute present is an entry; a filesystem without ACLs, or a node
/// without the attribute, carries none; any other failure to look is
/// answered as the error, never as none.
fn carries_access_entries_fd(directory: std::os::fd::BorrowedFd<'_>) -> nix::Result<bool> {
    use std::os::fd::AsRawFd;
    for name in [c"system.posix_acl_access", c"system.posix_acl_default"] {
        // SAFETY: a size query with no buffer, on a descriptor this frame
        // borrows and a NUL-terminated name.
        let size = unsafe {
            nix::libc::fgetxattr(
                directory.as_raw_fd(),
                name.as_ptr(),
                std::ptr::null_mut(),
                0,
            )
        };
        if acl_entry_answer(size, nix::errno::Errno::last())? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// **One extended-attribute look's answer** (#98, G16): a size is an entry;
/// no such attribute, or no support for them, is none; any other error is
/// the look failing, answered as an error, never as no entry.
fn acl_entry_answer(size: isize, errno: nix::errno::Errno) -> nix::Result<bool> {
    if size >= 0 {
        return Ok(true);
    }
    match errno {
        nix::errno::Errno::ENODATA | nix::errno::Errno::EOPNOTSUPP => Ok(false),
        other => Err(other),
    }
}

/// The POSIX ACL extended attributes and their encoding (`linux/posix_acl_xattr.h`):
/// a little-endian version word, then one entry of tag, permission and id per
/// eight bytes, sorted by tag and id.
const ACL_ACCESS: &std::ffi::CStr = c"system.posix_acl_access";
const ACL_DEFAULT: &std::ffi::CStr = c"system.posix_acl_default";
const ACL_VERSION: u32 = 2;
const ACL_USER_OBJ: u16 = 0x01;
const ACL_USER: u16 = 0x02;
const ACL_GROUP_OBJ: u16 = 0x04;
const ACL_MASK: u16 = 0x10;
const ACL_OTHER: u16 = 0x20;
const ACL_UNDEFINED_ID: u32 = u32::MAX;
/// More entries than this is a list no part of the install lays.
const ACL_ENTRIES_READ: usize = 32;

/// **A part's one reader, judged** (the operator's ruling of 2026-11-26, 77
/// (e); Spec section 4): the node's access list, read on its descriptor,
/// holds no named entry but one, for `reader` at exactly `perm`, beside the
/// owner's, the owning group's, the mask's and others' (which the mode
/// already shows), and the node carries no default list. A node with no
/// list passes. **A filesystem keeping none is refused**: the part's config
/// is laid with the reader's entry, which such a filesystem cannot hold, so
/// the line refuses before any command runs rather than after. A list that
/// does not read or parse is refused, never passed.
fn admits_one_reader_fd(
    node: std::os::fd::BorrowedFd<'_>,
    reader: u32,
    perm: u16,
) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let mut buf = [0u8; 4 + 8 * ACL_ENTRIES_READ];
    // SAFETY: a descriptor this frame borrows, a NUL-terminated name and a
    // buffer of its stated length.
    let n = unsafe {
        nix::libc::fgetxattr(
            node.as_raw_fd(),
            ACL_ACCESS.as_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    if n >= 0 {
        let list = &buf[..n as usize];
        if list.len() < 4
            || (list.len() - 4) % 8 != 0
            || u32::from_le_bytes([list[0], list[1], list[2], list[3]]) != ACL_VERSION
        {
            return Err("carries an access list that does not parse".into());
        }
        let mut named = 0;
        for entry in list[4..].chunks_exact(8) {
            let tag = u16::from_le_bytes([entry[0], entry[1]]);
            let held = u16::from_le_bytes([entry[2], entry[3]]);
            let id = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
            match tag {
                ACL_USER_OBJ | ACL_GROUP_OBJ | ACL_MASK | ACL_OTHER => {}
                ACL_USER if id == reader && held == perm => named += 1,
                ACL_USER => {
                    return Err(format!(
                        "carries an access entry for uid {id} at {held:o}, not weaver-admin's one read"
                    ));
                }
                _ => {
                    return Err(format!(
                        "carries a named group's access entry (tag {tag:#x})"
                    ));
                }
            }
        }
        if named > 1 {
            return Err("carries weaver-admin's entry more than once".into());
        }
    } else {
        reader_list_unread(nix::errno::Errno::last())?;
    }
    if carries_default_list_fd(node)
        .map_err(|e| format!("has a default list that cannot be read ({e})"))?
    {
        return Err("carries a default access list".into());
    }
    Ok(())
}

/// **An access-list look that read nothing, judged** for a part's one
/// reader: no list is none; a filesystem keeping none is refused, since the
/// config laid there must carry the reader's entry; too many entries, or any
/// other failure, is refused, never passed.
fn reader_list_unread(errno: nix::errno::Errno) -> Result<(), String> {
    match errno {
        nix::errno::Errno::ENODATA => Ok(()),
        nix::errno::Errno::EOPNOTSUPP => Err(
            "stands on a filesystem that keeps no access list, so weaver-admin's entry cannot be laid"
                .into(),
        ),
        nix::errno::Errno::ERANGE => Err(format!("carries more than {ACL_ENTRIES_READ} access entries")),
        e => Err(format!("has an access list that cannot be read ({e})")),
    }
}

/// Whether a node carries a default access list, on its descriptor.
fn carries_default_list_fd(node: std::os::fd::BorrowedFd<'_>) -> nix::Result<bool> {
    use std::os::fd::AsRawFd;
    // SAFETY: a size query with no buffer, on a descriptor this frame
    // borrows and a NUL-terminated name.
    let size = unsafe {
        nix::libc::fgetxattr(
            node.as_raw_fd(),
            ACL_DEFAULT.as_ptr(),
            std::ptr::null_mut(),
            0,
        )
    };
    acl_entry_answer(size, nix::errno::Errno::last())
}

/// **No folder above `path` carries a default access list** (Spec section
/// 4), so nothing laid below inherits an entry the install did not lay.
/// Each folder from `path`'s parent up to `/`, resolved once, is opened and
/// looked at on its descriptor; one that does not open is refused.
fn no_default_list_above(path: &std::path::Path) -> Result<(), String> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|e| format!("{} does not resolve ({e})", path.display()))?;
    let mut above = canonical.parent();
    while let Some(folder) = above {
        let fd = nix::fcntl::open(
            folder,
            nix::fcntl::OFlag::O_RDONLY
                | nix::fcntl::OFlag::O_DIRECTORY
                | nix::fcntl::OFlag::O_CLOEXEC,
            nix::sys::stat::Mode::empty(),
        )
        .map_err(|e| format!("{} does not open ({e})", folder.display()))?;
        if carries_default_list_fd(std::os::fd::AsFd::as_fd(&fd))
            .map_err(|e| format!("{}'s default list cannot be read ({e})", folder.display()))?
        {
            return Err(format!(
                "{} carries a default access list",
                folder.display()
            ));
        }
        above = folder.parent();
    }
    Ok(())
}

/// **A file given its one reader's entry** (77 (e)), on its descriptor, by
/// the program that writes it: the owner's, the owning group's and others'
/// entries from `mode`, a named entry for `reader` at `perm`, and the mask
/// over the group's and the reader's, so the mode's group bits do not move
/// where `perm` grants no more than the group.
fn lay_one_reader_fd(
    node: std::os::fd::BorrowedFd<'_>,
    mode: u32,
    reader: u32,
    perm: u16,
) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let group = ((mode >> 3) & 0o7) as u16;
    let entries = [
        (ACL_USER_OBJ, ((mode >> 6) & 0o7) as u16, ACL_UNDEFINED_ID),
        (ACL_USER, perm, reader),
        (ACL_GROUP_OBJ, group, ACL_UNDEFINED_ID),
        (ACL_MASK, group | perm, ACL_UNDEFINED_ID),
        (ACL_OTHER, (mode & 0o7) as u16, ACL_UNDEFINED_ID),
    ];
    let mut list = ACL_VERSION.to_le_bytes().to_vec();
    for (tag, held, id) in entries {
        list.extend_from_slice(&tag.to_le_bytes());
        list.extend_from_slice(&held.to_le_bytes());
        list.extend_from_slice(&id.to_le_bytes());
    }
    // SAFETY: a descriptor this frame borrows, a NUL-terminated name and a
    // buffer of its stated length.
    let set = unsafe {
        nix::libc::fsetxattr(
            node.as_raw_fd(),
            ACL_ACCESS.as_ptr(),
            list.as_ptr().cast(),
            list.len(),
            0,
        )
    };
    if set < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// **`library-path` is judged as the root is**, per Spec section 6: a
/// directory, never a link at its own name, owned by `owner` and writable by
/// no group or other, its ancestors closed, because whatever it holds is
/// loaded into the worker and its organs. Answers the canonical directory.
fn judge_library_path(
    libraries: &std::path::Path,
    owner: u32,
) -> Result<std::path::PathBuf, LifecycleRefusal> {
    use std::os::unix::fs::MetadataExt;
    let refuse = |what: &str| {
        diag!("weaver-admin: library-path {} {what}", libraries.display());
        LifecycleRefusal::BoundaryUnverified
    };
    let metadata = std::fs::symlink_metadata(libraries).map_err(|_| refuse("does not exist"))?;
    if !metadata.is_dir() {
        return Err(refuse("is not a directory"));
    }
    if metadata.uid() != owner || metadata.mode() & 0o022 != 0 {
        return Err(refuse("is not root's and closed"));
    }
    judge_ancestors(libraries, &[owner, 0])
}

/// Reads the root's values, per Spec section 9. Required: `worker-binary`,
/// `spu-binary`, `gate-binary`, `coordination-root`, `territory`,
/// and `operator`. Optional: `headroom-bytes`, `library-path`,
/// `load-bound-seconds`, `models-root`, `required-at-load`, `driver-folder`
/// and `shell-binary`, which the inventory requires where the declaration
/// elects the shell (#29). A failure names the value.
fn load_service_config_from(root: &std::path::Path, agent: &str) -> Result<ServiceConfig, String> {
    // **A required value fails whether absent or unreadable**, and the
    // message says which, per Spec section 9.
    let read = |name: &str| -> Result<String, String> {
        std::fs::read_to_string(root.join(name))
            .map(|s| s.trim().to_string())
            .map_err(|e| match std::fs::symlink_metadata(root.join(name)) {
                Err(absent) if absent.kind() == std::io::ErrorKind::NotFound => {
                    format!("the service configuration has no {name}")
                }
                _ => format!("the service configuration's {name} does not read: {e}"),
            })
    };
    // **An optional value is absent only where nothing stands at its path**,
    // asked of the link and never of its target, per Spec section 9: a
    // dangling link, a directory, bytes that are not UTF-8 or a refused read
    // is the operator's file failing to read, never a default.
    let optional = |name: &str| -> Result<Option<String>, String> {
        match std::fs::symlink_metadata(root.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(format!(
                    "the service configuration's {name} does not read: {e}"
                ));
            }
            Ok(_) => {}
        }
        std::fs::read_to_string(root.join(name))
            .map(|s| Some(s.trim().to_string()))
            .map_err(|e| format!("the service configuration's {name} does not read: {e}"))
    };
    // **Every path a key names is absolute**, per Spec section 9, so no read
    // resolves against the working directory a caller ran sudo from and two
    // invocations of one root always name the same files.
    let absolute = |name: &str, value: String| -> Result<PathBuf, String> {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            Ok(path)
        } else {
            Err(format!(
                "the service configuration's {name} is not an absolute path"
            ))
        }
    };
    let path = |name: &str| -> Result<PathBuf, String> { absolute(name, read(name)?) };
    let optional_path = |name: &str| -> Result<Option<PathBuf>, String> {
        optional(name)?
            .filter(|v| !v.is_empty())
            .map(|v| absolute(name, v))
            .transpose()
    };
    let worker = path("worker-binary")?;
    let spu = path("spu-binary")?;
    let gate = path("gate-binary")?;
    stack::judge_names(&worker, &gate, &spu)?;
    let operator = read("operator")?
        .parse::<u32>()
        .map_err(|_| "the service configuration's operator is not a uid".to_string())?;
    let load_bound = match optional("load-bound-seconds")?.filter(|v| !v.is_empty()) {
        None => DEFAULT_LOAD_BOUND,
        Some(text) => match text.parse::<u64>() {
            // A count that cannot form a deadline on this box refuses here,
            // never at the enter's wait.
            Ok(seconds)
                if seconds > 0
                    && std::time::Instant::now()
                        .checked_add(std::time::Duration::from_secs(seconds))
                        .is_some() =>
            {
                std::time::Duration::from_secs(seconds)
            }
            _ => return Err(
                "the service configuration's load-bound-seconds is not a positive count of seconds"
                    .to_string(),
            ),
        },
    };
    let required = optional("required-at-load")?
        .map(|text| {
            ready::parse(&text)
                .map_err(|why| format!("the service configuration's required-at-load {why}"))
        })
        .transpose()?;
    Ok(ServiceConfig {
        agent: agent.to_string(),
        coordination_root: path("coordination-root")?,
        worker,
        spu,
        gate,
        headroom_bytes: optional("headroom-bytes")?.filter(|v| !v.is_empty()),
        library_path: optional_path("library-path")?,
        shell_binary: optional_path("shell-binary")?,
        shell_con_binary: optional_path("shell-con-binary")?,
        python_interpreter: optional_path("python-interpreter")?,
        load_bound,
        models_root: optional("models-root"),
        required,
        driver_folder: optional_path("driver-folder")?
            .unwrap_or_else(|| PathBuf::from(ready::DRIVER_FOLDER)),
        bus: PathBuf::from(ready::BUS),
        territory: path("territory")?,
        territory_fd: None,
        save_points: None,
        territory_unjudged: false,
        operator,
        access_gid: 0,
        root: root.to_path_buf(),
    })
}

/// **The trees a models root may neither be, lie inside, nor hold** (Spec
/// section 9), as `deploy/admin-service.sh`'s `models_root_refusal` names
/// them: `check-model` reads beneath its root as root, so a root over the
/// system's own trees, the state mount, the admin base, the agents'
/// directory or the coordination root would hand a declaration their files
/// to read.
pub(crate) const MODELS_ROOT_GUARDED: [&str; 11] = [
    "/etc",
    "/usr",
    "/boot",
    "/proc",
    "/sys",
    "/dev",
    "/run",
    "/root",
    "/var/lib/weaver",
    "/var/lib/weaver-agent",
    "/mnt/weaver/state",
];

impl ServiceConfig {
    /// The configured trees a models root is held off besides
    /// [`MODELS_ROOT_GUARDED`]: the admin base (this root's parent), the
    /// agents' directory (the territory's grandparent) and the coordination
    /// root. One that is `/` itself guards nothing, since every root lies
    /// beneath it.
    fn models_root_guarded(&self) -> Vec<PathBuf> {
        [
            self.root.parent(),
            self.territory.parent().and_then(std::path::Path::parent),
            Some(self.coordination_root.as_path()),
        ]
        .into_iter()
        .flatten()
        .filter(|path| path.parent().is_some())
        .map(std::path::Path::to_path_buf)
        .collect()
    }
}

/// **The models root `check-model` reads beneath** (Spec section 9): the
/// root's `models-root`, or [`model_check::MODELS_ROOT_DEFAULT`] where no
/// file stands. A file that does not read, or reads empty, refuses rather
/// than stand the default, as the scripts refuse an empty value. Its text
/// takes `models_root_refusal`'s shape: absolute, printable ASCII ending in
/// no space, spelled one way (no trailing `/`, no empty, `.` or `..`
/// component), and not `/` itself, since `check-model` judges an artifact
/// beneath it on the components as written (section 4, step 2). It is
/// neither, nor lies inside, nor holds one of [`MODELS_ROOT_GUARDED`] or
/// `guarded`.
fn models_root(
    read: &Result<Option<String>, String>,
    guarded: &[PathBuf],
) -> Result<PathBuf, String> {
    let text = match read {
        Err(failure) => return Err(failure.clone()),
        Ok(None) => return Ok(PathBuf::from(model_check::MODELS_ROOT_DEFAULT)),
        Ok(Some(text)) if text.is_empty() => {
            return Err(
                "the service configuration's models-root is empty: an empty file is not the default, which no file stands for"
                    .to_string(),
            );
        }
        Ok(Some(text)) => text.as_str(),
    };
    let root = PathBuf::from(text);
    let printable = text.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) && !text.ends_with(' ');
    let one_spelling = text.starts_with('/')
        && text != "/"
        && !text.ends_with('/')
        && !text[1..]
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..");
    if !(printable && one_spelling) {
        return Err(
            "the service configuration's models-root is not an absolute path in printable ASCII ending in no space, spelled one way (no trailing /, no empty, . or .. component), other than / itself"
                .to_string(),
        );
    }
    let held = MODELS_ROOT_GUARDED
        .iter()
        .map(PathBuf::from)
        .chain(guarded.iter().cloned())
        .find(|tree| root.starts_with(tree) || tree.starts_with(&root));
    if let Some(tree) = held {
        return Err(format!(
            "the service configuration's models-root {text} is, lies inside or holds {}, which check-model would read as root",
            tree.display()
        ));
    }
    Ok(root)
}

#[cfg(test)]
mod tests;

/// **The run directory's `commands/`, `shell-con/` and the empty folder of the
/// card's cache, removed after the
/// agent's cgroup and its record** (#29, Spec sections 6 and 6.1), a
/// rollback's run end included. A removal that fails is said in
/// `admin.log`, and the next load removes the stale one before it lays.
fn remove_commands(config: &ServiceConfig, verb: &'static str) {
    if let Err(error) = shell::remove_commands(&config.run_directory()) {
        record(
            config,
            verb,
            &format!(
                "the shell's commands directory did not remove ({error}); the next load removes it"
            ),
        );
    }
    if let Err(error) = shell_con::remove_socket_folder(&config.run_directory()) {
        record(
            config,
            verb,
            &format!(
                "shell-con's socket folder did not remove ({error}); the next load removes it"
            ),
        );
    }
    if let Err(error) = card_cache::remove(&config.run_directory()) {
        record(
            config,
            verb,
            &format!(
                "the empty folder of the card's cache did not remove ({error}); the next load takes it"
            ),
        );
    }
}
