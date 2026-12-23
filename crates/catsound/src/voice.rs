//! Who is speaking: every animal has its own voice, worked out from its number,
//! age and size, and always the same.

use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Cat,
    Dog,
    Songbird,
    Pigeon,
    Gull,
    Crow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    pub species: Species,
    pub id: u32,
    /// 0 newborn, 1 grown up. Above 1 an old animal, up to 2.
    pub age: f32,
    /// Pitch against the recordings: 1 is a normal grown animal.
    pub pitch: f32,
    /// Size of the mouth and throat, as it is heard: above 1 is smaller.
    pub body: f32,
    /// Speed of speaking.
    pub pace: f32,
    /// 0 clear, 1 hoarse.
    pub rough: f32,
    /// How far the melody swings: 1 as recorded.
    pub lilt: f32,
    /// Dull to bright, in dB.
    pub tone: f32,
    /// Speed of the purr: 1 as recorded.
    pub purr: f32,
}

impl Voice {
    /// `size` is 1 for a normal grown animal of the species, with 0.6 a small
    /// and 1.5 a very big one. The size of a kitten comes from its age.
    pub fn new(species: Species, id: u32, age: f32, size: f32) -> Voice {
        let ok = |x: f32, lo: f32, hi: f32| if x.is_finite() { x.clamp(lo, hi) } else { 1.0 };
        let (age, size) = (ok(age, 0.0, 2.0), ok(size, 0.5, 1.8));
        let mut r = Rng::new(id as u64 ^ (species as u64) << 40 ^ 0x51DE);
        let young = 1.0 - age.min(1.0);
        let old = (age - 1.0).max(0.0);
        // Bigger animals have deeper voices; the throat grows less than the pitch falls.
        let small = size.powf(-0.55);
        // Dogs differ far more in size than cats, so a little more spread there.
        let wide = if species == Species::Dog { 1.3 } else { 1.0 };
        Voice {
            species,
            id,
            age,
            pitch: small * 2f32.powf(r.bell() * 0.30 * wide + young * 0.75 - old * 0.12),
            body: small.powf(0.6) * 2f32.powf(r.bell() * 0.14 * wide + young * 0.42),
            pace: 2f32.powf(r.bell() * 0.25 + young * 0.35 - old * 0.25),
            rough: (r.unit().powi(3) * 0.35 + old * 0.35).min(1.0),
            lilt: 1.0 + r.bell() * 0.35 + young * 0.2,
            tone: r.bell() * 3.0 - old * 2.0,
            purr: small.powf(0.3) * 2f32.powf(r.bell() * 0.16 + young * 0.1),
        }
    }

    pub fn is_kitten(&self) -> bool {
        self.age < 0.45
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_stay_and_differ() {
        let v = |id| Voice::new(Species::Cat, id, 1.0, 1.0);
        assert_eq!(v(7), v(7));
        let mut p: Vec<f32> = (0..40).map(|i| v(i).pitch).collect();
        p.sort_by(f32::total_cmp);
        assert!(p[0] > 0.7 && p[39] < 1.4, "{p:?}");
        assert!(p[35] / p[4] > 1.15, "{p:?}");
    }

    #[test]
    fn kittens_are_higher_and_smaller() {
        for id in 0..30 {
            let (k, c) = (Voice::new(Species::Cat, id, 0.1, 1.0), Voice::new(Species::Cat, id, 1.0, 1.0));
            assert!(k.pitch > c.pitch * 1.4 && k.body > c.body * 1.2);
            let big = Voice::new(Species::Cat, id, 1.0, 1.4);
            assert!(big.pitch < c.pitch && big.body < c.body);
        }
    }

    #[test]
    fn nonsense_is_pulled_into_range() {
        let v = Voice::new(Species::Dog, 1, f32::NAN, f32::INFINITY);
        assert!(v.pitch.is_finite() && v.body.is_finite());
    }
}
