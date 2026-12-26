//! `/worlds meta modify`: changes such a text.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Rest, Word};
use soulkit::command::{Caller, Fault, Kind, Offers, Optional, Required};
use soulkit::message::{Message, Tone};
use soulworlds_core::name::Key;
use soulworlds_core::world::NotMeta;

use super::{Action, ask, at_value, edit};
use crate::kind::{KnownWorld, world_of};
use crate::{Command, SoulWorlds, WORLDS};

/// Who may change them.
pub const NODE: &str = "soulworlds.core.meta.modify";

const ACTIONS: Choice<Action> = Choice(&[(&["set"], Action::Set), (&["remove"], Action::Remove)]);

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        action: Action = Required(ACTIONS),
        key: String = Required(Word),
        value: Option<String> = Optional(NewText),
    }
}

pub const COMMAND: Command = Command::new(&["meta modify"], NODE, |given, call| {
    let Input {
        world,
        action,
        key,
        value,
    } = Input::read(given)?;
    let world = world_of(call, world)?;
    let name = &*world.entry.name;
    let shown = Message::text(&*key).tone(Tone::Value);
    if action == Action::Remove {
        if let Some(value) = value {
            return Err(at_value(call, &value, Message::new("common.surplus")));
        }
        let missing = || Message::new("modify.meta.not-there").arg(&*key).arg(name);
        if world.entry.meta.get(&key).is_some() {
            ask(call, &world, &format!("meta.{key}"), None)?;
        }
        edit(call, &world, |entry| {
            entry.meta.remove(&key).then_some(()).ok_or_else(missing)
        })?;
        return Ok(Message::new("modify.meta.removed").arg(shown).arg(name).into());
    }
    let missing = || Fault::end(Message::new("common.missing").arg("value"));
    let value = value.ok_or_else(missing)?;
    let mut tried = world.entry.meta.clone();
    tried.set(&key, &value).map_err(NotMeta::message)?;
    ask(call, &world, &format!("meta.{key}"), Some(&value))?;
    edit(call, &world, |entry| {
        entry.meta.set(&key, &value).map_err(NotMeta::message)
    })?;
    Ok(Message::new("modify.change.done")
        .arg(shown)
        .arg(name)
        .arg(Message::text(value).tone(Tone::Value))
        .into())
})
.within(&WORLDS)
.text("modify.meta-modify")
.takes(Input::PARAMS);

/// A text up to the end of the line.
#[derive(Clone, Copy, Debug)]
struct NewText;

impl Kind<SoulWorlds> for NewText {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("modify.meta.value")
    }

    fn rest(&self) -> Rest {
        Rest::ButFlags
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn texts_are_kept_with_the_world() {
        let town = Town::new("meta", &["Arena"]);
        let typed = |line: &str| {
            let anna = Somebody::console(town.seen());
            let line = format!("/worlds meta {line}");
            type_line(COMMANDS, &line, &anna, &english()).lines
        };
        assert_eq!(typed("info arena"), ["Arena has no such texts."]);
        let set = typed("modify arena set team red and blue");
        assert_eq!(set, ["team of Arena is now red and blue."]);
        assert_eq!(town.entry("arena").meta.get("team"), Some("red and blue"));
        assert_eq!(typed("info arena"), ["Texts of Arena", "team: red and blue"]);
        assert_eq!(typed("modify arena remove team"), ["team is no longer at Arena."]);
        assert_eq!(typed("modify arena remove team"), ["There is no team at Arena."]);
        assert!(typed("modify arena set team")[0].starts_with("Something is missing"));
    }
}
