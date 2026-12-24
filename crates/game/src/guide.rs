//! Where to go: the pin the player set or what the story wants, and the way a cat would walk there.

use crate::chart::{CORNERS, smooth};
use crate::client::{Client, Stage, Streets};
use bevy::prelude::*;
use catsim::math::Point;
use catsim::world::PartnerMood;

#[derive(Resource, Default)]
pub struct Guide {
    /// Set by the player on the map.
    pub pin: Option<Vec2>,
    /// What the story wants, or a friend who walked out.
    pub goal: Option<Vec3>,
    /// From the player to the pin, or else to the goal.
    pub route: Vec<Vec2>,
    again: f32,
    /// What the route was made for.
    made: Option<Vec2>,
}
impl Guide {
    /// Metres left to walk.
    pub fn length(&self) -> f32 {
        self.route.windows(2).map(|w| w[0].distance(w[1])).sum()
    }
}

/// Nearer than this, one is there.
const THERE: f32 = 2.5;

pub fn plan(time: Res<Time<Real>>, client: Res<Client>, mut streets: ResMut<Streets>, mut guide: ResMut<Guide>) {
    let guide = &mut *guide;
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    if !client.is_real {
        *guide = Guide::default();
        return;
    }
    let gone = client.partner().filter(|p| p.mood == PartnerMood::Gone).map(|p| p.at);
    let goal = frame.me.story.as_ref().and_then(|s| s.goal).or(gone);
    guide.goal = goal.map(|g| Vec3::new(g[0] as f32, g[1] as f32, g[2] as f32));
    let here = Vec2::new(me.x as f32, me.z as f32);
    if client.stage == Stage::Play && guide.pin.is_some_and(|p| p.distance(here) < THERE) {
        guide.pin = None;
    }
    let to = guide.pin.or(guide.goal.map(|g| g.xz())).filter(|t| t.distance(here) > THERE);
    let Some(to) = to else {
        (guide.route, guide.made) = (Vec::new(), None);
        return;
    };
    guide.again -= time.delta_secs();
    if guide.again < 0.0 || guide.made.is_none_or(|m| m.distance(to) > 1.0) {
        guide.again = 0.9;
        guide.made = Some(to);
        let point = |v: Vec2| Point { x: f64::from(v.x), z: f64::from(v.y) };
        let way = streets.0.nav.path(point(here), point(to), 30_000).unwrap_or_default();
        guide.route = smooth(&way).iter().take(CORNERS).map(|p| Vec2::new(p.x as f32, p.z as f32)).collect();
        // Its first corner is the middle of the cell the player stands in, often behind them.
        if guide.route.len() > 2 {
            guide.route.remove(0);
            guide.route.insert(0, here);
        }
    }
    if let Some(first) = guide.route.first_mut() {
        *first = here;
    }
}
