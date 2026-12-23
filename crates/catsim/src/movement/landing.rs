use super::Motion;
use crate::collision::Collision;

/// A spot to land on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Looks along a heading for the ledge a cat would pick: something to jump up to, or across a gap to.
pub fn find_ledge(
    world: &Collision,
    m: &Motion,
    (dx, dz): (f64, f64),
    max_up: f64,
    max_far: f64,
) -> Option<Ledge> {
    let top = m.y + max_up;
    let surface = |d: f64| world.ground_within(m.x + dx * d, m.z + dz * d, top, 0.0).y;
    let spot = |d: f64, y: f64| Ledge {
        x: m.x + dx * d,
        y,
        z: m.z + dz * d,
    };
    let mut over_gap = false;
    let mut previous = m.y;
    let mut d = 0.16;
    while d <= max_far {
        let h = surface(d);
        let up = h - m.y;
        let (x, z) = (m.x + dx * d, m.z + dz * d);
        let is_edge = h - previous > 0.2 && up > 0.18;
        if is_edge
            && world.ceiling(x, z, h + 0.02) > h + 0.24
            && world.overlap(x, z, (h + 0.1, h + 0.22), 0.02).is_none()
        {
            // Land on the surface rather than its lip, but not beyond a narrow one.
            let mut width = 0.0;
            while width < 0.16 && (surface(d + width + 0.02) - h).abs() < 0.12 {
                width += 0.02;
            }
            return Some(spot(d + if width >= 0.16 { 0.12 } else { width * 0.5 }, h));
        }
        if up < -0.7 {
            over_gap = true;
        } else if over_gap && up > -0.6 && m.y - world.terrain.height(m.x, m.z) > 0.7 {
            return Some(spot(d + 0.12, h));
        }
        if up > max_up + 0.01 {
            return None;
        }
        previous = h;
        d += 0.06;
    }
    None
}
