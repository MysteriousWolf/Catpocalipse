//! Rebuilds the meshes: cargo run --release -p catbody --features bake --bin bake [DIR] [NAME ...]
//! Names are cat, skeleton and dog; without any, all three.
use catbody::{asset::Pack, bake};
fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into());
    let only: Vec<String> = std::env::args().skip(2).collect();
    std::fs::create_dir_all(&dir)?;
    let t = std::time::Instant::now();
    for (name, make) in [("cat", bake::skin as fn() -> Pack), ("skeleton", bake::bones), ("dog", bake::dog)] {
        if !only.is_empty() && !only.iter().any(|o| o == name) { continue; }
        let b = make().to_bytes();
        std::fs::write(format!("{dir}/{name}.bin"), &b)?;
        println!("{name}.bin: {} KiB", b.len() / 1024);
    }
    println!("{:.1} s", t.elapsed().as_secs_f32());
    Ok(())
}
