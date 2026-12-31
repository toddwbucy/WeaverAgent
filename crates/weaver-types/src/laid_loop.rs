//! **Several loops, by name, as they cross** (`weaver-admin-Spec` section 4,
//! several loops, by name; `weaver-admin-operator-contract` section 8.9,
//! version 10): a laid loop's name and decode cap, the one line `read-loop`
//! reads on standard input, the list it answers, and each laid loop the
//! serving enter carries. Each is judged here once, so admin's root lines,
//! the service and the enter read one grammar.

use serde::{Deserialize, Serialize};

/// **The most loops an agent lays**, `LOOPS_LAID` (`weaver-admin-Spec`
/// section 4).
pub const LOOPS_LAID: usize = 8;

/// **The most bytes a loop's name holds.**
pub const NAME_BOUND: usize = 64;

/// **The decode cap a loop laid without one takes**, `max_decodes` absent.
pub const DECODES_DEFAULT: u8 = 8;

/// **The most times a pass consults the further models**, counted over all of
/// them.
pub const CONSULTS_DEFAULT: u8 = 8;

/// **The largest decode cap a loop may declare.**
pub const DECODES_MAX: u8 = 63;

/// **The name an unnamed ask reads as** (the planning seat's answer of
/// 2026-12-17): on a connection below version 10, `install_loop` and `loop`
/// carry no name and answer as for this one, and the composer of a load names
/// this loop where it is laid.
pub const DEFAULT_NAME: &str = "default";

/// **The most bytes `read-loop`'s input holds**, its newline included.
pub const READ_INPUT_BOUND: usize = 128;

/// **The one name no loop takes**, `wires`, whose wire file is the retired
/// layout's one `loop/wires.py` (the planning seat's review of 2026-12-17 on
/// #834): a loop of that name would lay the file the folder is refused for.
pub const RESERVED_NAME: &str = "wires";

/// **A loop's name**: 1 to [`NAME_BOUND`] bytes of `a` to `z`, `0` to `9`
/// and `-`, other than [`RESERVED_NAME`]. Admin's lines, the service, the
/// enter and a route's `loop` (`config::loop_name_admitted`) read this one
/// grammar.
pub fn name_admitted(name: &str) -> bool {
    !name.is_empty()
        && name != RESERVED_NAME
        && name.len() <= NAME_BOUND
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// **A loop's decode cap**: from 1 to [`DECODES_MAX`].
pub fn decodes_admitted(cap: u64) -> bool {
    (1..=u64::from(DECODES_MAX)).contains(&cap)
}

/// **What `read-loop` is asked**: one laid loop by its name, or the list of
/// every laid loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopRead {
    Named(String),
    List,
}

/// **`read-loop`'s line**, `input` as read to its end: exactly
/// `{"name":"<name>"}` with an admitted name, or `{"list":{}}`, with at most
/// one newline closing it and at most [`READ_INPUT_BOUND`] bytes in all.
pub fn read_loop_line(input: &[u8]) -> Result<LoopRead, &'static str> {
    if input.len() > READ_INPUT_BOUND {
        return Err("the input passes 128 bytes");
    }
    let line = input.strip_suffix(b"\n").unwrap_or(input);
    if line == br#"{"list":{}}"# {
        return Ok(LoopRead::List);
    }
    let name = line
        .strip_prefix(br#"{"name":""#)
        .and_then(|rest| rest.strip_suffix(br#""}"#))
        .ok_or("the line is not {\"name\":\"<name>\"} or {\"list\":{}}")?;
    std::str::from_utf8(name)
        .ok()
        .filter(|name| name_admitted(name))
        .map(|name| LoopRead::Named(name.to_string()))
        .ok_or("the name is not 1 to 64 bytes of a to z, 0 to 9 and -, other than wires")
}

/// **One laid loop in `read-loop`'s list** (`LoopsListed`): its name, the
/// sha256 and byte count of its wire file, the file's modification time in
/// UTC to the second, and its decode cap. No bytes travel with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListedLoop {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
    pub laid: String,
    pub max_decodes: u8,
}

/// **One laid loop a serving enter carries** (`weaver-coordinator-Spec` section
/// 2.5, `weaver-types-Spec` section 4): its name, its wire file's path as
/// admin read it, the sha256 hex of the bytes admin read, lowercase, and its
/// decode cap. The `load` event names each the same way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaidLoop {
    pub name: String,
    pub file: String,
    pub sha256: String,
    pub max_decodes: u8,
}

/// **The laid loops an enter carries, judged** (`weaver-types-Spec` section
/// 4): at most [`LOOPS_LAID`], in name order with no name twice, each name
/// and cap under the grammar, each `sha256` 64 lowercase hex characters and
/// each `file` named. Whether a serving enter carries one at all is admin's
/// to judge, as it judges `wires`; the binding they ride is the enter's
/// (`EnterPayload::well_formed`).
pub fn loops_admitted(loops: &[LaidLoop]) -> bool {
    loops.len() <= LOOPS_LAID
        && loops.iter().all(|one| {
            name_admitted(&one.name)
                && decodes_admitted(u64::from(one.max_decodes))
                && one.sha256.len() == 64
                && one
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && !one.file.is_empty()
        })
        && loops.windows(2).all(|pair| pair[0].name < pair[1].name)
}

#[cfg(test)]
mod tests;
