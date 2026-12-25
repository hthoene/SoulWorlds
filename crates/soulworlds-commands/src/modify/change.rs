//! `/worlds modify`: changes a property of a world.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Rest};
use soulkit::command::{Call, Caller, Failure, Fault, Kind, Offers, Optional, Required};
use soulkit::message::{Message, Tone};
use soulworlds_core::name::Key;
use soulworlds_core::store;
use soulworlds_core::view::World;
use soulworlds_core::world::property::{self, Choice as Offered, Form, Properties, Property};

use super::NODE;
use crate::kind::{KnownWorld, world_of};
use crate::{Command, SoulWorlds, WORLDS, look};

/// What to do with a property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Set,
    Add,
    Remove,
    Reset,
}

const ACTIONS: Choice<Action> = Choice(&[
    (&["set"], Action::Set),
    (&["add"], Action::Add),
    (&["remove"], Action::Remove),
    (&["reset"], Action::Reset),
]);

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        action: Action = Required(ACTIONS),
        property: &'static Property<Properties> = Required(OneProperty),
        value: Option<String> = Optional(NewValue),
    }
}

pub const COMMAND: Command = Command::new(&["modify"], NODE, |given, call| {
    let Input {
        world,
        action,
        property,
        value,
    } = Input::read(given)?;
    if call.own().view.is_closed {
        return Err(store::closed().message().into());
    }
    let world = world_of(call, world)?;
    let value = match (action, value) {
        (Action::Reset, None) => String::new(),
        (Action::Reset, Some(value)) => {
            return Err(at_value(call, &value, Message::new("common.surplus")));
        }
        (_, None) => return Err(Fault::end(Message::new("common.missing").arg("value")).into()),
        (_, Some(value)) => value,
    };
    let apply = |to: &mut Properties| match action {
        Action::Set => property.set(to, &value),
        Action::Add => property.add(to, &value),
        Action::Remove => property.remove(to, &value),
        Action::Reset => {
            property.reset(to);
            Ok(())
        }
    };
    // A mistake touches nothing.
    apply(&mut world.entry.properties.clone()).map_err(|why| at_value(call, &value, why))?;
    let mut changed = None;
    call.own().server.change(&mut |view| {
        if !view.is_closed {
            // The world may have another value by now, or be gone.
            changed = view.edit(&world.entry.key, |entry| {
                apply(&mut entry.properties).map(|()| look::value(property, entry))
            });
        }
    });
    let gone = || Message::new("kind.unknown-here").arg(&*world.entry.name);
    let now = changed.ok_or_else(gone)??;
    Ok(Message::new("modify.change.done")
        .arg(property.name())
        .arg(&*world.entry.name)
        .arg(now)
        .into())
})
.within(&WORLDS)
.text("modify.change")
.takes(Input::PARAMS);

/// Something wrong with the value, which stands at the end of the line.
fn at_value(call: &Call<'_, SoulWorlds>, value: &str, what: Message) -> Failure {
    let line = call.line().trim_end();
    let end = line.trim_end_matches(['"', '\'']);
    match end.strip_suffix(value) {
        Some(before) if !value.is_empty() => Fault::new(before.len()..end.len(), what).into(),
        _ => what.tone(Tone::Error).into(),
    }
}

/// A property by its name.
#[derive(Clone, Copy, Debug)]
struct OneProperty;

impl Kind<SoulWorlds> for OneProperty {
    type Value = &'static Property<Properties>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Self::Value, Fault> {
        let unknown = || Fault::all(text, Message::new("modify.change.unknown").arg(text));
        property::find(text).ok_or_else(unknown)
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let action = offers.earlier("action");
        let is_list = action.is_some_and(|action| ["add", "remove"].contains(&action));
        for property in property::all().filter(|one| !is_list || one.form == Form::List) {
            offers.add(&property.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("modify.change.property")
    }
}

/// What a property shall be, up to the end of the line. What can be typed depends on the property.
#[derive(Clone, Copy, Debug)]
struct NewValue;

impl Kind<SoulWorlds> for NewValue {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let is_action = |action| offers.earlier("action") == Some(action);
        let (is_reset, is_removal) = (is_action("reset"), is_action("remove"));
        let property = offers.earlier("property").and_then(property::find);
        let Some(property) = property.filter(|_| !is_reset) else {
            return;
        };
        let view = &caller.own().view;
        if property.form == Form::List {
            offers.from(offers.typed.rfind(',').map_or(0, |comma| comma + 1));
        }
        if is_removal {
            for value in values_now(property, caller, offers) {
                offers.add(&value);
            }
            return;
        }
        for choice in property.choices() {
            match choice {
                Offered::Word(word) => offers.add(word),
                Offered::World => view
                    .worlds()
                    .iter()
                    .filter(|world| look::is_shown(world, caller))
                    .for_each(|world| offers.add(&look::typed_name(view, world))),
                // The server knows them, and nobody has asked for a list of them yet.
                Offered::Being | Offered::Item => {}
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

/// The values of a list in the world the line is about.
fn values_now(
    property: &Property<Properties>,
    caller: &dyn Caller<SoulWorlds>,
    offers: &Offers<'_>,
) -> Vec<String> {
    let view = &caller.own().view;
    let named = offers.earlier("world").and_then(|name| view.find(name));
    let here = || view.get(&Key::parse(&caller.world()?)?);
    let world: Option<&World> = named.or_else(here);
    let values = world.map(|world| property.get(&world.entry.properties));
    let values = values.unwrap_or_default();
    let values = values.split(',').filter(|value| !value.is_empty());
    values.map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_changes_the_worlds_in_force() {
        let town = Town::new("modify", &["Arena", "overworld"]);
        let typed = |line: &str| {
            let anna = Somebody::player(town.seen());
            type_line(COMMANDS, line, &anna, &english()).lines
        };
        assert_eq!(typed("/worlds modify arena set PVP no"), ["pvp of Arena is now false."]);
        assert!(!town.entry("arena").properties.play.pvp);
        // The one the sender stands in.
        assert_eq!(typed("/worlds modify set hunger off"), ["hunger of overworld is now false."]);
        assert_eq!(
            typed("/worlds modify Arena set alias \"&aMy  Hall\""),
            ["alias of Arena is now &aMy  Hall."]
        );
        assert_eq!(typed("/worlds modify arena set alias My Hall"), ["alias of Arena is now My Hall."]);
        assert_eq!(typed("/worlds modify my\\ hall reset alias"), ["alias of Arena is now none."]);
        let add = "/worlds modify arena add world-blacklist Lobby,mine";
        assert_eq!(typed(add), ["world-blacklist of Arena is now Lobby,mine."]);
        let remove = "/worlds modify arena remove world-blacklist lobby";
        assert_eq!(typed(remove), ["world-blacklist of Arena is now mine."]);
        assert_eq!(typed("/worlds modify arena reset difficulty"), ["difficulty of Arena is now as the server says."]);
    }

    #[test]
    fn mistakes_change_nothing_and_show_their_place() {
        let town = Town::new("modify-wrong", &["arena"]);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let before = town.entry("arena");
        for (line, why, place) in [
            ("arena set pvp maybe", "Must be true or false.", "maybe ← here"),
            ("arena set moon 1", "There is no property moon.", "moon ← here"),
            ("arena set pvp", "Something is missing here: value.", "pvp ← here"),
            ("arena reset pvp 1", "This is too much.", "1 ← here"),
            ("arena add pvp true", "pvp has one value. Use `set` for it.", "true ← here"),
            ("moon set pvp true", "There is no world moon.", "moon ← here"),
        ] {
            let told = typed(&format!("/worlds modify {line}"));
            assert_eq!(told[0].replace('`', ""), why.replace('`', ""), "{line}");
            assert!(told[1].contains(place), "{line} {told:?}");
        }
        assert_eq!(town.entry("arena"), before);
        town.close();
        let anna = Somebody::player(town.seen());
        let told = type_line(COMMANDS, "/worlds modify arena set pvp no", &anna, &english());
        assert!(told.lines[0].starts_with("worlds.toml: "), "{told:?}");
        assert_eq!(town.entry("arena"), before);
    }

    #[test]
    fn suggestions_depend_on_what_stands_before() {
        let town = Town::new("modify-suggest", &["Arena", "lobby"]);
        town.edit("arena", |entry| {
            entry.properties.access.world_blacklist = ["mine".into(), "lobby".into()].into();
        });
        let anna = Somebody::player(town.seen());
        let offered = |line: &str| {
            let line = format!("/worlds modify {line}");
            let ends = complete_line(COMMANDS, &line, &anna).into_iter();
            let ends = ends.map(|own| own.rsplit(' ').next().unwrap_or_default().to_owned());
            ends.collect::<Vec<_>>()
        };
        assert_eq!(offered("arena "), ["set", "add", "remove", "reset"]);
        assert_eq!(offered("arena add "), ["world-blacklist"]);
        assert_eq!(offered("arena set portal-form n"), ["none", "nether"]);
        assert_eq!(offered("set respawn-world "), ["Arena", "lobby"]);
        assert_eq!(offered("arena set world-blacklist x,lo"), ["x,lobby"]);
        assert_eq!(offered("arena remove world-blacklist "), ["mine", "lobby"]);
        assert_eq!(offered("arena reset pvp "), Vec::<String>::new());
    }
}
