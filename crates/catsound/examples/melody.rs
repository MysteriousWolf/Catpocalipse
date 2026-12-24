//! Prints the melody that was found in every recording, one line per wave:
//! name, seconds, Hz. For checking against a spectrogram.
//!
//!     cargo run --release -p catsound --example melody

fn main() {
    for c in &catsound::Bank::builtin().clips {
        for (t, hz) in c.melody() {
            println!("{} {t:.4} {hz:.1}", c.name);
        }
    }
}
