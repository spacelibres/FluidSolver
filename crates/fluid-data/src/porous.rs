//! D03 周期点云校准。只读固定的六个成员，不从压力或密度推断新量。
use crate::invalid;
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap},
    io::{self, Read},
    path::Path,
};

type P = [f64; 3];
const TOL: f64 = 1e-6;
const CASES: [(&str, &str, usize); 6] = [
    (
        "rawData/convergence/r0-062_hmin0-02_nj25_velProfile_0000220001.csv",
        "cb987d59ae41832a52da48edfef95c6ad35f1d9638e3980797d39bac4af456d8",
        24630,
    ),
    (
        "macm/rawData/convergence/radius0_062h0_02.csv.gz",
        "ea7e24f5c0546f8a24f6fc046f2e0150db434d15a6a1607eab2a62657fa14e6e",
        25032,
    ),
    (
        "rawData/convergence/r0-062_hmin0-014_nj25_velProfile_0000450001.csv",
        "0fcae8626baaba3a50da8e2d8840449a924d2908a6a38bb778c8895dc589b7c3",
        70641,
    ),
    (
        "macm/rawData/convergence/radius0_062h0_014.csv.gz",
        "16286804d4d081c50bf671ea5f4de8fc12ba606b78e1828a7e8612f4b5b60604",
        71710,
    ),
    (
        "rawData/convergence/r0-062_hmin0-01_nj25_velProfile_0000870001.csv",
        "713d5e59921f5db7a2c1759eb8d39f9cd34685b52c41c4a37d82c0356b96181c",
        191802,
    ),
    (
        "macm/rawData/convergence/radius0_062h0_01.csv.gz",
        "63ff4642c4dd98daccbf3a8b36833bd50a755bcb43cc609dc6b5417c4cf1b47f",
        191798,
    ),
];
#[derive(Clone, Copy, Debug)]
struct Node {
    p: P,
    u: f64,
    wall: bool,
    residual: f64,
}

fn node(row: &[f64]) -> io::Result<Node> {
    if row.iter().any(|v| !v.is_finite()) || row[..3].iter().any(|v| !(0.0..=1.).contains(v)) {
        return Err(invalid("点云非有限或越界"));
    }
    let p = [row[0], row[1], row[2]].map(|x| if x == 1. || x == 0. { 0. } else { x });
    let gap = p.iter().map(|x| (x - 0.5).powi(2)).sum::<f64>().sqrt() - 0.062;
    let wall = gap.abs() <= TOL;
    if gap < -TOL {
        return Err(invalid(format!("球内点，距离差 {gap}")));
    }
    Ok(Node {
        p,
        u: row[3],
        wall,
        residual: if wall {
            row[3..6].iter().map(|x| x.abs()).fold(0., f64::max)
        } else {
            0.
        },
    })
}
fn load(root: &Path, (path, hash, count): (&str, &str, usize)) -> io::Result<Vec<Node>> {
    let mut raw = Vec::new();
    std::fs::File::open(root.join(path))?
        .take(32_000_001)
        .read_to_end(&mut raw)?;
    if raw.len() > 32_000_000 || format!("{:x}", Sha256::digest(&raw)) != hash {
        return Err(invalid("点云摘要不符"));
    }
    let gzip = path.ends_with(".gz");
    let bytes = if gzip {
        let mut bytes = Vec::new();
        GzDecoder::new(&raw[..])
            .take(48_000_001)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 48_000_000 {
            return Err(invalid("点云过大"));
        }
        bytes
    } else {
        raw
    };
    let mut lines = std::str::from_utf8(&bytes).map_err(invalid)?.lines();
    if gzip && lines.next() != Some(format!("# {count} (x, y, z, v_x, v_y, v_z, p)").as_str()) {
        return Err(invalid("MACM 头异常"));
    }
    let mut nodes = Vec::with_capacity(count);
    let mut columns = Vec::with_capacity(8);
    for line in lines {
        columns.clear();
        if gzip {
            for token in line.split_whitespace() {
                columns.push(token.parse::<f64>().map_err(invalid)?);
            }
        } else {
            for token in line.split(',') {
                columns.push(token.trim().parse::<f64>().map_err(invalid)?);
            }
        }
        if columns.len() != if gzip { 7 } else { 8 } {
            return Err(invalid("点云列数"));
        }
        nodes.push(node(&columns)?);
    }
    nodes.sort_unstable_by(|a, b| {
        a.p[0]
            .total_cmp(&b.p[0])
            .then_with(|| a.p[1].total_cmp(&b.p[1]))
            .then_with(|| a.p[2].total_cmp(&b.p[2]))
    });
    if nodes.len() != count
        || nodes.windows(2).any(|w| w[0].p == w[1].p)
        || !nodes.iter().any(|n| n.wall)
    {
        return Err(invalid("行数、周期重复或球面带异常"));
    }
    Ok(nodes)
}

fn distance(a: P, b: P) -> f64 {
    let mut sum = 0.;
    for i in 0..3 {
        let t = (a[i] - b[i]).abs();
        let d = t.min(1. - t);
        sum += d * d;
    }
    sum
}

fn key(p: P, n: i32) -> [i32; 3] {
    p.map(|x| (x * n as f64).floor() as i32)
}
fn neighbors([x, y, z]: [i32; 3], n: i32) -> impl Iterator<Item = [i32; 3]> {
    (x - 1..=x + 1).flat_map(move |a| {
        (y - 1..=y + 1)
            .flat_map(move |b| (z - 1..=z + 1).map(move |c| [a, b, c].map(|v| v.rem_euclid(n))))
    })
}

fn matches(a: &[Node], b: &[Node]) -> io::Result<[usize; 2]> {
    const N: i32 = 1 << 19; // 每桶边长大于阈值，跨缝也只须检查相邻桶。
    let mut bins = HashMap::<_, Vec<_>>::new();
    for (i, v) in b.iter().enumerate() {
        bins.entry(key(v.p, N)).or_default().push(i);
    }
    let mut used = BTreeSet::new();
    let mut result = [0; 2];
    for v in a {
        let mut found = false;
        for k in neighbors(key(v.p, N), N) {
            let Some(ids) = bins.get(&k) else { continue };
            for &j in ids {
                if distance(v.p, b[j].p) <= TOL * TOL {
                    if found || !used.insert(j) || b[j].wall != v.wall {
                        return Err(invalid("匹配非一对一或跨分层"));
                    }
                    found = true;
                    result[usize::from(v.wall)] += 1;
                }
            }
        }
    }
    Ok(result)
}

struct Cloud<'a> {
    nodes: &'a [Node],
    n: i32,
    bins: Vec<Vec<usize>>,
}
fn slot([x, y, z]: [i32; 3], n: i32) -> usize {
    ((x * n + y) * n + z) as usize
}
type Near = [(f64, usize); 8];
fn update(best: &mut Near, pair: (f64, usize)) {
    if pair >= best[7] {
        return;
    }
    let mut i = 7;
    while i > 0 && pair < best[i - 1] {
        best[i] = best[i - 1];
        i -= 1;
    }
    best[i] = pair;
}

impl<'a> Cloud<'a> {
    fn new(nodes: &'a [Node], n: i32) -> Self {
        let mut bins = vec![Vec::new(); n.pow(3) as usize];
        for (i, v) in nodes.iter().enumerate() {
            bins[slot(key(v.p, n), n)].push(i);
        }
        Self { nodes, n, bins }
    }
    fn exhaustive(&self, p: P) -> Near {
        let mut best = [(f64::INFINITY, 0); 8];
        for (j, v) in self.nodes.iter().enumerate() {
            update(&mut best, (distance(p, v.p), j));
        }
        best
    }
    fn near(&self, p: P) -> Near {
        let mut best = [(f64::INFINITY, 0); 8];
        for k in neighbors(key(p, self.n), self.n) {
            for &j in &self.bins[slot(k, self.n)] {
                update(&mut best, (distance(p, self.nodes[j].p), j));
            }
        }
        // 邻域外任一点至少相距一桶宽。不能严格排除并列时退回全表。
        if best[7].0 >= (1. / self.n as f64).powi(2) * (1. - 1e-12) {
            return self.exhaustive(p);
        }
        best
    }
    fn interpolate(&self, near: Near) -> [f64; 2] {
        let nearest = self.nodes[near[0].1].u;
        if near[0].0 == 0. {
            return [nearest; 2];
        }
        let mut weighted = 0.;
        let mut total = 0.;
        for (d2, i) in near {
            let w = near[0].0 / d2;
            weighted += self.nodes[i].u * w;
            total += w;
        }
        [nearest, weighted / total]
    }
    fn planes(&self, n: usize) -> io::Result<[[f64; 5]; 2]> {
        let mut out = [[0.; 5]; 2];
        let mid = |i: usize| (i as f64 + 0.5) / n as f64;
        for k in 0..5 {
            for i in 0..n {
                for j in 0..n {
                    let p = [k as f64 / 5., mid(i), mid(j)];
                    let near = self.near(p);
                    if i == n / 2 && j == n / 4 && near != self.exhaustive(p) {
                        return Err(invalid("近邻不符"));
                    }
                    for (s, x) in out.iter_mut().zip(self.interpolate(near)) {
                        s[k] += x / (n * n) as f64;
                    }
                }
            }
        }
        if out.iter().flatten().any(|v| !v.is_finite()) {
            return Err(invalid("流量非有限"));
        }
        Ok(out)
    }
}

#[derive(Debug)]
pub struct Profile {
    pub points: usize,
    pub wall: usize,
    pub nonzero_wall: usize,
    pub max_wall: f64,
    pub location: P,
    pub negative: usize,
    pub zero: usize,
    pub range: [f64; 2],
    /// 顺序为 64² 最近点、64² 加权、128² 最近点、128² 加权。
    pub flux: [[f64; 5]; 4],
}
pub fn mean(x: [f64; 5]) -> f64 {
    x.iter().sum::<f64>() / 5.
}
fn bounds(x: impl Iterator<Item = f64>) -> [f64; 2] {
    x.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
        [a.min(v), b.max(v)]
    })
}
pub fn spread(x: &[f64]) -> f64 {
    let [a, b] = bounds(x.iter().copied());
    b - a
}
impl Profile {
    fn from_cloud(nodes: &[Node], n: i32) -> io::Result<Self> {
        let fluid = nodes.iter().filter(|v| !v.wall).map(|v| v.u);
        let peak = nodes
            .iter()
            .filter(|v| v.wall)
            .max_by(|a, b| a.residual.total_cmp(&b.residual))
            .ok_or_else(|| invalid("缺少壁面"))?;
        let cloud = Cloud::new(nodes, n);
        let [a, b] = cloud.planes(64)?;
        let [c, d] = cloud.planes(128)?;
        Ok(Self {
            points: nodes.len(),
            nonzero_wall: nodes.iter().filter(|v| v.residual > 0.).count(),
            max_wall: peak.residual,
            location: peak.p,
            wall: nodes.len() - fluid.clone().count(),
            negative: fluid.clone().filter(|&u| u < 0.).count(),
            zero: fluid.clone().filter(|&u| u == 0.).count(),
            range: bounds(fluid),
            flux: [a, b, c, d],
        })
    }
}

#[derive(Debug)]
pub struct Report {
    pub h: f64,
    pub common: [usize; 2],
    pub profiles: [Profile; 2],
    pub difference: [f64; 4],
    pub sensitivity: [f64; 2],
    pub stable: bool,
}

fn compare(a: [f64; 4], b: [f64; 4]) -> ([f64; 4], [f64; 2], bool) {
    let difference = std::array::from_fn(|i| a[i] - b[i]);
    let sensitivity = [spread(&a), spread(&b)];
    let limit = sensitivity[0].max(sensitivity[1]);
    let [lo, hi] = bounds(difference.iter().copied());
    (difference, sensitivity, lo > limit || hi < -limit)
}

/// root 是工作区根目录。差值始终取 MLBM 减 MACM。
pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    let base = root.join("datasets/porous/14979637");
    let mut reports = Vec::new();
    for ([left, right], (h, n)) in
        CASES
            .as_chunks::<2>()
            .0
            .iter()
            .zip([(0.020, 12), (0.014, 16), (0.010, 24)])
    {
        let a = load(&base, *left)?;
        let b = load(&base, *right)?;
        let common = matches(&a, &b)?;
        let profiles = [Profile::from_cloud(&a, n)?, Profile::from_cloud(&b, n)?];
        let (difference, sensitivity, stable) =
            compare(profiles[0].flux.map(mean), profiles[1].flux.map(mean));
        reports.push(Report {
            h,
            common,
            profiles,
            difference,
            sensitivity,
            stable,
        });
    }
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn point(x: f64) -> Node {
        Node {
            p: [x, 0., 0.],
            u: 2.,
            wall: false,
            residual: 0.,
        }
    }
    #[test]
    fn sphere_and_finite_columns() {
        let mut r = [0.562, 0.5, 0.5, 0., 0., 0., 0.];
        assert!(node(&r).unwrap().wall);
        r[4] = 1e-12;
        assert_eq!(node(&r).unwrap().residual, 1e-12);
        r[0] = 0.5;
        assert!(node(&r).is_err());
        r[0] = 1.;
        assert_eq!(node(&r).unwrap().p[0], 0.);
        r[6] = f64::NAN;
        assert!(node(&r).is_err());
    }
    #[test]
    fn unique_in_both_directions() {
        let a = [point(0.)];
        let b = [point(1. - TOL / 2.), point(TOL / 4.)];
        assert_eq!(matches(&a, &b[..1]).unwrap(), [1, 0]);
        assert!(matches(&a, &b).is_err());
        assert!(matches(&b, &a).is_err());
        assert!(matches(&a, &[Node { wall: true, ..a[0] }]).is_err());
    }
    #[test]
    fn periodic_constant_and_ties() {
        let mut nodes = (0..16)
            .map(|i| point((2 * i + 1) as f64 / 32.))
            .collect::<Vec<_>>();
        let c = Cloud::new(&nodes, 4);
        assert_eq!(
            c.planes(4)
                .unwrap()
                .map(|x| x.map(|y| (y - 2.).abs() < 1e-14)),
            [[true; 5]; 2]
        );
        nodes[0].u = 7.;
        let c = Cloud::new(&nodes, 4);
        assert_eq!(c.interpolate(c.near(nodes[0].p)), [7.; 2]);
        assert_eq!(c.near([0.; 3]).map(|x| x.1), [0, 15, 1, 14, 2, 13, 3, 12]);
        assert_eq!(c.interpolate(c.near([0.; 3]))[0], 7.);
        let sparse = Cloud::new(&nodes, 24);
        assert_eq!(sparse.near([0.; 3]), c.near([0.; 3]));
    }
    #[test]
    fn compare_to_sorted_periodic_images() {
        let nodes = (0..256)
            .map(|i| Node {
                p: [1, 13, 73].map(|m| ((i * m) % 256) as f64 / 256.),
                ..point(0.)
            })
            .collect::<Vec<_>>();
        let c = Cloud::new(&nodes, 4);
        for p in [[0.; 3], [0.125, 0.875, 0.5], [0.875, 0.25, 0.125]] {
            let mut all = nodes
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let d2 = p
                        .into_iter()
                        .zip(v.p)
                        .map(|(a, b)| {
                            [-1., 0., 1.]
                                .into_iter()
                                .map(|k| (a - b + k).powi(2))
                                .fold(f64::INFINITY, f64::min)
                        })
                        .sum::<f64>();
                    (d2, i)
                })
                .collect::<Vec<_>>();
            all.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert_eq!(c.near(p), all[..8]);
        }
    }
    #[test]
    fn order_requires_strict_margin() {
        assert!(compare([1.; 4], [2.; 4]).2);
        assert!(compare([2.; 4], [1.; 4]).2);
        assert!(!compare([1.; 4], [1.; 4]).2);
        assert!(!compare([3., 2., 2., 3.], [1.; 4]).2);
        assert!(!compare([3., 0., 2., 3.], [1.; 4]).2);
    }
}
