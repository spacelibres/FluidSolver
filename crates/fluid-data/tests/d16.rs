use std::path::Path;
use std::process::Command;

#[test]
fn reject_invalid_arguments_before_opening_the_file() {
    for args in [
        vec!["3200"],
        vec!["123"],
        vec!["other.h5"],
        vec!["100", "400"],
    ] {
        // 包目录中没有数据，若先尝试打开文件，错误类型将是 NotFound。
        let output = Command::new(env!("CARGO_BIN_EXE_d16-audit"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("d16-audit [100|400|1000|2000]"));
    }
}

#[test]
#[ignore = "需要本地 D16 方腔文件"]
fn compare_all_fields_with_h5dump() {
    let output = Command::new(env!("CARGO_BIN_EXE_d16-audit"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected = include_str!("../../../research/manifests/D16_FIELDS.csv");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        expected.replace("\r\n", "\n")
    );
}
