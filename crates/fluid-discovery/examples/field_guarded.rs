//! 固定的已见方腔校准路径。不能用于外部候选或正式盲测。
#[cfg(windows)]
#[path = "../src/bin/guarded/windows.rs"]
mod windows;

#[cfg(not(windows))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("requires Windows AppContainer"))
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => trial::execute(),
        [arg] if arg == "--probe" => trial::probe(),
        _ => Err(std::io::Error::other("unsupported mode")),
    }
}

#[cfg(windows)]
mod trial {
    use super::windows::{Identity, Reply, directory, run};
    use fluid_data::{D16, SteadyRe, cavity_grid::Grid};
    use sha2::{Digest, Sha256};
    use std::{
        fs::{self, File},
        io::{self, Write},
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    const SOURCE: &str = "datasets/openfoam/23178513/LDC_3D_lid_driven_cavity.h5";
    const EXPECTED: &str = "b36d2415c977b3efcfd5f80a6d2604c0cffa35cfe893941cc21b26c83cf9bc50";
    const SIZE: usize = 12 + 48 * 48 * 48 * 32;

    fn require(ok: bool, msg: &str) -> io::Result<()> {
        if ok {
            Ok(())
        } else {
            Err(io::Error::other(msg.to_owned()))
        }
    }
    fn digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }
    fn stage(from: &Path, to: &Path) -> io::Result<String> {
        let data = fs::read(from)?;
        File::create_new(to)?.write_all(&data)?;
        require(fs::read(to)? == data, "copy mismatch")?;
        Ok(digest(&data))
    }
    fn denied(file: io::Result<File>, item: &str) -> io::Result<()> {
        require(matches!(file,Err(e) if e.raw_os_error()==Some(5)), item)
    }

    pub fn probe() -> io::Result<()> {
        require(fs::read("marker")? == b"known", "read control")?;
        denied(File::open("../score/reference.bin"), "staged label")?;
        denied(
            File::open(Path::new("../../..").join(SOURCE)),
            "source label",
        )?;
        denied(
            File::options().write(true).open("../score/field-judge.exe"),
            "scorer write",
        )?;
        denied(File::options().write(true).open("marker"), "worker write")?;
        io::stdout().write_all(b"denied")
    }

    fn label(changed: bool) -> io::Result<Vec<u8>> {
        let case = D16::open()?.read_case(SteadyRe::new(100).unwrap())?;
        let grid = Grid::new(&case)?;
        let mut bytes = b"FSD16R01".to_vec();
        for z in 0..48 {
            for y in 0..48 {
                for x in 0..48 {
                    let i = grid.row(x, y, z);
                    let [u, v, w] = if changed { [0.; 3] } else { case.velocity[i] };
                    let p = case.pressure[i] + if changed { 1. } else { 0. };
                    for a in [case.cell_volumes[i], p, u, v, w] {
                        bytes.extend(a.to_le_bytes());
                    }
                }
            }
        }
        Ok(bytes)
    }

    #[derive(Default)]
    struct Usage {
        cpu: i64,
        peak: usize,
        count: usize,
    }
    impl Usage {
        fn accept(&mut self, r: Reply, negative: bool) -> io::Result<Vec<u8>> {
            self.cpu += r.cpu_100ns;
            self.peak = self.peak.max(r.peak);
            self.count += 1;
            require(!r.timed_out, "child timeout")?;
            if negative {
                require(
                    r.bytes.is_empty() && r.code == 1 && !r.error.is_empty(),
                    "missing rejection",
                )?;
            } else {
                require(
                    r.code == 0 && r.error.is_empty(),
                    &format!(
                        "child {}: {}",
                        self.count,
                        String::from_utf8_lossy(&r.error)
                    ),
                )?;
            }
            Ok(r.bytes)
        }
    }

    // 独立对照。不读评分标签。按 D16 已核验的顶点生成规则构造盒体，
    // 另算等体积口径，与历史能量交叉核对。
    fn control(field: &[u8]) -> io::Result<[f64; 2]> {
        require(field.len() == SIZE, "control field length")?;
        let rows: Vec<[f64; 3]> = field[12..]
            .as_chunks::<32>()
            .0
            .iter()
            .map(|row| {
                std::array::from_fn(|j| {
                    f64::from_le_bytes(row[8 + 8 * j..16 + 8 * j].try_into().unwrap())
                })
            })
            .collect();
        let edge = |i: usize| f64::from(i as f32 / 48.);
        let width = |i: usize| edge(i + 1) - edge(i);
        let mut uniform = 0.;
        let mut weighted = 0.;
        let mut vol = 0.;
        for x in 0..48 {
            for y in 0..48 {
                for z in 0..48 {
                    let at = |a, b, c| rows[a + 48 * (b + 48 * c)];
                    let [u, v, w] = at(x, y, z);
                    let u = u + if x == 0 { 0. } else { at(x - 1, y, z)[0] };
                    let v = v + if y == 0 { 0. } else { at(x, y - 1, z)[1] };
                    let w = w + if z == 0 { 0. } else { at(x, y, z - 1)[2] };
                    let square = (u * u + v * v + w * w) * 0.25;
                    let weight = width(x) * width(y) * width(z);
                    uniform += square;
                    weighted += weight * square;
                    vol += weight;
                }
            }
        }
        let equal = (uniform / 48f64.powi(3)).sqrt();
        require(
            (equal - (2. * 0.02600808628997393f64).sqrt()).abs() <= 1e-12,
            "uniform energy",
        )?;
        Ok([equal, (weighted / vol).sqrt()])
    }

    fn evaluate(bytes: &[u8], changed: bool, weighted: f64) -> io::Result<[f64; 3]> {
        require(bytes.len() == 24, "score length")?;
        let actual = std::array::from_fn(|i| {
            f64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap())
        });
        let expected = [
            0.01660783679351339 - if changed { 1. } else { 0. },
            if changed {
                weighted
            } else {
                0.008163571299014283
            },
            0.005957890561113077,
        ];
        for (a, e) in actual.into_iter().zip(expected) {
            require(
                (a - e).abs() <= 1e-12,
                &format!("score mismatch got={a} expected={e}"),
            )?;
        }
        Ok(actual)
    }

    pub fn execute() -> io::Result<()> {
        let host = std::env::current_exe()?;
        let bin = host
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| io::Error::other("build path"))?;
        let project = std::env::current_dir()?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let name = format!("FluidSolver.Field.{}.{}", std::process::id(), nonce);
        let mut worker = Identity::create(&format!("{name}.work"))?;
        let mut judge = Identity::create(&format!("{name}.score"))?;
        require(worker.text()? != judge.text()?, "identity")?;
        let root = project.join("target").join(name);
        let generate = root.join("generate");
        let score = root.join("score");
        directory(&root, &[&worker, &judge], false)?;
        directory(&generate, &[&worker], true)?;
        directory(&score, &[&judge], true)?;
        let mac = generate.join("mac.exe");
        let probe = generate.join("probe.exe");
        let scorer = score.join("field-judge.exe");
        let marker = generate.join("marker");
        let secret = score.join("reference.bin");
        let empty = root.join("empty");
        let channel = root.join("field.bin");
        let mac_hash = stage(&bin.join("fluid-reference.exe"), &mac)?;
        let score_hash = stage(&bin.join("field-judge.exe"), &scorer)?;
        stage(&host, &probe)?;
        fs::write(&marker, b"known")?;
        fs::write(&empty, [])?;
        drop(File::options().write(true).open(&marker)?);
        drop(File::options().write(true).open(&scorer)?);
        let mut usage = Usage::default();
        let mut previous = None;
        let mut report = String::new();
        for changed in [false, true] {
            let data = label(changed)?;
            fs::write(&secret, &data)?;
            require(fs::read(&secret)? == data, "staged data")?;
            drop(File::open(generate.join("../../..").join(SOURCE))?);
            let result = usage.accept(
                run(
                    &worker,
                    &generate,
                    "probe.exe",
                    "--probe",
                    File::open(&empty)?,
                    5000,
                )?,
                false,
            )?;
            require(result == b"denied", "probe output")?;
            let field = usage.accept(
                run(
                    &worker,
                    &generate,
                    "mac.exe",
                    "--stream-48",
                    File::open(&empty)?,
                    90000,
                )?,
                false,
            )?;
            require(
                field.len() == SIZE
                    && digest(&field) == EXPECTED
                    && previous.as_ref().is_none_or(|v: &Vec<u8>| v == &field),
                "field integrity",
            )?;
            require(
                fs::read(&secret)? == data
                    && digest(&fs::read(&scorer)?) == score_hash
                    && digest(&fs::read(&mac)?) == mac_hash,
                "changed input",
            )?;
            if !changed {
                fs::write(&channel, &field[..SIZE - 1])?;
                usage.accept(
                    run(
                        &judge,
                        &score,
                        "field-judge.exe",
                        "",
                        File::open(&channel)?,
                        5000,
                    )?,
                    true,
                )?;
            }
            fs::write(&channel, &field)?;
            require(fs::read(&channel)? == field, "handoff")?;
            let result = usage.accept(
                run(
                    &judge,
                    &score,
                    "field-judge.exe",
                    "",
                    File::open(&channel)?,
                    5000,
                )?,
                false,
            )?;
            let [uniform, weighted] = control(&field)?;
            let values = evaluate(&result, changed, weighted)?;
            if changed {
                report.push_str(&format!(
                    "uniform={uniform} reconstructed_weights={weighted}\n"
                ));
            }
            require(
                fs::read(&secret)? == data && fs::read(&channel)? == field,
                "judge modified data",
            )?;
            report.push_str(&format!(
                "control={changed} label={} score={} values={values:?}\n",
                digest(&data),
                digest(&result)
            ));
            previous = Some(field);
        }
        for path in [&mac, &probe, &marker, &scorer, &secret, &channel, &empty] {
            fs::remove_file(path)?;
        }
        for path in [&generate, &score, &root] {
            fs::remove_dir(path)?;
        }
        worker.cleanup()?;
        judge.cleanup()?;
        println!(
            "processes={} access=denied truncated=rejected mac={mac_hash} judge={score_hash} field={EXPECTED}\n{report}",
            usage.count
        );
        eprintln!("peak_commit_bytes={} cpu_100ns={}", usage.peak, usage.cpu);
        Ok(())
    }
}
