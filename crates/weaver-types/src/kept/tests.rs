use super::*;

fn mark(digit: char, owner: &str) -> SavePointMark {
    SavePointMark {
        save_point: digit.to_string().repeat(64),
        owner: owner.into(),
    }
}

const PACK: &str = "tp-0123456789abcdef";

/// **The three asks read as they are spelled, and nothing near them does.**
#[test]
fn the_line_is_one_of_three() {
    let a = "a".repeat(64);
    assert_eq!(read_ask(b"{\"keep\":10}\n"), Ok(KeepAsk::Keep(10)));
    assert_eq!(read_ask(b"{\"keep\":1}"), Ok(KeepAsk::Keep(1)));
    assert_eq!(read_ask(b"{\"keep\":1000}"), Ok(KeepAsk::Keep(1000)));
    let named = |verb: &str, owner: &str| {
        format!("{{\"{verb}\":{{\"save_point\":\"{a}\",\"owner\":\"{owner}\"}}}}")
    };
    assert_eq!(
        read_ask(named("mark", PACK).as_bytes()),
        Ok(KeepAsk::Mark(mark('a', PACK)))
    );
    assert_eq!(
        read_ask(named("unmark", "person").as_bytes()),
        Ok(KeepAsk::Unmark(mark('a', "person")))
    );
    assert!(named("unmark", PACK).len() < KEEP_INPUT_BOUND);
    for wrong in [
        String::new(),
        "{}".into(),
        "{\"keep\":0}".into(),
        "{\"keep\":1001}".into(),
        "{\"keep\":-1}".into(),
        "{\"keep\":1.0}".into(),
        "{\"keep\": 10}".into(),
        "{\"keep\":10}\n\n".into(),
        "{\"keep\":10,\"keep\":11}".into(),
        "{\"keep\":\"10\"}".into(),
        named("mark", "Person"),
        named("mark", ""),
        named("mark", "tp-0123456789ABCDEF"),
        named("mark", "tp-0123456789abcde"),
        named("mark", "tp-0123456789abcdef0"),
        named("forget", "person"),
        named("mark", "person").replace(&a, &"A".repeat(64)),
        named("mark", "person").replace("\"owner\"", "\"owners\""),
        " ".repeat(KEEP_INPUT_BOUND + 1),
    ] {
        assert!(read_ask(wrong.as_bytes()).is_err(), "{wrong}");
    }
}

/// **Two owners are two marks, the same ask twice changes nothing**, and one
/// mark past the bound is none.
#[test]
fn a_mark_is_one_owners_and_stands_once() {
    let begun = Kept::default();
    assert_eq!((begun.keep, begun.marks.len()), (10, 0));
    let person = KeepAsk::Mark(mark('a', "person"));
    let pack = KeepAsk::Mark(mark('a', PACK));
    let both = begun.after(&person).unwrap().after(&pack).unwrap();
    assert_eq!(both.after(&person), Some(both.clone()));
    assert_eq!(both.owners(&"a".repeat(64)), ["person", PACK]);
    let left = both.after(&KeepAsk::Unmark(mark('a', "person"))).unwrap();
    assert_eq!(left.marks, [mark('a', PACK)]);
    assert!(left.marked(&"a".repeat(64)) && !left.marked(&"b".repeat(64)));
    assert_eq!(
        left.after(&KeepAsk::Unmark(mark('b', "person"))),
        Some(left.clone())
    );
    assert_eq!(left.after(&KeepAsk::Keep(3)).unwrap().keep, 3);

    let full = Kept {
        keep: 10,
        marks: (0..MARKS_HELD)
            .map(|n| mark('c', &format!("tp-{n:016x}")))
            .collect(),
    };
    assert_eq!(full.after(&person), None);
    let held = KeepAsk::Mark(full.marks[7].clone());
    assert_eq!(full.after(&held), Some(full.clone()));
    assert!(full.spelled().len() as u64 <= KEPT_FILE_BOUND);
    assert_eq!(Kept::read(&full.spelled()), Ok(full));
}

/// **The file reads back as it was written, and nothing else reads.**
#[test]
fn the_file_reads_only_as_written() {
    let kept = Kept {
        keep: 3,
        marks: vec![mark('a', "person"), mark('b', PACK)],
    };
    assert_eq!(Kept::read(&kept.spelled()), Ok(kept.clone()));
    let twice = Kept {
        keep: 3,
        marks: vec![mark('a', "person"), mark('a', "person")],
    };
    assert!(Kept::read(&twice.spelled()).is_err());
    let many = Kept {
        keep: 3,
        marks: (0..=MARKS_HELD)
            .map(|n| mark('c', &format!("tp-{n:016x}")))
            .collect(),
    };
    assert!(Kept::read(&many.spelled()).is_err());
    let none = Kept {
        keep: 0,
        marks: Vec::new(),
    };
    assert!(Kept::read(&none.spelled()).is_err());
    let stranger = Kept {
        keep: 3,
        marks: vec![mark('a', "nobody")],
    };
    assert!(Kept::read(&stranger.spelled()).is_err());
    for wrong in [
        &b""[..],
        b"{\"keep\":3,\"marks\":[]}",
        b"{\"keep\":3}\n",
        b"{\"keep\":3, \"marks\":[]}\n",
        b"{\"keep\":3,\"marks\":[],\"more\":1}\n",
    ] {
        assert!(Kept::read(wrong).is_err());
    }
}
