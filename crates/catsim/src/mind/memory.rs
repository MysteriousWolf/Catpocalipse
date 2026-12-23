use super::Sense;
use crate::math::Point;
use serde::Serialize;

/// What a cat knows about someone it noticed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Remembered {
    pub subject: u32,
    /// Where it last noticed them, and when.
    pub place: Point,
    pub tick: u64,
    pub sense: Sense,
    /// 0..1: how much harm to expect.
    pub danger: f64,
}

/// The few others a cat has in mind. The stalest is forgotten first.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Memory {
    known: Vec<Remembered>,
}

const MOST: usize = 12;
/// One minute.
const FORGET_AFTER: u64 = 60 * 60;

impl Memory {
    pub fn all(&self) -> &[Remembered] {
        &self.known
    }
    pub fn of(&self, subject: u32) -> Option<&Remembered> {
        self.known.iter().find(|r| r.subject == subject)
    }
    /// The most dangerous one it remembers, if any did it harm.
    pub fn worst(&self) -> Option<&Remembered> {
        let harmful = self.known.iter().filter(|r| r.danger > 0.0);
        harmful.max_by(|a, b| a.danger.total_cmp(&b.danger))
    }
    pub(crate) fn note(&mut self, subject: u32, place: Point, tick: u64, sense: Sense) {
        self.update(Remembered {
            subject,
            place,
            tick,
            sense,
            danger: 0.0,
        });
    }
    /// Remembers harm done by someone.
    pub(crate) fn blame(&mut self, subject: u32, place: Point, tick: u64, danger: f64) {
        self.update(Remembered {
            subject,
            place,
            tick,
            sense: Sense::Touch,
            danger,
        });
    }
    fn update(&mut self, news: Remembered) {
        if let Some(old) = self.known.iter_mut().find(|r| r.subject == news.subject) {
            *old = Remembered {
                danger: (old.danger + news.danger).min(1.0),
                ..news
            };
            return;
        }
        if self.known.len() == MOST {
            let stalest = (0..MOST).min_by_key(|&k| self.known[k].tick).unwrap_or(0);
            self.known.remove(stalest);
        }
        self.known.push(news);
    }
    pub(crate) fn fade(&mut self, tick: u64) {
        self.known.retain(|r| r.tick + FORGET_AFTER > tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_freshest_and_forgets() {
        let mut m = Memory::default();
        for k in 0..20 {
            m.note(k, Point::default(), u64::from(k), Sense::Sight);
        }
        assert_eq!(m.all().len(), MOST);
        assert!(m.of(0).is_none() && m.of(19).is_some());
        m.blame(19, Point { x: 1.0, z: 0.0 }, 30, 0.4);
        assert_eq!(m.worst().map(|r| r.subject), Some(19));
        m.fade(FORGET_AFTER + 25);
        assert_eq!(m.all().len(), 1);
    }
}
