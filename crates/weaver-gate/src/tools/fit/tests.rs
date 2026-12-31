//! The room's suite: the costs read against `serde_json` itself, and the
//! reserve held to envelopes the channel's own `render` wrote. Every test is
//! plain: nothing here runs a tool.

use super::*;
use crate::channel::{ChannelFault, render_for_test};
use weaver_types::{ExchangeId, KillCause, Opener, OrganEnvelope, Payload, Position, ToolOutcome};

/// Every opener. The match makes a new one a compile error here, so the
/// reserve's watch cannot miss it.
fn openers() -> Vec<Opener> {
    let all = vec![
        Opener::Admin,
        Opener::Coordinator,
        Opener::Spu,
        Opener::Gate,
    ];
    for opener in &all {
        match opener {
            Opener::Admin | Opener::Coordinator | Opener::Spu | Opener::Gate => {}
        }
    }
    all
}

/// Every position, held the same way.
fn positions() -> Vec<Position> {
    let all = vec![Position::Open, Position::Continue, Position::Close];
    for position in &all {
        match position {
            Position::Open | Position::Continue | Position::Close => {}
        }
    }
    all
}

/// Every kill cause, held the same way.
fn causes() -> Vec<KillCause> {
    let all = vec![
        KillCause::Clock,
        KillCause::Cancel,
        KillCause::Unload,
        KillCause::FlowFailure,
        KillCause::Fault,
        KillCause::Memory,
    ];
    for cause in &all {
        match cause {
            KillCause::Clock
            | KillCause::Cancel
            | KillCause::Unload
            | KillCause::FlowFailure
            | KillCause::Fault
            | KillCause::Memory => {}
        }
    }
    all
}

/// Every outcome that carries `text`, a kill once for each cause.
fn outcomes(text: &str) -> Vec<ToolOutcome> {
    let mut all = vec![
        ToolOutcome::Result {
            content: text.to_string(),
        },
        ToolOutcome::Refused {
            reason: text.to_string(),
        },
        ToolOutcome::Errored {
            detail: text.to_string(),
        },
    ];
    for by in causes() {
        all.push(ToolOutcome::Killed {
            partial: Some(text.to_string()),
            by,
        });
    }
    for outcome in &all {
        match outcome {
            ToolOutcome::Result { .. }
            | ToolOutcome::Refused { .. }
            | ToolOutcome::Errored { .. }
            | ToolOutcome::Killed { .. } => {}
        }
    }
    all
}

/// **The longest message `outcome` can leave in**, rendered by the channel's
/// own `render`: every opener and position at a 20-digit ordinal, and a kill
/// by every cause, since `send_answer` may rewrite `unload` after the cut.
/// A render that faults is returned as the fault.
pub(in crate::tools) fn longest_message(outcome: &ToolOutcome) -> Result<usize, ChannelFault> {
    let variants = match outcome {
        ToolOutcome::Killed { partial, .. } => causes()
            .into_iter()
            .map(|by| ToolOutcome::Killed {
                partial: partial.clone(),
                by,
            })
            .collect(),
        other => vec![other.clone()],
    };
    let mut longest = 0;
    for variant in variants {
        for opener in openers() {
            for position in positions() {
                let envelope = OrganEnvelope {
                    exchange: ExchangeId {
                        opener: opener.clone(),
                        ordinal: u64::MAX,
                    },
                    position,
                    payload: Payload::ToolAnswer(variant.clone()),
                };
                longest = longest.max(render_for_test(&envelope)?.len());
            }
        }
    }
    Ok(longest)
}

/// **`outcome` leaves in one message whatever carries it**, the guarantee
/// both tools' suites assert on what they answer.
pub(in crate::tools) fn assert_sends(outcome: &ToolOutcome) {
    match longest_message(outcome) {
        Ok(length) => assert!(length <= MAX_ENVELOPE_BYTES),
        Err(fault) => panic!("the answer does not fit its message: {fault:?}"),
    }
}

/// **A character costs what `serde_json` writes for it**, once and inside a
/// second string, for every character below `0x80` and multibyte samples.
/// The doubled rendering's six bytes of frame are the outer quotes and the
/// inner ones escaped.
///
/// Perturbation: cost a line feed 1, or a control character 2, and the
/// single cost fails; cost a quote 3 twice over, and the doubled one fails.
#[test]
fn a_character_costs_what_serde_json_writes() {
    let samples = (0u32..0x80)
        .filter_map(char::from_u32)
        .chain([
            '\u{80}',
            '\u{a0}',
            '\u{e9}',
            '\u{7ff}',
            '\u{800}',
            '\u{2028}',
            '\u{2029}',
            '\u{20ac}',
            '\u{feff}',
            '\u{fffd}',
            '\u{10000}',
            '\u{1f600}',
            '\u{10ffff}',
        ])
        .collect::<Vec<_>>();
    assert!(samples.len() >= 0x80 + 13);
    for c in samples {
        let once = serde_json::to_string(&c.to_string()).expect("a string renders");
        assert_eq!(cost(c), once.len() - 2, "{c:?} once: {once}");
        let twice = serde_json::to_string(&once).expect("a string renders");
        assert_eq!(cost_twice(c), twice.len() - 6, "{c:?} twice: {twice}");
        assert_eq!(rendered(&c.to_string()), cost(c));
    }
}

/// **The reserve is the longest message with an empty text**, to the byte,
/// so the constant cannot rot: a longer word in any member fails this, and
/// so does a slack reserve.
///
/// Perturbation: lower `ENVELOPE_RESERVE` by one, and this fails; so does
/// the exact-fit test below, by a channel fault.
#[test]
fn the_reserve_is_the_longest_message_with_an_empty_text() {
    let longest = outcomes("")
        .iter()
        .map(|outcome| longest_message(outcome).expect("an empty answer renders"))
        .max()
        .expect("some outcome");
    assert_eq!(longest, ENVELOPE_RESERVE);
    assert_eq!(ROOM, MAX_ENVELOPE_BYTES - longest);
}

/// **A text of exactly the room renders at exactly the bound, in the
/// longest message, and one byte more is the channel's fault**: `fits` and
/// the channel's own judgment agree at the edge, for plain text and for text
/// that escapes.
///
/// Perturbation: let `fits` measure raw bytes, and the quotes are judged to
/// fit where the channel faults.
#[test]
fn a_text_of_exactly_the_room_is_the_most_that_sends() {
    let exact = "x".repeat(ROOM);
    assert!(fits(&exact, ROOM));
    let longest = outcomes(&exact)
        .iter()
        .map(|outcome| longest_message(outcome).expect("the exact text renders"))
        .max()
        .expect("some outcome");
    assert_eq!(longest, MAX_ENVELOPE_BYTES);
    let past = "x".repeat(ROOM + 1);
    assert!(!fits(&past, ROOM));
    assert!(outcomes(&past).iter().any(|outcome| {
        longest_message(outcome)
            == Err(ChannelFault::Truncated {
                bound: MAX_ENVELOPE_BYTES,
            })
    }));

    // Each quote renders as two bytes, so half the room of them is the most.
    let quotes = "\"".repeat(ROOM / 2);
    assert!(fits(&quotes, ROOM));
    for outcome in outcomes(&quotes) {
        assert_sends(&outcome);
    }
    let quotes = "\"".repeat(ROOM / 2 + 1);
    assert!(quotes.len() < ROOM && !fits(&quotes, ROOM));
    assert!(
        outcomes(&quotes)
            .iter()
            .any(|outcome| longest_message(outcome).is_err())
    );
}

/// **A cut keeps whole units from the first and stops at the first that
/// does not fit**, so the kept run is one piece of the stream.
///
/// Perturbation: compare with `>=`, and a unit that exactly fills the room
/// is cut; skip a unit that does not fit and go on, and the last case keeps
/// a later unit.
#[test]
fn a_cut_keeps_whole_units_within_the_room() {
    let units = [(2usize, 1usize), (6, 1), (1, 3), (1, 1)];
    for (room, size, cost, whole) in [
        (0, 0, 0, false),
        (1, 0, 0, false),
        (2, 1, 2, false),
        (7, 1, 2, false),
        (8, 2, 8, false),
        (9, 5, 9, false),
        (10, 6, 10, true),
        (99, 6, 10, true),
    ] {
        assert_eq!(
            keep(units.into_iter(), room),
            Kept { size, cost, whole },
            "room {room}"
        );
    }
    assert_eq!(keep(std::iter::empty(), 0), Kept::NOTHING);
}

/// **Each stream is sure of half the room, and stdout takes what stderr
/// does not use.** Stderr then takes what stdout's kept start leaves.
///
/// Perturbation: always answer half, and stdout loses the room a short
/// stderr leaves; always answer the rest, and a long stderr is left none.
#[test]
fn each_stream_is_sure_of_half_the_room() {
    let tail = |cost, whole| Kept {
        size: cost,
        cost,
        whole,
    };
    // A stderr that needs little: stdout takes the rest.
    assert_eq!(head_room(100, &tail(10, true)), 90);
    assert_eq!(head_room(100, &Kept::NOTHING), 100);
    assert_eq!(head_room(100, &tail(50, true)), 50);
    // One that needs more than its half, or was itself cut: stdout has half.
    assert_eq!(head_room(100, &tail(51, true)), 50);
    assert_eq!(head_room(100, &tail(100, true)), 50);
    assert_eq!(head_room(100, &tail(98, false)), 50);
    assert_eq!(head_room(100, &tail(10, false)), 50);
    // An odd room: stdout is sure of the smaller half and stderr the larger.
    assert_eq!(head_room(101, &tail(51, true)), 50);
    assert_eq!(head_room(101, &tail(52, true)), 50);
    assert_eq!(head_room(101, &tail(101, false)), 50);
}

/// **The rooms are the bound less what is not the answer's own text**: the
/// string's two quotes, and before a refusal, an error or a partial the
/// harness's own words. At the top of the range the room is still inside the
/// message's, which the build holds.
///
/// Perturbation: leave either out, and its row fails.
#[test]
fn a_bounds_rooms_leave_out_the_quotes_and_the_harnesss_words() {
    for (bound, result, led) in [
        (1_024, 1_022, 922),
        (16_384, 16_382, 16_282),
        (61_440, 61_438, 61_338),
    ] {
        assert_eq!(Rooms::of(bound), Rooms { result, led }, "{bound}");
    }
    assert_eq!(Rooms::LEAST, Rooms::of(1_024));
}

/// **This crate's own words fit the least bound**: whole up to exactly its
/// room, and one byte past it cut on a whole character, the bytes dropped
/// counted to the byte.
///
/// Perturbations: judge the fit with `<`, and the exact text is cut; count
/// the characters dropped and not the bytes, and the multibyte row fails.
#[test]
fn this_crates_own_words_fit_the_least_bound() {
    let room = Rooms::LEAST.led;
    let exact = "w".repeat(room);
    assert_eq!(prose(exact.clone()), exact);
    for unit in ["w", "\"", "\u{1}", "\u{e9}", "\u{1f600}"] {
        let whole = unit.repeat(room / cost(unit.chars().next().unwrap()) + 1);
        let said = prose(whole.clone());
        assert!(fits(&said, room), "{unit:?}");
        let (kept, marker) = said.split_once("... [cut: ").expect("the cut is said");
        assert!(whole.starts_with(kept) && kept.len() > 100, "{unit:?}");
        let dropped = marker.strip_suffix(" bytes dropped]").expect("a count");
        assert_eq!(dropped, (whole.len() - kept.len()).to_string(), "{unit:?}");
    }
}
