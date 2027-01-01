use fluid_data::aneumo::surface::registration::{UNIT, audit_at};
fn main() -> std::io::Result<()> {
    let rows = audit_at(std::path::Path::new("."))?;
    println!(
        "wall,stl,n,exhaustive,unit,rms_lo,rms_hi,trim_lo,trim_hi,median_lo,median_hi,p95_lo,p95_hi,max_lo,max_hi,k1_min,k01_min,k001_min,k00001_min,own_closer,other_closer,unresolved"
    );
    for (wall, stl, s) in rows {
        print!("{wall},{stl},{},{},{UNIT}", s.n, s.checked);
        for x in [s.rms, s.trimmed].into_iter().chain(s.quantiles) {
            print!(",{},{}", x.lo, x.hi);
        }
        for min in s.control_min {
            print!(",{min}");
        }
        println!(
            ",{},{},{}",
            s.own_closer,
            s.other_closer,
            s.n - s.own_closer - s.other_closer
        );
    }
    Ok(())
}
