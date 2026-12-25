//! Who may go to a world, and for what. A way within a world is free.

use std::collections::HashMap;
use std::time::Duration;

use soulkit::message::Message;
use soulkit::price::Price;

use crate::name::Key;
use crate::view::View;
use crate::world::Entry;
use crate::world::property::Currency;

/// Followed by the name of a world: may go there, if `world.enforce-access` asks for it.
pub const ACCESS: &str = "soulworlds.access";
/// Followed by the name of a world: pays no entry fee.
pub const EXEMPT: &str = "soulworlds.exempt";
/// Followed by the name of a world: comes in although it is full.
pub const BYPASS_LIMIT: &str = "soulworlds.bypass.playerlimit";
/// Keeping the own game mode in a world.
pub const BYPASS_MODE: &str = "soulworlds.bypass.gamemode";

/// Until somebody whom others have sent over has arrived, or is not coming.
const ARRIVING: Duration = Duration::from_secs(5);

/// Whether somebody has a permission.
pub type May<'a> = &'a dyn Fn(&str) -> bool;

/// Why somebody may not go to a world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// They lack the permission.
    NoAccess(String),
    /// Nobody goes there from this world: from, to.
    Blacklisted(String, String),
    /// It is full: how many may be there.
    Full(String, u32),
}

/// What going to a world takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Terms {
    /// How many may be there, if that counts for them.
    pub limit: Option<u32>,
    /// What it costs, if anything.
    pub fee: Option<Price>,
}

impl Refusal {
    /// What they are told.
    pub fn message(&self) -> Message {
        match self {
            Self::NoAccess(to) => Message::new("travel.refused.access").arg(&**to),
            Self::Blacklisted(from, to) => Message::new("travel.refused.blacklist")
                .arg(&**to)
                .arg(&**from),
            Self::Full(to, 0) => Message::new("travel.refused.closed").arg(&**to),
            Self::Full(to, limit) => Message::new("travel.refused.full").arg(&**to).arg(*limit),
        }
    }
}

/// A permission with the name of what it is for behind it.
pub fn node(base: &str, name: &str) -> String {
    format!("{base}.{}", name.to_lowercase())
}

/// What a world is called in permissions and answers.
pub fn name(view: &View, world: &Key) -> String {
    let known = view.get(world);
    known.map_or_else(
        || world.short().to_owned(),
        |world| world.entry.name.to_string(),
    )
}

/// Whether somebody has the right to be in a world.
pub fn has_access(view: &View, world: &Key, may: May<'_>) -> Result<(), Refusal> {
    let name = name(view, world);
    if view.settings.world.enforce_access && !may(&node(ACCESS, &name)) {
        return Err(Refusal::NoAccess(name));
    }
    Ok(())
}

/// Whether somebody may go from one world to another, and what that takes.
pub fn terms(view: &View, from: &Key, to: &Key, may: May<'_>) -> Result<Terms, Refusal> {
    if from == to {
        return Ok(Terms::default());
    }
    let shuts_out = |text: &str| {
        let world = view.find(text).map(|world| &world.entry.key);
        world.map_or_else(
            || Key::parse(text).as_ref() == Some(to),
            |world| world == to,
        )
    };
    let from_entry = view.get(from).map(|world| &world.entry);
    let blacklist = from_entry.map(|entry| &entry.properties.access.world_blacklist);
    if blacklist.is_some_and(|names| names.iter().any(|text| shuts_out(text))) {
        return Err(Refusal::Blacklisted(name(view, from), name(view, to)));
    }
    has_access(view, to, may)?;
    let Some(to) = view.get(to) else {
        return Ok(Terms::default());
    };
    let access = &to.entry.properties.access;
    let limit = u32::try_from(access.player_limit).ok();
    Ok(Terms {
        limit: limit.filter(|_| !may(&node(BYPASS_LIMIT, &to.entry.name))),
        fee: fee(&to.entry).filter(|_| !may(&node(EXEMPT, &to.entry.name))),
    })
}

/// What coming into a world costs those who are not exempt.
pub fn fee(world: &Entry) -> Option<Price> {
    let access = &world.properties.access;
    let amount = access.entryfee_amount;
    if !access.entryfee_enabled || amount <= 0.0 {
        return None;
    }
    Some(match &access.entryfee_currency {
        Currency::Money => Price::Money(amount),
        Currency::Item(item) => Price::Items {
            item: item.to_string(),
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "it is above 0, and a cast to a smaller number stops at its limits"
            )]
            count: amount.ceil() as u32,
        },
    })
}

/// Who is on the way to which world. A place is taken as soon as somebody sets out, so two do not
/// get the last one.
#[derive(Debug, Default)]
pub struct Underway {
    ways: HashMap<u128, Way>,
    last: u64,
}

/// The number of a way, so that one that was replaced does not end the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number(u64);

#[derive(Debug)]
struct Way {
    number: Number,
    to: Key,
    /// `None` until somebody says that it has ended.
    until: Option<Duration>,
    is_checked: bool,
}

impl Underway {
    /// Notes that a player sets out at this time, unless the world is full. `inside` are the
    /// players who are there; it is asked only if there is a limit. The way they were on before
    /// is forgotten. With `is_sent` they are already as good as there, and nobody tells the end.
    pub fn set_out(
        &mut self,
        player: u128,
        to: (&Key, &str),
        limit: Option<u32>,
        inside: impl FnOnce() -> Vec<u128>,
        (now, is_sent): (Duration, bool),
    ) -> Result<Number, Refusal> {
        self.ways.retain(|_, way| way.is_on(now));
        if let Some(limit) = limit {
            self.has_room(player, to, limit, inside(), now)?;
        }
        let (to, _) = to;
        self.last += 1;
        let way = Way {
            number: Number(self.last),
            to: to.clone(),
            until: is_sent.then(|| now + ARRIVING),
            is_checked: is_sent,
        };
        self.ways.insert(player, way);
        Ok(Number(self.last))
    }

    /// Whether a player would find a place, without taking it.
    pub fn has_room(
        &self,
        player: u128,
        (to, name): (&Key, &str),
        limit: u32,
        inside: Vec<u128>,
        now: Duration,
    ) -> Result<(), Refusal> {
        let coming = self.ways.iter();
        let coming = coming.filter(|(_, way)| way.to == *to && way.is_on(now));
        let mut there = inside;
        there.extend(coming.map(|(player, _)| *player));
        there.retain(|other| *other != player);
        there.sort_unstable();
        there.dedup();
        if there.len() >= usize::try_from(limit).unwrap_or(usize::MAX) {
            return Err(Refusal::Full(name.to_owned(), limit));
        }
        Ok(())
    }

    /// Everything is checked and paid: they go over with the next step.
    pub fn let_go(&mut self, player: u128, number: Number) {
        if let Some(way) = self.of(player, number) {
            way.is_checked = true;
        }
    }

    /// The way has ended, wherever.
    pub fn end(&mut self, player: u128, number: Number) {
        if self.of(player, number).is_some() {
            self.ways.remove(&player);
        }
    }

    /// Who is on the way, and to which world, but for those who are as good as there.
    pub fn all(&self) -> impl Iterator<Item = (u128, &Key)> {
        let ways = self.ways.iter().filter(|(_, way)| way.until.is_none());
        ways.map(|(player, way)| (*player, &way.to))
    }

    /// Whether a player is on the way to this world.
    pub fn is_coming(&self, player: u128, to: &Key) -> bool {
        self.ways.get(&player).is_some_and(|way| way.to == *to)
    }

    /// Whether a player goes over to this world with everything checked and paid.
    pub fn is_let(&self, player: u128, to: &Key) -> bool {
        let way = self.ways.get(&player);
        way.is_some_and(|way| way.is_checked && way.to == *to)
    }

    fn of(&mut self, player: u128, number: Number) -> Option<&mut Way> {
        let way = self.ways.get_mut(&player);
        way.filter(|way| way.number == number)
    }
}

impl Way {
    fn is_on(&self, now: Duration) -> bool {
        self.until.is_none_or(|until| until > now)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::name::new_world;
    use crate::settings::Settings;
    use crate::view::{Need, Status, WorldNumber};
    use crate::world::Environment;
    use crate::world::property;

    const NOW: Duration = Duration::from_secs(100);

    fn key(text: &str) -> Key {
        Key::parse(text).unwrap()
    }

    fn view(set: &[(&str, &str, &str)]) -> View {
        let entries = ["Arena", "lobby"].map(|name| {
            let (name, key) = new_world(name).unwrap();
            let mut entry = Entry::new(&*name, key, Environment::Normal);
            for (_, property, value) in set.iter().filter(|(world, ..)| *world == &*name) {
                let found = property::find(property).unwrap();
                found.set(&mut entry.properties, value).unwrap();
            }
            entry
        });
        View::new(Arc::default(), entries.into())
    }

    #[test]
    fn a_world_asks_only_those_who_come_from_another_one() {
        let mut view = view(&[
            ("Arena", "player-limit", "3"),
            ("Arena", "entryfee-enabled", "yes"),
            ("Arena", "entryfee-amount", "1.5"),
            ("Arena", "entryfee-currency", "diamond"),
            ("lobby", "entryfee-enabled", "yes"),
        ]);
        let (arena, lobby) = (key("arena"), key("lobby"));
        let nothing = |_: &str| false;
        let asked = terms(&view, &lobby, &arena, &nothing).unwrap();
        let fee = Price::Items {
            item: "minecraft:diamond".to_owned(),
            count: 2,
        };
        assert_eq!((asked.limit, asked.fee), (Some(3), Some(fee)));
        for (from, to) in [(&arena, &arena), (&arena, &lobby), (&arena, &key("moon"))] {
            assert_eq!(terms(&view, from, to, &nothing), Ok(Terms::default()));
        }
        let free = |node: &str| {
            [
                "soulworlds.exempt.arena",
                "soulworlds.bypass.playerlimit.arena",
            ]
            .contains(&node)
        };
        assert_eq!(terms(&view, &lobby, &arena, &free), Ok(Terms::default()));

        let mut settings = Settings::default();
        settings.world.enforce_access = true;
        view.settings = Arc::new(settings);
        assert_eq!(
            terms(&view, &lobby, &arena, &nothing),
            Err(Refusal::NoAccess("Arena".into()))
        );
        assert!(
            terms(&view, &lobby, &arena, &|node| node
                == "soulworlds.access.arena")
            .is_ok()
        );
        assert!(terms(&view, &arena, &arena, &nothing).is_ok());
    }

    #[test]
    fn a_blacklist_holds_for_the_way_out() {
        let view = view(&[("lobby", "world-blacklist", "ARENA,moon")]);
        let may = |_: &str| true;
        for to in ["arena", "moon"] {
            let refused = terms(&view, &key("lobby"), &key(to), &may);
            assert!(matches!(refused, Err(Refusal::Blacklisted(..))), "{to}");
        }
        assert!(terms(&view, &key("arena"), &key("lobby"), &may).is_ok());
    }

    #[test]
    fn those_on_the_way_have_a_place() {
        let (mut ways, arena) = (Underway::default(), key("arena"));
        let out = |ways: &mut Underway, player, limit, is_sent| {
            ways.set_out(
                player,
                (&arena, "Arena"),
                Some(limit),
                || vec![1, 2],
                (NOW, is_sent),
            )
        };
        assert!(out(&mut ways, 3, 2, false).is_err());
        let three = out(&mut ways, 3, 3, false).unwrap();
        assert_eq!(
            out(&mut ways, 4, 3, false),
            Err(Refusal::Full("Arena".into(), 3))
        );
        // Whoever is on the way or there already takes no second place.
        let again = out(&mut ways, 3, 3, false).unwrap();
        assert!(out(&mut ways, 2, 3, false).is_ok());
        // The first way of 3 was replaced, so its end frees nothing.
        ways.end(3, three);
        assert!(out(&mut ways, 4, 3, false).is_err());
        ways.let_go(3, three);
        assert!(!ways.is_let(3, &arena));
        ways.let_go(3, again);
        assert!(ways.is_let(3, &arena) && !ways.is_let(3, &key("lobby")));
        ways.end(3, again);
        assert!(!ways.is_let(3, &arena) && out(&mut ways, 4, 3, true).is_ok());
        // Nobody says when somebody whom others have sent has arrived.
        assert!(out(&mut ways, 5, 3, false).is_err());
        let later = (NOW + ARRIVING, false);
        assert!(
            ways.set_out(5, (&arena, "Arena"), Some(3), || vec![1, 2], later)
                .is_ok()
        );
        assert!(
            ways.set_out(6, (&arena, "Arena"), Some(0), Vec::new, later)
                .is_err()
        );
        assert!(
            ways.set_out(6, (&arena, "Arena"), None, || unreachable!(), later)
                .is_ok()
        );
    }

    #[test]
    fn settings_wake_the_handler_and_put_it_to_rest() {
        let mut view = view(&[("Arena", "player-limit", "3")]);
        let mut with = |access, intercept| {
            let mut settings = Settings::default();
            settings.world.enforce_access = access;
            settings.teleport.teleport_intercept = intercept;
            view.settings = Arc::new(settings);
            view.needs().has(Need::Teleports)
        };
        assert!(with(true, true) && !with(true, false) && !with(false, true));
        let number = WorldNumber {
            index: 1,
            generation: 1,
        };
        view.set_status(&key("arena"), Status::Open(number));
        assert!(view.needs().has(Need::Teleports));
    }
}
