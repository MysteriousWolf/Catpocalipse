//! Rebuilds the cat's meshes: cargo run --release -p catbody --features bake --bin bake
fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into());
    std::fs::create_dir_all(&dir)?;
    let t = std::time::Instant::now();
    for (name, pack) in [("cat.bin", catbody::bake::skin()), ("skeleton.bin", catbody::bake::bones())] {
        let b = pack.to_bytes();
        std::fs::write(format!("{dir}/{name}"), &b)?;
        println!("{name}: {} KiB", b.len() / 1024);
    }
    println!("{:.1} s", t.elapsed().as_secs_f32());
    Ok(())
}
