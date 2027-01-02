//! Offline development comparison. Build after freezing the forecasts.
use std::{collections::BTreeMap, fs, path::Path};
type Key = (String, usize, String);
type Scores = BTreeMap<Key, [f64; 3]>;
const FORECAST: &str = include_str!("../../../research/manifests/PRESSURE_FORECAST.csv");
const NAMES: [&str; 4] = ["equal", "single", "separate", "shared"];

fn read_forecasts(text: &str) -> Scores {
    let mut scores = BTreeMap::new();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("shape,n,input,zero,independent,phase"));
    for line in lines {
        let values: Vec<_> = line.split(',').collect();
        assert_eq!(values.len(), 6);
        let key = (
            values[0].to_string(),
            values[1].parse().unwrap(),
            values[2].to_string(),
        );
        let row: [f64; 3] = std::array::from_fn(|i| values[i + 3].parse().unwrap());
        assert!(row.iter().all(|v| v.is_finite() && *v >= 0.));
        assert!(scores.insert(key, row).is_none());
    }
    assert_eq!(scores.len(), 24);
    scores
}

fn inspect(text: &str) -> ([f64; 3], usize) {
    let mut peaks = [0.0_f64; 3];
    let mut count = 0;
    for s in text.lines().filter_map(|v| v.strip_prefix("quality,")) {
        let f: Vec<_> = s.split(',').collect();
        assert_eq!(f.len(), 7);
        assert_eq!(f[6], "true");
        let [speed, mean, div, acc]: [f64; 4] = std::array::from_fn(|i| f[i + 2].parse().unwrap());
        assert!(
            (0.0..=2.0).contains(&speed)
                && mean.abs() <= 1e-10
                && (0.0..=1e-10).contains(&div)
                && (0.0..=1e-8).contains(&acc)
        );
        for (p, x) in peaks.iter_mut().zip([mean.abs(), div, acc]) {
            *p = p.max(x);
        }
        count += 1;
    }
    assert_eq!(text.lines().last(), Some("quality_pass,true"));
    (peaks, count)
}

fn measure(rows: &[[f64; 11]], n: usize, l: [f64; 3]) -> f64 {
    assert_eq!(rows.len(), n.pow(3));
    let mut energy = 0.;
    let mut pressure = [0.; 2];
    for (i, row) in rows.iter().enumerate() {
        let mut div = [0.; 3];
        for (a, stride) in [1, n, n * n].into_iter().enumerate() {
            let j = if (i / stride).is_multiple_of(n) {
                i + (n - 1) * stride
            } else {
                i - stride
            };
            for (k, d) in div.iter_mut().enumerate() {
                let col = 3 * k + a;
                *d += (row[col] - rows[j][col]) * n as f64 / l[a];
                assert!(row[col].abs() <= 2.);
            }
            energy += (2048. * (row[6 + a] - row[3 + a])).powi(2);
        }
        assert!(div.iter().all(|v| v.abs() <= 1e-10));
        for (j, p) in pressure.iter_mut().enumerate() {
            *p += row[9 + j];
        }
    }
    assert!(
        pressure
            .into_iter()
            .all(|p| (p / rows.len() as f64).abs() <= 1e-10)
    );
    (energy / (3 * rows.len()) as f64).sqrt()
}

fn main() {
    let mut table = read_forecasts(FORECAST);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let load =
        |i: u32| fs::read_to_string(root.join(format!("results/P2-SIM-{i:03}/sim.csv"))).unwrap();
    println!("shape,n,input,rms,abs_zero,abs_independent,abs_phase");
    let mut passed = [0; 3];
    for (shape, id, l) in [
        ("alpha", 31, [1.5, 1., 2. / 3.]),
        ("beta", 33, [2., 0.8, 0.625]),
    ] {
        let text = load(id);
        assert_eq!(text, load(id + 1));
        let (maxima, count) = inspect(&text);
        assert_eq!(count, 15);
        eprintln!("{shape} mean/div/acc maxima {maxima:?}");
        let lengths: Vec<f64> = text
            .lines()
            .next()
            .unwrap()
            .strip_prefix("shape,")
            .unwrap()
            .split(',')
            .map(|v| v.parse().unwrap())
            .collect();
        assert_eq!(lengths, l);
        let mut fields = text.lines().filter_map(|v| v.strip_prefix("field,"));
        for n in [12_usize, 16, 24] {
            let mut common = Vec::new();
            for name in NAMES {
                let prefix = format!("{n},{name},");
                let mut rows = Vec::with_capacity(n.pow(3));
                for i in 0..n.pow(3) {
                    let (index, data) = fields
                        .next()
                        .unwrap()
                        .strip_prefix(&prefix)
                        .unwrap()
                        .split_once(',')
                        .unwrap();
                    assert_eq!(index.parse::<usize>().unwrap(), i);
                    let row: [f64; 11] = data
                        .split(',')
                        .map(|v| v.parse().unwrap())
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap();
                    assert!(row.iter().all(|v| v.is_finite()));
                    if name == "equal" {
                        common.push(row);
                    } else {
                        assert_eq!(row[..6], common[i][..6]);
                        assert_eq!(row[9], common[i][9]);
                    }
                    rows.push(row);
                }
                let observed = measure(&rows, n, l);
                let predicted = table
                    .remove(&(shape.to_string(), n, name.to_string()))
                    .unwrap();
                let [z, i, c] = predicted.map(|x| (x - observed).abs());
                for (p, error) in passed.iter_mut().zip([z, i, c]) {
                    *p += usize::from(error <= 1e-10);
                }
                println!("{shape},{n},{name},{observed:e},{z:e},{i:e},{c:e}");
            }
        }
        assert!(fields.next().is_none());
    }
    assert!(table.is_empty());
    eprintln!("passed out of 24 {passed:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uniform_impulse_has_known_norm() {
        let mut row = [0.; 11];
        row[6..9].fill(1. / 2048.);
        assert_eq!(measure(&[row; 8], 2, [1.; 3]), 1.);
    }
    #[test]
    #[should_panic]
    fn duplicate_cannot_inflate_counts() {
        read_forecasts(&format!(
            "{}\n{}",
            FORECAST.trim_end(),
            FORECAST.lines().nth(1).unwrap()
        ));
    }
    #[test]
    #[should_panic]
    fn reject_pressure_offset() {
        let mut row = [0.; 11];
        row[10] = 1e-6;
        measure(&[row; 8], 2, [1.; 3]);
    }
}
