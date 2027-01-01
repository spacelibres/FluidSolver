fn main() -> std::io::Result<()> {
    let a = fluid_data::aneumo::rounding::audit()?;
    eprintln!(
        "patch_diff={:?} mesh_imbalance={:?}",
        a.patch_coordinates, a.mesh_imbalance
    );
    eprintln!(
        "npy_rows={} unequal_npy_scalars={} unequal_mesh_coordinates={}",
        a.npy_rows, a.unequal_npy_scalars, a.unequal_mesh_coordinates
    );
    println!(
        "id,rate,imbalance,bound,max_patch_difference,excludes_zero,signed_ticks,radius_ticks"
    );
    for row in a.rows {
        println!(
            "{},{},{:.12e},{:.12e},{:.12e},{},{},{}",
            row.id,
            row.rate,
            row.imbalance,
            row.bound,
            row.max_patch_difference,
            row.excludes_zero,
            row.signed_ticks,
            row.radius_ticks
        );
    }
    Ok(())
}
