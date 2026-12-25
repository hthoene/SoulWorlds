//! What is kept with each player: which world they are in and which one their respawn point is in,
//! told apart by identity, and what they do not carry at the moment. Where they appear who join, and come
//! back who have died, follows from it.
//!
//! ```mermaid
//! flowchart LR
//!     login["login thread: record, world, place"] --> appear["appears there"]
//!     appear --> joined["joined: record and bed settled"]
//!     died["died: a place is looked for"] --> back["comes back there"]
//! ```
//!
//! Everything is part of the player's own data, so a crash gives back a state that fits.

mod closet;
mod data;
mod dressing;
mod joining;
mod lasts;
pub mod menu;
pub mod notice;
pub mod noting;
mod outfit;
mod passing;
pub mod reach;
mod respawning;
mod saved;
mod seek;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::nbt::Compound;
use soulkit_server::sdk::{Ctx, Location, Owner, Player, Result, Uuid, World, scheduler};
use soulkit_server::trouble;
use soulworlds_core::carried::changes::Change as Noting;
use soulworlds_core::carried::{Change, LastPlace, Now, Record, settle};
use soulworlds_core::destination::Place;
use soulworlds_core::group::{Share, Wants};
use soulworlds_core::name::Key;
use soulworlds_core::view::View;
use soulworlds_core::world::Identity;

use self::closet::Closet;
use self::dressing::{Came, home};
use self::joining::Plan;
pub use self::lasts::Lasts;
use self::menu::Looking;
use self::noting::Noted;
use self::outfit::Goods;
use self::passing::Passing;
use self::reach::Gate;
use crate::opened::{About, find};
use crate::rest::{Hold, Rests};
use crate::server::key_of;
use crate::spawns::Spawns;
use crate::worlds::Worlds;

/// How long the console is not told the same thing again.
const QUIET: Duration = Duration::from_secs(600);

/// Clones share it.
#[derive(Clone)]
pub struct Players(Arc<Shared>);

struct Shared {
    worlds: Worlds,
    spawns: Spawns,
    /// Where those appear who are about to join, unless the server has it right.
    plans: Mutex<HashMap<u128, Plan>>,
    rests: Rests,
    /// The worlds of those who are about to join.
    coming: Mutex<HashMap<u128, Vec<Hold>>>,
    /// The worlds those may come back in who have died.
    dead: Mutex<HashMap<u128, Vec<Hold>>>,
    /// Where those can come back who have died.
    ready: Mutex<HashMap<u128, Location>>,
    /// What the console was told last about each setting and world.
    told: Mutex<HashMap<Box<str>, (Message, Instant)>>,
    /// The last locations of those in the game.
    lasts: Lasts,
    /// Items of those in the game that are ready to be put on.
    closets: Mutex<HashMap<u128, Closet>>,
    /// The items of the server, once somebody has needed them.
    goods: OnceLock<Goods>,
    /// Whose saved data are being changed.
    gate: Gate,
    noted: Noted,
    passing: Passing,
    looking: Looking,
}

impl Shared {
    fn newest(&self) -> u64 {
        self.noted.newest()
    }

    fn changes(&self) -> Arc<[Arc<Noting>]> {
        self.noted.all()
    }
}

impl fmt::Debug for Players {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Players")
            .field("plans", &self.0.plans)
            .finish_non_exhaustive()
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The identity of a loaded world that SoulWorlds does not know.
fn other_identity(key: &Key) -> Option<Identity> {
    About::of(find(key).ok()??).ok()?.identity()
}

/// The worlds of now.
fn now(view: &View) -> Now<'_> {
    Now {
        view,
        others: &other_identity,
    }
}

/// The respawn point of a player in the game. On the owner of the player.
pub fn respawn_point(ctx: &Ctx<'_>, player: Uuid) -> Result<Option<Place>> {
    Ok(data::point(ctx, player)?.map(data::place_of))
}

/// The respawn point in what the server has saved, unless its world is another one now.
pub fn saved_point(view: &View, saved: &Compound) -> Option<Place> {
    let mut record = data::saved_record(saved);
    let point = data::point_in(saved);
    let point = match settle(&mut record, point.as_ref(), &now(view)) {
        Change::Keep => point,
        Change::Clear => None,
        Change::Set(point) => Some(point),
    };
    point.map(data::place_of)
}

impl Players {
    /// Nobody is there yet.
    pub fn new(
        (worlds, folder): (Worlds, &Path),
        spawns: Spawns,
        rests: Rests,
        lasts: Lasts,
    ) -> Self {
        let (noted, problems) = Noted::open(folder);
        worlds.log(&problems);
        Self(Arc::new(Shared {
            worlds,
            spawns,
            plans: Mutex::default(),
            rests,
            coming: Mutex::default(),
            dead: Mutex::default(),
            ready: Mutex::default(),
            told: Mutex::default(),
            lasts,
            closets: Mutex::default(),
            goods: OnceLock::new(),
            gate: Gate::default(),
            noted,
            passing: Passing::new(folder),
            looking: Looking::default(),
        }))
    }

    fn view(&self) -> Arc<View> {
        self.0.worlds.view()
    }

    /// Somebody is in the game now. On their owner.
    pub fn joined(&self, ctx: &Ctx<'_>, player: Uuid) {
        self.0.gate.joined(player.to_u128());
        let plan = lock(&self.0.plans).remove(&player.to_u128());
        self.let_go(player);
        let (kept, was) = plan.map_or((None, None), |plan| (plan.kept, plan.was));
        self.change(ctx, player, |record, view| {
            let before = home(record, view);
            let here = ctx.entity(player).location()?.world;
            if let Some(key) = key_of(view, here) {
                let here = now(view).then(key);
                // The world may have come after all.
                if let Some(kept) = kept.filter(|kept| !kept.world.is_same(&here)) {
                    record.keep_place(&kept);
                }
                if let Some(was) = was.filter(|was| !was.world.is_same(&here)) {
                    note_last(record, view, &here.key, &was);
                }
                record.set_at(&here);
            }
            settle_point(ctx, player, record, view)?;
            let came = Came {
                to: record.at().map(|at| at.key),
                home: &before,
                modes: None,
            };
            self.dress(ctx, player, record, view, came)
        });
        self.write_down(ctx, player);
        let owes = data::record(ctx, player).is_ok_and(|(record, _)| !record.owed().is_empty());
        if owes {
            self.look_at_owed(player.to_u128());
        }
    }

    /// They are in a world again, or gone: no other one waits for them.
    pub fn let_go(&self, player: Uuid) {
        for held in [&self.0.coming, &self.0.dead] {
            let holds = lock(held).remove(&player.to_u128());
            // Not under the lock.
            drop(holds);
        }
    }

    /// Somebody has come to another world, or back into the game. On their owner.
    pub fn came(&self, ctx: &Ctx<'_>, player: Uuid, to: World) {
        self.change(ctx, player, |record, view| {
            let before = home(record, view);
            let to = key_of(view, to.0);
            if let Some(key) = &to {
                record.set_at(&now(view).then(key.clone()));
            }
            let came = Came {
                to,
                home: &before,
                modes: None,
            };
            self.dress(ctx, player, record, view, came)
        });
    }

    /// Somebody leaves the game. A plugin may have given them another respawn point without a word.
    pub fn leaves(&self, ctx: &Ctx<'_>, player: Uuid) {
        lock(&self.0.ready).remove(&player.to_u128());
        self.let_go(player);
        lock(&self.0.closets).remove(&player.to_u128());
        self.change(ctx, player, |record, view| {
            settle_point(ctx, player, record, view)?;
            Ok(None)
        });
        self.0.lasts.forget(player.to_u128());
    }

    /// Somebody gets another respawn point, or loses it. It is there once the event is over.
    pub fn moves_point(&self, player: Uuid) {
        let me = self.clone();
        me.soon(player, move |me, ctx| {
            me.change(ctx, player, |record, view| {
                settle_point(ctx, player, record, view)?;
                Ok(None)
            });
        });
    }

    /// A world is there now: whoever has a respawn point in it gets it back, and whoever has one in
    /// another world of this name loses it.
    pub fn opened(&self, world: World) {
        let Some(key) = key_of(&self.view(), world.0) else {
            return;
        };
        for player in Player::online().unwrap_or_default() {
            let key = key.clone();
            self.soon(player.uuid(), move |me, ctx| {
                me.change(ctx, player.uuid(), |record, view| {
                    let is_here = now(view).then(key);
                    let mut beds = record.bed().into_iter().chain(record.kept_beds());
                    // Reading the point takes a hundred times as long as this.
                    let is_meant =
                        beds.any(|bed| bed.world.key == is_here.key || bed.world.is_same(&is_here));
                    drop(beds);
                    if is_meant {
                        settle_point(ctx, player.uuid(), record, view)?;
                    }
                    Ok(None)
                });
            });
        }
    }

    fn soon(&self, player: Uuid, what: impl FnOnce(&Self, &Ctx<'_>) + Send + 'static) {
        let me = self.clone();
        let asked = scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
            what(&me, ctx);
            Ok(())
        });
        if let Err(why) = asked {
            trouble::note("looking at the record of a player", &why);
        }
    }

    /// Changes the record of a player in the game. On their owner. `edit` answers the record as it has
    /// noted it itself, if it has.
    fn change(
        &self,
        ctx: &Ctx<'_>,
        player: Uuid,
        edit: impl FnOnce(&mut Record, &View) -> Result<Option<Record>>,
    ) {
        let changed = data::record(ctx, player).and_then(|(before, damaged)| {
            if let Some(aside) = &damaged {
                let name = Player::new(player).name().unwrap_or_default();
                let line = Message::new("players.damaged").arg(Message::text(name));
                let line = line.arg(Message::text(aside.clone()));
                self.0.worlds.tell(Sender::Console, line);
            }
            let mut record = before.clone();
            let view = self.view();
            let noted = edit(&mut record, &view)?;
            let is_noted = noted.is_some();
            if record != noted.unwrap_or(before) || damaged.is_some() && !is_noted {
                data::put_record(ctx, player, &record)?;
            }
            self.0.lasts.follow(&view, player.to_u128(), &record);
            Ok(())
        });
        if let Err(why) = changed {
            trouble::note("the record of a player", &why);
        }
    }

    /// Tells the console, unless it has heard that a moment ago.
    fn warn(&self, about: &str, what: Message) {
        let (mut told, now) = (lock(&self.0.told), Instant::now());
        told.retain(|_, (_, since)| now.duration_since(*since) < QUIET);
        let last = told.insert(about.into(), (what.clone(), now));
        drop(told);
        if last.is_none_or(|(last, _)| last != what) {
            self.0.worlds.tell(Sender::Console, what);
        }
    }

    /// What the record of a player in the game says, for a trial.
    #[cfg(feature = "trial")]
    pub fn describe(ctx: &Ctx<'_>, player: Uuid) -> Result<String> {
        use soulworlds_core::carried::Form;
        use soulworlds_core::group::{Owner, Whose};

        let (record, _) = data::record(ctx, player)?;
        let world = |world: soulworlds_core::carried::Then| {
            let identity = world.identity.map_or(0, |identity| identity.0);
            format!("{}={identity:032x}", world.key.short())
        };
        let beds: Vec<_> = record.kept_beds().map(|bed| world(bed.world)).collect();
        let places = record.places().map(|place| {
            let [x, y, z] = place.at;
            format!("{}@{x:.1},{y:.1},{z:.1}", world(place.world))
        });
        let places: Vec<_> = places.collect();
        let whose = |whose: &Whose| {
            let owner = match whose.owner {
                Owner::World(identity) => format!("{:032x}", identity.0),
                Owner::Group(number) => format!("group-{number:016x}"),
            };
            whose
                .mode
                .map_or(owner.clone(), |mode| format!("{owner}/{}", mode.0))
        };
        let wears = record.wears();
        let wears = wears
            .iter()
            .map(|(own, shares)| format!("{}:{}", whose(own), shares.names().join("+")));
        let wears: Vec<_> = wears.collect();
        let sets = record
            .sets()
            .map(|set| format!("{}:{}", whose(&set.whose), set.shares().names().join("+")));
        let sets: Vec<_> = sets.collect();
        let mut stored = std::collections::BTreeMap::new();
        for item in record.stored_items() {
            let name = match &item.form {
                Form::Plain(name) => name.to_string(),
                Form::Whole(form) => {
                    let form = Compound::from_bytes(form)?;
                    let id = form.get("id").and_then(|id| id.as_str());
                    id.unwrap_or_default().to_owned()
                }
            };
            *stored.entry(name).or_insert(0) += item.count;
        }
        Ok(format!(
            "at {} bed {} beds {beds:?} places {places:?} wears {wears:?} sets {sets:?} stored {stored:?} \
             bytes {}",
            record.at().map_or_else(|| "none".into(), world),
            record
                .bed()
                .map_or_else(|| "none".into(), |bed| world(bed.world)),
            record.to_bytes().len(),
        ))
    }
}

/// Notes where somebody was who left the game in one world and appears in another one.
fn note_last(record: &mut Record, view: &View, here: &Key, was: &LastPlace) {
    let now = now(view);
    let owner = |wants: &Wants| wants.owner(Share::LastLocation);
    let own = owner(&now.wants_then(&was.world));
    if let Some(own) = own.filter(|own| owner(&now.wants(here)) != Some(*own)) {
        record.set_last_location(own, Some(was));
    }
}

/// Makes record and respawn point fit the worlds of now.
fn settle_point(ctx: &Ctx<'_>, player: Uuid, record: &mut Record, view: &View) -> Result<()> {
    let point = data::point(ctx, player)?;
    match settle(record, point.as_ref(), &now(view)) {
        Change::Keep => Ok(()),
        Change::Clear => data::put_point(ctx, player, None),
        Change::Set(point) => data::put_point(ctx, player, Some(&point)),
    }
}
