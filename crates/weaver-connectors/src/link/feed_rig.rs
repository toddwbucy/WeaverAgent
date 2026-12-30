//! **What the feed's tests stand on**: a fake service at version 11 and the
//! lines it holds.

use super::fake_feed::Served;
use super::fake_service::FakeService;

/// The service's instance in the I01 row.
pub const I01: &str = "d07e4e5821f06451";

pub fn fake_at_11(grants: &[&str]) -> FakeService {
    let fake = FakeService::start(grants, "idle");
    fake.with(|s| s.speaks = 11);
    fake
}

/// A feed line of exactly `len` bytes, its newline after.
pub fn big_line(n: u64, len: usize) -> Vec<u8> {
    let head = format!("{{\"n\":{n},\"prev\":\"{}\",\"event\":\"", "0".repeat(64));
    let body = len - head.len() - 2;
    let mut line = head.into_bytes();
    line.extend((0..body).map(|i| b"0123456789abcdef"[i % 16]));
    line.extend_from_slice(b"\"}\n");
    assert_eq!(line.len(), len + 1);
    line
}

pub fn served(lines: Vec<Vec<u8>>) -> Served {
    Served {
        open: format!("{{\"open\":{{\"version\":11,\"instance\":\"{I01}\"}}}}\n").into_bytes(),
        lines,
        closes: false,
    }
}
