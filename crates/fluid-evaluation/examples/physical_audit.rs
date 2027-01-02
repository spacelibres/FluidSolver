//! Re-evaluate in the original physical units, with a separate analytic change.
use fluid_evaluation::{Field, Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::TAU, fs};
type Direction = [i32; 3];
#[path = "identification_audit/signal.rs"]
mod signal;
use signal::Signal;

fn num(s: &str) -> f64 {
    let v = s.parse::<f64>().unwrap();
    assert!(v.is_finite());
    v
}
fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap()
}

struct Sample {
    target: Field,
    force: Vec<[f64; 3]>,
    hash: [String; 2],
}

fn force(text: &str, n: usize) -> Vec<[f64; 3]> {
    let mut rows = text.lines();
    assert_eq!(rows.next(), Some("n,i,j,k,fx,fy,fz"));
    let values: Vec<_> = rows
        .enumerate()
        .map(|(i, l)| {
            let f: Vec<_> = l.split(',').collect();
            assert_eq!(f.len(), 7);
            assert_eq!(
                [0, 1, 2, 3].map(|j| f[j].parse::<usize>().unwrap()),
                [n, i % n, i / n % n, i / n / n]
            );
            [4, 5, 6].map(|j| num(f[j]))
        })
        .collect();
    assert_eq!(values.len(), n.pow(3));
    values
}

fn sample(r: &[&str], grid: &Grid, length: f64, v: f64) -> Sample {
    let dir = format!("results/{}/{}", r[0], grid.n);
    let physical = read(&format!("{dir}/physical_force.csv"));
    let reference = read(&format!("{dir}/physical_reference.csv"));
    let f = force(&physical, grid.n);
    let target = read_field(grid, &reference).unwrap();
    let raw = read(&format!("{dir}/force.csv"));
    assert_eq!(digest(&raw), r[4]);
    let scaled = force(&raw, grid.n);
    let unit = read_field(grid, &read(&format!("{dir}/reference.csv"))).unwrap();
    for i in 0..target.len() {
        for j in 0..3 {
            assert_eq!(
                (f[i][j] * length / (v * v)).to_bits(),
                scaled[i][j].to_bits()
            );
            assert_eq!((target[i][j] / v).to_bits(), unit[i][j].to_bits());
        }
        assert_eq!((target[i][3] / (v * v)).to_bits(), unit[i][3].to_bits());
    }
    Sample {
        target,
        force: f,
        hash: [digest(&physical), digest(&reference)],
    }
}

fn signals(row: &[&str], ix: usize) -> Vec<Signal> {
    row[ix]
        .split('|')
        .map(|wave| {
            let mut d = row.to_vec();
            d[9] = wave;
            Signal::from_row(&d)
        })
        .collect()
}

struct Truth {
    values: Field,
    pressure: f64,
    velocity: f64,
    harmonics: Vec<Signal>,
}
fn expected(row: &[&str], n: usize, physical: bool) -> Truth {
    let mut values = vec![[0.; 4]; n.pow(3)];
    let mut pressure = 0.;
    let mut velocity = 0.;
    let mut harmonics = signals(row, if physical { 14 } else { 9 });
    for s in &mut harmonics {
        let height = s.height;
        pressure += height.powi(2);
        // Reuse unit-box sampling with the physical velocity amplitude.
        if physical {
            s.height *= 0.05 * num(row[11]) / num(row[12]);
        }
        let (wave, scale) = s.targets(n);
        velocity += scale.powi(2);
        for (dst, point) in values.iter_mut().zip(wave) {
            for j in 0..3 {
                dst[j] += point[j];
            }
            dst[3] += point[3] * (height / s.height);
        }
    }
    Truth {
        values,
        pressure,
        velocity,
        harmonics,
    }
}

fn check_change(a: &Sample, b: &Sample, r: &[&str], truth: &Truth, n: usize) {
    let waves = signals(r, 14);
    let [length, nu] = [11, 12].map(|j| num(r[j]));
    let mut envelope = 0.;
    for s in &waves {
        envelope += s.height.abs();
    }
    for (i, change) in truth.values.iter().enumerate() {
        let coord = [i % n, i / n % n, i / n / n];
        let mut drive = [0.; 3];
        for s in &waves {
            let k = s.d.map(|d| f64::from(d) * TAU / length);
            let phase = s.phase
                + (0..3)
                    .map(|j| k[j] * length * (coord[j] as f64 + 0.5) / n as f64)
                    .sum::<f64>();
            if s.pressure {
                for j in 0..3 {
                    drive[j] += s.height * k[j] * (phase + k[j] * length / (2. * n as f64)).cos();
                }
            }
            if s.side {
                let m = k.iter().map(|x| x * x).sum::<f64>().sqrt();
                let adv = (0..3)
                    .filter(|&j| j != s.z)
                    .map(|j| {
                        let step = [1, n, n * n][j];
                        let prev = if coord[j] > 0 {
                            i - step
                        } else {
                            i + (n - 1) * step
                        };
                        k[j] * (a.target[i][j] + a.target[prev][j])
                            / (2. * (TAU / (2. * n as f64)).cos())
                    })
                    .sum::<f64>();
                drive[s.z] += s.height * (m * phase.sin() + adv * phase.cos() / (nu * m));
            }
        }
        let check = |x: f64, y: f64, delta: f64| {
            assert!((y - x - delta).abs() <= 4. * f64::EPSILON * x.abs() + 1e-11 * envelope)
        };
        for (j, &d) in drive.iter().enumerate() {
            check(a.force[i][j], b.force[i][j], d);
        }
        for (j, &d) in change.iter().enumerate() {
            check(a.target[i][j], b.target[i][j], d);
        }
    }
}

fn component(signal: &Signal, n: usize, delta: &[[f64; 3]]) -> f64 {
    let k = signal.d.map(|v| TAU * f64::from(v));
    let expected = signal.height / (0.05 * k.iter().map(|v| v * v).sum::<f64>().sqrt());
    let mut x = 0.;
    let mut y = 0.;
    for (i, row) in delta.iter().enumerate() {
        let coord = [i % n, i / n % n, i / n / n];
        let phase = signal.phase
            + (0..3)
                .map(|j| k[j] * (coord[j] as f64 + 0.5) / n as f64)
                .sum::<f64>();
        x += row[signal.z] * phase.sin();
        y += row[signal.z] * phase.cos();
    }
    let scale = 2. / n.pow(3) as f64;
    (x * scale - expected).hypot(y * scale) / expected.abs()
}

fn errors(a: &Field, b: &Field, t: &Truth, n: usize, v: f64) -> [f64; 3] {
    let mut delta = Vec::new();
    let mut pressure = Vec::new();
    let mut loss = 0.;
    for ((x, y), want) in a.iter().zip(b).zip(&t.values) {
        let d = [0, 1, 2].map(|j| y[j] * v - x[j] * v);
        for j in 0..3 {
            loss += (d[j] - want[j]).powi(2);
        }
        delta.push(d);
        pressure.push(y[3] * (v * v) - x[3] * (v * v) - want[3]);
    }
    let count = n.pow(3) as f64;
    let avg = pressure.iter().sum::<f64>() / count;
    let p = (2. * pressure.iter().map(|x| (x - avg).powi(2)).sum::<f64>() / (count * t.pressure))
        .sqrt();
    let u = (2. * loss / (count * t.velocity)).sqrt();
    let worst = t
        .harmonics
        .iter()
        .filter(|s| s.side)
        .map(|s| component(s, n, &delta))
        .fold(0., f64::max);
    assert!([p, u, worst].into_iter().all(f64::is_finite));
    [p, u, worst]
}

// Conditional on both physical endpoints being multiples of this spacing.
// At powers of two use the spacing on the side of larger magnitude.
fn nearest(x: f64, y: f64, want: f64) -> f64 {
    let spacing = |q: f64| q.abs().next_up() - q.abs();
    let h = spacing(x).min(spacing(y));
    assert!(h.is_normal() && (want / h).abs() < 2_f64.powi(52));
    assert_eq!((x / h).fract(), 0.);
    assert_eq!((y / h).fract(), 0.);
    let best = ((want / h).round() * h - want).abs();
    assert!(best <= ((y - x) - want).abs());
    best
}

fn decomposition(pair: [&Sample; 2], result: [&Field; 2], t: &Truth, v: f64) -> [f64; 7] {
    let [a, b] = pair;
    let [x, y] = result;
    let mut squares = [0.; 7];
    let mut cross = 0.;
    for i in 0..t.values.len() {
        for j in 0..3 {
            let l = a.target[i][j];
            let r = b.target[i][j];
            let want = t.values[i][j];
            let saved = r - l;
            let recovered = (r / v) * v - (l / v) * v;
            let (u, w) = (x[i][j] * v, y[i][j] * v);
            let output = w - u;
            let (d, e, f) = (saved - want, recovered - saved, output - recovered);
            let errors = [
                d,
                e,
                f,
                recovered - want,
                output - want,
                nearest(u, w, want),
                nearest(l, r, want),
            ];
            for (s, value) in squares.iter_mut().zip(errors) {
                *s += value * value;
            }
            cross += 2. * (d * e + e * f + f * d);
        }
    }
    let energy = squares[0] + squares[1] + squares[2];
    assert!((squares[4] - energy - cross).abs() <= 1e-11 * (energy + squares[4]));
    squares.map(|s| (2. * s / (t.velocity * t.values.len() as f64)).sqrt())
}

#[test]
fn a_single_spacing_prevents_fractional_steps() {
    let h = f64::EPSILON;
    assert_eq!(nearest(1., 1. + h, 0.75 * h), 0.25 * h);
    assert_eq!(nearest(-1., -1., -0.5 * h), 0.5 * h);
    assert_eq!(nearest(1., 1. - 0.5 * h, -0.5 * h), 0.);
}

// Diagnostic only. For a single normal harmonic, planar transport contributes
// at other positions. Project the difference *before* running any solver.
fn force_projection(
    a: &Sample,
    b: &Sample,
    t: &Truth,
    n: usize,
    l: f64,
    nu: f64,
    v: f64,
) -> [f64; 2] {
    let [s] = t.harmonics.as_slice() else {
        panic!("single harmonic")
    };
    assert!(s.side && !s.pressure);
    let k2 =
        s.d.iter()
            .map(|&i| (TAU * f64::from(i) / l).powi(2))
            .sum::<f64>();
    [false, true].map(|scaled| {
        let delta: Vec<_> = a
            .force
            .iter()
            .zip(&b.force)
            .map(|(x, y)| {
                let mut row = [0.; 3];
                let (x, y) = (x[s.z], y[s.z]);
                let df = if scaled {
                    (y * l / (v * v) - x * l / (v * v)) * (v * v) / l
                } else {
                    y - x
                };
                row[s.z] = df / (nu * k2);
                row
            })
            .collect();
        component(s, n, &delta)
    })
}

#[path = "physical_audit/remainder.rs"]
mod remainder;
fn main() {
    let mut replay = remainder::Replay::default();
    let transfer = std::env::args().nth(1).as_deref() == Some("transfer");
    let scaling = std::env::args().nth(1).as_deref() == Some("scaling");
    let limits = scaling || std::env::args().nth(1).as_deref() == Some("limits");
    let diagnose = std::env::args().nth(1).as_deref() == Some("remainder");
    let precision = match std::env::args().nth(1).as_deref() {
        None | Some("remainder" | "limits" | "transfer") => false,
        Some("precision" | "scaling") => true,
        _ => panic!("audit mode"),
    };

    let (file, groups, width) = if transfer {
        ("UNIT_TRANSFER", 12, 8)
    } else if limits {
        ("WEAK_LIMITS", 4, 10)
    } else {
        ("PHYSICAL", 10, 6)
    };
    let design = read(&format!("research/manifests/{file}_DESIGN.csv"));
    let cases: Vec<Vec<_>> = design
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect())
        .collect();
    assert_eq!(cases.len(), groups * width);
    let csv = read(&format!("research/manifests/{file}.csv"));
    let mut rows = BTreeMap::new();
    for l in csv.lines().skip(1) {
        let r: Vec<_> = l.split(',').collect();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(
        rows.len(),
        if transfer {
            960
        } else if limits {
            560
        } else {
            720
        }
    );
    if diagnose {
        remainder::Replay::header();
    } else if scaling {
        println!(
            "family,environment,base,case,offset,n,saved_u,roundtrip_delta,solver_delta,roundtrip_u,output_u,output_lattice,reference_lattice,output_worst,strict,scaled_lattice,scaled_p,scaled_u,scaled_worst,fields,scaled_pass,base_sha256,field_sha256"
        );
    } else if precision {
        println!(
            "family,environment,base,case,offset,n,saved_u,roundtrip_delta,solver_delta,roundtrip_u,output_u,output_lattice,reference_lattice,output_worst,strict,force_peak,scaled_force_peak"
        );
    } else {
        println!(
            "family,environment,base,case,offset,n,method,length,nu,speed,ratio,v,delivered,fields,unit_p,unit_u,unit_worst,physical_p,physical_u,physical_worst,unit_pass,physical_pass,base_force,base_reference,force,reference"
        );
    }
    let mut count = 0;
    for (index, r) in cases.iter().enumerate() {
        assert_eq!(
            r[0],
            format!(
                "{}{index}",
                if transfer {
                    "X"
                } else if limits {
                    "V"
                } else {
                    "U"
                }
            )
        );
        let offset = index % width;
        if offset == 0 {
            continue;
        }
        let parent = &cases[index - offset];
        assert_eq!(parent[2..9], r[2..9]);
        assert_eq!(parent[10..14], r[10..14]);
        assert_eq!(parent[15..], r[15..]);
        let (base, id) = (parent[0], r[0]);
        let [length, nu, speed] = [11, 12, 13].map(|j| num(r[j]));
        let v = nu / (0.05 * length);
        let ratio = speed * length / nu;
        for (dim, unit) in signals(r, 14).iter().zip(signals(r, 9)) {
            assert_eq!(dim.d, unit.d);
            assert_eq!(dim.phase, unit.phase);
            assert!((dim.height / (v * v) - unit.height).abs() <= 1e-14 * unit.height.abs());
        }
        for size in ["8", "16"] {
            let n = size.parse::<usize>().unwrap();
            let grid = Grid::new(n).unwrap();
            let [a, b] = [base, id]
                .map(|name| sample(&rows[&(name, size, "return-loop")], &grid, length, v));
            let physical = expected(r, n, true);
            let unit = expected(r, n, false);
            check_change(&a, &b, r, &physical, n);
            if diagnose {
                replay.pair(
                    [base, id].map(|name| rows[&(name, size, "return-loop")].as_slice()),
                    r,
                    &grid,
                    &unit,
                    &physical,
                    offset,
                );
                count += 6;
                continue;
            }
            let methods: &[&str] = if transfer {
                &["b2-512", "b3", "return-loop", "carry", "carry-physical"]
            } else if limits {
                &[
                    "b2-512",
                    "b3",
                    "return-loop",
                    "fine-read",
                    "fine-write",
                    "fine-both",
                    "carry",
                ]
            } else {
                &[
                    "b2-512",
                    "b3",
                    "coupled",
                    "always-both",
                    "return-once",
                    "return-loop",
                ]
            };
            for &method in methods {
                if precision && method != if scaling { "carry" } else { "return-loop" } {
                    continue;
                }
                let [l, h] = [base, id].map(|name| &rows[&(name, size, method)]);
                for row in [l, h] {
                    assert_eq!(row[4], rows[&(row[1], size, "return-loop")][4]);
                    if transfer && r[15] == "half" {
                        let original = &cases[row[1][1..].parse::<usize>().unwrap() - 8];
                        let twin = &rows[&(original[0], size, method)];
                        assert_eq!(original[15], "unit");
                        assert_eq!(row[4], twin[4]);
                        if method != "carry-physical" {
                            assert_eq!(row[5], twin[5]);
                        }
                        assert_eq!(row[10], twin[10]);
                        assert_eq!(row[33], twin[33]);
                    }
                    if method == "carry-physical" {
                        let other = &rows[&(row[1], size, "carry")];
                        assert_eq!(row[10], other[10]);
                        let dir = format!("results/{}/{size}", row[0]);
                        let stable = |s: &&str| !s.starts_with("wall=");
                        let log = |name: &str| read(&format!("{dir}/{name}.log"));
                        assert!(
                            log(method)
                                .lines()
                                .filter(stable)
                                .eq(log("carry").lines().filter(stable))
                        );
                        if !row[10].starts_with("refused-") {
                            let field = |name: &str| {
                                read_field(&grid, &read(&format!("{dir}/{name}.csv"))).unwrap()
                            };
                            for (out, raw) in field(method).iter().zip(field("carry")) {
                                for (j, factor) in [v, v, v, v * v].into_iter().enumerate() {
                                    if j != unit.harmonics[0].z || v == 1. || v == 0.5 {
                                        assert_eq!(out[j].to_bits(), (raw[j] * factor).to_bits());
                                    }
                                }
                            }
                        }
                    }
                    if r[15] == "similar" {
                        let original = &cases[row[1][1..].parse::<usize>().unwrap() - 6];
                        let twin = &rows[&(original[0], size, method)];
                        assert_eq!(original[15], "unit");
                        assert_eq!(row[4..6], twin[4..6]);
                        assert_eq!(row[10], twin[10]);
                    }
                }
                let delivered = [l, h].iter().all(|q| !q[10].starts_with("refused-"));
                let fields = l[33] == "true" && h[33] == "true";
                let result = if delivered {
                    let [mut x, mut y] = [l, h].map(|q| {
                        let text = read(&format!("results/{}/{n}/{method}.csv", q[0]));
                        assert_eq!(digest(&text), q[5]);
                        read_field(&grid, &text).unwrap()
                    });
                    let scaled = method == "carry-physical";
                    let [pp, pu, pw] = errors(&x, &y, &physical, n, if scaled { 1. } else { v });
                    if scaled {
                        for pt in x.iter_mut().chain(&mut y) {
                            for (val, factor) in pt.iter_mut().zip([v, v, v, v * v]) {
                                *val /= factor;
                            }
                        }
                    }
                    let [p, u, w] = errors(&x, &y, &unit, n, 1.);
                    let pass = fields && p < 0.01 && u < 0.01 && w < 0.01;
                    let pp_pass = fields && pp < 0.01 && pu < 0.01 && pw < 0.01;
                    if precision {
                        let [save, shift, solver, back, total, floor, ref_floor] =
                            decomposition([&a, &b], [&x, &y], &physical, v);
                        assert_eq!(total, pu);
                        if scaling {
                            let [(left, lh, lp), (right, rh, rp)] = [l, h].map(|row| {
                                replay.scaled(row, &grid, num(r[3]), unit.harmonics[0].z, v)
                            });
                            let [sp, su, sw] = errors(&left, &right, &physical, n, 1.);
                            let [_, _, _, _, check, bound, _] =
                                decomposition([&a, &b], [&left, &right], &physical, 1.);
                            assert_eq!(check, su);
                            assert_eq!(sp, pp);
                            let eligible = lp && rp;
                            let pass = eligible && sp < 0.01 && su < 0.01 && sw < 0.01;
                            println!(
                                "{},{},{base},{id},{offset},{size},{save:e},{shift:e},{solver:e},{back:e},{total:e},{floor:e},{ref_floor:e},{pw:e},{pp_pass},{bound:e},{sp:e},{su:e},{sw:e},{eligible},{pass},{lh},{rh}",
                                r[16], r[15]
                            );
                            count += 1;
                            continue;
                        }
                        let probe = if matches!(offset, 3 | 5) {
                            let [d, s] = force_projection(&a, &b, &physical, n, length, nu, v);
                            format!("{d:e},{s:e}")
                        } else {
                            ",".to_owned()
                        };
                        println!(
                            "{},{},{base},{id},{offset},{size},{save:e},{shift:e},{solver:e},{back:e},{total:e},{floor:e},{ref_floor:e},{pw:e},{pp_pass},{probe}",
                            r[16], r[15]
                        );
                        count += 1;
                        continue;
                    }
                    format!("{p:e},{u:e},{w:e},{pp:e},{pu:e},{pw:e},{pass},{pp_pass}")
                } else {
                    assert!(!precision);
                    ",,,,,,false,false".to_owned()
                };
                println!(
                    "{},{},{base},{id},{offset},{size},{method},{length},{nu},{speed},{ratio:e},{v:e},{delivered},{fields},{result},{},{},{},{}",
                    r[16], r[15], a.hash[0], a.hash[1], b.hash[0], b.hash[1]
                );
                count += 1;
            }
        }
    }
    assert_eq!(
        count,
        if transfer {
            840
        } else if scaling {
            72
        } else if precision {
            100
        } else if limits {
            504
        } else {
            600
        }
    );
}

#[test]
fn physical_error_requires_rescaling_before_subtraction() {
    let mut row = vec![""; 15];
    row[1] = "cell-side";
    row[2] = "xyz";
    row[9] = "2/0/0:1:7e-16:0.1";
    row[11] = "2";
    row[12] = "0.2";
    row[14] = "2/0/0:1:2.8e-15:0.1";
    let unit = expected(&row, 8, false);
    let physical = expected(&row, 8, true);
    let zero = vec![[0.; 4]; 512];
    let a = errors(&zero, &unit.values, &physical, 8, 2.);
    assert!(a[1] < 1e-13 && a[2] < 1e-13);
    assert!(errors(&zero, &unit.values, &physical, 8, 1.)[1] > 0.49);
}
