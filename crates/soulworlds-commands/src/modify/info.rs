//! `/worlds info`: what is known about a world, and its properties.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, Optional};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::name::Key;
use soulworlds_core::view::World;
use soulworlds_core::world::property::{self, Property, Properties};

use super::{INFO, NODE};
use crate::kind::{KnownWorld, world_of};
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look, rule};

/// A line: a property, or something else about a world.
#[derive(Clone, Copy, Debug)]
enum Line {
    /// By its name.
    Of(&'static str),
    /// By its text and what it is.
    Fact(&'static str, fn(&World) -> Message),
}
use Line::{Fact, Of};

/// The order of the original. Properties that are not here follow at the end.
const FIRST: &[Line] = &[
    Fact("modify.info.key", |world| copied(world.entry.key.as_str())),
    Fact("modify.info.name", |world| Message::text(&*world.entry.name)),
    Of("alias"),
    Fact("modify.info.identity", |world| match world.entry.identity {
        Some(identity) => copied(&identity.to_string()),
        None => Message::new("modify.info.not-yet"),
    }),
    Fact("modify.info.status", |world| look::status(&world.status)),
    Of("gamemode"),
    Of("difficulty"),
    Of("respawn-world"),
    Of("bed-respawn"),
    Of("anchor-respawn"),
    Fact("modify.info.seed", |world| match world.entry.seed {
        Some(seed) => copied(&seed.to_string()),
        None => Message::new("modify.info.not-yet"),
    }),
    Fact("modify.info.environment", |world| Message::text(world.entry.environment.word())),
    Fact("modify.info.generator", |world| match (&*world.entry.generator, &*world.entry.generator_settings) {
        ("", _) => Message::text("normal"),
        (generator, "") => Message::text(generator),
        (generator, settings) => Message::text(format!("{generator} {settings}")),
    }),
    Fact("modify.info.structures", |world| Message::text(world.entry.has_structures.to_string())),
    Of("auto-load"),
    Of("entryfee-enabled"),
    Of("entryfee-amount"),
    Of("entryfee-currency"),
    Of("scale"),
    Of("allow-weather"),
    Of("allow-flight"),
    Of("allow-advancement-grant"),
    Of("auto-heal"),
    Of("hunger"),
    Of("pvp"),
    Of("portal-form"),
    Of("player-limit"),
    Of("world-blacklist"),
];

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(&["info"], INFO, |given, call| {
    let Input { world, page, filter } = Input::read(given)?;
    let world = world_of(call, world)?;
    let typed = look::typed_name(&call.own().view, &world);
    let can_change = call.may(NODE);
    let property = |property: &Property<Properties>| {
        let name = property.name();
        let text = format!("{name} {}", property.get(&world.entry.properties));
        let mut label = Message::text(&*name).tone(Tone::Quiet);
        if can_change {
            let change = format!("/worlds modify {typed} set {name} ");
            label = label.tone(Tone::Accent).click(Click::Suggest(change));
        }
        let label = label.hover(Message::text(property.about.trim()));
        (text, line(label, look::value(property, &world.entry)))
    };
    let view = &call.own().view;
    let shared = (!view.has_values(&world.entry.key)).then(|| (String::new(), rule::shared()));
    let first = FIRST.iter().filter_map(|one| match *one {
        Of(name) => Some(property(property::find(name)?)),
        Fact(key, fact) => {
            let value = fact(&world);
            let text = key.rsplit('.').next().unwrap_or(key).to_owned();
            Some((text, line(Message::new(key).tone(Tone::Quiet), value)))
        }
    });
    let is_first = |property: &&'static Property<Properties>| {
        FIRST.iter().any(|one| matches!(one, Of(name) if property.is_called(name)))
    };
    let others = property::all().filter(|one| !is_first(one)).map(property);
    let list = List {
        title: Message::text(&*world.entry.name),
        lines: shared.into_iter().chain(first).chain(others).collect(),
        // There is always something but for what a filter leaves.
        nothing: Message::new("kind.unknown-here").arg(&*world.entry.name),
        command: format!("/worlds info {typed}"),
        page,
        filter,
    };
    list.answer(call)
})
.within(&WORLDS)
.text("modify.info")
.takes(Input::PARAMS);

/// A label and what stands behind it.
pub fn line(label: Message, value: Message) -> Message {
    Message::new("modify.info.line").arg(label).arg(value)
}

/// Something long that is needed elsewhere.
fn copied(text: &str) -> Message {
    Message::text(text).tone(Tone::Accent).click(Click::Copy(text.to_owned()))
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_shows_every_property_once() {
        let known = FIRST.iter().filter(|line| match line {
            Of(name) => property::find(name).is_some(),
            Fact(..) => true,
        });
        assert_eq!(known.count(), FIRST.len());

        let town = Town::new("info", &["Arena", "arena_nether"]);
        town.edit("arena", |entry| {
            entry.seed = Some(-5);
            entry.properties.look.alias = "&aHall".into();
        });
        let console = Somebody::console(town.seen());
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let told = typed("/worlds info arena", &console);
        assert_eq!(told[..4], ["Arena", "key: minecraft:arena", "name: Arena", "alias: &aHall"]);
        for line in [
            "loaded: not loaded",
            "difficulty: as the server says",
            "respawn-world: none",
            "seed: -5",
            "scale: 1",
            "view-distance: 0",
        ] {
            assert!(told.iter().any(|own| own == line), "{line} {told:?}");
        }
        for property in property::all() {
            let start = format!("{}: ", property.name());
            let count = told.iter().filter(|line| line.starts_with(&start)).count();
            assert_eq!(count, 1, "{property:?}");
        }
        let nether = typed("/worlds info arena_nether --filter scale", &console);
        assert_eq!(nether, ["arena_nether", "scale: 8"]);
        let anna = Somebody::player(town.seen());
        assert_eq!(typed("/worlds info arena", &anna)[0], "Arena · page 1 of 5");
        assert_eq!(typed("/worlds info", &anna)[0], "SoulWorlds does not know the world overworld.");
    }
}
