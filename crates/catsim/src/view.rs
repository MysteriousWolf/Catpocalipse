//! What one player may see of the world. Local and hosted play both draw exactly this.

use crate::ability::{Ability, AbilityKind};
use crate::cat::{Action, Care, Feelings, Food, Gesture, Pose, Posture, Role, Scar, Traits};
use crate::math::dist2;
use crate::missions::Stats;
use crate::movement::{Fitness, Mode};
use crate::species::Species;
use crate::world::{Car, Clan, GameEvent, Loot, Order, PartnerMood, Prey, War, World};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CatView {
    pub id: u32,
    pub name: String,
    pub species: Species,
    pub clan: Option<u32>,
    pub role: Role,
    pub seed: u32,
    pub scale: f64,
    pub girth: f64,
    pub age: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub mode: Mode,
    pub nx: f64,
    pub nz: f64,
    pub crouch: f64,
    pub charge: f64,
    pub roll: f64,
    pub stamina: f64,
    pub action: Option<Action>,
    pub posture: Posture,
    pub feelings: Feelings,
    pub look: Option<u32>,
    pub health: f64,
    pub hunger: f64,
    pub wounds: [f64; 4],
    pub scars: Vec<Scar>,
    pub carry: Option<Food>,
    /// Its trust in the player looking.
    pub trust: f64,
    /// Its friendship with the cat of the player looking, 0..1.
    pub bond: f64,
    /// 0 dry, 1 soaked.
    pub wet: f64,
    pub care: Care,
    /// Whom it is grooming.
    pub tending: Option<u32>,
    pub gesture: Option<Gesture>,
    /// Will not fight, and nobody fights it.
    pub truce: bool,
    /// The ability it is using right now.
    pub power: Option<AbilityKind>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TurfView {
    pub owner: Option<u32>,
    /// Whose scent is on each post.
    pub marks: [Option<u32>; 3],
}

/// The player's own affairs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeView {
    pub id: u32,
    pub cat: u32,
    pub clan: u32,
    pub order: Order,
    pub respect: u32,
    pub mission: usize,
    /// Done and needed for the current mission.
    pub progress: Option<(u32, u32)>,
    pub stats: Stats,
    pub mark: f64,
    pub prompt: String,
    pub fallen: Vec<String>,
    /// Most cats the clan can feed.
    pub cap: u32,
    pub traits: Traits,
    pub ability: Option<Ability>,
    /// What a client needs to predict its own cat, besides the motion.
    pub fitness: Fitness,
    /// Only in the story, and only while it wants something.
    pub story: Option<StoryView>,
    /// The other half of the duo.
    pub partner: Option<PartnerView>,
}

/// What the story wants from the player now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoryView {
    pub title: String,
    /// Words between two asterisks stand out.
    pub task: String,
    /// Where to go.
    pub goal: Option<[f64; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartnerView {
    pub id: u32,
    pub name: String,
    pub health: f64,
    /// 0..100: what it thinks of the player.
    pub regard: f64,
    pub mood: PartnerMood,
    /// Where it is, however far away.
    pub at: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub cats: Vec<CatView>,
    pub prey: Vec<Prey>,
    pub loot: Vec<Loot>,
    pub traffic: Vec<Car>,
    pub turf: Vec<TurfView>,
    pub wars: Vec<War>,
    pub clans: Vec<Clan>,
    pub me: MeView,
    pub time: f64,
    pub rain: f64,
    /// World seconds per real second, see [`World::pace`].
    pub pace: f64,
    pub events: Vec<GameEvent>,
}

/// Projects the world for one player. `blend` interpolates between the last two ticks (1 is now), `radius`
/// limits what is included to that distance. `None` if there is no such player.
pub fn frame_for(world: &World, player: u32, blend: f64, radius: Option<f64>) -> Option<Frame> {
    let p = world.player(player)?;
    let me = world.cat(p.cat)?;
    let here = me.motion_point();
    let near = |x: f64, z: f64| radius.is_none_or(|r| dist2(x, z, here.x, here.z) < r * r);
    let cats = world
        .cats
        .iter()
        .filter(|c| near(c.motion.x, c.motion.z))
        .map(|c| {
            let m = &c.motion;
            let pose = c.last_pose.towards(&Pose::of(m), blend);
            CatView {
                id: c.id,
                name: c.name.clone(),
                species: c.species,
                clan: c.clan,
                role: c.role,
                seed: c.seed,
                scale: c.scale,
                girth: c.girth,
                age: c.age,
                x: pose.x,
                y: pose.y,
                z: pose.z,
                yaw: pose.yaw,
                vx: m.vx,
                vy: m.vy,
                vz: m.vz,
                mode: m.mode,
                nx: m.nx,
                nz: m.nz,
                crouch: m.crouch,
                charge: m.charge,
                roll: m.roll,
                stamina: m.stamina,
                action: c.action,
                posture: c.posture,
                feelings: c.feelings,
                look: c.look,
                health: c.health,
                hunger: c.hunger,
                wounds: c.wounds,
                scars: c.scars.clone(),
                carry: c.carry,
                trust: c.trust_in(player),
                bond: c.bond_with(me.id),
                wet: c.wet,
                care: c.care,
                tending: c.tending,
                gesture: c.gesture.map(|g| g.0),
                truce: c.truce,
                power: c.ability.filter(|a| a.active).map(|a| a.kind),
            }
        });
    let turf = world.turf.iter().enumerate();
    Some(Frame {
        cats: cats.collect(),
        prey: world
            .prey
            .iter()
            .filter(|q| !q.gone && near(q.x, q.z))
            .copied()
            .collect(),
        loot: world
            .loot
            .iter()
            .filter(|l| near(l.x, l.z))
            .copied()
            .collect(),
        traffic: world.traffic.clone(),
        turf: turf
            .map(|(b, t)| TurfView {
                owner: t.owner,
                marks: world.marks_on(b),
            })
            .collect(),
        wars: world.wars.clone(),
        clans: world.clans.clone(),
        me: MeView {
            id: p.id,
            cat: p.cat,
            clan: p.clan,
            order: p.order,
            respect: p.respect,
            mission: p.mission,
            progress: world.mission_progress(p),
            stats: p.stats.clone(),
            mark: p.mark,
            prompt: p.prompt.clone(),
            fallen: p.fallen.clone(),
            cap: world.clan_cap(p),
            traits: me.traits.clone(),
            ability: me.ability,
            fitness: me.fitness(),
            story: world.story_view(player),
            partner: world.partner_view(p),
        },
        time: world.time,
        rain: world.weather.rain,
        pace: world.pace(),
        events: world
            .events
            .iter()
            .filter(|e| e.addressee().is_none_or(|to| to == player))
            .cloned()
            .collect(),
    })
}
