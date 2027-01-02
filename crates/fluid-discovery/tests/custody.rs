//! Default tests never need an actual label or a scoring process.
#![cfg(windows)]
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Trial(PathBuf);

impl Trial {
    fn new() -> io::Result<Self> {
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("custody-test-{}-{t}", std::process::id()));
        fs::create_dir(&root)?;
        for (src, name) in [
            (env!("CARGO_BIN_EXE_field-custody"), "field-custody.exe"),
            (env!("CARGO_BIN_EXE_field-judge"), "field-judge.exe"),
        ] {
            fs::copy(src, root.join(name))?;
        }
        Ok(Self(root))
    }
    fn call(&self, args: &[&str]) -> io::Result<Output> {
        Command::new(self.0.join("field-custody.exe"))
            .current_dir(&self.0)
            .args(args)
            .output()
    }
    fn reject(&self, args: &[&str]) -> io::Result<()> {
        let out = self.call(args)?;
        assert!(!out.status.success() && out.stdout.is_empty());
        Ok(())
    }
    fn freeze(&self) -> io::Result<String> {
        let mut label = vec![0; 8 + 40 * 48usize.pow(3)];
        label[..8].copy_from_slice(b"FSD16R01");
        fs::write(self.0.join("reference.bin"), label)?;
        let digest = "a".repeat(64);
        self.reject(&["freeze", &digest.to_uppercase(), &digest])?;
        let output = self.call(&["freeze", &digest, &digest])?;
        assert!(output.status.success());
        let raw = fs::read(self.0.join("freeze"))?;
        let pin = format!("{:x}", Sha256::digest(raw));
        assert_eq!(output.stdout, format!("{pin}\n").as_bytes());
        Ok(pin)
    }
}
impl Drop for Trial {
    fn drop(&mut self) {
        // Only this test's newly created workspace.
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn altered_freeze_is_rejected_before_claim() -> io::Result<()> {
    let t = Trial::new()?;
    let pin = t.freeze()?;
    let f = t.0.join("freeze");
    let mut raw = fs::read(&f)?;
    raw[60] ^= 1;
    fs::write(f, raw)?;
    t.reject(&["score", &pin])?;
    assert!(!t.0.join("first").exists());
    Ok(())
}

#[test]
fn missing_submission_spends_only_attempt() -> io::Result<()> {
    let t = Trial::new()?;
    let pin = t.freeze()?;
    t.reject(&["score", &pin])?;
    let first = t.0.join("first");
    assert_eq!(fs::read(first.join("state"))?, b"failed");
    assert!(!first.join("child").exists());
    let before = fs::read(first.join("receipt"))?;
    let seal = format!("{:x}", Sha256::digest(&before));
    let verify = t.call(&["verify", &pin, &seal])?;
    assert!(!verify.status.success() && verify.stdout.is_empty());
    assert!(String::from_utf8_lossy(&verify.stderr).contains("verified unsuccessful attempt"));
    fs::write(t.0.join("proposal.bin"), b"late")?;
    t.reject(&["score", &pin])?;
    assert_eq!(before, fs::read(first.join("receipt"))?);
    fs::write(first.join("err.bin"), b"")?;
    let altered = t.call(&["verify", &pin, &seal])?;
    assert!(!altered.status.success());
    assert!(!String::from_utf8_lossy(&altered.stderr).contains("verified unsuccessful attempt"));
    Ok(())
}

#[test]
fn submitted_origin_cannot_change_setup_or_host() -> io::Result<()> {
    let t = Trial::new()?;
    let field = vec![0; 12 + 32 * 48usize.pow(3)];
    let hash = format!("{:x}", Sha256::digest(&field));
    fs::write(t.0.join("proposal.bin"), field)?;
    let label = t.0.join("reference.bin");
    let mut reference = vec![0; 8 + 40 * 48usize.pow(3)];
    reference[..8].copy_from_slice(b"FSD16R01");
    fs::write(label, reference)?;
    let case = "calibration-v1/Re100/cube48/lid+y:Ux=1/nu=0.01/rest/--stream-48/FSMAC001";
    let host = format!(
        "{:x}",
        Sha256::digest(fs::read(env!("CARGO_BIN_EXE_field-custody"))?)
    );
    let candidate = "c".repeat(64);
    for row in [
        format!("{case}\n{candidate}\n{hash}\n{candidate}\n"),
        format!("changed\n{candidate}\n{hash}\n{host}\n"),
        format!("{case}\n{candidate}\n{hash}\n{host}\nextra\n"),
        format!("{case}\n{candidate}\n{candidate}\n{host}\n"),
    ] {
        fs::write(t.0.join("origin"), &row)?;
        t.reject(&["bind", &format!("{:x}", Sha256::digest(row.as_bytes()))])?;
        assert!(!t.0.join("freeze").exists() && !t.0.join("first").exists());
    }
    Ok(())
}

#[test]
fn concurrent_registration_has_one_owner() -> io::Result<()> {
    let t = Trial::new()?;
    let mut reference = vec![0; 8 + 40 * 48usize.pow(3)];
    reference[..8].copy_from_slice(b"FSD16R01");
    for name in ["a", "b"] {
        fs::create_dir(t.0.join(name))?;
        fs::write(t.0.join(name).join("reference.bin"), &reference)?;
    }
    let gate = std::sync::Barrier::new(2);
    let register = |name: &str| {
        let digest = name.repeat(64);
        gate.wait();
        Command::new(t.0.join("field-custody.exe"))
            .current_dir(t.0.join(name))
            .args(["freeze", &digest, &digest])
            .output()
    };
    let (a, b) = std::thread::scope(|s| {
        let first = s.spawn(|| register("a"));
        let second = register("b");
        (first.join().unwrap(), second)
    });
    let (a, b) = (a?, b?);
    assert_ne!(a.status.success(), b.status.success());
    let record = fs::read(t.0.join("cal-d16-re100-48/registration"))?;
    for (name, out) in [("a", a), ("b", b)] {
        let file = t.0.join(name).join("freeze");
        if out.status.success() {
            assert_eq!(fs::read(file)?, record);
            assert_eq!(
                out.stdout,
                format!("{:x}\n", Sha256::digest(&record)).as_bytes()
            );
        } else {
            assert!(out.stdout.is_empty() && !file.exists());
        }
    }
    Ok(())
}

#[test]
fn failed_attempt_is_visible_and_spent_across_directories() -> io::Result<()> {
    let t = Trial::new()?;
    let pin = t.freeze()?;
    let other = t.0.join("other");
    fs::create_dir(&other)?;
    let via = |action: &str| {
        Command::new(t.0.join("field-custody.exe"))
            .current_dir(&other)
            .args([action, &pin])
            .output()
    };
    assert!(!via("witness")?.status.success());
    t.reject(&["score", &pin])?;
    let result = via("witness")?;
    let receipt = fs::read(t.0.join("first/receipt"))?;
    assert!(result.status.success());
    assert_eq!(
        result.stdout,
        format!("{:x}\n", Sha256::digest(receipt)).as_bytes()
    );
    fs::copy(t.0.join("freeze"), other.join("freeze"))?;
    fs::copy(t.0.join("reference.bin"), other.join("reference.bin"))?;
    let retry = via("score")?;
    assert!(!retry.status.success() && retry.stdout.is_empty());
    assert!(!other.join("first").exists());
    Ok(())
}
