//! What SoulWorlds knows about all worlds at one moment.
//!
//! The present [`View`] is read without a lock and replaced as a whole. Whoever asks reads it once
//! and so sees the same worlds to the end. A change copies it, which costs next to nothing since
//! copies share what is the same, and changes the copy.

mod rules;

use std::sync::Arc;

use soulkit::message::Message;

/// The setting of the server that gives each world its own game rules, weather and difficulty.
pub const SEPARATE: &str = "separate-values = true";

pub use rules::{Need, Needs, Rule, Rules};

use crate::anchor::Anchors;
use crate::link::{self, Links};
use crate::name::{Key, without_colors};
use crate::settings::Settings;
use crate::world::Entry;

/// The server's number for a loaded world. The index of an unloaded world is used again, with
/// another generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldNumber {
    /// The index, a small number.
    pub index: u32,
    /// Which of the worlds with this index is meant.
    pub generation: u32,
}

/// All worlds SoulWorlds knows.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// By key.
    worlds: Arc<Vec<World>>,
    /// The loaded ones, by the server's index.
    loaded: Arc<[Slot]>,
    /// Places with names.
    pub anchors: Anchors,
    /// Where portals lead.
    pub links: Links,
    /// Whether the part of the plugin that looks after them runs.
    pub has_links: bool,
    /// The settings of the whole server.
    pub settings: Arc<Settings>,
    /// Whether `worlds.toml` cannot be read. As long as it is so, no world is loaded, unloaded,
    /// changed or deleted.
    pub is_closed: bool,
    /// Whether all worlds share game rules, weather and difficulty: those of the main one.
    pub shares_values: bool,
}

/// A world and whether it is loaded.
#[derive(Clone, Debug)]
pub struct World {
    /// What is known about it. Copies of the view share it until it changes, so the same pointer
    /// means that nothing has changed.
    pub entry: Arc<Entry>,
    /// Whether it is loaded.
    pub status: Status,
}

/// Whether a world is loaded.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// It is not, for this reason.
    Unloaded(Why),
    /// The server is loading it. Whoever wants to go there waits.
    Opening,
    /// It is, under this number.
    Open(WorldNumber),
    /// It is still loaded, but about to go: nobody comes in any more.
    Closing(WorldNumber),
}

/// Why a world is not loaded.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// Nobody has loaded it since the server started.
    NotYet,
    /// An operator has unloaded it.
    ByHand,
    /// Nobody was in it.
    Empty,
    /// It could not be loaded.
    Failed(Arc<Message>),
}

/// What handlers ask about a loaded world.
#[derive(Clone, Copy, Debug)]
struct Slot {
    generation: u32,
    /// Its place among the worlds, or [`NOBODY`].
    world: u32,
    rules: Rules,
}

/// The place of a world that is not there.
const NOBODY: u32 = u32::MAX;

const FREE: Slot = Slot {
    generation: 0,
    world: NOBODY,
    rules: Rules::NONE,
};

impl Status {
    /// The server's number, as long as the world is loaded.
    pub const fn number(&self) -> Option<WorldNumber> {
        match self {
            Self::Open(number) | Self::Closing(number) => Some(*number),
            Self::Unloaded(_) | Self::Opening => None,
        }
    }
}

impl World {
    /// Whether players can go there now.
    pub const fn is_open(&self) -> bool {
        matches!(self.status, Status::Open(_))
    }
}

impl View {
    /// These worlds, none of them loaded.
    pub fn new(settings: Arc<Settings>, entries: Vec<Entry>) -> Self {
        let mut view = Self {
            settings,
            ..Self::default()
        };
        view.put_all(entries);
        view
    }

    /// What handlers ask about a loaded world. For one SoulWorlds does not know nothing is
    /// forbidden.
    #[inline]
    pub fn rules(&self, world: WorldNumber) -> Rules {
        self.slot(world).rules
    }

    /// The loaded world with this number.
    #[inline]
    pub fn at(&self, world: WorldNumber) -> Option<&World> {
        self.worlds.get(self.slot(world).world as usize)
    }

    #[inline]
    fn slot(&self, world: WorldNumber) -> Slot {
        let slot = self.loaded.get(world.index as usize).copied();
        slot.filter(|slot| slot.generation == world.generation)
            .unwrap_or(FREE)
    }

    /// Whether game rules, weather and difficulty of this world are its own to set.
    pub fn has_values(&self, key: &Key) -> bool {
        !self.shares_values || key.is_main()
    }

    /// All worlds by key.
    pub fn worlds(&self) -> &[World] {
        &self.worlds
    }

    /// The world with this key.
    pub fn get(&self, key: &Key) -> Option<&World> {
        self.place(key).ok().map(|at| &self.worlds[at])
    }

    /// The world a text means: its name, its key with or without `minecraft:`, or its alias, in
    /// this order and in any case. Of several with the same alias the first by name counts. The
    /// setting `command.resolve-alias-name` decides whether aliases count at all.
    pub fn find(&self, text: &str) -> Option<&World> {
        let by_alias = || self.find_alias(text);
        let found = self.find_named(text);
        found.or_else(|| self.settings.command.resolve_alias_name.then(by_alias)?)
    }

    /// The same without aliases.
    pub fn find_named(&self, text: &str) -> Option<&World> {
        let is_called = |world: &&World| world.entry.name.eq_ignore_ascii_case(text);
        let by_key = Key::parse(text).and_then(|key| self.get(&key));
        // Nearly every world is called like its key, so the others are rarely looked at.
        by_key
            .filter(is_called)
            .or_else(|| self.worlds.iter().find(is_called))
            .or(by_key)
    }

    fn find_alias(&self, text: &str) -> Option<&World> {
        let typed = without_colors(text).to_lowercase();
        let is_called = |world: &&World| {
            let alias = &world.entry.properties.look.alias;
            !alias.is_empty() && without_colors(alias).to_lowercase() == typed
        };
        let found = self.worlds.iter().filter(is_called);
        found.min_by(|one, other| one.entry.name.cmp(&other.entry.name))
    }

    /// Which handlers it takes for the loaded worlds.
    pub fn needs(&self) -> Needs {
        let rules = self.loaded.iter().map(|slot| slot.rules);
        let mut needs = rules.fold(Needs::default(), Needs::with);
        if !self.settings.world.enforce_flight {
            needs = needs.without(Need::Flight);
        }
        let mut open = self.loaded.iter();
        let has_ours = |slot: &Slot| {
            let world = self.worlds.get(slot.world as usize);
            world.is_some_and(|world| link::is_ours(self, &world.entry))
        };
        if self.has_links && open.any(has_ours) {
            needs = needs.and(Need::Links);
        }
        // The way through a linked portal is always looked at.
        let has_teleports = self.settings.teleport.teleport_intercept || needs.has(Need::Links);
        match (has_teleports, self.settings.world.enforce_access) {
            (false, _) => needs.without(Need::Teleports),
            (true, true) => needs.and(Need::Teleports),
            (true, false) => needs,
        }
    }

    /// Puts a world in, or replaces what is known about it.
    pub fn put(&mut self, entry: impl Into<Arc<Entry>>) {
        self.put_all([entry]);
    }

    /// The same for several at once.
    pub fn put_all(&mut self, entries: impl IntoIterator<Item = impl Into<Arc<Entry>>>) {
        for entry in entries {
            let entry = entry.into();
            match self.place(&entry.key) {
                Ok(at) => self.worlds_mut()[at].entry = entry,
                Err(at) => {
                    let status = Status::Unloaded(Why::NotYet);
                    self.worlds_mut().insert(at, World { entry, status });
                }
            }
        }
        self.renew();
    }

    /// Takes a world out.
    pub fn take(&mut self, key: &Key) -> Option<World> {
        let at = self.place(key).ok()?;
        let world = self.worlds_mut().remove(at);
        self.renew();
        Some(world)
    }

    /// Changes what is known about a world; `None` if there is none with this key.
    pub fn edit<R>(&mut self, key: &Key, edit: impl FnOnce(&mut Entry) -> R) -> Option<R> {
        let at = self.place(key).ok()?;
        let entry = Arc::make_mut(&mut self.worlds_mut()[at].entry);
        let result = edit(entry);
        // The order depends on it.
        entry.key = key.clone();
        self.renew();
        Some(result)
    }

    /// Says whether a world is loaded; answers whether there is one with this key.
    pub fn set_status(&mut self, key: &Key, status: Status) -> bool {
        let Ok(at) = self.place(key) else {
            return false;
        };
        self.worlds_mut()[at].status = status;
        self.renew();
        true
    }

    fn place(&self, key: &Key) -> Result<usize, usize> {
        self.worlds
            .binary_search_by(|world| world.entry.key.cmp(key))
    }

    fn worlds_mut(&mut self) -> &mut Vec<World> {
        Arc::make_mut(&mut self.worlds)
    }

    /// Computes what handlers ask again.
    fn renew(&mut self) {
        let loaded = || {
            let numbered = self.worlds.iter().enumerate();
            numbered.filter_map(|(at, world)| Some((at, world, world.status.number()?)))
        };
        let end = loaded().map(|(.., number)| number.index as usize + 1).max();
        let mut slots = vec![FREE; end.unwrap_or(0)];
        for (at, world, number) in loaded() {
            slots[number.index as usize] = Slot {
                generation: number.generation,
                world: u32::try_from(at).unwrap_or(NOBODY),
                rules: Rules::of(&world.entry),
            };
        }
        self.loaded = slots.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name::new_world;
    use crate::world::Environment;

    fn number(index: u32, generation: u32) -> WorldNumber {
        WorldNumber { index, generation }
    }

    fn entry(name: &str) -> Entry {
        let (name, key) = new_world(name).unwrap();
        Entry::new(name, key, Environment::Normal)
    }

    fn view(names: &[&str]) -> View {
        View::new(
            Arc::default(),
            names.iter().map(|name| entry(name)).collect(),
        )
    }

    fn key(name: &str) -> Key {
        Key::parse(name).unwrap()
    }

    #[test]
    fn rules_are_those_of_exactly_this_loaded_world() {
        let mut view = view(&["b", "Arena"]);
        view.edit(&key("arena"), |entry| entry.properties.play.hunger = false);
        let (old, new) = (number(3, 1), number(3, 2));
        assert_eq!(
            (view.rules(new), view.needs()),
            (Rules::NONE, Needs::default())
        );

        assert!(view.set_status(&key("arena"), Status::Open(new)));
        assert!(view.rules(new).has(Rule::NoHunger));
        assert!(!view.rules(new).has(Rule::NoFighting));
        assert_eq!(&*view.at(new).unwrap().entry.name, "Arena");
        for other in [old, number(2, 2), number(0, 0), number(u32::MAX, 0)] {
            assert_eq!(view.rules(other), Rules::NONE);
            assert!(view.at(other).is_none());
        }
        assert!(view.needs().has(Need::Hunger) && !view.needs().has(Need::Fighting));

        // Another world in front moves its place, not its number.
        let before = view.clone();
        view.put(entry("aaa"));
        assert_eq!(&*view.at(new).unwrap().entry.name, "Arena");
        view.set_status(&key("arena"), Status::Closing(new));
        assert!(view.rules(new).has(Rule::NoHunger) && !view.at(new).unwrap().is_open());
        view.take(&key("arena"));
        assert!(view.at(new).is_none() && !view.needs().has(Need::Hunger));
        // Whoever has the old state still sees it.
        assert!(before.at(new).unwrap().is_open() && before.worlds().len() == 2);
    }

    #[test]
    fn a_name_wins_over_a_key_and_a_key_over_an_alias() {
        let mut view = view(&["arena", "sky:arena", "z", "y", "gold"]);
        let nether = Entry::new("World_nether", key("the_nether"), Environment::Nether);
        view.put(nether);
        view.put(Entry::new("the_nether", key("odd"), Environment::Normal));
        for (name, alias) in [
            ("z", "&aThe Hall"),
            ("y", "&#ffaa00the hall"),
            ("gold", "Z"),
        ] {
            view.edit(&key(name), |entry| {
                entry.properties.look.alias = alias.into();
            });
        }
        let found = |text| view.find(text).map(|world| world.entry.key.as_str());
        assert_eq!(found("ARENA"), Some("minecraft:arena"));
        assert_eq!(found("sky_arena"), Some("sky:arena"));
        assert_eq!(found("sky:Arena"), Some("sky:arena"));
        assert_eq!(found("world_nether"), Some("minecraft:the_nether"));
        assert_eq!(found("the_nether"), Some("minecraft:odd"));
        assert_eq!(found("minecraft:the_nether"), Some("minecraft:the_nether"));
        assert_eq!(found("z"), Some("minecraft:z"));
        assert_eq!(found("the hall"), Some("minecraft:y"));
        assert_eq!((found(""), found("nowhere")), (None, None));
        assert!(view.find_named("the hall").is_none());
        let mut settings = Settings::default();
        settings.command.resolve_alias_name = false;
        view.settings = Arc::new(settings);
        assert!(view.find("the hall").is_none() && view.find("z").is_some());
    }

    #[test]
    fn what_does_not_change_is_shared() {
        let first = view(&["a", "b"]);
        let mut next = first.clone();
        next.edit(&key("b"), |entry| entry.properties.play.pvp = false);
        let same = |at: usize| Arc::ptr_eq(&first.worlds()[at].entry, &next.worlds()[at].entry);
        assert_eq!((same(0), same(1)), (true, false));
        assert_eq!(next.edit(&key("c"), |_| ()), None);
    }
}
