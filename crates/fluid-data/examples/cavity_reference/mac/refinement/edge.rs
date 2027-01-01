//! 互斥边带。每个统计量只在自己的全域使用一个压力零点。
use super::{
    Center, D16, Grid, Index, Path, SteadyRe, Sum, bad, check, edges, io, load, positions,
};

const REGIONS: [&str; 7] = ["all", "band", "x_low", "x_high", "z", "corner", "rest"];

fn sector([x, y, z]: Index, width: i32) -> usize {
    let near_x = x < width || x >= 48 - width;
    let near_z = z < width || z >= 48 - width;
    match (y >= 48 - width, near_x, near_z) {
        (true, true, true) => 5,
        (true, true, false) if x < width => 2,
        (true, true, false) => 3,
        (true, false, true) => 4,
        _ => 6,
    }
}

fn consistent(a: f64, b: f64) -> io::Result<()> {
    if (a - b).abs() <= 1e-12 {
        Ok(())
    } else {
        Err(bad())
    }
}

#[derive(Default, Clone, Copy)]
struct Region {
    volume: Sum,
    first: [Sum; 3],
    raw: [Sum; 3],
    centered: [Sum; 3],
    within: Sum,
    speed: [Sum; 3],
}
impl Region {
    fn mean(&self, j: usize) -> f64 {
        self.first[j].value / self.volume.value
    }
    fn totals(&self) -> [f64; 9] {
        let [u, v, w] = self.speed.map(|s| s.value);
        [
            self.volume.value,
            self.centered[0].value,
            u,
            v,
            w,
            u + v + w,
            self.raw[0].value,
            self.raw[1].value,
            self.raw[2].value,
        ]
    }
    fn bias(&self, global: f64) -> f64 {
        self.volume.value * (self.mean(0) - global).powi(2)
    }
}

fn measure(sample: impl Fn(Index) -> (Center, f64), width: i32) -> io::Result<[Region; 7]> {
    let mask = match width {
        6 => 0,
        2 => 1,
        _ => return Err(bad()),
    };
    let mut regions = [Region::default(); 7];
    for pass in 0..2 {
        let means = [0, 1, 2].map(|k| if pass == 1 { regions[0].mean(k) } else { 0. });
        for i in positions(48) {
            let (q, vol) = sample(i);
            if !vol.is_finite() || vol <= 0. || !q.into_iter().all(f64::is_finite) {
                return Err(bad());
            }
            let area = sector(i, width);
            if (area != 6) != edges(i, 48)[mask] {
                return Err(bad());
            }
            let group = [0, area, 1];
            for &idx in &group[..if area == 6 { 2 } else { 3 }] {
                let r = &mut regions[idx];
                if pass == 0 {
                    r.volume.add(vol);
                    for (s, x) in r.speed.iter_mut().zip(&q[1..]) {
                        s.add(vol * x * x);
                    }
                } else {
                    r.within.add(vol * (q[0] - r.mean(0)).powi(2));
                }
                for (k, x) in [q[0], q[0] + 1., q[0] - 1.].into_iter().enumerate() {
                    if pass == 0 {
                        r.first[k].add(vol * x);
                        r.raw[k].add(vol * x * x);
                    } else {
                        r.centered[k].add(vol * (x - means[k]).powi(2));
                    }
                }
            }
        }
    }
    consistent(regions[0].volume.value, 1.)?;
    for r in &regions {
        if r.volume.value <= 0. {
            return Err(bad());
        }
        let p = r.centered[0].value;
        consistent(p, r.within.value + r.bias(regions[0].mean(0)))?;
        consistent(p, r.centered[1].value)?;
        consistent(p, r.centered[2].value)?;
    }
    let totals = regions.map(|r| r.totals());
    for k in 0..totals[0].len() {
        consistent(totals[0][k], totals[1][k] + totals[6][k])?;
        consistent(totals[1][k], totals[2..6].iter().map(|row| row[k]).sum())?;
    }
    Ok(regions)
}

fn share(a: f64, b: f64) -> String {
    if b == 0. {
        "undefined".into()
    } else {
        (a / b).to_string()
    }
}
fn report(re: u32, source: &str, sample: impl Fn(Index) -> (Center, f64)) -> io::Result<()> {
    for width in [6, 2] {
        let regions = measure(&sample, width)?;
        let all = regions[0].totals();
        let mean = regions[0].mean(0);
        for (name, r) in REGIONS.into_iter().zip(regions) {
            let t = r.totals();
            let mut row = format!(
                "{re},{source},{width},{name},{},{},{},{}",
                r.mean(0),
                r.within.value,
                r.bias(mean),
                t[1]
            );
            for (a, b) in t.into_iter().zip(all) {
                row.push_str(&format!(",{}", share(a, b)));
            }
            for a in &t[2..5] {
                row.push_str(&format!(",{}", share(*a, all[5])));
            }
            println!("{row}");
        }
    }
    Ok(())
}

fn header() {
    println!(
        "re,source,width,region,mean,within,bias,p_sum,volume,p,u,v,w,velocity,raw,plus,minus,u_total,v_total,w_total"
    );
}

fn read(
    re: u32,
    run: impl FnOnce(&dyn Fn(Index) -> (Center, f64)) -> io::Result<()>,
) -> io::Result<()> {
    let case = D16::open()?.read_case(SteadyRe::new(re).ok_or_else(bad)?)?;
    let grid = Grid::new(&case)?;
    let row = |[x, y, z]: Index| grid.row(x as usize, y as usize, z as usize);
    for i in positions(48) {
        for (actual, j) in case.cell_centers[row(i)].into_iter().zip(i) {
            if (actual - (f64::from(j) + 0.5) / 48.).abs() > 2f64.powi(-25) + 1e-15 {
                return Err(bad());
            }
        }
    }
    run(&|i| {
        let k = row(i);
        let [u, v, w] = case.velocity[k];
        ([case.pressure[k], u, v, w], case.cell_volumes[k])
    })
}

pub(crate) fn single() -> io::Result<()> {
    header();
    for re in [100, 400, 1000, 2000] {
        read(re, |sample| report(re, "D16", sample))?;
    }
    Ok(())
}
pub(crate) fn pair(path: &Path) -> io::Result<()> {
    let f = load(path)?;
    check(&f, 48, 1e-9)?;
    header();
    read(100, |sample| {
        report(100, "D16", sample)?;
        report(100, "MAC", |i| (f.center(i), sample(i).1))?;
        report(100, "delta", |i| {
            let (b, w) = sample(i);
            let a = f.center(i);
            (std::array::from_fn(|k| a[k] - b[k]), w)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lid_and_wall_thresholds() {
        for n in [2, 6] {
            let y = 48 - n;
            assert_eq!(sector([0, y, n], n), 2);
            assert_eq!(sector([y, y, n], n), 3);
            assert_eq!(sector([n, y, 0], n), 4);
            assert_eq!(sector([y, y, y], n), 5);
            assert_eq!(sector([n, y, n], n), 6);
            assert_eq!(sector([0, y - 1, 0], n), 6);
        }
    }
    #[test]
    fn nonuniform_weights_and_gauge() {
        let field = |s: f64| {
            measure(
                |[x, _, _]| {
                    let h = x < 24;
                    (
                        [s + if h { 1. } else { -1. }, 0., 1., 2.],
                        if h { 1.5 } else { 0.5 } / 48f64.powi(3),
                    )
                },
                6,
            )
            .unwrap()
        };
        let a = field(0.);
        let b = field(8.);
        consistent(a[0].mean(0), 0.5).unwrap();
        consistent(a[0].totals()[1], 0.75).unwrap();
        consistent(a[0].totals()[5], 5.).unwrap();
        for (r, t) in a.into_iter().zip(b) {
            consistent(r.totals()[1], t.totals()[1]).unwrap();
        }
        consistent(a[2].within.value, 0.).unwrap();
        consistent(a[2].bias(0.5), 0.25 * a[2].volume.value).unwrap();
        let flat = measure(|_| ([1., 0., 0., 0.], 48f64.powi(-3)), 2).unwrap();
        assert_eq!(share(flat[1].totals()[1], flat[0].totals()[1]), "undefined");
        assert!(measure(|_| ([1.; 4], 0.), 2).is_err());
        assert!(measure(|_| ([f64::NAN; 4], 1.), 6).is_err());
    }
}
