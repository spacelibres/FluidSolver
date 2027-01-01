use fluid_data::porous::{audit_at, mean, spread};
fn main() -> std::io::Result<()> {
    let rows = audit_at(std::path::Path::new("."))?;
    println!(
        "h,common_fluid,common_wall,method,points,wall,negative,zero,min,max,n,interpolation,x0,x02,x04,x06,x08,mean,span,difference,sensitivity,stable,nonzero_wall,max_wall,wx,wy,wz,pair_wall_ok"
    );
    for r in rows {
        let [f, w] = r.common;
        for (j, name) in ["MLBM", "MACM"].into_iter().enumerate() {
            let p = &r.profiles[j];
            let [lo, hi] = p.range;
            let [x, y, z] = p.location;
            let ok = r.profiles.iter().all(|v| v.nonzero_wall == 0);
            for (i, q) in p.flux.iter().enumerate() {
                let [a, b, c, d, e] = q;
                println!(
                    "{},{f},{w},{name},{},{},{},{},{lo},{hi},{},{},{a},{b},{c},{d},{e},{},{},{},{},{},{},{},{x},{y},{z},{ok}",
                    r.h,
                    p.points,
                    p.wall,
                    p.negative,
                    p.zero,
                    64 << (i / 2),
                    ["nearest", "idw8"][i % 2],
                    mean(*q),
                    spread(q),
                    r.difference[i],
                    r.sensitivity[j],
                    r.stable,
                    p.nonzero_wall,
                    p.max_wall
                );
            }
        }
    }
    Ok(())
}
