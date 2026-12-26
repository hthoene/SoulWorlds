//! How worlds and what holds in them look in answers.

use std::sync::Arc;

use soulkit::command::Caller;
use soulkit::message::{Message, Tone};
use soulworlds_core::name::{Key, without_colors};
use soulworlds_core::portal::{ActionType, Portal};
use soulworlds_core::view::{Status, View, Why, World};
use soulworlds_core::world::property::{Properties, Property, UNSET};
use soulworlds_core::world::{Entry, Environment};
use soulworlds_core::{access, link};

use crate::{SoulWorlds, modify};

/// Whether a world is in lists for this sender. Whoever can change worlds has to find those that are
/// hidden or closed to them; one another plugin looks after is nobody's here.
pub fn is_shown(world: &World, caller: &dyn Caller<SoulWorlds>) -> bool {
    is_shown_to(world, &caller.own().view, &|node| caller.may(node))
}

/// The same for somebody with these permissions.
pub fn is_shown_to(world: &World, view: &View, may: &dyn Fn(&str) -> bool) -> bool {
    let entry = &world.entry;
    if view.claims.of(&entry.name, &entry.key).is_some() {
        return false;
    }
    let is_open = || access::has_access(view, &entry.key, may).is_ok();
    (!entry.properties.look.hidden && is_open()) || may(modify::NODE)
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

/// The kind of a world, in words.
pub const fn kind(environment: Environment) -> &'static str {
    match environment {
        Environment::Normal => "list.environment.normal",
        Environment::Nether => "list.environment.nether",
        Environment::End => "list.environment.end",
    }
}

/// Which worlds and portals name a world that is about to be made: with where they respawn, whom they let in, or
/// where their portals lead. They mean it from then on. `None` if none does.
pub fn naming(view: &View, new: &Key) -> Option<Message> {
    let is_it = |text: &str| Key::parse(text).as_ref() == Some(new);
    let does = |world: &&World| {
        let entry = &world.entry;
        let own = view.links.find(entry.key.short());
        let mut ways = link::Portal::ALL
            .iter()
            .filter_map(|&(portal, _)| own?.to(portal));
        is_it(&entry.properties.respawn.respawn_world)
            || entry
                .properties
                .access
                .world_blacklist
                .iter()
                .any(|name| is_it(name))
            || ways.any(is_it)
    };
    let names = view.worlds().iter().filter(does);
    let names = names.map(|world| Message::text(&*world.entry.name));
    let leads = |portal: &&Arc<Portal>| {
        let rules = &portal.rules;
        let to = rules
            .action
            .strip_prefix("w:")
            .or(rules.action.strip_prefix("e:"));
        let to = to.unwrap_or(&rules.action).split(':').next();
        rules.action_type == ActionType::Destination && to.is_some_and(is_it)
    };
    let portals = view.portals().all().iter().filter(leads);
    let portals = portals.map(|portal| Message::new("kind.portal").arg(&*portal.name));
    let names: Vec<_> = names.chain(portals).collect();
    (!names.is_empty()).then(|| Message::new("kind.named-by").arg(Message::listed(names)))
}

/// Whether a world is loaded, in words.
pub fn status(status: &Status) -> Message {
    match status {
        Status::Open(_) => Message::new("list.status.loaded"),
        Status::Opening => Message::new("list.status.opening"),
        Status::Closing(_) | Status::Leaving(_) => Message::new("list.status.closing"),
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
