use fluid_data::flowbench::scale::{STRIDES, audit_at};
fn main() -> std::io::Result<()> {
    let mode = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => "all",
        [flag] if flag == "--blocks" => "blocks",
        [flag] if flag == "--neighborhood" => "neighborhood",
        [flag] if flag == "--partition" => "partition",
        _ => {
            return Err(std::io::Error::other(
                "仅支持 --neighborhood、--blocks、--partition 或不传参数",
            ));
        }
    };
    let report = audit_at(std::path::Path::new("."))?;
    if mode == "neighborhood" {
        use fluid_data::flowbench::scale::BANDS;
        println!("sample,re,region,d,sdf,count,a,b,peak,x,y,z");
        for (i, r) in report.samples.iter().enumerate() {
            for (region, grid) in ["center", "inner", "high", "rest"]
                .into_iter()
                .zip(&r.partition.buckets)
            {
                for (d, row) in BANDS.into_iter().zip(grid) {
                    for (sdf, bucket) in BANDS.into_iter().zip(row) {
                        let a = &bucket.a;
                        let Some([x, y, z]) = a.at else { continue };
                        println!(
                            "{i},{},{region},{d},{sdf},{},{},{},{},{x},{y},{z}",
                            r.re, a.count, a.sum, bucket.b_sum, a.peak
                        );
                    }
                }
            }
        }
        return Ok(());
    }
    if mode == "partition" {
        println!("sample,re,region,count,sum,peak,x,y,z,mean_energy,scatter");
        for (i, r) in report.samples.iter().enumerate() {
            let p = &r.partition;
            let [a, b, c, d] = p.groups;
            for (key, g) in [
                ("center", a),
                ("inner", b),
                ("high", c),
                ("rest", d),
                ("outer", p.outer),
                ("total", p.total),
            ] {
                let pos =
                    g.at.map_or_else(|| ",,".to_string(), |[x, y, z]| format!("{x},{y},{z}"));
                println!(
                    "{i},{},{key},{},{},{},{pos},{},{}",
                    r.re, g.count, g.sum, g.peak, p.mean_energy, p.scatter
                );
            }
        }
        return Ok(());
    }
    if mode == "blocks" {
        println!("sample,re,blocks,width,h,a,b,score");
        for (i, r) in report.samples.iter().enumerate() {
            for (w, rows) in fluid_data::flowbench::scale::WIDTHS
                .into_iter()
                .zip(&r.local)
            {
                for row in rows {
                    println!(
                        "{i},{},{},{w},{},{},{},{}",
                        r.re, report.blocks, row.h, row.a, row.b, row.score
                    );
                }
            }
        }
        return Ok(());
    }
    let g = &report.geometry;
    eprintln!(
        "axes {:?} centers {} quartiles {:?} momentum {}",
        g.axes, g.centers, g.quartiles, report.centers
    );
    println!("sample,re,points,zeros,x,y,z,lower,upper,stride,h,a,b,score");
    for (i, r) in report.samples.into_iter().enumerate() {
        let [lo, hi] = r.gauge.sum;
        let location = r
            .gauge
            .anchor
            .map_or_else(|| ",,".to_owned(), |[x, y, z]| format!("{x},{y},{z}"));
        for (s, rows) in STRIDES.into_iter().zip(r.scores) {
            for row in rows {
                println!(
                    "{i},{},{},{},{location},{lo},{hi},{s},{},{},{},{}",
                    r.re, r.gauge.points, r.gauge.zeros, row.h, row.a, row.b, row.score
                );
            }
        }
    }
    Ok(())
}
