//! `/worlds netherportals list`: where portals lead.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{Caller, LongSetting, Optional};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::link::{Link, Portal, Way, leads, made};
use soulworlds_core::view::{View, World};

use super::PORTALS;
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        portal: Option<Portal> = Optional(PORTALS),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(
    &["netherportals list", "np list"],
    "soulworlds.netherportals.show",
    |given, call| {
        let given = Input::read(given)?;
        let view = &call.own().view;
        let mut lines = Vec::new();
        let mut command = "/worlds netherportals list".to_owned();
        for (portal, word) in Portal::ALL {
            if given.portal.is_some_and(|only| only != portal) {
                continue;
            }
            if given.portal.is_some() {
                command = format!("{command} {word}");
            }
            for world in view.worlds() {
                if look::is_shown(world, call.caller()) {
                    lines.extend(line(view, world, portal, call.caller()));
                }
            }
            let lost = view.links.all().iter().filter(|link| is_lost(view, link));
            lines.extend(lost.filter_map(|link| lost_line(link, portal)));
        }
        let list = List {
            title: Message::new("link.title"),
            lines,
            nothing: Message::new("link.none"),
            command,
            page: given.page,
            filter: given.filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("link.list")
.takes(Input::PARAMS);

/// Where the portals of a world lead; nothing if nowhere, or if the line of the other world says so.
fn line(
    view: &View,
    world: &World,
    portal: Portal,
    caller: &dyn Caller<SoulWorlds>,
) -> Option<(String, Message)> {
    let entry = &world.entry;
    let typed = made(view, entry, portal);
    let (to, arrow, mark) = match leads(view, entry, portal) {
        Way::Usual => return None,
        Way::Off => (None, "", Some(Message::new("link.is.off"))),
        Way::Nowhere => {
            let gone = Message::new("link.is.gone").tone(Tone::Error);
            (Some(plain(typed?)), "-->", Some(gone))
        }
        Way::To(to) => {
            let is_back = |way| matches!(way, Way::To(back) if back.entry.key == entry.key);
            let is_both = is_back(leads(view, &to.entry, portal));
            if is_both && to.entry.key < entry.key && look::is_shown(to, caller) {
                return None;
            }
            let is_made = typed.is_some() || (is_both && made(view, &to.entry, portal).is_some());
            let by_name = (!is_made).then(|| Message::new("link.is.by-name").tone(Tone::Quiet));
            let arrow = if is_both { "<--->" } else { "-->" };
            (Some(shown(view, to)), arrow, by_name)
        }
    };
    Some(joined(shown(view, world), arrow, to, portal, mark))
}

/// Whether the world it was made for is gone.
fn is_lost(view: &View, link: &Link) -> bool {
    let world = view.get(link.from());
    world.is_none_or(|world| link.is_lost(&world.entry))
}

fn lost_line(link: &Link, portal: Portal) -> Option<(String, Message)> {
    let to = plain(link.to(portal)?);
    let gone = Message::new("link.is.lost").tone(Tone::Error);
    let from = plain(link.from().short());
    Some(joined(from, "-->", Some(to), portal, Some(gone)))
}

/// A name, and how it is shown.
type Name = (String, Message);

fn plain(name: &str) -> Name {
    (name.to_owned(), Message::text(name))
}

/// The name of a world, which can be clicked to go there.
fn shown(view: &View, world: &World) -> Name {
    let go = format!("/worlds tp {}", look::typed_name(view, world));
    let (name, line) = plain(&world.entry.name);
    (name, line.tone(Tone::Accent).click(Click::Suggest(go)))
}

/// A line and the text a filter looks at.
fn joined(
    (mut text, mut way): Name,
    arrow: &str,
    to: Option<Name>,
    portal: Portal,
    mark: Option<Message>,
) -> (String, Message) {
    if let Some((name, to)) = to {
        text = format!("{text} {arrow} {name}");
        way = Message::new("link.way").arg(way).arg(arrow).arg(to);
    }
    let kind = Message::new(match portal {
        Portal::Nether => "list.environment.nether",
        Portal::End => "list.environment.end",
    });
    let parts = [Some(way), Some(kind), mark];
    (text, Message::dotted(parts.into_iter().flatten()))
}
