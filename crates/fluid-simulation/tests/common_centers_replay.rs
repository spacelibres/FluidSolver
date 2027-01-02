//! Rebuild the reported ranges directly from endpoint records.
use std::{fs, path::Path};
fn span(v: &[f64]) -> f64 {
    let mut values = v.to_vec();
    values.sort_by(f64::total_cmp);
    (values.last().unwrap() - values[0]) / 2.
}
fn row(s: &str, tag: &str) -> Vec<f64> {
    let mut rows = s.lines().filter_map(|l| l.strip_prefix(tag));
    let v = rows
        .next()
        .unwrap()
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    assert!(rows.next().is_none());
    v
}
fn close(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-16, "{x} {y}");
}
#[test]
#[ignore = "requires local development runs P2-SIM-019 through 022"]
fn common_centers_replay() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let load =
        |id: u32| fs::read_to_string(root.join(format!("results/P2-SIM-{id:03}/sim.csv"))).unwrap();
    for id in [19, 21] {
        let s = load(id);
        assert_eq!(s, load(id + 1));
        let mut previous = Vec::new();
        let mut time = 0.;
        for rate in [256, 512] {
            let mut traces = Vec::new();
            for n in [6_usize, 10, 14] {
                let prefix = format!("end,{rate},{n},");
                let p: Vec<_> = s
                    .lines()
                    .filter_map(|l| l.strip_prefix(&prefix))
                    .enumerate()
                    .map(|(j, l)| {
                        let mut it = l.split(',');
                        assert_eq!(it.next().unwrap().parse::<usize>().unwrap(), j);
                        let values: Vec<f64> = it.map(|x| x.parse().unwrap()).collect();
                        assert_eq!(values.len(), 4);
                        assert!(values.iter().all(|x| x.is_finite()));
                        values[3]
                    })
                    .collect();
                assert_eq!(p.len(), n.pow(3));
                let mut seen = Vec::new();
                let mut r = 0.0_f64;
                for (j, x) in p.iter().enumerate() {
                    let mut ix = 0;
                    for stride in [1, n, n * n] {
                        let u = 2 * (j / stride % n) + 1;
                        let target = if u < n { 1 } else { 3 };
                        let k = (0..n).find(|k| 2 * (2 * k + 1) == n * target).unwrap();
                        ix += stride * k;
                    }
                    r = r.max((x - p[ix]).abs());
                    if ix == j {
                        close(
                            *x,
                            row(&s, &format!("anchor,{rate},{n},{},", seen.len()))[0],
                        );
                        seen.push(*x);
                    }
                }
                assert_eq!(seen.len(), 8);
                let (f, a) = (span(&p), span(&seen));
                let values = row(&s, &format!("span,{rate},{n},"));
                assert_eq!(values.len(), 4);
                for (x, y) in [f, a, r, a / f].into_iter().zip(values) {
                    close(x, y);
                }
                assert!(f > 1e-12 && a / f < 0.9 && f <= a + r + 1e-12);
                traces.push(seen);
            }
            let mut stats = Vec::new();
            for (i, j) in [(0, 1), (1, 2), (0, 2)] {
                let ds: Vec<_> = traces[i]
                    .iter()
                    .zip(&traces[j])
                    .map(|(x, y)| x - y)
                    .collect();
                let tag = format!("gap,{rate},{},{},", 6 + 4 * i, 6 + 4 * j);
                let fields = row(&s, &tag);
                let m = ds.iter().map(|v| v.abs()).fold(0., f64::max);
                close(m, fields[0]);
                close(span(&ds), fields[1]);
                close(ds.iter().sum::<f64>() / 8., fields[2]);
                stats.push(fields);
            }
            assert!(stats[0][0] - stats[1][0] > 1e-12);
            assert!((stats[0][1] - stats[1][1]).abs() <= 1e-12);
            if rate == 512 {
                let dt = row(&s, "time,");
                for (i, (a, b)) in traces.iter().zip(&previous).enumerate() {
                    let delta = a
                        .iter()
                        .zip(b)
                        .map(|(x, y): (&f64, &f64)| (x - y).abs())
                        .fold(0., f64::max);
                    close(delta, dt[i]);
                    time += if i == 1 { 2. * delta } else { delta };
                }
                close(time, dt[3]);
                assert!(time < 1e-12);
            }
            previous = traces;
        }
    }
}
