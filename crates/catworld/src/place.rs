//! Puts every item of the town into the world, with detail levels that cross-fade by distance.
//! Things that repeat share meshes. The detailed version of a building is only made once the camera comes near.
use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use crate::{Quality, Shared, WorldCamera, house, layout::*, mesher::Builder, plants, props, region::{Profile, Regions, Species, pick}, rng::Rng, town_props, trees};

/// Attached to everything drawn for `town.items[0]`, so that the game can hide a broken fence or move a toppled pot.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemRef(pub usize);
/// A street lamp's light; switched by the time of day.
#[derive(Component)]
pub struct LampLight;
/// Buildings whose detailed mesh is made on demand: item, position, distance at which it is wanted.
#[derive(Resource, Default)]
pub struct Buildings(Vec<(usize, Vec2, f32, Option<Entity>)>);

pub(crate) fn range(a: f32, b: f32) -> VisibilityRange { let m = |x: f32| if x <= 0.0 { 0.0..0.0 } else { x * 0.93..x * 1.07 }; VisibilityRange { start_margin: m(a), end_margin: m(b), use_aabb: false } }
fn reach(q: Quality) -> f32 { [0.55, 1.0, 1.7][q.0.min(2) as usize] }
fn building(it: &Item, p: &Profile, near: bool) -> Mesh { match it.kind { ItemKind::House => house::house(it, p, near), ItemKind::Extension => house::extension(it, p, near), ItemKind::Shop => town_props::shop(it, p, near), _ => town_props::flats(it, p, near) } }

pub fn items(c: &mut Commands, me: &mut Assets<Mesh>, l: &Layout, regions: &Regions, s: &Shared, q: Quality) {
    let k = reach(q); let mut trees: HashMap<(Species, u32), [[Handle<Mesh>; 3]; 2]> = default(); let mut bushes: HashMap<(u32, u32), [[Handle<Mesh>; 2]; 2]> = default(); let mut cache: HashMap<(ItemKind, i32, i32, i32, u32), [Option<Handle<Mesh>>; 3]> = default(); let mut far = Buildings::default(); let mut birch = false; let paths = &l.trails;
    for (id, it) in l.items.iter().enumerate() {
        use ItemKind::*; let t = it.transform(); let prof = regions.at(it.xz()); let r = &mut Rng::new((it.seed * 1e5) as u32 + id as u32 * 7 + 77); let n = (it.seed * 4096.0) as u32; let tag = ItemRef(id);
        // Repeating things come in a few variants per size.
        let kinds = match it.kind { Fence | Picket | Crate | Box | Pot => 6, Wall | Hedge | Car | Container | Tyres | Shed | Planter => 4, Bottle | Gnome | Bough | Bowl | Mailbox | Bin | Trellis => 3, _ => 2 }; let mut it2 = it.clone(); let v = n % kinds; if it.kind != Bough { it2.seed = (v as f32 + 0.37) / kinds as f32; } let round = |x: f32| (x * 50.0).round() as i32; let key = (it.kind, round(it.w), round(it.h), round(it.d), v + 100 * prof.style); let it2 = &it2;
        let solid = |c: &mut Commands, m: Handle<Mesh>, v: VisibilityRange| { c.spawn((tag, Mesh3d(m), MeshMaterial3d(s.solid.clone()), t, v)); };
        let bush = |me: &mut Assets<Mesh>, bushes: &mut HashMap<(u32, u32), [[Handle<Mesh>; 2]; 2]>, key: (u32, u32)| bushes.entry(key).or_insert_with(|| [false, true].map(|far| { let p = plants::bush(key.0, key.1, far, None); [me.add(p.leaf), me.add(p.bark)] })).clone();
        match it.kind {
            House | Extension | Shop | Flats => { let near = if it.kind == Flats { 20.0 } else { 24.0 } * k; solid(c, me.add(building(it, &prof, false)), range(near, 500.0)); far.0.push((id, it.xz(), near, None)); }
            Porch | Shed | Fence | Picket | Wall | Car => {
                let h = cache.entry(key).or_insert_with(|| { let f = |near: bool| match it.kind { Porch => house::porch(it2, &prof, near), Shed => house::shed(it2, near), Fence => props::fence(it2, near), Picket => props::picket(it2, &prof, near), Wall => props::wall(it2, &prof, near), _ => town_props::car(it2, &prof, near) }; [Some(me.add(f(true))), Some(me.add(f(false))), None] }); let cut = k * match it.kind { Porch | Car => 18.0, Shed => 16.0, Fence => 14.0, _ => 9.0 }; let (a, b) = (h[0].clone().unwrap(), h[1].clone().unwrap()); solid(c, a, range(0.0, cut)); solid(c, b, range(cut, 260.0));
            }
            Hedge => { let gap = it.holes.iter().fold(0, |a: i32, h| a.wrapping_mul(31).wrapping_add((h.x * 50.0).round() as i32 + 1000)) as u32; let h = cache.entry((key.0, key.1, key.2, key.3, key.4.wrapping_add(gap.wrapping_mul(10_007)))).or_insert_with(|| { let (a, b) = (plants::hedge(it.w + 0.12, it.h, it.d, &it.holes, v, false), plants::hedge(it.w + 0.12, it.h, it.d, &it.holes, v, true)); [Some(me.add(a.leaf)), Some(me.add(a.bark)), Some(me.add(b.leaf))] }); let cut = 9.0 * k; for (i, m, v) in [(0, &s.leaf, range(0.0, cut)), (1, &s.bark, range(0.0, cut)), (2, &s.leaf, range(cut, 220.0))] { c.spawn((tag, Mesh3d(h[i].clone().unwrap()), MeshMaterial3d(m.clone()), t, v)); }
                // Leaves thin out with distance; a dark core keeps the wall behind from showing through.
                let mut key = key; key.4 += 50; let core = cache.entry(key).or_insert_with(|| { let mut b = Builder::new(); b.cuboid(Vec3::new(-it.w * 0.49, 0.10, -it.d * 0.36), Vec3::new(it.w * 0.49, it.h * 0.93, it.d * 0.36), 0.05, crate::mesher::Mat::new(crate::textures::MOSS, Vec3::new(0.10, 0.125, 0.06), 0.0).ao(0.6)); [Some(me.add(b.build())), None, None] }); solid(c, core[0].clone().unwrap(), range(cut, 220.0)); }
            Bush => {
                let kind = r.int(0, 2) as u32; let size = Vec3::new(it.w * 1.15, it.h * 1.35, it.w * 1.15); let turn = it.seed * 40.0;
                // Cats have worn a tunnel where a trail crosses the bush.
                let cut = paths.iter().flat_map(|p| p.windows(2)).filter(|w| w[0].distance_squared(it.xz()) < 9.0).find_map(|w| { let d = (w[1] - w[0]).normalize_or(Vec2::X); let off = (it.xz() - w[0]).perp_dot(d); (off.abs() < it.w * 0.42).then_some((d, off)) }).map(|(d, off)| { let (sn, cs) = turn.sin_cos(); let q = Vec2::new(d.x * cs - d.y * sn, d.x * sn + d.y * cs); (q, off / size.x, 0.17 / size.x, 0.36 / size.y) });
                let h = if cut.is_some() { [false, true].map(|far| { let p = plants::bush(kind, n, far, cut); [me.add(p.leaf), me.add(p.bark)] }) } else { bush(me, &mut bushes, (kind, n % 3)) }; let t = t.with_scale(size).with_rotation(Quat::from_rotation_y(turn)); let near = 9.0 * k; for (m, mat, v) in [(&h[0][0], &s.leaf, range(0.0, near)), (&h[0][1], &s.bark, range(0.0, near)), (&h[1][0], &s.leaf, range(near, 140.0))] { c.spawn((tag, Mesh3d(m.clone()), MeshMaterial3d(mat.clone()), t, v)); }
            }
            Tree => { let key = (pick(&prof.trees, r), n % 2); birch = key.0 == Species::Birch; let t = t.with_scale(Vec3::splat(it.h / trees::BASE_H) * Vec3::new(1.0, r.range(0.94, 1.08), 1.0)); let h = grown(&mut trees, me, key); tree(c, s, &h, t, k, Some(tag)); }
            Bough => { let h = cache.entry((it.kind, round(it.w), i32::from(birch), it.seed as i32, 0)).or_insert_with(|| { let (a, b) = town_props::bough(it, birch); [Some(me.add(a)), Some(me.add(b)), None] }); for (i, m) in [(0, &s.bark), (1, &s.leaf)] { c.spawn((tag, Mesh3d(h[i].clone().unwrap()), MeshMaterial3d(m.clone()), t, range(0.0, 45.0 * k))); } }
            Trellis => {
                let h = cache.entry(key).or_insert_with(|| { let (mut b, mut f) = (Builder::new(), Builder::new()); plants::ivy(&mut b, &mut f, it.w, it.h, v, &|_, _| true); [Some(me.add(props::trellis(it))), Some(me.add(b.build())), Some(me.add(f.build()))] }); solid(c, h[0].clone().unwrap(), range(0.0, 60.0)); let t = t.mul_transform(Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))); c.spawn((tag, Mesh3d(h[2].clone().unwrap()), MeshMaterial3d(s.leaf.clone()), t, range(0.0, 160.0))); c.spawn((tag, Mesh3d(h[1].clone().unwrap()), MeshMaterial3d(s.bark.clone()), t, range(0.0, 20.0)));
            }
            Lamp => { let h = cache.entry(key).or_insert_with(|| [Some(me.add(props::lamp(it, &prof))), None, None]); solid(c, h[0].clone().unwrap(), range(0.0, 260.0)); c.spawn((LampLight, PointLight { color: Color::linear_rgb(prof.lamp.x, prof.lamp.y, prof.lamp.z), intensity: 0.0, range: 15.0, radius: 0.06, shadow_maps_enabled: false, ..default() }, Transform::from_translation(t.translation + Vec3::Y * (it.h - 0.25)))); }
            Pond => {}
            _ => {
                let h = cache.entry(key).or_insert_with(|| [Some(me.add(match it.kind { Drainpipe => props::drainpipe(it2), Bin => props::bin(it2, &prof), Mailbox => props::mailbox(it2, &prof), Pot => props::pot(it2), _ => town_props::small(it2, &prof) })), (it.kind == Planter).then(|| me.add(town_props::crops(it2))), None]); let end = it.w.max(it.h).max(it.d) * 75.0; solid(c, h[0].clone().unwrap(), range(0.0, end.clamp(18.0, 260.0))); if let Some(m) = &h[1] { c.spawn((tag, Mesh3d(m.clone()), MeshMaterial3d(s.leaf.clone()), t, range(0.0, 60.0 * k))); }
                if it.kind == Pot && v > 0 { let h = bush(me, &mut bushes, (r.int(0, 2) as u32, n % 3)); let t = Transform::from_translation(t.translation + Vec3::Y * it.h * 0.84).with_scale(Vec3::splat(it.w * r.range(1.1, 1.7))); c.spawn((tag, Mesh3d(h[1][0].clone()), MeshMaterial3d(s.leaf.clone()), t, range(0.0, 40.0))); c.spawn((tag, Mesh3d(h[0][1].clone()), MeshMaterial3d(s.bark.clone()), t, range(0.0, 12.0))); }
            }
        }
    }
    // Trees outside the town, so that every street ends in green and not in empty sky.
    let mut r = Rng::new(5); let half = l.size * 0.5; for i in 0..150 { let a = i as f32 / 150.0 * std::f32::consts::TAU; let e = Vec2::new(a.cos(), a.sin()); let p = e / e.abs().max_element() * (half + r.range(4.0, 34.0)); let prof = regions.at(p); let key = (pick(&prof.trees, &mut r), r.int(0, 1) as u32); if prof.style == crate::region::DOCKS && r.chance(0.7) { continue; } let h = grown(&mut trees, me, key); tree(c, s, &h, Transform::from_xyz(p.x, -0.05, p.y).with_scale(Vec3::splat(r.range(1.0, 1.7))).with_rotation(Quat::from_rotation_y(r.range(0.0, std::f32::consts::TAU))), k, None); }
    for m in plants::litter(l) { c.spawn((Mesh3d(me.add(m)), MeshMaterial3d(s.leaf.clone()), NotShadowCaster, Transform::default())); } if let Some(m) = plants::reeds(l) { c.spawn((Mesh3d(me.add(m)), MeshMaterial3d(s.bark.clone()), Transform::default())); } crate::clutter::spawn(c, me, l, regions, s, q); c.insert_resource(far);
}
fn grown(trees: &mut HashMap<(Species, u32), [[Handle<Mesh>; 3]; 2]>, me: &mut Assets<Mesh>, key: (Species, u32)) -> [[Handle<Mesh>; 3]; 2] { trees.entry(key).or_insert_with(|| { let g = trees::grow(key.0, key.1 + 1); [g.bark.map(|m| me.add(m)), g.leaf.map(|m| me.add(m))] }).clone() }
fn tree(c: &mut Commands, s: &Shared, h: &[[Handle<Mesh>; 3]; 2], t: Transform, k: f32, tag: Option<ItemRef>) { let cuts = [0.0, 13.0 * k, 34.0 * k, 500.0]; for i in 0..3 { for (m, mat) in [(&h[0], &s.bark), (&h[1], &s.leaf)] { let mut e = c.spawn((Mesh3d(m[i].clone()), MeshMaterial3d(mat.clone()), t, range(cuts[i], cuts[i + 1]))); if let Some(tag) = tag { e.insert(tag); } } } }

/// Makes and drops the detailed buildings around the camera, at most one new one per frame after the first.
pub fn stream(mut c: Commands, cam: Query<&GlobalTransform, With<WorldCamera>>, plan: Res<crate::Plan>, regions: Res<Regions>, s: Res<Shared>, mut b: ResMut<Buildings>, mut me: ResMut<Assets<Mesh>>, mut started: Local<bool>) {
    let Some(p) = cam.iter().next().map(|t| t.translation().xz()) else { return }; let mut made = 0;
    for (id, at, near, e) in &mut b.0 { let it = &plan.0.items[*id]; let d = p.distance(*at); if d < *near * 1.12 && e.is_none() && (made == 0 || !*started) { made += 1; *e = Some(c.spawn((ItemRef(*id), Mesh3d(me.add(building(it, &regions.at(*at), true))), MeshMaterial3d(s.solid.clone()), it.transform(), range(0.0, *near))).id()); } else if d > *near * 1.5 && let Some(x) = e.take() { c.entity(x).despawn(); } } *started = true;
}
pub fn lamps(day: Res<crate::DayLight>, mut q: Query<&mut PointLight, With<LampLight>>) { let v = day.lamps * 15_000.0 * (1.0 + day.ambient.y * 0.12).min(12.0); for mut l in &mut q { if l.intensity != v { l.intensity = v; } } }
