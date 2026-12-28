//! Worlds that come and go by themselves: which one is unloaded because nobody is in it, which one is
//! loaded because somebody wants to go there, and which one has to make room for it.
//!
//! Nothing here has a clock or asks the server. [`Rest`] is told when somebody leaves, and says what
//! is [to be done](Todo) and when to look again. Without a world that may go there is nothing to do.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use soulkit::message::Message;

use crate::access;
use crate::name::Key;
use crate::view::{Status, View, World, WorldNumber};
use crate::world::property::Visit;

/// How long a world stays that has just been opened or left, also if another one needs its room.
pub const GRACE: Duration = Duration::from_secs(30);
/// Until a world that had to stay is tried again. It doubles each time, up to 16 minutes.
const AGAIN: Duration = Duration::from_secs(60);
const DOUBLINGS: u32 = 4;
const MINUTE: u64 = 60;

/// What is to be done now.
#[derive(Debug)]
pub enum Todo<T> {
    /// Tell somebody who waits whether the world is open, or why not.
    Answer(T, Result<(), Message>),
    /// Load this world for a visitor.
    Load(Key),
    /// Look whether this world can go, and unload it.
    Close(Key, WorldNumber),
}

/// What is known about worlds that come and go. `T` is somebody who waits for one.
#[derive(Debug)]
pub struct Rest<T> {
    stays: HashMap<Key, Stay>,
    holds: HashMap<u64, Hold>,
    last: u64,
    visits: Vec<(Key, T)>,
    /// Worlds whose loading was asked for and has not ended.
    loading: HashSet<Key>,
    /// The one that goes: never two at once, since the server stops all of them for each.
    closing: Option<Key>,
}

/// A loaded world.
#[derive(Debug)]
struct Stay {
    number: WorldNumber,
    /// When it was opened, or somebody left it last.
    since: Duration,
    /// Until when somebody the server takes there may still be on the way.
    until: Duration,
    /// It could not go, so it is not tried before that.
    not_before: Duration,
    tries: u32,
    /// There were players when it was looked at. Whoever leaves says so.
    is_occupied: bool,
    /// It is not ours to unload.
    is_foreign: bool,
}

/// Somebody needs a world, whether it is loaded or not.
#[derive(Debug)]
struct Hold {
    key: Key,
    /// `None`: until they let go of it.
    until: Option<Duration>,
}

impl<T> Default for Rest<T> {
    fn default() -> Self {
        Self {
            stays: HashMap::new(),
            holds: HashMap::new(),
            last: 0,
            visits: Vec::new(),
            loading: HashSet::new(),
            closing: None,
        }
    }
}

impl Stay {
    fn touch(&mut self, now: Duration) {
        self.since = now;
        self.not_before = Duration::ZERO;
        self.tries = 0;
        self.is_occupied = false;
    }
}

/// Whether a world takes one of the places of `world.most-loaded`.
fn takes_room(world: &World) -> bool {
    let is_there = world.status.number().is_some() || world.status == Status::Opening;
    is_there && !world.entry.key.is_main()
}

/// How many worlds may be loaded besides the main ones; `None`: any number.
fn most(view: &View) -> Option<usize> {
    let most = usize::try_from(view.settings.world.most_loaded).unwrap_or(usize::MAX);
    (most > 0).then_some(most)
}

/// After which time without players a world goes; `None`: never for that alone.
fn limit(world: &World) -> Option<Duration> {
    let minutes = world.entry.properties.loading.unload_empty_after;
    (minutes > 0).then(|| Duration::from_secs(u64::from(minutes) * MINUTE))
}

/// Whether a world may make room for another one. One that no visitor loads would never come back.
fn gives_way(world: &World) -> bool {
    world.entry.properties.loading.load_on_visit != Visit::No
}

/// What keeps chunks of a world loaded, besides its players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// What it is.
    pub kind: HolderKind,
    /// How many chunks it asks for.
    pub chunks: u64,
}

/// A kind of [`Holder`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HolderKind {
    /// `/forceload`, or a plugin that does the same.
    Forced,
    /// The plugin with this id.
    Plugin(Box<str>),
    /// Plugins that keep chunks for a while; nobody knows which.
    Kept,
    /// Somebody or something on the way there.
    Travel,
}

impl Holder {
    /// What it is and how many chunks it holds.
    pub fn message(&self) -> Message {
        let message = match &self.kind {
            HolderKind::Forced => Message::new("work.rest.by.forced"),
            HolderKind::Plugin(id) => Message::new("work.rest.by.plugin").arg(Message::text(&**id)),
            HolderKind::Kept => Message::new("work.rest.by.kept"),
            HolderKind::Travel => Message::new("work.rest.by.travel"),
        };
        message.arg(self.chunks)
    }
}

impl<T> Rest<T> {
    /// Notes which worlds are loaded now. New ones are empty since this moment.
    pub fn follow(&mut self, view: &View, now: Duration) {
        self.stays.retain(|key, stay| {
            let status = view.get(key).map(|world| &world.status);
            status.and_then(Status::number) == Some(stay.number)
        });
        for world in view.worlds() {
            if let Status::Open(number) = world.status
                && !world.entry.key.is_main()
                && !self.stays.contains_key(&world.entry.key)
            {
                let stay = Stay {
                    number,
                    since: now,
                    until: Duration::ZERO,
                    not_before: Duration::ZERO,
                    tries: 0,
                    is_occupied: false,
                    is_foreign: false,
                };
                self.stays.insert(world.entry.key.clone(), stay);
            }
        }
    }

    /// Somebody leaves a world, or does not need it any more.
    pub fn touch(&mut self, key: &Key, now: Duration) {
        if let Some(stay) = self.stays.get_mut(key) {
            stay.touch(now);
        }
    }

    /// Somebody the server takes to a loaded world is there by then, or is not coming.
    pub fn expect(&mut self, key: &Key, until: Duration) {
        if let Some(stay) = self.stays.get_mut(key) {
            stay.until = stay.until.max(until);
        }
    }

    /// Keeps a world for somebody until they [let go](Self::let_go) of it, or until this time.
    pub fn hold(&mut self, key: Key, until: Option<Duration>) -> u64 {
        self.last += 1;
        self.holds.insert(self.last, Hold { key, until });
        self.last
    }

    /// Lets go of a world that was held.
    pub fn let_go(&mut self, hold: u64, now: Duration) {
        if let Some(hold) = self.holds.remove(&hold) {
            self.touch(&hold.key, now);
        }
    }

    /// Whether somebody needs a world now.
    pub fn is_held(&self, key: &Key, now: Duration) -> bool {
        self.held_until(key).is_none_or(|until| until > now)
    }

    /// Until when somebody needs a world; `None`: nobody knows.
    fn held_until(&self, key: &Key) -> Option<Duration> {
        let first = self
            .stays
            .get(key)
            .map_or(Duration::ZERO, |stay| stay.until);
        let mut holds = self.holds.values().filter(|hold| hold.key == *key);
        holds.try_fold(first, |last, hold| Some(last.max(hold.until?)))
    }

    /// Somebody wants to go to a world. [`Self::next`] answers them.
    pub fn visit(&mut self, key: Key, who: T) {
        self.visits.push((key, who));
    }

    /// Everybody who waits for a world, none of whom waits any more.
    pub fn turn_away(&mut self, key: &Key) -> Vec<T> {
        let theirs = self.visits.extract_if(.., |(to, _)| to == key);
        theirs.map(|(_, who)| who).collect()
    }

    /// A world is not ours to unload as long as it stays loaded now.
    pub fn is_foreign(&mut self, key: &Key) {
        self.closing.take_if(|closing| closing == key);
        if let Some(stay) = self.stays.get_mut(key) {
            stay.is_foreign = true;
        }
    }

    /// A world that was to go has to stay for now; answers how often that was so since somebody left
    /// it.
    pub fn stays(&mut self, key: &Key, now: Duration) -> u32 {
        self.closing.take_if(|closing| closing == key);
        self.stays.get_mut(key).map_or(0, |stay| {
            stay.not_before = now + AGAIN * 2_u32.pow(stay.tries.min(DOUBLINGS));
            stay.tries += 1;
            stay.tries - 1
        })
    }

    /// Work on a world has ended, whoever has asked for it. Answers whether that was [`Todo::Load`]
    /// or [`Todo::Close`].
    pub fn ended(&mut self, key: &Key, is_done: bool, now: Duration) -> bool {
        let was_loading = self.loading.remove(key);
        let was_closing = self.closing.as_ref() == Some(key);
        if was_closing && is_done {
            self.closing = None;
        } else if was_closing {
            self.stays(key, now);
        }
        was_loading || was_closing
    }

    /// What is to be done now. `is_inside` says whether there are players in a loaded world.
    pub fn next(
        &mut self,
        view: &View,
        now: Duration,
        is_inside: &dyn Fn(WorldNumber) -> bool,
    ) -> Vec<Todo<T>> {
        self.follow(view, now);
        self.forget_holds(now);
        let mut todo = Vec::new();
        let is_coming = |key: &Key| self.loading.contains(key);
        let not_yet = |world: &&World| !takes_room(world) && is_coming(&world.entry.key);
        let worlds = view.worlds().iter();
        let mut count = worlds.clone().filter(|world| takes_room(world)).count()
            + worlds.filter(not_yet).count();
        let most = most(view);
        let mut crowded = false;
        let mut waiting = Vec::new();
        for (key, who) in std::mem::take(&mut self.visits) {
            let status = view.get(&key).map(|world| &world.status);
            if matches!(status, Some(Status::Open(_))) {
                todo.push(Todo::Answer(who, Ok(())));
                continue;
            }
            if self.loading.contains(&key) || !view.will_come(&key) {
                if self.loading.contains(&key) {
                    waiting.push((key, who));
                } else {
                    let why = Message::new("travel.not-loaded").arg(access::name(view, &key));
                    todo.push(Todo::Answer(who, Err(why)));
                }
                continue;
            }
            if view.is_resting(&key) {
                if most.is_some_and(|most| count >= most) {
                    crowded = true;
                } else {
                    count += 1;
                    self.loading.insert(key.clone());
                    todo.push(Todo::Load(key.clone()));
                }
            }
            waiting.push((key, who));
        }
        self.visits = waiting;
        if self.closing.is_some() || view.is_closed {
            return todo;
        }
        let is_over = most.is_some_and(|most| count > most);
        let mut goes = self.first_over(view, now, is_inside);
        if goes.is_none() && (crowded || is_over) {
            goes = self.longest_empty(view, now, is_inside);
        }
        if let Some((key, number)) = goes {
            self.closing = Some(key.clone());
            todo.push(Todo::Close(key, number));
        } else if crowded {
            todo.extend(self.refuse(view, most.unwrap_or(0)));
        }
        todo
    }

    /// Nobody who needs another world loaded can be served.
    fn refuse(&mut self, view: &View, most: usize) -> Vec<Todo<T>> {
        let loading = &self.loading;
        let is_stuck = |(key, _): &mut (Key, T)| view.is_resting(key) && !loading.contains(key);
        let stuck = self.visits.extract_if(.., is_stuck);
        let refused = stuck.map(|(key, who)| {
            let why = Message::new("travel.no-room").arg(access::name(view, &key));
            Todo::Answer(who, Err(why.arg(most)))
        });
        refused.collect()
    }

    fn forget_holds(&mut self, now: Duration) {
        let is_over = |_: &u64, hold: &mut Hold| hold.until.is_some_and(|until| until <= now);
        for (_, hold) in self.holds.extract_if(is_over) {
            // Whoever has not come has not needed it since then.
            if let Some(stay) = self.stays.get_mut(&hold.key) {
                stay.until = stay.until.max(hold.until.unwrap_or_default());
            }
        }
    }

    /// The loaded worlds that could go, and since when nobody needs them.
    fn free<'a>(&'a self, view: &'a View) -> impl Iterator<Item = (&'a World, &'a Stay, Duration)> {
        self.stays.iter().filter_map(|(key, stay)| {
            let world = view.get(key).filter(|world| world.is_open())?;
            let since = stay.since.max(self.held_until(key)?);
            (!stay.is_foreign && !stay.is_occupied).then_some((world, stay, since))
        })
    }

    /// A world whose own time is over.
    fn first_over(
        &mut self,
        view: &View,
        now: Duration,
        is_inside: &dyn Fn(WorldNumber) -> bool,
    ) -> Option<(Key, WorldNumber)> {
        self.first(view, now, is_inside, |world, since| {
            Some(since + limit(world)?)
        })
    }

    /// The world that is empty the longest, for one that needs the room.
    fn longest_empty(
        &mut self,
        view: &View,
        now: Duration,
        is_inside: &dyn Fn(WorldNumber) -> bool,
    ) -> Option<(Key, WorldNumber)> {
        let end = |world: &World, since| gives_way(world).then_some(since + GRACE);
        self.first(view, now, is_inside, end)
    }

    /// The empty world whose end comes first, if it has come.
    fn first(
        &mut self,
        view: &View,
        now: Duration,
        is_inside: &dyn Fn(WorldNumber) -> bool,
        end: impl Fn(&World, Duration) -> Option<Duration>,
    ) -> Option<(Key, WorldNumber)> {
        let due = self.free(view).filter_map(|(world, stay, since)| {
            let end = end(world, since).filter(|end| *end <= now && stay.not_before <= now)?;
            Some((end, world.entry.key.clone(), stay.number))
        });
        let mut due: Vec<_> = due.collect();
        due.sort_unstable_by(|one, other| (one.0, &one.1).cmp(&(other.0, &other.1)));
        for (_, key, number) in due {
            if !is_inside(number) {
                return Some((key, number));
            }
            if let Some(stay) = self.stays.get_mut(&key) {
                stay.is_occupied = true;
            }
        }
        None
    }

    /// When [`Self::next`] has something to do again, if nobody says a word until then.
    pub fn next_end(&self, view: &View) -> Option<Duration> {
        if self.closing.is_some() || view.is_closed {
            return None;
        }
        let is_over = most(view).is_some_and(|most| {
            view.worlds()
                .iter()
                .filter(|world| takes_room(world))
                .count()
                > most
        });
        let ends = self.free(view).filter_map(|(world, stay, since)| {
            let own = limit(world).map(|limit| since + limit);
            let room = (is_over && gives_way(world)).then_some(since + GRACE);
            let end = own.into_iter().chain(room).min()?;
            Some(end.max(stay.not_before))
        });
        ends.min()
    }

    /// Whether nobody waits for a world.
    pub const fn has_no_visits(&self) -> bool {
        self.visits.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Arc;

    use super::*;
    use crate::settings::Settings;
    use crate::view::Why;
    use crate::world::{Entry, Environment};

    fn key(name: &str) -> Key {
        Key::parse(name).unwrap()
    }

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// Worlds, a clock and players.
    struct Town {
        view: View,
        rest: Rest<&'static str>,
        inside: RefCell<Vec<u32>>,
    }

    impl Town {
        /// Loaded worlds, numbered from 1 on, that go after so many minutes, and the main one.
        fn new(most: u32, worlds: &[(&str, u32)]) -> Self {
            let mut settings = Settings::default();
            settings.world.most_loaded = most;
            let mut view = View::new(Arc::new(settings), Vec::new());
            view.put(Entry::new("overworld", Key::main(), Environment::Normal));
            let mut town = Self {
                view,
                rest: Rest::default(),
                inside: RefCell::default(),
            };
            town.open("overworld", 0);
            for (number, (name, minutes)) in (1..).zip(worlds) {
                let mut entry = Entry::new(*name, key(name), Environment::Normal);
                entry.properties.loading.unload_empty_after = *minutes;
                town.view.put(entry);
                town.open(name, number);
            }
            town
        }

        fn open(&mut self, name: &str, index: u32) {
            let number = WorldNumber {
                index,
                generation: 1,
            };
            self.view.set_status(&key(name), Status::Open(number));
        }

        fn empty(&mut self, name: &str) {
            self.view
                .set_status(&key(name), Status::Unloaded(Why::Empty));
        }

        fn property(&mut self, name: &str, visit: Visit) {
            let edit = |entry: &mut Entry| entry.properties.loading.load_on_visit = visit;
            self.view.edit(&key(name), edit).unwrap();
        }

        fn next(&mut self, seconds: u64) -> Vec<String> {
            let inside = self.inside.borrow();
            let is_inside = |world: WorldNumber| inside.contains(&world.index);
            let todo = self.rest.next(&self.view, at(seconds), &is_inside);
            let told = todo.into_iter().map(|todo| match todo {
                Todo::Answer(who, Ok(())) => format!("{who} may go"),
                Todo::Answer(who, Err(_)) => format!("{who} stays"),
                Todo::Load(key) => format!("load {}", key.short()),
                Todo::Close(key, _) => format!("close {}", key.short()),
            });
            told.collect()
        }

        fn end(&self) -> Option<u64> {
            self.rest.next_end(&self.view).map(|end| end.as_secs())
        }
    }

    const NOTHING: [&str; 0] = [];

    #[test]
    fn a_world_goes_when_its_time_without_players_is_over() {
        let mut town = Town::new(0, &[("a", 1), ("b", 0)]);
        assert_eq!((town.next(10), town.end()), (vec![], Some(70)));
        // Somebody is there when the time is over, and nothing happens until they leave.
        town.inside.borrow_mut().push(1);
        assert_eq!((town.next(70), town.end()), (vec![], None));
        town.rest.touch(&key("a"), at(500));
        town.inside.borrow_mut().clear();
        assert_eq!((town.next(559), town.end()), (vec![], Some(560)));
        assert_eq!(town.next(560), ["close a"]);
        assert_eq!((town.next(561), town.end()), (vec![], None));

        // It cannot go, and is tried again later and later.
        assert!(town.rest.ended(&key("a"), false, at(561)));
        assert_eq!(town.end(), Some(621));
        assert_eq!(town.next(621), ["close a"]);
        town.rest.stays(&key("a"), at(621));
        assert_eq!(town.end(), Some(741));
        for _ in 0..40 {
            town.rest.stays(&key("a"), at(1000));
        }
        assert_eq!(town.end(), Some(1960));
        assert_eq!(town.next(1960), ["close a"]);
        town.empty("a");
        assert!(town.rest.ended(&key("a"), true, at(1961)));
        assert_eq!((town.next(9999), town.end()), (vec![], None));
        assert!(!town.rest.ended(&key("b"), true, at(9999)));
    }

    #[test]
    fn whoever_is_on_the_way_keeps_a_world() {
        let mut town = Town::new(0, &[("a", 1)]);
        assert_eq!(town.next(0), NOTHING);
        let one = town.rest.hold(key("a"), None);
        let _login = town.rest.hold(key("a"), Some(at(100)));
        assert_eq!((town.next(60), town.end()), (vec![], None));
        assert!(town.rest.is_held(&key("a"), at(9999)));
        town.rest.let_go(one, at(70));
        // Somebody who logs in may come until 100, and nobody says that they will not.
        assert_eq!(town.end(), Some(160));
        assert!(town.rest.is_held(&key("a"), at(99)) && !town.rest.is_held(&key("a"), at(100)));
        assert_eq!((town.next(120), town.end()), (vec![], Some(160)));
        town.rest.expect(&key("a"), at(150));
        assert!(town.rest.is_held(&key("a"), at(149)));
        assert_eq!(
            (town.next(209), town.next(210)),
            (vec![], vec!["close a".into()])
        );
    }

    #[test]
    fn all_who_wait_for_a_world_share_one_loading() {
        let mut town = Town::new(0, &[("a", 1), ("b", 0)]);
        town.empty("a");
        town.rest.visit(key("a"), "Anna");
        town.rest.visit(key("b"), "Ben");
        assert_eq!(town.next(0), ["load a", "Ben may go"]);
        town.rest.visit(key("a"), "Cleo");
        assert_eq!(town.next(1), NOTHING);
        town.view.set_status(&key("a"), Status::Opening);
        assert_eq!(town.next(2), NOTHING);
        town.open("a", 9);
        town.rest.ended(&key("a"), true, at(3));
        assert_eq!(town.next(3), ["Anna may go", "Cleo may go"]);

        // It is about to go: whoever comes now waits, and gets it back.
        let number = WorldNumber {
            index: 9,
            generation: 1,
        };
        town.view.set_status(&key("a"), Status::Leaving(number));
        town.rest.visit(key("a"), "Anna");
        assert_eq!(town.next(4), NOTHING);
        town.empty("a");
        assert_eq!(town.next(5), ["load a"]);
        // It cannot be loaded.
        let why = Arc::new(Message::text("broken"));
        town.view
            .set_status(&key("a"), Status::Unloaded(Why::Failed(why)));
        town.rest.ended(&key("a"), false, at(6));
        assert_eq!(town.next(6), ["Anna stays"]);
        town.rest.visit(key("nowhere"), "Anna");
        assert_eq!(town.next(7), ["Anna stays"]);
    }

    #[test]
    fn a_property_says_whether_a_visit_loads_a_world() {
        let mut town = Town::new(0, &[("a", 0)]);
        for (visit, why, comes) in [
            (Visit::Auto, Why::Empty, true),
            (Visit::Auto, Why::ByHand, false),
            (Visit::Yes, Why::ByHand, true),
            (Visit::No, Why::Empty, false),
        ] {
            town.property("a", visit);
            town.view
                .set_status(&key("a"), Status::Unloaded(why.clone()));
            town.rest.visit(key("a"), "Anna");
            let told = if comes { "load a" } else { "Anna stays" };
            assert_eq!(town.next(0), [told], "{visit:?} {why:?}");
            town.rest.turn_away(&key("a"));
            town.rest.ended(&key("a"), true, at(0));
        }
        town.view.is_closed = true;
        town.property("a", Visit::Yes);
        town.rest.visit(key("a"), "Anna");
        assert_eq!(town.next(0), ["Anna stays"]);
    }

    #[test]
    fn the_world_that_is_empty_the_longest_makes_room() {
        let mut town = Town::new(3, &[("a", 0), ("b", 0), ("c", 0), ("d", 0)]);
        town.empty("d");
        town.property("c", Visit::No);
        assert_eq!((town.next(0), town.end()), (vec![], None));
        town.rest.visit(key("d"), "Anna");
        // All of them were opened a moment ago.
        assert_eq!(town.next(29), ["Anna stays"]);
        town.rest.touch(&key("a"), at(40));
        town.rest.visit(key("d"), "Anna");
        assert_eq!(town.next(80), ["close b"]);
        assert_eq!(town.next(81), NOTHING);
        // Something holds it, so it is the turn of the next.
        town.rest.stays(&key("b"), at(82));
        assert_eq!(town.next(82), ["close a"]);
        town.empty("a");
        town.rest.ended(&key("a"), true, at(83));
        assert_eq!(town.next(83), ["load d"]);
        town.open("d", 4);
        town.rest.ended(&key("d"), true, at(84));
        assert_eq!(town.next(84), ["Anna may go"]);

        // Nobody is sent out of a world, and no world goes that nobody could get back.
        town.inside.borrow_mut().extend([2, 4]);
        town.rest.visit(key("a"), "Ben");
        assert_eq!(town.next(900), ["Ben stays"]);
        assert_eq!(town.next(901), NOTHING);
    }

    #[test]
    fn worlds_beyond_the_limit_go_one_by_one() {
        let mut town = Town::new(1, &[("a", 0), ("b", 0), ("c", 0)]);
        assert_eq!((town.next(0), town.end()), (vec![], Some(30)));
        town.rest.touch(&key("a"), at(10));
        assert_eq!(town.next(30), ["close b"]);
        // It belongs to another plugin.
        town.rest.is_foreign(&key("b"));
        assert_eq!(town.next(31), ["close c"]);
        town.empty("c");
        town.rest.ended(&key("c"), true, at(32));
        assert_eq!((town.next(32), town.end()), (vec![], Some(40)));
        assert_eq!(town.next(40), ["close a"]);
        town.empty("a");
        town.rest.ended(&key("a"), true, at(41));
        assert_eq!((town.next(41), town.end()), (vec![], None));
    }
}
