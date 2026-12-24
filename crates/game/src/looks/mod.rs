//! How animals are drawn. Each way watches [`Actor`](crate::actors::Actor) and adds to its entity whatever
//! it needs, so one can be swapped for another without the rest of the game noticing.

pub mod coat;
#[cfg(feature = "fur")]
mod fur;
mod skin;

use bevy::prelude::*;

pub fn install(app: &mut App, stand_ins: bool) {
    #[cfg(feature = "fur")]
    if !stand_ins {
        app.add_plugins(fur::plugin);
        return;
    }
    let _ = stand_ins;
    app.add_plugins(skin::plugin);
}
