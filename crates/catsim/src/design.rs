//! A cat somebody designed, packed into the one number that stands for its looks everywhere: in saves, on the
//! network and on the screen. Every other cat has a small number there, and chance draws the rest.

/// Set in a number that holds a design.
const DESIGNED: u32 = 1 << 31;

/// Every field counts from 0 and stays below its entry in [`Design::STEPS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Design {
    /// Which fur colour.
    pub coat: u8,
    /// Which markings.
    pub pattern: u8,
    /// How far white has spread, from none to all over.
    pub white: u8,
    /// Short, medium, long.
    pub hair: u8,
    /// Which eye colour.
    pub eyes: u8,
    /// Lean to round.
    pub build: u8,
    /// Young, grown, old.
    pub age: u8,
    /// Deep to high.
    pub voice: u8,
}

/// The parts of a design, in the order they are packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trait {
    Coat,
    Pattern,
    White,
    Hair,
    Eyes,
    Build,
    Age,
    Voice,
}
impl Trait {
    pub const ALL: [Self; 8] = [Self::Coat, Self::Pattern, Self::White, Self::Hair, Self::Eyes, Self::Build, Self::Age, Self::Voice];
    /// How many choices there are.
    pub const fn steps(self) -> u8 {
        match self {
            Self::Coat => 8,
            Self::Pattern => 5,
            Self::White => 7,
            Self::Hair => 3,
            Self::Eyes => 6,
            Self::Build | Self::Voice => 7,
            Self::Age => 3,
        }
    }
}

impl Default for Design {
    fn default() -> Self {
        Self { coat: 0, pattern: 1, white: 2, hair: 0, eyes: 1, build: 3, age: 1, voice: 3 }
    }
}

impl Design {
    /// The design in a cat's number, if somebody made one. Never out of range, whatever the network sent.
    pub fn read(looks: u32) -> Option<Self> {
        if looks & DESIGNED == 0 {
            return None;
        }
        let mut design = Self::default();
        for (i, which) in Trait::ALL.into_iter().enumerate() {
            design.set(which, (looks >> (i * 3) & 7) as u8);
        }
        Some(design)
    }
    pub fn pack(&self) -> u32 {
        Trait::ALL.into_iter().enumerate().fold(DESIGNED, |all, (i, which)| all | u32::from(self.get(which)) << (i * 3))
    }
    /// Any design, the same for the same number.
    pub fn random(n: u32) -> Self {
        let mut r = crate::math::Rng::new(n ^ 0x0dd_ca75);
        let mut design = Self::default();
        for which in Trait::ALL {
            design.set(which, r.int(0, i32::from(which.steps()) - 1) as u8);
        }
        design
    }
    pub fn get(&self, which: Trait) -> u8 {
        match which {
            Trait::Coat => self.coat,
            Trait::Pattern => self.pattern,
            Trait::White => self.white,
            Trait::Hair => self.hair,
            Trait::Eyes => self.eyes,
            Trait::Build => self.build,
            Trait::Age => self.age,
            Trait::Voice => self.voice,
        }
    }
    /// Too much becomes the most there is.
    pub fn set(&mut self, which: Trait, value: u8) {
        let slot = match which {
            Trait::Coat => &mut self.coat,
            Trait::Pattern => &mut self.pattern,
            Trait::White => &mut self.white,
            Trait::Hair => &mut self.hair,
            Trait::Eyes => &mut self.eyes,
            Trait::Build => &mut self.build,
            Trait::Age => &mut self.age,
            Trait::Voice => &mut self.voice,
        };
        *slot = value.min(which.steps() - 1);
    }
    pub fn years(&self) -> f64 {
        [1.4, 4.0, 11.5][usize::from(self.age.min(2))]
    }
    /// -1 lean, 0 average, 1 round.
    pub fn girth(&self) -> f64 {
        f64::from(self.build) / 3.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_survives_its_number() {
        for n in 0..500 {
            let d = Design::random(n);
            assert_eq!(Design::read(d.pack()), Some(d));
        }
        assert_eq!(Design::read(1_000_000), None);
    }

    #[test]
    fn nonsense_from_outside_becomes_some_cat() {
        for looks in [u32::MAX, DESIGNED, 0xdead_beef] {
            let d = Design::read(looks).expect("the mark is set");
            assert!(Trait::ALL.iter().all(|t| d.get(*t) < t.steps()));
        }
    }
}
