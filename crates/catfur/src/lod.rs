//! How much fur a cat gets. All numbers are estimates made without a real GPU: tune them on hardware.

/// Budget of one level of detail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Budget {
    /// Index of the baked skin mesh: 17000, 6500, 1900 and 620 triangles.
    pub skin: usize,
    /// Simulated guide hairs; 0 is a still coat.
    pub guides: usize,
    pub strands: usize, pub segments: u32,
    /// Undercoat layers.
    pub shells: u32,
}
pub const NEAR: usize = 0;
pub const MID: usize = 1;
pub const FAR: usize = 2;
pub const TINY: usize = 3;

/// `BUDGETS[quality][level]`: quality 0 phone, 1 laptop, 2 desktop; level near, mid, far, tiny.
/// Vertices per cat are about 2 * (segments + 1) * strands + shells * skin vertices.
pub const BUDGETS: [[Budget; 4]; 3] = [
    [
        Budget { skin: 1, guides: 768, strands: 14_000, segments: 3, shells: 9 },
        Budget { skin: 2, guides: 256, strands: 2_500, segments: 2, shells: 6 },
        Budget { skin: 2, guides: 0, strands: 0, segments: 0, shells: 3 },
        Budget { skin: 3, guides: 0, strands: 0, segments: 0, shells: 0 },
    ],
    [
        Budget { skin: 0, guides: 2048, strands: 48_000, segments: 4, shells: 11 },
        Budget { skin: 1, guides: 768, strands: 9_000, segments: 3, shells: 8 },
        Budget { skin: 2, guides: 0, strands: 0, segments: 0, shells: 5 },
        Budget { skin: 3, guides: 0, strands: 0, segments: 0, shells: 0 },
    ],
    [
        Budget { skin: 0, guides: 4096, strands: 150_000, segments: 5, shells: 13 },
        Budget { skin: 1, guides: 1536, strands: 20_000, segments: 4, shells: 10 },
        Budget { skin: 2, guides: 0, strands: 0, segments: 0, shells: 6 },
        Budget { skin: 3, guides: 0, strands: 0, segments: 0, shells: 1 },
    ],
];
/// A level is used while the cat (half a metre) fills at least this share of the picture's height.
pub const COVER: [[f32; 3]; 3] = [[0.5, 0.16, 0.045], [0.36, 0.12, 0.035], [0.27, 0.085, 0.025]];
/// How many cats may be near at once; the next ones get the mid level.
pub const MAX_NEAR: [usize; 3] = [1, 2, 4];
/// Same for near and mid together.
pub const MAX_SIMULATED: [usize; 3] = [4, 8, 16];

/// Share of the picture's height taken by a cat at `dist` metres. `tan` is the tangent of half the vertical field of view.
pub fn cover(dist: f32, scale: f32, tan: f32) -> f32 { 0.25 * scale / (dist.max(0.05) * tan) }

/// Level for a cover value. A cat only drops a level once it is 15 % below the limit, so it does not flicker.
pub fn level(cover: f32, quality: usize, now: Option<usize>) -> usize {
    let lim = COVER[quality.min(2)];
    let at = |c: f32| lim.iter().position(|&l| c >= l).unwrap_or(TINY);
    let new = at(cover);
    match now { Some(n) if new > n => n.max(at(cover / 0.85)), _ => new }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn farther_is_never_finer() {
        for q in 0..3 {
            let mut last = 0;
            for i in 1..400 { let l = level(cover(i as f32 * 0.1, 1.0, 0.41), q, None); assert!(l >= last); last = l; }
            assert_eq!(last, TINY);
            assert_eq!(level(cover(0.6, 1.0, 0.41), q, None), NEAR);
        }
    }
    #[test]
    fn levels_do_not_flicker() {
        let edge = COVER[1][0];
        assert_eq!(level(edge * 0.95, 1, Some(NEAR)), NEAR);
        assert_eq!(level(edge * 0.95, 1, Some(MID)), MID);
        assert_eq!(level(edge * 0.8, 1, Some(NEAR)), MID);
    }
    #[test]
    fn budgets_fit_the_vertex_format() {
        for b in BUDGETS.iter().flatten() { assert!(b.segments <= 7 && b.strands < 1 << 28 && b.guides < 1 << 16); }
    }
}
