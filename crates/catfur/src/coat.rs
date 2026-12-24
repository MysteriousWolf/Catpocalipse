//! Coats from (simplified) feline coat genetics: B (black pigment), D (dilution), A (agouti), T (tabby pattern),
//! O (orange, X-linked, so tortoiseshell needs two X), S (white spotting), C (colourpoint), L (hair length).
use bevy::color::{LinearRgba, Srgba};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern { Solid, Mackerel, Blotched, Ticked,
    /// Dogs: dark back over tan legs and face, dark bars on tan, patches on white, dark-tipped back.
    Saddle, Brindle, Patches, Sable,
    /// Red fox, on the dog's body. Also gives it slit pupils and a brush.
    Fox }

#[derive(Clone, PartialEq, Debug)]
pub struct Coat {
    pub base: LinearRgba, pub stripe: LinearRgba, pub band: LinearRgba, pub alt: LinearRgba,
    pub pattern: Pattern,
    /// Contrast of the tabby pattern; solid cats keep a ghost of it.
    pub tabby: f32,
    /// How far white has spread up from the paws, 0..1.
    pub white: f32,
    pub tortie: bool, pub point: bool,
    /// 1 is a shorthaired cat, 1.8 a longhaired one.
    pub length: f32,
    /// 0 smooth, 1 a terrier's wire hair with eyebrows and beard.
    pub wire: f32,
    pub iris: LinearRgba, pub nose: LinearRgba, pub pad: LinearRgba,
}
fn c(h: u32) -> LinearRgba { Srgba::rgb_u8((h >> 16) as u8, (h >> 8) as u8, h as u8).into() }

/// Small, stable random numbers: the same seed gives the same cat on every machine.
pub struct Rng(pub u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f32 / 4_294_967_296.0
    }
}

impl Coat {
    pub fn brown_tabby() -> Self {
        Self { base: c(0x6b5641), stripe: c(0x1a1410), band: c(0xb0936c), alt: c(0xb56a2c), pattern: Pattern::Mackerel, tabby: 1.0, white: 0.14, tortie: false, point: false, length: 1.0, wire: 0.0, iris: c(0x8a8650), nose: c(0x8a4c42), pad: c(0x2d2422) }
    }
    pub fn from_seed(seed: u32) -> Self {
        let mut r = Rng(seed.wrapping_mul(7919).wrapping_add(13));
        let (dilute, orange) = (r.f() < 0.24, r.f() < 0.26);
        let agouti = orange || r.f() < 0.58;
        let female = r.f() < 0.5;
        let tortie = !orange && female && r.f() < 0.24;
        let point = !orange && !tortie && r.f() < 0.06;
        let choc = !orange && r.f() < 0.08;
        let pt = r.f();
        let white = if r.f() < 0.5 { 0.0 } else if r.f() < 0.6 { 0.18 + r.f() * 0.25 } else { 0.45 + r.f() * 0.4 };
        let (mut base, mut stripe, mut band) = match (orange, agouti, dilute, choc) {
            (true, _, true, _) => (0xcfae8c, 0xb58b62, 0xe6d3ba),
            (true, _, _, _) => (0xc07a3a, 0x8f4a18, 0xe0ac70),
            (_, true, true, _) => (0x8c8a88, 0x585553, 0xb9b2a6),
            (_, true, _, true) => (0x86654a, 0x46301f, 0xb79a78),
            (_, true, _, _) => (0x6b5641, 0x1a1410, 0xb0936c),
            (_, _, true, _) => (0x5e5b5a, 0x524f4f, 0x777370),
            (_, _, _, true) => (0x3b271c, 0x2e1e15, 0x4e3527),
            _ => (0x171515, 0x0e0d0d, 0x282423),
        };
        if point { (base, stripe, band) = (0xcbb9a0, if dilute { 0x6c6968 } else { 0x35271f }, 0xe0d4c0); }
        let length = if r.f() < 0.16 { 1.55 + r.f() * 0.3 } else { 0.9 + r.f() * 0.25 };
        let eyes = [0x84874f, 0x9a773a, 0x7a8a64, 0xa06c36, 0x8d8852];
        let eye = eyes[(r.f() * 5.0) as usize % 5];
        let pink = orange || white > 0.4;
        Self {
            base: c(base), stripe: c(stripe), band: c(band), alt: c(if dilute { 0xc9a684 } else { 0xb56a2c }),
            pattern: if pt < 0.55 { Pattern::Mackerel } else if pt < 0.88 { Pattern::Blotched } else { Pattern::Ticked },
            tabby: if point { 0.0 } else if agouti { 1.0 } else { 0.1 }, white, tortie, point, length, wire: 0.0,
            iris: c(if point { 0x6c8bb4 } else { eye }),
            nose: c(if pink { 0xc98078 } else if agouti { 0x8e4f48 } else { 0x2a2322 }), pad: c(if pink { 0xb87870 } else { 0x2d2422 }),
        }
    }
    /// Dogs. `point` is the black mask, `band` the tan or pale parts.
    pub fn dog(n: &str) -> Option<Self> {
        let t = Self { base: c(0x856444), stripe: c(0x14100e), band: c(0xb08e66), pattern: Pattern::Solid, tabby: 0.0, white: 0.0, length: 1.0, iris: c(0x6e4220), nose: c(0x1c1819), pad: c(0x1f1b1b), ..Self::brown_tabby() };
        Some(match n {
            // The three kinds of the story.
            "terrier" => Self { pattern: Pattern::Saddle, stripe: c(0x2a2522), band: c(0x9c7650), wire: 1.0, length: 1.35, ..t },
            "mongrel" => Self { pattern: Pattern::Sable, white: 0.2, length: 1.45, ..t },
            "guard" => Self { base: c(0x7a5230), pattern: Pattern::Brindle, point: true, length: 0.6, white: 0.0, ..t },
            "fox" => Self { base: c(0xb8622a), stripe: c(0x15100f), band: c(0xd9c3a0), pattern: Pattern::Fox, length: 1.4, iris: c(0xc07a1c), ..t },
            "tan" => Self { point: true, length: 0.6, ..t },
            "black" => Self { base: c(0x171414), band: c(0x2a2422), length: 0.6, white: 0.16, ..t },
            "patches" => Self { base: c(0x5a3418), pattern: Pattern::Patches, white: 0.3, length: 0.7, ..t },
            "shepherd" => Self { pattern: Pattern::Saddle, length: 1.7, point: true, ..t },
            _ => return n.parse().ok().map(Self::dog_from_seed),
        })
    }
    /// Goes with `DogShape::from_seed`: the same seed gives the coat its kind usually wears.
    pub fn dog_from_seed(seed: u32) -> Self {
        let mut r = Rng(seed.wrapping_mul(6151).wrapping_add(29)); r.f();
        let kinds: [&[&str]; 3] = [&["mongrel", "shepherd", "patches", "tan", "black"], &["terrier", "terrier", "patches"], &["guard", "guard", "tan", "black"]];
        let k = kinds[seed as usize % 3]; let mut d = Self::dog(k[(r.f() * k.len() as f32) as usize % k.len()]).unwrap_or_else(Self::brown_tabby);
        d.length *= 0.85 + r.f() * 0.35; if d.white == 0.0 && r.f() < 0.4 { d.white = 0.1 + r.f() * 0.3; }
        d
    }
    /// A coat by name, for the viewer and for tests.
    pub fn named(n: &str) -> Option<Self> {
        let t = Self::brown_tabby();
        Some(match n {
            "tabby" => t,
            "blotched" => Self { pattern: Pattern::Blotched, white: 0.0, ..t },
            "ginger" => Self { base: c(0xc07a3a), stripe: c(0x8f4a18), band: c(0xe0ac70), nose: c(0xc98078), pad: c(0xb87870), iris: c(0x9a773a), white: 0.2, ..t },
            "black" => Self { base: c(0x171515), stripe: c(0x0e0d0d), band: c(0x282423), tabby: 0.1, white: 0.0, nose: c(0x2a2322), iris: c(0x9a773a), ..t },
            "tuxedo" => Self { white: 0.62, iris: c(0x84874f), nose: c(0xc98078), pad: c(0xb87870), ..Self::named("black")? },
            "white" => Self { white: 1.6, nose: c(0xc98078), pad: c(0xb87870), iris: c(0x7d9dbd), ..t },
            "grey" => Self { base: c(0x5e5b5a), stripe: c(0x524f4f), band: c(0x777370), tabby: 0.1, white: 0.0, nose: c(0x4a4448), iris: c(0xa06c36), ..t },
            "tortie" => Self { tortie: true, white: 0.0, ..Self::named("black")? },
            "calico" => Self { tortie: true, white: 0.7, nose: c(0xc98078), ..Self::named("black")? },
            "point" => Self { base: c(0xcbb9a0), stripe: c(0x35271f), band: c(0xe0d4c0), tabby: 0.0, point: true, white: 0.0, nose: c(0x3a2a26), iris: c(0x6c8bb4), ..t },
            "long" => Self { length: 1.75, ..t },
            _ => return n.parse().ok().map(Self::from_seed),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeds_are_stable_and_varied() {
        assert_eq!(Coat::from_seed(5), Coat::from_seed(5));
        let all: Vec<_> = (0..200).map(Coat::from_seed).collect();
        assert!(all.iter().any(|c| c.length > 1.5) && all.iter().any(|c| c.white == 0.0) && all.iter().any(|c| c.white > 0.45));
        assert!(all.iter().all(|c| !(c.tortie && c.point)));
        assert_eq!(Coat::dog("fox").map(|c| c.pattern), Some(Pattern::Fox));
        assert!((0..200).all(|s| Coat::dog_from_seed(s).pattern != Pattern::Fox), "a dog in a fox's coat");
        assert!(Coat::named("nonsense").is_none() && Coat::named("7") == Some(Coat::from_seed(7)));
    }
}
