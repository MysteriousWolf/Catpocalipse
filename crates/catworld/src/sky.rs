//! Time of day: sun, moon, sky light and exposure. The sky formula is the one in shaders/common.wesl, run here on the
//! CPU for a small environment map, because browsers cannot run Bevy's own environment map filter.
use bevy::{asset::RenderAssetUsages, camera::{Exposure, visibility::NoFrustumCulling}, light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, NotShadowCaster, NotShadowReceiver}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension}};
use crate::{WorldCamera, material::*, region::Look, rng::smooth, weather::Weather};

/// Local time in hours, and the season as the sun's declination in degrees (23 midsummer, -23 midwinter).
#[derive(Resource, Clone, Copy, Debug)]
pub struct TimeOfDay { pub hour: f32, pub declination: f32, /// Game hours per real second.
    pub rate: f32 }
impl Default for TimeOfDay { fn default() -> Self { Self { hour: 10.0, declination: 14.0, rate: 0.0 } } }
/// North is -z, east is +x.
pub fn sun_direction(t: &TimeOfDay) -> Vec3 {
    let (la, de, h) = (51f32.to_radians(), t.declination.to_radians(), ((t.hour - 12.0) * 15.0).to_radians());
    Vec3::new(-de.cos() * h.sin(), la.sin() * de.sin() + la.cos() * de.cos() * h.cos(), -(la.cos() * de.sin() - la.sin() * de.cos() * h.cos())).normalize()
}
/// The light of the day, computed once per change. Other crates may read it (eyes, fur).
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct DayLight { pub sun: Vec3, pub moon: Vec3, /// Colour times lux of the main light (sun or moon) at the ground.
    pub key: Vec3, pub key_dir: Vec3, /// Average radiance of the sky, cd/m2.
    pub ambient: Vec3, pub horizon: Vec3, pub ev100: f32, /// 0 day .. 1 night, when lamps are on.
    pub lamps: f32 }

const SUN_LUX: f32 = 125_000.0; const MIE: f32 = 5e-6;
const RAY: Vec3 = Vec3::new(5.8e-6, 13.5e-6, 33.1e-6); const OZO: Vec3 = Vec3::new(0.65e-6, 1.881e-6, 0.085e-6);
fn ex(v: Vec3) -> Vec3 { Vec3::new(v.x.exp(), v.y.exp(), v.z.exp()) }
fn airmass(mu: f32) -> f32 { let m = mu.max(-0.05); 1.0 / (m + 0.15 * (93.885 - m.clamp(-1.0, 1.0).acos().to_degrees()).max(0.5).powf(-1.253)) }
fn transmittance(h: f32, mu: f32, mie: f32) -> Vec3 { let a = airmass(mu); ex(-(RAY * 8000.0 * (-h / 8000.0).exp() * a + Vec3::splat(mie * 1.1 * 1200.0 * (-h / 1200.0).exp() * a) + OZO * 25000.0 * a.min(12.0) * 0.6)) }
fn sky_clear(dir: Vec3, sun: Vec3, mie: f32) -> Vec3 {
    let mu = dir.y.max(0.012); let c = dir.dot(sun); let l = 8000.0 * 3.2 * airmass(mu).min(14.0); let n = 10; let pr = 0.0597 * (1.0 + c * c); let g = 0.78f32; let pm = 0.1194 * (1.0 - g * g) * (1.0 + c * c) / ((2.0 + g * g) * (1.0 + g * g - 2.0 * g * c).max(1e-3).powf(1.5));
    let (mut sum, mut od, mut prev) = (Vec3::ZERO, Vec3::ZERO, 0.0); let below = smooth(-0.26, 0.02, sun.y);
    for i in 0..n {
        let f = (i as f32 + 0.5) / n as f32; let s = f * f * l; let ds = s - prev; prev = s; let h = s * mu; let (dr, dm) = ((-h / 8000.0).exp(), (-h / 1200.0).exp()); od += (RAY * dr + Vec3::splat(mie * 1.1 * dm)) * ds;
        let lit = transmittance(h, sun.y + h * 6e-6, mie) * { let dip = (h * 3.14e-7).sqrt(); smooth(-0.07 - dip, 0.05 - dip, sun.y) };
        sum += (RAY * dr * (lit * pr + transmittance(h, sun.y.max(0.05), mie) * 0.045 * below) + lit * (mie * dm) * (pm + 0.03 * below)) * ex(-od) * ds;
    }
    sum
}
fn half(x: f32) -> u16 { let b = x.clamp(0.0, 65000.0).to_bits(); let e = (b >> 23 & 255) as i32 - 112; if e <= 0 { 0 } else { ((e as u32) << 10 | b >> 13 & 1023) as u16 } }
fn cube_dir(face: usize, x: usize, y: usize, n: usize) -> Vec3 { let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0; let v = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0; match face { 0 => Vec3::new(1.0, -v, -u), 1 => Vec3::new(-1.0, -v, u), 2 => Vec3::new(u, 1.0, v), 3 => Vec3::new(u, -1.0, -v), 4 => Vec3::new(u, -v, 1.0), _ => Vec3::new(-u, -v, -1.0) }.normalize() }
fn cube(n: u32, mips: u32) -> Image {
    let mut i = Image::new_uninit(Extent3d { width: n, height: n, depth_or_array_layers: 6 }, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::default()); let mut len = 0; for m in 0..mips { len += ((n >> m) * (n >> m)) as usize * 6 * 8; } i.data = Some(vec![0; len]);
    // No COPY_DST: with it Bevy writes a changed picture into the old texture, but only its sharpest level, and rough
    // things would stay lit by the hour the game began. Without it a new texture with all levels is made.
    i.texture_descriptor.mip_level_count = mips; i.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING; i.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() }); i
}
fn cos_blur(src: &[(Vec3, Vec3)], d: Vec3, p: f32) -> Vec3 { let (mut s, mut w) = (Vec3::ZERO, 0.0); for (q, c) in src { let k = d.dot(*q); if k > 0.0 { let k = k.powf(p); s += *c * k; w += k; } } s / w.max(1e-6) }

/// Works out the light for a time and weather and, if given, fills the two cube maps (diffuse 8, specular 32 with 6 levels).
pub fn daylight(t: &TimeOfDay, w: &Weather, ground: Vec3, out: Option<(&mut Vec<u8>, &mut Vec<u8>)>) -> DayLight {
    let sun = sun_direction(t); let moon = Vec3::new(-sun.x * 0.8 + 0.25, (-sun.y * 0.8 + 0.12).max(0.25), sun.z.abs() * 0.7 + 0.2).normalize(); let mie = MIE * (1.0 + 5.0 * w.haze + 2.0 * w.cloud);
    let through = 1.0 - 0.985 * smooth(0.35, 0.92, w.cloud); let night = smooth(0.0, -0.14, sun.y); let direct = transmittance(0.0, sun.y, mie) * SUN_LUX * smooth(-0.03, 0.03, sun.y);
    let moonlight = Vec3::new(0.62, 0.78, 1.0) * 1.5 * night * (1.0 - 0.8 * smooth(0.4, 0.95, w.cloud)); let night_sky = Vec3::new(0.022, 0.034, 0.062) * night + Vec3::new(14.0, 20.0, 34.0) * (23.0 * sun.y.min(0.0)).exp(); // the second term is the long fade of dusk
    let mut dirs = Vec::new(); for f in 0..6 { for y in 0..16 { for x in 0..16 { dirs.push(cube_dir(f, x, y, 16)); } } }
    let clear: Vec<Vec3> = dirs.iter().map(|d| if d.y > 0.0 { sky_clear(*d, sun, mie) * SUN_LUX + night_sky } else { Vec3::ZERO }).collect();
    let mut sky_e = Vec3::ZERO; let mut wsum = 0.0; for (d, c) in dirs.iter().zip(&clear) { if d.y > 0.0 { sky_e += *c * d.y; wsum += d.y; } } let mean = sky_e / wsum;
    // Cloud light: what the sun and the clear sky send down, spread evenly and brighter overhead.
    let cloud_l = (direct * sun.y.max(0.0) * 0.26 + mean * std::f32::consts::PI * 0.55) / std::f32::consts::PI * (1.0 - 0.45 * w.rain) + Vec3::new(0.05, 0.045, 0.04) * night; let ov = smooth(0.25, 0.95, w.cloud);
    let sky = |d: Vec3, c: Vec3| c.lerp(cloud_l * (1.0 + 2.0 * d.y.max(0.0)) / 2.3, ov);
    let ambient = mean.lerp(cloud_l, ov); let key = if sun.y > -0.03 { direct * through } else { moonlight }; let key_dir = if sun.y > -0.03 { sun } else { moon };
    let bounce = ground * (key * key_dir.y.max(0.0) / std::f32::consts::PI + ambient) * 0.75;
    let src: Vec<(Vec3, Vec3)> = dirs.iter().zip(&clear).map(|(d, c)| (*d, if d.y > 0.0 { sky(*d, *c) } else { bounce })).collect();
    let mut hor = Vec3::ZERO; for k in 0..12 { let a = k as f32 * std::f32::consts::FRAC_PI_6; let d = Vec3::new(a.cos(), 0.06, a.sin()).normalize(); hor += sky(d, sky_clear(d, sun, mie) * SUN_LUX + night_sky) / 12.0; }
    // What lights matt things. Down here half the horizon is walls, hedges and ground that send warm light back, and the
    // eye takes some of the blue out of shade. Only the mirror level below keeps the plain sky.
    let soft = |d: Vec3, c: Vec3| { let grey = Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722))); if d.y > 0.0 { grey.lerp(c, 0.42).lerp(bounce, 0.60 * smooth(0.55, 0.0, d.y)) } else { grey.lerp(c, 0.8) } };
    if let Some((dif, spec)) = out {
        let put = |v: &mut Vec<u8>, c: Vec3| for k in [half(c.x), half(c.y), half(c.z), half(1.0)] { v.extend(k.to_le_bytes()) }; dif.clear(); spec.clear();
        let coarse: Vec<(Vec3, Vec3)> = src.iter().map(|(d, c)| (*d, soft(*d, *c))).collect();
        for f in 0..6 { for y in 0..8 { for x in 0..8 { put(dif, cos_blur(&coarse, cube_dir(f, x, y, 8), 1.0)); } } }
        for f in 0..6 { for m in 0..6 { let n = 32usize >> m; for y in 0..n { for x in 0..n { let d = cube_dir(f, x, y, n); put(spec, if m == 0 { if d.y > 0.0 { sky(d, sky_clear(d, sun, mie) * SUN_LUX + night_sky) } else { bounce } } else { cos_blur(&coarse, d, [0.0, 180.0, 60.0, 18.0, 6.0, 2.0][m]) }); } } } }
    }
    // Exposure follows the light but not all the way, so noon stays bright and night stays dark.
    let low = if sun.y > -0.03 { 0.42 * smooth(-0.03, 0.22, sun.y) } else { 0.42 }; let e = key * key_dir.y.max(low) + ambient * std::f32::consts::PI; let l = e.dot(Vec3::new(0.2126, 0.7152, 0.0722)) * 0.18 / std::f32::consts::PI; let ev = (l.max(1e-4) * 8.0).log2();
    let ev100 = ev + (13.0 - ev).max(0.0) * 0.12 - 1.62 + 1.75 * smooth(0.4, 0.95, w.cloud) * (1.0 - night) + 2.5 * smooth(0.16, -0.04, sun.y) * smooth(-0.30, -0.10, sun.y);
    DayLight { sun, moon, key, key_dir, ambient, horizon: hor, ev100, lamps: smooth(0.06, -0.05, sun.y) }
}

#[derive(Component)] pub struct KeyLight;
#[derive(Component)] pub struct SkyDome;
#[derive(Resource)] pub struct SkyMaps { dif: Handle<Image>, spec: Handle<Image>, last: Vec4 }

pub fn setup(mut c: Commands, mut im: ResMut<Assets<Image>>, mut me: ResMut<Assets<Mesh>>, mut ma: ResMut<Assets<SkyMaterial>>, q: Res<crate::Quality>) {
    c.insert_resource(SkyMaps { dif: im.add(cube(8, 1)), spec: im.add(cube(32, 6)), last: Vec4::splat(-99.0) }); c.insert_resource(DirectionalLightShadowMap { size: [1024, 2048, 2048][q.0.min(2) as usize] });
    let (n, near, far) = [(1, 6.0, 14.0), (3, 4.0, 45.0), (4, 3.5, 80.0)][q.0.min(2) as usize];
    c.spawn((KeyLight, DirectionalLight { shadow_maps_enabled: true, contact_shadows_enabled: q.0 >= 2, shadow_depth_bias: 0.012, shadow_normal_bias: 1.1, ..default() }, CascadeShadowConfigBuilder { num_cascades: n, minimum_distance: 0.05, first_cascade_far_bound: near, maximum_distance: far, overlap_proportion: 0.25 }.build(), Transform::default()));
    let mut b = crate::mesher::Builder::new(); let m = crate::mesher::Mat::new(0, Vec3::ONE, 0.0); let h = 1.0; let q = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * h;
    b.quad([q(-1.0, -1.0, 0.0), q(1.0, -1.0, 0.0), q(1.0, 1.0, 0.0), q(-1.0, 1.0, 0.0)], [Vec2::ZERO; 4], m); // full-screen, placed by the shader
    c.spawn((SkyDome, Mesh3d(me.add(b.build())), MeshMaterial3d(ma.add(SkyMaterial { world: default() })), NoFrustumCulling, NotShadowCaster, NotShadowReceiver, Transform::default()));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(time: Res<Time>, mut t: ResMut<TimeOfDay>, w: Res<Weather>, look: Res<Look>, mut maps: ResMut<SkyMaps>, mut im: ResMut<Assets<Image>>, mut day: ResMut<DayLight>, mut st: ResMut<WorldState>, mut key: Query<(&mut DirectionalLight, &mut Transform), With<KeyLight>>,
    mut cams: Query<(Entity, Option<&mut Exposure>, Option<&mut DistanceFog>, Option<&mut EnvironmentMapLight>), With<WorldCamera>>, mut c: Commands) {
    t.hour = (t.hour + t.rate * time.delta_secs()).rem_euclid(24.0); let id = Vec4::new(t.hour * 40.0, w.cloud * 40.0, w.haze * 20.0, w.rain * 20.0 + t.declination * 8.0).round();
    if id != maps.last {
        maps.last = id; let (mut a, mut b) = (Vec::new(), Vec::new()); *day = daylight(&t, &w, look.0.ground_bounce, Some((&mut a, &mut b)));
        for (h, d) in [(&maps.dif, a), (&maps.spec, b)] { if let Some(mut i) = im.get_mut(h) { i.data = Some(d); } }
    }
    let d = *day; let u = &mut st.0; u.sun = d.sun.extend(SUN_LUX); u.moon = d.moon.extend(smooth(0.0, -0.14, d.sun.y)); u.ambient = d.ambient.extend(d.lamps.clamp(0.0, 1.0)); 
    let lux = d.key.max_element().max(1e-4); for (mut l, mut tr) in &mut key { l.illuminance = lux; l.color = Color::linear_rgb(d.key.x / lux, d.key.y / lux, d.key.z / lux); *tr = Transform::default().looking_to(-d.key_dir, Vec3::Y); }
    let ev = d.ev100 + look.0.exposure; let ex = Exposure { ev100: ev }; let k = ex.exposure(); let vis = 1.0 / (1.0 / 5200.0 + w.fog * w.fog / 26.0 + w.rain / 620.0 + w.haze / 900.0);
    let fc = d.horizon.lerp(d.ambient, 0.45) * look.0.fog_tint * k; let col = Color::linear_rgb(fc.x, fc.y, fc.z);
    for (e, x, f, m) in &mut cams {
        if let Some(mut x) = x { *x = ex; } else { c.entity(e).insert(ex); }
        let fog = DistanceFog { color: col, directional_light_color: Color::NONE, directional_light_exponent: 8.0, falloff: FogFalloff::Exponential { density: 1.0 / vis } }; if let Some(mut f) = f { *f = fog; } else { c.entity(e).insert(fog); }
        if m.is_none() { c.entity(e).insert(EnvironmentMapLight { diffuse_map: maps.dif.clone(), specular_map: maps.spec.clone(), intensity: 3.7, ..default() }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_changed_sky_replaces_every_level() { let i = cube(32, 6); assert_eq!(i.texture_descriptor.mip_level_count, 6); assert!(!i.texture_descriptor.usage.contains(TextureUsages::COPY_DST)); }
    /// Light from all round on a wall in the shade at noon: a little cool, not blue.
    #[test]
    fn shade_is_not_blue() {
        let (mut a, mut b) = (Vec::new(), Vec::new()); daylight(&TimeOfDay::default(), &Weather::default(), Vec3::new(0.16, 0.15, 0.10), Some((&mut a, &mut b)));
        let f = |i: usize| { let h = u16::from_le_bytes([a[i], a[i + 1]]) as i32; f32::from_bits((((h >> 10) + 112) << 23 | (h & 1023) << 13) as u32) }; let at = 5 * 64 * 8 + (4 * 8 + 4) * 8; assert!(f(at + 4) / f(at) < 1.45, "blue over red {}", f(at + 4) / f(at));
    }
}
