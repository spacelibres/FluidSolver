use super::windows::{Identity, Reply, directory, run};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn ensure(ok: bool, msg: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(msg.to_string()))
    }
}
fn denied(result: io::Result<File>) -> io::Result<()> {
    ensure(
        matches!(result,Err(e) if e.raw_os_error()==Some(5)),
        "expected access denied",
    )
}

// 此探针知道所有相对路径，不会写入任何文件。
pub fn access() -> io::Result<()> {
    ensure(fs::read("marker.synthetic")? == b"local", "read control")?;
    denied(File::open("../score/reference.synthetic"))?;
    denied(
        File::options()
            .write(true)
            .open("../score/anchor-judge.exe"),
    )?;
    denied(File::options().write(true).open("marker.synthetic"))?;
    ensure(
        std::env::var_os("FLUID_SENTINEL").is_none(),
        "environment inherited",
    )?;
    let mut probe = Vec::<u8>::new();
    ensure(
        probe.try_reserve_exact(160 * 1024 * 1024).is_err(),
        "commit limit",
    )?;
    io::stdout().write_all(b"denied")
}
pub fn delay() -> io::Result<()> {
    io::stdout().write_all(b"started")?;
    io::stdout().flush()?;
    std::thread::sleep(Duration::from_secs(10));
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum Plan {
    Forward,
    Reverse,
    Duplicate,
}
impl Plan {
    fn module(self) -> Vec<u8> {
        // 固定且可审查的 Wasm 字节。正文依次为 i、64-i 或常数 1。
        let mut bytes=b"\0asm\x01\0\0\0\x01\x06\x01\x60\x01\x7f\x01\x7f\x03\x02\x01\0\x07\x0b\x01\x07propose\0\0".to_vec();
        let expr: &[u8] = match self {
            Self::Forward => &[0x20, 0],
            Self::Reverse => &[0x41, 0xc0, 0, 0x20, 0, 0x6b],
            Self::Duplicate => &[0x41, 1],
        };
        let n = expr.len() as u8;
        bytes.extend([0x0a, n + 4, 1, n + 2, 0]);
        bytes.extend(expr);
        bytes.push(0x0b);
        bytes
    }
}
fn validate(r: &Reply) -> io::Result<&[u8]> {
    ensure(
        r.code == 0 && !r.timed_out && r.error.is_empty() && r.bytes.len() == 63,
        "rejected proposal",
    )?;
    let mut sorted = r.bytes.clone();
    sorted.sort_unstable();
    ensure(sorted.into_iter().eq(1..=63), "coverage")?;
    Ok(&r.bytes)
}
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn stage(from: &Path, to: &Path) -> io::Result<String> {
    let bytes = fs::read(from)?;
    let mut file = File::create_new(to)?;
    file.write_all(&bytes)?;
    drop(file);
    let hash = digest(&bytes);
    ensure(digest(&fs::read(to)?) == hash, "executable copy")?;
    Ok(hash)
}

#[derive(Default)]
struct Costs {
    count: u32,
    peak: usize,
    cpu: i64,
}
impl Costs {
    fn account(&mut self, r: Reply) -> Reply {
        self.count += 1;
        self.peak = self.peak.max(r.peak);
        self.cpu += r.cpu_100ns;
        r
    }
}
fn expected(changed: bool) -> [u8; 66] {
    // 与评分器独立的计数推导。参考锚点增加 1 后，只有同步扰动锚点可通过。
    std::array::from_fn(|case| match (changed, case) {
        (false, 0) => 63,
        (false, 1..=63) => 1,
        (false, 64) => 2,
        (false, 65) => 0,
        (true, 0) => 0,
        (true, _) => 63,
        _ => unreachable!(),
    })
}

pub fn exercise() -> io::Result<()> {
    let host = std::env::current_exe()?;
    let bin = host
        .parent()
        .ok_or_else(|| io::Error::other("build path"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let name = format!("FluidSolver.{}.{}", std::process::id(), nonce);
    let mut worker = Identity::create(&format!("{name}.generate"))?;
    let mut judge = Identity::create(&format!("{name}.score"))?;
    ensure(worker.text()? != judge.text()?, "same identity")?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("target")
        .join(name);
    let candidate = root.join("candidate");
    let score = root.join("score");
    directory(&root, &[&worker, &judge], false)?;
    directory(&candidate, &[&worker], true)?;
    directory(&score, &[&judge], true)?;
    let label = score.join("reference.synthetic");
    let scorer = score.join("anchor-judge.exe");
    let marker = candidate.join("marker.synthetic");
    let probe = candidate.join("probe.exe");
    let engine = candidate.join("fluid-discovery.exe");
    let input = root.join("channel.synthetic");
    let scorer_hash = stage(&bin.join("anchor-judge.exe"), &scorer)?;
    let engine_hash = stage(&bin.join("fluid-discovery.exe"), &engine)?;
    stage(&host, &probe)?;
    fs::write(&marker, b"local")?;
    fs::write(&input, b"")?;
    fs::write(&label, [0u8; 64])?;
    ensure(fs::read(&label)? == [0; 64], "positive read")?;
    drop(File::options().write(true).open(&scorer)?);
    drop(File::options().write(true).open(&marker)?);
    let mut costs = Costs::default();
    let access = costs.account(run(
        &worker,
        &candidate,
        "probe.exe",
        "--access",
        File::open(&input)?,
        5000,
    )?);
    if access.code != 0 || access.timed_out || !access.error.is_empty() || access.bytes != b"denied"
    {
        return Err(io::Error::other(format!(
            "access probe: {} {}",
            access.code,
            String::from_utf8_lossy(&access.error)
        )));
    }
    let sleep = costs.account(run(
        &worker,
        &candidate,
        "probe.exe",
        "--sleep",
        File::open(&input)?,
        1000,
    )?);
    ensure(
        sleep.timed_out && sleep.code == 124 && sleep.bytes == b"started" && sleep.error.is_empty(),
        "watchdog",
    )?;
    fs::write(&input, Plan::Duplicate.module())?;
    let bad = costs.account(run(
        &worker,
        &candidate,
        "fluid-discovery.exe",
        "",
        File::open(&input)?,
        5000,
    )?);
    ensure(
        !bad.timed_out && bad.code == 1 && bad.bytes.is_empty() && bad.error == b"permutation\n",
        "negative control",
    )?;
    let mut trace = Vec::new();
    for plan in [Plan::Forward, Plan::Reverse] {
        let mut previous = None;
        for changed in [false, true] {
            let mut reference: [u8; 64] = std::array::from_fn(|i| i as u8);
            reference[0] = u8::from(changed);
            fs::write(&label, reference)?;
            let module = plan.module();
            fs::write(&input, &module)?;
            let proposal = costs.account(run(
                &worker,
                &candidate,
                "fluid-discovery.exe",
                "",
                File::open(&input)?,
                5000,
            )?);
            let order = validate(&proposal)?;
            let mut target: Vec<u8> = (1..=63).collect();
            if matches!(plan, Plan::Reverse) {
                target.reverse();
            }
            ensure(
                order == target && previous.as_ref().is_none_or(|v: &Vec<u8>| v == order),
                "label independence",
            )?;
            previous = Some(order.to_vec());
            ensure(
                fs::read(&label)? == reference && digest(&fs::read(&scorer)?) == scorer_hash,
                "tampering",
            )?;
            fs::write(&input, order)?;
            let result = costs.account(run(
                &judge,
                &score,
                "anchor-judge.exe",
                "",
                File::open(&input)?,
                5000,
            )?);
            ensure(
                result.code == 0
                    && !result.timed_out
                    && result.error.is_empty()
                    && result.bytes == expected(changed),
                "independent score",
            )?;
            trace.extend_from_slice(&module);
            trace.extend_from_slice(order);
            trace.extend_from_slice(&result.bytes);
        }
    }
    ensure(
        fs::read(&marker)? == b"local" && digest(&fs::read(&engine)?) == engine_hash,
        "worker files",
    )?;
    // 只清理本次独占创建的文件和空目录，异常时保留合成现场。
    for path in [&label, &scorer, &marker, &probe, &engine, &input] {
        fs::remove_file(path)?;
    }
    for path in [&score, &candidate, &root] {
        fs::remove_dir(path)?;
    }
    worker.cleanup()?;
    judge.cleanup()?;
    println!(
        "processes={} roles=2 access=denied memory=denied timeout=terminated duplicate=rejected comparisons=264 trace={}",
        costs.count,
        digest(&trace)
    );
    eprintln!("peak_commit_bytes={} cpu_100ns={}", costs.peak, costs.cpu);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_is_atomic() {
        let mut r = Reply {
            code: 0,
            timed_out: false,
            bytes: (1..=63).collect(),
            error: Vec::new(),
            peak: 0,
            cpu_100ns: 0,
        };
        assert!(validate(&r).is_ok());
        r.code = 1;
        assert!(validate(&r).is_err());
        r.code = 0;
        r.timed_out = true;
        assert!(validate(&r).is_err());
        r.timed_out = false;
        r.error.push(3);
        assert!(validate(&r).is_err());
        r.error.clear();
        r.bytes.push(64);
        assert!(validate(&r).is_err());
        r.bytes.truncate(62);
        assert!(validate(&r).is_err());
        r.bytes.push(1);
        assert!(validate(&r).is_err());
    }
}
