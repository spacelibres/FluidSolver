//! Native pressure gauge. No target-dependent shift is applied.
use fluid_simulation::{BoxFlow, Field};
use std::fs;
type Pressure = Vec<f64>;

fn parents(high: bool) -> [Pressure; 3] {
    let path = if high {
        "results/P2-SIM-013/sim.csv"
    } else {
        "results/P2-SIM-011/sim.csv"
    };
    let amplitude = if high { "0.6" } else { "0.2" };
    let csv = fs::read_to_string(path).unwrap();
    let mut data: [Pressure; 3] = std::array::from_fn(|_| vec![]);
    let mut baseline = None;
    for line in csv.lines() {
        let cols: Vec<_> = line.split(',').collect();
        match cols[..] {
            ["field", a, n, "256", "0", idx, _, _, _, p] => {
                assert_eq!(a, amplitude);
                let dst = &mut data[match n {
                    "4" => 0,
                    "8" => 1,
                    "16" => 2,
                    _ => panic!("mesh"),
                }];
                assert_eq!(idx.parse::<usize>().unwrap(), dst.len());
                dst.push(p.parse().unwrap());
            }
            ["space", "1", a, b, c, _] => {
                assert!(
                    baseline
                        .replace([a, b, c].map(|x| x.parse::<f64>().unwrap()))
                        .is_none()
                );
            }
            _ => {}
        }
    }
    for (n, p) in [4usize, 8, 16].iter().zip(&data) {
        assert_eq!(p.len(), n.pow(3));
        assert!(p.iter().all(|x| x.is_finite()));
        assert!((p.iter().sum::<f64>() / p.len() as f64).abs() <= 1e-10);
    }
    let [p4, p8, p16] = &data;
    let p = sample(p8, 4, 2, Mode::Volume);
    let actual = [
        difference(p4, &p).0,
        difference(&p, &sample(p16, 4, 4, Mode::Volume)).0,
        difference(p8, &sample(p16, 8, 2, Mode::Volume)).0,
    ];
    for (a, b) in actual.into_iter().zip(baseline.unwrap()) {
        assert!((a - b).abs() <= 1e-12);
    }
    data
}

fn extra(amp: f64) -> Pressure {
    let mut env = BoxFlow::new(12, 1. / 256., amp);
    let mut tail: Vec<Field> = vec![];
    let mut peaks = [0.0_f64; 3];
    for step in 1..=3072 {
        let f = env.advance();
        if step >= 2816 {
            tail.push(f.to_vec());
        }
        for (x, y) in peaks.iter_mut().zip(env.quality()) {
            *x = x.max(y);
        }
        assert!(peaks[0] <= 2. && peaks[1] <= 1e-10 && peaks[2] <= 1e-10);
    }
    assert_eq!(tail.len(), 257);
    let end = tail.pop().unwrap();
    let mut drift = [0.0_f64; 2];
    for f in tail {
        for (a, b) in f.iter().zip(&end) {
            for k in 0..4 {
                let j = usize::from(k == 3);
                drift[j] = drift[j].max((a[k] - b[k]).abs());
            }
        }
    }
    for k in 0..4 {
        assert!(end.iter().any(|x| x[k].abs() > 1e-10));
    }
    assert!(drift.iter().all(|&x| x <= 1e-6));
    println!(
        "quality,{amp},{:e},{:e},{:e},{:e},{:e}",
        peaks[0], peaks[1], peaks[2], drift[0], drift[1]
    );
    for (i, [u, v, w, p]) in end.iter().enumerate() {
        println!("end,{i},{u:e},{v:e},{w:e},{p:e}");
    }
    end.iter().map(|v| v[3]).collect()
}

#[derive(Copy, Clone, Debug)]
enum Mode {
    Volume,
    Near,
    Four,
}

fn axis(i: usize, m: usize, r: usize, mode: Mode) -> Vec<(usize, f64)> {
    let mid = i * r + r / 2;
    match mode {
        Mode::Volume => (0..r).map(|j| (i * r + j, 1. / r as f64)).collect(),
        _ if r % 2 == 1 => vec![(mid, 1.)],
        Mode::Near => vec![(mid - 1, 0.5), (mid, 0.5)],
        Mode::Four => {
            let n = m * r;
            vec![
                ((mid + n - 2) % n, -1. / 16.),
                (mid - 1, 9. / 16.),
                (mid, 9. / 16.),
                ((mid + 1) % n, -1. / 16.),
            ]
        }
    }
}
fn sample(p: &[f64], m: usize, r: usize, mode: Mode) -> Pressure {
    let n = m * r;
    assert_eq!(p.len(), n.pow(3));
    let weights: Vec<_> = (0..m).map(|i| axis(i, m, r, mode)).collect();
    let mut out = Vec::with_capacity(m.pow(3));
    for zs in &weights {
        for ys in &weights {
            for xs in &weights {
                let mut v = 0.;
                for &(z, wz) in zs {
                    for &(y, wy) in ys {
                        for &(x, wx) in xs {
                            v += p[x + n * (y + n * z)] * wx * wy * wz;
                        }
                    }
                }
                assert!(v.is_finite());
                out.push(v);
            }
        }
    }
    out
}
fn difference(a: &[f64], b: &[f64]) -> (f64, f64, f64) {
    assert_eq!(a.len(), b.len());
    assert!(!a.is_empty());
    let (mut lo, mut hi, mut sum) = (f64::INFINITY, f64::NEG_INFINITY, 0.);
    for (x, y) in a.iter().zip(b) {
        let d = x - y;
        assert!(d.is_finite());
        lo = lo.min(d);
        hi = hi.max(d);
        sum += d;
    }
    (lo.abs().max(hi.abs()), (hi - lo) / 2., sum / a.len() as f64)
}
fn show(mode: Mode, name: &str, a: &[f64], b: &[f64]) {
    let (d, h, u) = difference(a, b);
    println!("gap,{mode:?},{name},{d:e},{h:e},{u:e}");
}
fn main() {
    let high = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [x] if x == "low" => false,
        [x] if x == "high" => true,
        _ => panic!("low or high"),
    };
    let [a, b, d] = parents(high);
    let c = extra(if high { 0.6 } else { 0.2 });
    assert_eq!(sample(&b, 4, 2, Mode::Near), sample(&b, 4, 2, Mode::Volume));
    assert_eq!(sample(&d, 8, 2, Mode::Near), sample(&d, 8, 2, Mode::Volume));
    let direct = sample(&c, 4, 3, Mode::Near);
    assert_eq!(sample(&c, 4, 3, Mode::Four), direct);
    for (i, &p) in direct.iter().enumerate() {
        let j = (3 * (i % 4) + 1) + 12 * (3 * (i / 4 % 4) + 1) + 144 * (3 * (i / 16) + 1);
        assert_eq!(p, c[j]);
    }
    for mode in [Mode::Volume, Mode::Near, Mode::Four] {
        let x = sample(&b, 4, 2, mode);
        let y = sample(&c, 4, 3, mode);
        let z = sample(&d, 4, 4, mode);
        for (label, l, r) in [
            ("4-8", &a, &x),
            ("8-16", &x, &z),
            ("4-12", &a, &y),
            ("8-12", &x, &y),
            ("12-16", &y, &z),
        ] {
            show(mode, label, l, r);
        }
        show(mode, "native8-16", &b, &sample(&d, 8, 2, mode));
        if matches!(mode, Mode::Volume) {
            show(mode, "mean-direct12", &y, &direct);
        }
        for (i, p) in a.iter().enumerate() {
            println!("point,{mode:?},{i},{p:e},{:e},{:e},{:e}", x[i], y[i], z[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_center_and_wrap() {
        assert_eq!(axis(0, 4, 2, Mode::Four)[0].0, 7);
        assert_eq!(axis(3, 4, 2, Mode::Four)[3].0, 0);
        for i in 0..4 {
            assert_eq!(axis(i, 4, 3, Mode::Near), vec![(3 * i + 1, 1.)]);
        }
    }
    #[test]
    fn moments_and_offset() {
        for power in 0..=3 {
            let moment: f64 = axis(1, 4, 4, Mode::Four)
                .into_iter()
                .map(|(j, w)| w * (2. * j as f64 - 11.).powi(power))
                .sum();
            assert_eq!(moment, if power == 0 { 1. } else { 0. });
        }
        assert_eq!(difference(&[1., 3.], &[4., 6.]), (3., 0., -3.));
    }
    #[test]
    fn mean_and_center_can_disagree() {
        let p: Vec<_> = (0..12usize.pow(3))
            .map(|i| if i % 3 == 1 { 2. } else { -1. })
            .collect();
        assert!(
            sample(&p, 4, 3, Mode::Volume)
                .iter()
                .all(|x| x.abs() < 1e-14)
        );
        assert_eq!(sample(&p, 4, 3, Mode::Near), vec![2.; 64]);
    }
    #[test]
    #[should_panic]
    fn reject_nonfinite() {
        difference(&[f64::NAN], &[0.]);
    }
}
