//! D16 calibration only. Run from workspace root in a new P2-ISO experiment.
#[cfg(not(windows))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("Windows required"))
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    experiment::trial()
}

#[cfg(windows)]
mod experiment {
    use fluid_data::{D16, SteadyRe, cavity_grid::Grid};
    use sha2::{Digest, Sha256};
    use std::{
        fs, io,
        path::{Path, PathBuf},
        process::{Command, Output},
        sync::Barrier,
        thread,
    };

    const GENERATOR: &str = "6fbb78561675c6a1722087fe737dad9ce829862e9ac4d2f23b9e6b989d5b7835";
    const FIELD: &str = "b36d2415c977b3efcfd5f80a6d2604c0cffa35cfe893941cc21b26c83cf9bc50";
    const LABEL: &str = "6ac736fedc0468b9f3fba59eba5596718e7a725f382b63da0e4d26a6f6377f62";
    const SCORE: &str = "d2c6ffd97546f402822839b4b5cffa5fa0f812e8565ce18d74ba57ce087ae90a";
    fn hash(data: &[u8]) -> String {
        format!("{:x}", Sha256::digest(data))
    }
    fn label() -> io::Result<Vec<u8>> {
        let case = D16::open()?.read_case(SteadyRe::new(100).unwrap())?;
        let grid = Grid::new(&case)?;
        let mut data = b"FSD16R01".to_vec();
        for z in 0..48 {
            for y in 0..48 {
                for x in 0..48 {
                    let k = grid.row(x, y, z);
                    let [u, v, w] = case.velocity[k];
                    for f in [case.cell_volumes[k], case.pressure[k], u, v, w] {
                        data.extend(f.to_le_bytes());
                    }
                }
            }
        }
        assert_eq!(hash(&data), LABEL);
        Ok(data)
    }
    fn call(dir: &Path, args: &[&str]) -> io::Result<Output> {
        Command::new(dir.join("field-custody.exe"))
            .current_dir(dir)
            .args(args)
            .output()
    }
    fn denied(out: Output) {
        assert!(!out.status.success() && out.stdout.is_empty());
    }
    fn place(bin: &Path, dir: &Path) -> io::Result<()> {
        fs::create_dir(dir)?;
        for exe in ["field-custody.exe", "field-judge.exe"] {
            fs::copy(bin.join(exe), dir.join(exe))?;
        }
        Ok(())
    }
    fn setup(dir: &Path, bin: &Path, reference: &[u8], data: &[u8]) -> io::Result<String> {
        place(bin, dir)?;
        fs::write(dir.join("reference.bin"), reference)?;
        fs::write(dir.join("proposal.bin"), data)?;
        let field = hash(data);
        let out = call(dir, &["freeze", GENERATOR, &field])?;
        assert!(out.status.success() && out.stderr.is_empty());
        let pin = hash(&fs::read(dir.join("freeze"))?);
        assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), pin);
        denied(call(dir, &["freeze", GENERATOR, &field])?);
        assert_eq!(hash(&fs::read(dir.join("freeze"))?), pin);
        Ok(pin)
    }
    fn corrupt(path: PathBuf) -> io::Result<()> {
        let mut data = fs::read(&path)?;
        data[0] ^= 1;
        fs::write(path, data)
    }

    mod site {
        include!("custody_trial/site.rs");
    }

    fn origin_trial(root: &Path, bin: &Path, solver: &str) -> io::Result<()> {
        let prepare = root.join("regenerate");
        fs::create_dir(&prepare)?;
        for file in ["field-custody.exe", "fluid-reference.exe"] {
            fs::copy(bin.join(file), prepare.join(file))?;
        }
        denied(call(&prepare, &["reproduce", FIELD])?);
        let archive = prepare.join("reproduction");
        assert!(!archive.exists());
        let regenerated = call(&prepare, &["reproduce", solver])?;
        assert!(
            regenerated.status.success(),
            "reproduce failed {:?}",
            regenerated.stderr
        );
        let record = fs::read(archive.join("origin"))?;
        let pin = hash(&record);
        assert_eq!(regenerated.stdout, format!("{pin}\n").as_bytes());
        assert!(!prepare.join("solve-stage").exists());
        denied(call(&prepare, &["reproduce", solver])?);

        // The submitted artifact predates the independent recomputation.
        let proposal = fs::read("results/P2-MAC-011/tight.bin")?;
        assert_eq!(hash(&proposal), FIELD);
        assert_eq!(fs::read(archive.join("field.bin"))?, proposal);
        let reference = label()?;
        let d = root.join("custodian");
        place(bin, &d)?;
        fs::write(d.join("proposal.bin"), &proposal)?;
        fs::write(d.join("reference.bin"), &reference)?;
        fs::write(d.join("origin"), &record)?;
        denied(call(&d, &["bind", FIELD])?);
        corrupt(d.join("origin"))?;
        denied(call(&d, &["bind", &pin])?);
        fs::write(d.join("origin"), &record)?;
        corrupt(d.join("proposal.bin"))?;
        denied(call(&d, &["bind", &pin])?);
        assert!(!d.join("freeze").exists() && !d.join("first").exists());
        fs::write(d.join("proposal.bin"), &proposal)?;
        let bound = call(&d, &["bind", &pin])?;
        let freeze = hash(&fs::read(d.join("freeze"))?);
        assert!(bound.status.success() && bound.stdout == format!("{freeze}\n").as_bytes());
        let winner = site::race(root, bin, &d, &freeze, &pin)?;
        site::faults(root, bin, &reference, &proposal)?;
        let evidence = winner.join("first");
        let receipt = hash(&fs::read(d.join("cal-d16-re100-48/attempt/receipt"))?);
        assert_eq!(hash(&fs::read(evidence.join("out.bin"))?), SCORE);
        let reviewer = root.join("review");
        fs::create_dir(&reviewer)?;
        for file in ["field-custody.exe", "freeze", "origin"] {
            fs::copy(d.join(file), reviewer.join(file))?;
        }
        let audit = reviewer.join("first");
        fs::create_dir(&audit)?;
        for item in fs::read_dir(&evidence)? {
            let item = item?;
            fs::copy(item.path(), audit.join(item.file_name()))?;
        }
        let verify = || call(&reviewer, &["verify-bound", &freeze, &receipt, &pin]);
        assert!(verify()?.status.success());
        corrupt(audit.join("receipt"))?;
        denied(verify()?);
        fs::copy(evidence.join("receipt"), audit.join("receipt"))?;
        denied(call(&reviewer, &["verify", &freeze, &receipt])?);
        denied(call(
            &reviewer,
            &["verify-bound", &freeze, &receipt, FIELD],
        )?);
        corrupt(reviewer.join("origin"))?;
        denied(verify()?);
        fs::write(reviewer.join("origin"), &record)?;
        assert!(verify()?.status.success());

        // Bare assertions of the same candidate and field must not pass the bound path.
        let bare = root.join("legacy");
        place(bin, &bare)?;
        fs::write(bare.join("reference.bin"), &reference)?;
        fs::write(bare.join("proposal.bin"), &proposal)?;
        fs::write(bare.join("origin"), &record)?;
        assert!(call(&bare, &["freeze", solver, FIELD])?.status.success());
        let old = hash(&fs::read(bare.join("freeze"))?);
        assert_ne!(old, freeze);
        assert!(call(&bare, &["score", &old])?.status.success());
        let seal = hash(&fs::read(bare.join("first/receipt"))?);
        assert!(call(&bare, &["verify", &old, &seal])?.status.success());
        denied(call(&bare, &["verify-bound", &old, &seal, &pin])?);
        println!("Re=100 n=48 origin={pin} solver={solver} field={FIELD} score={SCORE}");
        println!(
            "match=exact wrong_solver=denied substitution=denied repeat=denied offline=verified unbound=denied"
        );
        Ok(())
    }

    pub fn trial() -> io::Result<()> {
        let id = std::env::args()
            .nth(1)
            .ok_or_else(|| io::Error::other("P2-ISO-NNN"))?;
        assert!(
            id.strip_prefix("P2-ISO-")
                .is_some_and(|s| s.len() == 3 && s.bytes().all(|x| x.is_ascii_digit()))
        );
        let bin = std::env::current_exe()?
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let root = std::env::current_dir()?
            .join("results")
            .join(id)
            .join("custody");
        fs::create_dir(&root)?;
        if let Some(solver) = std::env::args().nth(2) {
            return origin_trial(&root, &bin, &solver);
        }
        let reference = label()?;
        let data = fs::read("results/P2-MAC-011/tight.bin")?;
        assert_eq!(hash(&data), FIELD);
        let dir = root.join("race");
        let pin = setup(&dir, &bin, &reference, &data)?;
        denied(call(&dir, &["score", FIELD])?);
        assert!(!dir.join("first").exists());
        let gate = Barrier::new(2);
        let launch = || {
            gate.wait();
            call(&dir, &["score", &pin])
        };
        let (a, b) = thread::scope(|s| {
            let first = s.spawn(launch);
            let second = launch();
            (first.join().unwrap(), second)
        });
        let (a, b) = (a?, b?);
        assert!(a.stdout.is_empty() && b.stdout.is_empty());
        assert_ne!(
            a.status.success(),
            b.status.success(),
            "concurrent submissions: {:?} {:?}",
            a.stderr,
            b.stderr
        );
        let first = dir.join("first");
        let receipt = hash(&fs::read(first.join("receipt"))?);
        let raw = fs::read(first.join("out.bin"))?;
        assert_eq!(hash(&raw), SCORE);
        for (i, want) in [
            0.01660783679351339,
            0.008163571299014283,
            0.005957890561113077,
        ]
        .into_iter()
        .enumerate()
        {
            let got = f64::from_le_bytes(raw[8 * i..8 * i + 8].try_into().unwrap());
            assert!((got - want).abs() <= 1e-12);
        }
        assert!(!dir.join("judge-stage").exists());
        denied(call(&dir, &["score", &pin])?);
        // Verify using a separate copy with no reference, source input or judge.
        let copy = root.join("offline");
        fs::create_dir(&copy)?;
        for file in ["field-custody.exe", "freeze"] {
            fs::copy(dir.join(file), copy.join(file))?;
        }
        let evidence = copy.join("first");
        fs::create_dir(&evidence)?;
        for item in fs::read_dir(&first)? {
            let item = item?;
            fs::copy(item.path(), evidence.join(item.file_name()))?;
        }
        let verify = || call(&copy, &["verify", &pin, &receipt]);
        let checked = verify()?;
        assert!(checked.status.success() && checked.stdout == b"accepted\n");
        denied(call(&copy, &["verify", &pin, FIELD])?);
        for name in ["claim", "field.bin", "child", "out.bin", "state", "receipt"] {
            corrupt(evidence.join(name))?;
            denied(verify()?);
            fs::copy(first.join(name), evidence.join(name))?;
        }
        assert!(verify()?.status.success());
        println!("concurrent=1/2 repeated=denied offline=verified tamper=6/6 score={SCORE}");

        for kind in [
            "short",
            "replace",
            "reference",
            "judge",
            "invalid",
            "interrupted",
        ] {
            let d = root.join(kind);
            let mut bytes = data.clone();
            if kind == "invalid" {
                bytes[12..20].copy_from_slice(&f64::NAN.to_le_bytes());
            }
            let pin = setup(&d, &bin, &reference, &bytes)?;
            let first = d.join("first");
            match kind {
                "short" => fs::write(d.join("proposal.bin"), &data[..data.len() - 1])?,
                "replace" => corrupt(d.join("proposal.bin"))?,
                "reference" => corrupt(d.join("reference.bin"))?,
                "judge" => fs::write(d.join("field-judge.exe"), b"not an executable")?,
                "interrupted" => fs::create_dir(&first)?,
                _ => (),
            }
            denied(call(&d, &["score", &pin])?);
            denied(call(&d, &["score", &pin])?);
            assert!(!d.join("judge-stage").exists());
            if kind == "interrupted" {
                assert_eq!(fs::read_dir(&first)?.count(), 0);
                denied(call(&d, &["verify", &pin, FIELD])?);
            } else {
                let state = fs::read_to_string(first.join("state"))?;
                if kind == "invalid" {
                    assert_eq!(state, "rejected");
                    assert!(fs::read(first.join("out.bin"))?.is_empty());
                    assert!(!fs::read(first.join("err.bin"))?.is_empty());
                } else {
                    assert_eq!(state, "failed");
                    assert!(!first.join("child").exists());
                }
                let seal = hash(&fs::read(first.join("receipt"))?);
                let audit = call(&d, &["verify", &pin, &seal])?;
                assert!(
                    String::from_utf8_lossy(&audit.stderr)
                        .contains("verified unsuccessful attempt")
                );
                denied(audit);
            }
            println!("{kind}=denied repeated=denied");
        }
        Ok(())
    }
}
