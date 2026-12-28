//! One player on the way.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use soulkit::command::{OnlinePlayer, Sender};
use soulkit::message::{Message, Tone};
use soulkit::place::{Footing, Search};
use soulkit::price::Price;
use soulkit_server::sdk::abi::entities::effect_flag;
use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::{Ctx, Key as Id, Location, Owner, Player, Uuid, Vec3, World, scheduler};
use soulkit_server::travel::{End, Go, Goal, Journey};
use soulkit_server::{Paid, Till, trouble};
use soulworlds_commands::Asker;
use soulworlds_core::access::{self, Number};
use soulworlds_core::destination::{Spot, Target};
use soulworlds_core::name::Key;
use soulworlds_core::outside::{self, World as Named};
use soulworlds_core::settings::{PassengerMode, Teleport};
use soulworlds_core::view::{Status, View};

use super::boxes::place;
use super::{Door, Journeys, handle, here, may, platform, riders, unpaid};
use crate::players::seek::seek_bed;

/// The server takes no faster motion, in blocks per tick on each axis.
const FASTEST: f64 = 10.0;
/// How long the picture sways each time. The journey reminds of itself every two seconds.
const SWAY_TICKS: i32 = 60;

/// Somebody who goes, and who has asked for it.
#[derive(Debug)]
pub struct Way {
    player: OnlinePlayer,
    asker: Asker,
    tally: Arc<Tally>,
    /// Whether they go through a portal, which they see for themselves.
    is_quiet: bool,
    /// Whether the platform of an End is built before, and whether what stood there drops.
    platform: Option<bool>,
    /// What a portal of a world wants besides.
    toll: Toll,
}

/// What a portal of a world wants for a way through it.
#[derive(Debug, Default)]
pub struct Toll {
    /// The portal.
    pub name: Box<str>,
    /// What it costs.
    pub price: Option<Price>,
    /// Whether everybody and everything on the same vehicle comes along. They have been asked for.
    pub is_together: bool,
    /// Whether the picture sways while it takes its time.
    pub sways: bool,
    /// What the player is told there.
    pub greeting: Option<Message>,
}

/// All who go because of one command. When the last way is over, whoever has sent several is told
/// how many are there.
#[derive(Debug)]
pub struct Tally {
    journeys: Journeys,
    asker: Asker,
    all: usize,
    there: AtomicUsize,
}

/// What a way has come to so far.
#[derive(Debug, Default)]
struct Stake {
    /// With what it was, in words.
    paid: Vec<(Paid, Message)>,
    /// Why it was stopped.
    why: Option<Message>,
    /// Whether a vehicle or riders come along.
    carries: bool,
    /// The world they came from.
    from: Option<Key>,
}

#[derive(Clone, Debug, Default)]
struct Shared(Arc<Mutex<Stake>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Stake> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stop(&self, why: Message, go: Go) {
        self.lock().why = Some(why);
        drop(go);
    }
}

/// Which places will do. `is_exact`: one is meant to the very block. `is_floating`: for somebody who
/// can fly and is not hurt.
pub fn search(set: &Teleport, is_exact: bool, is_floating: bool) -> Search {
    if is_exact && !set.check_exact {
        return Search::EXACT;
    }
    Search {
        across: set.safe_location_horizontal_search_radius,
        up_down: set.safe_location_vertical_search_radius,
        footing: if is_floating {
            Footing::Room
        } else {
            Footing::Safe
        },
    }
}

impl Toll {
    /// The portal of a world they go through.
    fn portal(&self) -> Option<&str> {
        (!self.name.is_empty()).then_some(&*self.name)
    }
}

impl Way {
    pub fn new(player: OnlinePlayer, asker: impl Into<Asker>, tally: Arc<Tally>) -> Self {
        Self {
            player,
            asker: asker.into(),
            tally,
            is_quiet: false,
            platform: None,
            toll: Toll::default(),
        }
    }

    /// They go through a portal instead of asking.
    pub const fn through_portal(mut self) -> Self {
        self.is_quiet = true;
        self
    }

    /// The same through a portal of a world.
    pub fn for_toll(mut self, toll: Toll) -> Self {
        self.toll = toll;
        self.through_portal()
    }

    /// They arrive on the platform of an End.
    pub const fn onto_platform(mut self, drops: bool) -> Self {
        self.platform = Some(drops);
        self
    }

    fn uuid(&self) -> Uuid {
        Uuid::from_u128(self.player.id)
    }

    /// Whether they have asked for it themselves.
    fn is_own(&self) -> bool {
        self.asker.sender == Sender::Player(self.player.id)
    }
}

impl Tally {
    pub fn new(journeys: &Journeys, asker: impl Into<Asker>, all: usize) -> Self {
        Self {
            journeys: journeys.clone(),
            asker: asker.into(),
            all,
            there: AtomicUsize::new(0),
        }
    }
}

impl Drop for Tally {
    fn drop(&mut self) {
        if self.all > 1 {
            let there = self.there.load(Ordering::Relaxed);
            let line = Message::new("travel.arrived.many").arg(there).arg(self.all);
            self.journeys.tell(&self.asker, line);
        }
    }
}

impl Journeys {
    /// Whoever has asked is told why somebody does not go.
    pub(super) fn refuse(&self, way: &Way, why: Message) {
        let line = if way.is_own() {
            why
        } else {
            Message::new("travel.other").arg(&*way.player.name).arg(why)
        };
        self.tell(&way.asker, line.tone(Tone::Error));
    }

    /// Looks at whether somebody may go and can pay, and sends them on their way. Never waits.
    pub(super) fn set_out(&self, mut way: Way, mut target: Target, is_unsafe: bool) {
        if let Some(last) = self.last_place(way.player.id, &target.world) {
            way.platform = None;
            target = Target::at(last);
        }
        let to = &target.world;
        if !way.is_own()
            && let Sender::Player(asker) = way.asker.sender
            && let Err(why) = access::has_access(&self.view(), to, &|node| may(asker, node))
        {
            // It is about them and not about the one who would go.
            return self.tell(&way.asker, why.message().tone(Tone::Error));
        }
        let fee = match self.could_go(way.player.id, to) {
            Ok(fee) => fee,
            Err(why) => return self.refuse(&way, why),
        };
        let prices: Vec<_> = fee.into_iter().chain(way.toll.price.clone()).collect();
        let till = self.0.till.get().filter(|_| !prices.is_empty()).cloned();
        if till.is_none() && !self.0.worlds.others().are_asked() {
            return self.begin(way, target, is_unsafe);
        }
        let me = self.clone();
        let asked = scheduler::run_on(Owner::of_entity(way.uuid()), 0, move |ctx| {
            if let Some(why) = me.refused_by_others(ctx, &way, &target.world) {
                me.refuse(&way, why);
                return Ok(());
            }
            for price in &prices {
                if let Some(till) = &till
                    && let Err(why) = till.check(ctx, way.player.id, price)
                {
                    me.refuse(&way, unpaid(till, why, price));
                    return Ok(());
                }
            }
            me.begin(way, target, is_unsafe);
            Ok(())
        });
        if let Err(error) = asked {
            trouble::note("looking at what a player has", &error);
        }
    }

    /// Why another plugin keeps somebody from going to a world, if one does.
    fn refused_by_others(&self, ctx: &Ctx<'_>, way: &Way, to: &Key) -> Option<Message> {
        let view = self.view();
        let from = here(&view, way.player.id)?.world;
        self.0.worlds.others().refuse(ctx, |number| {
            let to = Named::of(&view, to);
            let lines = outside::ask(number, "travel", Some(way.player.id), &to);
            let lines = lines.with_world("from-", &Named::of(&view, &from));
            lines.with_some("portal", way.toll.portal())
        })
    }

    /// Tells other plugins that somebody has arrived.
    fn tell_arrival(&self, way: &Way, from: Option<&Key>, to: (&Key, Vec3)) {
        let (view, others) = (self.view(), self.0.worlds.others());
        let (player, portal, (to, at)) = (way.player.id, way.toll.portal(), to);
        let from = Named::of(&view, from.unwrap_or(to));
        if others.travel.is_heard() {
            let at = (&Named::of(&view, to), [at.x, at.y, at.z]);
            let lines = outside::travelled(player, &from, at, portal);
            others.travel.tell_soon(vec![lines]);
        }
        if let Some(portal) = portal.filter(|_| others.portal.is_heard()) {
            let lines = outside::used(player, &from, portal, "destination");
            others.portal.tell_soon(vec![lines]);
        }
    }

    fn begin(&self, way: Way, target: Target, is_unsafe: bool) {
        let id = way.player.id;
        let to = target.world.clone();
        // Before the look at the door, so that the world does not go right after it.
        let hold = self.0.rests.hold(to.clone());
        let view = self.view();
        let name = access::name(&view, &to);
        let door = Self::door(&view, &to);
        let limit = here(&view, id).and_then(|here| {
            let terms = access::terms(&view, &here.world, &to, &|node| may(id, node));
            terms.ok()?.limit
        });
        let number = match door {
            Door::Shut => Err(Message::new("travel.not-loaded").arg(&*name)),
            Door::Open(world) => {
                let place = self.take_place(id, (&to, Some(world)), limit, false);
                place.map_err(|why| why.message())
            }
            Door::Opening => {
                let place = self.take_place(id, (&to, None), limit, false);
                place.map_err(|why| why.message())
            }
        };
        let number = match number {
            Ok(number) => number,
            Err(why) => return self.refuse(&way, why),
        };
        let way = Arc::new(way);
        let stake = Shared::default();
        let journey = self.journey(&way, &target, is_unsafe, &view);
        let is_opening = matches!(door, Door::Opening);
        if is_opening {
            self.tell_opening(id, &name);
        }
        let is_spawn = matches!(target.spot, Spot::Spawn { .. });
        let bed = target.bed().filter(|_| !is_unsafe);
        let (me, waits) = (self.clone(), stake.clone());
        let journey = journey.first(move |go| {
            let (rests, key) = (me.0.rests.clone(), to.clone());
            let opened = move |opened| match opened {
                Ok(()) if is_spawn => me.0.rests.await_spawn(&key, || {
                    go.on();
                }),
                Ok(()) => me.look_for_bed(&key, bed, waits, go),
                Err(why) => waits.stop(why, go),
            };
            if is_opening {
                rests.visit(to, opened);
            } else {
                opened(Ok(()));
            }
        });
        let (me, world, mine) = (self.clone(), target.world.clone(), stake.clone());
        let (platform, going) = (way.platform, Arc::clone(&way));
        let journey = journey.last(move |go| {
            let Some((there, drops)) = me.open_door(&world).zip(platform) else {
                return me.board(&going, &world, number, mine, go);
            };
            let built = platform::prepare(there, drops, move || {
                me.board(&going, &world, number, mine, go);
            });
            if let Err(error) = built {
                trouble::note("building the platform of an End", &error);
            }
        });
        let (uuid, mine) = (way.uuid(), stake.clone());
        let journey = journey.over(move |to| {
            let carries = mine.lock().carries;
            if carries {
                riders::carry(uuid, *to)
            } else {
                Player::new(uuid).move_to(to)
            }
        });
        let me = self.clone();
        let journey = journey.then(move |end| {
            drop(hold);
            me.underway().end(id, number);
            let done = std::mem::take(&mut *stake.lock());
            me.ended(&way, &target, &name, end, done);
        });
        self.0.ways.go(journey);
    }

    /// Goes on if there is nothing to look for, or the bed or anchor is there.
    fn look_for_bed(&self, world: &Key, bed: Option<[f64; 3]>, stake: Shared, go: Go) {
        let Some((world, [x, y, z])) = self.open_door(world).zip(bed) else {
            go.on();
            return;
        };
        let at = Location {
            world: world.0,
            pos: Vec3 { x, y, z },
            yaw: 0.0,
            pitch: 0.0,
        };
        seek_bed(at, move |has_bed| {
            if has_bed {
                go.on();
            } else {
                stake.stop(Message::new("travel.no-bed"), go);
            }
        });
    }

    /// A world that is open now.
    fn open_door(&self, key: &Key) -> Option<World> {
        let view = self.view();
        if let Some(Status::Leaving(number)) = view.get(key).map(|world| &world.status) {
            // It stays, since they are on the way.
            return Some(World(handle(*number)));
        }
        match Self::door(&view, key) {
            Door::Open(world) => Some(world),
            Door::Opening | Door::Shut => None,
        }
    }

    /// The journey without what happens on the way.
    fn journey(&self, way: &Way, target: &Target, is_unsafe: bool, view: &View) -> Journey {
        let set = &view.settings.teleport;
        let mode = Player::new(way.uuid()).info().map(|info| info.game_mode);
        let is_floating = matches!(mode, Ok(game_mode::CREATIVE | game_mode::SPECTATOR));
        let search = if is_unsafe {
            Search::EXACT
        } else {
            search(set, target.is_exact, is_floating)
        };
        let goal = Goal {
            world: target.world.to_string().into(),
            place: place(target),
            search,
        };
        let (texts, uuid) = (self.0.worlds.texts().cloned(), way.uuid());
        let line = Message::new("travel.slow").arg(access::name(view, &target.world));
        let sways = way.toll.sways;
        let journey = Journey::new(way.player.id, goal)
            .at_most(Duration::from_secs(set.wait_at_most.into()))
            .slow(move || {
                if sways {
                    sway(uuid);
                }
                if let Some(texts) = &texts {
                    // They have just left.
                    let _ = Player::new(uuid).action_bar(texts.text(&line, Some(uuid)));
                }
            });
        match target.spot {
            Spot::Spawn { yaw: Some(yaw) } => journey.facing(yaw),
            _ => journey,
        }
    }

    /// The last look right before the step: whether they still may, then the fee, then what they
    /// ride.
    fn board(&self, way: &Way, to: &Key, number: Number, stake: Shared, go: Go) {
        let (player, view) = (way.player.id, self.view());
        let Some(from) = here(&view, player).map(|here| here.world) else {
            return;
        };
        if matches!(Self::door(&view, to), Door::Shut) {
            let name = access::name(&view, to);
            return stake.stop(Message::new("travel.not-loaded").arg(name), go);
        }
        let terms = match access::terms(&view, &from, to, &|node| may(player, node)) {
            Ok(terms) => terms,
            Err(why) => return stake.stop(why.message(), go),
        };
        stake.lock().from = Some(from.clone());
        let is_together = way.toll.is_together;
        let mode = if is_together {
            PassengerMode::RetainAll
        } else {
            view.settings.teleport.passenger_mode
        };
        let (me, mine) = (self.clone(), stake.clone());
        // Within a world nobody has to be asked, and through a portal everybody has been.
        let keeps_players = is_together || from == *to;
        let mount = move |go: Go| {
            let leave = move |carries| {
                mine.lock().carries = carries;
                me.underway().let_go(player, number);
                if !go.on() {
                    // It has ended meanwhile, perhaps before the price was noted here.
                    let paid = std::mem::take(&mut mine.lock().paid);
                    drop(paid);
                }
            };
            if mode == PassengerMode::Server {
                return leave(false);
            }
            let uuid = Uuid::from_u128(player);
            let asked = scheduler::run_on(Owner::of_entity(uuid), 0, move |ctx| {
                leave(riders::part(ctx, uuid, mode, keeps_players)?);
                Ok(())
            });
            if let Err(error) = asked {
                trouble::note("letting a player go", &error);
            }
        };
        let mut prices = Vec::new();
        // The last one is taken first.
        if let Some(price) = way.toll.price.clone() {
            prices.push((price, format!("the portal {}", way.toll.name)));
        }
        if let Some(fee) = terms.fee {
            prices.push((fee, format!("entry to {}", access::name(&view, to))));
        }
        match self.0.till.get().cloned() {
            Some(till) => charge(&till, player, prices, stake, go, mount),
            None => mount(go),
        }
    }

    fn ended(&self, way: &Way, target: &Target, name: &str, end: End, stake: Stake) {
        let Stake {
            paid, why, from, ..
        } = stake;
        let is_shut = matches!(Self::door(&self.view(), &target.world), Door::Shut);
        let not_loaded = || Some(Message::new("travel.not-loaded").arg(name));
        let why = match end {
            End::Arrived(at) => {
                self.tell_arrival(way, from.as_ref(), (&target.world, at.pos));
                let paid = paid.into_iter().map(|(paid, what)| {
                    paid.done();
                    what
                });
                let paid = paid.collect();
                if let Some(motion) = target.thrown {
                    throw(way.uuid(), motion);
                }
                return self.arrived(way, name, paid);
            }
            End::Stopped if why.is_some() => why,
            // It went meanwhile, so nothing else is to blame.
            End::Stopped | End::NoPlace | End::Refused | End::Failed(_) if is_shut => not_loaded(),
            End::NoWorld => not_loaded(),
            End::NoPlace => Some(Message::new("travel.no-place")),
            End::TooLong => Some(Message::new("travel.too-long").arg(name)),
            End::Refused => Some(Message::new("travel.refused")),
            End::Failed(error) => {
                trouble::note("taking a player somewhere", &error);
                Some(Message::new("travel.failed").arg(error.to_string()))
            }
            _ => None,
        };
        if let Some(why) = why {
            self.refuse(way, why);
        }
    }

    fn arrived(&self, way: &Way, name: &str, paid: Vec<Message>) {
        way.tally.there.fetch_add(1, Ordering::Relaxed);
        let player = Sender::Player(way.player.id);
        let line = if way.is_own() {
            Message::new("travel.arrived").arg(name)
        } else {
            let by = match way.asker.sender {
                Sender::Player(id) => match Player::new(Uuid::from_u128(id)).name() {
                    Ok(name) => Message::text(name),
                    Err(_) => Message::new("travel.bring.somebody"),
                },
                Sender::Console => Message::new("travel.bring.console"),
                _ => Message::new("travel.bring.somebody"),
            };
            Message::new("travel.arrived.by").arg(by).arg(name)
        };
        if !way.is_quiet {
            self.tell(player, line);
        }
        if let Some(greeting) = way.toll.greeting.clone() {
            self.tell(player, greeting);
        }
        for what in paid {
            self.tell(player, Message::new("travel.paid").arg(what));
        }
        if !way.is_own() && way.tally.all == 1 {
            let line = Message::new("travel.arrived.other");
            self.tell(&way.asker, line.arg(&*way.player.name).arg(name));
        }
    }
}

/// Takes these prices from somebody, the last one first, and goes on once all are paid. If one
/// cannot be, the others go back.
fn charge(
    till: &Till,
    player: u128,
    mut prices: Vec<(Price, String)>,
    stake: Shared,
    go: Go,
    then: impl FnOnce(Go) + Send + 'static,
) {
    let Some((price, what)) = prices.pop() else {
        return then(go);
    };
    let (bank, shown) = (till.clone(), price.clone());
    till.charge(player, &price, &what, move |paid| match paid {
        Ok(paid) => {
            let what = bank.shown(&shown);
            stake.lock().paid.push((paid, what));
            charge(&bank, player, prices, stake, go, then);
        }
        Err(why) => stake.stop(unpaid(&bank, why, &shown), go),
    });
}

/// Lets the picture of a player sway until this is called again, as in a Nether portal.
fn sway(player: Uuid) {
    let asked = scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        let flags = effect_flag::HIDE_PARTICLES | effect_flag::HIDE_ICON;
        let nausea = Id::of("minecraft:nausea")?;
        ctx.entity(player).add_effect(nausea, SWAY_TICKS, 0, flags)
    });
    if let Err(error) = asked {
        trouble::note("making the picture of a player sway", &error);
    }
}

/// Throws somebody who has just arrived.
fn throw(player: Uuid, motion: [f64; 3]) {
    let [x, y, z] = motion.map(|axis| axis.clamp(-FASTEST, FASTEST));
    let asked = scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        ctx.entity(player).set_velocity(Vec3 { x, y, z })
    });
    if let Err(error) = asked {
        trouble::note("throwing a player", &error);
    }
}
