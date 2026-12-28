//! Removing beings of a loaded world, for a short time in each tick.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::abi::entities::{EntityInfo, prop};

use soulkit_server::sdk::{
    Ctx, Key as Id, Owner, Player, Result, Uuid, Value, Vec3, raw, scheduler,
};
use soulkit_server::trouble;
use soulworlds_commands::Asker;
use soulworlds_core::name::Key;
use soulworlds_core::rule::Purge;
use soulworlds_core::view::WorldNumber;
use soulworlds_core::world::property::Beings;

use super::{Keeper, kinds, lock};
use crate::travel::handle;
use crate::usage::timed;

/// What the data of a being has in it if it carries something.
const CARRIED: [&str; 3] = ["Items:[{", "Item:{", "equipment:{"];

/// The beings of a world that are still to be looked at.
struct Job {
    keeper: Keeper,
    world: WorldNumber,
    name: Box<str>,
    purge: Purge,
    asker: Asker,
    left: VecDeque<(Uuid, Beings)>,
    removed: usize,
    kept: usize,
    is_over: bool,
}

impl Drop for Job {
    /// Also if the world has gone, and with it the task.
    fn drop(&mut self) {
        lock(&self.keeper.0.purged).remove(&self.world);
        if !self.is_over {
            let line = Message::new("being.purge.stopped").arg(&*self.name);
            self.keeper.0.worlds.tell(&self.asker, line);
        }
    }
}

impl Keeper {
    /// Begins to remove beings of a loaded world.
    pub fn purge(&self, key: &Key, purge: Purge, asker: Asker) -> std::result::Result<(), Message> {
        let view = self.0.worlds.view();
        let known = view.get(key);
        let name = known.map_or(key.short(), |world| &*world.entry.name);
        let number = known.and_then(|world| world.status.number());
        let number = number.ok_or_else(|| Message::new("travel.not-loaded").arg(name))?;
        if !lock(&self.0.purged).insert(number) {
            return Err(Message::new("being.purge.running").arg(name));
        }
        let mut job = Job {
            keeper: self.clone(),
            world: number,
            name: name.into(),
            purge,
            asker,
            left: VecDeque::new(),
            removed: 0,
            kept: 0,
            is_over: false,
        };
        let begun = scheduler::run_on(Owner::World(handle(number)), 0, move |ctx| {
            timed("admin.usage.purge", || {
                job.find(ctx)?;
                job.step(ctx)
            })
        });
        if let Err(why) = begun {
            trouble::note("removing beings", &why);
        }
        Ok(())
    }

    /// The same for a world that has just been loaded, away from whoever holds a lock.
    pub(super) fn purge_later(self, number: WorldNumber, key: Key, purge: Purge) {
        let asked = scheduler::run_on(Owner::World(handle(number)), 1, move |_| {
            // Somebody else may have begun.
            let _ = self.purge(&key, purge, Sender::Console.into());
            Ok(())
        });
        if let Err(why) = asked {
            trouble::note("removing beings", &why);
        }
    }
}

impl Job {
    /// Lists the beings that are meant.
    fn find(&mut self, ctx: &Ctx<'_>) -> Result<()> {
        let view = self.keeper.0.worlds.view();
        let Some(world) = view.at(self.world) else {
            return Ok(());
        };
        let spawning = &world.entry.properties.spawning;
        for info in all(ctx, self.world)? {
            let Some((beings, name)) = kinds::of(Id::from_raw(info.kind)) else {
                continue;
            };
            if self.purge.takes(spawning, *beings, name) {
                self.left.push_back((info.uuid, *beings));
            }
        }
        Ok(())
    }

    /// Goes on for as long as the settings allow, and again in the next tick.
    fn step(mut self, ctx: &Ctx<'_>) -> Result<()> {
        let settings = &self.keeper.0.worlds.view().settings;
        let most = Duration::from_millis(settings.limits.tick_time.into());
        let began = Instant::now();
        while began.elapsed() < most {
            let Some((being, beings)) = self.left.pop_front() else {
                self.end();
                return Ok(());
            };
            // One that has gone in the meantime counts for nothing.
            match stays(ctx, being, beings, self.purge.with_named) {
                Ok(true) => self.kept += 1,
                Ok(false) if ctx.entity(being).remove().is_ok() => self.removed += 1,
                _ => {}
            }
        }
        let world = Owner::World(handle(self.world));
        scheduler::run_on(world, 1, move |ctx| {
            timed("admin.usage.purge", || self.step(ctx))
        })?;
        Ok(())
    }

    fn end(&mut self) {
        self.is_over = true;
        let worlds = &self.keeper.0.worlds;
        let done = Message::new("being.purge.done")
            .arg(&*self.name)
            .arg(self.removed.to_string());
        worlds.tell(&self.asker, done);
        if self.kept > 0 {
            let kept = Message::new("being.purge.kept").arg(self.kept.to_string());
            worlds.tell(&self.asker, kept);
        }
    }
}

const NOBODY: EntityInfo = EntityInfo {
    uuid: Uuid::NIL,
    pos: Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    },
    yaw: 0.0,
    pitch: 0.0,
    kind: 0,
};

/// All beings of a world.
fn all(ctx: &Ctx<'_>, world: WorldNumber) -> Result<Vec<EntityInfo>> {
    let world = handle(world);
    let mut found = Vec::new();
    loop {
        let count = raw::entities::all_into(ctx, world, Id::NONE.raw(), &mut found)? as usize;
        if count <= found.len() {
            found.truncate(count);
            return Ok(found);
        }
        found.resize(count, NOBODY);
    }
}

/// Whether a being is spared.
fn stays(ctx: &Ctx<'_>, being: Uuid, beings: Beings, with_named: bool) -> Result<bool> {
    let entity = ctx.entity(being);
    let carries_player = || {
        let passengers = entity.passengers().unwrap_or_default();
        passengers
            .iter()
            .any(|one| Player::new(*one).info().is_ok())
    };
    if with_named {
        return Ok(carries_player());
    }
    // Monsters that have taken up something are kept by the game as well.
    let marks = entity.get_many(&[prop::TAMED, prop::PERSISTENT, prop::LEASH_HOLDER])?;
    let is_marked = marks.iter().any(|mark| match mark {
        Value::Uuid(holder) => !holder.is_nil(),
        // Some of these come as numbers.
        flag => flag.as_f64() == Some(1.0),
    });
    if is_marked || entity.name().is_ok() || carries_player() {
        return Ok(true);
    }
    // Monsters have weapons of their own.
    if beings == Beings::Monster {
        return Ok(false);
    }
    let is_trident = || {
        let kind = entity.kind().ok().and_then(|kind| kinds::of(kind));
        kind.is_some_and(|(_, name)| &**name == "minecraft:trident")
    };
    let data = entity.nbt()?;
    Ok(CARRIED.iter().any(|sign| data.contains(sign)) || is_trident())
}
