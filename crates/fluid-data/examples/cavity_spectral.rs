//! 只解析已锁定的外部转录数字。坐标、条件与限制见 research/CAVITY_SPECTRAL.md。
use fluid_data::{
    D16, SteadyRe,
    cavity_fields::{Sample, analyse},
    flowbench::scale::balance::Interval,
};
use sha2::{Digest, Sha256};
use std::{fs, io};

const DIGEST: &str = "25809f7b301dc0ea77013a14fe8d644c2e5ae6b061b37f16740d06ae73e8e57a";
const INPUT: &str = "tmp/p2/spectral/validations.py";
type Line = [(f64, f64); 17];

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "转录、参考系或剖面核查失败")
}

fn reference(bytes: &[u8]) -> io::Result<[Line; 2]> {
    if format!("{:x}", Sha256::digest(bytes)) != DIGEST {
        return Err(invalid());
    }
    let src = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let row = |num: usize| -> io::Result<[f64; 17]> {
        let (_, tail) = src
            .lines()
            .nth(num - 1)
            .and_then(|l| l.split_once('['))
            .ok_or_else(invalid)?;
        let (data, _) = tail.split_once(']').ok_or_else(invalid)?;
        data.split(',')
            .map(|x| x.trim().parse().map_err(|_| invalid()))
            .collect::<io::Result<Vec<_>>>()?
            .try_into()
            .map_err(|_| invalid())
    };
    mapped(row(1024)?, row(1035)?, row(1044)?, row(1055)?)
}

fn mapped(x: [f64; 17], v: [f64; 17], y: [f64; 17], u: [f64; 17]) -> io::Result<[Line; 2]> {
    // 取括号内原始顺序。表 5 的 X 从正到负，投到 y 时已变成递增。
    let lines: [Line; 2] = [
        std::array::from_fn(|i| (0.5 - x[i], v[i])),
        std::array::from_fn(|i| (0.5 + y[i], -u[i])),
    ];
    for (line, end) in lines.iter().zip([1., 0.]) {
        if line[0] != (0., 0.)
            || line[16] != (1., end)
            || line.iter().any(|(p, v)| !p.is_finite() || !v.is_finite())
            || line.windows(2).any(|w| w[0].0 >= w[1].0)
        {
            return Err(invalid());
        }
    }
    Ok(lines)
}

fn exact(x: f64) -> Interval {
    Interval { lo: x, hi: x }
}
fn around(x: f64, r: f64) -> Interval {
    // 先包围十进制转浮点及平移的舍入，再加表值扰动。这里 |x| ≤ 1。
    let margin = r.next_up() + 4. * f64::EPSILON;
    exact(x)
        + Interval {
            lo: -margin,
            hi: margin,
        }
}

fn reciprocal(width: Interval) -> io::Result<Interval> {
    if width.lo <= 0. || !width.hi.is_finite() || width.lo > width.hi {
        return Err(invalid());
    }
    let r = Interval {
        lo: (1. / width.hi).next_down(),
        hi: (1. / width.lo).next_up(),
    };
    if !r.hi.is_finite() || r.lo <= 0. {
        return Err(invalid());
    }
    Ok(r)
}

type Value = fn(&Sample) -> f64;

// 独立地用拉格朗日权重算名义值。另用区间差商核对并包围一整段。
fn polynomial(s: &[Sample], get: Value, target: Interval, at: f64) -> io::Result<(f64, Interval)> {
    let mut dd = [Interval::default(); 4];
    let mut direct = 0.;
    for (i, p) in s.iter().enumerate() {
        dd[i] = exact(get(p));
        let mut term = get(p);
        for (j, q) in s.iter().enumerate() {
            if i != j {
                term *= (at - q.coordinate) / (p.coordinate - q.coordinate);
            }
        }
        direct += term;
    }
    for k in 1..s.len() {
        for j in (k..s.len()).rev() {
            let width = exact(s[j].coordinate) - exact(s[j - k].coordinate);
            dd[j] = (dd[j] - dd[j - 1]) * reciprocal(width)?;
        }
    }
    let eval = |x: Interval| {
        (0..s.len() - 1).rev().fold(dd[s.len() - 1], |y, i| {
            dd[i] + (x - exact(s[i].coordinate)) * y
        })
    };
    let check = eval(exact(at));
    let bounds = eval(target);
    if !direct.is_finite()
        || !check.lo.is_finite()
        || !check.hi.is_finite()
        || !bounds.lo.is_finite()
        || !bounds.hi.is_finite()
        || (check.lo - direct).abs().max((check.hi - direct).abs()) > 1e-12
    {
        return Err(invalid());
    }
    Ok((direct, bounds))
}

fn evaluate(
    line: &[Sample],
    x: f64,
    target: Interval,
    get: Value,
    n: usize,
) -> io::Result<(f64, Interval)> {
    if !matches!(n, 2 | 4)
        || line.len() < 4
        || !target.contains(x)
        || line
            .iter()
            .any(|p| !p.coordinate.is_finite() || !get(p).is_finite())
        || line.windows(2).any(|w| w[0].coordinate >= w[1].coordinate)
        || target.lo < line[0].coordinate
        || target.hi > line[line.len() - 1].coordinate
    {
        return Err(invalid());
    }
    let mut value = None;
    let mut hull = Interval {
        lo: f64::INFINITY,
        hi: f64::NEG_INFINITY,
    };
    for (j, p) in line.windows(2).enumerate() {
        let piece = Interval {
            lo: target.lo.max(p[0].coordinate),
            hi: target.hi.min(p[1].coordinate),
        };
        if piece.lo > piece.hi {
            continue;
        }
        let start = j.saturating_sub(n / 2 - 1).min(line.len() - n);
        let (nominal, bounds) = polynomial(
            &line[start..start + n],
            get,
            piece,
            x.clamp(piece.lo, piece.hi),
        )?;
        if piece.contains(x) {
            if let Some(previous) = value
                && f64::abs(previous - nominal) > 1e-12
            {
                return Err(invalid());
            }
            value = Some(nominal);
        }
        hull.lo = hull.lo.min(bounds.lo);
        hull.hi = hull.hi.max(bounds.hi);
    }
    Ok((value.ok_or_else(invalid)?, hull))
}

fn classify(d: Interval, r: Interval) -> io::Result<&'static str> {
    let energy = (d - r) * (d + r);
    if !energy.lo.is_finite() || !energy.hi.is_finite() || energy.lo > energy.hi {
        return Err(invalid());
    }
    Ok(if energy.lo > 0. {
        "larger"
    } else if energy.hi < 0. {
        "smaller"
    } else {
        "open"
    })
}

fn main() -> io::Result<()> {
    let input = reference(&fs::read(INPUT)?)?;
    let case = D16::open()?.read_case(SteadyRe::new(1000).ok_or_else(invalid)?)?;
    let profiles = analyse(&case)?.profiles;
    let methods: [(Value, usize); 4] = [
        (|s| s.linear, 2),
        (|s| s.linear, 4),
        (|s| s.cubic, 2),
        (|s| s.cubic, 4),
    ];
    println!("axis,index,x,r,ll,lc,cl,cc,lo,hi,magnitude");
    for ((axis, line), table) in ["u", "v"].iter().zip(&profiles).zip(input) {
        let mut sum = [0.; 4];
        let mut peak = [0f64; 4];
        for (index, &(x, r)) in table.iter().enumerate().take(16).skip(1) {
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            let mut sample = [0.; 4];
            for (v, (get, n)) in sample.iter_mut().zip(methods) {
                let (d, b) = evaluate(line, x, around(x, 0.0001), get, n)?;
                *v = d;
                lo = lo.min(b.lo);
                hi = hi.max(b.hi);
            }
            for (j, d) in sample.iter().enumerate() {
                sum[j] += (d - r).powi(2);
                peak[j] = peak[j].max((d - r).abs());
            }
            let [ll, lc, cl, cc] = sample;
            let label = classify(Interval { lo, hi }, around(r, 0.00001))?;
            println!("{axis},{index},{x},{r},{ll},{lc},{cl},{cc},{lo},{hi},{label}");
        }
        eprintln!(
            "{axis} rms {:?} peak {peak:?}",
            sum.map(|s| (s / 15.).sqrt())
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_signs_and_rejection() {
        let y = std::array::from_fn(|i| i as f64 / 16. - 0.5);
        let x = y.map(|a| -a);
        let v = y.map(|a| a + 0.5);
        let u = y.map(|a| 0.25 - a * a);
        let [a, b] = mapped(x, v, y, u).unwrap();
        assert_eq!(a[4], (0.25, 0.25));
        assert_eq!(b[8], (0.5, -0.25));
        assert!(mapped(x, u, y, v).is_err());
        let mut wrong = x;
        wrong[2] = 0.6;
        assert!(mapped(wrong, v, y, u).is_err());
        assert!(reference(b"new revision").is_err());
    }
    #[test]
    fn nonuniform_piecewise_and_no_extrapolation() {
        let f = |x: f64| x * x * x - 2. * x + 1.;
        let mut s = [0., 0.13, 0.4, 0.5, 0.76, 1.].map(|x| Sample {
            coordinate: x,
            linear: 1. + x,
            cubic: f(x),
        });
        for x in [0.01, 0.4, 0.5, 0.99] {
            let r = around(x, 0.001);
            let (v, b) = evaluate(&s, x, r, |s| s.cubic, 4).unwrap();
            assert!((v - f(x)).abs() < 1e-13);
            for h in [-0.001, -0.0005, 0., 0.0005, 0.001] {
                assert!(b.contains(f(x + h)));
            }
            assert!(
                evaluate(&s, x, r, |s| s.linear, 2)
                    .unwrap()
                    .1
                    .contains(x + 1.)
            );
        }
        assert!(evaluate(&s, 0., around(0., 0.001), |s| s.linear, 4).is_err());
        s[2].coordinate = s[1].coordinate;
        assert!(evaluate(&s, 0.3, exact(0.3), |s| s.linear, 2).is_err());
    }
    #[test]
    fn both_signs_and_zero_overlap() {
        for t in [-1., 1.] {
            assert_eq!(classify(around(t, 0.1), exact(-1.)).unwrap(), "open");
            assert_eq!(classify(around(t, 0.1), exact(0.5)).unwrap(), "larger");
            assert_eq!(classify(around(t, 0.1), exact(-2.)).unwrap(), "smaller");
        }
        assert!(classify(exact(f64::NAN), exact(0.)).is_err());
        assert!(reciprocal(around(0., 1.)).is_err());
    }
}
