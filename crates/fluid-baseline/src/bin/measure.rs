//! Timed process. Only mode, configuration and physical loads enter over stdio.
use fluid_baseline::{BoxGrid, Config, Error, Output, State, read_force};
use std::{
    env,
    hint::black_box,
    io::{self, Read, Write},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const BATCH: usize = 10_000;
fn middle(n: usize) -> usize {
    (n / 2) * (1 + n + n * n)
}
fn checksum(rows: &[State]) -> u64 {
    rows.iter()
        .flatten()
        .fold(0_u64, |x, y| x.rotate_left(9).wrapping_add(y.to_bits()))
}
fn query(out: &Output, n: usize, buf: &mut [State]) -> Result<u64, Error> {
    let count = buf.len();
    for (j, dst) in buf.iter_mut().enumerate() {
        let i = match count {
            1 => middle(n),
            BATCH => (37 * j + 11) % n.pow(3),
            _ => j,
        };
        *dst = out.at(black_box(i))?;
    }
    Ok(black_box(checksum(black_box(buf))))
}
struct Reading {
    kind: &'static str,
    status: &'static str,
    geometry: u128,
    solve: u128,
    query: u128,
    check: u128,
    total: u128,
    calls: u64,
    signature: u64,
    values: Vec<State>,
}

fn hot(out: &Output, n: usize, count: usize) -> Result<Reading, Error> {
    let mut values = vec![[0.; 4]; count];
    let signature = query(out, n, &mut values)?;
    let t = Instant::now();
    let mut calls = 0_u64;
    let duration = loop {
        let reps = if count == 1 { 4096 } else { 1 };
        for _ in 0..reps {
            if query(black_box(out), n, &mut values)? != signature {
                return Err(Error::Drift);
            }
        }
        calls += reps;
        let dt = t.elapsed().as_nanos();
        if dt >= 100_000_000 {
            break dt;
        }
    };
    let start = Instant::now();
    for _ in 0..calls {
        black_box(checksum(black_box(&values)));
    }
    let check = start.elapsed().as_nanos();
    Ok(Reading {
        kind: if count == 1 {
            "ready-one"
        } else {
            "ready-batch"
        },
        status: out.status(),
        geometry: 0,
        solve: 0,
        query: duration,
        check,
        total: duration,
        calls,
        signature,
        values,
    })
}
fn run(stamp: u128) -> Result<(), Error> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [cfg, mode] = args.as_slice() else {
        return Err(Error::Config);
    };
    let prefix = cfg
        .strip_prefix("prefix-")
        .map(|x| x.parse::<usize>().map_err(|_| Error::Config))
        .transpose()?;
    let cfg = if prefix.is_some() {
        if mode != "full" {
            return Err(Error::Config);
        }
        Config::Fixed128
    } else {
        Config::parse(cfg)?
    };
    let pair = matches!(mode.as_str(), "switch" | "resize");
    if !pair && !matches!(mode.as_str(), "one" | "full" | "ready") {
        return Err(Error::Config);
    }
    let read = Instant::now();
    let mut text = String::new();
    io::stdin()
        .take(4_000_001)
        .read_to_string(&mut text)
        .map_err(|_| Error::Io)?;
    if text.len() > 4_000_000 {
        return Err(Error::Shape);
    }
    let receive = read.elapsed().as_nanos();
    let parse = Instant::now();
    let loads = text
        .split('\x1e')
        .map(read_force)
        .collect::<Result<Vec<_>, _>>()?;
    if loads.len() != 1 + usize::from(pair)
        || (pair && (loads[0].0 == loads[1].0) != (mode == "switch"))
    {
        return Err(Error::Shape);
    }
    let parse = parse.elapsed().as_nanos();
    let mut grid = None;
    let mut output = Vec::with_capacity(3);
    let mut overall = 0;
    let start = Instant::now();
    for (i, (n, f)) in loads.iter().enumerate() {
        let n = *n;
        let t = if i == 0 { start } else { Instant::now() };
        if i == 0 || mode == "resize" {
            drop(grid.take());
            grid = Some(BoxGrid::new(n)?);
        }
        let built = Instant::now();
        let active = grid.as_ref().ok_or(Error::Shape)?;
        let out = if let Some(steps) = prefix {
            Output {
                field: active.prefix(f, steps)?,
                windows: vec![],
            }
        } else {
            active.solve(f, cfg)?
        };
        let prepared = Instant::now();
        if mode == "ready" {
            let one = hot(&out, n, 1)?;
            let batch = hot(&out, n, BATCH)?;
            output.push(Reading {
                kind: "prepare",
                status: if prefix.is_some() {
                    "unconverged"
                } else {
                    out.status()
                },
                geometry: (built - t).as_nanos(),
                solve: (prepared - built).as_nanos(),
                query: 0,
                check: 0,
                total: (prepared - t).as_nanos(),
                calls: 1,
                signature: checksum(&out.field),
                values: out.field,
            });
            output.extend([one, batch]);
            break;
        }
        let mut values = vec![[0.; 4]; if mode == "one" { 1 } else { n.pow(3) }];
        let signature = query(&out, n, &mut values)?;
        let done = Instant::now();
        overall = (done - start).as_nanos();
        let kind = match (mode.as_str(), i) {
            ("switch", 0) => "pair-first",
            ("switch", _) => "pair-second",
            ("resize", 0) => "grid-first",
            ("resize", _) => "grid-rebuild",
            ("one", _) => "cold-one",
            _ => "cold-full",
        };
        output.push(Reading {
            kind,
            status: if prefix.is_some() {
                "unconverged"
            } else {
                out.status()
            },
            geometry: (built - t).as_nanos(),
            solve: (prepared - built).as_nanos(),
            query: (done - prepared).as_nanos(),
            check: 0,
            total: (done - t).as_nanos(),
            calls: 1,
            signature,
            values,
        });
    }
    let empty = Instant::now().elapsed().as_nanos();
    if mode != "ready" {
        for r in &mut output {
            let check = Instant::now();
            for _ in 0..64 {
                black_box(checksum(black_box(&r.values)));
            }
            r.check = check.elapsed().as_nanos();
        }
    }
    let pack = Instant::now();
    let mut wire = Vec::new();
    for r in &output {
        writeln!(
            wire,
            "{},{},{},{},{},{},{},{},{},{}",
            r.kind,
            r.status,
            r.geometry,
            r.solve,
            r.query,
            r.check,
            r.total,
            r.calls,
            r.signature,
            r.values.len()
        )
        .unwrap();
        for v in r.values.iter().flatten() {
            wire.extend_from_slice(&v.to_le_bytes());
        }
    }
    let serialize = pack.elapsed().as_nanos();
    let transfer = Instant::now();
    let mut sink = io::stdout().lock();
    sink.write_all(&wire)
        .and_then(|_| sink.flush())
        .map_err(|_| Error::Io)?;
    let send = transfer.elapsed().as_nanos();
    eprintln!("cost,{stamp},{receive},{parse},{empty},{overall},{serialize},{send}");
    Ok(())
}
fn main() -> Result<(), Error> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    run(stamp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_order_and_full_write() {
        for n in [4usize, 8, 16] {
            let field = (0..n * n * n).map(|i| [i as f64, 1., 2., 3.]).collect();
            let out = Output {
                field,
                windows: vec![],
            };
            for count in [1, BATCH, n * n * n] {
                let mut samples = vec![[f64::NAN; 4]; count];
                let sig = query(&out, n, &mut samples).unwrap();
                assert_eq!(sig, checksum(&samples));
                for (i, x) in samples.iter().enumerate() {
                    let pos = if count == 1 {
                        n * n * n / 2 + n * n / 2 + n / 2
                    } else if count == BATCH {
                        (11 + 37 * i) % (n * n * n)
                    } else {
                        i
                    };
                    assert_eq!(*x, out.field[pos]);
                }
            }
        }
    }
}
