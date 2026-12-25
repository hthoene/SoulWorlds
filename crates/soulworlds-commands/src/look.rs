//! How worlds and what holds in them look in answers.

use soulkit::command::Caller;
use soulkit::message::{Message, Tone};
use soulworlds_core::name::{Key, without_colors};
use soulworlds_core::view::{Status, View, Why, World};
use soulworlds_core::world::Entry;
use soulworlds_core::world::property::{Properties, Property, UNSET};

use crate::{SoulWorlds, modify};

/// Whether a world is in lists for this sender. Whoever can change a hidden one has to find it.
pub fn is_shown(world: &World, caller: &dyn Caller<SoulWorlds>) -> bool {
    !world.entry.properties.look.hidden || caller.may(modify::NODE)
}

/// What to type for a world: its name, or its key if the name has spaces or means another one.
pub fn typed_name(view: &View, world: &World) -> String {
    let entry = &world.entry;
    let found = view.find_named(&entry.name);
    let is_it = found.is_some_and(|found| found.entry.key == entry.key);
    if is_it && !entry.name.contains(char::is_whitespace) {
        entry.name.to_string()
    } else {
        entry.key.to_string()
    }
}

/// What a world is called in answers, also one SoulWorlds does not know.
pub fn name(view: &View, key: &Key) -> String {
    let world = view.get(key);
    world.map_or_else(
        || key.short().to_owned(),
        |world| world.entry.name.to_string(),
    )
}

/// What players call a world, without colours.
pub fn alias(entry: &Entry) -> String {
    without_colors(entry.shown())
}

/// Whether a world is loaded, in words.
pub fn status(status: &Status) -> Message {
    match status {
        Status::Open(_) => Message::new("list.status.loaded"),
        Status::Opening => Message::new("list.status.opening"),
        Status::Closing(_) => Message::new("list.status.closing"),
        Status::Unloaded(Why::Failed(why)) => {
            let why = Message::clone(why).tone(Tone::Quiet);
            Message::new("list.status.failed")
                .arg(why)
                .tone(Tone::Error)
        }
        Status::Unloaded(Why::Empty) => Message::new("list.status.empty"),
        Status::Unloaded(Why::NotYet | Why::ByHand) => Message::new("list.status.unloaded"),
    }
}

/// A value for people.
pub fn text(value: String) -> Message {
    if value.is_empty() {
        Message::new("modify.value.none")
    } else {
        Message::text(value)
    }
    .tone(Tone::Value)
}

/// The value of a property for people.
pub fn value(property: &Property<Properties>, entry: &Entry) -> Message {
    let value = property.get(&entry.properties);
    if value != UNSET {
        return text(value);
    }
    if property.is_called("scale") {
        Message::text(entry.scale().to_string())
    } else {
        Message::new("modify.value.server")
    }
    .tone(Tone::Value)
}
