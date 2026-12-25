//! Beings and vehicles without players. They tell nobody when they enter a block, so as long as a
//! portal takes them, its box is looked at a few times a second.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulkit::pos::BlockBox;
use soulkit_server::sdk::abi::entities::{EntityInfo, entity_limits, prop};
use soulkit_server::sdk::scheduler::TaskId;
use soulkit_server::sdk::{Ctx, Key as Id, Owner, Result, Uuid, Vec3, World, scheduler};
use soulkit_server::{trouble, worlds};
use soulworlds_core::portal::{ActionType, Portal};
use soulworlds_core::settings::PortalUsage;
use soulworlds_core::view::{Need, View, WorldNumber};

use super::act::read;
use super::{Gates, lock};
use crate::keep::kinds;
use crate::travel::{handle, riders};

/// Ticks between two looks.
const PERIOD: u64 = 5;
/// So many go through in one look. The others follow with the next.
const AT_ONCE: usize = 16;
/// Whoever has just come out of a portal does not go back at once.
const REST: Duration = Duration::from_secs(2);

/// What is known about beings in portals.
#[derive(Debug, Default)]
pub struct Beings {
    task: Option<TaskId>,
    /// Who was in a portal of a world at the last look.
    inside: HashMap<WorldNumber, HashSet<u128>>,
    /// Who has come through one.
    rests: HashMap<u128, Instant>,
}

impl Gates {
    /// Begins to look at portals, or ends it, after each change of the worlds.
    pub(super) fn look_after_beings(&self, view: &View) {
        let is_needed = view.needs().has(Need::PortalBeings);
        let mut beings = lock(&self.0.beings);
        if is_needed == beings.task.is_some() {
            return;
        }
        if let Some(task) = beings.task.take() {
            *beings = Beings::default();
            drop(beings);
            if let Err(error) = task.cancel() {
                trouble::note("beings in portals", &error);
            }
            return;
        }
        let me = Arc::downgrade(&self.0);
        let task = scheduler::every(Owner::Global, PERIOD, PERIOD, move |_| {
            me.upgrade().map_or(Ok(()), |me| Self(me).look())
        });
        match task {
            Ok(task) => beings.task = Some(task),
            Err(error) => trouble::note("beings in portals", &error),
        }
    }

    fn look(&self) -> Result<()> {
        let view = self.view();
        let mut beings = lock(&self.0.beings);
        beings.rests.retain(|_, since| since.elapsed() < REST);
        beings.inside.retain(|world, _| view.at(*world).is_some());
        drop(beings);
        for (world, portals) in view.with_portals() {
            let takes = portals.takes_beings()
                && view
                    .at(world)
                    .is_some_and(soulworlds_core::view::World::is_open);
            if !takes {
                continue;
            }
            let (me, portals) = (self.clone(), Arc::clone(portals));
            // Not a repeated task of the world, which would keep it loaded.
            scheduler::run_on(Owner::World(handle(world)), 0, move |ctx| {
                let takes = |portal: &&Arc<Portal>| {
                    let rules = &portal.rules;
                    rules.teleport_non_players
                        && rules.action_type == ActionType::Destination
                        && !rules.action.is_empty()
                };
                me.look_at(ctx, world, portals.portals().iter().filter(takes))
            })?;
        }
        Ok(())
    }

    fn look_at<'a>(
        &self,
        ctx: &Ctx<'_>,
        world: WorldNumber,
        portals: impl Iterator<Item = &'a Arc<Portal>>,
    ) -> Result<()> {
        let view = self.view();
        let usage = &view.settings.portals.portal_usage;
        let before = lock(&self.0.beings).inside.remove(&world);
        let before = before.unwrap_or_default();
        let (mut inside, mut gone) = (HashSet::new(), 0);
        for portal in portals {
            for info in found(ctx, world, &portal.area)? {
                let one = info.uuid.to_u128();
                if !portal.area.contains(worlds::block(info.pos)) {
                    continue;
                }
                let is_new = !before.contains(&one);
                if is_new && goes(ctx, &info, usage)? {
                    if lock(&self.0.beings).rests.contains_key(&one) {
                        inside.insert(one);
                    } else if gone < AT_ONCE {
                        gone += 1;
                        inside.insert(one);
                        self.lead_being(&view, World(handle(world)), info.uuid, portal);
                    }
                    // One that is left over is new again at the next look.
                } else {
                    inside.insert(one);
                }
            }
        }
        lock(&self.0.beings).inside.insert(world, inside);
        Ok(())
    }

    fn lead_being(&self, view: &Arc<View>, from: World, one: Uuid, portal: &Arc<Portal>) {
        // Players are told what is wrong with a portal; a cow is not.
        let Ok(to) = read(view, portal) else {
            return;
        };
        let me = self.clone();
        let is_unsafe = !portal.rules.is_safe();
        let there = move || {
            lock(&me.0.beings)
                .rests
                .insert(one.to_u128(), Instant::now());
        };
        self.0
            .journeys
            .lead_being((from, one), to, is_unsafe, there);
    }
}

/// Everything in a box. A list ends at the largest side the server takes.
fn found(ctx: &Ctx<'_>, world: WorldNumber, area: &BlockBox) -> Result<Vec<EntityInfo>> {
    let (min, max) = (area.min(), area.max());
    let step = i32::try_from(entity_limits::MAX_BOX_SIDE).unwrap_or(i32::MAX) - 1;
    let starts = |low: i32, high: i32| (low..=high).step_by(step.unsigned_abs() as usize);
    let end = |start: i32, high: i32| f64::from(start.saturating_add(step - 1).min(high)) + 1.0;
    let mut all = Vec::new();
    for x in starts(min.x, max.x) {
        for z in starts(min.z, max.z) {
            for y in starts(min.y, max.y) {
                let part = soulkit_server::sdk::Aabb {
                    min: Vec3 {
                        x: x.into(),
                        y: y.into(),
                        z: z.into(),
                    },
                    max: Vec3 {
                        x: end(x, max.x),
                        y: end(y, max.y),
                        z: end(z, max.z),
                    },
                };
                all.extend(ctx.world(handle(world)).entities_in(part, Id::NONE)?);
            }
        }
    }
    Ok(all)
}

/// Whether something goes through portals by itself. What rides goes with its vehicle, and what
/// carries players goes with them.
fn goes(ctx: &Ctx<'_>, info: &EntityInfo, usage: &PortalUsage) -> Result<bool> {
    let being = ctx.entity(info.uuid);
    let kind = kinds::of(Id::from_raw(info.kind)).map(|(_, name)| &**name);
    if kind == Some("minecraft:player") || being.vehicle()?.is_some() {
        return Ok(false);
    }
    let is_vehicle = kind.is_some_and(|kind| {
        let ends = ["minecart", "boat", "raft"];
        ends.iter().any(|end| kind.ends_with(end))
    });
    let is_meant = if is_vehicle {
        usage.teleport_vehicles
    } else {
        let health = being.get_many(&[prop::HEALTH])?;
        usage.teleport_entities && health.iter().any(|health| health.as_f64().is_some())
    };
    Ok(is_meant && riders(ctx, info.uuid).is_empty())
}
