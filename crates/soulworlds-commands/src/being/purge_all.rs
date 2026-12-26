//! `/worlds purge-all-entities`: removes beings of some kinds, or of all.

use soulkit::arguments;
use soulkit::command::{Caller, Fault, Kind, LongSwitch, Offers, Optional};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::rule::Purge;
use soulworlds_core::world::property::Beings;

use crate::seen::asker;
use crate::kind::{KnownWorld, open_world_of};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        kinds: Option<Vec<Beings>> = Optional(SomeKinds),
        also_named: bool = LongSwitch("also-named", None),
    }
}

pub const COMMAND: Command = Command::new(&["purge-all-entities"], "soulworlds.core.purgeall", |given, call| {
    let Input {
        world,
        kinds,
        also_named,
    } = Input::read(given)?;
    let world = open_world_of(call, world)?;
    let all = || Beings::ALL.iter().map(|&(_, beings)| beings).collect();
    let purge = Purge {
        kinds: Some(kinds.unwrap_or_else(all)),
        with_named: also_named,
    };
    call.own().server.purge(&world.entry.key, purge, asker(call.caller()))?;
    Ok(Message::new("being.purge.begun").arg(&*world.entry.name).into())
})
.within(&WORLDS)
.text("being.purge-all")
.takes(Input::PARAMS);

/// Kinds of beings with commas between them.
#[derive(Clone, Copy, Debug)]
struct SomeKinds;

impl Kind<SoulWorlds> for SomeKinds {
    type Value = Vec<Beings>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Vec<Beings>, Fault> {
        let read = |word| {
            let unknown = || Fault::all(text, Message::new("being.no-kind").arg(word));
            Beings::parse(word).ok_or_else(unknown)
        };
        text.split(',').map(read).collect()
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        offers.from(offers.typed.rfind(',').map_or(0, |comma| comma + 1));
        for (word, _) in Beings::ALL {
            offers.add(word);
        }
    }

    fn explain(&self) -> Message {
        Message::new("being.kinds")
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::world::property::Beings;

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_takes_what_was_typed() {
        let town = Town::new("purge", &["Arena"]);
        let typed = |line: &str| {
            let console = Somebody::console(town.seen());
            let line = format!("/worlds {line}");
            type_line(COMMANDS, &line, &console, &english()).lines
        };
        assert_eq!(typed("purge-all-entities arena"), ["Arena is not loaded."]);
        town.open("arena", 1);
        let begun = ["Beings of Arena are being removed."];
        assert_eq!(typed("purge-all-entities arena animal,misc --also-named"), begun);
        let asked = "arena Purge { kinds: Some([Animal, Misc]), with_named: true }";
        assert_eq!(town.asked(), [asked]);
        assert_eq!(typed("purge-all-entities arena animal,dragon")[0], "There is no kind dragon.");
        assert_eq!(typed("purge-entities arena"), ["Every being may appear in Arena, so there is nothing to remove."]);
        town.edit("arena", |entry| entry.properties.spawning[Beings::Monster].spawn = false);
        assert_eq!(typed("purge-entities arena"), begun);
        assert_eq!(town.asked(), ["arena Purge { kinds: None, with_named: false }"]);
    }
}
