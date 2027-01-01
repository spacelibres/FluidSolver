use fluid_data::xpinn::audit_at;
fn main() -> std::io::Result<()> {
    let r = audit_at(std::path::Path::new("."))?;
    let g = &r.grid;
    println!("field,values,sha256,minimum,maximum,mean");
    for (name, h) in ["coordinates", "u", "v", "w", "p"]
        .into_iter()
        .zip(&g.hashes)
    {
        if name == "coordinates" {
            println!("coordinates,{},{h},,,", g.rows.len() * 3)
        } else {
            let f = &g.fields[["u", "v", "w", "p"]
                .iter()
                .position(|&s| s == name)
                .unwrap()];
            let min = f.iter().copied().fold(f32::INFINITY, f32::min);
            let max = f.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let mean = f.iter().map(|&x| f64::from(x)).sum::<f64>() / f.len() as f64;
            println!("{name},{},{h},{min},{max},{mean}", f.len());
        }
    }
    for (a, v) in g.axes.iter().enumerate() {
        let mut center = 0;
        let mut node = 0;
        for (i, &x) in v.iter().enumerate() {
            center += usize::from(x == (i as f32 + 0.5) / 64.);
            node += usize::from(x == i as f32 / 63.);
        }
        eprintln!("axis {a} {} {} centers {center} nodes {node}", v[0], v[63]);
    }
    let stride = [4096, 64, 1].map(|k| g.rows[k] as i64 - g.rows[0] as i64);
    let affine = g.rows.iter().enumerate().all(|(k, &j)| {
        j as i64
            == g.rows[0] as i64
                + stride[0] * (k / 4096) as i64
                + stride[1] * (k / 64 % 64) as i64
                + stride[2] * (k % 64) as i64
    });
    eprintln!("origin {} strides {stride:?} affine {affine}", g.rows[0]);
    eprintln!(
        "D16 centers {} equal {}",
        r.common_centers, r.coincident_values
    );
    eprintln!("walls {:?} errors {:?}", r.wall_counts, r.wall_errors);
    Ok(())
}
