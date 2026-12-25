//! Where one appears in each loaded world. Only the owner of a world knows it, and many who ask are
//! somewhere else and cannot wait.

use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use soulkit_server::sdk::{Ctx, Location, Result, World};
use soulkit_server::trouble;
use soulworlds_core::view::WorldNumber;

use crate::opened::number;

/// Clones share them.
#[derive(Clone, Debug, Default)]
pub struct Spawns(Arc<RwLock<HashMap<WorldNumber, Location>>>);

impl Spawns {
    /// The spawn of a loaded world.
    pub fn of(&self, world: World) -> Option<Location> {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner);
        all.get(&number(world.0)).copied()
    }

    /// It has moved.
    pub fn moved(&self, to: Location) {
        let mut all = self.0.write().unwrap_or_else(PoisonError::into_inner);
        all.insert(number(to.world), to);
    }

    /// A world is there now. On its owner.
    pub fn opened(&self, ctx: &Ctx<'_>, world: World) {
        match self.look(ctx, world) {
            Ok(()) => {}
            Err(why) => trouble::note("asking a world for its spawn", &why),
        }
    }

    fn look(&self, ctx: &Ctx<'_>, world: World) -> Result<()> {
        let spawn = ctx.world(world.0).spawn_point()?;
        let mut there = World::all()?;
        there.push(world);
        let there: Vec<_> = there.into_iter().map(|world| number(world.0)).collect();
        let mut all = self.0.write().unwrap_or_else(PoisonError::into_inner);
        all.retain(|world, _| there.contains(world));
        all.insert(number(world.0), spawn);
        Ok(())
    }
}
