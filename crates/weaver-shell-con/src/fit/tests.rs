//! The room's suite: the costs read against `serde_json` itself, and the
//! line's judgment.

use super::*;

/// **A character costs what `serde_json` writes for it**, once and inside a
/// second string, for every character below `0x80` and multibyte samples.
/// The doubled rendering's six bytes of frame are the outer quotes and the
/// inner ones escaped.
///
/// Perturbation: cost a line feed 1, or a control character 2, and the
/// single cost fails; cost a quote 3 twice over, and the doubled one fails.
#[test]
fn a_character_costs_what_serde_json_writes() {
    let samples = (0u32..0x80).filter_map(char::from_u32).chain([
        '\u{80}',
        '\u{e9}',
        '\u{7ff}',
        '\u{800}',
        '\u{2028}',
        '\u{20ac}',
        '\u{feff}',
        '\u{fffd}',
        '\u{10000}',
        '\u{1f600}',
        '\u{10ffff}',
    ]);
    for c in samples {
        let once = serde_json::Value::from(c.to_string()).to_string();
        assert_eq!(cost(c), once.len() - 2, "{c:?} once: {once}");
        let twice = serde_json::Value::from(once).to_string();
        assert_eq!(cost_twice(c), twice.len() - 6, "{c:?} twice: {twice}");
        assert_eq!(rendered(&c.to_string()), cost(c));
    }
}

/// **A cut keeps whole units from the first and stops at the first that does
/// not fit**, and stdout takes of the room what stderr does not use, sure of
/// half.
///
/// Perturbations: compare with `>=`, and a unit that exactly fills the room
/// is cut; always answer half, and stdout loses the room a short stderr
/// leaves.
#[test]
fn a_cut_keeps_whole_units_and_each_stream_half() {
    let units = [(2usize, 1usize), (6, 1), (1, 3), (1, 1)];
    for (room, size, cost, whole) in [
        (1, 0, 0, false),
        (2, 1, 2, false),
        (7, 1, 2, false),
        (8, 2, 8, false),
        (9, 5, 9, false),
        (10, 6, 10, true),
    ] {
        assert_eq!(
            keep(units.into_iter(), room),
            Kept { size, cost, whole },
            "room {room}"
        );
    }
    assert_eq!(keep(std::iter::empty(), 0), Kept::NOTHING);
    let tail = |cost, whole| Kept {
        size: cost,
        cost,
        whole,
    };
    assert_eq!(head_room(100, &tail(10, true)), 90);
    assert_eq!(head_room(100, &Kept::NOTHING), 100);
    assert_eq!(head_room(100, &tail(50, true)), 50);
    assert_eq!(head_room(100, &tail(51, true)), 50);
    assert_eq!(head_room(100, &tail(10, false)), 50);
    assert_eq!(head_room(101, &tail(51, true)), 50);
    assert_eq!(head_room(101, &tail(101, false)), 50);
}

/// **A line is made only of an object within its kind's room**: the number
/// less the string's two quotes, and for every kind but a result less the
/// coordinator loop's words. One byte more and there is no line.
///
/// Perturbations: leave either out, or judge with `<`, and a row fails.
#[test]
fn a_line_is_made_only_within_its_kinds_room() {
    for (kind, name, lead) in [
        (Kind::Result, "result", 0),
        (Kind::Refused, "refused", ANSWER_LEAD),
        (Kind::Errored, "errored", ANSWER_LEAD),
        (Kind::Killed, "killed", ANSWER_LEAD),
    ] {
        for number in [ANSWER_LEAST, 16_384, ANSWER_MOST] {
            let room = number as usize - 2 - lead;
            assert_eq!(kind.room(number), room);
            let exact = "x".repeat(room);
            let line = Line::judged(kind, &exact, number).expect("the room's own length");
            assert_eq!(line.bytes(), format!("{{\"{name}\":{exact}}}\n").as_bytes());
            assert_eq!(Line::judged(kind, &"x".repeat(room + 1), number), None);
            // A quote takes two bytes of the message.
            assert_eq!(Line::judged(kind, &"\"".repeat(room / 2 + 1), number), None);
        }
    }
}
