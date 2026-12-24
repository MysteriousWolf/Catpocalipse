use super::Drives;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Behaviour {
    /// Sit, loaf, groom or sleep.
    Idle,
    /// Stroll around home.
    Wander,
    /// Go where the clan needs it.
    Errand,
    Fight,
    Flee,
    /// Stay with the clan's leader.
    Follow,
    /// Stay where it was told to.
    Guard,
    /// Watch or approach someone.
    Curious,
    /// Get out of the rain.
    Shelter,
    /// Tear about, or play tag with a friend.
    Play,
    /// Go and groom a friend.
    Tend,
    /// Dogs: run after a cat.
    Chase,
    /// Dogs: tell someone to get off the property.
    Warn,
}

/// Needs, moods and surroundings that can weigh on a decision. Each is 0..1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Signal {
    Hunger,
    Fatigue,
    Pain,
    Fear,
    Anger,
    Joy,
    /// How little fight is left in it.
    Dread,
    /// A passing mood, see [`Mind::whim`](super::Mind::whim).
    Whim,
    Night,
    Rain,
    /// How lively it is by nature. Never changes.
    Energy,
    /// Rain, as far as this one minds it.
    Discomfort,
}

/// The value of every [`Signal`] at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signals([f64; 12]);

impl Signals {
    pub fn get(&self, signal: Signal) -> f64 {
        self.0[signal as usize]
    }
    #[must_use]
    pub fn with(mut self, signal: Signal, value: f64) -> Self {
        self.0[signal as usize] = value.clamp(0.0, 1.0);
        self
    }
}

/// How attractive a behaviour is: a base score plus a weight per signal.
#[derive(Clone, Copy, Debug)]
pub struct Urge {
    pub behaviour: Behaviour,
    pub base: f64,
    pub weights: &'static [(Signal, f64)],
}

/// A personal taste: this signal makes that behaviour more (or less) attractive.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub signal: Signal,
    pub behaviour: Behaviour,
    pub weight: f64,
}

const fn plain(behaviour: Behaviour, base: f64) -> Urge {
    Urge {
        behaviour,
        base,
        weights: &[],
    }
}

/// Cats, as the game has always played them: alarm beats a fight, a fight beats an errand, and so on.
/// With a random whim, a resting cat of middling energy goes for a stroll 40 times in 100 by day and 62 by
/// night. By day the laziest do 15 times and the liveliest 65.
pub static CAT_URGES: &[Urge] = &[
    plain(Behaviour::Flee, 0.95),
    plain(Behaviour::Fight, 0.8),
    plain(Behaviour::Errand, 0.7),
    plain(Behaviour::Curious, 0.6),
    plain(Behaviour::Tend, 0.56),
    plain(Behaviour::Play, 0.55),
    Urge {
        behaviour: Behaviour::Shelter,
        base: 0.2,
        weights: &[(Signal::Discomfort, 0.48)],
    },
    plain(Behaviour::Guard, 0.5),
    plain(Behaviour::Follow, 0.45),
    plain(Behaviour::Idle, 0.3),
    Urge {
        behaviour: Behaviour::Wander,
        base: 0.33,
        weights: &[
            (Signal::Energy, 0.1),
            (Signal::Whim, -0.2),
            (Signal::Night, 0.044),
        ],
    },
];

/// Dogs: run when frightened, chase, warn, and otherwise laze about the yard.
pub static DOG_URGES: &[Urge] = &[
    plain(Behaviour::Flee, 0.95),
    plain(Behaviour::Chase, 0.8),
    plain(Behaviour::Errand, 0.7),
    plain(Behaviour::Warn, 0.6),
    plain(Behaviour::Idle, 0.3),
    Urge {
        behaviour: Behaviour::Wander,
        base: 0.33,
        weights: &[(Signal::Energy, 0.1), (Signal::Whim, -0.2)],
    },
];

impl Drives {
    /// Whether there is any reason for a behaviour.
    fn allow(&self, behaviour: Behaviour, has_leader: bool) -> bool {
        match behaviour {
            Behaviour::Idle | Behaviour::Wander => true,
            Behaviour::Flee => self.alarm.is_some(),
            Behaviour::Fight | Behaviour::Chase => self.foe.is_some(),
            Behaviour::Errand => self.errand.is_some(),
            Behaviour::Curious | Behaviour::Warn => self.interest.is_some(),
            Behaviour::Shelter => self.shelter.is_some(),
            Behaviour::Play => self.play.is_some(),
            Behaviour::Tend => self.friend.is_some(),
            Behaviour::Guard => self.post.is_some(),
            Behaviour::Follow => has_leader && self.post.is_none(),
        }
    }

    /// The most attractive behaviour there is a reason for. Ties go to the earlier one in the table.
    pub fn choose(
        &self,
        urges: &[Urge],
        tastes: &[Response],
        signals: &Signals,
        has_leader: bool,
    ) -> Behaviour {
        let mut best = (Behaviour::Idle, f64::NEG_INFINITY);
        for urge in urges.iter().filter(|u| self.allow(u.behaviour, has_leader)) {
            let shared: f64 = urge.weights.iter().map(|(s, w)| signals.get(*s) * w).sum();
            let own = tastes.iter().filter(|t| t.behaviour == urge.behaviour);
            let own: f64 = own.map(|t| signals.get(t.signal) * t.weight).sum();
            let score = urge.base + shared + own;
            if score > best.1 {
                best = (urge.behaviour, score);
            }
        }
        best.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(drives: &Drives, tastes: &[Response], signals: Signals) -> Behaviour {
        drives.choose(CAT_URGES, tastes, &signals, false)
    }

    #[test]
    fn whim_and_night_decide_on_a_stroll() {
        let d = Drives::default();
        let at = |whim, night| {
            Signals::default()
                .with(Signal::Energy, 0.5)
                .with(Signal::Whim, whim)
                .with(Signal::Night, night)
        };
        assert_eq!(choice(&d, &[], at(0.39, 0.0)), Behaviour::Wander);
        assert_eq!(choice(&d, &[], at(0.41, 0.0)), Behaviour::Idle);
        assert_eq!(choice(&d, &[], at(0.61, 1.0)), Behaviour::Wander);
        assert_eq!(choice(&d, &[], at(0.63, 1.0)), Behaviour::Idle);
    }

    #[test]
    fn alarm_beats_a_fight() {
        let d = Drives {
            foe: Some(3),
            alarm: Some(super::super::Trip {
                goal: Default::default(),
                left: 1.0,
            }),
            ..Drives::default()
        };
        assert_eq!(choice(&d, &[], Signals::default()), Behaviour::Flee);
    }

    #[test]
    fn a_taste_is_only_data() {
        let d = Drives::default();
        let dry = Signals::default().with(Signal::Energy, 0.5);
        let wet = dry.with(Signal::Rain, 1.0);
        assert_eq!(choice(&d, &[], wet), Behaviour::Wander);
        let hates_rain = [Response {
            signal: Signal::Rain,
            behaviour: Behaviour::Wander,
            weight: -0.2,
        }];
        assert_eq!(choice(&d, &hates_rain, wet), Behaviour::Idle);
        assert_eq!(choice(&d, &hates_rain, dry), Behaviour::Wander);
    }
}
