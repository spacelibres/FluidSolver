//! Compare policies on grouped past responses before a new physical interaction.
//! No case identifiers or reference fields enter this process.
use super::{
    Trial,
    response::{dot, excite},
};
use fluid_baseline::{BoxGrid, Vector};
use std::f64::consts::FRAC_PI_2;

const STRATEGIES: [&str; 3] = ["fixed", "habit", "trace"];
pub(super) fn accepts(mode: &str) -> bool {
    STRATEGIES.contains(&mode) || matches!(mode, "select" | "loose")
}

struct Record {
    family: usize,
    power: Vec<f64>,
}
struct School {
    samples: Vec<Record>,
    fingerprint: Vec<f64>,
    floor: f64,
}

fn series(text: &str) -> Vec<f64> {
    text.split('|').map(|x| x.parse().unwrap()).collect()
}
impl School {
    fn read(n: usize) -> Self {
        let mut samples = Vec::new();
        let mut fingerprint = Vec::new();
        let mut floor = 0.;
        for row in include_str!("../../../../../research/manifests/PROBE_MEMORY.csv")
            .lines()
            .skip(1)
        {
            let v = row.split(',').collect::<Vec<_>>();
            if v[0].parse::<usize>().unwrap() != n {
                continue;
            }
            let curve = series(v[3]);
            let power = series(v[4]);
            let cut = v[2].parse::<f64>().unwrap();
            assert_eq!(curve.len(), n / 2 - 1);
            assert_eq!(power.len(), curve.len());
            assert!(
                power.iter().all(|a| a.is_finite() && *a >= 0.) && power.iter().sum::<f64>() > 0.
            );
            assert!(cut > 0. && cut < 1e-8);
            if !samples.is_empty() {
                assert_eq!(fingerprint, curve);
                assert_eq!(floor, cut);
            }
            fingerprint = curve;
            floor = cut;
            samples.push(Record {
                family: v[1].parse().unwrap(),
                power,
            });
        }
        assert!(!samples.is_empty());
        Self {
            samples,
            fingerprint,
            floor,
        }
    }
    fn popularity(&self, omit: Option<usize>) -> Vec<usize> {
        let mut hits = vec![0; self.fingerprint.len()];
        for item in &self.samples {
            if Some(item.family) == omit {
                continue;
            }
            for (v, &p) in hits.iter_mut().zip(&item.power) {
                *v += usize::from(p > 0.);
            }
        }
        hits
    }
    fn next(&self, rule: &str, hits: &[usize], used: &[bool], shape: f64) -> usize {
        (0..used.len())
            .filter(|&i| !used[i])
            .min_by(|&i, &j| {
                match rule {
                    "fixed" => i.cmp(&j),
                    "habit" => hits[j].cmp(&hits[i]),
                    "trace" => (self.fingerprint[i] - shape)
                        .abs()
                        .total_cmp(&(self.fingerprint[j] - shape).abs()),
                    _ => unreachable!(),
                }
                .then(i.cmp(&j))
            })
            .unwrap()
    }
    // Replay until every previously visible reading has been visited.
    fn cost(&self, rule: &str, sample: &Record) -> usize {
        let mut power = sample.power.clone();
        let mut used = vec![false; power.len()];
        let hits = self.popularity(Some(sample.family));
        let mut cost = 0;
        while power.iter().any(|&v| v > 0.) {
            let shape = dot(&power, &self.fingerprint) / power.iter().sum::<f64>();
            let index = self.next(rule, &hits, &used, shape);
            used[index] = true;
            power[index] = 0.;
            cost += 2;
        }
        cost
    }
    fn choose(&self) -> (&'static str, [usize; 3]) {
        let costs = STRATEGIES.map(|s| {
            self.samples
                .iter()
                .map(|item| self.cost(s, item))
                .sum::<usize>()
        });
        let best = (0..3).min_by_key(|&i| costs[i]).unwrap();
        (STRATEGIES[best], costs)
    }
}

// Axis ownership avoids counting a diagonal component more than once.
fn lines(n: usize, p: &[f64], mut consume: impl FnMut(usize, usize, &[f64])) {
    let mut tail = p.to_vec();
    for step in [1, n, n * n] {
        let mut x = vec![0.; n];
        for start in (0..p.len()).filter(|i| i / step % n == 0) {
            for (t, v) in x.iter_mut().enumerate() {
                *v = tail[start + step * t];
            }
            let mean = x.iter().sum::<f64>() / n as f64;
            for (t, v) in x.iter_mut().enumerate() {
                *v -= mean;
                tail[start + step * t] = mean;
            }
            consume(start, step, &x);
        }
    }
}
fn roughness(n: usize, p: &[f64]) -> f64 {
    let mut change = 0.;
    let mut size = 0.;
    lines(n, p, |_, _, line| {
        size += dot(line, line);
        for t in 0..n {
            change += (line[t] - line[(t + 1) % n]).powi(2);
        }
    });
    change / size
}
fn divergence(n: usize, f: &[Vector]) -> f64 {
    let mut peak = 0_f64;
    for i in 0..f.len() {
        let mut sum = 0.;
        for (j, step) in [1, n, n * n].into_iter().enumerate() {
            let behind = if (i / step).is_multiple_of(n) {
                i + (n - 1) * step
            } else {
                i - step
            };
            sum += f[i][j] - f[behind][j];
        }
        peak = peak.max(sum.abs() * n as f64);
    }
    peak
}

pub(super) fn predict(mode: &str, n: usize, p: &[f64], f: &[Vector]) -> Trial<Vec<f64>> {
    if !accepts(mode)
        || !matches!(n, 8 | 16)
        || p.len() != n.pow(3)
        || p.len() != f.len()
        || p.iter().chain(f.iter().flatten()).any(|v| !v.is_finite())
    {
        return Err("range");
    }
    let school = School::read(n);
    let (best, [a, b, c]) = school.choose();
    let rule = match mode {
        "select" => best,
        "loose" => "fixed",
        _ => mode,
    };
    let stop = if mode == "loose" { 1e-8 } else { school.floor };
    eprintln!("policy,{best},{rule},{a},{b},{c},{stop:e}");
    let mut loss = p.to_vec();
    let mut output = vec![0.; p.len()];
    let norm = dot(p, p).sqrt();
    if !norm.is_finite() {
        return Err("range");
    }
    if norm <= 1e-14 * (p.len() as f64).sqrt() {
        let div = divergence(n, f);
        eprintln!("quiet,{div:e}");
        if div <= 1e-12 {
            return Ok(output);
        }
        return Err("weak");
    }
    let grid = BoxGrid::new(n).map_err(|_| "range")?;
    let hits = school.popularity(None);
    let mut visited = vec![false; hits.len()];
    for _ in 0..hits.len() {
        let shape = roughness(n, &loss);
        if !shape.is_finite() {
            return Err("range");
        }
        let i = school.next(rule, &hits, &visited, shape);
        visited[i] = true;
        let (x, g) = excite(&grid, n, i + 1, 0.)?;
        let (y, h) = excite(&grid, n, i + 1, FRAC_PI_2)?;
        if dot(&x, &y).abs() > school.floor || (g - h).abs() / g > school.floor {
            return Err("rank");
        }
        let mut part = vec![0.; p.len()];
        lines(n, p, |start, step, line| {
            let a = dot(line, &x);
            let b = dot(line, &y);
            for t in 0..n {
                part[start + t * step] += a * x[t] + b * y[t];
            }
        });
        let ratio = dot(&part, &part).sqrt() / norm;
        let retain = ratio > school.floor;
        if retain {
            for ((value, err), u) in output.iter_mut().zip(&mut loss).zip(part) {
                *err -= u;
                *value += u / ((g + h) / 2.);
            }
        }
        let residue = dot(&loss, &loss).sqrt() / norm;
        eprintln!("attempt,{},{shape:e},{ratio:e},{retain},{residue:e}", i + 1);
        if residue <= stop && output.iter().all(|v| v.is_finite()) {
            return Ok(output);
        }
    }
    Err("residual")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_observations_leave_together() {
        for n in [8, 16] {
            let s = School::read(n);
            assert_eq!(s.samples.iter().filter(|v| v.family == 35).count(), 2);
            let all = s.popularity(None);
            let omit = s.popularity(Some(35));
            assert_eq!(all[0] - omit[0], 2);
            assert_eq!(all[2] - omit[2], 1);
            let (rule, costs) = s.choose();
            let idx = STRATEGIES.iter().position(|&r| r == rule).unwrap();
            assert_eq!(costs[idx], *costs.iter().min().unwrap());
            for item in &s.samples {
                for r in STRATEGIES {
                    assert!((2..=n - 2).contains(&s.cost(r, item)));
                }
            }
        }
    }
    #[test]
    fn quiet_check_includes_the_periodic_seam() {
        let mut f = vec![[0.; 3]; 512];
        assert_eq!(predict("select", 8, &[0.; 512], &f).unwrap(), vec![0.; 512]);
        f[7][0] = 1.;
        assert_eq!(predict("select", 8, &[0.; 512], &f), Err("weak"));
    }
    #[test]
    fn no_fallback_for_unobserved_alternation() {
        let p = (0..512)
            .map(|i| if i % 2 == 0 { 1. } else { -1. })
            .collect::<Vec<_>>();
        assert_eq!(predict("select", 8, &p, &[[0.; 3]; 512]), Err("residual"));
    }
}
