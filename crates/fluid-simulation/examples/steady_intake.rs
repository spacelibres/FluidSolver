//! Inspect local P2 endpoints and separate the physical input from its labels.
//! Only the offline intake process can see both sides of the development pair.
use std::{fs, path::Path};

#[derive(Clone)]
struct Mesh {
    n: usize,
    volume: Vec<f64>,
    // Positive-face neighbour along each axis, including the three periodic seams.
    next: Vec<[usize; 3]>,
}
fn grid(n: usize) -> Mesh {
    let count = n.pow(3);
    Mesh {
        n,
        volume: vec![1. / count as f64; count],
        next: (0..count)
            .map(|i| {
                [1, n, n * n].map(|s| {
                    if i / s % n == n - 1 {
                        i - s * (n - 1)
                    } else {
                        i + s
                    }
                })
            })
            .collect(),
    }
}

#[derive(Debug, PartialEq)]
enum Defect {
    Shape,
    Weight,
    Boundary,
    NonFinite,
    Flux,
}
fn check(mesh: &Mesh, rows: &[[f64; 7]]) -> Result<(), Defect> {
    let n = mesh.n;
    let count = n.pow(3);
    if n < 2 || rows.len() != count || mesh.next.len() != count || mesh.volume.len() != count {
        return Err(Defect::Shape);
    }
    for (i, row) in rows.iter().enumerate() {
        if !row.iter().all(|v| v.is_finite()) {
            return Err(Defect::NonFinite);
        }
        if mesh.volume[i] != 1. / count as f64 {
            return Err(Defect::Weight);
        }
        let xyz = [i % n, i / n % n, i / n / n];
        let mut div = 0.;
        for axis in 0..3 {
            let mut p = xyz;
            p[axis] = (xyz[axis] + 1) % n;
            if mesh.next[i][axis] != (p[2] * n + p[1]) * n + p[0] {
                return Err(Defect::Boundary);
            }
            p[axis] = (xyz[axis] + n - 1) % n;
            let prev = (p[2] * n + p[1]) * n + p[0];
            div += row[axis] - rows[prev][axis];
        }
        if n as f64 * div.abs() > 1e-10 {
            return Err(Defect::Flux);
        }
    }
    Ok(())
}

fn pressure(mesh: &Mesh, rows: &[[f64; 7]]) -> (f64, Vec<f64>) {
    let mean = mesh
        .volume
        .iter()
        .zip(rows)
        .map(|(w, x)| w * x[3])
        .sum::<f64>()
        / mesh.volume.iter().sum::<f64>();
    (mean, rows.iter().map(|x| x[3] - mean).collect())
}
fn exercise(mesh: &Mesh, rows: &[[f64; 7]]) {
    assert_eq!(check(mesh, rows), Ok(()));
    let (mean, p) = pressure(mesh, rows);
    assert!(mean.abs() <= 1e-10);
    let mut shifted = rows.to_vec();
    for row in &mut shifted {
        row[3] += 0.75;
    }
    let (offset, restored) = pressure(mesh, &shifted);
    assert!((offset - mean - 0.75).abs() < 1e-12);
    assert!(restored.iter().zip(p).all(|(x, y)| (x - y).abs() < 1e-12));
    let mut bad = rows.to_vec();
    bad[mesh.n + 1][0] += 1e-4;
    assert_eq!(check(mesh, &bad), Err(Defect::Flux));
    let mut invalid = rows.to_vec();
    invalid[0][3] = f64::NAN;
    assert_eq!(check(mesh, &invalid), Err(Defect::NonFinite));
    let mut weights = mesh.clone();
    weights.volume[0] *= 1.25;
    weights.volume[1] *= 0.75;
    assert_eq!(check(&weights, rows), Err(Defect::Weight));
    for axis in 0..3 {
        let mut broken = mesh.clone();
        let end = rows.len() - 1;
        broken.next[end][axis] = end;
        assert_eq!(check(&broken, rows), Err(Defect::Boundary));
        // A mismatched value on the shared periodic seam must also be detected.
        let mut seam = rows.to_vec();
        seam[end][axis] += 0.01;
        assert_eq!(check(mesh, &seam), Err(Defect::Flux));
    }
    assert_eq!(check(mesh, &rows[1..]), Err(Defect::Shape));
}

fn extract(raw: &str, n: usize, amp: f64) -> Vec<[f64; 7]> {
    let key = format!("start,{amp},{n},256,rest");
    assert_eq!(raw.lines().filter(|line| *line == key).count(), 1);
    let mut lines = raw.lines().skip_while(|line| *line != key).skip(1);
    for t in 0..=12 {
        assert!(lines.next().unwrap().starts_with(&format!("frame,{t},")));
    }
    let rows = (0..n.pow(3))
        .map(|i| {
            let row = lines.next().unwrap();
            row.strip_prefix(&format!("end,{i},"))
                .unwrap()
                .split(',')
                .map(|x| x.parse().unwrap())
                .collect::<Vec<f64>>()
                .try_into()
                .unwrap()
        })
        .collect();
    assert!(lines.next().unwrap().starts_with("quality,"));
    assert_eq!(lines.next().unwrap(), format!("terminal,{n},256,rest,true"));
    rows
}

fn export(rows: &[[f64; 7]], n: usize) -> String {
    let mut data = String::from("n,i,j,k,fx,fy,fz\n");
    for (i, row) in rows.iter().enumerate() {
        data.push_str(&format!(
            "{n},{},{},{},{:e},{:e},{:e}\n",
            i % n,
            i / n % n,
            i / n / n,
            row[4],
            row[5],
            row[6]
        ));
    }
    data
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    println!("id,n,kind,axis,index,u,v,w,p");
    for (id, amp) in [(39, 0.05), (41, 0.12)] {
        let dir = root.join(format!("results/P2-SIM-{id:03}"));
        let raw = fs::read_to_string(dir.join("sim.csv")).unwrap();
        for n in [4_usize, 8, 16] {
            let rows = extract(&raw, n, amp);
            exercise(&grid(n), &rows);
            let input = export(&rows, n);
            let mut other = rows.clone();
            for row in &mut other {
                row[..4].fill(f64::NAN);
            }
            assert_eq!(input, export(&other, n));
            let dst = dir.join(format!("force-{n}.csv"));
            if dst.exists() {
                assert_eq!(fs::read_to_string(dst).unwrap(), input);
            } else {
                fs::write(dst, input).unwrap();
            }
            let emit = |kind: &str, axis: &str, j: usize, v: [f64; 4]| {
                println!(
                    "P2-SIM-{id:03},{n},{kind},{axis},{j},{:e},{:e},{:e},{:e}",
                    v[0], v[1], v[2], v[3]
                );
            };
            for (kind, sign) in [("min", -1.), ("max", 1.)] {
                let extremum = std::array::from_fn(|k| {
                    sign * rows
                        .iter()
                        .map(|v| sign * v[k])
                        .fold(f64::NEG_INFINITY, f64::max)
                });
                emit(kind, "all", 0, extremum);
            }
            for j in 0..n {
                let layer = &rows[j * n * n..(j + 1) * n * n];
                let rms = std::array::from_fn(|k| {
                    (layer.iter().map(|v| v[k].powi(2)).sum::<f64>() / (n * n) as f64).sqrt()
                });
                emit("layer_rms", "z", j, rms);
                let line = rows[j + n * (n / 2 + n * (n / 2))];
                emit("profile", "x", j, [line[0], line[1], line[2], line[3]]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_defects_and_gauge() {
        exercise(&grid(4), &[[0.; 7]; 64]);
    }
    #[test]
    fn volume_preserving_swap_cannot_hide_wrong_weights() {
        let mut m = grid(4);
        m.volume[32] = 0.;
        m.volume[33] *= 2.;
        assert_eq!(check(&m, &[[0.; 7]; 64]), Err(Defect::Weight));
    }
    #[test]
    fn inputs_do_not_contain_endpoint_fields() {
        let a = [1., 2., 3., 4., 5., 6., 7.];
        assert_eq!(export(&[a], 1), "n,i,j,k,fx,fy,fz\n1,0,0,0,5e0,6e0,7e0\n");
    }
}
