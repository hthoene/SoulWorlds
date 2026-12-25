//! `/worlds netherportals unlink`: takes a link away, so that names count again.

use soulkit::arguments;
use soulkit::command::{Caller, Fault, Kind, LongSwitch, Offers, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::link::{Portal, Way, leads};
use soulworlds_core::name::Key;
use soulworlds_core::view::View;

use super::{PORTALS, portals};
use crate::kind::{KnownWorld, key_of};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        portal: Portal = Required(PORTALS),
        from: Option<Key> = Optional(LinkedWorld),
        bidirectional: bool = LongSwitch("bidirectional", Some('b')),
    }
}

pub const COMMAND: Command = Command::new(
    &["netherportals unlink", "np unlink"],
    "soulworlds.netherportals.unlink",
    |given, call| {
        let given = Input::read(given)?;
        let (from, portal) = (key_of(call, given.from)?, given.portal);
        let mut done = Err(Message::new("link.closed"));
        call.own().server.change(call.sender(), &mut |view| {
            if !view.links.is_closed {
                done = unlink(view, &from, portal, given.bidirectional);
            }
        });
        Ok(done?.into())
    },
)
.within(&WORLDS)
.text("link.unlink")
.takes(Input::PARAMS);

/// Takes away the link, and the one back if that is wanted, and says where portals lead now.
fn unlink(
    view: &mut View,
    from: &Key,
    portal: Portal,
    is_both: bool,
) -> Result<Vec<Message>, Message> {
    let there = take(view, from, portal).ok_or_else(|| {
        Message::new("link.not-linked")
            .arg(portals(portal))
            .arg(look::name(view, from))
    })?;
    let there = view.find_named(&there).map(|world| world.entry.key.clone());
    let mut lines = vec![now(view, from, portal)];
    if let Some(there) = there.filter(|there| is_both && there != from) {
        let back = view.links.find(there.short());
        let back = back.and_then(|link| view.find_named(link.to(portal)?));
        lines.push(if back.is_some_and(|back| back.entry.key == *from) {
            take(view, &there, portal);
            now(view, &there, portal)
        } else {
            Message::new("link.kept").arg(look::name(view, &there))
        });
    }
    Ok(lines)
}

/// Takes out one link, and answers where it led.
fn take(view: &mut View, from: &Key, portal: Portal) -> Option<String> {
    let mut link = view.links.find(from.short())?.clone();
    let to = link.to(portal)?.to_owned();
    link.set(portal, None);
    if link.is_empty() {
        view.links.take(from.short());
    } else {
        view.links.set(link);
    }
    Some(to)
}

fn now(view: &View, from: &Key, portal: Portal) -> Message {
    let world = view.get(from);
    let way = world.map_or(Way::Nowhere, |world| leads(view, &world.entry, portal));
    let line = |key| {
        Message::new(key)
            .arg(portals(portal))
            .arg(look::name(view, from))
    };
    match way {
        Way::To(to) => line("link.unlinked.by-name").arg(&*to.entry.name),
        Way::Usual => line("link.unlinked.usual"),
        Way::Nowhere | Way::Off => line("link.unlinked.nowhere"),
    }
}

/// A world SoulWorlds knows, or one that is gone and has left a link.
#[derive(Clone, Copy, Debug)]
struct LinkedWorld;

impl Kind<SoulWorlds> for LinkedWorld {
    type Value = Key;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Key, Fault> {
        KnownWorld.parse(text, caller).or_else(|fault| {
            let key = Key::parse(text);
            let links = &caller.own().view.links;
            key.filter(|key| links.find(key.short()).is_some())
                .ok_or(fault)
        })
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let portal = offers.earlier("portal");
        let portal = Portal::ALL
            .into_iter()
            .find(|(_, word)| portal == Some(*word));
        let view = &caller.own().view;
        for link in view.links.all() {
            if portal.is_none_or(|(portal, _)| link.to(portal).is_some()) {
                let world = view.get(link.from());
                offers.add(&world.map_or_else(
                    || link.from().short().to_owned(),
                    |world| look::typed_name(view, world),
                ));
            }
        }
    }

    fn explain(&self) -> Message {
        Kind::explain(&KnownWorld)
    }
}
