//! The data of SoulWorlds' own events: lines of `key=value`. In a value `\n` stands for the end of a
//! line and `\\` for `\`. What the keys mean stands in `soulworlds-api`, which reads them.

use std::fmt::{Display, Write as _};

use soulkit::uuid;

use crate::kept::Reason;
use crate::name::Key;
use crate::view::View;
use crate::world::property::{self, Spawn};
use crate::world::{Entry, Identity};

/// Something is about to happen. Whoever cancels it keeps it from happening.
pub const ASK: &str = "soulworlds:ask";

/// The lines of one event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines(String);

impl Lines {
    fn of(key: &str, value: impl Display) -> Self {
        Self(String::new()).with(key, value)
    }

    /// The same with one more line.
    #[must_use]
    pub fn with(mut self, key: &str, value: impl Display) -> Self {
        let value = value.to_string();
        let value = value.replace('\\', "\\\\").replace('\r', "");
        let value = value.replace('\n', "\\n");
        // Writing into a text does not fail.
        let _ = writeln!(self.0, "{key}={value}");
        self
    }

    /// One more line if there is something to say.
    #[must_use]
    pub fn with_some(self, key: &str, value: Option<impl Display>) -> Self {
        match value {
            Some(value) => self.with(key, value),
            None => self,
        }
    }

    /// One more world, with this in front of its keys.
    #[must_use]
    pub fn with_world(self, before: &str, world: &World) -> Self {
        self.with(&format!("{before}name"), &world.name)
            .with(&format!("{before}world"), &world.key)
            .with_some(&format!("{before}identity"), world.identity)
    }

    fn with_other(self, before: &str, world: Option<&World>) -> Self {
        match world {
            Some(world) => self.with_world(before, world),
            None => self,
        }
    }

    fn by(self, player: Option<u128>) -> Self {
        self.with_some("player", player.map(uuid::write))
    }

    /// The data as it is sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Lines {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// A world as events name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    /// Its name.
    pub name: Box<str>,
    /// Its key.
    pub key: Key,
    /// Its identity, as far as it is known.
    pub identity: Option<Identity>,
}

impl From<&Entry> for World {
    fn from(entry: &Entry) -> Self {
        Self {
            name: entry.name.clone(),
            key: entry.key.clone(),
            identity: entry.identity,
        }
    }
}

impl World {
    /// The world with this key, also one SoulWorlds does not know.
    pub fn of(view: &View, key: &Key) -> Self {
        let known = view.get(key).map(|world| Self::from(&*world.entry));
        known.unwrap_or_else(|| Self {
            name: key.short().into(),
            key: key.clone(),
            identity: None,
        })
    }
}

/// What becomes of a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// It is made.
    Create,
    /// It lies in its place already and becomes known.
    Import,
    /// It is opened.
    Load,
    /// It is closed.
    Unload,
    /// It is not known any more, and its folder stays.
    Remove,
    /// It is a copy of another one.
    Clone,
    /// It gets new ground and stays the same one for everybody.
    Regenerate,
    /// It goes.
    Delete,
    /// It was deleted and comes back.
    Restore,
    /// The same in the place of another one, which goes.
    Exchange,
    /// It was deleted, and now it goes for good.
    Purge,
}

impl What {
    /// Its word when it is asked about, and when it has happened.
    const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Create => ("create", "created"),
            Self::Import => ("import", "imported"),
            Self::Load => ("load", "loaded"),
            Self::Unload => ("unload", "unloaded"),
            Self::Remove => ("remove", "removed"),
            Self::Clone => ("clone", "cloned"),
            Self::Regenerate => ("regenerate", "regenerated"),
            Self::Delete => ("delete", "deleted"),
            Self::Restore => ("restore", "restored"),
            Self::Exchange => ("exchange", "exchanged"),
            Self::Purge => ("purge", "purged"),
        }
    }

    /// Whether the world is not there any more afterwards, or not known.
    const fn takes_away(self) -> bool {
        matches!(self, Self::Remove | Self::Delete | Self::Purge)
    }
}

/// What an operation does with a world, for those who are asked and told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deed {
    /// What.
    pub what: What,
    /// The world, as it is called afterwards.
    pub world: World,
    /// The one it is a copy of, or what it was called when it was deleted.
    pub from: Option<World>,
    /// The one that has to go for it.
    pub left: Option<World>,
    /// The number under which a world that goes is kept.
    pub kept: Option<u64>,
    /// The number of the kept world this is about, and why it was kept.
    pub back: Option<(u64, Reason)>,
}

impl Deed {
    /// Something that is about no other world.
    pub const fn new(what: What, world: World) -> Self {
        Self {
            what,
            world,
            from: None,
            left: None,
            kept: None,
            back: None,
        }
    }

    fn lines(&self, first: Lines, world: &World, player: Option<u128>) -> Lines {
        first
            .by(player)
            .with_world("", world)
            .with_other("from-", self.from.as_ref())
            .with_other("left-", self.left.as_ref())
            .with_some("kept", self.kept)
            .with_some("back", self.back.map(|(number, _)| number))
            .with_some("was", self.back.map(|(_, reason)| reason.word()))
    }

    /// Asks whether it may happen, under this number.
    pub fn question(&self, number: u64, player: Option<u128>) -> Lines {
        let first = Lines::of("what", self.what.words().0).with("ask", number);
        self.lines(first, &self.world, player)
    }

    /// Tells that it has happened; `view` are the worlds since then.
    pub fn news(&self, player: Option<u128>, view: &View) -> Lines {
        let there = view.get(&self.world.key);
        let there = there.filter(|_| !self.what.takes_away());
        // Only once it is open its identity is known for sure.
        let world = there.map_or_else(|| self.world.clone(), |there| (&*there.entry).into());
        let is_loaded = there.is_some_and(crate::view::World::is_open);
        let first = Lines::of("change", self.what.words().1);
        let lines = self.lines(first, &world, player).with("loaded", is_loaded);
        let goes = matches!(self.what, What::Delete | What::Purge);
        match world.identity {
            Some(identity) if goes && self.kept.is_none() => {
                let is_it = |entry: &Entry| entry.identity == Some(identity);
                let is_there = view.worlds().iter().any(|world| is_it(&world.entry))
                    || view.kept.all().iter().any(|kept| is_it(&kept.entry));
                lines.with("last", !is_there)
            }
            _ => lines,
        }
    }
}

/// Asks about anything but an operation.
pub fn ask(number: u64, what: &str, player: Option<u128>, world: &World) -> Lines {
    let first = Lines::of("what", what).with("ask", number);
    first.by(player).with_world("", world)
}

/// Tells that a player has arrived in a world, or at another place in it, and through which portal.
pub fn travelled(
    player: u128,
    from: &World,
    to: (&World, [f64; 3]),
    portal: Option<&str>,
) -> Lines {
    let (world, [x, y, z]) = to;
    Lines::of("player", uuid::write(player))
        .with_world("", world)
        .with_world("from-", from)
        .with("x", x)
        .with("y", y)
        .with("z", z)
        .with_some("portal", portal)
}

/// Tells that a portal in this world has done something with a player.
pub fn used(player: u128, world: &World, portal: &str, action: &str) -> Lines {
    Lines::of("player", uuid::write(player))
        .with_world("", world)
        .with("portal", portal)
        .with("action", action)
}

/// Tells that a player in this world has put on the set of these groups.
pub fn dressed<'a>(player: u128, world: &World, groups: impl Iterator<Item = &'a str>) -> Lines {
    let groups: Vec<_> = groups.collect();
    Lines::of("player", uuid::write(player))
        .with_world("", world)
        .with("groups", groups.join(","))
}

/// What is different in the properties and texts of worlds, one event for each.
pub fn changes(old: &View, new: &View, player: Option<u128>) -> Vec<Lines> {
    let mut told = Vec::new();
    for world in new.worlds() {
        let (key, now) = (&world.entry.key, &*world.entry);
        // One that comes or goes is told as such.
        let Some(before) = old.get(key).map(|world| &*world.entry) else {
            continue;
        };
        if std::ptr::eq(before, now) {
            continue;
        }
        let about = World::from(now);
        let mut tell = |name: &str, before: Option<String>, value: Option<String>| {
            if before != value {
                let lines = Lines::of("property", name)
                    .by(player)
                    .with_world("", &about);
                let lines = lines.with_some("before", before);
                told.push(lines.with_some("value", value));
            }
        };
        for property in property::all() {
            let value = |of: &Entry| Some(property.get(&of.properties));
            tell(&property.name(), value(before), value(now));
        }
        let kinds = before.properties.spawning.iter();
        for ((kind, before), (_, now)) in kinds.zip(now.properties.spawning.iter()) {
            for property in Spawn::PROPERTIES {
                let name = format!("spawning.{}.{}", kind.word(), property.name());
                tell(&name, Some(property.get(before)), Some(property.get(now)));
            }
        }
        let value = |of: &Entry, key: &str| of.meta.get(key).map(str::to_owned);
        for (key, text) in now.meta.iter() {
            tell(
                &format!("meta.{key}"),
                value(before, key),
                Some(text.to_owned()),
            );
        }
        for (key, text) in before.meta.iter() {
            if now.meta.get(key).is_none() {
                tell(&format!("meta.{key}"), Some(text.to_owned()), None);
            }
        }
    }
    told
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::view::Status;
    use crate::world::Environment;

    fn entry(name: &str, identity: u128) -> Entry {
        let mut entry = Entry::new(name, Key::parse(name).unwrap(), Environment::Normal);
        entry.identity = Some(Identity(identity));
        entry
    }

    #[test]
    fn a_property_is_told_with_what_it_was() {
        let old = View::new(Arc::default(), vec![entry("arena", 1), entry("lobby", 2)]);
        let mut new = old.clone();
        new.edit(&Key::parse("arena").unwrap(), |entry| {
            entry.properties.play.pvp = false;
            entry.meta.set("team", "red\nblue").unwrap();
            entry.properties.look.alias = "Hall".into();
        });
        new.put(entry("mine", 3));
        let told = changes(&old, &new, Some(5));
        let told: Vec<_> = told.iter().map(Lines::as_str).collect();
        assert_eq!(told.len(), 3);
        let player = uuid::write(5);
        let of = format!(
            "player={player}\nname=arena\nworld=minecraft:arena\nidentity={}\n",
            Identity(1)
        );
        assert_eq!(
            told[0],
            format!("property=alias\n{of}before=\nvalue=Hall\n")
        );
        assert_eq!(
            told[1],
            format!("property=pvp\n{of}before=true\nvalue=false\n")
        );
        assert_eq!(
            told[2],
            format!("property=meta.team\n{of}value=red\\nblue\n")
        );
        assert_eq!(changes(&new, &new.clone(), None).len(), 0);
    }

    #[test]
    fn it_is_said_whether_an_identity_is_gone_for_good() {
        let deed = Deed::new(What::Delete, World::from(&entry("arena", 1)));
        let is_last = |view: &View| {
            let news = deed.news(None, view);
            news.as_str()
                .lines()
                .find_map(|line| line.strip_prefix("last="))
                .map(str::to_owned)
        };
        assert_eq!(is_last(&View::default()).as_deref(), Some("true"));
        let twin = View::new(Arc::default(), vec![entry("twin", 1)]);
        assert_eq!(is_last(&twin).as_deref(), Some("false"));
        let mut kept = deed.clone();
        kept.kept = Some(3);
        assert!(!kept.news(None, &View::default()).as_str().contains("last="));
    }

    #[test]
    fn a_world_that_was_opened_is_told_with_its_identity() {
        let mut unknown = entry("arena", 0);
        unknown.identity = None;
        let deed = Deed::new(What::Create, World::from(&unknown));
        let mut view = View::new(Arc::default(), vec![entry("arena", 7)]);
        let number = crate::view::WorldNumber {
            index: 1,
            generation: 1,
        };
        view.set_status(&unknown.key, Status::Open(number));
        let news = deed.news(None, &view);
        let identity = format!("identity={}", Identity(7));
        assert!(news.as_str().contains(&identity) && news.as_str().contains("loaded=true"));
        assert!(!deed.question(1, None).as_str().contains("identity"));
    }
}
