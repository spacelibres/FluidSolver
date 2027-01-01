//! 受限身份测试依赖本机 Windows 和 NTFS。只操作临时生成的合成材料。
#![cfg(windows)]
use std::process::Command;

#[test]
#[ignore = "需要可创建临时 AppContainer 的 Windows 环境和 NTFS"]
fn roles_are_separate_and_results_are_reproducible() {
    let out = Command::new(env!("CARGO_BIN_EXE_guarded"))
        .env("FLUID_SENTINEL", "present-only-in-coordinator")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        concat!(
            "processes=11 roles=2 access=denied memory=denied timeout=terminated ",
            "duplicate=rejected comparisons=264 trace=",
            "34a2d14b0995e85ce1f48da9191afcbf33c94b7641a4d861887248f35d1ee682"
        )
    );
    let costs = String::from_utf8(out.stderr).unwrap();
    assert!(costs.starts_with("peak_commit_bytes=") && costs.contains(" cpu_100ns="));
}
