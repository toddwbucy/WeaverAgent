//! The two asks that make and drop a fork's tables
//! (`weaver-coordinator-state-contract` section 2, `fork` and `end_fork`).

use std::io::IoSlice;
use std::os::fd::{AsRawFd, BorrowedFd};

use nix::sys::socket::{ControlMessage, MsgFlags, sendmsg};

use super::{HandedLines, StateSeam};

/// **What a `fork` ask names.** The save point is its digest and its
/// descriptor, and it stands beside both forms of the lines.
pub(crate) struct ForkAsk<'a> {
    pub(crate) run: &'a str,
    pub(crate) session: &'a str,
    /// The last turn that the fork keeps: its run and its number.
    pub(crate) cut: (&'a str, u64),
    pub(crate) save_point: Option<(&'a str, BorrowedFd<'a>)>,
    /// The lines after the save point, or `None` for the member's own file.
    pub(crate) lines: Option<&'a HandedLines>,
}

/// The member's answer to a `fork` ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ForkAnswer {
    /// The second set stands: the run and the number of the last line landed,
    /// and how many landed.
    Forked(weaver_trace::LandedChanges),
    /// None was made, by the member's one word.
    Refused(String),
}

impl StateSeam {
    /// **The `fork` ask.** The member answers after the last announced line,
    /// so the wait is the `restored` ask's. A miss is `None` and retires the
    /// seam: nobody can say on which tables the member then stands.
    pub(crate) fn ask_fork(&mut self, ask: &ForkAsk<'_>) -> Option<ForkAnswer> {
        if self.dead {
            return None;
        }
        self.settle();
        let mut body = serde_json::json!({
            "ask": "fork",
            "run": ask.run,
            "session": ask.session,
            "cut": {"run": ask.cut.0, "turn": ask.cut.1},
            "save-point": ask.save_point.map(|(digest, _)| digest),
            "from": if ask.lines.is_some() { "lines" } else { "member" },
        });
        if let Some(lines) = ask.lines {
            body["count"] = lines.count.into();
        }
        let line = format!("{body}\n");
        let descriptor = ask.save_point.map(|(_, descriptor)| descriptor);
        let sent = self.send_beside(line.as_bytes(), descriptor)
            && ask
                .lines
                .is_none_or(|lines| self.send_as_room_comes(lines.text.as_bytes()));
        let answered = sent
            .then(|| self.await_answer(self.restored_answer_bound_ms, parse_fork))
            .flatten();
        self.dead = answered.is_none();
        answered
    }

    /// **The `end_fork` ask**: whether the member said that this run's second
    /// set is gone. Until it did, no line of the real run may cross, so a miss
    /// retires the seam.
    pub(crate) fn ask_end_fork(&mut self, run: &str) -> bool {
        if self.dead {
            return false;
        }
        let line = format!("{}\n", serde_json::json!({"ask": "end_fork", "run": run}));
        let ended = self.send(line.as_bytes())
            && self
                .await_answer(self.restored_answer_bound_ms, parse_end)
                .is_some_and(|ended| ended == run);
        self.dead = !ended;
        ended
    }

    /// The line, the descriptor crossing with its first byte.
    fn send_beside(&mut self, line: &[u8], descriptor: Option<BorrowedFd<'_>>) -> bool {
        let Some(descriptor) = descriptor else {
            return self.send_as_room_comes(line);
        };
        let rights = [descriptor.as_raw_fd()];
        let sent = loop {
            match sendmsg::<()>(
                self.channel.as_raw_fd(),
                &[IoSlice::new(line)],
                &[ControlMessage::ScmRights(&rights)],
                MsgFlags::MSG_NOSIGNAL,
                None,
            ) {
                Err(nix::errno::Errno::EINTR) => {}
                Err(nix::errno::Errno::EAGAIN) => {
                    if !self.await_room() {
                        return false;
                    }
                }
                sent => break sent,
            }
        };
        match sent {
            Ok(sent) if sent > 0 => self.send_as_room_comes(&line[sent..]),
            _ => false,
        }
    }
}

/// The body of `{"answer":{NAME:BODY}}`, and of nothing else.
fn body(line: &str, name: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    let mut value: serde_json::Value = serde_json::from_str(line).ok()?;
    match value.get_mut("answer")?.get_mut(name)?.take() {
        serde_json::Value::Object(body) if body.len() == 1 => Some(body),
        _ => None,
    }
}

fn parse_fork(line: &str) -> Option<ForkAnswer> {
    let body = body(line, "fork")?;
    if let Some(why) = body.get("refused") {
        return Some(ForkAnswer::Refused(why.as_str()?.to_string()));
    }
    let landed = body.get("forked")?.as_object().filter(|it| it.len() == 3)?;
    Some(ForkAnswer::Forked(weaver_trace::LandedChanges {
        run: landed.get("run")?.as_str()?.to_string(),
        count: landed.get("changes")?.as_u64()?,
        sequence: landed.get("sequence")?.as_u64()?,
    }))
}

fn parse_end(line: &str) -> Option<String> {
    Some(body(line, "end_fork")?.get("ended")?.as_str()?.to_string())
}

#[cfg(test)]
mod tests;
