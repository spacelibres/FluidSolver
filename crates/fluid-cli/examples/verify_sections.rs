//! 从落盘 CSV 独立复查掩码、索引、剖面与统计。只审计完整的固定发现组。
use std::{collections::BTreeMap, fs, path::Path};

fn number(s: &str) -> f64 {
    let v: f64 = s.parse().unwrap();
    assert!(v.is_finite());
    v
}
fn index(s: &str) -> usize {
    s.parse().unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-12 * (1. + b.abs()), "{a} / {b}");
}

type Pixel = Option<[f64; 4]>;
fn read(dir: &Path, summary: &[&str], z: Option<usize>) -> Vec<Pixel> {
    let n = if z.is_some() { 128 } else { 160 };
    let mut data = Vec::new();
    let mut unique = BTreeMap::new();
    let mut by_row = vec![0usize; n];
    let mut sum = 0.;
    let mut peak = 0_f64;
    let csv = fs::read_to_string(dir.join("slice.csv")).unwrap();
    let profile = fs::read_to_string(dir.join("profile.csv")).unwrap();
    let mut lines = profile.lines();
    assert_eq!(lines.next(), csv.lines().next());
    for (k, line) in csv.lines().skip(1).enumerate() {
        let c: Vec<_> = line.split(',').collect();
        assert_eq!(c.len(), 12);
        let (i, j) = (k % n, k / n);
        assert_eq!((index(c[0]), index(c[1])), (i, j));
        if j == index(summary[4]) {
            assert_eq!(lines.next(), Some(line));
        }
        let valid = match c[6] {
            "1" => true,
            "0" => false,
            _ => panic!("掩码非法"),
        };
        if let Some(z) = z {
            assert_eq!(
                [number(c[2]), number(c[3]), number(c[4])],
                [i as f64, j as f64, z as f64]
            );
            assert_eq!(number(c[5]) > 0., valid);
            if valid {
                assert_eq!(index(c[7]), z + 128 * j + 16384 * i);
            }
        } else {
            assert!(c[5].is_empty());
            assert_eq!(c[4], summary[3]);
        }
        data.push(if valid {
            let v = [8, 9, 10, 11].map(|m| number(c[m]));
            let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            sum += speed;
            peak = peak.max(speed);
            by_row[j] += 1;
            if let Some(old) = unique.insert(index(c[7]), v) {
                assert_eq!(v, old);
            }
            Some(v)
        } else {
            assert!(c[7..].iter().all(|v| v.is_empty()));
            None
        });
    }
    assert_eq!(data.len(), n * n);
    assert!(lines.next().is_none());
    let count = by_row.iter().sum::<usize>();
    let row = if z.is_some() {
        63
    } else {
        let best = by_row.iter().max().unwrap();
        by_row.iter().position(|v| v == best).unwrap()
    };
    assert_eq!(index(summary[4]), row);
    if z != Some(64) {
        assert_eq!(
            (count, unique.len()),
            (index(summary[5]), index(summary[6]))
        );
        close(count as f64 / (n * n) as f64, number(summary[7]));
        close(sum / count as f64, number(summary[8]));
        close(peak, number(summary[9]));
    }
    let svg = fs::read_to_string(dir.join("figure.svg")).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let nodes = || doc.descendants().filter(|t| t.is_element());
    assert_eq!(nodes().filter(|t| t.has_tag_name("svg")).count(), 2);
    assert!(nodes().any(|t| t.has_tag_name("circle") && t.attribute("stroke") == Some("#E00400")));
    assert!(!nodes().any(|t| t.has_tag_name("script") || t.has_tag_name("image")));
    let pixels = nodes()
        .find(|t| t.attribute("shape-rendering") == Some("crispEdges"))
        .unwrap();
    assert_eq!(
        pixels
            .children()
            .filter_map(|t| t.attribute("d"))
            .map(|s| s.matches('M').count())
            .sum::<usize>(),
        count
    );
    data
}

fn main() {
    let id = std::env::args().nth(1).unwrap();
    let (prefix, digits) = id.rsplit_once('-').unwrap();
    assert!(digits.len() == 3 && digits.bytes().all(|b| b.is_ascii_digit()));
    let (source, size) = match prefix {
        "P2-D01" => ("D01", 24),
        "P2-D02" => ("D02", 10),
        _ => panic!("来源越界"),
    };
    let root = Path::new("results").join(&id);
    assert_eq!(
        fs::read_to_string(root.join("COMPLETE")).unwrap(),
        format!("{} {source} {size}\n", env!("CARGO_PKG_VERSION"))
    );
    let summary = fs::read_to_string(root.join("summary.csv")).unwrap();
    assert_eq!(summary.lines().count(), 1 + size);
    let mut different = 0;
    for (i, line) in summary.lines().skip(1).enumerate() {
        let c: Vec<_> = line.split(',').collect();
        assert_eq!(c.len(), 22);
        assert_eq!(index(c[0]), i);
        let path = root.join(format!("{i:02}"));
        if source == "D01" {
            read(&path, &c, None);
            assert_eq!(index(c[1]), 1 + i / 8);
            close(number(c[10]) / 102400., number(c[12]));
            different += usize::from(number(c[9]) != number(c[14]));
            println!(
                "{i} relative_peak_change={} relative_mean_change={}",
                number(c[9]) / number(c[14]) - 1.,
                number(c[8]) / number(c[13]) - 1.
            );
        } else {
            let a = read(&path.join("z63"), &c, Some(63));
            let b = read(&path.join("z64"), &c, Some(64));
            let mut sums = [0_f64; 5];
            let (mut shared, mut mismatch) = (0, 0);
            for (x, y) in a.iter().zip(&b).rev() {
                match (x, y) {
                    (Some(u), Some(v)) => {
                        shared += 1;
                        for j in 0..4 {
                            let d = if j == 2 { u[j] + v[j] } else { u[j] - v[j] };
                            sums[j] += d * d;
                        }
                        sums[4] += (u[2] - v[2]).powi(2);
                    }
                    (None, None) => (),
                    _ => mismatch += 1,
                }
            }
            assert_eq!((shared, mismatch), (index(c[15]), index(c[16])));
            for j in 0..5 {
                close((sums[j] / shared as f64).sqrt(), number(c[j + 17]));
            }
            different += usize::from(sums[2] < sums[4]);
            println!("{i} w_ratio={}", (sums[2] / sums[4]).sqrt());
        }
    }
    println!("{id} checked={size} criterion_count={different}");
}
