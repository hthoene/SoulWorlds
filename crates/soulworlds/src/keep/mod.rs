//! Keeps in loaded worlds and for the players in them what is set for a world. It follows every
//! change, and does nothing at any other time.

pub mod game;
pub mod kinds;
mod purge;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::normal::Normal;
use soulkit_server::sdk::abi::worlds::{BorderInfo, weather, world_flag};
use soulkit_server::sdk::{Ctx, Owner, Player, Result, Uuid, World, raw, scheduler};
use soulkit_server::trouble;
use soulworlds_commands::{Asker, AtBorder};
use soulworlds_core::name::Key;
use soulworlds_core::rule::border::Border;
use soulworlds_core::rule::{Order, Purge, Wanted, arrival};
use soulworlds_core::settings::Settings;
use soulworlds_core::view::{Rule, SEPARATE, Status, View, WorldNumber};
use soulworlds_core::world::Entry;
use soulworlds_core::world::property::Beings;

use crate::folders::MAIN;
use crate::opened::{find, number};
use crate::travel::{handle, may};
use crate::worlds::Worlds;

/// Clones share it.
#[derive(Clone)]
pub struct Keeper(Arc<Shared>);

struct Shared {
    worlds: Worlds,
    normal: Normal,
    kept: Mutex<HashMap<WorldNumber, Kept>>,
    /// The worlds in which beings are being removed.
    purged: Mutex<HashSet<WorldNumber>>,
}

/// What a loaded world has been given.
struct Kept {
    key: Key,
    wanted: Wanted,
    /// From what that comes. As long as both are the same, nothing has changed.
    source: (Arc<Entry>, Arc<Settings>),
    /// The server's own distances, once others are set.
    view: Option<i32>,
    simulation: Option<i32>,
}

impl fmt::Debug for Keeper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keeper").finish_non_exhaustive()
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Keeper {
    /// Nothing is kept yet.
    pub fn new(worlds: Worlds, normal: Normal) -> Self {
        Self(Arc::new(Shared {
            worlds,
            normal,
            kept: Mutex::default(),
            purged: Mutex::default(),
        }))
    }

    /// Follows the worlds from now on.
    pub fn load(&self) {
        let me = Arc::downgrade(&self.0);
        self.0.worlds.follow(move |_| {
            if let Some(me) = me.upgrade() {
                Self(me).follow();
            }
        });
    }

    /// Finds out whether each world has its own game rules, weather and difficulty here. Before
    /// anything is set.
    pub fn look_at_server(&self) {
        let mut flags = world_flag::SEPARATE_VALUES;
        if let Ok(main) = World::find(MAIN) {
            // Without an answer nothing is known against it.
            let _ = main.info(|info| flags = info.flags);
        }
        if flags & world_flag::SEPARATE_VALUES == 0 {
            self.0.worlds.change(|view| view.shares_values = true);
            let line = Message::new("rule.shared").arg(Message::typed(SEPARATE));
            self.0.worlds.tell(Sender::Console, line);
        }
    }

    /// Gives every loaded world what has changed for it.
    fn follow(&self) {
        // Under the lock, so that an older state never comes after a newer one.
        let mut kept = lock(&self.0.kept);
        let view = self.0.worlds.view();
        kept.retain(
            |number, kept| match view.get(&kept.key).map(|world| &world.status) {
                Some(Status::Opening) => true,
                Some(status) => status.number() == Some(*number),
                None => false,
            },
        );
        for world in view.worlds() {
            let Status::Open(number) = world.status else {
                continue;
            };
            let (orders, is_new) = renew(&mut kept, &view, number, &world.entry);
            if !orders.is_empty() {
                self.send(number, &world.entry.key, orders);
            }
            let spawning = &world.entry.properties.spawning;
            if is_new && view.settings.world.auto_purge_entities && !spawning.lets_all() {
                let purge = Purge {
                    kinds: None,
                    with_named: false,
                };
                let me = self.clone();
                let key = world.entry.key.clone();
                me.purge_later(number, key, purge);
            }
        }
    }

    /// Has the owner of a world carry orders out.
    fn send(&self, number: WorldNumber, key: &Key, orders: Vec<Order>) {
        let (me, key) = (self.clone(), key.clone());
        let sent = scheduler::run_on(Owner::World(handle(number)), 0, move |ctx| {
            me.carry_out(ctx, number, &key, &orders);
            Ok(())
        });
        if let Err(why) = sent {
            trouble::note("the rules of a world", &why);
        }
    }

    /// A world is built and has no chunk yet: what is set for it holds from the first one on.
    pub fn begins(&self, ctx: &Ctx<'_>, world: World) {
        let Some(key) = world.dimension().ok().and_then(|id| Key::parse(&id)) else {
            return;
        };
        let number = number(world.0);
        let mut kept = lock(&self.0.kept);
        let view = self.0.worlds.view();
        let Some(known) = view.get(&key) else {
            return;
        };
        let (orders, _) = renew(&mut kept, &view, number, &known.entry);
        drop(kept);
        self.carry_out(ctx, number, &key, &orders);
    }

    /// On the owner of the world.
    fn carry_out(&self, ctx: &Ctx<'_>, number: WorldNumber, key: &Key, orders: &[Order]) {
        for order in orders {
            if let Err(why) = self.obey(ctx, number, key, *order) {
                trouble::note("the rules of a world", &why);
            }
        }
    }

    fn obey(&self, ctx: &Ctx<'_>, number: WorldNumber, key: &Key, order: Order) -> Result<()> {
        let world = handle(number);
        let count = |number: Option<u32>| {
            // Less than nothing is what the server has in its settings.
            number.map_or(-1, |number| i32::try_from(number).unwrap_or(i32::MAX))
        };
        match order {
            Order::Difficulty(Some(difficulty)) => {
                ctx.world(world).set_difficulty(difficulty.number().into())
            }
            Order::Difficulty(None) if key.is_main() => Ok(()),
            Order::Difficulty(None) => {
                scheduler::run_on(Owner::World(World::find(MAIN)?.0), 0, move |ctx| {
                    let main = ctx.world(World::find(MAIN)?.0).difficulty()?;
                    scheduler::run_on(Owner::World(world), 0, move |ctx| {
                        ctx.world(world).set_difficulty(main)
                    })?;
                    Ok(())
                })?;
                Ok(())
            }
            Order::ClearSky => {
                let world = World(world);
                if world.weather()?.weather != weather::CLEAR {
                    world.set_weather(weather::CLEAR, -1)?;
                }
                Ok(())
            }
            Order::View(chunks) => {
                let own = raw::worlds::view_distance(world)?;
                if let Some(chunks) = self.distance(number, chunks, own, |kept| &mut kept.view) {
                    raw::worlds::set_view_distance(world, chunks)?;
                }
                Ok(())
            }
            Order::Simulation(chunks) => {
                let own = raw::worlds::simulation_distance(world)?;
                let chunks = self.distance(number, chunks, own, |kept| &mut kept.simulation);
                if let Some(chunks) = chunks {
                    raw::worlds::set_simulation_distance(world, chunks)?;
                }
                Ok(())
            }
            Order::Ticks(beings, ticks) => {
                let Some(category) = category(beings) else {
                    return Ok(());
                };
                raw::worlds::set_ticks_per_spawn(ctx, world, category, count(ticks))
            }
            Order::Limit(beings, limit) => {
                let Some(category) = category(beings) else {
                    return Ok(());
                };
                raw::worlds::set_spawn_limit(ctx, world, category, count(limit))
            }
            Order::Players => {
                for at in Player::positions()? {
                    if at.world == world {
                        self.greet(ctx, at.player)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// The distance to set: this one, or the server's own, which is noted before the first other
    /// one.
    fn distance(
        &self,
        number: WorldNumber,
        chunks: Option<u8>,
        now: i32,
        of: fn(&mut Kept) -> &mut Option<i32>,
    ) -> Option<i32> {
        let mut kept = lock(&self.0.kept);
        let own = of(kept.get_mut(&number)?);
        if let Some(chunks) = chunks {
            own.get_or_insert(now);
            Some(chunks.into())
        } else {
            own.take()
        }
    }

    /// Somebody has come to a world.
    pub fn arrives(&self, ctx: &Ctx<'_>, player: Uuid) {
        let view = self.0.worlds.view();
        let settings = &view.settings.world;
        if !settings.enforce_gamemode && !settings.enforce_flight {
            return;
        }
        let delay = u64::from(settings.gamemode_and_flight_enforce_delay);
        let greeted = if delay == 0 {
            self.greet(ctx, player)
        } else {
            let me = self.clone();
            // Not on the player's owner: what waits there keeps their world from being unloaded, even
            // after they have left.
            let later = scheduler::run_on(Owner::Global, delay, move |_| {
                let owner = Owner::of_entity(player);
                scheduler::run_on(owner, 0, move |ctx| me.greet(ctx, player)).map(drop)
            });
            later.map(drop)
        };
        if let Err(why) = greeted {
            trouble::note("the game mode of a player", &why);
        }
    }

    /// A new game mode takes away that somebody may fly. In a world where all may, they get it back
    /// right after it, also if a region has set the mode or taken it back.
    pub fn lets_fly(&self, player: Uuid) {
        let me = self.clone();
        let later = scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
            let world = ctx.entity(player).location()?.world;
            let view = me.0.worlds.view();
            if view.rules(number(world)).has(Rule::LetsFly) && view.settings.world.enforce_flight {
                me.0.normal.set_flight(ctx, player, true)?;
            }
            Ok(())
        });
        if let Err(why) = later {
            trouble::note("the flight of a player", &why);
        }
    }

    /// Gives a player what the world has for everybody who comes. On their owner.
    fn greet(&self, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
        // They may have gone on in the meantime.
        let world = ctx.entity(player).location()?.world;
        let view = self.0.worlds.view();
        let Some(world) = view.at(number(world)) else {
            return Ok(());
        };
        let gets = arrival(&view.settings, &world.entry, |node| {
            may(player.to_u128(), node)
        });
        if let Some(mode) = gets.mode {
            self.0.normal.set_mode(ctx, player, mode)?;
        }
        if let Some(flight) = gets.flight {
            self.0.normal.set_flight(ctx, player, flight)?;
        }
        Ok(())
    }

    /// Looks at the border of a loaded world and perhaps changes it.
    pub fn border(
        &self,
        key: &Key,
        look: AtBorder,
        asker: Asker,
    ) -> std::result::Result<(), Message> {
        let gone = |name: &Key| Message::new("travel.not-loaded").arg(name.short());
        let world = find(key).ok().flatten().ok_or_else(|| gone(key))?.0;
        let worlds = self.0.worlds.clone();
        let sent = scheduler::run_on(Owner::World(world), 0, move |ctx| {
            let there = ctx.world(world);
            let answer = look(read(&there.border()?)).and_then(|(new, answer)| {
                let set = new.map_or(Ok(()), |new| there.set_border(&written(&new)));
                set.map(|()| answer)
                    .map_err(|why| Message::new("rule.refused").arg(why.to_string()))
            });
            match answer {
                Ok(lines) => lines.into_iter().for_each(|line| worlds.tell(&asker, line)),
                Err(why) => worlds.tell(&asker, why.tone(Tone::Error)),
            }
            Ok(())
        });
        sent.map(drop).map_err(|_| gone(key))
    }
}

/// Notes what a world wants now; answers what has to be done for it, and whether it is new.
fn renew(
    kept: &mut HashMap<WorldNumber, Kept>,
    view: &View,
    number: WorldNumber,
    entry: &Arc<Entry>,
) -> (Vec<Order>, bool) {
    if let Some(kept) = kept.get_mut(&number) {
        let (old, settings) = &kept.source;
        if Arc::ptr_eq(old, entry) && Arc::ptr_eq(settings, &view.settings) {
            return (Vec::new(), false);
        }
        let wanted = Wanted::of(view, entry);
        let orders = wanted.orders(Some(&kept.wanted));
        kept.wanted = wanted;
        kept.source = (Arc::clone(entry), Arc::clone(&view.settings));
        return (orders, false);
    }
    let wanted = Wanted::of(view, entry);
    let orders = wanted.orders(None);
    let new = Kept {
        key: entry.key.clone(),
        wanted,
        source: (Arc::clone(entry), Arc::clone(&view.settings)),
        view: None,
        simulation: None,
    };
    kept.insert(number, new);
    (orders, true)
}

/// The server's number for a kind that appears by itself.
const fn category(beings: Beings) -> Option<u32> {
    use soulkit_server::sdk::abi::worlds::spawn_category;
    Some(match beings {
        Beings::Monster => spawn_category::MONSTER,
        Beings::Animal => spawn_category::CREATURE,
        Beings::WaterAnimal => spawn_category::WATER_CREATURE,
        Beings::WaterAmbient => spawn_category::WATER_AMBIENT,
        Beings::WaterUndergroundCreature => spawn_category::UNDERGROUND_WATER_CREATURE,
        Beings::Ambient => spawn_category::AMBIENT,
        Beings::Axolotl => spawn_category::AXOLOTLS,
        Beings::Misc => return None,
    })
}

const fn read(info: &BorderInfo) -> Border {
    Border {
        center: [info.center_x, info.center_z],
        width: info.diameter,
        target: info.target,
        ticks: info.lerp_ticks,
        damage: info.damage_per_block,
        buffer: info.safe_zone,
        warning_blocks: info.warning_blocks,
        warning_seconds: info.warning_time,
    }
}

const fn written(border: &Border) -> BorderInfo {
    BorderInfo {
        size: soulkit_server::sdk::abi::size_of::<BorderInfo>(),
        center_x: border.center[0],
        center_z: border.center[1],
        diameter: border.width,
        target: border.target,
        lerp_ticks: border.ticks,
        damage_per_block: border.damage,
        safe_zone: border.buffer,
        warning_blocks: border.warning_blocks,
        warning_time: border.warning_seconds,
    }
}
