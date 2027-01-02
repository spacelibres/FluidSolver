//! Custodian-side, one-attempt calibration. The working directory and freeze pins
//! must be controlled independently of any submitter. No candidate code is loaded.
#[cfg(windows)]
#[path = "guarded/windows.rs"]
mod windows;

#[cfg(not(windows))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("requires Windows AppContainer"))
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    custody::dispatch()
}

#[cfg(windows)]
mod custody {
    use super::windows::{Identity, directory, run};
    use sha2::{Digest, Sha256};
    use std::{
        fs::{self, File},
        io::{self, Read, Write},
        os::windows::fs::MetadataExt,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    const SCHEMA: &str = "FluidSolver/CAL-D16-Re100/FSMAC001-48/FSD16R01/first-v1";
    const FIELD: usize = 12 + 32 * 48usize.pow(3);
    const LABEL: usize = 8 + 40 * 48usize.pow(3);
    const JUDGE: &str = "field-judge.exe";
    const RECORDS: [(&str, usize); 6] = [
        ("claim", 256),
        ("field.bin", FIELD + 1),
        ("child", 512),
        ("out.bin", 256),
        ("err.bin", 128),
        ("state", 64),
    ];

    fn check(ok: bool) -> io::Result<()> {
        if ok {
            Ok(())
        } else {
            Err(io::Error::other("custody check failed"))
        }
    }
    fn digest(b: &[u8]) -> String {
        format!("{:x}", Sha256::digest(b))
    }
    fn pin(s: &str) -> io::Result<()> {
        check(
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        )
    }
    fn now() -> io::Result<u128> {
        Ok(SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos())
    }
    fn save(path: impl AsRef<Path>, data: &[u8]) -> io::Result<()> {
        let mut f = File::create_new(path)?;
        f.write_all(data)?;
        f.sync_all()
    }
    // Only plain files, under a trusted working directory. Do not follow reparse points.
    fn read(path: impl AsRef<Path>, limit: usize) -> io::Result<Vec<u8>> {
        let p = path.as_ref();
        let meta = p.symlink_metadata()?;
        check(meta.is_file() && meta.file_attributes() & 0x400 == 0)?;
        let mut v = Vec::new();
        File::open(p)?
            .take((limit + 1) as u64)
            .read_to_end(&mut v)?;
        check(v.len() <= limit)?;
        Ok(v)
    }
    fn judge() -> io::Result<PathBuf> {
        Ok(std::env::current_exe()?.with_file_name(JUDGE))
    }
    fn label() -> io::Result<Vec<u8>> {
        let v = read("reference.bin", LABEL)?;
        check(v.len() == LABEL && v.starts_with(b"FSD16R01"))?;
        Ok(v)
    }
    fn freeze(candidate: &str, field: &str) -> io::Result<()> {
        pin(candidate)?;
        pin(field)?;
        let host = digest(&read(std::env::current_exe()?, 32 << 20)?);
        let scorer = digest(&read(judge()?, 32 << 20)?);
        let reference = digest(&label()?);
        let contract = format!("{SCHEMA}\n{candidate}\n{field}\n{host}\n{scorer}\n{reference}\n");
        save("freeze", contract.as_bytes())?;
        println!("{}", digest(contract.as_bytes()));
        Ok(())
    }
    fn contract(expected: &str) -> io::Result<String> {
        pin(expected)?;
        let data = read("freeze", 512)?;
        check(digest(&data) == expected)?;
        let data = String::from_utf8(data).map_err(io::Error::other)?;
        let lines: Vec<_> = data.split('\n').collect();
        check(lines.len() == 7 && lines[0] == SCHEMA && lines[6].is_empty())?;
        for hash in &lines[1..6] {
            pin(hash)?;
        }
        check(digest(&read(std::env::current_exe()?, 32 << 20)?) == lines[3])?;
        Ok(data)
    }

    fn valid_score(out: &[u8]) -> bool {
        out.len() == 24
            && out.as_chunks::<8>().0.iter().enumerate().all(|(i, b)| {
                let v = f64::from_le_bytes(*b);
                v.is_finite() && (i == 0 || v >= 0.)
            })
    }

    // The independent operator pins the digest of this receipt outside the run root.
    fn receipt(root: &Path, frozen: &str) -> io::Result<String> {
        let mut record = format!("first-v1 {frozen}\n");
        for (file, limit) in RECORDS {
            let path = root.join(file);
            match path.symlink_metadata() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    check(!matches!(file, "claim" | "state"))?;
                    record.push_str(&format!("{file} absent\n"));
                }
                other => {
                    other?;
                    let b = read(path, limit)?;
                    record.push_str(&format!("{file} {} {}\n", b.len(), digest(&b)));
                }
            }
        }
        Ok(record)
    }

    fn evaluate(root: &Path, items: &[&str]) -> io::Result<bool> {
        let field = read("proposal.bin", FIELD + 1)?;
        save(root.join("field.bin"), &field)?;
        check(field.len() == FIELD && digest(&field) == items[2])?;
        let original = label()?;
        let exe = read(judge()?, 32 << 20)?;
        check(digest(&original) == items[5] && digest(&exe) == items[4])?;
        let mut role = Identity::create(&format!(
            "FluidSolver.Custody.{}.{}",
            std::process::id(),
            now()?
        ))?;
        // The role receives read access to this fresh staging directory only.
        let stage = std::env::current_dir()?.join("judge-stage");
        directory(&stage, &[&role], true)?;
        let copy = stage.join(JUDGE);
        let secret = stage.join("reference.bin");
        let judged = (|| -> io::Result<bool> {
            save(&copy, &exe)?;
            save(&secret, &original)?;
            let input = root.join("field.bin");
            check(
                read(&copy, 32 << 20)? == exe
                    && read(&secret, LABEL)? == original
                    && read(&input, FIELD)? == field,
            )?;
            let r = run(&role, &stage, JUDGE, "", File::open(&input)?, 5000)?;
            save(
                root.join("child"),
                format!(
                    "exit={} timeout={} peak={} cpu_100ns={}\n",
                    r.code, r.timed_out, r.peak, r.cpu_100ns
                )
                .as_bytes(),
            )?;
            save(root.join("out.bin"), &r.bytes)?;
            save(root.join("err.bin"), &r.error)?;
            check(
                read(&copy, 32 << 20)? == exe
                    && read(&secret, LABEL)? == original
                    && read(&input, FIELD)? == field,
            )?;
            Ok(!r.timed_out && r.code == 0 && r.error.is_empty() && valid_score(&r.bytes))
        })();
        for file in [&copy, &secret] {
            match fs::remove_file(file) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                result => result?,
            }
        }
        fs::remove_dir(stage)?;
        role.cleanup()?;
        judged
    }

    fn score(frozen: &str) -> io::Result<()> {
        let data = contract(frozen)?;
        let lines: Vec<_> = data.lines().collect();
        let root = std::env::current_dir()?.join("first");
        // Creation is the commit point. Never remove or reuse this directory.
        directory(&root, &[], false)?;
        save(
            root.join("claim"),
            format!("{frozen}\n{}\n", now()?).as_bytes(),
        )?;
        let result = evaluate(&root, &lines);
        let state = match &result {
            Ok(true) => "accepted",
            Ok(false) => "rejected",
            Err(_) => "failed",
        };
        save(root.join("state"), state.as_bytes())?;
        save(root.join("receipt"), receipt(&root, frozen)?.as_bytes())?;
        check(matches!(result, Ok(true)))
    }
    fn verify(frozen: &str, sealed: &str) -> io::Result<()> {
        pin(sealed)?;
        let data = contract(frozen)?;
        let root = Path::new("first");
        let m = root.symlink_metadata()?;
        check(m.is_dir() && m.file_attributes() & 0x400 == 0)?;
        let audit = read(root.join("receipt"), 2048)?;
        check(digest(&audit) == sealed && receipt(root, frozen)?.as_bytes() == audit)?;
        let claim = read(root.join("claim"), 256)?;
        check(claim.starts_with(format!("{frozen}\n").as_bytes()))?;
        match read(root.join("state"), 64)?.as_slice() {
            b"accepted" => {
                let input = read(root.join("field.bin"), FIELD)?;
                check(
                    input.len() == FIELD
                        && Some(digest(&input).as_str()) == data.lines().nth(2)
                        && read(root.join("child"), 512)?.starts_with(b"exit=0 timeout=false ")
                        && read(root.join("err.bin"), 128)?.is_empty()
                        && valid_score(&read(root.join("out.bin"), 24)?),
                )?;
                println!("accepted");
                Ok(())
            }
            b"rejected" | b"failed" => {
                eprintln!("verified unsuccessful attempt");
                check(false)
            }
            _ => check(false),
        }
    }

    pub(super) fn dispatch() -> io::Result<()> {
        let args: Vec<_> = std::env::args().skip(1).collect();
        match args.as_slice() {
            [mode, candidate, field] if mode == "freeze" => freeze(candidate, field),
            [mode, frozen] if mode == "score" => score(frozen),
            [mode, frozen, sealed] if mode == "verify" => verify(frozen, sealed),
            _ => check(false),
        }
    }
}
