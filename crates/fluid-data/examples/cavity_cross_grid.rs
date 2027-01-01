use fluid_data::xpinn::comparison::audit_at;
fn main() -> std::io::Result<()> {
    let r = audit_at(std::path::Path::new("."))?;
    println!("method,region,count,volume,s0,s1,sd,p0,p1,pd,velocity_rms,pressure_rms");
    for (method, pair) in ["linear", "cubic", "mapping"].into_iter().zip(r.pairs) {
        for (name, m) in ["all", "edge6", "rest6", "edge2", "rest2"]
            .into_iter()
            .zip(pair)
        {
            print!("{method},{name},{},{}", m.n, m.volume);
            for x in m.speed.into_iter().chain(m.pressure) {
                print!(",{x}")
            }
            println!(
                ",{},{}",
                (m.speed[2] / m.volume).sqrt(),
                (m.pressure[2] / m.volume).sqrt()
            );
        }
    }
    eprintln!("method,component,position,d16,d26,delta");
    for (method, reading) in ["linear", "cubic"].into_iter().zip(&r.readings) {
        for p in &reading.profiles {
            eprintln!(
                "{method},{},{},{},{},{}",
                p.component,
                p.coordinate,
                p.d16,
                p.d26,
                p.d26 - p.d16
            );
        }
        for component in 0..2 {
            let mut sum = 0.;
            let mut n = 0;
            let mut max = -1.;
            let mut at = 0.;
            for p in reading.profiles.iter().filter(|p| p.component == component) {
                let d = (p.d26 - p.d16).abs();
                sum += d * d;
                n += 1;
                if d > max {
                    max = d;
                    at = p.coordinate;
                }
            }
            eprintln!(
                "# {method} {component} count {n} rms {} max {max} at {at}",
                (sum / n as f64).sqrt()
            );
        }
        eprintln!("# {method} interpolation {}", reading.peak);
    }
    eprintln!("# pressure shift {}", r.gauge_peak);
    Ok(())
}
