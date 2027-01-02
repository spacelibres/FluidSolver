//! Audit paired single-input direction choices and paired field accuracy.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::TAU, fs};
type Record<'a> = Vec<&'a str>;

fn artifact(row: &Record<'_>, index: usize, ext: &str) -> String {
    let path = format!("results/{}/{}/{}.{}", row[0], row[2], row[3], ext);
    let data = fs::read_to_string(path).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), row[index]);
    data
}

fn centered(mut v: Vec<f64>) -> Vec<f64> {
    let avg = v.iter().sum::<f64>() / v.len() as f64;
    v.iter_mut().for_each(|x| *x -= avg);
    v
}

type Direction = [i32; 3];
fn num(x: &str) -> f64 {
    let y = x.parse::<f64>().unwrap();
    assert!(y.is_finite());
    y
}

fn force(r: &Record<'_>, n: usize) -> Vec<[f64; 3]> {
    let data = fs::read_to_string(format!("results/{}/{n}/force.csv", r[0])).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), r[4]);
    let mut v = vec![];
    for (i, l) in data.lines().skip(1).enumerate() {
        let f = l.split(',').collect::<Vec<_>>();
        assert_eq!(f.len(), 7);
        assert_eq!(
            [0, 1, 2, 3].map(|a| f[a].parse::<usize>().unwrap()),
            [n, i % n, i / n % n, i / n / n]
        );
        v.push([4, 5, 6].map(|j| num(f[j])));
    }
    assert_eq!(v.len(), n.pow(3));
    v
}

#[derive(Default)]
struct Choice {
    proposed: usize,
    accepted: usize,
    hit: bool,
    strongest: f64,
    next: f64,
}
fn inspect(r: &Record<'_>, n: usize, d: Direction, z: usize) -> Choice {
    if r[3] == "project" {
        return Choice::default();
    }
    let s = artifact(r, 6, "log");
    let meta: Vec<_> = s.lines().filter(|l| l.starts_with("identify,")).collect();
    assert_eq!(meta.len(), 1);
    let meta: Vec<_> = meta[0].split(',').collect();
    assert_eq!(meta.len(), 7);
    assert_eq!(meta[1].parse::<usize>().unwrap(), z);
    let scale = force(r, n)
        .into_iter()
        .flatten()
        .map(f64::abs)
        .fold(0., f64::max);
    let unit = scale * f64::EPSILON;
    assert_eq!(num(meta[6]), unit);
    let step = num(meta[2]);
    if r[3] == "unsteady" {
        assert_eq!(step, 0.);
    } else {
        assert!(step >= 512. * unit && step <= 1024. * unit);
    }
    let mut modes = vec![];
    let mut found = false;
    let mut taken = 0;
    for l in s.lines().filter(|l| l.starts_with("candidate,")) {
        let f: Vec<_> = l.split(',').collect();
        assert_eq!(f.len(), 7);
        let key = [1, 2, 3].map(|j| f[j].parse::<i32>().unwrap());
        assert_eq!(key[z], 0);
        assert!(key > key.map(|v| -v));
        assert!((0..3).any(|i| i != z && key[i] % 2 == 0));
        assert!(key.iter().all(|v| v.unsigned_abs() < (n / 2) as u32));
        let peak = num(f[4]).hypot(num(f[5]));
        assert!(peak > 2. * unit);
        if let Some(last) = modes.last() {
            assert!(last >= &peak);
        }
        if f[6].parse::<bool>().unwrap() {
            assert_eq!(taken, modes.len());
            taken += 1;
            found |= key == d || key == d.map(|x| -x);
        }
        modes.push(peak);
    }
    let expected = match r[3] {
        "no-side" => 0,
        "crowd" => modes.len(),
        _ => usize::from(!modes.is_empty() && (modes.len() == 1 || modes[1] <= 0.35 * modes[0])),
    };
    assert_eq!(taken, expected);
    assert_eq!(meta[4].parse::<usize>().unwrap(), modes.len());
    assert_eq!(meta[5].parse::<usize>().unwrap(), taken);
    let repair: Vec<_> = s.lines().filter(|l| l.starts_with("repair,")).collect();
    assert_eq!(repair.len(), 1);
    assert_eq!(
        repair[0]
            .split(',')
            .nth(2)
            .unwrap()
            .parse::<usize>()
            .unwrap(),
        4 + 2 * taken
    );
    Choice {
        proposed: modes.len(),
        accepted: taken,
        hit: found,
        strongest: modes.first().copied().unwrap_or(0.) / unit,
        next: modes.get(1).copied().unwrap_or(0.) / unit,
    }
}

struct Signal {
    d: Direction,
    phase: f64,
    height: f64,
    z: usize,
    pressure: bool,
    side: bool,
}
impl Signal {
    fn from_row(row: &[&str]) -> Self {
        let map = match row[2] {
            "xyz" => [0, 1, 2],
            "yzx" => [1, 2, 0],
            "zxy" => [2, 0, 1],
            _ => panic!("axes"),
        };
        let data: Vec<_> = row[9].split(':').collect();
        let mut d = [0; 3];
        assert_eq!(data[1], "1");
        for (j, s) in data[0].split('/').enumerate() {
            d[map[j]] = s.parse::<i32>().unwrap();
        }
        assert_eq!(d[map[2]], 0);
        Self {
            d,
            z: map[2],
            phase: num(data[3]),
            height: num(data[2]),
            pressure: row[1] != "cell-side",
            side: row[1] != "cell-check",
        }
    }
    fn targets(&self, n: usize) -> (Vec<[f64; 4]>, f64) {
        let k = self.d.map(|v| TAU * f64::from(v));
        let amplitude = self.height / (0.05 * k.iter().map(|v| v * v).sum::<f64>().sqrt());
        let field = (0..n.pow(3))
            .map(|i| {
                let x = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
                let sine = (self.phase + (0..3).map(|j| k[j] * x[j]).sum::<f64>()).sin();
                let mut v = [0.; 4];
                if self.pressure {
                    v[3] = self.height * sine;
                }
                if self.side {
                    v[self.z] = amplitude * sine;
                }
                v
            })
            .collect();
        (field, amplitude.abs())
    }
}

fn main() {
    let csv = fs::read_to_string("research/manifests/IDENTIFICATION.csv").unwrap();
    let mut rows = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 3360);
    println!(
        "base,case,n,method,pressure,side,eligible,proposed_base,accepted_base,proposed,accepted,hit,top_units,next_units,p_err,u_err,pass_base,pass_1,joint,wall_s,round_u"
    );
    let mut count = 0;
    for (file, prefix, width) in [("LONGITUDINAL", "Q", 7), ("IDENTIFICATION", "R", 8)] {
        let spec = fs::read_to_string(format!("research/manifests/{file}_DESIGN.csv")).unwrap();
        let cases: Vec<_> = spec
            .lines()
            .skip(1)
            .map(|l| l.split(',').collect::<Vec<_>>())
            .collect();
        assert_eq!(cases.len(), 2 * width);
        for (index, r) in cases.iter().enumerate() {
            let id = r[0];
            assert_eq!(id, format!("{prefix}{index}"));
            if index % width == 0 {
                continue;
            }
            let parent = &cases[index - index % width];
            assert_eq!(parent[2..9], r[2..9]);
            assert_eq!(Signal::from_row(parent).height, 0.);
            let base = parent[0];
            let s = Signal::from_row(r);
            let eligible = (0..3).any(|j| j != s.z && s.d[j] % 2 == 0);
            for size in ["8", "16"] {
                let n = size.parse::<usize>().unwrap();
                let grid = Grid::new(n).unwrap();
                let (truth, u_scale) = s.targets(n);
                let ref_field = |name| {
                    let run = rows[&(name, size, "project")][0];
                    read_field(
                        &grid,
                        &fs::read_to_string(format!("results/{run}/{n}/reference.csv")).unwrap(),
                    )
                    .unwrap()
                };
                let background = ref_field(base);
                let fa = force(&rows[&(base, size, "project")], n);
                let fb = force(&rows[&(id, size, "project")], n);
                let k = s.d.map(|x| TAU * f64::from(x));
                let length = k.iter().map(|x| x * x).sum::<f64>().sqrt();
                for (i, ((a, b), goal)) in
                    background.iter().zip(ref_field(id)).zip(&truth).enumerate()
                {
                    // Recover the two single-period horizontal components at the third face.
                    let coord = [i % n, i / n % n, i / n / n];
                    let phase = s.phase
                        + (0..3)
                            .map(|j| k[j] * (coord[j] as f64 + 0.5) / n as f64)
                            .sum::<f64>();
                    let adv = (0..3)
                        .filter(|j| *j != s.z)
                        .map(|j| {
                            let stride = [1, n, n * n][j];
                            let back = if coord[j] == 0 {
                                i + (n - 1) * stride
                            } else {
                                i - stride
                            };
                            k[j] * (a[j] + background[back][j])
                                / (2. * (TAU / (2. * n as f64)).cos())
                        })
                        .sum::<f64>();
                    for j in 0..3 {
                        let mut df = if s.pressure {
                            s.height * k[j] * (phase + k[j] / (2. * n as f64)).cos()
                        } else {
                            0.
                        };
                        if s.side && j == s.z {
                            df += s.height
                                * (length * phase.sin() + adv * phase.cos() / (0.05 * length));
                        }
                        let err = (fb[i][j] - fa[i][j] - df).abs();
                        assert!(
                            err <= 2. * f64::EPSILON * fa[i][j].abs()
                                + 1e-13 * s.height.abs() * length
                        );
                    }
                    for j in 0..4 {
                        if goal[j] == 0. {
                            assert_eq!(a[j], b[j]);
                        }
                        let err = (b[j] - a[j] - goal[j]).abs();
                        assert!(
                            err <= 2. * f64::EPSILON * a[j].abs()
                                + 1e-13 * u_scale.max(s.height.abs())
                        );
                    }
                }
                for method in [
                    "project", "isolate", "unsteady", "no-mean", "crowd", "no-side",
                ] {
                    let a = &rows[&(base, size, method)];
                    let b = &rows[&(id, size, method)];
                    let left = inspect(a, n, s.d, s.z);
                    let right = inspect(b, n, s.d, s.z);
                    let field = |q: &Record<'_>| read_field(&grid, &artifact(q, 5, "csv")).unwrap();
                    let (x, y) = (field(a), field(b));
                    let mut p = vec![];
                    let mut u = 0.;
                    let mut ideal = 0.;
                    for ((v, w), target) in x.iter().zip(y).zip(&truth) {
                        p.push(w[3] - v[3] - target[3]);
                        for j in 0..3 {
                            u += (w[j] - v[j] - target[j]).powi(2);
                            ideal += ((v[j] + target[j]) - v[j] - target[j]).powi(2);
                        }
                    }
                    let relative =
                        |loss: f64, scale: f64| (loss * 2. / n.pow(3) as f64).sqrt() / scale;
                    let p_err = relative(centered(p).iter().map(|v| v * v).sum(), s.height.abs());
                    let u_err = relative(u, u_scale);
                    assert!(p_err.is_finite() && u_err.is_finite());
                    let joint = p_err < 0.01 && u_err < 0.01 && a[33] == "true" && b[33] == "true";
                    println!(
                        "{base},{id},{size},{method},{},{},{eligible},{},{},{},{},{},{:e},{:e},{p_err:e},{u_err:e},{},{},{joint},{},{:e}",
                        s.pressure,
                        s.side,
                        left.proposed,
                        left.accepted,
                        right.proposed,
                        right.accepted,
                        right.hit,
                        right.strongest,
                        right.next,
                        a[33],
                        b[33],
                        b[7],
                        relative(ideal, u_scale)
                    );
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 312);
}
#[test]
fn swapped_directions_apply_to_the_correct_component() {
    let r: Vec<_> = "test,cell-side,zxy,0,0,0,0,0,1,1/-2/0:1:1:0,8"
        .split(',')
        .collect();
    let signal = Signal::from_row(&r);
    assert_eq!(signal.d, [-2, 0, 1]);
    assert_eq!(signal.z, 1);
    let (field, scale) = signal.targets(8);
    assert!(field.iter().all(|p| p[0] == 0. && p[2] == 0. && p[3] == 0.));
    let rms = (field.iter().map(|p| p[1] * p[1]).sum::<f64>() / 256.).sqrt();
    assert!((rms - scale).abs() < 1e-13);
}
