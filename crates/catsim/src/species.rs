//! What a kind of animal can do, as numbers. Only cats exist so far; another animal is another entry here.

use crate::mind::Urge;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Species {
    #[default]
    Cat,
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
    pub swipe: f64,
    pub bite: f64,
    pub pounce: f64,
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
