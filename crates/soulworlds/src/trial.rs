//! `/worldstrial`, which tells `scripts/trial_works.py` and `scripts/measure_works.py` what no
//! command does: `list`, the state and the identity of each world, `ticks`, the longest one since the
//! last time this was asked, `now`, the number of this tick, `rules`, what the server has for each
//! loaded world, `fly <player>`, which has somebody fly, `record <player>`, what is kept with them, and
//! `skip <seconds>`, after which worlds have been empty for so much longer. Whoever is sent somewhere
//! is written down with where they shall look, and whoever changes the world with the tick.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Owner, info, raw, scheduler};
use soulworlds_core::view::{Status, Why};

use crate::players::Players;
use crate::plugin::SoulWorlds;

/// When this tick began.
static BEGAN: Mutex<Option<Instant>> = Mutex::new(None);
/// The longest one, in µs.
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// How many have begun.
static TICKS: AtomicU64 = AtomicU64::new(0);

fn lock() -> MutexGuard<'static, Option<Instant>> {
    BEGAN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Registers it.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>) -> Result<()> {
    type Words = Command<SoulWorlds, Concurrent>;
    let line = Words::argument("line", ArgType::GreedyString).executes(|plugin, _, given| {
        let line = given.string("line").unwrap_or_default();
        match line {
            "ticks" => {
                let longest = LONGEST.swap(0, Ordering::Relaxed);
                info!("longest tick {}.{:03} ms", longest / 1000, longest % 1000);
            }
            "now" => info!("this is tick {}", TICKS.load(Ordering::Relaxed)),
            "list" => list(plugin),
            "rules" => rules()?,
            _ if line.starts_with("skip ") => {
                plugin.rests.skip(line[5..].parse().unwrap_or(0));
            }
            // Nobody types what lets a scripted player fly.
            _ if line.starts_with("fly ") => {
                for player in Player::online()? {
                    if line.ends_with(&player.name()?) {
                        scheduler::run_on(Owner::of_entity(player.uuid()), 0, move |ctx| {
                            ctx.player(player.uuid()).set_flying(true)
                        })?;
                    }
                }
            }
            _ if line.starts_with("record ") => {
                for player in Player::online()? {
                    let name = player.name()?;
                    if line.ends_with(&name) {
                        scheduler::run_on(Owner::of_entity(player.uuid()), 0, move |ctx| {
                            let record = Players::describe(ctx, player.uuid())?;
                            info!("record of {name}: {record}");
                            Ok(())
                        })?;
                    }
                }
            }
            _ => return Ok(0),
        }
        Ok(1)
    });
    let words = Words::literal("worldstrial").requires_level(4).then(line);
    load.command(words)?;
    // What the server does with worlds between the ticks of the worlds lies between these two.
    load.on::<event::TickStart>().handle(|_, _, _| {
        TICKS.fetch_add(1, Ordering::Relaxed);
        *lock() = Some(Instant::now());
        Ok(())
    })?;
    load.on::<event::PlayerTeleport>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .nested()
        .handle(|_, _, event| {
            let (name, to) = (Player::new(event.player()).name()?, event.to());
            info!("{name} is sent to look at {} {}", to.yaw, to.pitch);
            Ok(())
        })?;
    load.on::<event::PlayerChangeWorld>()
        .nested()
        .handle(|_, _, event| {
            let name = Player::new(event.player()).name()?;
            let tick = TICKS.load(Ordering::Relaxed);
            info!("{name} changes the world in tick {tick}");
            Ok(())
        })?;
    load.on::<event::TickEnd>().handle(|_, _, _| {
        if let Some(began) = lock().take() {
            let took = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX);
            LONGEST.fetch_max(took, Ordering::Relaxed);
        }
        Ok(())
    })?;
    Ok(())
}

fn list(plugin: &SoulWorlds) {
    let view = Arc::clone(&plugin.worlds.view());
    for world in view.worlds() {
        let entry = &world.entry;
        let identity = entry.identity.map_or(0, |identity| identity.0);
        let status = match &world.status {
            Status::Unloaded(Why::NotYet) => "Waiting",
            Status::Unloaded(_) => "Unloaded",
            Status::Opening => "Opening",
            Status::Open(_) => "Open",
            Status::Closing(_) | Status::Leaving(_) => "Closing",
        };
        info!("world {} {status} {identity:032x}", entry.key.short());
    }
    info!("world end");
}

/// Each world says it on its own owner, so in any order.
fn rules() -> Result<()> {
    for world in World::all()? {
        scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
            let (there, border) = (ctx.world(world.0), ctx.world(world.0).border()?);
            info!(
                "rules of {}: view {} simulation {} difficulty {} weather {} border {} {} {}",
                world.dimension()?,
                raw::worlds::view_distance(world.0)?,
                raw::worlds::simulation_distance(world.0)?,
                there.difficulty()?,
                world.weather()?.weather,
                border.diameter,
                border.center_x,
                border.warning_time,
            );
            Ok(())
        })?;
    }
    Ok(())
}
