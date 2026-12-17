//! Test-only: the conversation and held-turn grammar of `weaver-admin-Spec`
//! section 4 and `weaver-admin-operator-contract` sections 8.17 and 8.19.

use super::*;

/// **The setting is read exactly** (section 8.19): a channel and a name, or
/// `null` to clear, at most one newline; a leading zero, a channel past 2^53 -
/// 1, a space, another member, a name out of the grammar or past 64 bytes,
/// and an input past 128 bytes each refuse.
///
/// Perturbations: admit a leading zero, and `007` reads as 7; drop the
/// channel's bound, and 2^53 reads; admit any name, and the spaced name reads.
#[test]
fn a_setting_is_one_exact_line() {
    assert_eq!(
        read_setting(b"{\"channel\":0,\"conversation\":\"c-2026-12-16-a\"}\n"),
        Ok((0, Some("c-2026-12-16-a".to_string())))
    );
    assert_eq!(
        read_setting(b"{\"channel\":9007199254740991,\"conversation\":null}"),
        Ok((CHANNEL_MAX, None))
    );
    let name = "a".repeat(NAME_BOUND);
    let longest = format!("{{\"channel\":9007199254740991,\"conversation\":\"{name}\"}}\n");
    assert!(longest.len() <= SETTING_INPUT_BOUND);
    assert_eq!(
        read_setting(longest.as_bytes()),
        Ok((CHANNEL_MAX, Some(name)))
    );
    for refused in [
        &b""[..],
        b"{\"channel\":007,\"conversation\":\"a\"}",
        b"{\"channel\":9007199254740992,\"conversation\":\"a\"}",
        b"{\"channel\":-1,\"conversation\":\"a\"}",
        b"{\"channel\":1,\"conversation\":\"a b\"}",
        b"{\"channel\":1,\"conversation\":\"\"}",
        b"{\"channel\":1,\"conversation\":\"a\"}\n\n",
        b"{\"channel\": 1,\"conversation\":\"a\"}",
        b"{\"conversation\":\"a\",\"channel\":1}",
        b"{\"channel\":1,\"conversation\":\"a\",\"x\":1}",
        b"{\"channel\":1,\"conversation\":\"a/b\"}",
    ] {
        assert!(
            read_setting(refused).is_err(),
            "{}",
            String::from_utf8_lossy(refused)
        );
    }
    let long = format!(
        "{{\"channel\":1,\"conversation\":\"{}\"}}",
        "a".repeat(NAME_BOUND + 1)
    );
    assert!(read_setting(long.as_bytes()).is_err());
    assert!(read_setting(&[b' '; SETTING_INPUT_BOUND + 1]).is_err());
}

/// **A held turn's answer is read exactly** (section 8.17): the run and the
/// turn as a compact writer spells them, each 1 to 256 bytes with no control
/// character; the input's shape refuses `input`, a value out of range names
/// its part.
///
/// Perturbations: skip the spelling comparison, and the reordered line reads;
/// read any string as a run, and the empty run reads.
#[test]
fn a_held_turns_answer_is_one_exact_line() {
    assert_eq!(
        read_hold(b"{\"run\":\"r-1\",\"turn\":\"7\"}\n"),
        Ok(("r-1".to_string(), "7".to_string()))
    );
    let quoted = serde_json::to_vec(&serde_json::json!({"run": "a\"b", "turn": "c\\d"})).unwrap();
    assert_eq!(
        read_hold(&quoted),
        Ok(("a\"b".to_string(), "c\\d".to_string()))
    );
    let most = "\"".repeat(HOLD_PART_BOUND);
    let longest = serde_json::to_vec(&serde_json::json!({"run": most, "turn": most})).unwrap();
    assert!(longest.len() < HOLD_INPUT_BOUND);
    assert!(read_hold(&longest).is_ok());
    for (refused, fault) in [
        (&b""[..], HoldFault::Input),
        (b"{\"turn\":\"7\",\"run\":\"r-1\"}", HoldFault::Input),
        (b"{\"run\": \"r-1\",\"turn\":\"7\"}", HoldFault::Input),
        (b"{\"run\":\"r-1\",\"turn\":7}", HoldFault::Input),
        (
            b"{\"run\":\"r-1\",\"turn\":\"7\",\"x\":1}",
            HoldFault::Input,
        ),
        (b"{\"run\":\"\\u0072\",\"turn\":\"7\"}", HoldFault::Input),
        (b"{\"run\":\"\",\"turn\":\"7\"}", HoldFault::Run),
        (b"{\"run\":\"r\\n\",\"turn\":\"7\"}", HoldFault::Run),
        (b"{\"run\":\"r-1\",\"turn\":\"\"}", HoldFault::Turn),
    ] {
        assert_eq!(
            read_hold(refused).map_err(|(fault, _)| fault),
            Err(fault),
            "{}",
            String::from_utf8_lossy(refused)
        );
    }
    let long = serde_json::to_vec(
        &serde_json::json!({"run": "r".repeat(HOLD_PART_BOUND + 1), "turn": "7"}),
    )
    .unwrap();
    assert_eq!(read_hold(&long).map_err(|(f, _)| f), Err(HoldFault::Run));
}

/// **`conversations` holds rising channels, compact, at most 64** (section
/// 4): it reads back what [`spell_file`] wrote; a line out of order, a
/// repeated channel, a spaced line, a 65th line, a missing last newline and a
/// name out of the grammar each refuse.
///
/// Perturbations: compare channels with `>` alone, and the repeated channel
/// reads; drop the line bound, and 65 lines read.
#[test]
fn the_file_holds_rising_channels_at_most_64() {
    let line = |channel, name: &str| ConversationLine {
        channel,
        conversation: name.to_string(),
        uid: 1000,
    };
    assert_eq!(judge_file(b""), Ok(Vec::new()));
    let two = vec![line(0, "a"), line(5, "b")];
    assert_eq!(judge_file(&spell_file(&two)), Ok(two.clone()));
    assert_eq!(
        spell_file(&two),
        b"{\"channel\":0,\"conversation\":\"a\",\"uid\":1000}\n{\"channel\":5,\"conversation\":\"b\",\"uid\":1000}\n"
    );
    let full: Vec<_> = (0..CONVERSATIONS_HELD as u64)
        .map(|c| line(c, "a"))
        .collect();
    assert_eq!(judge_file(&spell_file(&full)).map(|l| l.len()), Ok(64));
    let mut over = full.clone();
    over.push(line(64, "a"));
    assert!(judge_file(&spell_file(&over)).is_err());
    for refused in [
        spell_file(&[line(5, "b"), line(0, "a")]),
        spell_file(&[line(5, "b"), line(5, "c")]),
        b"{\"channel\":0,\"conversation\":\"a\",\"uid\":1000}".to_vec(),
        b"{\"channel\": 0,\"conversation\":\"a\",\"uid\":1000}\n".to_vec(),
        b"{\"channel\":0,\"conversation\":\"a b\",\"uid\":1000}\n".to_vec(),
        b"\n".to_vec(),
    ] {
        assert!(
            judge_file(&refused).is_err(),
            "{}",
            String::from_utf8_lossy(&refused)
        );
    }
}

/// **A setting replaces, inserts in order, clears, and refuses a 65th
/// channel** (section 4): the lines stay in `channel` order, a channel's line
/// replaced keeps one line, `None` removes it, and a full file refuses a new
/// channel while it still takes a change to a channel it holds.
///
/// Perturbations: push rather than insert, and the order breaks; count the
/// channel being replaced, and the full file refuses its own change.
#[test]
fn a_setting_keeps_the_lines_in_order() {
    let kept = apply(&[], 5, Some("b"), 1).unwrap();
    let kept = apply(&kept, 0, Some("a"), 1).unwrap();
    assert_eq!(kept.iter().map(|l| l.channel).collect::<Vec<_>>(), [0, 5]);
    let kept = apply(&kept, 5, Some("c"), 2).unwrap();
    assert_eq!(kept[1].conversation, "c");
    assert_eq!(kept[1].uid, 2);
    assert_eq!(kept.len(), 2);
    let kept = apply(&kept, 0, None, 1).unwrap();
    assert_eq!(kept.iter().map(|l| l.channel).collect::<Vec<_>>(), [5]);
    let full: Vec<_> = (0..CONVERSATIONS_HELD as u64)
        .map(|c| ConversationLine {
            channel: c,
            conversation: "a".into(),
            uid: 1,
        })
        .collect();
    assert_eq!(apply(&full, 64, Some("a"), 1), None);
    assert!(apply(&full, 3, Some("z"), 1).is_some());
    assert_eq!(apply(&full, 64, None, 1).map(|l| l.len()), Some(64));
}

/// **The enter's member at its longest is 8209 bytes** (`weaver-admin-Spec`
/// section 4): 64 lines at 127 bytes each, as the Spec counts it.
#[test]
fn the_enters_member_is_bounded_as_the_spec_counts() {
    let longest: Vec<_> = (0..CONVERSATIONS_HELD as u64)
        .map(|c| ConversationLine {
            channel: CHANNEL_MAX - c,
            conversation: "a".repeat(NAME_BOUND),
            uid: u32::MAX,
        })
        .collect();
    assert_eq!(serde_json::to_vec(&longest[0]).unwrap().len(), 127);
    let member = format!(
        "\"conversations\":{}",
        serde_json::to_string(&longest).unwrap()
    );
    assert_eq!(member.len(), 8209);
}
