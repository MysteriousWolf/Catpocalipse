//! Small deterministic random numbers, so the same seed always gives the same street.
#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self { Self(seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995) }
    pub fn next(&mut self) -> f32 { self.0 = self.0.wrapping_add(0x6D2B_79F5); let mut t = self.0; t = (t ^ (t >> 15)).wrapping_mul(t | 1); t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61)); ((t ^ (t >> 14)) >> 8) as f32 / 16_777_216.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.next() }
    pub fn int(&mut self, a: i32, b: i32) -> i32 { a + (self.next() * (b - a + 1) as f32) as i32 }
    pub fn chance(&mut self, p: f32) -> bool { self.next() < p }
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn h2(x: i32, y: i32) -> f32 { let mut n = (x as u32).wrapping_mul(374_761_393).wrapping_add((y as u32).wrapping_mul(668_265_263)); n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177); ((n ^ (n >> 16)) >> 8) as f32 / 16_777_216.0 }
/// Value noise, 0..1.
pub fn noise(x: f32, y: f32) -> f32 { let (i, j) = (x.floor(), y.floor()); let (f, g) = (x - i, y - j); let (u, v) = (f * f * (3.0 - 2.0 * f), g * g * (3.0 - 2.0 * g)); let (i, j) = (i as i32, j as i32); let a = h2(i, j) * (1.0 - u) + h2(i + 1, j) * u; let b = h2(i, j + 1) * (1.0 - u) + h2(i + 1, j + 1) * u; a * (1.0 - v) + b * v }
