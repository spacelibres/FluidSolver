//! 已见 D02 十例的速度支撑。只对固定中心、共用尺度的网格族作判别。
use super::{N, Point, UNIT, cross, invalid, io, minus, vertices};
use crate::flowbench::{Coverage, Fields, Prefixes, ROOT, check_regimes};
use std::{cmp::Ordering, path::Path};

const U: i128 = 1 << 28;
const _: () = assert!(UNIT % U == 0 && N == 128);

#[derive(Debug, Copy, Clone)]
struct Ratio(i128, i128);

impl Ratio {
    // |a|∞ ≤ U/2，|e|∞ ≤ U，|p|∞ ≤ 128。分子绝对值 ≤ 256 U²，
    // 分母 ≤ U²，交叉相乘 ≤ 2^120。只在本模块内构造。
    fn cmp(self, other: Self) -> Ordering {
        (self.0 * other.1).cmp(&(other.0 * self.1))
    }

    fn max(self, other: Self) -> Self {
        if self.cmp(other).is_lt() { other } else { self }
    }
}

fn points() -> io::Result<Vec<Point>> {
    let (edges, _) = vertices(true, false)?;
    let factor = UNIT / U;
    edges
        .iter()
        .map(|e| {
            if e.a.iter().any(|v| v.abs() > UNIT / 2 || v % factor != 0) {
                return Err(invalid("顶点不能精确缩放"));
            }
            Ok(e.a.map(|v| v / factor))
        })
        .collect()
}

fn sides(v: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    v.iter().copied().zip(v.iter().copied().cycle().skip(1))
}

fn limit(v: &[Point], p: Point) -> io::Result<Ratio> {
    let mut t = Ratio(0, 1);
    for (a, b) in sides(v) {
        let e = minus(b, a);
        let den = cross(a, e);
        if den <= 0 {
            return Err(invalid("原点不在所有有向边内侧"));
        }
        // cross(e, U p - d a) ≥ 0
        t = t.max(Ratio(-U * cross(e, p), den));
    }
    Ok(t)
}

// 独立射线计数，比较 p/d 与各线段。Less 为内部，Equal 为触界。
fn ray(v: &[Point], p: Point, d: i128) -> Ordering {
    let [x, y] = p.map(|q| q * U);
    let mut inside = false;
    for (a, b) in sides(v) {
        let [x0, y0] = a.map(|q| q * d);
        let [x1, y1] = b.map(|q| q * d);
        let lhs = (x - x0) * (y1 - y0);
        let rhs = (y - y0) * (x1 - x0);
        if lhs == rhs
            && (x0.min(x1)..=x0.max(x1)).contains(&x)
            && (y0.min(y1)..=y0.max(y1)).contains(&y)
        {
            return Ordering::Equal;
        }
        if (y0 > y) != (y1 > y) && (lhs < rhs) == (y1 > y0) {
            inside = !inside;
        }
    }
    if inside {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

fn offset(i: usize) -> i128 {
    2 * i as i128 - 127
}

struct Column {
    threshold: Ratio,
    corners: usize,
}

fn columns() -> io::Result<Vec<Column>> {
    let v = points()?;
    let mut out = Vec::with_capacity(N * N);
    for a in 0..N {
        for b in 0..N {
            let p = [offset(a), offset(b)];
            let threshold = limit(&v, p)?;
            for d in [127, 128] {
                if threshold.cmp(Ratio(d, 1)) != ray(&v, p, d) {
                    return Err(invalid("射线与半平面判别冲突"));
                }
            }
            let mut corners = 0;
            for x in [-1, 1] {
                for y in [-1, 1] {
                    corners += usize::from(!ray(&v, [p[0] + x, p[1] + y], 128).is_gt());
                }
            }
            out.push(Column { threshold, corners });
        }
    }
    Ok(out)
}

#[derive(Default, Debug)]
pub struct Errors {
    pub moving_inside: usize,
    pub still_outside: usize,
}
impl Errors {
    fn add(&mut self, inside: bool, still: bool) {
        self.moving_inside += usize::from(inside && !still);
        self.still_outside += usize::from(!inside && still);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Witness {
    threshold: Ratio,
    pub index: usize,
}
impl Witness {
    pub fn fraction(&self) -> (i128, i128) {
        let Ratio(mut a, mut b) = self.threshold;
        while b != 0 {
            (a, b) = (b, a % b);
        }
        (self.threshold.0 / a, self.threshold.1 / a)
    }
}

#[derive(Debug)]
pub struct Report {
    pub re: u16,
    pub wall_still: usize,
    pub still: usize,
    pub sdf_disagreements: usize,
    pub touches: [usize; 2],
    /// 端点、中心、八角全在内、至少一角在内。
    pub errors: [Errors; 4],
    pub low: Witness,
    pub high: Witness,
    pub band: usize,
    pub speed: [f64; 3],
}
impl Report {
    pub fn compatible(&self) -> bool {
        self.low.threshold.cmp(self.high.threshold).is_lt()
    }
}

fn wall(i: usize) -> bool {
    [i / (N * N), i / N % N, i % N]
        .iter()
        .any(|&j| j == 0 || j == N - 1)
}

fn audit(cols: &[Column], f: &Fields) -> io::Result<Report> {
    let mut low: Option<Witness> = None;
    let mut high: Option<Witness> = None;
    let mut errors: [Errors; 4] = Default::default();
    let mut touches = [0; 2];
    let (mut wall_still, mut still, mut sdf_disagreements, mut band) = (0, 0, 0, 0);
    let (mut min, mut max, mut sum) = (f64::INFINITY, 0.0_f64, 0.);
    for (i, &sdf) in f[0].iter().enumerate() {
        let v = [f[2][i], f[3][i], f[4][i]];
        let zero = v == [0.; 3];
        if wall(i) {
            wall_still += usize::from(zero);
            continue;
        }
        still += usize::from(zero);
        sdf_disagreements += usize::from(zero != (sdf < 0.));
        let col = &cols[i / N];
        let z = offset(i % N);
        let threshold = col.threshold.max(Ratio(2 * z.abs(), 1));
        let w = Witness {
            threshold,
            index: i,
        };
        if zero {
            if low.is_none_or(|l| threshold.cmp(l.threshold).is_gt()) {
                low = Some(w);
            }
        } else if high.is_none_or(|h| threshold.cmp(h.threshold).is_lt()) {
            high = Some(w);
        }
        let mut inside = [false; 2];
        for (k, d) in [127, 128].into_iter().enumerate() {
            let test = threshold.cmp(Ratio(d, 1));
            let direct = col.threshold.cmp(Ratio(d, 1)).max((2 * z.abs()).cmp(&d));
            if test != direct {
                return Err(invalid("端面判别冲突"));
            }
            touches[k] += usize::from(test.is_eq());
            inside[k] = !test.is_gt();
            errors[k].add(inside[k], zero);
        }
        let count = col.corners * [z - 1, z + 1].into_iter().filter(|q| q.abs() <= 64).count();
        errors[2].add(count == 8, zero);
        errors[3].add(count > 0, zero);
        if inside[0] != inside[1] {
            let sq = v.into_iter().map(|x| f64::from(x).powi(2)).sum::<f64>();
            min = min.min(sq);
            max = max.max(sq);
            sum += sq;
            band += 1;
        }
    }
    if band == 0 {
        return Err(invalid("两种预测无差异带"));
    }
    Ok(Report {
        re: f[1][0] as u16,
        wall_still,
        still,
        sdf_disagreements,
        touches,
        errors,
        low: low.ok_or_else(|| invalid("无静止点"))?,
        high: high.ok_or_else(|| invalid("无运动点"))?,
        band,
        speed: [min.sqrt(), max.sqrt(), (sum / band as f64).sqrt()],
    })
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    let cols = columns()?;
    let mut reader = Prefixes::open(&root.join(ROOT), Coverage::FirstGroup)?;
    let mut first = None;
    let mut rows = Vec::new();
    let mut regimes = Vec::new();
    for _ in 0..10 {
        let f = reader.next_case()?;
        let original = first.get_or_insert_with(|| f[0].clone());
        let re = f[1][0];
        if f.iter().any(|x| x.len() != N.pow(3))
            || re.fract() != 0.
            || f[1].iter().any(|&x| x != re)
            || f[0]
                .iter()
                .zip(original.iter())
                .any(|(x, y)| x.to_bits() != y.to_bits())
        {
            return Err(invalid("D02 工况或几何不符"));
        }
        regimes.push(re);
        rows.push(audit(&cols, &f)?);
    }
    check_regimes(&regimes)?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_and_threshold_agree_on_edges_and_vertices() {
        let v = [
            [-U / 2, -U / 2],
            [U / 2, -U / 2],
            [U / 2, U / 2],
            [-U / 2, U / 2],
        ];
        for (p, want) in [
            ([0, 0], Ordering::Less),
            ([1, 0], Ordering::Equal),
            ([-1, -1], Ordering::Equal),
            ([2, 1], Ordering::Greater),
            ([0, -1], Ordering::Equal),
        ] {
            assert_eq!(ray(&v, p, 2), want);
            assert_eq!(limit(&v, p).unwrap().cmp(Ratio(2, 1)), want);
        }
        assert!(limit(&[v[0], v[3], v[2], v[1]], [0, 0]).is_err());
        assert_eq!(columns().unwrap().len(), N * N);
    }

    #[test]
    fn ties_are_incompatible_and_error_directions_are_distinct() {
        let mut e = Errors::default();
        for (x, y) in [(false, true), (true, false), (true, false), (true, true)] {
            e.add(x, y);
        }
        assert_eq!((e.moving_inside, e.still_outside), (2, 1));
        let lo = Witness {
            threshold: Ratio(12, 6),
            index: 0,
        };
        assert_eq!(lo.fraction(), (2, 1));
        assert!(!lo.threshold.cmp(Ratio(4, 2)).is_lt());
        assert!(!lo.threshold.cmp(Ratio(1, 1)).is_lt());
        assert!(wall(127 * N * N + N + 1) && wall(N * N + N) && !wall(N * N + N + 1));
    }
}
