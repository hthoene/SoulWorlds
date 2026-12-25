//! `/worlds netherportals link`: lets a kind of portal lead to a world.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::link::{Link, Portal};
use soulworlds_core::name::Key;
use soulworlds_core::view::World;

use super::{PORTALS, portals};
use crate::kind::{KnownWorld, world_of};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        portal: Portal = Required(PORTALS),
        from: Option<Key> = Optional(KnownWorld),
        to: Key = Required(KnownWorld),
        bidirectional: bool = LongSwitch("bidirectional", Some('b')),
    }
}

pub const COMMAND: Command = Command::new(
    &["netherportals link", "np link"],
    "soulworlds.netherportals.link",
    |given, call| {
        let given = Input::read(given)?;
        let (from, to) = (world_of(call, given.from)?, world_of(call, Some(given.to))?);
        let is_off = from.entry.key == to.entry.key;
        let mut ways = vec![(&from, &to)];
        if given.bidirectional && !is_off {
            ways.push((&to, &from));
        }
        let mut is_closed = false;
        call.own().server.change(call.sender(), &mut |view| {
            is_closed = view.links.is_closed;
            if is_closed {
                return;
            }
            for (from, to) in &ways {
                let to = look::typed_name(view, to);
                let entry = &from.entry;
                let known = view.links.find(entry.key.short()).cloned();
                // What was meant for an earlier world with this name does not count for this one.
                let known = known.filter(|link| !link.is_lost(entry));
                let mut link =
                    known.unwrap_or_else(|| Link::new(entry.key.clone(), entry.identity));
                link.set(given.portal, Some(&to));
                view.links.set(link);
            }
        });
        if is_closed {
            return Err(Message::new("link.closed").into());
        }
        if is_off {
            let off = Message::new("link.switched-off").arg(portals(given.portal));
            return Ok(off.arg(&*from.entry.name).into());
        }
        let line = |(from, to): (&World, &World)| {
            Message::new("link.linked")
                .arg(portals(given.portal))
                .arg(&*from.entry.name)
                .arg(&*to.entry.name)
        };
        Ok(ways.into_iter().map(line).collect::<Vec<_>>().into())
    },
)
.within(&WORLDS)
.text("link.link")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};
    use soulworlds_core::world::Identity;

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn portals_are_linked_listed_and_unlinked() {
        let town = Town::new("links", &["overworld", "Arena", "arena_nether", "deep"]);
        let typed = |line: &str| {
            let anna = Somebody::player(town.seen());
            type_line(COMMANDS, line, &anna, &english()).lines
        };
        let list = || typed("/wo np list");
        let by_name = "Arena <---> arena_nether · Nether · by name";
        assert_eq!(list(), ["Links", by_name]);
        assert_eq!(
            typed("/worlds netherportals link nether arena DEEP -b"),
            ["Nether portals in Arena lead to deep.", "Nether portals in deep lead to Arena."]
        );
        assert_eq!(typed("/wo np link end deep"), ["End portals in overworld lead to deep."]);
        assert_eq!(
            list(),
            [
                "Links",
                "Arena <---> deep · Nether",
                "arena_nether --> Arena · Nether · by name",
                "overworld --> deep · End",
            ]
        );
        assert_eq!(typed("/wo np list end"), ["Links", "overworld --> deep · End"]);
        assert_eq!(
            typed("/wo np link nether arena arena"),
            ["Nether portals in Arena are switched off."]
        );
        assert_eq!(typed("/wo np list nether")[1], "Arena · Nether · switched off");
        assert_eq!(
            typed("/wo np unlink nether arena"),
            ["Nether portals in Arena are not linked any more. By name they lead to arena_nether."]
        );
        typed("/wo np link nether arena deep -b");
        assert_eq!(
            typed("/wo np unlink nether deep --bidirectional"),
            [
                "Nether portals in deep are not linked any more. They lead nowhere.",
                "Nether portals in Arena are not linked any more. By name they lead to arena_nether.",
            ]
        );
        assert_eq!(
            typed("/wo np unlink nether deep"),
            ["Nether portals in deep are not linked."]
        );
        typed("/wo np link nether deep arena");
        let kept = typed("/wo np unlink nether deep -b");
        assert_eq!(kept[1], "Those in Arena do not lead back to it by a link and stay as they are.");
    }

    #[test]
    fn a_link_of_a_world_that_is_gone_can_be_taken_away() {
        let town = Town::new("links-gone", &["arena", "deep"]);
        let typed = |line: &str| {
            let anna = Somebody::player(town.seen());
            type_line(COMMANDS, line, &anna, &english()).lines
        };
        town.edit("arena", |world| world.identity = Some(Identity(1)));
        typed("/wo np link end arena deep");
        town.edit("arena", |world| world.identity = Some(Identity(2)));
        assert_eq!(typed("/wo np list"), ["Links", "arena --> deep · End · its world is gone"]);
        town.forget("arena");
        assert_eq!(typed("/wo np list"), ["Links", "arena --> deep · End · its world is gone"]);
        let anna = Somebody::player(town.seen());
        let offered = complete_line(COMMANDS, "/wo np unlink end ", &anna);
        assert_eq!(offered[0], "/wo np unlink end arena");
        assert_eq!(
            typed("/wo np unlink end arena"),
            ["End portals in arena are not linked any more. They lead nowhere."]
        );
        assert_eq!(typed("/wo np list"), ["No worlds are linked yet."]);
    }
}
