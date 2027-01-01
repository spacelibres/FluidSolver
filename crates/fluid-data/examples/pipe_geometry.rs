fn main() -> std::io::Result<()> {
    let rows = fluid_data::pipe::audit_at(std::path::Path::new("."))?;
    println!(
        "name,cells,volume,min_quality,thin,inlet,outlet,side,closure,volume_error,flux_error,q_in,q_out,centroid_in,centroid_out,wall_vertex,wall_centroid"
    );
    for r in rows {
        let [i, o, w] = r.faces;
        let [a, b] = r.exact;
        let [c, d] = r.centroid;
        let [x, y] = r.wall;
        println!(
            "{},{},{},{},{},{i},{o},{w},{},{},{},{a},{b},{c},{d},{x},{y}",
            r.name, r.cells, r.volume, r.quality, r.thin, r.closure, r.volume_error, r.flux_error
        );
    }
    Ok(())
}
