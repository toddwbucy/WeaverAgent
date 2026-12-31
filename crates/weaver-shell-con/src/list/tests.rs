use super::*;

const SHA: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

fn file(path: &[u8]) -> Entry {
    Entry::File {
        path: path.to_vec(),
        sha: Sha::of(b"x"),
        mode: 0o644,
        bytes: 1,
        time: 1_234_567_891,
    }
}

fn folder(path: &[u8]) -> Entry {
    Entry::Folder {
        path: path.to_vec(),
        mode: 0o755,
        time: -1,
    }
}

/// Perturbation: without the sort, `write` keeps the order it was given.
#[test]
fn lines_are_sorted_by_the_written_path_and_a_folder_stands_first() {
    let link = Entry::Link {
        path: b"a/l".to_vec(),
        target: b"../no where".to_vec(),
        time: 0,
    };
    // By its bytes a newline sorts before `!`, and as written, `%0A`, after.
    let entries = [link, file(b"\n"), file(b"a.b"), file(b"!"), folder(b"a")];
    let text = write(&entries);
    let paths: Vec<&str> = text
        .lines()
        .skip(1)
        .map(|line| line.rsplit('\t').next().unwrap())
        .collect();
    assert_eq!(paths, ["!", "%0A", "a", "a.b", "a/l"]);
    assert_eq!(
        text.lines().nth(5).unwrap(),
        "link\t../no%20where\t-\t-\t0\ta/l"
    );
    assert_eq!(write(&parse(text.as_bytes()).unwrap()), text);
    assert_eq!(write(&[]), HEAD);
    assert_eq!(parse(HEAD.as_bytes()), Ok(Vec::new()));
}

/// Perturbation: without the `& 0o777` the mode keeps the other bits.
#[test]
fn a_line_is_spelled_one_way() {
    let entry = Entry::File {
        path: b"% \t\n\x7f\xff~!".to_vec(),
        sha: Sha::parse(SHA.as_bytes()).unwrap(),
        mode: 0o6750,
        bytes: 0,
        time: -5,
    };
    let text = format!("file\t{SHA}\t0750\t0\t-5\t%25%20%09%0A%7F%FF~!\n");
    assert_eq!(line(&entry), text);
}

/// Each refusal names its line. Perturbation: drop any one judgment of
/// `parse` and its row here is taken.
#[test]
fn another_spelling_is_refused_with_its_line() {
    let good = |path: &str| format!("file\t{SHA}\t0644\t1\t5\t{path}\n");
    let dir = |path: &str| format!("folder\t-\t0755\t-\t5\t{path}\n");
    let cases: Vec<(String, usize)> = vec![
        ("# weaver files 2\n".into(), 1),
        ("# weaver files 1".into(), 1),
        (format!("{HEAD}{}", good("a").trim_end()), 2),
        (format!("{HEAD}{}{}", good("a"), good("b").trim_end()), 3),
        (format!("{HEAD}{}\n", good("a")), 3),
        (format!("{HEAD}{}{}", good("b"), good("a")), 3),
        (format!("{HEAD}{}{}", good("a"), good("a")), 3),
        (format!("{HEAD}{}{}", dir("a"), good("a//b")), 3),
        (format!("{HEAD}{}", good(".")), 2),
        (format!("{HEAD}{}{}", dir("a"), good("a/..")), 3),
        (format!("{HEAD}{}", good("/a")), 2),
        (format!("{HEAD}{}", good("a/")), 2),
        (format!("{HEAD}{}", good("")), 2),
        (format!("{HEAD}{}", good("a/b")), 2),
        (format!("{HEAD}{}{}", good("a"), good("a/b")), 3),
        (format!("{HEAD}{}", good("a b")), 2),
        (format!("{HEAD}{}", good("%2f")), 2),
        (format!("{HEAD}{}", good("%e9")), 2),
        (format!("{HEAD}{}", good("%41")), 2),
        (format!("{HEAD}{}", good("%4")), 2),
        (format!("{HEAD}{}", good("%00")), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t01\t5\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t+1\t5\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t1\t05\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t1\t-0\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t1\t-05\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t1\t{}\ta\n", i128::MAX), 2),
        (format!("{HEAD}file\t{SHA}\t644\t1\t5\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t1644\t1\t5\ta\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0648\t1\t5\ta\n"), 2),
        (
            format!("{HEAD}file\t{}\t0644\t1\t5\ta\n", SHA.to_uppercase()),
            2,
        ),
        (format!("{HEAD}file\t{SHA}\t0644\t1\t5\n"), 2),
        (format!("{HEAD}file\t{SHA}\t0644\t1\t5\ta\tb\n"), 2),
        (format!("{HEAD}pipe\t-\t0644\t-\t5\ta\n"), 2),
        (format!("{HEAD}folder\tx\t0755\t-\t5\ta\n"), 2),
        (format!("{HEAD}folder\t-\t0755\t0\t5\ta\n"), 2),
        (format!("{HEAD}link\t\t-\t-\t5\ta\n"), 2),
        (format!("{HEAD}link\t%00\t-\t-\t5\ta\n"), 2),
        (format!("{HEAD}link\tb\t0777\t-\t5\ta\n"), 2),
        (format!("{HEAD}link\tb\t-\t1\t5\ta\n"), 2),
    ];
    for (text, number) in cases {
        let why = parse(text.as_bytes()).expect_err(&text);
        assert!(
            why.starts_with(&format!("line {number}: ")),
            "{text:?}: {why}"
        );
    }
}

/// A small generator with a fixed seed, so a failure comes back.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

/// Perturbation: let `unescape` take small hex digits, or `number` a leading
/// zero, and a taken text comes back with other bytes.
#[test]
fn damaged_texts_never_panic_and_what_is_taken_is_written_back() {
    let text = write(&[
        folder(b"d"),
        folder(b"d/e e"),
        file(b"d/e e/%\xff"),
        file(b"z"),
        Entry::Link {
            path: b"l".to_vec(),
            target: b"d/\n".to_vec(),
            time: 10,
        },
    ])
    .into_bytes();
    let bytes = b"\t\n %/.-+0123456789abcdefABCDEFghiklnoprstz#\0\xff";
    let mut seeded = Seeded(0x9e37_79b9_7f4a_7c15);
    let mut taken = 0;
    for _ in 0..100_000 {
        let mut damaged = text.clone();
        for _ in 0..=seeded.below(3) {
            let at = seeded.below(damaged.len().max(1)).min(damaged.len());
            let byte = bytes[seeded.below(bytes.len())];
            match seeded.below(4) {
                0 => damaged.insert(at, byte),
                1 if at < damaged.len() => drop(damaged.remove(at)),
                2 => damaged.truncate(at),
                _ if at < damaged.len() => damaged[at] = byte,
                _ => damaged.push(byte),
            }
        }
        if let Ok(entries) = parse(&damaged) {
            taken += 1;
            assert_eq!(write(&entries).into_bytes(), damaged);
        }
    }
    assert!(taken > 1000, "{taken} taken, too few to judge by");
}
