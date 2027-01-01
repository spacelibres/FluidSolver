//! 发现样本 D16。检验逐点舍入后的压力去均值是否仍精确保留压差。
use fluid_core::KinematicPressure as Pressure;
use fluid_data::{D16, SteadyRe, cavity_fields::analyse, pressure_anchor::compare};
use std::io;

fn checked(x: f64) -> io::Result<Pressure> {
    Pressure::from_m2_per_s2(x).ok_or_else(|| io::Error::other("非有限压力"))
}

fn main() -> io::Result<()> {
    let data = D16::open()?;
    let mut rows = Vec::new();
    for re in SteadyRe::ALL {
        let fields = analyse(&data.read_case(re)?)?;
        let mut raw = Vec::with_capacity(fields.pressures.len());
        let mut centered = Vec::with_capacity(fields.pressures.len());
        for [p, q] in fields.pressures {
            raw.push(checked(p)?);
            centered.push(checked(q)?);
        }
        for a in [0, raw.len() - 1] {
            let result = compare(&raw, &centered, a)?;
            let ordinary = raw
                .iter()
                .zip(&centered)
                .try_fold(0usize, |sum, (&p, &q)| {
                    let u = p
                        .difference(raw[a])
                        .ok_or_else(|| io::Error::other("原压差溢出"))?;
                    let v = q
                        .difference(centered[a])
                        .ok_or_else(|| io::Error::other("去均值压差溢出"))?;
                    Ok::<_, io::Error>(sum + usize::from(u != v))
                })?;
            rows.push((re.value(), a, ordinary, result));
        }
    }
    println!("re,anchor,rounded_conflicts,exact_conflicts,max_floor_log2");
    for (re, a, rounded, r) in rows {
        println!(
            "{re},{a},{rounded},{},{}",
            r.conflicts,
            r.max_floor_log2.map(|v| v.to_string()).unwrap_or_default()
        );
    }
    Ok(())
}
