//! What SoulWorlds knows about all worlds at one moment.
//!
//! The present [`View`] is read without a lock and replaced as a whole. Whoever asks reads it once
//! and so sees the same worlds to the end. A change copies it, which costs next to nothing since
//! copies share what is the same, and changes the copy.

mod rules;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use soulkit::message::Message;

/// The setting of the server that gives each world its own game rules, weather and difficulty.
pub const SEPARATE: &str = "separate-values = true";

pub use rules::{Need, Needs, Rule, Rules};

use crate::anchor::Anchors;
use crate::group::{self, Groups, Share, Wants};
use crate::kept::AllKept;
use crate::link::{self, Links};
use crate::name::{Key, without_colors};
use crate::outside::Claims;
use crate::portal::{Filling, Portal, Portals, Table};
use crate::settings::Settings;
use crate::world::property::Visit;
use crate::world::{Entry, Identity};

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
#[allow(
    clippy::struct_excessive_bools,
    reason = "each says something of its own"
)]
pub struct View {
    /// By key.
    worlds: Arc<Vec<World>>,
    /// The loaded ones, by the server's index.
    loaded: Arc<[Slot]>,
    /// Places with names.
    pub anchors: Anchors,
    /// Where portals lead.
    pub links: Links,
    /// Deleted worlds that can still be brought back.
    pub kept: AllKept,
    /// Whether the part of the plugin that looks after them runs.
    pub has_links: bool,
    /// Boxes that do something with whoever enters them.
    portals: Portals,
    /// Whether the part of the plugin that looks after them runs.
    has_portals: bool,
    /// Which worlds share what a player carries.
    groups: Groups,
    /// Whether the part of the plugin that changes it runs.
    pub has_inventories: bool,
    /// Worlds other plugins look after themselves.
    pub claims: Claims,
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
    /// The same, but only because nobody is in it: whoever wants to go there waits and gets it back.
    Leaving(WorldNumber),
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
#[derive(Clone, Debug)]
struct Slot {
    generation: u32,
    /// Its place among the worlds, or [`NOBODY`].
    world: u32,
    rules: Rules,
    /// Its portals, if it has any.
    portals: Option<Arc<Table>>,
    /// Whose sets belong here, once somebody has asked.
    wants: OnceLock<Wants>,
}

/// The place of a world that is not there.
const NOBODY: u32 = u32::MAX;

static FREE: Slot = Slot {
    generation: 0,
    world: NOBODY,
    rules: Rules::NONE,
    portals: None,
    wants: OnceLock::new(),
};

impl Status {
    /// The server's number, as long as the world is loaded.
    pub const fn number(&self) -> Option<WorldNumber> {
        match self {
            Self::Open(number) | Self::Closing(number) | Self::Leaving(number) => Some(*number),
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
    fn slot(&self, world: WorldNumber) -> &Slot {
        let slot = self.loaded.get(world.index as usize);
        slot.filter(|slot| slot.generation == world.generation)
            .unwrap_or(&FREE)
    }

    /// The portals of a loaded world; `None` if it has none.
    #[inline]
    pub fn portals_at(&self, world: WorldNumber) -> Option<&Arc<Table>> {
        self.slot(world).portals.as_ref()
    }

    /// The loaded worlds that have portals.
    pub fn with_portals(&self) -> impl Iterator<Item = (WorldNumber, &Arc<Table>)> {
        let numbered = (0..).zip(&*self.loaded);
        numbered.filter_map(|(index, slot)| {
            let generation = slot.generation;
            Some((WorldNumber { index, generation }, slot.portals.as_ref()?))
        })
    }

    /// All portals.
    pub const fn portals(&self) -> &Portals {
        &self.portals
    }

    /// Changes the portals.
    pub fn change_portals<R>(&mut self, edit: impl FnOnce(&mut Portals) -> R) -> R {
        let result = edit(&mut self.portals);
        self.renew();
        result
    }

    /// Says whether the part of the plugin that looks after portals runs.
    pub fn run_portals(&mut self, are_on: bool) {
        self.has_portals = are_on;
        self.renew();
    }

    /// All groups.
    pub const fn groups(&self) -> &Groups {
        &self.groups
    }

    /// Changes the groups.
    pub fn change_groups<R>(&mut self, edit: impl FnOnce(&mut Groups) -> R) -> R {
        let result = edit(&mut self.groups);
        self.renew();
        result
    }

    /// Whose sets belong into a loaded world; `None` for one SoulWorlds does not know.
    pub fn wants(&self, world: WorldNumber) -> Option<&Wants> {
        let entry = &self.at(world)?.entry;
        let find = || self.wants_of(&entry.name, &entry.key, entry.identity);
        Some(self.slot(world).wants.get_or_init(find))
    }

    /// The same for any world.
    pub fn wants_of(&self, name: &str, key: &Key, identity: Option<Identity>) -> Wants {
        if !self.has_inventories {
            return Wants::default();
        }
        group::wants(
            &self.groups,
            &self.settings.inventories,
            (name, key, identity),
            self.claimed_group(name, key),
        )
    }

    /// Whether worlds and groups remember where players were last.
    pub fn remembers_places(&self) -> bool {
        let active = self.settings.inventories.share_handling.active();
        self.has_inventories && active.has(Share::LastLocation)
    }

    /// Whether every journey leads there.
    pub fn leads_to_last(&self) -> bool {
        let set = &self.settings.inventories.sharables;
        self.remembers_places() && set.apply_last_location_for_all_teleports
    }

    /// The group whose inventories count in a world, if the plugin that looks after it names one.
    pub fn claimed_group(&self, name: &str, key: &Key) -> Option<&str> {
        self.claims.of(name, key)?.group.as_deref()
    }

    /// Puts other settings in force.
    pub fn set(&mut self, settings: Arc<Settings>) {
        self.settings = settings;
        self.renew();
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

    /// Whether a world is being loaded, or will be at once because the server has just started.
    pub fn is_coming(&self, key: &Key) -> bool {
        let is_due = |world: &World| match world.status {
            Status::Opening => true,
            Status::Unloaded(Why::NotYet) => {
                world.entry.properties.loading.auto_load && !self.is_closed
            }
            _ => false,
        };
        self.get(key).is_some_and(is_due)
    }

    /// Whether a world is not loaded, but will be for whoever wants to go there.
    pub fn is_resting(&self, key: &Key) -> bool {
        let Some(world) = self.get(key).filter(|_| !self.is_closed) else {
            return false;
        };
        let visit = world.entry.properties.loading.load_on_visit;
        match &world.status {
            Status::Unloaded(Why::Empty) => visit != Visit::No,
            Status::Unloaded(Why::NotYet | Why::ByHand) => {
                visit == Visit::Yes && !self.is_coming(key)
            }
            _ => false,
        }
    }

    /// Whether whoever wants to go to a world that is not open now only has to wait.
    pub fn will_come(&self, key: &Key) -> bool {
        let is_leaving = |world: &World| matches!(world.status, Status::Leaving(_));
        self.is_coming(key) || self.is_resting(key) || self.get(key).is_some_and(is_leaving)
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
        needs = self.with_portal_needs(needs);
        let set = &self.settings.inventories.share_handling;
        if self.has_inventories && set.enable_gamemode_share_handling {
            needs = needs.and(Need::GameModes);
        }
        if self.remembers_places() {
            needs = needs.and(Need::LastPlaces);
        }
        // The way through a linked portal is always looked at.
        let has_teleports = self.settings.teleport.teleport_intercept || needs.has(Need::Links);
        if self.leads_to_last() {
            return needs.and(Need::Teleports);
        }
        match (has_teleports, self.settings.world.enforce_access) {
            (false, _) => needs.without(Need::Teleports),
            (true, true) => needs.and(Need::Teleports),
            (true, false) => needs,
        }
    }

    fn with_portal_needs(&self, mut needs: Needs) -> Needs {
        let usage = &self.settings.portals.portal_usage;
        for (_, portals) in self.with_portals() {
            needs = needs.and(Need::Portals);
            if usage.teleport_vehicles {
                needs = needs.and(Need::Riding);
            }
            if portals.takes_beings() && (usage.teleport_entities || usage.teleport_vehicles) {
                needs = needs.and(Need::PortalBeings);
            }
            if self.settings.portals.portal_creation.bucket_filling {
                needs = needs.and(Need::Filling);
            }
            if portals.is_filled(|filling| filling == Filling::Nether) {
                needs = needs.and(Need::Purple);
            }
            if portals.is_filled(|filling| filling != Filling::Nether) {
                needs = needs.and(Need::Fluids);
            }
        }
        needs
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
        let mut slots = vec![FREE.clone(); end.unwrap_or(0)];
        let mut portals = self.portals_by_world();
        for (at, world, number) in loaded() {
            let mut own = portals.remove(&world.entry.key).unwrap_or_default();
            own.retain(|portal| !portal.is_lost(&world.entry));
            slots[number.index as usize] = Slot {
                generation: number.generation,
                world: u32::try_from(at).unwrap_or(NOBODY),
                rules: Rules::of(&world.entry),
                portals: self.table(number, own),
                wants: OnceLock::new(),
            };
        }
        self.loaded = slots.into();
    }

    fn portals_by_world(&self) -> HashMap<Key, Vec<Arc<Portal>>> {
        let mut by_world: HashMap<_, Vec<_>> = HashMap::new();
        for portal in self.portals.all().iter().filter(|_| self.has_portals) {
            let own = by_world.entry(portal.world.clone()).or_default();
            own.push(Arc::clone(portal));
        }
        by_world
    }

    /// The table of a world's portals. The present one stays if it is of the same.
    fn table(&self, world: WorldNumber, portals: Vec<Arc<Portal>>) -> Option<Arc<Table>> {
        if portals.is_empty() {
            return None;
        }
        let now = self.portals_at(world).filter(|now| now.is_of(&portals));
        Some(now.map_or_else(|| Arc::new(Table::new(portals)), Arc::clone))
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::{BlockBox, BlockPos};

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
    fn portals_belong_to_the_loaded_world_they_were_made_in() {
        let mut view = view(&["arena", "b"]);
        let area = BlockBox::new(BlockPos::new(0, 64, 0), BlockPos::new(2, 66, 0));
        let mut portal = Portal::new("exit", key("arena"), area, &view);
        view.change_portals(|all| all.set(portal.clone()));
        let (here, there) = (number(1, 1), number(2, 1));
        view.set_status(&key("arena"), Status::Open(here));
        assert!(view.portals_at(here).is_none(), "the part is off");
        view.run_portals(true);
        view.set_status(&key("b"), Status::Open(there));
        let table = Arc::clone(view.portals_at(here).unwrap());
        assert!(view.portals_at(there).is_none() && view.portals_at(number(1, 2)).is_none());
        let awake = Needs::default().and(Need::Portals).and(Need::Filling);
        assert_eq!(view.needs().without(Need::Teleports), awake);

        // Another change does not make the table again, one of the portal does.
        view.edit(&key("arena"), |entry| entry.properties.play.pvp = false);
        assert!(Arc::ptr_eq(&table, view.portals_at(here).unwrap()));
        portal.filling = Some(Filling::Nether);
        view.change_portals(|all| all.set(portal));
        assert!(!Arc::ptr_eq(&table, view.portals_at(here).unwrap()));
        assert!(view.needs().has(Need::Purple) && !view.needs().has(Need::Fluids));

        view.set_status(&key("arena"), Status::Unloaded(Why::Empty));
        assert!(!view.needs().has(Need::Portals) && view.portals().all().len() == 1);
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
