use std::{fs, process::Command};

#[test]
fn refuses_unknown_group_and_existing_destination() {
    let root = std::env::temp_dir().join(format!("fluid-section-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let run = |id: &str| {
        Command::new(env!("CARGO_BIN_EXE_sections"))
            .current_dir(&root)
            .arg(id)
            .output()
            .unwrap()
    };
    for bad in ["P2-D05-900", "P2-D17-900", "P2-D01-12", "P2-D02-../x"] {
        assert!(!run(bad).status.success());
        assert!(!root.join("results").exists());
    }
    let dir = root.join("results/P2-D01-900");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("COMPLETE"), b"old").unwrap();
    assert!(!run("P2-D01-900").status.success());
    assert_eq!(fs::read(dir.join("COMPLETE")).unwrap(), b"old");
    assert!(!run("P2-D02-900").status.success());
    assert!(!root.join("results/P2-D02-900/COMPLETE").exists());
    fs::remove_dir_all(root).unwrap();
}
