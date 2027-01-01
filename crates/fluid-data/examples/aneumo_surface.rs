use fluid_data::aneumo::surface::audit_at;
fn main() -> std::io::Result<()> {
    let rows = audit_at(std::path::Path::new("."))?;
    println!("a,b,va,vb,fa,fb,shared_v,shared_f,same_order");
    for r in rows {
        println!(
            "{},{},{},{},{},{},{},{},{}",
            r.pair[0],
            r.pair[1],
            r.vertices[0],
            r.vertices[1],
            r.triangles[0],
            r.triangles[1],
            r.shared_vertices,
            r.shared_triangles,
            r.same_order
        );
    }
    Ok(())
}
