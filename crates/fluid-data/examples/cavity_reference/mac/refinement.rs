//! 两条独立入口。加密序列只读取自建场，同分辨率配对才打开 D16。
use super::{Field, Index, bad, load, minima, shift};
use fluid_data::{D16, SteadyRe, cavity_fields::analyse, cavity_grid::Grid};
use std::{ffi::OsString, io, path::Path};

#[path = "refinement/edge.rs"]
pub(crate) mod edge;

type Center = [f64; 4]; // p, u, v, w
fn positions(n: i32) -> impl Iterator<Item = Index> {
    (0..n).flat_map(move |z| (0..n).flat_map(move |y| (0..n).map(move |x| [x, y, z])))
}

impl Field {
    fn center(&self, i: Index) -> Center {
        [
            self.get(i)[0],
            self.velocity(i, 0),
            self.velocity(i, 1),
            self.velocity(i, 2),
        ]
    }
    fn div(&self, i: Index, reconstructed: bool) -> f64 {
        let mut sum = 0.;
        for k in 0..3 {
            let face = |p: Index| {
                if p[k] < 0 || p[k] == self.n - 1 {
                    return 0.;
                }
                if reconstructed {
                    (self.velocity(p, k) + self.velocity(shift(p, k, 1), k)) * 0.5
                } else {
                    self.face(p, k)
                }
            };
            sum += face(i) - face(shift(i, k, -1));
        }
        sum * f64::from(self.n)
    }

    fn restrict(&self) -> io::Result<(Field, f64)> {
        if self.n % 2 != 0 || self.n < 2 {
            return Err(bad());
        }
        let n = self.n / 2;
        let mut cells = Vec::with_capacity((n as usize).pow(3));
        let mut means = Vec::with_capacity(cells.capacity());
        for p in positions(n) {
            let mut out = [0.; 4];
            let mut div = 0.;
            for sub in positions(2) {
                let q = std::array::from_fn(|k| p[k] * 2 + sub[k]);
                div += self.div(q, false) / 8.;
                out[0] += self.get(q)[0] / 8.;
                for k in 0..3 {
                    if sub[k] == 1 {
                        out[k + 1] += self.face(q, k) / 4.;
                    }
                }
            }
            cells.push(out);
            means.push(div);
        }
        let coarse = Field { n, cells };
        let mut peak = 0f64;
        for (i, mean) in positions(n).zip(means) {
            let diff = (coarse.div(i, false) - mean).abs();
            if !diff.is_finite() || diff > 1e-11 {
                return Err(bad());
            }
            peak = peak.max(diff);
        }
        Ok((coarse, peak))
    }
}

#[derive(Clone, Copy, Default)]
struct Sum {
    value: f64,
    error: f64,
}
impl Sum {
    fn add(&mut self, x: f64) {
        let y = x - self.error;
        let s = self.value + y;
        self.error = (s - self.value) - y;
        self.value = s;
    }
}

fn edges([x, y, z]: Index, n: i32) -> [bool; 2] {
    let depth = (n - 1 - y).max(x.min(n - 1 - x).min(z.min(n - 1 - z)));
    [depth < n / 8, depth < 2]
}

#[derive(Default)]
struct Metric {
    total: Sum,
    peak: f64,
    part: [Sum; 2],
}
impl Metric {
    fn add(&mut self, weight: f64, x2: f64, mask: [bool; 2]) {
        self.total.add(weight * x2);
        self.peak = self.peak.max(x2.sqrt());
        for (s, in_band) in self.part.iter_mut().zip(mask) {
            if in_band {
                s.add(weight * x2);
            }
        }
    }
    fn share(&self, k: usize) -> Option<f64> {
        (self.total.value > 0.).then(|| self.part[k].value / self.total.value)
    }
}
struct Comparison {
    volume: Metric,
    velocity: Metric,
    pressure: Metric,
    offset: f64,
}
fn compare(n: i32, pair: impl Fn(Index) -> (Center, Center, f64)) -> io::Result<Comparison> {
    let mut volume = Metric::default();
    let mut mean = Sum::default();
    for i in positions(n) {
        let (a, b, w) = pair(i);
        if !w.is_finite() || w <= 0. || !a.into_iter().chain(b).all(f64::is_finite) {
            return Err(bad());
        }
        volume.add(w, 1., edges(i, n));
        mean.add(w * (a[0] - b[0]));
    }
    if (volume.total.value - 1.).abs() > 1e-12 {
        return Err(bad());
    }
    let offset = mean.value / volume.total.value;
    let mut velocity = Metric::default();
    let mut pressure = Metric::default();
    let mut check = Sum::default();
    for i in positions(n) {
        let (a, b, w) = pair(i);
        let dp = (a[0] - b[0]) - offset;
        check.add(w * dp);
        let du2 = (1..4).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>();
        velocity.add(w, du2, edges(i, n));
        pressure.add(w, dp * dp, edges(i, n));
    }
    if !pressure.total.value.is_finite()
        || !velocity.total.value.is_finite()
        || !check.value.is_finite()
        || check.value.abs() > 1e-12
    {
        return Err(bad());
    }
    Ok(Comparison {
        volume,
        velocity,
        pressure,
        offset,
    })
}
fn report(n: i32, tag: &str, c: Comparison) {
    let vol = c.volume.total.value;
    println!("{n},{tag},mean_dp,{}", c.offset);
    for (key, m) in [("volume", c.volume), ("u", c.velocity), ("p", c.pressure)] {
        if key != "volume" {
            println!("{n},{tag},{key}_rms,{}", (m.total.value / vol).sqrt());
            println!("{n},{tag},{key}_max,{}", m.peak);
        }
        for (j, name) in ["eighth", "two"].into_iter().enumerate() {
            let text = m
                .share(j)
                .map_or_else(|| "undefined".to_owned(), |x| x.to_string());
            println!("{n},{tag},{key}_{name},{text}");
        }
    }
}
fn uniform(tag: &str, a: &Field, b: &Field) -> io::Result<()> {
    if a.n != b.n {
        return Err(bad());
    }
    let vol = f64::from(a.n).powi(-3);
    report(a.n, tag, compare(a.n, |p| (a.center(p), b.center(p), vol))?);
    Ok(())
}

fn check(f: &Field, n: i32, tol: f64) -> io::Result<[f64; 4]> {
    if f.n != n {
        return Err(bad());
    }
    let v = f.verify()?;
    if v[0] > tol || v[1] > tol {
        return Err(bad());
    }
    Ok(v)
}
fn observe(f: &Field, tag: &str, n: i32, tol: f64) -> io::Result<()> {
    let r = check(f, n, tol)?;
    for (key, x) in ["div", "mom", "net", "mean"].into_iter().zip(r) {
        println!("{n},{tag},{key},{x}");
    }
    let peak = positions(n)
        .map(|i| f.div(i, true).abs())
        .fold(0., f64::max);
    println!("{n},{tag},center_div,{peak}");
    println!("{n},{tag},dp,{}", f.pressure(3 * n / 4) - f.pressure(n / 4));
    for (j, name) in ["u", "v"].iter().enumerate() {
        let line = f.profile(j);
        let [a, b] = minima(&line, |v| v.linear)?;
        let [c, d] = minima(&line, |v| v.cubic)?;
        for (label, (pos, v)) in ["linear", "linear_vertex", "cubic", "cubic_vertex"]
            .into_iter()
            .zip([a, b, c, d])
        {
            println!("{n},{tag},{name}_{label},{v}");
            println!("{n},{tag},{name}_{label}_position,{pos}");
        }
    }
    Ok(())
}
pub(crate) fn series(dirs: &[OsString]) -> io::Result<()> {
    if dirs.len() != 5 {
        return Err(bad());
    }
    println!("n,case,metric,value");
    let mut prev = None;
    for (dir, n) in dirs.iter().zip([8, 16, 32, 48, 64]) {
        let (first, second) = (
            load(&Path::new(dir).join("field.bin"))?,
            load(&Path::new(dir).join("tight.bin"))?,
        );
        observe(&first, "base", n, 1e-7)?;
        observe(&second, "tight", n, 1e-9)?;
        uniform("stop", &first, &second)?;
        if n == 48 {
            continue;
        }
        if let Some(coarse) = prev {
            let (restricted, err) = second.restrict()?;
            println!("{},refine,div_commutator,{err}", n / 2);
            uniform("refine", &coarse, &restricted)?;
        }
        prev = Some(second);
    }
    Ok(())
}

pub(crate) fn paired(path: &Path) -> io::Result<()> {
    let f = load(path)?;
    check(&f, 48, 1e-9)?;
    let case = D16::open()?.read_case(SteadyRe::new(100).ok_or_else(bad)?)?;
    let grid = Grid::new(&case)?;
    let row = |[i, j, k]: Index| grid.row(i as usize, j as usize, k as usize);
    let mut max = 0f64;
    for i in positions(48) {
        for (actual, j) in case.cell_centers[row(i)].into_iter().zip(i) {
            max = max.max((actual - (f64::from(j) + 0.5) / 48.).abs());
        }
    }
    if max > 2f64.powi(-25) + 1e-15 {
        return Err(bad());
    }
    let result = compare(48, |p| {
        let r = row(p);
        let [u, v, w] = case.velocity[r];
        (
            f.center(p),
            [case.pressure[r], u, v, w],
            case.cell_volumes[r],
        )
    })?;
    let profiles = analyse(&case)?.profiles;
    println!("n,case,metric,value");
    println!("48,paired,coordinate_max,{max}");
    report(48, "paired", result);
    for (name, line) in ["u", "v"].iter().zip(profiles) {
        let [_, (x, v)] = minima(&line, |s| s.cubic)?;
        println!("48,d16,{name}_cubic_vertex,{v}");
        println!("48,d16,{name}_cubic_vertex_position,{x}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn affine() -> Field {
        let cells = positions(16)
            .map(|[x, y, z]| {
                [
                    f64::from(x + 2 * y + 3 * z),
                    f64::from(x + 1),
                    f64::from(2 * y + 2),
                    f64::from(3 * z + 3),
                ]
            })
            .collect();
        Field { n: 16, cells }
    }

    #[test]
    fn shared_face_and_averaged_pressure() {
        let mut f = affine();
        let (c, defect) = f.restrict().unwrap();
        assert_eq!(defect, 0.);
        assert_eq!(c.get([2, 1, 3]), [29., 6., 8., 24.]);
        assert_eq!(c.div([2, 1, 3], false), 96.);
        // 改内部面不影响其所属粗单元。改块边界面时，两侧粗单元各自出现反向的改变量。
        f.cells[4 + 16 * (2 + 16 * 6)][1] += 1.;
        let (a, err) = f.restrict().unwrap();
        assert_eq!(a.cells, c.cells);
        assert_eq!(err, 0.);
        f.cells[5 + 16 * (2 + 16 * 6)][1] += 1.;
        let (b, err) = f.restrict().unwrap();
        assert_eq!(err, 0.);
        assert_eq!(b.div([2, 1, 3], false), 98.);
        assert_eq!(b.div([3, 1, 3], false), 94.);
        assert!(check(&f, 8, 1e-7).is_err());
        assert!(uniform("mismatch", &f, &a).is_err());
    }

    #[test]
    fn gauge_and_vector_norm() {
        let c = compare(8, |_| ([19., 3., 0., -4.], [-3., 0., 0., 0.], 1. / 512.)).unwrap();
        assert_eq!(c.offset, 22.);
        assert_eq!(c.pressure.total.value, 0.);
        assert_eq!(c.pressure.share(0), None);
        assert_eq!(c.velocity.total.value, 25.);
        assert_eq!(c.velocity.peak, 5.);
        assert_eq!(c.velocity.share(0), Some(28. / 512.));
        assert_eq!(c.velocity.share(1), Some(96. / 512.));
        let c = compare(8, |p| {
            let x = if p[0] == 0 { 8. } else { 0. };
            ([x, 0., 0., 0.], [0.; 4], 1. / 512.)
        })
        .unwrap();
        assert_eq!(c.offset, 1.);
        assert_eq!(c.pressure.total.value, 7.);
        assert!(compare(8, |_| ([0.; 4], [0.; 4], 0.)).is_err());
        assert!(compare(8, |_| ([f64::NAN; 4], [0.; 4], 1. / 512.)).is_err());
    }
    #[test]
    fn edges_use_nominal_centers() {
        assert_eq!(edges([5, 42, 15], 48), [true, false]);
        assert_eq!(edges([6, 47, 41], 48), [false, false]);
        assert_eq!(edges([46, 46, 23], 48), [true, true]);
        assert_eq!(edges([0, 41, 0], 48), [false, false]);
        assert_eq!(edges([12, 47, 47], 48), [true, true]);
    }
}
