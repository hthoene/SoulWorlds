//! A server with many worlds, every other one loaded.

use std::sync::Arc;

use soulworlds_core::name::{Key, new_world};
use soulworlds_core::settings::Settings;
use soulworlds_core::view::{Status, View, WorldNumber};
use soulworlds_core::world::{Entry, Environment};

pub const COUNT: u32 = 1000;

pub fn number(index: u32) -> WorldNumber {
    WorldNumber {
        index,
        generation: 1,
    }
}

#[allow(clippy::unwrap_used, reason = "a test may stop")]
pub fn key(index: u32) -> Key {
    new_world(&format!("w{index}")).unwrap().1
}

/// Worlds as they are on servers: with an alias, some rules and a note.
#[allow(clippy::unwrap_used, reason = "a test may stop")]
pub fn view() -> View {
    let entries = (0..COUNT).map(|index| {
        let mut entry = Entry::new(format!("w{index}"), key(index), Environment::Normal);
        entry.properties.look.alias = format!("The {index}").into();
        entry.properties.play.pvp = index % 2 == 1;
        entry.meta.set("owner", "somebody").unwrap();
        entry
    });
    let mut view = View::new(Arc::new(Settings::default()), entries.collect());
    for index in (0..COUNT).step_by(2) {
        view.set_status(&key(index), Status::Open(number(index)));
    }
    view
}
