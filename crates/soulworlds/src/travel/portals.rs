//! Nether and End portals of linked worlds.
//!
//! The server itself takes everybody through once it knows where to: it looks for the portal on the
//! other side, and builds one, without a tick that waits. Whoever has to pay, and whoever comes out
//! at a spawn or a bed, goes as a journey like after a command.
//!
//! ```mermaid
//! flowchart LR
//!     portal["in a portal"] --> way["where does it lead"] --> may["may they, can they pay"]
//!     may --> server["the server takes them"]
//!     may --> journey["journey: pay, spawn, bed"]
//!     may --> stays["refused, or the world opens"]
//! ```
//!
//! Whoever an End portal does not take at once is put on safe ground beside it: see
//! [`beside`](super::beside).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulkit::command::{OnlinePlayer, Sender};
use soulkit::message::{Message, Tone};
use soulkit::price::Price;
use soulkit_server::sdk::abi::events::portal_kind;
use soulkit_server::sdk::event::{Event as _, PortalEvent};
use soulkit_server::sdk::{
    BlockPos, BlockState, Ctx, Error, Location, Owner, Player, Uuid, Vec3, World, WorldHandle,
    scheduler,
};
use soulkit_server::worlds;
use soulkit_server::{Till, trouble};
use soulworlds_core::access::{self, Refusal};
use soulworlds_core::destination::{Place, Target, own_respawn};
use soulworlds_core::link::{self, Portal, Way as Leads};
use soulworlds_core::name::Key;
use soulworlds_core::view::{Status, View, WorldNumber};
use soulworlds_core::world::{Entry, Environment};

use super::beside::{met, put_beside};
use super::way::{Tally, Way};
use super::{Door, Journeys, background, handle, may, platform, unpaid};
use crate::opened::number;

/// How fast somebody is pushed out of a portal, in blocks per tick.
const PUSH: f64 = 0.6;
/// Until somebody who was sent to a platform is there, or is not coming.
const ARRIVING: Duration = Duration::from_secs(60);

/// What portals have to remember.
#[derive(Debug, Default)]
pub struct Portals {
    /// Who is on the way to the platform of an End.
    bound: Mutex<HashMap<u128, Instant>>,
    /// Where one appears in the worlds that End portals lead to: things cannot wait for the answer.
    spawns: Mutex<HashMap<WorldNumber, Location>>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The world somebody goes to through a portal.
struct Beyond<'a> {
    portal: Portal,
    from: &'a Entry,
    to: &'a Entry,
    world: World,
}

impl Journeys {
    /// Looks at somebody or something that has been in a portal long enough.
    pub fn through_portal(&self, ctx: &Ctx<'_>, event: &mut PortalEvent<'_>) {
        let portal = match event.portal() {
            portal_kind::NETHER => Portal::Nether,
            portal_kind::END => Portal::End,
            _ => return,
        };
        self.lead(ctx, event, portal);
        if portal == Portal::End && event.is_cancelled() {
            let one = event.entity();
            // Things that no portal takes fall through as if it were not there.
            let is_taken = self.view().settings.netherportals.teleport_entities;
            if is_taken || Player::new(one).position().is_ok() || !riders(ctx, one).is_empty() {
                leave_beside(ctx, one);
            }
        }
    }

    fn lead(&self, ctx: &Ctx<'_>, event: &mut PortalEvent<'_>, portal: Portal) {
        let view = self.view();
        let Some(from) = view.at(number(event.from().world)) else {
            return;
        };
        let from = &*from.entry;
        let way = link::way(&view, from, portal);
        if matches!(way, Leads::Usual) {
            return;
        }
        let one = event.entity();
        let is_player = Player::new(one).position().is_ok();
        let set = &view.settings.netherportals;
        if !is_player && !set.teleport_entities {
            return event.set_cancelled(true);
        }
        let to = match way {
            Leads::To(to) => &*to.entry,
            Leads::Off | Leads::Nowhere | Leads::Usual => {
                event.set_cancelled(true);
                let (is_told, why) = if matches!(way, Leads::Off) {
                    (set.send_disabled_portal_message, "link.portal.off")
                } else {
                    (set.send_no_destination_message, "link.portal.nowhere")
                };
                if is_player {
                    self.turn_away(ctx, one, portal, is_told.then(|| Message::new(why)));
                }
                return;
            }
        };
        let world = match Self::door(&view, &to.key) {
            Door::Open(world) => world,
            Door::Opening => {
                event.set_cancelled(true);
                if portal == Portal::Nether {
                    return self.wait_for(one, is_player, &to.key, &to.name, None);
                }
                if !is_player {
                    return self.wait_for(one, false, &to.key, &to.name, Some(event.from()));
                }
                // Beside the portal they are not asked again, but a journey waits for the world.
                return match self.may_pass(ctx, one.to_u128(), &to.key) {
                    Ok(_) => self.leave_through(&view, one, from, to),
                    Err(why) => self.refuse_at_portal(one.to_u128(), why),
                };
            }
            Door::Shut => {
                event.set_cancelled(true);
                let why = Message::new("travel.not-loaded").arg(&*to.name);
                if is_player {
                    self.turn_away(ctx, one, portal, Some(why));
                } else {
                    self.tell_riders(ctx, one, &why);
                }
                return;
            }
        };
        let beyond = Beyond {
            portal,
            from,
            to,
            world,
        };
        if is_player {
            self.player_through(ctx, event, &view, &beyond);
        } else {
            self.thing_through(ctx, event, &view, &beyond);
        }
    }

    fn player_through(
        &self,
        ctx: &Ctx<'_>,
        event: &mut PortalEvent<'_>,
        view: &View,
        beyond: &Beyond<'_>,
    ) {
        let (one, id) = (event.entity(), event.entity().to_u128());
        let price = match self.may_pass(ctx, id, &beyond.to.key) {
            Ok(price) => price,
            Err(why) => {
                event.set_cancelled(true);
                return self.turn_away(ctx, one, beyond.portal, Some(why));
            }
        };
        if beyond.portal == Portal::Nether {
            // Who has to pay does so once the way out is found, and only then a place is taken.
            return beyond.lead_out(event, view);
        }
        let is_end = beyond.to.environment == Environment::End;
        if is_end && price.is_none() {
            return match self.take_seat(view, id, beyond) {
                Ok(()) => self.lead_to_platform(event, beyond, platform::FOOT),
                Err(why) => {
                    event.set_cancelled(true);
                    self.turn_away(ctx, one, beyond.portal, Some(why.message()));
                }
            };
        }
        event.set_cancelled(true);
        self.leave_through(view, one, beyond.from, beyond.to);
    }

    /// Whether a player may go to a world and can pay, and what they will pay. On their owner.
    fn may_pass(&self, ctx: &Ctx<'_>, player: u128, to: &Key) -> Result<Option<Price>, Message> {
        let price = self.could_go(player, to)?;
        if let Some((price, till)) = price.as_ref().zip(self.0.till.get()) {
            let can = Till::check(till, ctx, player, price);
            can.map_err(|why| unpaid(till, why, price))?;
        }
        Ok(price)
    }

    /// Takes the place of a player whom the server takes over without asking again.
    fn take_seat(&self, view: &View, player: u128, beyond: &Beyond<'_>) -> Result<(), Refusal> {
        let to = &beyond.to.key;
        let terms = access::terms(view, &beyond.from.key, to, &|node| may(player, node))?;
        if terms.limit.is_some() {
            self.take_place(player, (to, Some(beyond.world)), terms.limit, true)?;
        }
        Ok(())
    }

    /// Something that is no player goes through, perhaps with players on it.
    fn thing_through(
        &self,
        ctx: &Ctx<'_>,
        event: &mut PortalEvent<'_>,
        view: &View,
        beyond: &Beyond<'_>,
    ) {
        let one = event.entity();
        for rider in riders(ctx, one) {
            let name = &*beyond.to.name;
            let why = match self.could_go(rider, &beyond.to.key) {
                Ok(None) => match self.take_seat(view, rider, beyond) {
                    Ok(()) => continue,
                    Err(why) => why.message(),
                },
                // Nobody can pay for somebody who is taken along.
                Ok(Some(_)) => Message::new("link.rider.pays").arg(name),
                Err(why) => why,
            };
            event.set_cancelled(true);
            return self.refuse_at_portal(rider, why);
        }
        if beyond.portal == Portal::Nether {
            return beyond.lead_out(event, view);
        }
        if beyond.to.environment == Environment::End {
            return self.lead_to_platform(event, beyond, platform::ABOVE);
        }
        let spawn = lock(&self.0.portals.spawns)
            .get(&number(beyond.world.0))
            .copied();
        // It may have moved since.
        self.look_up_spawn(beyond.world, spawn.is_none().then(|| (one, event.from())));
        match spawn {
            Some(spawn) => event.set_to(spawn),
            None => event.set_cancelled(true),
        }
    }

    fn lead_to_platform(&self, event: &mut PortalEvent<'_>, beyond: &Beyond<'_>, pos: Vec3) {
        let now = Instant::now();
        let mut bound = lock(&self.0.portals.bound);
        bound.retain(|_, since| now.duration_since(*since) < ARRIVING);
        bound.insert(event.entity().to_u128(), now);
        event.set_to(Location {
            world: beyond.world.0,
            pos,
            ..event.to()
        });
    }

    /// Builds the platform for somebody who has just come to an End through a linked portal.
    pub fn comes_out(&self, ctx: &Ctx<'_>, one: Uuid, world: World) {
        if lock(&self.0.portals.bound).remove(&one.to_u128()).is_none() {
            return;
        }
        let view = self.view();
        let is_end =
            |world: &soulworlds_core::view::World| world.entry.environment == Environment::End;
        // Another plugin may have sent them elsewhere.
        if view.at(number(world.0)).is_some_and(is_end) {
            let drops = view.settings.netherportals.end_platform_drop_blocks;
            if let Err(error) = platform::build(ctx, world, drops) {
                trouble::note("building the platform of an End", &error);
            }
        }
    }

    /// Goes to the platform, the bed or the spawn of the linked world as a journey.
    fn leave_through(&self, view: &View, one: Uuid, from: &Entry, beyond: &Entry) {
        let (id, to) = (one.to_u128(), beyond.key.clone());
        if self.underway().is_coming(id, &to) {
            return;
        }
        let Ok(name) = Player::new(one).name() else {
            return;
        };
        let asker = Sender::Player(id);
        let tally = Arc::new(Tally::new(self, asker, 1));
        let way = Way::new(OnlinePlayer { id, name }, asker, tally).through_portal();
        if beyond.environment == Environment::End {
            let pos = platform::FOOT;
            let place = Place {
                world: to,
                at: [pos.x, pos.y, pos.z],
                pitch: 0.0,
                yaw: 90.0,
            };
            let way = way.onto_platform(view.settings.netherportals.end_platform_drop_blocks);
            return self.set_out(way, Target::at(place), true);
        }
        let spawn = Target::spawn(to.clone(), None);
        if from.environment != Environment::End {
            return self.set_out(way, spawn, false);
        }
        let nether = match link::leads(view, beyond, Portal::Nether) {
            Leads::To(nether) => Some(nether.entry.key.clone()),
            _ => None,
        };
        let me = self.clone();
        background(move || {
            let next = me.clone();
            me.resolve(id, asker, own_respawn(), move |found| {
                let is_there =
                    |target: &Target| target.world == to || Some(&target.world) == nether.as_ref();
                let target = found.ok().filter(is_there);
                next.set_out(way, target.unwrap_or(spawn), false);
            });
        });
    }

    /// Lets somebody or something try again once it is decided whether the world opens.
    /// `back` is where they were in the portal if they wait beside it.
    fn wait_for(&self, one: Uuid, is_player: bool, to: &Key, name: &str, back: Option<Location>) {
        let closed = Message::new("travel.not-loaded").arg(name);
        let me = self.clone();
        self.0.worlds.when_settled(to.clone(), move |is_open| {
            if is_open {
                try_again(one, back);
            } else if is_player {
                me.refuse_at_portal(one.to_u128(), closed);
            }
        });
    }

    /// A player stays, is told why, and is pushed out of a Nether portal.
    fn turn_away(&self, ctx: &Ctx<'_>, one: Uuid, portal: Portal, why: Option<Message>) {
        if portal == Portal::Nether
            && self.view().settings.netherportals.bounceback
            && let Err(error) = push_out(ctx, one)
        {
            trouble::note("pushing a player out of a portal", &error);
        }
        if let Some(why) = why {
            self.refuse_at_portal(one.to_u128(), why);
        }
    }

    fn tell_riders(&self, ctx: &Ctx<'_>, one: Uuid, why: &Message) {
        for rider in riders(ctx, one) {
            self.refuse_at_portal(rider, why.clone());
        }
    }

    fn refuse_at_portal(&self, player: u128, why: Message) {
        // The server asks once per visit, so nobody hears it over and over.
        self.tell(Sender::Player(player), why.tone(Tone::Error));
    }

    /// Asks for the spawns of the worlds things can come to through End portals.
    pub(super) fn look_up_spawns(&self, view: &View) {
        if !view.has_links {
            return;
        }
        for from in view.worlds().iter().filter(|world| world.is_open()) {
            if let Leads::To(to) = link::way(view, &from.entry, Portal::End)
                && to.entry.environment != Environment::End
                && let Status::Open(there) = to.status
                && !lock(&self.0.portals.spawns).contains_key(&there)
            {
                self.look_up_spawn(World(handle(there)), None);
            }
        }
    }

    /// Asks a world for its spawn. Only there it is known. `waiting` tries again then, from
    /// where it was in the portal.
    fn look_up_spawn(&self, world: World, waiting: Option<(Uuid, Location)>) {
        let me = self.clone();
        let asked = scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
            let spawn = ctx.world(world.0).spawn_point()?;
            let view = me.view();
            let mut spawns = lock(&me.0.portals.spawns);
            spawns.retain(|there, _| view.at(*there).is_some());
            spawns.insert(number(world.0), spawn);
            drop(spawns);
            if let Some((one, back)) = waiting {
                try_again(one, Some(back));
            }
            Ok(())
        });
        if let Err(error) = asked {
            trouble::note("asking a world for its spawn", &error);
        }
    }
}

impl Beyond<'_> {
    /// Lets the server look for the way out around the place that belongs to this one.
    fn lead_out(&self, event: &mut PortalEvent<'_>, view: &View) {
        let Vec3 { x, y, z } = event.from().pos;
        let [x, y, z] = link::beyond(self.from, self.to, [x, y, z]);
        event.set_to(Location {
            world: self.world.0,
            pos: Vec3 { x, y, z },
            ..event.to()
        });
        event.set_search_radius(i32::try_from(link::reach(view, self.to)).unwrap_or(i32::MAX));
    }
}

/// The server asks once per visit; from now on it does so again. Whoever waits beside the portal is
/// put back into it.
fn try_again(one: Uuid, back: Option<Location>) {
    let asked = scheduler::run_on(Owner::of_entity(one), 0, move |ctx| {
        let one = ctx.entity(one);
        if let Some(mut back) = back {
            if World(one.location()?.world) != World(back.world) {
                return Ok(());
            }
            let portal = met(back.pos, is_end_portal(ctx, back.world)?);
            back.pos.y = portal.map_or(back.pos.y, |y| back.pos.y.max(y.into()));
            one.teleport(&back)?;
        }
        one.set_portal_cooldown(0)
    });
    if let Err(error) = asked {
        trouble::note("letting somebody try a portal again", &error);
    }
}

/// Puts whoever an End portal does not take now beside it.
pub(super) fn leave_beside(ctx: &Ctx<'_>, one: Uuid) {
    let at = ctx.entity(one).location();
    let put = at.and_then(|at| put_beside(ctx, one, is_end_portal(ctx, at.world)?));
    if let Err(error) = put {
        trouble::note("putting somebody beside a portal", &error);
    }
}

/// Knows the blocks of End portals in a world, on its owner.
fn is_end_portal<'a>(
    ctx: &'a Ctx<'a>,
    world: WorldHandle,
) -> Result<impl Fn(soulkit::pos::BlockPos) -> bool + 'a, Error> {
    let portal = BlockState::parse("minecraft:end_portal")?;
    let level = ctx.world(world);
    Ok(move |pos| {
        let block = level.block(worlds::sdk_block(pos));
        block.is_ok_and(|block| block == portal)
    })
}

/// The players that something carries.
pub fn riders(ctx: &Ctx<'_>, vehicle: Uuid) -> Vec<u128> {
    let (mut open, mut players) = (vec![vehicle], Vec::new());
    while let Some(one) = open.pop() {
        for rider in ctx.entity(one).passengers().unwrap_or_default() {
            if Player::new(rider).position().is_ok() {
                players.push(rider.to_u128());
            }
            open.push(rider);
        }
    }
    players
}

/// Pushes a player back to where they have come from: against their look, and across the portal.
fn push_out(ctx: &Ctx<'_>, player: Uuid) -> soulkit_server::sdk::Result<()> {
    let one = ctx.entity(player);
    let at = one.location()?;
    let block = worlds::block(at.pos);
    let block = BlockPos {
        x: block.x,
        y: block.y,
        z: block.z,
    };
    let state = ctx.world(at.world).block(block)?;
    let state = state.text()?;
    let yaw = f64::from(at.yaw).to_radians();
    let (x, z) = (yaw.sin(), -yaw.cos());
    let (x, z) = if state.contains("axis=x") {
        (0.0, PUSH.copysign(z))
    } else if state.contains("axis=z") {
        (PUSH.copysign(x), 0.0)
    } else {
        (x * PUSH, z * PUSH)
    };
    one.set_velocity(Vec3 { x, y: 0.2, z })
}
