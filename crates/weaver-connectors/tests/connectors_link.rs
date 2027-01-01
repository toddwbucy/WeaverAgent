//! conforms: web-the-webauthn-library-links-into-the-server-alone
//!
//! **The connectors carry no `libcrypto`** (design section 2): gate-con and
//! admin-con run on agent boxes, where a new shared library is a
//! provisioning change, so the WebAuthn library's OpenSSL is the server
//! binary's alone. Two instruments: `ldd` on the binaries this build made, and
//! the dependency graph of the package that holds them, which holds no
//! `openssl-sys` at all. That `ldd` reads the library is shown on the server's
//! binary, in the server's own `tests/connectors_link.rs`.
//!
//! conforms: web-the-connectors-build-holds-no-x509-parser
//!
//! **Nor the console's request parser** (Spec 8.1, 8.2): `x509-parser` is in
//! that graph neither.
//!
//! **And whose files a connector reads has no second rule in this package.**

use std::process::Command;

fn ldd(binary: &str) -> Option<String> {
    let output = Command::new("ldd").arg(binary).output().ok()?;
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let error = String::from_utf8_lossy(&output.stderr);
    // A static binary is no failure, though `ldd` exits 1 for it.
    assert!(
        output.status.success()
            || said.contains("not a dynamic executable")
            || error.contains("not a dynamic executable"),
        "ldd {binary} failed: {said}{error}"
    );
    Some(said)
}

/// **This build's connectors link no `libcrypto`.** Perturbation: name a
/// binary that is not there, and the failed `ldd` fails this.
#[test]
fn the_connectors_link_no_libcrypto() {
    for connector in [
        env!("CARGO_BIN_EXE_gate-con"),
        env!("CARGO_BIN_EXE_admin-con"),
    ] {
        let Some(linked) = ldd(connector) else {
            eprintln!("skipped: no ldd on this host");
            return;
        };
        assert!(
            !linked.contains("libcrypto") && !linked.contains("libssl"),
            "{connector} links OpenSSL: {linked}"
        );
    }
}

/// **The install's connector build compiles no OpenSSL at all**: `openssl-sys`
/// is in no normal dependency of the package that holds them, so the
/// connectors cannot link it whatever the linker does. Nor `x509-parser`,
/// the console's request parser, nor SQLite (`rusqlite` and its bundled
/// `libsqlite3-sys`, the `schema` feature's), which `ldd` cannot see, being
/// compiled in (CodeRabbit on #443).
///
/// Perturbation: make `rusqlite`, or rcgen's `x509-parser` feature, a
/// dependency of this package, and the graph holds it.
#[test]
fn the_connector_build_without_passkeys_holds_no_openssl() {
    let output = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--locked",
            "--offline",
            "-e",
            "normal",
            "-p",
            "weaver-connectors",
            "--prefix",
            "none",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8_lossy(&output.stdout);
    assert!(
        tree.contains("weaver-connectors"),
        "the tree was read: {tree}"
    );
    for crate_name in [
        "openssl-sys",
        "webauthn-rs",
        "x509-parser",
        "rusqlite",
        "libsqlite3-sys",
    ] {
        assert!(
            !tree
                .lines()
                .any(|line| line.starts_with(&format!("{crate_name} "))),
            "{crate_name} is in the connector build's graph"
        );
    }
}

/// **A connector reads root's files alone, and no code of the connectors names
/// another rule** (Spec 8.1): `Trust::connector` names owner 0 outside this
/// package's own unit tests; `Trust::invoking`, the staging tool's and the
/// tests', stands in none of its files but the tests' own; and a `Trust` is
/// put together in `client.rs` alone.
///
/// Perturbation: read gate-con's config under `Trust::invoking` in its
/// `main`, and this names the file.
#[test]
fn the_connectors_name_no_rule_but_their_own() {
    assert_eq!(weaver_connectors::link::client::Trust::connector().owner, 0);
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut dirs = vec![src.clone()];
    let (mut read, mut named) = (Vec::new(), Vec::new());
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            if path.is_dir() {
                dirs.push(path);
            } else if !name.ends_with("_tests.rs") && !name.ends_with("_rig.rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                if text.contains("Trust::invoking")
                    || (text.contains("Trust {") && name != "client.rs")
                {
                    named.push(path.strip_prefix(&src).unwrap().display().to_string());
                }
                read.push(name);
            }
        }
    }
    for program in ["gate-con.rs", "admin-con.rs", "client.rs"] {
        assert!(read.iter().any(|name| name == program), "{program} is read");
    }
    assert!(named.is_empty(), "{named:?}");
}
