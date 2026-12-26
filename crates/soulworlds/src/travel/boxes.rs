//! Journeys through portals of worlds: whoever enters one goes as after a command, only that the
//! portal may cost something and that a whole vehicle can come along.

use std::sync::Arc;
use std::time::Duration;

use soulkit::command::{OnlinePlayer, Sender};
use soulkit::message::{Message, Tone};
use soulkit::place::{Footing, Search};
use soulkit::price::Price;
use soulkit_server::sdk::{Ctx, Uuid, World};
use soulkit_server::travel::{self, End, Goal, Journey};
use soulkit_server::trouble;
use soulworlds_core::access;
use soulworlds_core::destination::{Read, Spot, Target};

use super::way::{Tally, Way};
use super::{Door, Journeys, Toll, background, here, may, unpaid};

/// Who else is on the vehicle, and how the place is chosen.
#[derive(Debug, Default)]
pub struct Seats {
    pub others: Vec<u128>,
    pub is_unsafe: bool,
}

impl Journeys {
    /// Takes a player through a portal, with everybody on the same vehicle.
    pub fn through_box(&self, who: OnlinePlayer, to: Read, toll: Toll, seats: Seats) {
        let me = self.clone();
        background(move || {
            let (id, asker) = (who.id, Sender::Player(who.id));
            let way = Way::new(who, asker, Arc::new(Tally::new(&me, asker, 1))).for_toll(toll);
            let next = me.clone();
            me.resolve(id, asker, to, move |found| {
                let target = found.and_then(|target| {
                    next.take_seats(&seats.others, &target)?;
                    Ok(target)
                });
                match target {
                    Ok(target) => next.set_out(way, target, seats.is_unsafe),
                    Err(why) => next.refuse(&way, why),
                }
            });
        });
    }

    /// Takes the places of those who come along, or says why one of them cannot.
    fn take_seats(&self, others: &[u128], target: &Target) -> Result<(), Message> {
        let view = self.view();
        let to = &target.world;
        for other in others {
            let Some(from) = here(&view, *other) else {
                continue;
            };
            if from.world == *to {
                continue;
            }
            let terms = access::terms(&view, &from.world, to, &|node| may(*other, node));
            let terms = terms.map_err(|why| why.message())?;
            if terms.fee.is_some() {
                return Err(Message::new("link.rider.pays").arg(access::name(&view, to)));
            }
            let world = match Self::door(&view, to) {
                Door::Open(world) => Some(world),
                Door::Opening | Door::Shut => None,
            };
            let place = self.take_place(*other, (to, world), terms.limit, true);
            place.map_err(|why| why.message())?;
        }
        Ok(())
    }

    /// Takes a price from a player for something that `act` then does. If that fails, they get it
    /// back. On their owner.
    pub fn pay(
        &self,
        ctx: &Ctx<'_>,
        player: u128,
        price: &Price,
        portal: &str,
        act: impl FnOnce() -> bool + Send + 'static,
    ) {
        let me = self.clone();
        let refuse = move |why: Message| me.tell(Sender::Player(player), why.tone(Tone::Error));
        let Some(till) = self.0.till.get().cloned() else {
            return;
        };
        if let Err(why) = till.check(ctx, player, price) {
            return refuse(unpaid(&till, why, price));
        }
        let (me, bank, shown) = (self.clone(), till.clone(), price.clone());
        let what = format!("the portal {portal}");
        till.charge(player, price, &what, move |paid| match paid {
            Ok(paid) => {
                if act() {
                    paid.done();
                    let line = Message::new("travel.paid").arg(bank.shown(&shown));
                    me.tell(Sender::Player(player), line);
                }
            }
            Err(why) => refuse(unpaid(&bank, why, &shown)),
        });
    }

    /// Takes a being, or a vehicle with what is on it, through a portal, if the world behind it is
    /// loaded. Nobody asks it for rights or money.
    pub fn lead_being(
        &self,
        (from, one): (World, Uuid),
        to: Read,
        is_unsafe: bool,
        there: impl FnOnce() + Send + 'static,
    ) {
        let me = self.clone();
        background(move || {
            let id = one.to_u128();
            let next = me.clone();
            me.resolve(id, Sender::Console, to, move |found| {
                // What a player would be told is nothing to a being.
                if let Ok(target) = found {
                    next.send_being((from, one), &target, is_unsafe, there);
                }
            });
        });
    }

    fn send_being(
        &self,
        (from, one): (World, Uuid),
        target: &Target,
        is_unsafe: bool,
        there: impl FnOnce() + Send + 'static,
    ) {
        let view = self.view();
        if !matches!(Self::door(&view, &target.world), Door::Open(_)) {
            return;
        }
        let set = &view.settings.teleport;
        let search = if is_unsafe || (target.is_exact && !set.check_exact) {
            Search::EXACT
        } else {
            Search {
                across: set.safe_location_horizontal_search_radius,
                up_down: set.safe_location_vertical_search_radius,
                footing: Footing::Safe,
            }
        };
        let goal = Goal {
            world: target.world.to_string().into(),
            place: place(target),
            search,
        };
        let (rests, to) = (self.0.rests.clone(), target.world.clone());
        let journey = Journey::new(one.to_u128(), goal)
            .at_most(Duration::from_secs(set.wait_at_most.into()))
            .first(move |go| {
                rests.await_spawn(&to, || {
                    go.on();
                });
            })
            .over(move |to| super::riders::carry_from(from, one, *to))
            .then(move |end| match end {
                End::Arrived(_) => there(),
                End::Failed(error) => trouble::note("taking a being through a portal", &error),
                _ => {}
            });
        self.0.ways.go(journey);
    }
}

/// Where a journey to a target goes.
pub(super) const fn place(target: &Target) -> travel::Place {
    match target.spot {
        Spot::Spawn { .. } => travel::Place::Spawn,
        Spot::At {
            at: [x, y, z],
            pitch,
            yaw,
        } => travel::Place::At {
            x,
            y: Some(y),
            z,
            yaw,
            pitch,
        },
    }
}
