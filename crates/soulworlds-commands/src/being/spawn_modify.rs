//! `/worlds entity-spawn-config modify`: changes which beings appear in a world.

use soulkit::arguments;
use soulkit::command::kind::Rest;
use soulkit::command::{Caller, Fault, Kind, Offers, Optional, Required};
use soulkit::message::{Message, Tone};
use soulworlds_core::name::Key;
use soulworlds_core::world::property::{Beings, Choice, Form, Property, Spawn, UNSET};

use super::NODE;
use crate::kind::{KnownWorld, world_of};
use crate::modify::{ACTIONS, Action, ask, at_value, edit, needed};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        kind: Beings = Required(OneKind),
        action: Action = Required(ACTIONS),
        property: &'static Property<Spawn> = Required(OneProperty),
        value: Option<String> = Optional(NewValue),
    }
}

pub const COMMAND: Command = Command::new(&["entity-spawn-config modify"], NODE, |given, call| {
    let Input {
        world,
        kind,
        action,
        property,
        value: typed,
    } = Input::read(given)?;
    let world = world_of(call, world)?;
    let typed = needed(call, action, typed)?;
    let mut tried = world.entry.properties.spawning[kind].clone();
    let applied = action.apply(property, &mut tried, &typed);
    applied.map_err(|why| at_value(call, &typed, why))?;
    let name = format!("spawning.{}.{}", kind.word(), property.name());
    ask(call, &world, &name, Some(&property.get(&tried)))?;
    let now = edit(call, &world, |entry| {
        let spawn = &mut entry.properties.spawning[kind];
        action.apply(property, spawn, &typed)?;
        Ok(value(property, spawn))
    })?;
    Ok(Message::new("being.spawn.done")
        .arg(property.name())
        .arg(kind.word())
        .arg(&*world.entry.name)
        .arg(now)
        .into())
})
.within(&WORLDS)
.text("being.spawn-modify")
.takes(Input::PARAMS);

/// The value for people.
pub fn value(property: &Property<Spawn>, spawn: &Spawn) -> Message {
    let value = property.get(spawn);
    let shown = match &*value {
        "" => Message::new("modify.value.none"),
        UNSET => Message::new("modify.value.server"),
        _ => Message::text(value),
    };
    shown.tone(Tone::Value)
}

/// A kind of beings by its word.
#[derive(Clone, Copy, Debug)]
struct OneKind;

impl Kind<SoulWorlds> for OneKind {
    type Value = Beings;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Beings, Fault> {
        let unknown = || Fault::all(text, Message::new("being.no-kind").arg(text));
        Beings::parse(text).ok_or_else(unknown)
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for (word, _) in Beings::ALL {
            offers.add(word);
        }
    }

    fn explain(&self) -> Message {
        Message::new("being.kind")
    }
}

fn find(text: &str) -> Option<&'static Property<Spawn>> {
    let mut all = Spawn::PROPERTIES.iter();
    all.find(|property| property.is_called(text))
}

/// One of the properties each kind has.
#[derive(Clone, Copy, Debug)]
struct OneProperty;

impl Kind<SoulWorlds> for OneProperty {
    type Value = &'static Property<Spawn>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Self::Value, Fault> {
        let unknown = || Fault::all(text, Message::new("modify.change.unknown").arg(text));
        find(text).ok_or_else(unknown)
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let action = offers.earlier("action");
        let is_list = action.is_some_and(|action| ["add", "remove"].contains(&action));
        for property in Spawn::PROPERTIES {
            if !is_list || property.form == Form::List {
                offers.add(&property.name());
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("modify.change.property")
    }
}

/// What it shall be, up to the end of the line.
#[derive(Clone, Copy, Debug)]
struct NewValue;

impl Kind<SoulWorlds> for NewValue {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let is_reset = offers.earlier("action") == Some("reset");
        let property = offers.earlier("property").and_then(find);
        let Some(property) = property.filter(|_| !is_reset) else {
            return;
        };
        for choice in property.choices() {
            if let Choice::Word(word) = choice {
                offers.add(word);
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("modify.change.value")
    }

    fn rest(&self) -> Rest {
        Rest::ButFlags
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::world::property::{Beings, Rate};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn each_kind_is_changed_for_itself() {
        let town = Town::new("spawning", &["Arena"]);
        let typed = |line: &str| {
            let console = Somebody::console(town.seen());
            let line = format!("/worlds entity-spawn-config {line}");
            type_line(COMMANDS, &line, &console, &english()).lines
        };
        let modify = |line: &str| typed(&format!("modify arena {line}"));
        assert_eq!(modify("monster set spawn no"), ["spawn of monster in Arena is now false."]);
        let added = modify("monster add exceptions zombie,minecraft:husk");
        assert_eq!(added, ["exceptions of monster in Arena is now minecraft:zombie,minecraft:husk."]);
        assert_eq!(modify("animal set tick-rate 7"), ["tick-rate of animal in Arena is now 7."]);
        let spawning = town.entry("arena").properties.spawning;
        assert!(!spawning[Beings::Monster].spawn && spawning[Beings::Animal].spawn);
        assert_eq!(spawning[Beings::Animal].tick_rate, Rate::Number(7));
        let reset = modify("animal reset tick-rate");
        assert_eq!(reset, ["tick-rate of animal in Arena is now as the server says."]);
        assert_eq!(modify("dragon set spawn no")[0], "There is no kind dragon.");
        assert_eq!(modify("monster set spawn 5")[0], "Must be true or false.");
        let told = typed("info arena --filter monster");
        assert_eq!(told.len(), 5, "{told:?}");
        assert_eq!(told[..2], ["Beings in Arena", "monster · spawn: false"]);
    }
}
