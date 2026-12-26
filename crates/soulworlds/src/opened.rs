//! What becomes known when a world opens or goes, whoever has asked for it. An event only notes it:
//! the work goes on beside the tick.

use soulkit::message::Message;
use soulkit_server::sdk::abi::Uuid;
use soulkit_server::sdk::abi::worlds::{WorldInfo, environment, world_flag};
use soulkit_server::sdk::event::{
    ServerBackupFinish, ServerBackupStart, WorldLoad, WorldLoadFailed, WorldSnapshotFinish,
    WorldUnload, WorldUnloadFailed,
};
use soulkit_server::sdk::{Concurrent, ErrorCode, Load, Priority, Result, World, WorldHandle};
use soulkit_server::worlds::usual_name;
use soulworlds_core::name::Key;
use soulworlds_core::view::{Status, View, WorldNumber};
use soulworlds_core::work::start::Arrival;
use soulworlds_core::world::{Environment, Identity};

use crate::plugin::SoulWorlds;
use crate::travel::handle;
use crate::usage::timed;

/// Subscribes to everything that tells of worlds. Other plugins have had their say by then.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>) -> Result<()> {
    load.on::<WorldLoad>()
        .priority(Priority::MONITOR)
        .handle(|plugin, ctx, event| {
            let world = World(event.world());
            timed("admin.usage.open", || {
                plugin.works.loaded(world);
                plugin.spawns.opened(ctx, world);
                plugin.players.opened(world);
                plugin.moves.waits().opened(ctx, world);
            });
            Ok(())
        })?;
    load.on::<WorldUnload>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            if let Some(key) = Key::parse(event.dimension()) {
                plugin.works.leaves(&key, number(event.world()));
            }
            Ok(())
        })?;
    load.on::<WorldLoadFailed>().handle(|plugin, _, event| {
        if let Some(key) = Key::parse(event.dimension()) {
            plugin.works.stays_away(&key, Message::text(event.reason()));
        }
        Ok(())
    })?;
    load.on::<WorldUnloadFailed>().handle(|plugin, _, event| {
        if let Some(key) = Key::parse(event.dimension()) {
            plugin.works.stays(&key, Message::text(event.reason()));
        }
        Ok(())
    })?;
    load.on::<WorldSnapshotFinish>()
        .handle(|plugin, _, event| {
            if let Some(key) = Key::parse(event.name()) {
                let how = event.ok().then_some(());
                plugin
                    .works
                    .copied(&key, how.ok_or_else(|| event.reason().to_owned()));
            }
            Ok(())
        })?;
    load.on::<ServerBackupStart>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .handle(|plugin, _, _| {
            plugin.works.back_up(true);
            Ok(())
        })?;
    load.on::<ServerBackupFinish>().handle(|plugin, _, _| {
        plugin.works.back_up(false);
        Ok(())
    })?;
    Ok(())
}

/// The number of a world as the view has it.
pub const fn number(world: WorldHandle) -> WorldNumber {
    WorldNumber {
        index: world.index,
        generation: world.generation,
    }
}

/// A world the server has or is about to have.
pub fn find(key: &Key) -> Result<Option<World>> {
    match World::find(key.as_str()) {
        Ok(world) => Ok(Some(world)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// A world players can go to now, also one that SoulWorlds does not know.
pub fn open(view: &View, key: &Key) -> Option<World> {
    match view.get(key).map(|world| &world.status) {
        Some(Status::Open(number)) => Some(World(handle(*number))),
        Some(_) => None,
        None => find(key).ok().flatten(),
    }
}

/// What the server says about a world.
#[derive(Clone, Copy, Debug)]
pub struct About {
    /// Whether it is open already.
    pub is_loaded: bool,
    /// Whether the server's own settings name it.
    pub is_configured: bool,
    identity: Option<Identity>,
    environment: Environment,
    seed: i64,
}

impl About {
    /// Asks for one.
    pub fn of(world: World) -> Result<Self> {
        let mut about = None;
        world.info(|info| about = Some(Self::read(info)))?;
        about.ok_or_else(|| ErrorCode::NotFound.into())
    }

    fn read(info: &WorldInfo) -> Self {
        Self {
            is_loaded: info.flags & world_flag::LOADED != 0,
            is_configured: info.flags & world_flag::CONFIGURED != 0,
            identity: (info.uid != Uuid::NIL).then(|| Identity(info.uid.to_u128())),
            environment: match info.environment {
                environment::NETHER => Environment::Nether,
                environment::THE_END => Environment::End,
                _ => Environment::Normal,
            },
            seed: info.seed,
        }
    }

    /// Which world it is, if it is open.
    pub fn identity(&self) -> Option<Identity> {
        self.identity.filter(|_| self.is_loaded)
    }

    /// The world as one that has just come.
    pub fn arrival(&self, world: World, key: Key) -> Arrival {
        let usual_name = usual_name(world).unwrap_or_else(|| key.short().to_owned());
        Arrival {
            number: number(world.0),
            usual_name: usual_name.into(),
            identity: self.identity,
            environment: self.environment,
            seed: self.seed,
            key,
        }
    }
}
