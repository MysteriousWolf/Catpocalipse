//! The native half of `wasm.sh`.

#[path = "common/script.rs"]
mod script;

#[test]
#[ignore = "run by wasm.sh"]
fn fingerprint() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse().ok());
    let (seed, ticks) = (
        number("SEED").unwrap_or(9),
        number("TICKS").unwrap_or(36_000),
    );
    let start = std::time::Instant::now();
    let hash = script::play(seed, ticks).state_hash();
    eprintln!(
        "native: {:.4} ms per tick",
        start.elapsed().as_secs_f64() * 1000.0 / f64::from(ticks)
    );
    println!("\nfingerprint {hash:x}");
}
