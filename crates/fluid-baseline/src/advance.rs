use crate::{BoxGrid, Config, Error, Evidence, NU, Output, State, Vector, pressure::Pressure};

fn acceleration(
    g: &BoxGrid,
    pressure: &mut Pressure,
    force: &[Vector],
    u: &mut [State],
    r: &mut [Vector],
    p: &mut [f64],
) -> Result<f64, Error> {
    let n = g.n as f64;
    r.copy_from_slice(force);
    for (i, x) in u.iter().enumerate() {
        for (b, &j) in g.plus[i].iter().enumerate() {
            for (a, &k) in g.plus[i].iter().enumerate() {
                let conv = 0.25 * (x[b] + u[k][b]) * (x[a] + u[j][a]);
                let visc = NU * n * (u[j][a] - x[a]);
                let exchange = (conv - visc) * n;
                r[i][a] -= exchange;
                r[j][a] += exchange;
            }
        }
    }
    for (i, v) in r.iter().enumerate() {
        p[i] = n * (0..3).map(|a| v[a] - r[g.minus[i][a]][a]).sum::<f64>();
    }
    pressure.solve(p);
    let mut peak = 0_f64;
    for (i, row) in r.iter_mut().enumerate() {
        u[i][3] = p[i];
        for (a, y) in row.iter_mut().enumerate() {
            *y -= n * (p[g.plus[i][a]] - p[i]);
            if !y.is_finite() {
                return Err(Error::NonFinite);
            }
            peak = peak.max(y.abs());
        }
    }
    Ok(peak)
}

pub fn solve(
    g: &BoxGrid,
    force: &[Vector],
    cfg: Config,
    prefix: Option<usize>,
) -> Result<Output, Error> {
    let (rate, total, early) = match cfg {
        Config::Early128 => (128, 12 * 128, true),
        Config::Early256 => (256, 12 * 256, true),
        Config::Audit128 => (128, 12 * 128, false),
        Config::Audit256 => (256, 12 * 256, false),
        Config::Fixed128 => (128, prefix.unwrap_or(128), false),
        Config::Fixed256 => (128, 256, false),
        Config::Fixed512 => (128, 512, false),
        Config::Single => return Err(Error::Config),
    };
    let mut pressure = Pressure::new(g.n);
    let mut field = vec![[0.; 4]; force.len()];
    let mut r = vec![[0.; 3]; force.len()];
    let mut p = vec![0.; force.len()];
    let mut windows = vec![];
    acceleration(g, &mut pressure, force, &mut field, &mut r, &mut p)?;
    let mut low = field.clone();
    let mut high = field.clone();
    for step in 1..=total {
        for (x, v) in field.iter_mut().zip(&r) {
            for a in 0..3 {
                x[a] += v[a] / rate as f64;
            }
        }
        let peak = acceleration(g, &mut pressure, force, &mut field, &mut r, &mut p)?;
        for (i, x) in field.iter().enumerate() {
            let div = (0..3).map(|a| x[a] - field[g.minus[i][a]][a]).sum::<f64>() * g.n as f64;
            if !div.is_finite() || div.abs() > 1e-10 {
                return Err(Error::Drift);
            }
            for (a, &v) in x.iter().enumerate() {
                low[i][a] = low[i][a].min(v);
                high[i][a] = high[i][a].max(v);
            }
        }
        if step % rate == 0 {
            // Both extremes suffice for the largest difference to the final sample.
            let mut change = [0_f64; 4];
            for (i, x) in field.iter().enumerate() {
                for (a, &v) in x.iter().enumerate() {
                    change[a] = change[a].max(high[i][a] - v).max(v - low[i][a]);
                }
            }
            let w = Evidence {
                rate,
                step,
                velocity_change: change[..3].iter().copied().fold(0., f64::max),
                pressure_change: change[3],
                acceleration: peak,
            };
            let stop = early && w.steady();
            windows.push(w);
            if stop {
                break;
            }
            low.copy_from_slice(&field);
            high.copy_from_slice(&field);
        }
    }
    Ok(Output { field, windows })
}
