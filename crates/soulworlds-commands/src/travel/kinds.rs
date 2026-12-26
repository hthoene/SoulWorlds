//! Destinations, players and places as arguments.

use std::collections::HashSet;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;

use soulkit::command::caller::WorldName;
use soulkit::command::{Caller, Fault, Kind, Offers, OnlinePlayer, Sender};
use soulkit::message::Message;
use soulworlds_core::anchor::check_name;
use soulworlds_core::destination::{KINDS, Offer, Place, Read, Reader, Wanted};
use soulworlds_core::name::Key;

use super::TELEPORT_SELF;
use crate::SoulWorlds;
use crate::kind::AnyWorld;

/// A destination, such as `arena`, `a:hub` or `e:arena:10,64,-3`.
#[derive(Clone, Copy, Debug)]
pub struct AnyDestination;

/// Reads something with the worlds and anchors as they are now.
pub fn reading<T>(
    caller: &dyn Caller<SoulWorlds>,
    read: impl FnOnce(&Reader<'_>) -> Result<T, Message>,
) -> Result<T, Message> {
    let loaded = |text: &str| {
        let worlds = caller.worlds();
        WorldName::find(&worlds, text).and_then(|world| Key::parse(&world.id))
    };
    read(&Reader {
        view: &caller.own().view,
        loaded: &loaded,
    })
}

/// The worlds a sender may see.
fn worlds(caller: &dyn Caller<SoulWorlds>) -> Vec<String> {
    let mut names = Vec::new();
    AnyWorld::each(caller, |name| names.push(name.to_owned()));
    names
}

impl Kind<SoulWorlds> for AnyDestination {
    type Value = Read;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Read, Fault> {
        reading(caller, |reader| reader.read(text)).map_err(|what| Fault::all(text, what))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let view = &caller.own().view;
        let worlds = worlds(caller);
        for world in &worlds {
            offers.add(world);
        }
        if view.settings.command.simplified_destination_tab_completion {
            return;
        }
        let anchors = view.anchors.all().iter();
        let anchors: Vec<_> = anchors.map(|anchor| anchor.name.to_string()).collect();
        let portals = view.portals().all().iter();
        let portals: Vec<_> = portals.map(|portal| portal.name.to_string()).collect();
        let players: Vec<_> = visible(caller).into_iter().map(|one| one.name).collect();
        let offer = Offer {
            worlds: &worlds,
            anchors: &anchors,
            portals: &portals,
            players: &players,
            here: caller.position().map(|at| [at.x, at.y, at.z]),
        };
        for kind in KINDS {
            if caller.may(&format!("{TELEPORT_SELF}.{}", kind.words[0])) {
                kind.offers(&offer).for_each(|one| offers.add(&one));
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("travel.kind.destination")
    }
}

/// Everybody in the game whom a sender can see.
fn visible(caller: &dyn Caller<SoulWorlds>) -> Vec<OnlinePlayer> {
    let people = caller.own().server.people(caller.sender());
    let names: HashSet<_> = people.into_iter().map(|person| person.name).collect();
    let players = caller.players().into_iter();
    let is_seen =
        |one: &OnlinePlayer| names.contains(&one.name) || caller.sender() == Sender::Player(one.id);
    players.filter(is_seen).collect()
}

/// Players in the game: names with commas, `@a` for all, `@s` for oneself, `@p` for the nearest and
/// `@r` for somebody.
#[derive(Clone, Copy, Debug)]
pub struct Travellers;

impl Kind<SoulWorlds> for Travellers {
    type Value = Vec<OnlinePlayer>;

    fn parse(
        &self,
        text: &str,
        caller: &dyn Caller<SoulWorlds>,
    ) -> Result<Vec<OnlinePlayer>, Fault> {
        let all = visible(caller);
        let mut found: Vec<OnlinePlayer> = Vec::new();
        let mut start = 0;
        for name in text.split(',') {
            let at = start..start + name.len();
            start = at.end + 1;
            let one = match name {
                "@a" => {
                    found.extend(all.iter().cloned());
                    continue;
                }
                // Nobody is nearer to a player than the player.
                "@s" | "@p" => all
                    .iter()
                    .find(|one| caller.sender() == Sender::Player(one.id)),
                "@r" => {
                    let drawn = usize::try_from(RandomState::new().hash_one(0) >> 32);
                    all.get(drawn.unwrap_or(0) % all.len().max(1))
                }
                _ => all.iter().find(|one| one.name.eq_ignore_ascii_case(name)),
            };
            let what = if name.starts_with('@') {
                "travel.kind.selector"
            } else {
                "common.no-player"
            };
            found.push(
                one.cloned()
                    .ok_or_else(|| Fault::new(at, Message::new(what)))?,
            );
        }
        let mut seen = HashSet::new();
        found.retain(|one| seen.insert(one.id));
        let most = caller
            .own()
            .view
            .settings
            .teleport
            .concurrent_teleport_limit;
        if found.len() > usize::try_from(most).unwrap_or(usize::MAX) {
            let what = Message::new("travel.kind.too-many").arg(most);
            return Err(Fault::all(text, what));
        }
        Ok(found)
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        offers.from(offers.typed.rfind(',').map_or(0, |at| at + 1));
        for player in visible(caller) {
            offers.add(&player.name);
        }
        for one in ["@a", "@s", "@r"] {
            offers.add(one);
        }
    }

    fn explain(&self) -> Message {
        Message::new("travel.kind.players")
    }

    /// Whoever types two words means players by the first one, also if nobody is called so.
    fn fits(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> bool {
        !text.contains(':')
    }
}

/// A place as `[world:]x,y,z[,pitch,yaw]`.
#[derive(Clone, Copy, Debug)]
pub struct OnePlace;

impl Kind<SoulWorlds> for OnePlace {
    type Value = Place;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Place, Fault> {
        let here = here(caller);
        let wanted = reading(caller, |reader| Wanted::read(text, reader));
        wanted
            .and_then(|wanted| wanted.place(here.as_ref()))
            .map_err(|what| Fault::all(text, what))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        if let Some(at) = caller.position() {
            offers.add(&format!("{},{},{}", at.x, at.y, at.z));
            offers.add("~,~,~");
        }
        for world in worlds(caller) {
            offers.add(&format!("{world}:"));
        }
    }

    fn explain(&self) -> Message {
        Message::new("travel.kind.place")
    }
}

/// Where the sender stands; `None` for all but players.
pub fn here(caller: &dyn Caller<SoulWorlds>) -> Option<Place> {
    match caller.sender() {
        Sender::Player(id) => caller.own().travel.here(id),
        _ => None,
    }
}

/// The place that was typed, or where the sender stands.
pub fn place_of(caller: &dyn Caller<SoulWorlds>, typed: Option<Place>) -> Result<Place, Message> {
    let place = typed.or_else(|| here(caller));
    place.ok_or_else(|| Message::new("travel.name-a-place"))
}

/// The name of an anchor that is there.
#[derive(Clone, Copy, Debug)]
pub struct OneAnchor;

impl Kind<SoulWorlds> for OneAnchor {
    type Value = Box<str>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Box<str>, Fault> {
        let anchor = caller.own().view.anchors.find(text);
        let unknown = || Fault::all(text, Message::new("travel.no-anchor").arg(text));
        anchor.map(|anchor| anchor.name.clone()).ok_or_else(unknown)
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for anchor in caller.own().view.anchors.all() {
            offers.add(&anchor.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("travel.kind.anchor")
    }
}

/// A name for an anchor.
#[derive(Clone, Copy, Debug)]
pub struct NewAnchor;

impl Kind<SoulWorlds> for NewAnchor {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        check_name(text).map_err(|what| Fault::all(text, what))?;
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        OneAnchor.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("travel.kind.new-anchor")
    }
}
