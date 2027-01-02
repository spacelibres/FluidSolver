use fluid_data::flowbench::scale::{STRIDES, audit_at};
fn main() -> std::io::Result<()> {
    let mode = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => "all",
        [flag] if flag == "--rays" || flag == "--overwrite" => return rays(flag == "--overwrite"),
        [flag] if flag == "--mask" => return mask(),
        [flag] if flag == "--vertices" => return vertices(),
        [flag] if flag == "--polygon" => return polygon(),
        [flag] if flag == "--columns" => return columns(),
        [flag] if flag == "--layout" => return layout(),
        [flag] if flag == "--fill" => return fill(),
        [flag] if flag == "--support" => return support(),
        [flag] if flag == "--strides" => return strides(),
        [flag] if flag == "--balance" => return balance(),
        [flag] if flag == "--blocks" => "blocks",
        [flag] if flag == "--neighborhood" => "neighborhood",
        [flag] if flag == "--partition" => "partition",
        _ => {
            return Err(std::io::Error::other(
                "仅支持 --rays、--overwrite、--support、--fill、--layout、--columns、--polygon、--vertices、--mask、--strides、--balance、--neighborhood、--blocks、--partition 或不传参数",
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

fn balance() -> std::io::Result<()> {
    let samples = fluid_data::flowbench::scale::balance::audit_at(std::path::Path::new("."))?;
    println!(
        "sample,re,zone,count,cc,gg,tt,cg2,ct2,gt2,e10,e11,e20,e21,l10,h10,l11,h11,l20,h20,l21,h21"
    );
    for (i, r) in samples.iter().enumerate() {
        let [inner, shell, far] = r.zones;
        let [a, b, c] = r.edge;
        for (name, e) in [
            ("inner", inner),
            ("shell", shell),
            ("far", far),
            ("near", r.near()),
            ("all", r.total()),
            ("edge_inner", a),
            ("edge_shell", b),
            ("edge_far", c),
        ] {
            print!("{i},{},{name},{}", r.re, e.count);
            for x in e
                .moments
                .into_iter()
                .chain(e.scores)
                .chain(e.bounds.into_iter().flat_map(|b| [b.lo, b.hi]))
            {
                print!(",{x}");
            }
            println!();
        }
    }
    Ok(())
}

fn strides() -> std::io::Result<()> {
    use fluid_data::flowbench::scale::balance::{Interval, strides::audit_at};
    let sign = |x: Interval| {
        if x.lo > 0. {
            "+"
        } else if x.hi < 0. {
            "-"
        } else {
            "?"
        }
    };
    let rows = audit_at(std::path::Path::new("."))?;
    println!("re,stride,region,count,metric,value,d_lo,d_hi,f_lo,f_hi,lo,hi,direct,factored,sign");
    for r in rows {
        let (d, f, b) = (r.direct, r.factored, r.both);
        println!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.re,
            r.stride,
            r.region,
            r.count,
            r.metric,
            r.value,
            d.lo,
            d.hi,
            f.lo,
            f.hi,
            b.lo,
            b.hi,
            sign(d),
            sign(f),
            sign(b)
        );
    }
    Ok(())
}

fn rays(overwrite: bool) -> std::io::Result<()> {
    use fluid_data::flowbench::rays::{audit_at, overwrite_at};
    let audit = if overwrite { overwrite_at } else { audit_at };
    let rows = audit(std::path::Path::new("."))?;
    println!("re,axis,component,band,n,pos,neg,unknown,float_unknown,robust,x,y,g_num");
    for r in rows {
        println!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.re,
            ["A", "B", "C"][r.axis],
            ["u", "v", "w"][r.component],
            if r.far { "far" } else { "all" },
            r.count,
            r.positive,
            r.negative,
            r.count - r.positive - r.negative,
            r.float_unknown,
            r.robust,
            r.at[0],
            r.at[1],
            r.numerator()
        );
    }
    Ok(())
}

fn support() -> std::io::Result<()> {
    let rows = fluid_data::flowbench::support::audit_at(std::path::Path::new("."))?;
    println!(
        "re,negative,moving,nonzero,changed,depth,at,zero_depth,zero_at,threshold,inner,outer,k0,k1,k2,k4,k8,global0,global1,global2,global4,global8"
    );
    for r in rows {
        print!(
            "{},{},{},{},{},{:.12},{},{:.12},{},{},{},{}",
            r.re,
            r.negative,
            r.moving,
            r.nonzero,
            r.changed,
            r.deepest.0,
            r.deepest.1,
            r.shallowest_zero.0,
            r.shallowest_zero.1,
            r.threshold_rejected,
            r.uncovered[0],
            r.uncovered[1]
        );
        for n in r.excluded.into_iter().chain(r.global) {
            print!(",{n}");
        }
        println!();
    }
    Ok(())
}

fn fill() -> std::io::Result<()> {
    let groups = fluid_data::flowbench::support::fill::audit_at(std::path::Path::new("."))?;
    println!(
        "band,re,n,positive,distinct,peak_count,median_abs,max_abs,low,high,reject_constant,signatures,multiplicity,fixed,matched"
    );
    eprintln!("band,p,q,flips,shift,template,first_shift,first_template");
    let pos = |x: Option<usize>| x.map_or(String::new(), |i| i.to_string());
    for g in groups {
        let band = if g.deep { "deep" } else { "all" };
        for s in g.samples {
            println!(
                "{band},{},{},{},{},{},{:e},{:e},{},{},{},{},{},{},{}",
                s.re,
                g.n,
                s.positive,
                s.distinct,
                s.peak_count,
                s.median_abs,
                s.max_abs,
                s.low,
                s.high,
                s.reject_constant,
                g.distinct,
                g.peak_count,
                g.fixed,
                g.matched
            );
        }
        for v in g.pairs {
            eprintln!(
                "{band},{},{},{},{},{},{},{}",
                v.p,
                v.q,
                v.flips,
                v.shift,
                v.template,
                pos(v.first_shift),
                pos(v.first_template)
            );
        }
    }
    Ok(())
}

fn layout() -> std::io::Result<()> {
    let (stats, rows) =
        fluid_data::flowbench::support::layout::audit_at(std::path::Path::new("."))?;
    eprintln!("{stats:?}");
    println!(
        "axis,d,n,h_lo_scaled,h_hi_scaled,center_bad,flat_bad,corner_bad,corner_n,relaxed_bad,max_diff,cylinder_bad,boundary,inside"
    );
    for r in rows {
        println!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.axis,
            r.denominator,
            r.cap_samples,
            r.height_lo,
            r.height_hi,
            r.center_bad,
            r.flat_bad,
            r.corner_bad,
            r.corner_count,
            r.relaxed_bad,
            r.largest,
            r.cylinder_bad,
            r.boundary,
            r.cylinder_inside
        );
    }
    Ok(())
}

fn columns() -> std::io::Result<()> {
    use fluid_data::flowbench::columns::{Q, audit_at};
    println!(
        "d,midpoint,rejected,first,below,above,max_error,max_at,radius_lo,radius_hi,lo_at,hi_at,cap_bad,units"
    );
    for r in audit_at(std::path::Path::new("."))? {
        let first = r.first.map_or(String::new(), |i| i.to_string());
        println!(
            "{},{},{},{first},{},{},{},{},{},{},{},{},{},{}",
            r.d,
            r.midpoint,
            r.rejected,
            r.below,
            r.above,
            r.max_error,
            r.max_at,
            r.radius_lo,
            r.radius_hi,
            r.lo_at,
            r.hi_at,
            r.impossible_cap,
            2 * r.d * Q
        );
    }
    Ok(())
}

fn polygon() -> std::io::Result<()> {
    let rows = fluid_data::flowbench::columns::polygon::audit_at(std::path::Path::new("."))?;
    println!("n,vertex,signs,outside,first,midpoint,contained,relaxed,max_error,max_at");
    for r in rows {
        let first = r.first.map_or(String::new(), |i| i.to_string());
        println!(
            "{},{},{},{},{first},{},{},{},{},{}",
            r.n,
            r.vertex,
            r.signs,
            r.outside,
            r.midpoint,
            r.contained,
            r.relaxed,
            r.max_error,
            r.max_at
        );
    }
    Ok(())
}

fn vertices() -> std::io::Result<()> {
    let rows =
        fluid_data::flowbench::columns::polygon::quantized::audit_at(std::path::Path::new("."))?;
    println!(
        "vertex,shift,signs,outside,midpoint,strict,unknown,bit_diff,first_bit,max_error,max_at"
    );
    for r in rows {
        let m = r.model;
        let first = r.first_bit.map_or(String::new(), |i| i.to_string());
        println!(
            "{},{},{},{},{},{},{},{},{first},{},{}",
            m.vertex,
            r.shift,
            m.signs,
            m.outside,
            m.midpoint,
            r.strict,
            128usize.pow(3) - m.midpoint - r.strict,
            r.bit_diff,
            m.max_error,
            m.max_at
        );
    }
    Ok(())
}

fn mask() -> std::io::Result<()> {
    let rows = fluid_data::flowbench::columns::polygon::quantized::mask::audit_at(
        std::path::Path::new("."),
    )?;
    println!(
        "re,wall_still,still,sdf_disagreements,touch127,touch128,lo_num,lo_den,lo_index,hi_num,hi_den,hi_index,compatible,endpoint_moving_in,endpoint_still_out,center_moving_in,center_still_out,all_moving_in,all_still_out,any_moving_in,any_still_out,band,min,max,rms"
    );
    for r in rows {
        let (l, m) = r.low.fraction();
        let (h, n) = r.high.fraction();
        print!(
            "{},{},{},{},{},{},{l},{m},{},{h},{n},{},{}",
            r.re,
            r.wall_still,
            r.still,
            r.sdf_disagreements,
            r.touches[0],
            r.touches[1],
            r.low.index,
            r.high.index,
            r.compatible()
        );
        for e in r.errors {
            print!(",{},{}", e.moving_inside, e.still_outside);
        }
        println!(",{},{},{},{}", r.band, r.speed[0], r.speed[1], r.speed[2]);
    }
    Ok(())
}
