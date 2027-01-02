use super::*;

const SLOT: &str = "cal-d16-re100-48";

fn via(site: &Path, work: &Path, args: &[&str]) -> io::Result<Output> {
    Command::new(site.join("field-custody.exe"))
        .current_dir(work)
        .args(args)
        .output()
}
fn inputs(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for f in ["freeze", "origin", "reference.bin", "proposal.bin"] {
        fs::copy(from.join(f), to.join(f))?;
    }
    Ok(())
}

pub(super) fn race(
    root: &Path,
    bin: &Path,
    site: &Path,
    freeze: &str,
    origin: &str,
) -> io::Result<PathBuf> {
    let slot = site.join(SLOT);
    let source = fs::read(site.join("freeze"))?;
    assert_eq!(fs::read(slot.join("registration"))?, source);
    let left = root.join("left");
    let right = root.join("right");
    inputs(site, &left)?;
    inputs(site, &right)?;
    denied(via(site, &left, &["score", FIELD])?);
    denied(via(site, &right, &["witness", freeze])?);
    assert!(!slot.join("attempt").exists());

    // Same frozen inputs at another installation, including a copy of the registration.
    let clone = root.join("copy");
    place(bin, &clone)?;
    fs::create_dir(clone.join(SLOT))?;
    fs::copy(
        slot.join("registration"),
        clone.join(SLOT).join("registration"),
    )?;
    denied(via(&clone, &left, &["score", freeze])?);
    assert!(!clone.join(SLOT).join("attempt").exists());

    let gate = Barrier::new(2);
    let launch = |dir: &Path| {
        gate.wait();
        via(site, dir, &["score", freeze])
    };
    let (a, b) = thread::scope(|s| {
        let first = s.spawn(|| launch(&left));
        let other = launch(&right);
        (first.join().unwrap(), other)
    });
    let (a, b) = (a?, b?);
    assert!(a.stdout.is_empty() && b.stdout.is_empty());
    assert_ne!(
        a.status.success(),
        b.status.success(),
        "{:?} {:?}",
        a.stderr,
        b.stderr
    );
    let (winner, loser) = if a.status.success() {
        (left, right)
    } else {
        (right, left)
    };
    let attempt = slot.join("attempt");
    let record = winner.join("first");
    assert!(record.join("child").is_file() && !loser.join("first").exists());
    for item in ["claim", "receipt"] {
        assert_eq!(fs::read(record.join(item))?, fs::read(attempt.join(item))?);
    }
    for dir in [&loser, &winner, site] {
        denied(via(site, dir, &["score", freeze])?);
    }
    assert!(!loser.join("first").exists() && !site.join("first").exists());
    // The old unbound path and a second bind both have to compete for the same slot.
    let other = root.join("alternative");
    fs::create_dir(&other)?;
    for file in ["proposal.bin", "reference.bin", "origin"] {
        fs::copy(site.join(file), other.join(file))?;
    }
    denied(via(site, &other, &["freeze", FIELD, FIELD])?);
    denied(via(site, &other, &["bind", origin])?);
    assert!(!other.join("freeze").exists() && fs::read(slot.join("registration"))? == source);
    let output = via(site, &other, &["witness", freeze])?;
    let central = hash(&fs::read(attempt.join("receipt"))?);
    assert!(output.status.success() && output.stdout == format!("{central}\n").as_bytes());
    println!("workdirs=2 scored=1 copied_site=denied retry=denied rebind=denied central=matched");
    Ok(winner)
}

// Separate calibration installations, never a recovery procedure.
pub(super) fn faults(root: &Path, bin: &Path, reference: &[u8], proposal: &[u8]) -> io::Result<()> {
    for fault in ["short", "interrupted", "registration"] {
        let site = root.join(fault);
        let frozen = setup(&site, bin, reference, proposal)?;
        let slot = site.join(SLOT);
        let other = site.join("other");
        fs::create_dir(&other)?;
        for file in ["freeze", "reference.bin", "proposal.bin"] {
            fs::copy(site.join(file), other.join(file))?;
        }
        match fault {
            "short" => fs::write(site.join("proposal.bin"), &proposal[..proposal.len() - 1])?,
            "interrupted" => fs::create_dir(slot.join("attempt"))?,
            "registration" => corrupt(slot.join("registration"))?,
            _ => unreachable!(),
        }
        denied(call(&site, &["score", &frozen])?);
        denied(via(&site, &other, &["score", &frozen])?);
        assert!(!other.join("first").exists());
        let witness = via(&site, &other, &["witness", &frozen])?;
        match fault {
            "short" => {
                assert_eq!(fs::read(site.join("first/state"))?, b"failed");
                assert!(!site.join("first/child").exists());
                let receipt = hash(&fs::read(site.join("first/receipt"))?);
                assert!(
                    witness.status.success() && witness.stdout == format!("{receipt}\n").as_bytes()
                );
                denied(call(&site, &["verify", &frozen, &receipt])?);
            }
            "interrupted" => {
                denied(witness);
                assert!(!site.join("first").exists() && slot.join("attempt").is_dir());
            }
            "registration" => {
                denied(witness);
                assert!(!site.join("first").exists() && !slot.join("attempt").exists());
            }
            _ => unreachable!(),
        }
    }
    println!("truncated=spent interrupted=spent registration_mismatch=denied");
    Ok(())
}
