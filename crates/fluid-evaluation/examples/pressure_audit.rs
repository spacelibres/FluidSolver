//! After-the-fact verification of preregistered pointwise predictions. Never called online.
use fluid_evaluation::{Field, Grid, read_field};
use sha2::{Digest, Sha256};
use std::{f64::consts::PI, fs};
fn columns(s: &str) -> Vec<&str> {
    s.split(',').collect()
}
fn real(s: &str) -> f64 {
    s.parse().unwrap()
}
fn gauge(field: &Field) -> f64 {
    field.iter().map(|r| r[3]).sum::<f64>() / field.len() as f64
}
fn sinc(x: f64) -> f64 {
    x.sin() / x
}
fn main() {
    let design = include_str!("../../../research/manifests/CROSSED_DESIGN.csv");
    let batch = fs::read_to_string("research/manifests/PRESSURE_SCALES.csv").unwrap();
    let mut count = 0;
    println!(
        "run,source,n,mode,old_rel_p,split_rel_p,sum_rel_p,old_minus_split,sum_minus_split,velocity_bits_equal,predicted_excess_ratio,peak_unexplained,pass_1_split"
    );
    for spec in design.lines().skip(1).map(columns) {
        for size in spec[13].split('|') {
            let n: usize = size.parse().unwrap();
            let g = Grid::new(n).unwrap();
            let id = spec[0];
            let rows = batch
                .lines()
                .skip(1)
                .map(columns)
                .filter(|c| c[1] == id && c[2] == size)
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), 11);
            let run = rows[0][0];
            let root = format!("results/{run}/{n}");
            let load = |name: &str| {
                let raw = fs::read_to_string(format!("{root}/{name}.csv")).unwrap();
                read_field(&g, &raw).unwrap()
            };
            let read = |method: &str| {
                let line = rows.iter().find(|x| x[3] == method).unwrap();
                let file = fs::read(format!("{root}/{method}.csv")).unwrap();
                assert_eq!(format!("{:x}", Sha256::digest(file)), line[5]);
                assert_eq!(line[9], "predicted");
                (load(method), real(line[11]), line[27] == "true")
            };
            let (old, o, _) = read("r3");
            let (split, s, pass) = read("r3-split");
            let (sum, b, _) = read("r3-sum");
            let target = load("exact");
            let (mean_o, mean_t) = (gauge(&old), gauge(&target));
            let factor =
                sinc(PI * real(spec[8]) / n as f64) / sinc(PI * real(spec[10]) / n as f64) - 1.;
            let index = |axis: usize| (spec[2].as_bytes()[axis] - b'x') as usize;
            let mut peak = 0_f64;
            for i in 0..n.pow(3) {
                for j in 0..3 {
                    assert_eq!(old[i][j].to_bits(), split[i][j].to_bits());
                    assert_eq!(old[i][j].to_bits(), sum[i][j].to_bits());
                }
                let point =
                    [i % n, i / n % n, i / n / n].map(|k| (2 * k + 1) as f64 / (2 * n) as f64);
                let coord = point[index(2)]
                    + if spec[11] == "diagonal" {
                        point[index(0)]
                    } else {
                        0.
                    };
                let potential =
                    real(spec[9]) * (2. * PI * real(spec[10]) * coord + real(spec[12])).sin();
                let error = (old[i][3] - mean_o) - (target[i][3] - mean_t);
                peak = peak.max((error - factor * potential).abs());
            }
            assert!(peak <= 1e-10 && pass);
            if spec[1] == "check" {
                assert!(o - s > 0.001);
                if spec[11] == "diagonal" {
                    assert!(b - s > 0.001)
                } else {
                    assert!((b - s).abs() <= 1e-12)
                }
            }
            println!(
                "{run},{id},{n},{},{o:e},{s:e},{b:e},{:e},{:e},true,{factor:e},{peak:e},{pass}",
                spec[11],
                o - s,
                b - s
            );
            count += 1;
        }
    }
    assert_eq!(count, 17);
}
