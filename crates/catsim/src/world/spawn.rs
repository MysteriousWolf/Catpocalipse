use super::{Car, Clan, World};
use crate::cat::{Cat, Feelings, Personality, Pose, Posture, Role, Scar, Traits};
use crate::math::{Point, Rng};
use crate::mind::Mind;
use crate::movement::Motion;
use crate::names::CAT_NAMES;
use crate::species::Species;

/// Who a cat is before chance fills in the rest.
pub(super) struct Newcomer {
    pub clan: Option<u32>,
    pub role: Role,
    pub home: usize,
    /// Looks. `None` draws one.
    pub seed: Option<u32>,
}

impl World {
    pub(super) fn populate(&mut self) {
        let mut id = 0;
        for d in 0..self.plan.districts.len() {
            let district = &self.plan.districts[d];
            let Some(plan) = district.clan.clone() else {
                continue;
            };
            id += 1;
            let homes: Vec<usize> = district
                .blocks
                .iter()
                .map(|b| b.row * self.plan.grid.columns + b.column)
                .collect();
            // Clans take turns: each one waits longer for its first attack.
            let attack_in = 110.0 + f64::from(id) * 90.0;
            self.clans.push(Clan {
                id,
                name: plan.name,
                color: plan.color,
                leader: None,
                rival: true,
                attack_in,
            });
            for &block in &homes {
                self.turf[block].owner = Some(id);
            }
            let newcomer = Newcomer {
                clan: Some(id),
                role: Role::Leader,
                home: homes[0],
                seed: Some(plan.leader_seed),
            };
            let l = self.spawn_cat(newcomer);
            let leader = &mut self.cats[l];
            leader.name = plan.leader;
            leader.scale = 1.16;
            leader.girth = 0.006;
            leader.traits.strength = 1.55;
            leader.traits.boldness = 1.0;
            let leader = leader.id;
            self.clans.last_mut().expect("just added").leader = Some(leader);
            for k in 1..=6 {
                let home = homes[k % homes.len()];
                self.spawn_cat(Newcomer {
                    clan: Some(id),
                    role: Role::Member,
                    home,
                    seed: None,
                });
            }
            for block in homes {
                self.scent_block(block, id);
            }
        }
        for k in 0..self.plan.strays.len() {
            let home = self.plan.strays[k];
            self.spawn_cat(Newcomer {
                clan: None,
                role: Role::Stray,
                home,
                seed: None,
            });
        }
        for id in 0..7 {
            let car = Car::new(id, self.town.grid, &mut self.rng);
            self.traffic.push(car);
        }
        for _ in 0..26 {
            self.spawn_prey();
        }
    }

    /// Adds a cat somewhere free around its home block and returns its position in the list.
    pub(super) fn spawn_cat(&mut self, who: Newcomer) -> usize {
        let id = self.new_id();
        let r = &mut self.rng;
        let seed = who.seed.unwrap_or_else(|| r.int(1, 1_000_000) as u32);
        let block = &self.town.blocks[who.home];
        let mut at = block.den;
        for _ in 0..40 {
            let (x, z) = (
                block.x + r.range(-20.0, 20.0),
                block.z + r.range(-20.0, 20.0),
            );
            let free = self
                .town
                .collision
                .overlap(x, z, (0.02, 1.5), 0.35)
                .is_none();
            if free && self.town.nav.cost_at(x, z) == 1 {
                at = Point { x, z };
                break;
            }
        }
        let name = r.pick(&CAT_NAMES).to_owned();
        let scale = r.range(0.9, 1.08);
        let girth = if r.chance(0.2) {
            r.range(0.004, 0.012)
        } else {
            r.range(0.0, 0.003)
        };
        let (strength, boldness) = (r.range(0.75, 1.15), r.range(0.25, 0.95));
        let y = self.town.collision.terrain.height(at.x, at.z);
        let motion = Motion::new(at.x, y, at.z, r.range(-3.0, 3.0));
        let mind = Mind::new(at, r.range(0.0, 6.0), r.side(), r.range(0.0, 0.3));
        let is_rival = who.clan.is_some_and(|c| !super::is_player_clan(c));
        let scarred = r.chance(if is_rival { 0.6 } else { 0.3 });
        let scars = if scarred {
            vec![Scar::random(r)]
        } else {
            Vec::new()
        };
        let (age, personality) = character(seed);
        self.cats.push(Cat {
            id,
            name,
            species: Species::Cat,
            clan: who.clan,
            role: who.role,
            seed,
            scale,
            girth,
            age,
            traits: Traits {
                strength,
                boldness,
                personality,
                responses: Vec::new(),
            },
            last_pose: Pose::of(&motion),
            motion,
            health: 100.0,
            morale: 1.0,
            hunger: 0.2,
            wounds: [0.0; 4],
            scars,
            feelings: Feelings::default(),
            posture: Posture::Stand,
            look: None,
            carry: None,
            action: None,
            combo: 0,
            cooldown: 0.0,
            blink_cooldown: 0.0,
            pouncing: false,
            down_left: 0.0,
            lost: false,
            idle: 0.0,
            safe_from_cars_until: 0,
            voiced_at: None,
            trail: at,
            home: who.home,
            trust: Vec::new(),
            mind,
        });
        self.cats.len() - 1
    }

    /// Puts a cat down somewhere, standing still.
    pub(crate) fn place(&mut self, i: usize, x: f64, y: f64, z: f64) {
        let floor = self.town.collision.ground(x, z, y + 0.4).y;
        let cat = &mut self.cats[i];
        cat.motion = Motion::new(x, floor, z, cat.motion.yaw);
        cat.last_pose = Pose::of(&cat.motion);
        cat.trail = Point { x, z };
        cat.mind.forget_route();
        cat.mind.route.last = Point { x, z };
    }
}

/// Age and personality follow from the looks, so they stay the same without being stored anywhere else.
/// Adults only: kittens will need rules of their own.
fn character(seed: u32) -> (f64, Personality) {
    let mut r = Rng::new(seed ^ 0x5eed_cafe);
    let age = r.range(1.5, 11.0);
    let mut side = || r.unit();
    let personality = Personality {
        skittish: side(),
        outgoing: side(),
        dominant: side(),
        spontaneous: side(),
        friendly: side(),
    };
    (age, personality)
}
