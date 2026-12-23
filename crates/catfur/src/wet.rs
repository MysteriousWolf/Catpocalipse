//! How wet each part of the coat is, and how it dries.

/// Regions of the coat, in the order the shaders use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Region { Back, Belly, Head, Tail, ForeLegs, HindLegs }
pub const REGIONS: [Region; 6] = [Region::Back, Region::Belly, Region::Head, Region::Tail, Region::ForeLegs, Region::HindLegs];

/// Height of each region over the ground in a standing cat, metres, and its share of falling rain.
const HEIGHT: [f32; 6] = [0.22, 0.15, 0.27, 0.2, 0.06, 0.06];
const RAIN: [f32; 6] = [1.0, 0.25, 0.9, 0.8, 0.45, 0.45];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Wetness {
    /// 0 dry, 1 soaked.
    pub wet: [f32; 6],
    /// Fur that has just dried stands out; it settles again after a while.
    pub fluff: [f32; 6],
}
impl Wetness {
    pub fn all(w: f32) -> Self { Self { wet: [w; 6], ..Default::default() } }
    pub fn get(&self, r: Region) -> f32 { self.wet[r as usize] }
    pub fn mean(&self) -> f32 { self.wet.iter().sum::<f32>() / 6.0 }
    /// Rain of `rate` 0 (none) to 1 (cloudburst) for `dt` seconds. A cloudburst soaks the back in about 20 s.
    pub fn rain(&mut self, dt: f32, rate: f32) {
        for (w, k) in self.wet.iter_mut().zip(RAIN) { *w += (1.0 - *w) * (1.0 - (-dt * rate * k * 0.12).exp()); }
    }
    /// Standing or swimming in water that reaches `depth` metres above the ground under the cat.
    pub fn wade(&mut self, dt: f32, depth: f32) {
        for (w, h) in self.wet.iter_mut().zip(HEIGHT) {
            let under = ((depth - h + 0.04) / 0.08).clamp(0.0, 1.0);
            *w = w.max((*w + dt * 3.0 * under).min(under));
        }
    }
    /// Shaking throws off most of the loose water, least from the legs.
    pub fn shake(&mut self) {
        for (i, w) in self.wet.iter_mut().enumerate() { let n = *w * if i < 4 { 0.55 } else { 0.8 }; self.fluff[i] = (self.fluff[i] + (*w - n) * 0.8).min(1.0); *w = n; }
    }
    /// Drying: `warmth` 0 in cold damp air to 1 by a fire. Fur fluffs out as it dries and settles in about a minute.
    pub fn dry(&mut self, dt: f32, warmth: f32) {
        for (w, f) in self.wet.iter_mut().zip(&mut self.fluff) {
            let n = (*w - dt * (0.004 + 0.03 * warmth)).max(0.0);
            *f = (*f + (*w - n) * 1.4 * (1.0 - *w)).min(1.0) * (-dt / 60.0).exp();
            *w = n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rain_soaks_the_back_first() {
        let mut w = Wetness::default();
        for _ in 0..600 { w.rain(1.0 / 60.0, 1.0); }
        assert!(w.get(Region::Back) > 0.6 && w.get(Region::Back) > 2.0 * w.get(Region::Belly));
        for _ in 0..60000 { w.rain(1.0 / 60.0, 1.0); }
        assert!(w.wet.iter().all(|&x| x <= 1.0));
    }
    #[test]
    fn wading_wets_the_legs_only() {
        let mut w = Wetness::default();
        for _ in 0..120 { w.wade(1.0 / 60.0, 0.09); }
        assert!(w.get(Region::ForeLegs) > 0.8 && w.get(Region::Back) == 0.0 && w.get(Region::Head) == 0.0);
    }
    #[test]
    fn dries_with_a_fluffy_spell() {
        let mut w = Wetness::all(1.0);
        w.shake();
        assert!(w.mean() < 0.7);
        let mut top = 0.0f32;
        for _ in 0..60 * 300 { w.dry(1.0 / 60.0, 0.5); top = top.max(w.fluff[0]); }
        assert!(w.mean() == 0.0 && top > 0.3 && w.fluff[0] < 0.1);
    }
}
