// Written by tools/mksound.py. Do not edit.

use crate::bank::{Entry, Kind::*, Shape::*};

macro_rules! e {
    ($name:literal, $kind:expr, $shape:expr, $who:literal) => {
        Entry {
            name: $name,
            kind: $kind,
            shape: $shape,
            who: $who,
            #[cfg(feature = "embed")]
            ogg: include_bytes!(concat!("../../../assets/sound/", $name, ".ogg")),
        }
    };
}

#[rustfmt::skip]
pub static CLIPS: &[Entry] = &[
    e!("meow_heis_1", Meow, Voiced, 7),
    e!("meow_heis_2", Meow, Voiced, 7),
    e!("meow_heis_3", Meow, Voiced, 7),
    e!("meow_heis_4", Meow, Voiced, 7),
    e!("meow_heis_5", Meow, Voiced, 7),
    e!("meow_heis_6", Meow, Voiced, 7),
    e!("meow_siam", Meow, Voiced, 17),
    e!("meow_gata", Meow, Voiced, 4),
    e!("meow_socks_1", Meow, Voiced, 19),
    e!("meow_socks_2", Meow, Voiced, 19),
    e!("mew_joven", Mew, Voiced, 11),
    e!("trill_niaou", Trill, Voiced, 13),
    e!("yowl_tom_1", Yowl, Voiced, 21),
    e!("yowl_tom_2", Yowl, Voiced, 21),
    e!("yowl_tom_3", Yowl, Voiced, 21),
    e!("yowl_tom_4", Yowl, Voiced, 21),
    e!("chatter_1", Chatter, Hit, 8),
    e!("chatter_2", Chatter, Hit, 8),
    e!("hiss_zabu", Hiss, Noise, 24),
    e!("purr_mysid", Purr, Loop, 12),
    e!("purr_insane", Purr, Loop, 9),
    e!("purr_bertie", Purr, Loop, 1),
    e!("purr_whisk", Purr, Loop, 23),
    e!("growl_small", DogGrowl, Noise, 3),
    e!("growl_large", DogGrowl, Noise, 2),
    e!("yowl_duel_1", Yowl, Voiced, 22),
    e!("yowl_duel_2", Yowl, Voiced, 22),
    e!("yowl_duel_3", Yowl, Voiced, 22),
    e!("whine_jem_1", Whine, Noise, 10),
    e!("whine_jem_2", Whine, Noise, 10),
    e!("whine_jem_3", Whine, Voiced, 10),
    e!("yip_jem_1", Bark, Hit, 10),
    e!("yip_jem_2", Bark, Hit, 10),
    e!("gull_laugh", Gull, Hit, 5),
    e!("gull_mew_1", Gull, Hit, 5),
    e!("gull_mew_2", Gull, Hit, 5),
    e!("gull_mew_3", Gull, Hit, 5),
    e!("gull_long", Gull, Hit, 6),
    e!("rain_1", Rain, Loop, 14),
    e!("rain_2", Rain, Loop, 14),
    e!("thunder_1", Thunder, Hit, 18),
    e!("step_hard_1", StepHard, Hit, 15),
    e!("step_hard_2", StepHard, Hit, 15),
    e!("step_gravel_1", StepGravel, Hit, 16),
    e!("step_gravel_2", StepGravel, Hit, 16),
    e!("step_gravel_3", StepGravel, Hit, 16),
    e!("step_gravel_4", StepGravel, Hit, 16),
    e!("step_gravel_5", StepGravel, Hit, 16),
    e!("step_gravel_6", StepGravel, Hit, 16),
    e!("sparrow_1", Songbird, Hit, 20),
    e!("sparrow_2", Songbird, Hit, 20),
    e!("sparrow_3", Songbird, Hit, 20),
    e!("blackbird_1", Songbird, Hit, 0),
    e!("blackbird_2", Songbird, Hit, 0),
    e!("blackbird_3", Songbird, Hit, 0),
];
