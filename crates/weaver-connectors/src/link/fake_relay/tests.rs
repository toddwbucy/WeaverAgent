//! The fake relay's own reads of a file that changes under it.

use super::*;

/// **A file that shrank since its size was read answers its length**, the
/// end of the last record it still holds. Perturbation: read the chunk
/// whole or panic.
#[test]
fn a_shrunk_file_has_a_complete_length() {
    let dir = crate::test_dir::tempdir().unwrap();
    let path = dir.path().join("trace");
    std::fs::write(&path, b"one\ntw").unwrap();
    let file = std::fs::File::open(&path).unwrap();
    assert_eq!(complete_length(&file, 100), 4);
}
