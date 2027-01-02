use crate::{Error, Grid, metrics::centered};
use serde::Serialize;

#[derive(Serialize, Debug, Default)]
pub struct Norm {
    pub rms: f64,
    pub peak: f64,
}
fn norm(v: impl Iterator<Item = f64>) -> Result<Norm, Error> {
    let mut peak = 0.0_f64;
    let mut sum = 0.;
    let mut count = 0;
    for x in v {
        peak = peak.max(x.abs());
        sum += x * x;
        count += 1;
    }
    if !sum.is_finite() || count == 0 {
        return Err(Error::Arithmetic);
    }
    Ok(Norm {
        peak,
        rms: (sum / f64::from(count)).sqrt(),
    })
}
#[derive(Serialize, Debug)]
pub struct Balances {
    pub divergence: Norm,
    pub momentum: Norm,
    pub velocity_mean: [f64; 3],
    pub original_pressure_mean: f64,
    pub power: f64,
    pub dissipation: f64,
    pub energy_gap: f64,
    pub flow: [Vec<f64>; 3],
    pub flow_span: [f64; 3],
    pub pressure_span: f64,
    pub seam_links_checked: usize,
    #[serde(skip)]
    pub divergence_map: Vec<f64>,
    #[serde(skip)]
    pub momentum_map: Vec<[f64; 3]>,
}
fn span(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - values.iter().copied().fold(f64::INFINITY, f64::min)
}
pub fn balance(g: &Grid, force: &[[f64; 3]], field: &[[f64; 4]]) -> Result<Balances, Error> {
    g.check(force)?;
    let (q, original_pressure_mean) = centered(g, field)?;
    let n = g.n as f64;
    let vol = 1. / n.powi(3);
    let mut flow: [Vec<f64>; 3] = std::array::from_fn(|_| vec![0.; g.n]);
    let mut residual = force.to_vec();
    let mut div = vec![0.; q.len()];
    let mut means = [0.; 3];
    let mut power = 0.;
    let mut dissipation = 0.;
    for (i, center) in q.iter().enumerate() {
        for (a, &to) in g.next[i].iter().enumerate() {
            let u = center[a];
            means[a] += vol * u;
            let plane = i / [1, g.n, g.n * g.n][a] % g.n;
            flow[a][plane] += u / (n * n);
            power += vol * u * force[i][a];
            div[i] += u * n;
            div[to] -= u * n;
            residual[i][a] -= n * (q[to][3] - center[3]);
            // Each interface contributes one signed exchange to two controls.
            for (b, &other) in g.next[i].iter().enumerate() {
                let normal = 0.5 * (center[b] + q[to][b]);
                let transported = 0.5 * (u + q[other][a]);
                let derivative = n * (q[other][a] - u);
                dissipation += 0.05 * vol * derivative * derivative;
                let transfer = n * (normal * transported - 0.05 * derivative);
                residual[i][a] -= transfer;
                residual[other][a] += transfer;
            }
        }
    }
    let pressure_span = span(&q.iter().map(|row| row[3]).collect::<Vec<_>>());
    let flow_span = std::array::from_fn(|a| span(&flow[a]));
    let energy_gap = power - dissipation;
    if ![power, dissipation, energy_gap, pressure_span]
        .iter()
        .chain(&means)
        .chain(&flow_span)
        .chain(flow.iter().flatten())
        .all(|x| x.is_finite())
    {
        return Err(Error::Arithmetic);
    }
    Ok(Balances {
        divergence: norm(div.iter().copied())?,
        momentum: norm(residual.iter().flatten().copied())?,
        velocity_mean: means,
        original_pressure_mean,
        power,
        dissipation,
        energy_gap,
        flow,
        flow_span,
        pressure_span,
        seam_links_checked: 6 * g.n * g.n,
        divergence_map: div,
        momentum_map: residual,
    })
}
