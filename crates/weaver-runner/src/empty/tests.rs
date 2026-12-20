use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::scratch::Folder;

fn names(path: &Path) -> Vec<String> {
    std::fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

/// Perturbation: drop the `fchmodat` and the closed folders stop the walk.
#[test]
fn every_entry_goes_and_the_root_stays() {
    let root = Folder::new("empty");
    let at = |rel: &str| root.0.join(rel);
    std::fs::create_dir_all(at("a/b/c/d")).unwrap();
    std::fs::write(at("a/b/c/d/file"), b"x").unwrap();
    std::fs::write(at("a/file"), b"x").unwrap();
    std::fs::hard_link(at("a/file"), at("hard")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", at("link")).unwrap();
    std::os::unix::fs::symlink("a", at("dirlink")).unwrap();
    std::fs::create_dir(at("closed")).unwrap();
    std::fs::write(at("closed/file"), b"x").unwrap();
    std::fs::set_permissions(at("closed"), std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::create_dir(at("readonly")).unwrap();
    std::fs::write(at("readonly/file"), b"x").unwrap();
    std::fs::set_permissions(at("readonly"), std::fs::Permissions::from_mode(0o555)).unwrap();
    for n in 0..300 {
        std::fs::write(at(&format!("many-{n}")), b"").unwrap();
    }
    let mut deep = at("deep");
    for _ in 0..64 {
        deep = deep.join("d");
    }
    std::fs::create_dir_all(&deep).unwrap();
    empty(&root.fd(), Instant::now() + Duration::from_secs(15)).unwrap();
    assert!(names(&root.0).is_empty(), "{:?}", names(&root.0));
    assert!(Path::new("/etc/passwd").exists(), "no link is followed");
}

#[test]
fn the_bound_ends_the_walk() {
    let root = Folder::new("bound");
    std::fs::write(root.0.join("file"), b"x").unwrap();
    let refused = empty(&root.fd(), Instant::now()).unwrap_err();
    assert!(refused.contains("bound"), "{refused}");
}
