//! `/worlds inventories info`: whose sets belong into a world, and what a group shares.

use soulkit::arguments;
use soulkit::command::{Caller, Fault, Kind, Offers, Required};
use soulkit::message::{Message, Tone};
use soulworlds_core::group::{Owner, Worlds};
use soulworlds_core::named::Named as _;

use super::{listed, shares, shown, worlds_of};
use super::kinds::{OneGroup, OnePlace};
use crate::kind::KnownWorld;
use crate::modify::line;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        place: String = Required(PlaceName),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories info", "inv info"],
    "soulworlds.inventories.info",
    |given, call| {
        let name = Input::read(given)?.place;
        let view = &call.own().view;
        let fact = |key, value| line(Message::new(key).tone(Tone::Quiet), value);
        let mut lines = Vec::new();
        if let Some(world) = view.find(&name) {
            let entry = &world.entry;
            lines.push(Message::new("inventory.info.world").arg(&*entry.name).heading());
            let wants = view.wants_of(&entry.name, &entry.key, entry.identity);
            for (owner, own) in wants.parts() {
                let whose = match owner {
                    Owner::World(_) => Message::new("inventory.info.itself").tone(Tone::Quiet),
                    Owner::Group(number) => {
                        let mut all = view.groups().all().iter();
                        let group = all.find(|group| group.number == *number);
                        group.map_or_else(|| Message::text("?"), |group| shown(group))
                    }
                };
                lines.push(line(whose, shares(*own)));
            }
            if wants.parts().is_empty() {
                lines.push(Message::new("inventory.info.untouched"));
            }
        }
        if let Some(group) = view.groups().find(&name) {
            lines.push(Message::new("inventory.info.group").arg(group.name()).heading());
            lines.push(fact("inventory.info.worlds", worlds_of(group)));
            let all = view.worlds().iter().map(|world| &world.entry);
            let own = all.filter(|entry| group.has(&entry.name, &entry.key));
            let own: Vec<_> = own.map(|entry| entry.name.to_string()).collect();
            if !group.worlds.iter().all(Worlds::is_one) {
                lines.push(fact("inventory.info.found", listed(&own)));
            }
            lines.push(fact("inventory.info.shares", shares(group.shares)));
            if !group.disabled.is_empty() {
                lines.push(fact("inventory.info.disabled", shares(group.disabled)));
            }
        }
        Ok(lines.into())
    },
)
.within(&WORLDS)
.text("inventory.info")
.takes(Input::PARAMS);

/// The name of a world or group; both may have it.
#[derive(Clone, Copy, Debug)]
struct PlaceName;

impl Kind<SoulWorlds> for PlaceName {
    type Value = String;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        OnePlace.parse(text, caller)?;
        Ok(text.rsplit('=').next().unwrap_or(text).to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        KnownWorld.suggest(caller, offers);
        OneGroup.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        OnePlace.explain()
    }
}
