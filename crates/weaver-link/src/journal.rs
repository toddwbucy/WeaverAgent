//! **Each log line carries its level as the journal's priority** (#477).
//!
//! Every binary writes its log as plain text lines through
//! `tracing_subscriber::fmt`. A service manager's journal gives a line from
//! a service's output the stream's own priority (info), unless the line
//! opens with a syslog priority prefix, `<N>`, which the journal reads and
//! strips. Without the prefix a warning or an error is stored at info, and a
//! read of the journal at warning level and above never shows it.
//!
//! So, where the output is the journal's (the service manager sets
//! `JOURNAL_STREAM` to the device and inode of the stream it connects to the
//! journal, and standard output is that stream), each event's first line
//! opens with its level's priority: `ERROR` err (3), `WARN` warning (4),
//! `INFO` info (6), `DEBUG` and `TRACE` debug (7), and no line carries a
//! terminal colour, which the journal would store as bytes. Only an event's
//! first line carries the prefix: the journal stores a continuation line of
//! a multi-line event at the unit's own level, info. A run at a terminal,
//! or a child whose output is a pipe though it inherited the variable,
//! writes its lines as before, with no prefix.

use std::fmt;
use std::os::fd::AsFd;

use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::format::{Format, Writer};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

/// **A level's journal priority**, syslog's numbering.
pub fn priority(level: &Level) -> u8 {
    match *level {
        Level::ERROR => 3,
        Level::WARN => 4,
        Level::INFO => 6,
        Level::DEBUG | Level::TRACE => 7,
    }
}

/// **An event's format, its priority before it** where `on`.
pub struct Prioritized<F> {
    inner: F,
    on: bool,
}

impl<F> Prioritized<F> {
    pub fn new(inner: F, on: bool) -> Self {
        Self { inner, on }
    }
}

impl<S, N, F> FormatEvent<S, N> for Prioritized<F>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
    F: FormatEvent<S, N>,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        if self.on {
            write!(writer, "<{}>", priority(event.metadata().level()))?;
        }
        self.inner.format_event(ctx, writer, event)
    }
}

/// **Whether the output is the journal's**: the service manager sets
/// `JOURNAL_STREAM` to the device and inode, `<dev>:<ino>`, of the stream
/// it connects to the journal. The variable is inherited, so a process our
/// unit spawns with its output on a pipe sees it too: the output is the
/// journal's only where standard output, the stream the log writes to, is
/// that same file (the service manager's documented test).
pub fn to_journal() -> bool {
    stream_is(
        std::io::stdout().as_fd(),
        std::env::var_os("JOURNAL_STREAM").as_deref(),
    )
}

/// **Whether `fd` is the stream `journal_stream` names**, the variable's
/// `<dev>:<ino>` against the file's own; `false` where either cannot be
/// read.
pub fn stream_is(
    fd: std::os::fd::BorrowedFd<'_>,
    journal_stream: Option<&std::ffi::OsStr>,
) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some((dev, ino)) = journal_stream
        .and_then(|v| v.to_str())
        .and_then(|v| v.split_once(':'))
        .and_then(|(d, i)| Some((d.parse::<u64>().ok()?, i.parse::<u64>().ok()?)))
    else {
        return false;
    };
    let Ok(owned) = fd.try_clone_to_owned() else {
        return false;
    };
    match std::fs::File::from(owned).metadata() {
        Ok(meta) => meta.dev() == dev && meta.ino() == ino,
        Err(_) => false,
    }
}

/// **A binary's log, set up once at its start**: [`subscriber`], for the
/// output as [`to_journal`] reads it.
pub fn init(default: &str) {
    subscriber(default, to_journal()).init();
}

/// **The subscriber [`init`] sets**: `RUST_LOG`, else `default`, each line
/// in the usual format, its priority before it where the output is the
/// journal's. **And no terminal colours there**: a line holding an escape
/// byte is stored by the journal as bytes and not as text, so a plain read
/// of the journal shows it as a blob. Elsewhere the builder's own default
/// stands, which honours `NO_COLOR`: `with_ansi(true)` would override it
/// (CodeRabbit on #482).
pub fn subscriber(
    default: &str,
    journal: bool,
) -> tracing_subscriber::fmt::SubscriberBuilder<
    tracing_subscriber::fmt::format::DefaultFields,
    Prioritized<Format>,
    tracing_subscriber::EnvFilter,
> {
    let built = tracing_subscriber::fmt().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| default.into()),
    );
    // The colour is the layer's, kept across `event_format`.
    let built = if journal {
        built.with_ansi(false)
    } else {
        built
    };
    built.event_format(Prioritized::new(Format::default(), journal))
}

/// **A reason for standard error in printable ASCII**: each byte outside
/// space through tilde, and the backslash itself, written as `\xNN`, so the
/// reason reads back exactly and moves no cursor.
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if (0x20..0x7f).contains(&b) && b != b'\\' {
            out.push(b as char);
        } else {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_log::Captured;

    /// **The probe the colour test runs in a child of this test binary**,
    /// since `NO_COLOR` is read from the process's environment, which a
    /// test cannot change beside the others running: one `info` event
    /// through [`subscriber`], `WW_COLOUR_PROBE` saying what is expected
    /// (`plain`, `colour`, or `journal`: plain, for the journal's output).
    /// Run with no probe named, it passes at once.
    #[test]
    #[ignore = "run in a child process by the_journal_alone_turns_colour_off"]
    fn colour_probe() {
        let Some(expect) = std::env::var("WW_COLOUR_PROBE").ok() else {
            return;
        };
        let captured = Captured::default();
        let logging = crate::test_log::scoped(
            subscriber("info", expect == "journal")
                .with_writer(captured.clone())
                .finish(),
        );
        tracing::info!("a note");
        drop(logging);
        let bytes = captured.0.lock().unwrap().clone();
        assert_eq!(
            bytes.contains(&0x1b),
            expect == "colour",
            "{expect}: {}",
            String::from_utf8_lossy(&bytes)
        );
    }

    /// **Colour is off for the journal alone, and `NO_COLOR` is honoured
    /// elsewhere** (#477; CodeRabbit on #482): off the journal with
    /// `NO_COLOR` set, the line is plain; without it, coloured, the
    /// builder's default; for the journal, plain without it too. Each case
    /// is [`colour_probe`] in a child of this test binary.
    ///
    /// Perturbation (measured 2026-12-19): set `with_ansi(!journal)` again,
    /// and the line off the journal is coloured under `NO_COLOR`.
    #[test]
    fn the_journal_alone_turns_colour_off() {
        for (expect, no_color) in [("plain", Some("1")), ("colour", None), ("journal", None)] {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .args([
                    "--exact",
                    "journal::tests::colour_probe",
                    "--ignored",
                    "--test-threads=1",
                ])
                .env("WW_COLOUR_PROBE", expect)
                .env_remove("JOURNAL_STREAM")
                .env_remove("RUST_LOG")
                .stdin(std::process::Stdio::null());
            match no_color {
                Some(v) => child.env("NO_COLOR", v),
                None => child.env_remove("NO_COLOR"),
            };
            let out = child.output().unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success(),
                "{expect}: {said}{}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert!(said.contains("1 passed"), "{expect}: {said}");
        }
    }

    /// One event of each level, written as `init`'s subscriber writes it,
    /// with or without the journal's prefix.
    fn written(on: bool) -> Vec<String> {
        let captured = Captured::default();
        let logging = crate::test_log::scoped(
            tracing_subscriber::fmt()
                .with_writer(captured.clone())
                .with_ansi(false)
                .with_max_level(Level::TRACE)
                .event_format(Prioritized::new(
                    Format::default().with_ansi(false).without_time(),
                    on,
                ))
                .finish(),
        );
        tracing::error!("an error");
        tracing::warn!("a warning");
        tracing::info!("a note");
        tracing::debug!("a detail");
        tracing::trace!("a trace");
        drop(logging);
        let bytes = captured.0.lock().unwrap().clone();
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// **Each level opens its line with its journal priority** (#477),
    /// where the output is the journal's: err, warning, info, and debug for
    /// both of the lowest.
    ///
    /// Perturbation (measured 2026-12-19): write no prefix, and the
    /// warning's line opens with its level's name and is stored at info.
    #[test]
    fn each_level_opens_its_line_with_its_priority() {
        let lines = written(true);
        let expected = [
            ("<3>", "an error"),
            ("<4>", "a warning"),
            ("<6>", "a note"),
            ("<7>", "a detail"),
            ("<7>", "a trace"),
        ];
        assert_eq!(lines.len(), expected.len(), "{lines:?}");
        for (line, (prefix, message)) in lines.iter().zip(expected) {
            assert!(line.starts_with(prefix), "{line}");
            assert!(line.ends_with(message), "{line}");
        }
    }

    /// **At a terminal no line carries a prefix**: `JOURNAL_STREAM` unset,
    /// each line is the usual format's.
    #[test]
    fn a_line_not_for_the_journal_carries_no_prefix() {
        let lines = written(false);
        assert_eq!(lines.len(), 5, "{lines:?}");
        assert!(lines.iter().all(|l| !l.starts_with('<')), "{lines:?}");
        assert!(lines[1].trim_start().starts_with("WARN"), "{lines:?}");
    }

    /// **The output is the journal's only where `JOURNAL_STREAM` names it**
    /// (#477): a pipe whose own device and inode the variable names is the
    /// journal's stream; the same pipe beside a variable naming another
    /// file, as a child of our unit inherits it, is not; nor is it beside
    /// none, or a variable not of the shape.
    ///
    /// Perturbation (measured 2026-12-19): take the variable's presence
    /// alone, and the pipe beside another file's device and inode is taken
    /// for the journal.
    #[test]
    fn the_output_is_the_journals_only_where_the_variable_names_it() {
        use std::os::unix::fs::MetadataExt;
        let (_ours_r, ours) = std::io::pipe().unwrap();
        let (_other_r, other) = std::io::pipe().unwrap();
        let named = |w: &std::io::PipeWriter| {
            let meta = std::fs::File::from(w.as_fd().try_clone_to_owned().unwrap())
                .metadata()
                .unwrap();
            std::ffi::OsString::from(format!("{}:{}", meta.dev(), meta.ino()))
        };
        assert!(stream_is(ours.as_fd(), Some(&named(&ours))));
        assert!(!stream_is(ours.as_fd(), Some(&named(&other))));
        assert!(!stream_is(ours.as_fd(), None));
        assert!(!stream_is(
            ours.as_fd(),
            Some(std::ffi::OsStr::new("journal"))
        ));
    }

    /// **The mapping is syslog's**: err 3, warning 4, info 6, debug 7.
    #[test]
    fn a_levels_priority_is_syslogs() {
        assert_eq!(priority(&Level::ERROR), 3);
        assert_eq!(priority(&Level::WARN), 4);
        assert_eq!(priority(&Level::INFO), 6);
        assert_eq!(priority(&Level::DEBUG), 7);
        assert_eq!(priority(&Level::TRACE), 7);
    }
}
