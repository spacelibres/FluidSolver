//! The only entry points are local development calibration and offline field checks.
use fluid_evaluation::{Assessment, Case, Error, assess, read_field};
use serde_json::{Value, json};
use std::{env, fs, path::Path, process::ExitCode};

fn report(result: &Assessment, full: bool) -> Value {
    let mut data = json!(result);
    if full {
        for (label, state) in [
            ("observed", &result.observed),
            ("reference", &result.reference),
        ] {
            data[label]["divergence_map"] = json!(state.divergence_map);
            data[label]["momentum_map"] = json!(state.momentum_map);
        }
    }
    data
}
fn relative(a: &Assessment) -> [f64; 2] {
    [
        a.comparison.fields[4].summary.relative,
        a.comparison.fields[3].summary.relative,
    ]
}
fn order(previous: Option<[f64; 2]>, current: [f64; 2]) -> [Option<f64>; 2] {
    std::array::from_fn(|i| {
        let coarse = previous?[i];
        (current[i] > 1e-12 && current[i] < coarse).then(|| (coarse / current[i]).log2())
    })
}
fn calibrate(root: &Path, full: bool) -> Result<(), Error> {
    let mut failed = false;
    for source in ["P2-SIM-039", "P2-SIM-041"] {
        let mut previous = None;
        for n in [4, 8, 16] {
            let output = (|| -> Result<_, Error> {
                let case = Case::load(root, source, n)?;
                let endpoint = case.endpoint(root)?;
                let measured = assess(&case, &endpoint)?;
                let equilibrium = assess(&case, &case.discrete)?;
                let shape = assess(&case, &case.exact)?;
                let mut shifted = case.exact.clone();
                for row in &mut shifted {
                    row[3] += 0.75;
                }
                let offset = assess(&case, &shifted)?;
                for result in [&shape, &offset] {
                    if result.gates.iter().any(|g| !g.failed.is_empty())
                        || result
                            .comparison
                            .fields
                            .iter()
                            .any(|m| m.max_error.magnitude > 1e-12)
                    {
                        return Err(Error::Calibration);
                    }
                }
                let endpoint_balance =
                    fluid_evaluation::compare(&case.grid, &endpoint, &case.discrete, case.amp)?;
                let error = relative(&measured);
                let values = json!({
                    "scope":"development","source":source,"n":n,"status":"measured",
                    "initial":"rest","rate":256,"mapping":"native","external_uncertainty":null,
                    "endpoint":report(&measured,full),"discrete_equilibrium":report(&equilibrium,false),
                    "endpoint_vs_discrete":endpoint_balance,
                    "order_velocity_pressure":order(previous,error),
                    "identity_pass":true,"shift_pass":true
                });
                previous = Some(error);
                Ok(values)
            })();
            match output {
                Ok(row) => println!("{row}"),
                Err(e) => {
                    failed = true;
                    previous = None;
                    println!(
                        "{}",
                        json!({"status":"failed","source":source,"n":n,"reason":format!("{e:?}")})
                    );
                }
            }
        }
    }
    if failed {
        Err(Error::Calibration)
    } else {
        Ok(())
    }
}
fn summary(root: &Path) -> Result<(), Error> {
    println!(
        "source,n,field,mae,rmse,scaled,relative,floor,p95,p99,max,peak_change,peak_distance,gradient_scaled,rotation_scaled,reference_momentum_rms,reference_momentum_peak,reference_energy_gap,observed_momentum_rms,observed_momentum_peak,observed_energy_gap,pass_10,pass_5,pass_1"
    );
    for id in ["P2-SIM-039", "P2-SIM-041"] {
        for n in [4, 8, 16] {
            let case = Case::load(root, id, n)?;
            let result = assess(&case, &case.endpoint(root)?)?;
            let r = &result.reference;
            let x = &result.observed;
            for field in &result.comparison.fields {
                let m = &field.summary;
                let mut line = format!(
                    "{id},{n},{},{:e},{:e},{:e},{:e},{}",
                    field.field, m.mae, m.rmse, m.scaled, m.relative, m.floor_active
                );
                for v in [
                    m.p95,
                    m.p99,
                    field.max_error.magnitude,
                    field.peak_difference,
                    field.peak_distance,
                    field.gradient.scaled,
                    field.rotation.scaled,
                    r.momentum.rms,
                    r.momentum.peak,
                    r.energy_gap,
                    x.momentum.rms,
                    x.momentum.peak,
                    x.energy_gap,
                ] {
                    line.push_str(&format!(",{v:e}"));
                }
                for gate in &result.gates {
                    line.push_str(if gate.failed.is_empty() {
                        ",true"
                    } else {
                        ",false"
                    });
                }
                println!("{line}");
            }
        }
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), Error> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let full = args.last().is_some_and(|x| x == "--maps");
    let args = if full { &args[..args.len() - 1] } else { args };
    match args {
        [op] if op == "summary" && !full => summary(&root),
        [op] if op == "calibrate" => calibrate(&root, full),
        [op, id, n, path] if op == "evaluate" => {
            let n = n.parse::<usize>().map_err(|_| Error::Shape)?;
            let case = Case::load(&root, id, n)?;
            let text = fs::read_to_string(path).map_err(|_| Error::Unreadable)?;
            let field = read_field(&case.grid, &text)?;
            let result = assess(&case, &field)?;
            println!(
                "{}",
                json!({"scope":"development","status":"measured","source":id,"n":n,"assessment":report(&result,full)})
            );
            Ok(())
        }
        _ => {
            eprintln!(
                "summary | calibrate [--maps] | evaluate P2-SIM-039|P2-SIM-041 N FIELD.csv [--maps]"
            );
            Err(Error::OutsideCatalog)
        }
    }
}
fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!(
                "{}",
                json!({"status":"failed","reason":format!("{error:?}")})
            );
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::order;
    #[test]
    fn refuses_order_at_roundoff_or_when_error_increases() {
        assert_eq!(order(Some([0.1, 0.2]), [0.2, 1e-15]), [None, None]);
        assert_eq!(order(None, [0.1, 0.2]), [None, None]);
        assert_eq!(order(Some([0.4, 0.4]), [0.1, 0.2]), [Some(2.), Some(1.)]);
    }
}
