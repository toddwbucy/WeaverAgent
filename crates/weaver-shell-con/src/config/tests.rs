/// **No code outside `config.rs` and `tree.rs` names Python or bash**
/// (`weaver-shell-con-Spec` section 3), so what another tool would need is a
/// config and not a second path through the serve loop. The sources are read;
/// comments and the suite's own files are passed over.
///
/// Perturbation: name the interpreter or bash in `run.rs`, or a tool's name
/// in `lines.rs`, and this fails.
#[test]
fn no_code_outside_the_config_and_the_tree_names_a_program() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut read = 0;
    let mut named = Vec::new();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_str().unwrap().to_string();
        if path.is_dir() || ["config.rs", "tree.rs", "scratch.rs"].contains(&file.as_str()) {
            continue;
        }
        read += 1;
        for (number, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
            let code = line.split("//").next().unwrap().to_ascii_lowercase();
            if ["python", "interpreter", ".py", "bash", "busybox"]
                .iter()
                .any(|word| code.contains(word))
            {
                named.push(format!("{file}:{}: {line}", number + 1));
            }
        }
    }
    assert!(read > 10, "the sources are read: {read} files");
    assert!(named.is_empty(), "{named:#?}");
}
