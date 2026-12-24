//! The colours of a cat: drawn by chance from its number, or as somebody designed them.

use bevy::prelude::*;
#[cfg(feature = "fur")]
use catfur::{Coat, Pattern};
#[cfg(feature = "fur")]
use catsim::design::Design;

/// Base, stripes, light bands.
const FURS: [[u32; 3]; 8] = [
    [0xc07a3a, 0x8f4a18, 0xe0ac70],
    [0xcfae8c, 0xb58b62, 0xe6d3ba],
    [0x6b5641, 0x1a1410, 0xb0936c],
    [0x8c8a88, 0x46433f, 0xb9b2a6],
    [0x171515, 0x0e0d0d, 0x282423],
    [0x5e5b5a, 0x46444a, 0x777370],
    [0x4a3123, 0x2e1e15, 0x86654a],
    [0xcbb9a0, 0x35271f, 0xe0d4c0],
];
const EYES: [u32; 6] = [0x84874f, 0xa06c36, 0xb07a22, 0x6f8a52, 0x6c8bb4, 0x9a9a3c];
/// The last fur is the pale one with a dark face, tail and socks.
const POINTED: u8 = 7;

#[cfg(feature = "fur")]
fn c(hex: u32) -> LinearRgba {
    crate::style::rgb(hex).into()
}

/// What a swatch in the menu shows.
pub fn swatch(fur: u8) -> [Color; 2] {
    let [base, stripe, band] = FURS[usize::from(fur) % FURS.len()];
    let lift = |hex| crate::style::rgb(hex).mix(&Color::WHITE, 0.10);
    if fur == POINTED { [lift(band), lift(stripe)] } else { [lift(base), lift(if fur == 4 { base } else { stripe })] }
}
pub fn eye(n: u8) -> Color {
    crate::style::rgb(EYES[usize::from(n) % EYES.len()]).mix(&Color::WHITE, 0.18)
}

#[cfg(feature = "fur")]
pub fn coat(seed: u32) -> Coat {
    let Some(d) = Design::read(seed) else { return Coat::from_seed(seed) };
    let [mut base, mut stripe, mut band] = FURS[usize::from(d.coat) % FURS.len()].map(c);
    if d.age == 2 {
        // An old cat goes grey, though never in front of others.
        let frost = c(0xa39e97);
        [base, stripe, band] = [base.mix(&frost, 0.14), stripe.mix(&frost, 0.10), band.mix(&frost, 0.16)];
    }
    let white = [0.0, 0.14, 0.28, 0.42, 0.58, 0.78, 1.6][usize::from(d.white.min(6))];
    let (point, dark) = (d.coat == POINTED, d.coat == 4 || d.coat == 5);
    let pink = d.coat < 2 || white > 0.4;
    Coat {
        base,
        stripe,
        band,
        alt: c(if d.coat == 1 || d.coat == 5 { 0xc9a684 } else { 0xb56a2c }),
        pattern: match d.pattern {
            2 => Pattern::Blotched,
            3 => Pattern::Ticked,
            _ => Pattern::Mackerel,
        },
        tabby: match d.pattern {
            _ if point => 0.0,
            0 | 4 => 0.1,
            _ if dark => 0.55,
            _ => 1.0,
        },
        white,
        tortie: d.pattern == 4,
        point,
        length: [0.92, 1.25, 1.75][usize::from(d.hair.min(2))],
        wire: 0.0,
        iris: c(EYES[usize::from(d.eyes) % EYES.len()]),
        nose: c(if pink { 0xc98078 } else if dark { 0x2a2322 } else { 0x8e4f48 }),
        pad: c(if pink { 0xb87870 } else { 0x2d2422 }),
    }
}

#[cfg(all(test, feature = "fur"))]
mod tests {
    use super::*;

    #[test]
    fn a_design_changes_the_coat_and_other_numbers_do_not() {
        let d = Design { coat: 4, white: 0, ..Design::default() };
        assert_ne!(coat(d.pack()).base, coat(Design { coat: 0, ..d }.pack()).base);
        assert_eq!(coat(5).base, Coat::from_seed(5).base);
    }
}
