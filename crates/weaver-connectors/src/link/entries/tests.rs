//! The backlog's window and its report of drops, at the bounds.

use super::*;

/// Hand out entries as a connection's pump does, from `sent` until the
/// window is full, and answer the highest sent.
fn pump(entries: &Entries, mut sent: u64) -> u64 {
    while let Some((seq, _)) = entries.next_after(sent) {
        sent = seq;
    }
    sent
}

/// **A sent entry pushed out of the backlog still fills the window**, until
/// it is acknowledged or the connection is made anew. Perturbations: count
/// the backlog's entries alone, and a seventeenth is sent; keep the count
/// across `reconnected`, and the new connection sends none.
#[test]
fn the_window_holds_after_drops() {
    let entries = Entries::new("admin-con");
    for i in 0..=WINDOW {
        entries.push("admin-con", json!(i));
    }
    let sent = pump(&entries, 0);
    assert_eq!(sent, WINDOW as u64);
    for i in 0..BACKLOG_ENTRIES {
        entries.push("admin-con", json!(i));
    }
    assert!(
        entries.next_after(sent).is_none(),
        "a seventeenth entry is sent while 16 sent ones wait unacknowledged"
    );
    assert!(
        entries.unacknowledged(sent),
        "the dropped entries that were sent still wait"
    );
    // A resend sends the oldest kept entry once, and its acknowledgement
    // opens the window whole.
    let again = pump(&entries, 0);
    assert!(again > sent);
    assert!(entries.next_after(again).is_none());
    entries.ack(&entries.run(), again);
    assert_eq!(pump(&entries, again), again + WINDOW as u64);
    // A new connection has sent nothing, of what was dropped since neither.
    for i in 0..BACKLOG_ENTRIES {
        entries.push("admin-con", json!(i));
    }
    entries.reconnected();
    let first = entries.next_after(0).expect("an entry to send").0;
    assert_eq!(pump(&entries, 0), first + WINDOW as u64 - 1);
}

/// **The report of drops drops nothing**: with the backlog full by bytes it
/// waits, and goes once an acknowledgement makes room. Perturbation: look
/// at the count of entries alone, and the report pushes one more out.
#[test]
fn the_drop_report_drops_nothing() {
    let entries = Entries::new("admin-con");
    let each = BACKLOG_BYTES / 128 - "admin-con".len() - 2;
    for _ in 0..129 {
        entries.push("admin-con", json!("x".repeat(each)));
    }
    assert_eq!(entries.held(), (128, 1));
    entries.reconnected();
    assert_eq!(
        entries.next_after(0).expect("an entry").0,
        2,
        "the report pushed the oldest entry out"
    );
    assert_eq!(entries.held(), (128, 1), "the report waits");
    entries.ack(&entries.run(), 2);
    assert_eq!(
        entries.held(),
        (128, 0),
        "the report went once there was room"
    );
}
