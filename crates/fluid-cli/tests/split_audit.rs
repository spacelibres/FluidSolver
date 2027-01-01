use std::{fs, path::Path, process::Command};

#[test]
fn offline_checkout_needs_no_payload_and_refuses_lock_drift() {
    let tmp = std::env::temp_dir().join(format!("fluid-audit-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let dir = tmp.join("research/manifests");
    fs::create_dir_all(&dir).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/manifests");
    let names = [
        "SPLITS.jsonl",
        "STARTER_DATA.csv",
        "SOURCE_INDEX.csv",
        "PHASE2_DATA.csv",
    ];
    for name in names {
        let src = fs::read_to_string(source.join(name)).unwrap();
        fs::write(
            dir.join(name),
            src.replace("\r\n", "\n").replace('\n', "\r\n"),
        )
        .unwrap();
    }
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_split-audit"))
            .args(args)
            .current_dir(&tmp)
            .output()
            .unwrap()
    };
    let public = run(&["--check"]);
    assert!(public.status.success());
    assert!(
        String::from_utf8(public.stdout)
            .unwrap()
            .contains("正式盲测准入 0")
    );
    for args in [
        vec![],
        vec!["--local"],
        vec!["--check", "--local"],
        vec!["--reserved"],
    ] {
        let result = run(&args);
        assert!(!result.status.success() && result.stdout.is_empty());
    }
    for name in names {
        let f = dir.join(name);
        let original = fs::read_to_string(&f).unwrap();
        fs::write(&f, format!("{original} ")).unwrap();
        let out = run(&["--check"]);
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains("摘要已变"));
        fs::write(&f, original).unwrap();
    }
    for name in names {
        fs::remove_file(dir.join(name)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
    fs::remove_dir(tmp.join("research")).unwrap();
    fs::remove_dir(tmp).unwrap();
}
