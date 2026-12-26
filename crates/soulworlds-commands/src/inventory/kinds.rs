//! Groups, shares, worlds and players of commands for inventories, as arguments.

use soulkit::command::caller::Caller;
use soulkit::command::players::{Everyone, KnownPlayer, PlayerNames, SomePlayers};
use soulkit::command::{Failure, Fault, Kind, Offers};
use soulkit::game_mode::GameMode;
use soulkit::message::{Message, Tone};
use soulworlds_core::carried::changes::Who;
use soulworlds_core::group::{Mode, Owner, Share, Shares, Worlds};
use soulworlds_core::name::Key;
use soulworlds_core::named::Named as _;
use soulworlds_core::view::View;

use crate::kind::KnownWorld;
use crate::{SoulWorlds, look};

/// How everybody and everything is typed.
const ALL: &str = "@all";
/// So many players can be named in one line.
const AT_MOST: usize = 100;

type Own<'a> = &'a dyn Caller<SoulWorlds>;

/// The start of the last part of a list.
fn last(offers: &mut Offers<'_>, sign: char) {
    offers.from(offers.typed.rfind(sign).map_or(0, |at| at + 1));
}

/// A group by its name.
#[derive(Clone, Copy, Debug)]
pub struct OneGroup;

impl Kind<SoulWorlds> for OneGroup {
    type Value = String;

    fn parse(&self, text: &str, caller: Own<'_>) -> Result<String, Fault> {
        let group = caller.own().view.groups().find(text);
        let none = || Fault::all(text, Message::new("inventory.no-group").arg(text));
        Ok(group.ok_or_else(none)?.name().to_owned())
    }

    fn suggest(&self, caller: Own<'_>, offers: &mut Offers<'_>) {
        for group in caller.own().view.groups().all() {
            offers.add(group.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.group")
    }
}

/// A name no group has yet.
#[derive(Clone, Copy, Debug)]
pub struct NewGroup;

impl Kind<SoulWorlds> for NewGroup {
    type Value = String;

    fn parse(&self, text: &str, caller: Own<'_>) -> Result<String, Fault> {
        let is_name = |sign: char| sign.is_alphanumeric() || "_-.".contains(sign);
        if text.is_empty() || text.chars().count() > 32 || !text.chars().all(is_name) {
            return Err(Fault::all(text, Message::new("inventory.group-name")));
        }
        if caller.own().view.groups().find(text).is_some() {
            return Err(Fault::all(
                text,
                Message::new("inventory.group-exists").arg(text),
            ));
        }
        Ok(text.to_owned())
    }

    fn suggest(&self, _: Own<'_>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("inventory.kind.new-group")
    }
}

/// Worlds of a group: names and patterns with commas between them, or one regular expression.
#[derive(Clone, Copy, Debug)]
pub struct WorldList;

impl Kind<SoulWorlds> for WorldList {
    type Value = Vec<Worlds>;

    fn parse(&self, text: &str, _: Own<'_>) -> Result<Vec<Worlds>, Fault> {
        // One can have commas of its own.
        let is_one = text.starts_with("r=");
        let parts = if is_one {
            vec![text]
        } else {
            text.split(',').collect()
        };
        let read = |part: &&str| Worlds::read(part).map_err(|what| Fault::all(text, what));
        parts.iter().map(read).collect()
    }

    fn suggest(&self, caller: Own<'_>, offers: &mut Offers<'_>) {
        last(offers, ',');
        KnownWorld.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.worlds")
    }
}

/// The first of them that names a world nobody knows.
pub fn unknown<'a>(view: &View, worlds: &'a [Worlds]) -> Option<&'a str> {
    let is_known = |one: &Worlds| {
        let mut all = view.worlds().iter();
        !one.is_one() || all.any(|world| one.has(&world.entry.name, &world.entry.key))
    };
    worlds.iter().find(|one| !is_known(one)).map(Worlds::text)
}

/// Shares with commas between them, as in the file of the groups.
#[derive(Clone, Copy, Debug)]
pub struct ShareList;

impl Kind<SoulWorlds> for ShareList {
    type Value = Shares;

    fn parse(&self, text: &str, _: Own<'_>) -> Result<Shares, Fault> {
        Shares::read(text.split(',')).map_err(|what| Fault::all(text, what))
    }

    fn suggest(&self, _: Own<'_>, offers: &mut Offers<'_>) {
        last(offers, ',');
        let bundles = [
            "all",
            "inventory",
            "health",
            "hunger",
            "experience",
            "stats",
        ];
        for name in bundles.into_iter().chain(Share::all().map(Share::name)) {
            offers.add(name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.shares")
    }
}

/// One share that has to be switched on.
#[derive(Clone, Copy, Debug)]
pub struct OptionalShare;

impl Kind<SoulWorlds> for OptionalShare {
    type Value = Share;

    fn parse(&self, text: &str, _: Own<'_>) -> Result<Share, Fault> {
        let share = Share::named(text);
        let share = share.ok_or_else(|| {
            let what = Shares::read([text]).err();
            let what = what.unwrap_or_else(|| Message::new("inventory.toggle.always").arg(text));
            Fault::all(text, what)
        })?;
        if share.is_optional() {
            return Ok(share);
        }
        let what = Message::new("inventory.toggle.always").arg(share.name());
        Err(Fault::all(text, what))
    }

    fn suggest(&self, _: Own<'_>, offers: &mut Offers<'_>) {
        for share in Share::all().filter(|share| share.is_optional()) {
            offers.add(share.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.optional")
    }
}

/// Game modes with commas between them. None of them is all of them.
#[derive(Clone, Copy, Debug)]
pub struct Modes;

impl Kind<SoulWorlds> for Modes {
    type Value = Vec<Mode>;

    fn parse(&self, text: &str, _: Own<'_>) -> Result<Vec<Mode>, Fault> {
        if text == ALL {
            return Ok(Vec::new());
        }
        let read = |name: &str| {
            let mode = GameMode::named(&name.to_ascii_lowercase());
            let none = || Fault::all(text, Message::new("inventory.no-mode").arg(name));
            mode.map(|mode| Mode(mode.number())).ok_or_else(none)
        };
        text.split(',').map(read).collect()
    }

    fn suggest(&self, _: Own<'_>, offers: &mut Offers<'_>) {
        last(offers, ',');
        for mode in GameMode::ALL {
            offers.add(mode.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.modes")
    }
}

/// One game mode.
#[derive(Clone, Copy, Debug)]
pub struct OneMode;

impl Kind<SoulWorlds> for OneMode {
    type Value = Mode;

    fn parse(&self, text: &str, caller: Own<'_>) -> Result<Mode, Fault> {
        let mode = Modes.parse(text, caller)?;
        let none = || Fault::all(text, Message::new("inventory.no-mode").arg(text));
        mode.first().copied().ok_or_else(none)
    }

    fn suggest(&self, caller: Own<'_>, offers: &mut Offers<'_>) {
        Modes.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.mode")
    }
}

/// The sets that are meant for one place.
#[derive(Clone, Debug)]
pub struct Place {
    /// The world or group, by name.
    pub name: String,
    /// Whose sets belong there.
    pub of: Vec<(Owner, Shares)>,
}

/// A world or a group. A world of the same name counts first; `group=<name>` means the group.
#[derive(Clone, Copy, Debug)]
pub struct OnePlace;

impl Kind<SoulWorlds> for OnePlace {
    type Value = Place;

    fn parse(&self, text: &str, caller: Own<'_>) -> Result<Place, Fault> {
        let view = &caller.own().view;
        let (only_group, name) = match text.split_once('=') {
            Some(("group", name)) => (true, name),
            Some(("world", name)) => (false, name),
            _ => (false, text),
        };
        if let Some(world) = view.find(name).filter(|_| !only_group) {
            let entry = &world.entry;
            let wants = view.wants_of(&entry.name, &entry.key, entry.identity);
            return Ok(Place {
                name: entry.name.to_string(),
                of: wants.parts().to_vec(),
            });
        }
        let none = || Fault::all(text, Message::new("inventory.no-place").arg(name));
        let group = view.groups().find(name).ok_or_else(none)?;
        Ok(Place {
            name: group.name().to_owned(),
            of: vec![(Owner::Group(group.number), group.shares)],
        })
    }

    fn suggest(&self, caller: Own<'_>, offers: &mut Offers<'_>) {
        KnownWorld.suggest(caller, offers);
        for group in caller.own().view.groups().all() {
            offers.add(&format!("group={}", group.name()));
        }
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.place")
    }
}

/// Whose sets a change is about.
#[derive(Clone, Debug)]
pub enum Owners {
    /// All there are.
    All,
    /// Those of these worlds and groups.
    These {
        worlds: Vec<Key>,
        groups: Vec<String>,
    },
}

impl Owners {
    /// `None` for all. `with_worlds` takes the worlds of the groups as well.
    pub fn find(&self, view: &View, with_worlds: bool) -> Result<Option<Vec<Owner>>, Message> {
        let Self::These { worlds, groups } = self else {
            return Ok(None);
        };
        let mut all: Vec<Owner> = Vec::new();
        for world in worlds {
            let identity = view.get(world).and_then(|world| world.entry.identity);
            let none = || Message::new("inventory.never-loaded").arg(look::name(view, world));
            all.push(Owner::World(identity.ok_or_else(none)?));
        }
        for group in groups.iter().filter_map(|name| view.groups().find(name)) {
            all.push(Owner::Group(group.number));
            let own = view.worlds().iter().map(|world| &world.entry);
            let own = own.filter(|entry| with_worlds && group.has(&entry.name, &entry.key));
            all.extend(own.filter_map(|entry| entry.identity.map(Owner::World)));
        }
        let mut seen = Vec::new();
        all.retain(|own| {
            let is_new = !seen.contains(own);
            seen.push(*own);
            is_new
        });
        Ok(Some(all))
    }

    /// In words.
    pub fn shown(&self, view: &View) -> Message {
        let Self::These { worlds, groups } = self else {
            return Message::new("inventory.bulk.everywhere");
        };
        let worlds = worlds
            .iter()
            .map(|world| Message::text(look::name(view, world)));
        let groups = groups.iter();
        let groups = groups.map(|name| Message::new("inventory.bulk.group").arg(&**name));
        Message::listed(worlds.chain(groups)).tone(Tone::Value)
    }
}

/// Reads [`Owners`]: `@all`, or `world=a,b;group=x,y`.
#[derive(Clone, Copy, Debug)]
pub struct WorldsAndGroups;

impl Kind<SoulWorlds> for WorldsAndGroups {
    type Value = Owners;

    fn parse(&self, text: &str, caller: Own<'_>) -> Result<Owners, Fault> {
        if text == ALL {
            return Ok(Owners::All);
        }
        let (mut worlds, mut groups) = (Vec::new(), Vec::new());
        for part in text.split(';') {
            match part.split_once('=') {
                Some(("world" | "worlds", names)) => {
                    for name in names.split(',') {
                        let world = KnownWorld.parse(name, caller);
                        worlds.push(world.map_err(|fault| Fault::all(text, fault.what))?);
                    }
                }
                Some(("group" | "groups", names)) => {
                    for name in names.split(',') {
                        let group = OneGroup.parse(name, caller);
                        groups.push(group.map_err(|fault| Fault::all(text, fault.what))?);
                    }
                }
                _ => return Err(Fault::all(text, Message::new("inventory.selector"))),
            }
        }
        Ok(Owners::These { worlds, groups })
    }

    fn suggest(&self, caller: Own<'_>, offers: &mut Offers<'_>) {
        let part = offers.typed.rfind(';').map_or(0, |at| at + 1);
        let typed = offers.typed.get(part..).unwrap_or_default().to_owned();
        let Some((kind, names)) = typed.split_once('=') else {
            offers.from(part);
            if part == 0 {
                offers.add(ALL);
            }
            offers.add("world=");
            offers.add("group=");
            return;
        };
        let names = names.rfind(',').map_or(0, |at| at + 1);
        offers.from(part + kind.len() + 1 + names);
        if kind.starts_with("world") {
            KnownWorld.suggest(caller, offers);
        } else {
            OneGroup.suggest(caller, offers);
        }
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.selector")
    }
}

/// Players by name, or `@all`.
#[derive(Clone, Copy, Debug)]
pub struct ManyPlayers;

/// Players whose names were typed.
#[derive(Clone, Debug)]
pub struct Many(PlayerNames);

impl Kind<SoulWorlds> for ManyPlayers {
    type Value = Many;

    fn parse(&self, text: &str, caller: Own<'_>) -> Result<Many, Fault> {
        if text == ALL {
            return SomePlayers(Everyone::Yes, 1).parse("*", caller).map(Many);
        }
        SomePlayers(Everyone::Yes, AT_MOST)
            .parse(text, caller)
            .map(Many)
    }

    fn suggest(&self, caller: Own<'_>, offers: &mut Offers<'_>) {
        if !offers.typed.contains(',') {
            offers.add(ALL);
        }
        SomePlayers(Everyone::No, AT_MOST).suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("inventory.kind.players")
    }
}

impl Many {
    /// Who that is, and their names. Off the tick, for a service may have to be asked.
    pub fn find(self, caller: Own<'_>) -> Result<(Who, Message), Failure> {
        let note = |players: soulkit::command::players::Players| {
            let names = Message::listed(players.known.iter().map(KnownPlayer::shown));
            let who = if players.everyone {
                Who::All
            } else {
                Who::These(players.known.iter().map(|player| player.id).collect())
            };
            (who, names.tone(Tone::Value))
        };
        let (tell, told) = std::sync::mpsc::channel();
        let outcome = self.0.look_up(caller, move |players, _| {
            // It is taken out below.
            let _ = tell.send(note(players));
            Ok(Vec::new().into())
        })?;
        if let soulkit::command::Outcome::Later(job) = outcome {
            job(caller)?;
        }
        told.try_recv().map_err(|_| super::nothing_meant())
    }
}
