//! Where somebody comes back who has died. The place is looked for when they die, because nothing
//! waits once they ask for it.

use soulkit_server::sdk::abi::events::respawn_reason;
use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::event::RespawnLocationEvent;
use soulkit_server::sdk::{Ctx, Location, Player, Result, Uuid, Vec3, World as Level};
use soulkit_server::{trouble, worlds};
use soulworlds_core::name::Key;
use soulworlds_core::respawn::{Answer, Found, decide, spread, world_after};
use soulworlds_core::view::World;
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
        self.let_go(player);
        let view = self.view();
        let from = ctx.entity(player).location()?.world;
        let Some(from) = view.at(number(from)) else {
            return Ok(());
        };
        self.wake_bed(ctx, player, from)?;
        let can_be = |world: &World| world.is_open() || view.will_come(&world.entry.key);
        // Whoever has to know hears it when they come back.
        let Ok(Some(to)) = world_after(&view, from, false, can_be) else {
            return Ok(());
        };
        let to = to.entry.key.clone();
        self.keep_for(player, to.clone());
        let me = self.clone();
        self.0.rests.visit(to.clone(), move |opened| {
            // If it does not open, the next rule counts, and the console hears of it then.
            if opened.is_ok() {
                me.look_there(player, &to);
            }
        });
        Ok(())
    }

    /// Keeps a world loaded until somebody who is dead comes back.
    fn keep_for(&self, player: Uuid, world: Key) {
        let hold = self.0.rests.hold(world);
        lock(&self.0.dead)
            .entry(player.to_u128())
            .or_default()
            .push(hold);
    }

    /// Has the world of their bed or anchor opened if it rests: the server finds the bed only there.
    fn wake_bed(&self, ctx: &Ctx<'_>, player: Uuid, from: &World) -> Result<()> {
        let rules = &from.entry.properties.respawn;
        if !rules.bed_respawn && !rules.anchor_respawn {
            return Ok(());
        }
        let view = self.view();
        let (record, _) = data::record(ctx, player)?;
        let Some(world) = record.bed().and_then(|bed| now(&view).name_of(&bed.world)) else {
            return Ok(());
        };
        if view.will_come(&world) {
            self.keep_for(player, world.clone());
            self.0.rests.visit(world, |_| ());
        }
        Ok(())
    }

    /// Looks for a place in a world that is open now, on the player's owner.
    fn look_there(&self, player: Uuid, to: &Key) {
        let to = to.clone();
        self.soon(player, move |me, _| {
            if let Err(why) = me.look_for_place(player, &to) {
                trouble::note("looking for a place to come back", &why);
            }
        });
    }

    fn look_for_place(&self, player: Uuid, to: &Key) -> Result<()> {
        // They may have come back already.
        if !lock(&self.0.dead).contains_key(&player.to_u128()) {
            return Ok(());
        }
        let view = self.view();
        let (Some(to), Some(world)) = (view.get(to), open(&view, to)) else {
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
        let ready = ready.filter(|ready| Level(ready.world) == world);
        if let Some(place) = ready.or_else(|| self.0.spawns.of(world)) {
            event.set_location(place);
        }
        Ok(())
    }
}

/// How far from the spawn of a world the game puts players.
fn radius(world: Level) -> u32 {
    let rule = world.game_rule("respawn_radius");
    let radius = rule.ok().and_then(|rule| rule.parse().ok());
    radius.unwrap_or_default()
}
