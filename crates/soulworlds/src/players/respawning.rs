//! Where somebody comes back who has died. The place is looked for when they die, because nothing
//! waits once they ask for it.

use soulkit_server::sdk::abi::events::respawn_reason;
use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::event::RespawnLocationEvent;
use soulkit_server::sdk::{Ctx, Location, Player, Result, Uuid, Vec3, World};
use soulkit_server::{trouble, worlds};
use soulworlds_core::respawn::{Answer, Found, decide, spread, world_after};
use soulworlds_core::world::Environment;

use super::seek::seek;
use super::{Players, data, lock, now};
use crate::opened::{number, open};
use crate::server::key_of;
use crate::travel::search;
use crate::works::Works;

impl Players {
    /// Somebody has died: a place in the world they come back in is looked for.
    pub fn died(&self, ctx: &Ctx<'_>, player: Uuid) {
        if let Err(why) = self.note_death(ctx, player) {
            trouble::note("where a player has died", &why);
        }
        if let Err(why) = self.make_ready(ctx, player) {
            trouble::note("looking for a place to come back", &why);
        }
    }

    fn make_ready(&self, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
        lock(&self.0.ready).remove(&player.to_u128());
        let view = self.view();
        let from = ctx.entity(player).location()?.world;
        let Some(from) = view.at(number(from)) else {
            return Ok(());
        };
        // Whoever has to know hears it when they come back.
        let Ok(Some(to)) = world_after(&view, from, false) else {
            return Ok(());
        };
        let Some(world) = open(&view, &to.entry.key) else {
            return Ok(());
        };
        let Some(spawn) = self.0.spawns.of(world) else {
            return Ok(());
        };
        let set = &view.settings;
        let mode = Player::new(player).info()?.game_mode;
        let is_spread = set.spawn.apply_respawn_radius
            && mode != game_mode::ADVENTURE
            && to.entry.environment == Environment::Normal;
        let radius = if is_spread { radius(world) } else { 0 };
        let safe = search(&set.teleport, false, false);
        let id = player.to_u128();
        if radius == 0 {
            let me = self.clone();
            seek(spawn, true, safe, move |place| me.is_ready(id, place));
            return Ok(());
        }
        let middle = worlds::block(spawn.pos);
        let drawn = Works::draw_seed().cast_unsigned();
        let [x, z] = spread([middle.x, middle.z], radius, drawn);
        let there = Location {
            pos: Vec3 {
                x: f64::from(x) + 0.5,
                y: spawn.pos.y,
                z: f64::from(z) + 0.5,
            },
            ..spawn
        };
        let me = self.clone();
        seek(there, false, safe, move |place| {
            if place.is_some() {
                return me.is_ready(id, place);
            }
            let next = me.clone();
            seek(spawn, true, safe, move |place| next.is_ready(id, place));
        });
        Ok(())
    }

    fn is_ready(&self, player: u128, place: Option<Location>) {
        // They may have left meanwhile, and nobody would take it out.
        if let Some(place) = place
            && Player::new(Uuid::from_u128(player)).position().is_ok()
        {
            lock(&self.0.ready).insert(player, place);
        }
    }

    /// The server is about to put somebody back into the game.
    pub fn comes_back(&self, ctx: &Ctx<'_>, event: &mut RespawnLocationEvent<'_>) -> Result<()> {
        let player = event.player();
        let ready = lock(&self.0.ready).remove(&player.to_u128());
        let view = self.view();
        let from = ctx.entity(player).location()?.world;
        let (Some(from), Some(world)) =
            (key_of(&view, from), key_of(&view, event.location().world))
        else {
            return Ok(());
        };
        let found = Found {
            world,
            is_bed: event.bed(),
            is_anchor: event.anchor(),
            is_leaving: event.reason() == respawn_reason::END_PORTAL,
        };
        let (record, _) = data::record(ctx, player)?;
        let (answer, wrong) = decide(&now(&view), &from, &found, Some(&record));
        if let Some(wrong) = wrong {
            self.warn(from.as_str(), wrong);
        }
        let Answer::Spawn(to) = answer else {
            return Ok(());
        };
        let Some(world) = open(&view, &to) else {
            return Ok(());
        };
        let ready = ready.filter(|ready| World(ready.world) == world);
        if let Some(place) = ready.or_else(|| self.0.spawns.of(world)) {
            event.set_location(place);
        }
        Ok(())
    }
}

/// How far from the spawn of a world the game puts players.
fn radius(world: World) -> u32 {
    let rule = world.game_rule("respawn_radius");
    let radius = rule.ok().and_then(|rule| rule.parse().ok());
    radius.unwrap_or_default()
}
