use std::time::Duration;

use super::*;
use crate::scratch::Folder;

const LIMIT: u64 = 1 << 30;

fn far() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

/// A store, a socket's folder with `keep` in it, and a folder to save.
struct Places {
    store: Folder,
    serve: Folder,
    work: Folder,
}

impl Places {
    fn new() -> Places {
        let places = Places {
            store: Folder::new("files-store"),
            serve: Folder::new("files-serve"),
            work: Folder::new("files-work"),
        };
        places.keep(b"");
        places
    }

    fn keep(&self, text: &[u8]) {
        std::fs::write(self.serve.0.join(KEEP), text).unwrap();
    }

    fn open(&self, limit: u64) -> Files {
        Files::open(&self.store.fd(), &self.serve.fd(), limit).unwrap()
    }

    fn put(&self, byte: u8) {
        std::fs::write(self.work.0.join("f"), vec![byte; 100_000]).unwrap();
    }

    fn lists(&self) -> Vec<String> {
        std::fs::read_dir(self.store.0.join("lists"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

#[test]
fn keep_is_one_sha_on_each_closed_line() {
    let (a, b) = (Sha::of(b"a"), Sha::of(b"b"));
    assert_eq!(parse_keep(b"").unwrap(), BTreeSet::new());
    assert_eq!(
        parse_keep(format!("{a}\n{b}\n").as_bytes()).unwrap(),
        BTreeSet::from([a, b])
    );
    for (text, line) in [
        (format!("{a}"), 1),
        (format!("{a}\n{b}"), 2),
        (format!("{a}\n\n"), 2),
        (format!("{a} \n"), 1),
        (format!("{a}\r\n"), 1),
        (a.to_string().to_uppercase() + "\n", 1),
        (format!("{a}\nwords\n{b}\n"), 2),
    ] {
        let why = parse_keep(text.as_bytes()).unwrap_err();
        assert!(why.contains(&format!("line {line} ")), "{text:?}: {why}");
    }
}

/// **A full store is answered only after the lists not kept were removed and
/// the save tried once more.** The first list is an earlier run's, so only
/// `keep` can hold it.
///
/// Perturbation: answer the first `store_full`, and the second save fails.
#[test]
fn a_full_store_drops_what_is_not_kept_and_saves_again() {
    let places = Places::new();
    places.put(1);
    let mut log = Vec::new();
    let first = places
        .open(LIMIT)
        .save(&places.work.fd(), far(), &mut log)
        .unwrap()
        .list;
    places.put(2);
    // Kept, the first list leaves no room.
    places.keep(format!("{first}\n").as_bytes());
    let kept = places
        .open(150_000)
        .save(&places.work.fd(), far(), &mut log);
    assert_eq!(kept.unwrap_err().word, Word::StoreFull);
    assert_eq!(places.lists(), [first.to_string()]);
    // Not kept, it goes and the save fits.
    places.keep(b"");
    let saved = places
        .open(150_000)
        .save(&places.work.fd(), far(), &mut log)
        .unwrap();
    assert_eq!(places.lists(), [saved.list.to_string()]);
    assert!(log.is_empty(), "{:?}", String::from_utf8_lossy(&log));
}

/// Perturbation: take a bad line as no line, and the list is removed.
#[test]
fn a_keep_that_does_not_parse_removes_nothing_and_says_why() {
    let places = Places::new();
    places.put(1);
    let mut log = Vec::new();
    let first = places
        .open(LIMIT)
        .save(&places.work.fd(), far(), &mut log)
        .unwrap()
        .list;
    places.keep(b"cut");
    assert!(!places.open(LIMIT).tidy(false, far(), &mut log));
    assert_eq!(places.lists(), [first.to_string()]);
    let log = String::from_utf8(log).unwrap();
    assert!(
        log.starts_with("weaver-shell-con: the tidying removed nothing: keep: line 1 "),
        "{log}"
    );
}

#[test]
fn the_facts_file_is_one_line_written_over_the_last() {
    let places = Places::new();
    let mut files = places.open(LIMIT);
    let serve = places.serve.fd();
    let mut log = Vec::new();
    let read = || std::fs::read_to_string(places.serve.0.join(FACTS)).unwrap();
    files.lay(&places.work.fd(), None, far()).unwrap();
    // A name a run that was cut left behind.
    std::fs::write(places.serve.0.join(FACTS_NEW), b"left").unwrap();
    files.tell(&serve, &mut log);
    let line = read();
    let start = format!("{{\"list\":null,\"folder\":0,\"store\":0,\"limit\":{LIMIT},\"room\":");
    assert!(line.starts_with(&start) && line.ends_with("}\n"), "{line}");
    places.put(1);
    let saved = files.save(&places.work.fd(), far(), &mut log).unwrap();
    files.tell(&serve, &mut log);
    let facts: serde_json::Value = serde_json::from_str(&read()).unwrap();
    assert_eq!(facts["list"], saved.list.to_string());
    assert_eq!(facts["folder"], 100_000);
    assert!(facts["store"].as_u64().unwrap() > 100_000);
    assert!(!places.serve.0.join(FACTS_NEW).exists());
    assert!(log.is_empty());
}
