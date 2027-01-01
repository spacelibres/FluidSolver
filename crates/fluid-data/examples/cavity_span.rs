fn main() -> std::io::Result<()> {
    let results = fluid_data::cavity_span::audit()?;
    println!("field,re,rms,grad,lid_fraction,l2,grad_error,cross,ortho,identity,nominal_fraction");
    for r in results {
        eprintln!(
            "{} fractions={:?} eigen_error={} faces={} lid_faces={} nominal_faces={} mid_disagree={}",
            r.quantity,
            r.fractions,
            r.eigen_error,
            r.faces,
            r.lid_faces,
            r.nominal_faces,
            r.mid_disagree
        );
        for c in r.comparisons {
            println!(
                "{},{},{},{},{},{},{},{},{},{},{}",
                r.quantity,
                c.re,
                c.rms,
                c.gradient,
                c.lid_energy_fraction,
                c.relative,
                c.gradient_relative,
                c.cross_error,
                c.ortho_error,
                c.identity_error,
                c.nominal_fraction
            );
        }
    }
    Ok(())
}
