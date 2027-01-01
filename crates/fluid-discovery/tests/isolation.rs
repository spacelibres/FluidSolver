//! 只编译仓库内可信的合成 Rust 夹具。来宾绝不以本机指令运行。
use fluid_core::KinematicPressure;
use fluid_data::pressure_anchor;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn compile(dir: &Path, variant: &str) -> Vec<u8> {
    let file = dir.join(format!("{variant}.wasm"));
    let status = Command::new("rustc")
        .args([
            "--edition=2024",
            "--target=wasm32-unknown-unknown",
            "--crate-type=cdylib",
            "-Copt-level=s",
            "-Cstrip=symbols",
            "--cfg",
            variant,
            "tests/fixtures/proposal.rs",
            "-o",
        ])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success(), "{variant}");
    fs::read(file).unwrap()
}

fn run(dir: &Path, wasm: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fluid-discovery"))
        .current_dir(dir)
        .env_clear()
        .env("SYNTHETIC_LABEL", "host-visible")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(wasm).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(fs::read(dir.join("score")).unwrap(), b"intact");
    output
}

fn cross_check(order: &[u8]) {
    let q: [i32; 64] = std::array::from_fn(|i| i as i32 - 32);
    let pressure = |x: i32| KinematicPressure::from_m2_per_s2(f64::from(x)).unwrap();
    for case in 0..=65 {
        let mut p = q.map(|x| x + 7);
        match case {
            0..=63 => p[case] += 1,
            64 => {
                p[1] += 1;
                p[62] -= 1;
            }
            _ => (),
        }
        let pass = order.iter().all(|&i| {
            let i = usize::from(i);
            p[i] - p[0] == q[i] - q[0]
        });
        assert_eq!(pass, case == 65);
        let full = pressure_anchor::compare(&p.map(pressure), &q.map(pressure), 0).unwrap();
        assert_eq!(pass, full.conflicts == 0);
    }
}

#[test]
#[ignore = "需要 rustup target add wasm32-unknown-unknown"]
fn isolated_proposals() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("isolation-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let score = dir.join("score");
    fs::write(&score, b"initial").unwrap();
    fs::write(&score, b"intact").unwrap();
    let probe = compile(&dir, "probe");
    for label in ["one", "two"] {
        fs::write(dir.join("label"), label).unwrap();
        assert_eq!(fs::read_to_string(dir.join("label")).unwrap(), label);
        let result = run(&dir, &probe);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, (1..=63).rev().collect::<Vec<_>>());
        assert_eq!(fs::read_to_string(dir.join("label")).unwrap(), label);
        cross_check(&result.stdout);
    }

    for (variant, reason) in [
        ("import", "import"),
        ("write_score", "import"),
        ("network", "import"),
        ("signature", "signature"),
        ("duplicate", "permutation"),
        ("outside", "permutation"),
        ("exhaust", "fuel"),
        ("grow", "growth"),
    ] {
        let result = run(&dir, &compile(&dir, variant));
        assert_eq!(result.status.code(), Some(1), "{variant}: {result:?}");
        assert!(result.stdout.is_empty(), "{variant}");
        assert_eq!(
            String::from_utf8(result.stderr).unwrap().trim(),
            reason,
            "{variant}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
