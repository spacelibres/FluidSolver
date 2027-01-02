//! Only local physical interventions and readout logs enter the training table.
use fluid_baseline::BoxGrid;
use std::{f64::consts::TAU, fs};

fn main() {
    println!("n,group,cut,shape,weights");
    for n in [8usize, 16] {
        let grid = BoxGrid::new(n).unwrap();
        let shape = (1..n / 2)
            .map(|m| {
                let w = TAU * m as f64;
                let f = (0..n.pow(3))
                    .map(|i| [w * (w * (i % n + 1) as f64 / n as f64).cos(), 0., 0.])
                    .collect::<Vec<_>>();
                let state = grid.prefix(&f, 0).unwrap();
                let avg = state[..n].iter().map(|a| a[3]).sum::<f64>() / n as f64;
                let energy = state[..n].iter().map(|a| (a[3] - avg).powi(2)).sum::<f64>();
                let change = (0..n)
                    .map(|i| (state[i][3] - state[(i + 1) % n][3]).powi(2))
                    .sum::<f64>();
                let ratio = change / energy;
                assert!(ratio.is_finite() && ratio > 0. && ratio < 4.);
                format!("{ratio:e}")
            })
            .collect::<Vec<_>>()
            .join("|");
        for run in 30..=39 {
            if n == 8 && run == 38 {
                continue;
            }
            let s = fs::read_to_string(format!("results/P4-SIM-{run:03}/{n}/learn.log")).unwrap();
            if run == 37 {
                assert!(s.lines().any(|l| l == "reject,weak"));
                continue;
            }
            let weights = s
                .lines()
                .filter_map(|l| l.strip_prefix("sensor,"))
                .enumerate()
                .map(|(i, line)| {
                    let d = line.split(',').collect::<Vec<_>>();
                    assert_eq!(d[0], (i + 1).to_string());
                    let ratio = d[2].parse::<f64>().unwrap();
                    assert!(ratio.is_finite());
                    if d[3].parse::<bool>().unwrap() {
                        format!("{:e}", ratio * ratio)
                    } else {
                        "0".to_string()
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(weights.len(), n / 2 - 1);
            let cut = s
                .lines()
                .find_map(|l| l.strip_prefix("selection,"))
                .unwrap()
                .split(',')
                .nth(1)
                .unwrap();
            // The paired amplitudes E4 and E8 must always leave training together.
            let group = if run == 39 { 35 } else { run };
            println!("{n},{group},{cut},{shape},{}", weights.join("|"));
        }
    }
}
