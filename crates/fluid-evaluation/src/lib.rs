//! Offline development evaluation for the frozen P3-SIM-01 inputs.
mod cases;
mod metrics;
mod physics;
pub use cases::{Case, Error, Field, Grid, format_field, read_field};
pub use metrics::{Comparison, Metrics, Peak, Region, Summary, compare, summarize};
pub use physics::{Balances, Norm, balance};
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct Gate {
    pub relative_limit: f64,
    pub failed: Vec<&'static str>,
}
#[derive(Serialize, Debug)]
pub struct Assessment {
    pub comparison: Comparison,
    pub reference: Balances,
    pub observed: Balances,
    pub gates: [Gate; 3],
}
pub fn assess(case: &Case, field: &[[f64; 4]]) -> Result<Assessment, Error> {
    let comparison = compare(&case.grid, field, &case.exact, case.amp)?;
    let observed = balance(&case.grid, &case.force, field)?;
    let reference = balance(&case.grid, &case.force, &case.exact)?;
    let gates = [0.10, 0.05, 0.01].map(|limit| {
        let mut failed = Vec::new();
        if observed.divergence.peak > 1e-10 {
            failed.push("divergence");
        }
        if observed.velocity_mean.iter().any(|x| x.abs() > 1e-10) {
            failed.push("mean_velocity");
        }
        for (x, y, name) in [
            (
                observed.momentum.peak,
                reference.momentum.peak,
                "momentum_peak",
            ),
            (
                observed.momentum.rms,
                reference.momentum.rms,
                "momentum_rms",
            ),
            (
                observed.energy_gap.abs(),
                reference.energy_gap.abs(),
                "energy",
            ),
        ] {
            if x > 1.10 * y + 1e-8 {
                failed.push(name);
            }
        }
        for m in &comparison.fields[3..] {
            if m.summary.floor_active || m.summary.relative >= limit {
                failed.push(m.field);
            }
            if m.gradient.scaled > 2. * limit {
                failed.push(if m.field == "velocity" {
                    "gradient_velocity"
                } else {
                    "gradient_pressure"
                });
            }
            if m.rotation.scaled > 2. * limit {
                failed.push(if m.field == "velocity" {
                    "rotation_velocity"
                } else {
                    "rotation_pressure"
                });
            }
        }
        Gate {
            relative_limit: limit,
            failed,
        }
    });
    Ok(Assessment {
        comparison,
        reference,
        observed,
        gates,
    })
}
