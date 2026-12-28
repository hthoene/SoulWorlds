//! Taking players somewhere: whoever goes is looked at first, sets out as a journey of SoulKit, and
//! pays right before the step.
//!
//! ```mermaid
//! flowchart LR
//!     find["where is it"] --> ask["may they, can they pay"] --> out["place taken in the world"]
//!     out --> way["journey: world, chunks, safe place"] --> board["once more, pay, get off"]
//!     board --> step["step"] --> told["told"]
//! ```

mod around;
mod beside;
mod boxes;
mod others;
mod platform;
mod portals;
mod riders;
mod spawn;
mod way;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit::price::{Price, Unpaid};
use soulkit_server::sdk::abi::Location;
use soulkit_server::sdk::services::Economy;
use soulkit_server::sdk::{
    Concurrent, Load, Owner, Player, Result, Uuid, World, data_dir, scheduler,
};
use soulkit_server::travel::Travel as Ways;
use soulkit_server::{Till, trouble};
use soulworlds_commands::{Asker, Travel, Trip};
use soulworlds_core::access::{self, EXEMPT, Refusal, Underway};
use soulworlds_core::destination::{Place, Read, Target};
use soulworlds_core::name::Key;
use soulworlds_core::store::FILE;
use soulworlds_core::view::{Status, View, WorldNumber};

pub use self::around::{Around, Point};
pub use self::beside::put_beside;
pub use self::boxes::Seats;
pub use self::portals::riders;
pub use self::riders::companions;
pub use self::way::{Toll, search};

use self::portals::Portals;
use self::way::{Tally, Way};
use crate::opened::find;
use crate::players::{Lasts, respawn_point};
use crate::plugin::SoulWorlds;
use crate::rest::Rests;
use crate::server::{key_of, place_of};
use crate::spawns::Spawns;
use crate::worlds::Worlds;

/// Until the plugin with the money is there as well.
const START_TICKS: u64 = 100;

/// Everybody who is on the way. Clones share it.
#[derive(Clone)]
pub struct Journeys(Arc<Shared>);

struct Shared {
    worlds: Worlds,
    ways: Ways,
    /// It needs the texts, which the commands bring, and these need the journeys.
    till: OnceLock<Till>,
    underway: Mutex<Underway>,
    /// Who was refused in a portal, and when: they stand in it and would hear it each tick.
    refused: Mutex<HashMap<u128, Instant>>,
    portals: Portals,
    spawns: Spawns,
    rests: Rests,
    lasts: Lasts,
    start: Instant,
}

impl fmt::Debug for Journeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Journeys")
            .field("till", &self.0.till)
            .field("underway", &self.0.underway)
            .finish_non_exhaustive()
    }
}

/// Whether one can go to a world.
#[derive(Clone, Copy, Debug)]
enum Door {
    Open(World),
    /// It is being loaded, or is as soon as somebody wants to go there.
    Opening,
    Shut,
}

impl Journeys {
    /// Nobody is on the way.
    pub fn new(worlds: Worlds, spawns: Spawns, rests: Rests, lasts: Lasts) -> Self {
        Self(Arc::new(Shared {
            worlds,
            ways: Ways::new(),
            till: OnceLock::new(),
            underway: Mutex::default(),
            refused: Mutex::default(),
            portals: Portals::default(),
            spawns,
            rests,
            lasts,
            start: Instant::now(),
        }))
    }

    /// Follows who comes and goes, and opens the payments. Touches files.
    pub fn load(&self, load: &mut Load<SoulWorlds, Concurrent>) -> Result<()> {
        let me = Arc::downgrade(&self.0);
        self.0.worlds.follow(move |view| {
            if let Some(me) = me.upgrade() {
                Self(me).turn_back(view);
            }
        });
        self.0.ways.load(load)?;
        if let Some(texts) = self.0.worlds.texts() {
            let till = Till::open("soulworlds", texts, &data_dir()?);
            self.0.till.get_or_init(|| till).load(load)?;
        }
        Ok(())
    }

    /// Settles the payments that were open, and says which worlds are closed for want of money.
    pub fn enable(&self) -> Result<()> {
        if let Some(till) = self.0.till.get() {
            till.enable();
        }
        let me = self.clone();
        scheduler::run_on(Owner::Global, START_TICKS, move |_| {
            me.warn_of_fees();
            Ok(())
        })?;
        Ok(())
    }

    fn warn_of_fees(&self) {
        let (view, Some(texts)) = (self.view(), self.0.worlds.texts()) else {
            return;
        };
        if Economy::available() {
            return;
        }
        let worlds = view.worlds().iter().map(|world| &world.entry);
        let dear = worlds.filter(|entry| matches!(access::fee(entry), Some(Price::Money(_))));
        let problems = dear.map(|entry| {
            let what = Message::new("travel.closed-for-money")
                .arg(&*entry.name)
                .arg(access::node(EXEMPT, &entry.name));
            Problem::of(FILE, what)
        });
        texts.log(&problems.collect::<Vec<_>>());
    }

    /// Ends the journeys to worlds that are about to go, so that nobody waits for one that is not there
    /// any more.
    fn turn_back(&self, view: &View) {
        let is_going = |to: &Key| {
            let status = view.get(to).map(|world| &world.status);
            matches!(status, Some(Status::Closing(_)))
        };
        let underway = self.underway();
        let back = underway.all().filter(|(_, to)| is_going(to));
        let back: Vec<_> = back.map(|(player, _)| player).collect();
        // Whoever is stopped is taken out there.
        drop(underway);
        for player in back {
            self.0.ways.stop(player);
        }
    }

    fn view(&self) -> Arc<View> {
        self.0.worlds.view()
    }

    fn underway(&self) -> MutexGuard<'_, Underway> {
        let underway = self.0.underway.lock();
        underway.unwrap_or_else(PoisonError::into_inner)
    }

    /// The time for [`Underway`].
    fn now(&self) -> Duration {
        self.0.start.elapsed()
    }

    /// Where somebody goes who sets out for a world that leads them to where they were last.
    fn last_place(&self, player: u128, to: &Key) -> Option<Place> {
        let view = self.view();
        if !view.leads_to_last() {
            return None;
        }
        let from = here(&view, player).map(|here| here.world);
        self.0.lasts.of(&view, player, from.as_ref(), to)
    }

    fn tell(&self, to: impl Into<Asker>, line: Message) {
        self.0.worlds.tell(to, line);
    }

    /// Tells a player at once that a world is being opened for them.
    fn tell_opening(&self, player: u128, name: &str) {
        if let Some(texts) = self.0.worlds.texts() {
            let (uuid, line) = (Uuid::from_u128(player), Message::new("travel.opening"));
            // They have just left.
            let _ = Player::new(uuid).action_bar(texts.text(&line.arg(name), Some(uuid)));
        }
    }

    /// Whether one can go to a world. One that SoulWorlds does not know is asked for.
    fn door(view: &View, key: &Key) -> Door {
        match view.get(key).map(|world| &world.status) {
            Some(Status::Open(number)) => Door::Open(World(handle(*number))),
            Some(Status::Opening) => Door::Opening,
            Some(_) if view.will_come(key) => Door::Opening,
            Some(_) => Door::Shut,
            None => find(key).ok().flatten().map_or(Door::Shut, Door::Open),
        }
    }

    /// Finds out where a destination is for somebody, and goes on with that. Beside the tick only.
    fn resolve(
        &self,
        player: u128,
        asker: Sender,
        to: Read,
        then: impl FnOnce(std::result::Result<Target, Message>) + Send + 'static,
    ) {
        let lasts = self.0.lasts.clone();
        let around = Around::new(self.view(), player, asker, Point::Unknown, lasts.clone());
        let found = to.resolve(&around);
        let Some(other) = around.wants() else {
            return then(found);
        };
        // Only the world of a player in the game knows the respawn point of now.
        let view = self.view();
        let asked = scheduler::run_on(Owner::of_entity(other), 0, move |ctx| {
            let point = respawn_point(ctx, other)?;
            scheduler::run_async(move || {
                let around = Around::new(view, player, asker, Point::Found(point), lasts);
                then(to.resolve(&around));
            })?;
            Ok(())
        });
        if let Err(error) = asked {
            trouble::note("asking for a respawn point", &error);
        }
    }

    /// Whether there is a place left in a world for a player who is not there yet.
    fn take_place(
        &self,
        player: u128,
        to: (&Key, Option<World>),
        limit: Option<u32>,
        is_sent: bool,
    ) -> std::result::Result<access::Number, Refusal> {
        let name = access::name(&self.view(), to.0);
        let inside = limit.and(to.1).map(inside).unwrap_or_default();
        let time = (self.now(), is_sent);
        let mut underway = self.underway();
        underway.set_out(player, (to.0, &name), limit, || inside, time)
    }

    /// Whether a player could go to a target now, and what it would cost them.
    fn could_go(&self, player: u128, to: &Key) -> std::result::Result<Option<Price>, Message> {
        let view = self.view();
        let not_loaded = || Message::new("travel.not-loaded").arg(access::name(&view, to));
        let door = Self::door(&view, to);
        if matches!(door, Door::Shut) {
            return Err(not_loaded());
        }
        let from = here(&view, player).ok_or_else(not_loaded)?.world;
        let terms = access::terms(&view, &from, to, &|node| may(player, node));
        let terms = terms.map_err(|why| why.message())?;
        if let Some(limit) = terms.limit {
            // In one that is not open yet there is nobody.
            let there = match door {
                Door::Open(world) => inside(world),
                Door::Opening | Door::Shut => Vec::new(),
            };
            let name = access::name(&view, to);
            let room = self.underway();
            let room = room.has_room(player, (to, &name), limit, there, self.now());
            room.map_err(|why| why.message())?;
        }
        Ok(terms.fee)
    }

    fn check_now(&self, player: u128, found: std::result::Result<Target, Message>) {
        let asker = Sender::Player(player);
        let going = found.and_then(|target| Ok((self.could_go(player, &target.world)?, target)));
        let (fee, target) = match going {
            Ok(going) => going,
            Err(why) => return self.tell(asker, why.tone(Tone::Error)),
        };
        let name = access::name(&self.view(), &target.world);
        let Some((price, till)) = fee.zip(self.0.till.get().cloned()) else {
            return self.tell(asker, Message::new("travel.check.may").arg(name));
        };
        let me = self.clone();
        let asked = scheduler::run_on(Owner::of_entity(Uuid::from_u128(player)), 0, move |ctx| {
            let cost = till.shown(&price);
            let line = match till.check(ctx, player, &price) {
                Ok(()) => Message::new("travel.check.costs").arg(name).arg(cost),
                Err(why) => why.message(cost),
            };
            me.tell(asker, line);
            Ok(())
        });
        if let Err(error) = asked {
            trouble::note("looking at what a player has", &error);
        }
    }
}

impl Travel for Journeys {
    fn here(&self, player: u128) -> Option<Place> {
        here(&self.view(), player)
    }

    fn go(&self, trip: Trip, asker: Asker) {
        let me = self.clone();
        background(move || {
            let tally = Arc::new(Tally::new(&me, &asker, trip.who.len()));
            for (player, to) in trip.who {
                let (me, id) = (me.clone(), player.id);
                let (tally, is_unsafe) = (Arc::clone(&tally), trip.is_unsafe);
                let asker = asker.clone();
                me.clone().resolve(id, asker.sender, to, move |found| {
                    let way = Way::new(player, asker, tally);
                    match found {
                        Ok(target) => me.set_out(way, target, is_unsafe),
                        Err(why) => me.refuse(&way, why),
                    }
                });
            }
        });
    }

    fn check(&self, player: u128, to: Read) {
        let me = self.clone();
        background(move || {
            let asker = Sender::Player(player);
            let next = me.clone();
            me.resolve(player, asker, to, move |found| {
                next.check_now(player, found);
            });
        });
    }

    fn set_spawn(&self, place: Place, asker: Asker) {
        self.move_spawn(place, asker);
    }
}

fn background(work: impl FnOnce() + Send + 'static) {
    if let Err(error) = scheduler::run_async(work) {
        trouble::note("beginning a journey", &error);
    }
}

/// Where a player is.
fn here(view: &View, player: u128) -> Option<Place> {
    let at = Player::new(Uuid::from_u128(player)).position().ok()?;
    place_of(view, &at)
}

/// Whether a player has a permission.
pub fn may(player: u128, node: &str) -> bool {
    let player = Player::new(Uuid::from_u128(player));
    player.has_permission(node).unwrap_or(false)
}

/// The players in a world.
fn inside(world: World) -> Vec<u128> {
    let all = Player::positions().unwrap_or_default().into_iter();
    all.filter(|at| World(at.world) == world)
        .map(|at| at.player.to_u128())
        .collect()
}

pub const fn handle(number: WorldNumber) -> soulkit_server::sdk::WorldHandle {
    soulkit_server::sdk::WorldHandle {
        index: number.index,
        generation: number.generation,
    }
}

/// The world a place is in.
fn world_of(view: &View, at: &Location) -> Option<Key> {
    key_of(view, at.world)
}

/// What somebody is told who cannot pay.
fn unpaid(till: &Till, why: Unpaid, price: &Price) -> Message {
    why.message(till.shown(price))
}
