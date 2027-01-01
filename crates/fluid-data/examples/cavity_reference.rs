//! Oueslati 等 (2011), 4.1 节表 1 的作者计算行。见 research/CAVITY_REFERENCE.md。
use fluid_data::{
    D16, SteadyRe,
    cavity_fields::{Sample, analyse},
};
use std::io::{self, Error, ErrorKind};

#[path = "cavity_reference/mac.rs"]
mod mac;

type Point = (f64, f64); // 坐标、速度
const REFERENCE: [(u32, [Point; 2]); 3] = [
    (100, [(0.47702, -0.21361), (0.81026, -0.24971)]),
    (400, [(0.22433, -0.22979), (0.87127, -0.37685)]),
    (1000, [(0.12162, -0.27447), (0.90410, -0.42946)]),
];

fn invalid() -> Error {
    Error::new(ErrorKind::InvalidData, "无法可靠定位中心线极小值")
}

fn minima(line: &[Sample], value: fn(&Sample) -> f64) -> io::Result<[Point; 2]> {
    if line.len() < 3
        || line
            .iter()
            .any(|s| !s.coordinate.is_finite() || !value(s).is_finite())
        || line.windows(2).any(|w| w[0].coordinate >= w[1].coordinate)
    {
        return Err(invalid());
    }
    let (i, center) = line
        .iter()
        .enumerate()
        .min_by(|a, b| value(a.1).total_cmp(&value(b.1)))
        .ok_or_else(invalid)?;
    let (x, y) = (center.coordinate, value(center));
    if i == 0 || i + 1 == line.len() || line.iter().filter(|s| value(s) == y).count() != 1 {
        return Err(invalid());
    }
    // 相对中心坐标 a < 0 < b。抛物线是 y + slope*t + curve*t²。
    let a = line[i - 1].coordinate - x;
    let b = line[i + 1].coordinate - x;
    let left = value(&line[i - 1]);
    let right = value(&line[i + 1]);
    let dl = (left - y) / a;
    let dr = (right - y) / b;
    let curve = (dr - dl) / (b - a);
    let slope = dl - a * curve;
    let t = -slope / (2. * curve);
    let v = y + t * (slope + curve * t);
    let check = left * t * (t - b) / (a * (a - b))
        + y * (t - a) * (t - b) / (a * b)
        + right * t * (t - a) / (b * (b - a));
    if ![curve, t, x + t, v, check].iter().all(|s| s.is_finite())
        || curve <= 0.
        || !(a..=b).contains(&t)
        || (v - check).abs() > 1e-12
        || v > y + 1e-12
    {
        return Err(invalid());
    }
    Ok([(x, y), (x + t, v)])
}

fn report(values: [f64; 4], reference: f64) -> String {
    let lo = values.into_iter().fold(f64::INFINITY, f64::min);
    let hi = values.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let gap = lo > reference + 0.000005 || hi < reference - 0.000005;
    format!(
        "{reference},{},{},{lo},{hi},{gap}",
        values[0],
        values[0] - reference
    )
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {}
        [mode] if mode == "--d16-edge" => return mac::refinement::edge::single(),
        [mode, path] if mode == "--edge-pair" => return mac::refinement::edge::pair(path.as_ref()),
        [mode, path] if mode == "--mac" => return mac::read(path.as_ref()),
        [mode, path] if mode == "--match" => return mac::refinement::paired(path.as_ref()),
        [mode, dirs @ ..] if mode == "--refine" && dirs.len() == 5 => {
            return mac::refinement::series(dirs);
        }
        _ => {
            return Err(Error::other(
                "只接受 --d16-edge、--edge-pair 文件、--mac 文件、--match 文件、--refine 五个网格目录或无参数",
            ));
        }
    }
    let file = D16::open()?;
    let mut rows = Vec::new();
    for (re, refs) in REFERENCE {
        let field = analyse(&file.read_case(SteadyRe::new(re).ok_or_else(invalid)?)?)?;
        for ((axis, line), (x, y)) in ["u(y)", "v(x)"].into_iter().zip(&field.profiles).zip(refs) {
            let [a, b] = minima(line, |s| s.linear)?;
            let [c, d] = minima(line, |s| s.cubic)?;
            let pts = [a, b, c, d];
            for (quantity, data) in [
                ("speed_component", report(pts.map(|p| p.1), y)),
                ("location", report(pts.map(|p| p.0), x)),
            ] {
                rows.push(format!("{re},{axis},{quantity},{data}"));
            }
        }
    }
    println!("re,profile,quantity,printed,linear_sample,delta,min,max,separated");
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(x: f64) -> Sample {
        Sample {
            coordinate: x,
            linear: (x - 0.43).powi(2) - 2.,
            cubic: 0.,
        }
    }
    #[test]
    fn nonuniform_quadratic_and_invalid_stencils() {
        let line = [0.1, 0.4, 0.67, 0.97].map(sample);
        let [observed, (x, y)] = minima(&line, |s| s.linear).unwrap();
        assert_eq!(observed.0, 0.4);
        assert!((x - 0.43).abs() < 1e-14 && (y + 2.).abs() < 1e-14);
        assert!(minima(&line, |s| s.cubic).is_err());
        for xs in [
            [0.1, 0.2, 0.3],
            [0.7, 0.8, 0.9],
            [0.2, 0.4, 0.4],
            [0.7, 0.4, 0.1],
            [0.2, 0.4, f64::NAN],
        ] {
            assert!(minima(&xs.map(sample), |s| s.linear).is_err());
        }
    }
    #[test]
    fn rounding_touching_and_strict_gaps() {
        assert!(report([0.000005; 4], 0.).ends_with(",false"));
        assert!(report([-0.000006; 4], 0.).ends_with(",true"));
        assert!(report([-0.1, 0.02, 0.03, 0.01], 0.).ends_with(",false"));
    }
}
