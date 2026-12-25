//! Teleports of the game and of other plugins into another world: `teleport.teleport-intercept`.

use std::time::{Duration, Instant};

use soulkit::command::{OnlinePlayer, Sender};
use soulkit::message::Tone;
use soulkit_server::sdk::abi::events::teleport_cause;
use soulkit_server::sdk::event::{Event as _, PlayerTeleportEvent};
use soulkit_server::sdk::{Ctx, Player, World};
use soulworlds_core::access;
use soulworlds_core::destination::{Place, Target};
use soulworlds_core::link::{self, Portal};
use soulworlds_core::name::Key;
use soulworlds_core::world::Environment;
use std::sync::{Arc, PoisonError};

use super::portals::leave_beside;
use super::way::{Tally, Way};
use super::{Journeys, may, world_of};

/// Whoever stands in a portal is told why it does nothing so often.
const AGAIN: Duration = Duration::from_secs(3);

impl Journeys {
    /// Looks at somebody whom others send to another world.
    pub fn sent_by_others(&self, ctx: &Ctx<'_>, event: &mut PlayerTeleportEvent<'_>) {
        self.look_at(event);
        if event.is_cancelled() && event.cause() == teleport_cause::END_PORTAL {
            leave_beside(ctx, event.player());
        }
    }

    fn look_at(&self, event: &mut PlayerTeleportEvent<'_>) {
        let (from, to) = (event.from(), event.to());
        if World(from.world) == World(to.world) {
            return;
        }
        let view = self.view();
        let (Some(from), Some(key)) = (world_of(&view, &from), world_of(&view, &to)) else {
            return;
        };
        let player = event.player().to_u128();
        if self.underway().is_let(player, &key) {
            return;
        }
        let cause = event.cause();
        // Whoever leaves the End comes back as after dying, and that is free.
        let is_end =
            |world: &soulworlds_core::view::World| world.entry.environment == Environment::End;
        if cause == teleport_cause::END_PORTAL && view.get(&from).is_some_and(is_end) {
            return;
        }
        let is_portal = matches!(
            cause,
            teleport_cause::NETHER_PORTAL | teleport_cause::END_PORTAL
        );
        if let Some(last) = self.last_place(player, &key) {
            event.set_cancelled(true);
            return self.go_and_pay(player, last, is_portal);
        }
        let is_linked = cause == teleport_cause::NETHER_PORTAL
            && view.has_links
            && view.get(&from).is_some_and(|from| {
                let way = link::way(&view, &from.entry, Portal::Nether);
                matches!(way, link::Way::To(to) if to.entry.key == key)
            });
        if !is_linked && !view.settings.teleport.teleport_intercept {
            return;
        }
        let why = match access::terms(&view, &from, &key, &|node| may(player, node)) {
            Ok(terms) if terms.fee.is_some() => {
                event.set_cancelled(true);
                let [x, y, z] = [to.pos.x, to.pos.y, to.pos.z];
                let place = Place {
                    world: key,
                    at: [x, y, z],
                    pitch: to.pitch,
                    yaw: to.yaw,
                };
                return self.go_and_pay(player, place, is_portal);
            }
            Ok(terms) if terms.limit.is_some() => {
                let sent =
                    self.take_place(player, (&key, Some(World(to.world))), terms.limit, true);
                match sent {
                    Ok(_) => return,
                    Err(why) => why.message(),
                }
            }
            Ok(_) => return,
            Err(why) => why.message(),
        };
        event.set_cancelled(true);
        if !is_portal || self.is_first_refusal(player) {
            self.tell(Sender::Player(player), why.tone(Tone::Error));
        }
    }

    /// Nobody can pay within the event, so they go to the same place as a journey of ours.
    fn go_and_pay(&self, player: u128, place: Place, is_portal: bool) {
        // They stand in the portal while the journey is on its way, and each tick asks again.
        if is_portal && (self.is_coming(player, &place.world) || !self.is_first_refusal(player)) {
            return;
        }
        let Ok(name) = Player::new(soulkit_server::sdk::Uuid::from_u128(player)).name() else {
            return;
        };
        let asker = Sender::Player(player);
        let who = OnlinePlayer { id: player, name };
        let mut way = Way::new(who, asker, Arc::new(Tally::new(self, asker, 1)));
        if is_portal {
            way = way.through_portal();
        }
        self.set_out(way, Target::at(place), true);
    }

    fn is_coming(&self, player: u128, to: &Key) -> bool {
        self.underway().is_coming(player, to)
    }

    /// Whether somebody was not refused a moment ago. Notes that they are now.
    fn is_first_refusal(&self, player: u128) -> bool {
        let refused = self.0.refused.lock();
        let mut refused = refused.unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        refused.retain(|_, last| now.duration_since(*last) < AGAIN);
        let is_first = !refused.contains_key(&player);
        if is_first {
            refused.insert(player, now);
        }
        is_first
    }
}
