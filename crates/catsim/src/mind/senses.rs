//! What a cat notices: sight in a wide cone that walls block, hearing and smell all around.

use crate::cat::{Cat, Posture};
use crate::math::{Point, atan2, dist2, wrap_angle};
use crate::world::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sense {
    Sight,
    Hearing,
    Smell,
    Touch,
}

/// Someone noticed just now, by the best sense that caught them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Percept {
    pub subject: u32,
    pub distance: f64,
    pub sense: Sense,
}

/// A voice carries for half a second.
const VOICE_TICKS: u64 = 30;
/// Height of the eyes, and of the part of another cat they look for.
const EYES: f64 = 0.24;

impl World {
    fn sense(&self, me: &Cat, other: &Cat) -> Option<Percept> {
        let senses = &me.kind().senses;
        let (a, b) = (&me.motion, &other.motion);
        let distance = (dist2(a.x, a.z, b.x, b.z) + (a.y - b.y) * (a.y - b.y)).sqrt();
        let in_view = || {
            if me.posture == Posture::Sleep {
                return false;
            }
            let off = wrap_angle(atan2(b.x - a.x, b.z - a.z) - a.yaw);
            off.abs() < senses.half_view
                && self
                    .town
                    .collision
                    .clear([a.x, a.y + EYES, a.z], [b.x, b.y + EYES, b.z])
        };
        let spoke = other.voiced_at.is_some_and(|t| t + VOICE_TICKS > self.tick);
        let earshot =
            (other.motion.speed * senses.hearing).max(if spoke { senses.voice } else { 0.0 });
        let sense = if distance < senses.smell {
            Sense::Smell
        } else if distance < earshot {
            Sense::Hearing
        } else if distance < senses.sight && in_view() {
            Sense::Sight
        } else {
            return None;
        };
        Some(Percept {
            subject: other.id,
            distance,
            sense,
        })
    }

    /// Looks, listens and sniffs, and remembers what it found.
    pub(crate) fn perceive(&mut self, i: usize) {
        let me = &self.cats[i];
        let mut percepts = std::mem::take(&mut self.scratch_percepts);
        percepts.clear();
        percepts.extend(
            self.cats
                .iter()
                .filter(|o| o.id != me.id && !o.lost)
                .filter_map(|o| self.sense(me, o)),
        );
        let whiff = self
            .scents
            .nearest(me.motion.x, me.motion.z, 1.0, self.tick, |s| {
                s.author != me.id
            });
        let whiff = whiff.map(|s| (s.author, Point { x: s.x, z: s.z }));

        let mut memory = std::mem::take(&mut self.cats[i].mind.memory);
        memory.fade(self.tick);
        // A trail says where someone was, which is no news about anyone present.
        if let Some((author, place)) = whiff
            && memory.of(author).is_none()
        {
            memory.note(author, place, self.tick, Sense::Smell);
        }
        for p in &percepts {
            if let Some(o) = self.cat(p.subject) {
                memory.note(
                    p.subject,
                    Point {
                        x: o.motion.x,
                        z: o.motion.z,
                    },
                    self.tick,
                    p.sense,
                );
            }
        }
        let mind = &mut self.cats[i].mind;
        mind.memory = memory;
        self.scratch_percepts = std::mem::replace(&mut mind.percepts, percepts);
    }
}
