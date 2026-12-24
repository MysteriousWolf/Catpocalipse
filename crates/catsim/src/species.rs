//! What a kind of animal can do, as numbers. Another animal is another entry here.

use crate::mind::Urge;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Species {
    #[default]
    Cat,
    Dog,
}

/// Size and speed. Metres and metres per second.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub stalk: f64,
    pub walk: f64,
    pub sprint: f64,
    pub climb: f64,
    /// Highest standing leap at full charge, and at a mere tap.
    pub leap: f64,
    pub hop: f64,
    pub radius: f64,
    /// Highest step taken without jumping.
    pub step: f64,
    pub height: f64,
    pub crouched_height: f64,
    /// Share of a material's grip its claws make use of. 0 cannot climb at all.
    pub claws: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Combat {
    pub reach: f64,
    /// Damage. 0 for a way of fighting it does not have.
    pub swipe: f64,
    pub bite: f64,
    pub pounce: f64,
    /// Seconds between bites.
    pub bite_pause: f64,
}

/// How far it notices others.
#[derive(Clone, Copy, Debug)]
pub struct Senses {
    pub sight: f64,
    /// Half the field of view, in radians.
    pub half_view: f64,
    /// Metres at which it hears something, per m/s that thing moves.
    pub hearing: f64,
    /// Metres at which it hears a voice.
    pub voice: f64,
    pub smell: f64,
}

#[derive(Debug)]
pub struct SpeciesData {
    pub body: Body,
    pub combat: Combat,
    pub senses: Senses,
    /// How strongly it is drawn to each behaviour.
    pub urges: &'static [Urge],
}

impl Species {
    pub fn data(self) -> &'static SpeciesData {
        match self {
            Self::Cat => &CAT,
            Self::Dog => &DOG,
        }
    }
}

static CAT: SpeciesData = SpeciesData {
    body: Body {
        stalk: 0.55,
        walk: 2.1,
        sprint: 8.2,
        climb: 1.25,
        // Near the upper end reported for healthy domestic cats.
        leap: 1.9,
        hop: 0.85,
        radius: 0.095,
        step: 0.16,
        height: 0.25,
        crouched_height: 0.15,
        claws: 1.0,
    },
    combat: Combat {
        reach: 0.62,
        swipe: 8.0,
        bite: 13.0,
        pounce: 15.0,
        bite_pause: 0.55,
    },
    senses: Senses {
        sight: 16.0,
        half_view: 1.75, // about 200 degrees in all
        hearing: 2.2,
        voice: 12.0,
        smell: 1.5,
    },
    urges: crate::mind::CAT_URGES,
};

/// A medium dog: a cat at full sprint just about gets away, one that dawdles does not. Helpless in front
/// of a wall.
static DOG: SpeciesData = SpeciesData {
    body: Body {
        stalk: 0.8,
        walk: 1.9,
        sprint: 7.8,
        climb: 0.0,
        leap: 0.75,
        hop: 0.35,
        radius: 0.16,
        step: 0.22,
        height: 0.5,
        crouched_height: 0.35,
        claws: 0.0,
    },
    combat: Combat {
        reach: 0.7,
        swipe: 0.0,
        bite: 12.0,
        pounce: 0.0,
        bite_pause: 1.3,
    },
    senses: Senses {
        sight: 14.0,
        half_view: 2.0,
        hearing: 2.6,
        voice: 18.0,
        smell: 3.0,
    },
    urges: crate::mind::DOG_URGES,
};
