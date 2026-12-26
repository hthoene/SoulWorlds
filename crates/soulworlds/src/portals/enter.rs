//! Who enters a portal, and whether they may.

use std::time::{Duration, Instant};

use soulkit::message::{Message, Tone};
use soulkit::place::Block;
use soulkit::pos::BlockPos;
use soulkit_server::sdk::abi::entities::prop;
use soulkit_server::sdk::event::{Event as _, PlayersCarriedEvent, PlayersMovedEvent, PortalEvent};
use soulkit_server::sdk::{Ctx, Player, Uuid, Vec3, World};
use soulkit_server::travel::Land;
use soulkit_server::{trouble, worlds};
use soulworlds_commands::portal_does;
use soulworlds_core::access::node;
use soulworlds_core::outside::{self, World as Named};
use soulworlds_core::portal::{ACCESS, Portal, told};

use super::Gates;
use crate::opened::number;
use crate::travel::{may, put_beside, riders};

/// So far below somebody there may be ground without them falling anywhere.
const NEAR: i32 = 3;

/// Somebody who has entered a portal.
pub(super) struct Guest<'a> {
    pub player: u128,
    pub world: World,
    pub portal: &'a Portal,
    /// Whether they ride, and everybody with them comes along.
    pub rides: bool,
}

const fn axes(at: Vec3) -> [f64; 3] {
    [at.x, at.y, at.z]
}

impl Gates {
    /// Looks at the steps of a tick. Nearly all of them end outside every portal.
    pub fn moved(&self, ctx: &Ctx<'_>, event: &PlayersMovedEvent<'_>) {
        let world = event.world();
        let entered: Vec<_> = {
            let view = self.0.worlds.read();
            let Some(portals) = view.portals_at(number(world)) else {
                return;
            };
            let steps = event.moves().iter();
            let entered = steps.filter_map(|step| {
                let portal = portals.passed(axes(step.from), axes(step.to))?;
                Some((step.player, portal.clone()))
            });
            entered.collect()
        };
        for (player, portal) in entered {
            // A vehicle steered by its rider comes with the riders.
            self.enter(
                ctx,
                &Guest {
                    player: player.to_u128(),
                    world: World(world),
                    portal: &portal,
                    rides: false,
                },
            );
        }
    }

    /// The same for those who ride. What counts is where the lowest vehicle is.
    pub fn carried(&self, ctx: &Ctx<'_>, event: &PlayersCarriedEvent<'_>) {
        let world = event.world();
        let mut seen: Vec<u128> = Vec::new();
        let mut entered = Vec::new();
        {
            let view = self.0.worlds.read();
            let Some(portals) = view.portals_at(number(world)) else {
                return;
            };
            for step in event.moves() {
                let root = step.root.to_u128();
                if step.root.is_nil() || seen.contains(&root) {
                    continue;
                }
                seen.push(root);
                let Ok(at) = ctx.entity(step.root).location() else {
                    continue;
                };
                // The vehicle has gone as far as those on it.
                let ([x, y, z], from, to) = (axes(at.pos), step.from, step.to);
                let before = [
                    x - (to.x - from.x),
                    y - (to.y - from.y),
                    z - (to.z - from.z),
                ];
                if let Some(portal) = portals.passed(before, [x, y, z]) {
                    entered.push((step.root, portal.clone()));
                }
            }
        }
        for (root, portal) in entered {
            let Some(player) = riders(ctx, root).first().copied() else {
                continue;
            };
            let guest = Guest {
                player,
                world: World(world),
                portal: &portal,
                rides: true,
            };
            self.enter(ctx, &guest);
        }
    }

    fn enter(&self, ctx: &Ctx<'_>, guest: &Guest<'_>) {
        let (player, portal) = (guest.player, guest.portal);
        let view = self.view();
        let usage = &view.settings.portals.portal_usage;
        let cooldown = Duration::from_millis(usage.portal_cooldown.into());
        let is_told = self.own(player, |own| own.is_told);
        if is_told {
            let inside = Message::new("portal.inside").arg(&*portal.name);
            self.tell(player, inside);
            return self.tell(player, portal_does(portal));
        }
        if portal.rules.action.is_empty() {
            return;
        }
        let is_time = self.own(player, |own| {
            let now = Instant::now();
            let is_time = own
                .last
                .is_none_or(|last| now.duration_since(last) >= cooldown);
            if is_time {
                own.last = Some(now);
            }
            is_time
        });
        if !is_time {
            return;
        }
        let may = self.lets_in(ctx, guest).and_then(|()| {
            let refused = self.refused_by_others(ctx, guest);
            refused.map_or(Ok(()), |why| Err(Some(why)))
        });
        if let Err(why) = may {
            if let Some(why) = why {
                self.tell(player, why.tone(Tone::Error));
            }
            return catch(ctx, guest);
        }
        self.act(ctx, guest);
    }

    /// Whether everybody may use the portal, or what the player is told.
    fn lets_in(&self, ctx: &Ctx<'_>, guest: &Guest<'_>) -> Result<(), Option<Message>> {
        let (player, portal) = (guest.player, guest.portal);
        let view = self.view();
        let usage = &view.settings.portals.portal_usage;
        if !usage.enforce_portal_access {
            return Ok(());
        }
        let access = node(ACCESS, &portal.name);
        if !may(player, &access) {
            let name = name_of(player);
            let text = &portal.rules.no_permission_message;
            let line = told(text, "portal.no-right", &name, &portal.name);
            return Err(line.filter(|_| usage.send_no_permission_messages));
        }
        let vehicle = guest.rides.then(|| Uuid::from_u128(player));
        let others = vehicle.map(|one| crate::travel::companions(ctx, one));
        for other in others.unwrap_or_default() {
            if !may(other, &access) {
                let line = Message::new("portal.rider.may-not");
                let line = line.arg(name_of(other)).arg(&*portal.name);
                return Err(usage.send_no_permission_messages.then_some(line));
            }
        }
        Ok(())
    }

    /// Why another plugin keeps somebody from using the portal, if one does.
    fn refused_by_others(&self, ctx: &Ctx<'_>, guest: &Guest<'_>) -> Option<Message> {
        let (view, portal) = (self.view(), guest.portal);
        self.0.worlds.others().refuse(ctx, |number| {
            let world = Named::of(&view, &portal.world);
            let lines = outside::ask(number, "portal", Some(guest.player), &world);
            let lines = lines.with("portal", &portal.name);
            lines.with("action", portal.rules.action_type.word())
        })
    }

    /// Nether portals do nothing in a portal that has a use of its own, or none that shall be one.
    pub fn in_purple(&self, event: &mut PortalEvent<'_>) {
        let from = event.from();
        let view = self.0.worlds.read();
        let Some(portals) = view.portals_at(number(from.world)) else {
            return;
        };
        let leads_on = view.settings.portals.portal_usage.portals_default_to_nether;
        let mut here = portals.at(worlds::block(from.pos));
        if here.any(|portal| !leads_on || !portal.rules.action.is_empty()) {
            event.cancel();
        }
    }
}

pub(super) fn name_of(player: u128) -> String {
    let name = Player::new(Uuid::from_u128(player)).name();
    name.unwrap_or_default()
}

/// Puts somebody whom a portal does not take now beside it, if they would fall.
pub(super) fn catch(ctx: &Ctx<'_>, guest: &Guest<'_>) {
    let one = Uuid::from_u128(guest.player);
    let caught = falls(ctx, one, guest.world).and_then(|falls| {
        if !falls {
            return Ok(());
        }
        let area = guest.portal.area;
        put_beside(ctx, one, |at| area.contains(at))
    });
    if let Err(error) = caught {
        trouble::note("putting somebody beside a portal", &error);
    }
}

fn falls(ctx: &Ctx<'_>, one: Uuid, world: World) -> soulkit_server::sdk::Result<bool> {
    let being = ctx.entity(one);
    if being.vehicle()?.is_some() {
        return Ok(false);
    }
    let holds = being.get_many(&[prop::ON_GROUND, prop::PLAYER_FLYING])?;
    if holds.iter().any(|holds| holds.as_f64() == Some(1.0)) {
        return Ok(false);
    }
    let BlockPos { x, y, z } = worlds::block(being.location()?.pos);
    let land = Land::new(ctx, world);
    let mut below = (0..=NEAR).map(|down| BlockPos::new(x, y.saturating_sub(down), z));
    let holds = |at| {
        use soulkit::place::Ground as _;
        !matches!(land.block(at), Block::Open | Block::Burning)
    };
    Ok(!below.any(holds))
}
