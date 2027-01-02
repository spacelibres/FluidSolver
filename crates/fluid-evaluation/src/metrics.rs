use crate::{Error, Grid};
use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct Summary {
    pub mae: f64,
    pub rmse: f64,
    pub relative: f64,
    pub floor_active: bool,
    pub scaled: f64,
    pub reference_rms: f64,
    pub p95: f64,
    pub p99: f64,
}

fn average(x: &[f64], w: &[f64]) -> Result<f64, Error> {
    if x.is_empty() || x.len() != w.len() {
        return Err(Error::Shape);
    }
    if w.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err(Error::Weight);
    }
    let sum: f64 = w.iter().sum();
    let value = x.iter().zip(w).map(|(a, b)| a * b).sum::<f64>() / sum;
    if !value.is_finite() || !sum.is_finite() {
        return Err(Error::Arithmetic);
    }
    Ok(value)
}
/// Inputs are per-cell error magnitudes and reference magnitudes.
pub fn summarize(
    error: &[f64],
    reference: &[f64],
    w: &[f64],
    scale: f64,
) -> Result<Summary, Error> {
    if !scale.is_finite() || scale * 1e-12 <= 0. {
        return Err(Error::InvalidScale);
    }
    if error
        .iter()
        .chain(reference)
        .any(|v| !v.is_finite() || *v < 0.)
    {
        return Err(Error::NonFinite);
    }
    let mae = average(error, w)?;
    let rms = |x: &[f64]| average(&x.iter().map(|z| z * z).collect::<Vec<_>>(), w).map(f64::sqrt);
    let rmse = rms(error)?;
    let reference_rms = rms(reference)?;
    let floor = 1e-12 * scale;
    let scaled = rmse / scale;
    let relative = rmse / reference_rms.max(floor);
    if !scaled.is_finite() || !relative.is_finite() {
        return Err(Error::Arithmetic);
    }
    let mut pairs: Vec<_> = error.iter().copied().zip(w.iter().copied()).collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let quantile = |q: f64| {
        let target = w.iter().sum::<f64>() * q;
        let mut cumulative = 0.;
        for (v, weight) in &pairs {
            cumulative += weight;
            if cumulative >= target {
                return *v;
            }
        }
        pairs[pairs.len() - 1].0
    };
    Ok(Summary {
        mae,
        rmse,
        relative,
        floor_active: reference_rms <= floor,
        scaled,
        reference_rms,
        p95: quantile(0.95),
        p99: quantile(0.99),
    })
}

#[derive(Serialize, Debug)]
pub struct Peak {
    pub magnitude: f64,
    pub index: usize,
    pub ties: usize,
    pub location: [f64; 3],
}
fn peak(g: &Grid, v: &[f64], component: usize) -> Peak {
    let magnitude = v.iter().copied().fold(0., f64::max);
    let mut indices = v.iter().enumerate().filter(|(_, a)| **a == magnitude);
    let index = indices.next().unwrap().0;
    let ties = 1 + indices.count();
    let n = g.n;
    let location = std::array::from_fn(|a| {
        let pos = index / [1, n, n * n][a] % n;
        if a == component {
            ((pos + 1) % n) as f64 / n as f64
        } else {
            (pos as f64 + 0.5) / n as f64
        }
    });
    Peak {
        magnitude,
        index,
        ties,
        location,
    }
}

#[derive(Serialize, Debug)]
pub struct Region {
    pub cells: usize,
    pub mae: f64,
    pub scaled: f64,
    pub max: f64,
}
#[derive(Serialize, Debug)]
pub struct Metrics {
    pub field: &'static str,
    pub summary: Summary,
    pub max_error: Peak,
    pub predicted_peak: Peak,
    pub reference_peak: Peak,
    pub peak_difference: f64,
    pub peak_distance: f64,
    pub gradient: Region,
    pub rotation: Region,
}
#[derive(Serialize, Debug)]
pub struct Comparison {
    pub predicted_gauge: f64,
    pub reference_gauge: f64,
    pub fields: Vec<Metrics>,
    pub gradient_cells: Vec<usize>,
    pub rotation_cells: Vec<usize>,
}
pub(crate) fn centered(g: &Grid, v: &[[f64; 4]]) -> Result<(Vec<[f64; 4]>, f64), Error> {
    g.check(v)?;
    let gauge = average(&v.iter().map(|a| a[3]).collect::<Vec<_>>(), &g.weight)?;
    let mut data = v.to_vec();
    for row in &mut data {
        row[3] -= gauge;
    }
    g.check(&data)?;
    Ok((data, gauge))
}
fn regions(g: &Grid, target: &[[f64; 4]]) -> Result<[Vec<usize>; 2], Error> {
    let mut grad = Vec::new();
    let mut curl = Vec::new();
    for i in 0..target.len() {
        let diff = |a: usize, b: usize| {
            (target[g.next[i][b]][a] - target[g.prev[i][b]][a]) * (0.5 * g.n as f64)
        };
        let mut norm = 0.;
        for a in 0..3 {
            for b in 0..3 {
                norm += diff(a, b).powi(2);
            }
        }
        let spin = (0..3)
            .map(|a| (diff((a + 2) % 3, (a + 1) % 3) - diff((a + 1) % 3, (a + 2) % 3)).powi(2))
            .sum::<f64>();
        if !norm.is_finite() || !spin.is_finite() {
            return Err(Error::Arithmetic);
        }
        grad.push(norm.sqrt());
        curl.push(spin.sqrt());
    }
    let select = |v: Vec<f64>| {
        let mut order: Vec<_> = (0..v.len()).collect();
        order.sort_by(|&a, &b| v[b].total_cmp(&v[a]).then(a.cmp(&b)));
        order.truncate(v.len().div_ceil(10));
        order
    };
    Ok([select(grad), select(curl)])
}
fn value(row: &[f64; 4], c: usize) -> f64 {
    if c == 4 {
        row[0].hypot(row[1]).hypot(row[2])
    } else {
        row[c].abs()
    }
}

pub fn compare(
    g: &Grid,
    predicted: &[[f64; 4]],
    target: &[[f64; 4]],
    amp: f64,
) -> Result<Comparison, Error> {
    let (p, predicted_gauge) = centered(g, predicted)?;
    let (r, reference_gauge) = centered(g, target)?;
    let [gradient_cells, rotation_cells] = regions(g, &r)?;
    let mut fields = Vec::new();
    for (c, field) in ["u", "v", "w", "pressure", "velocity"]
        .into_iter()
        .enumerate()
    {
        let scale = if c == 3 { amp * amp } else { amp };
        let observed: Vec<_> = p.iter().map(|x| value(x, c)).collect();
        let reference: Vec<_> = r.iter().map(|x| value(x, c)).collect();
        let errors: Vec<_> = p
            .iter()
            .zip(&r)
            .map(|(a, b)| value(&std::array::from_fn(|j| a[j] - b[j]), c))
            .collect();
        let summary = summarize(&errors, &reference, &g.weight, scale)?;
        let region = |ids: &[usize]| -> Result<Region, Error> {
            let e: Vec<_> = ids.iter().map(|&i| errors[i]).collect();
            let truth: Vec<_> = ids.iter().map(|&i| reference[i]).collect();
            let w: Vec<_> = ids.iter().map(|&i| g.weight[i]).collect();
            let m = summarize(&e, &truth, &w, scale)?;
            Ok(Region {
                cells: ids.len(),
                mae: m.mae,
                scaled: m.scaled,
                max: e.into_iter().fold(0., f64::max),
            })
        };
        let predicted_peak = peak(g, &observed, c);
        let reference_peak = peak(g, &reference, c);
        let peak_difference = predicted_peak.magnitude - reference_peak.magnitude;
        let peak_distance = predicted_peak
            .location
            .iter()
            .zip(reference_peak.location)
            .map(|(a, b)| {
                let d = (a - b).abs();
                d.min(1. - d).powi(2)
            })
            .sum::<f64>()
            .sqrt();
        fields.push(Metrics {
            field,
            summary,
            max_error: peak(g, &errors, c),
            predicted_peak,
            reference_peak,
            peak_difference,
            peak_distance,
            gradient: region(&gradient_cells)?,
            rotation: region(&rotation_cells)?,
        });
    }
    Ok(Comparison {
        predicted_gauge,
        reference_gauge,
        fields,
        gradient_cells,
        rotation_cells,
    })
}
