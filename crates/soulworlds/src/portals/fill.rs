//! Filling portals with water, lava or purple blocks, and keeping what is in them.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use soulkit::message::{Message, Tone};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_server::sdk::abi::blocks::set_mode;
use soulkit_server::sdk::abi::events::{bucket_action, interact};
use soulkit_server::sdk::abi::{block_state, face, hand};
use soulkit_server::sdk::event::{
    BucketEvent, Event as _, FluidFlowEvent, InteractEvent, PhysicsEvent,
};
use soulkit_server::sdk::{
    BlockState, Ctx, Error, Key as Id, Owner, Result, WorldHandle, raw, scheduler,
};
use soulkit_server::{trouble, worlds};
use soulworlds_core::access::node;
use soulworlds_core::portal::{FILL, Filling, Portal, pieces};
use soulworlds_core::view::Status;

use super::Gates;
use crate::opened::number;
use crate::travel::{handle, may};
use crate::usage::timed;

/// Blocks a filling takes the place of. A frame or anything built stays.
const GIVES_WAY: [&str; 8] = [
    "minecraft:air",
    "minecraft:cave_air",
    "minecraft:void_air",
    "minecraft:water",
    "minecraft:lava",
    "minecraft:nether_portal",
    "minecraft:fire",
    "minecraft:soul_fire",
];

/// What stands behind a click: the player, the world, the block that changes, and the one that was
/// clicked.
struct Click {
    player: u128,
    world: WorldHandle,
    at: BlockPos,
    clicked: BlockPos,
}

const fn block(at: soulkit_server::sdk::BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z)
}

impl Gates {
    /// A bucket is emptied into a portal, or filled from it.
    pub fn bucket(&self, ctx: &Ctx<'_>, event: &mut BucketEvent<'_>) {
        let click = Click {
            player: event.player().to_u128(),
            world: event.world(),
            at: block(event.pos()),
            clicked: block(event.clicked()),
        };
        let filling = if event.action() == bucket_action::EMPTY {
            let name = event.bucket().kind().and_then(Id::name);
            match name.as_deref() {
                Ok("minecraft:water_bucket") => Some(Filling::Water),
                Ok("minecraft:lava_bucket") => Some(Filling::Lava),
                // Fish and snow are no filling.
                _ => return,
            }
        } else {
            None
        };
        if self.fill_at(ctx, &click, filling) {
            event.cancel();
        }
    }

    /// Flint and steel light a portal, and an empty bucket takes the purple blocks out again.
    pub fn light(&self, ctx: &Ctx<'_>, event: &mut InteractEvent<'_>) {
        if event.action() != interact::USE_ON_BLOCK {
            return;
        }
        let name = event.item().kind().and_then(Id::name);
        let filling = match name.as_deref() {
            Ok("minecraft:flint_and_steel") => Some(Filling::Nether),
            Ok("minecraft:bucket") => None,
            _ => return,
        };
        let clicked = block(event.pos());
        let is_purple = is_purple(BlockState(event.state()));
        // An empty bucket at anything else is the bucket's own matter.
        if filling.is_none() && !is_purple {
            return;
        }
        let at = if is_purple {
            clicked
        } else {
            beside(clicked, event.face())
        };
        let click = Click {
            player: event.player().to_u128(),
            world: event.world(),
            at,
            clicked,
        };
        if self.fill_at(ctx, &click, filling) {
            event.cancel();
        }
    }

    /// Fills the portal at a block, or empties it. Answers whether the click is over with that.
    fn fill_at(&self, ctx: &Ctx<'_>, click: &Click, filling: Option<Filling>) -> bool {
        let view = self.view();
        let mut portals = view.portals_at(number(click.world)).into_iter();
        let mut here = portals.by_ref().flat_map(|portals| portals.at(click.at));
        let has_right =
            |portal: &&std::sync::Arc<Portal>| may(click.player, &node(FILL, &portal.name));
        let Some(portal) = here.find(has_right) else {
            return false;
        };
        if filling.is_none() && portal.filling.is_none() {
            return false;
        }
        let creation = &view.settings.portals.portal_creation;
        let refuse = |why: Message| {
            self.tell(click.player, why.tone(Tone::Error));
            true
        };
        if portal.area.volume() > creation.ask_above.into() {
            return refuse(Message::new("portal.fill.large").arg(&*portal.name));
        }
        // Only the frame has to be of something.
        if !creation.frame_materials.is_empty() && !portal.area.contains(click.clicked) {
            let state = ctx
                .world(click.world)
                .block(worlds::sdk_block(click.clicked));
            let kind = state.and_then(BlockState::kind).and_then(Id::name);
            let is_fine = kind.is_ok_and(|kind| creation.frame_materials.contains(&kind));
            if !is_fine {
                return refuse(Message::new("portal.fill.frame"));
            }
        }
        // What keeps the blocks there has to be awake before they are.
        self.0.worlds.change(|view| {
            view.change_portals(|all| {
                if let Some(mut now) = all.find(&portal.name).cloned() {
                    now.filling = filling;
                    all.set(now);
                }
            });
        });
        self.place(click.world, portal.area, filling, |_| true);
        let done = if filling.is_some() {
            "portal.filled"
        } else {
            "portal.emptied"
        };
        self.tell(click.player, Message::new(done).arg(&*portal.name));
        true
    }

    /// Takes the purple blocks out of a portal that is gone, if its world is loaded.
    pub(super) fn clear_purple(&self, portal: &Portal) {
        let view = self.view();
        let world = view.get(&portal.world).map(|world| &world.status);
        if portal.filling == Some(Filling::Nether)
            && let Some(Status::Open(world)) = world
        {
            self.place(handle(*world), portal.area, None, is_purple);
        }
    }

    /// Sets the blocks of a box that give way, for a short time in each tick.
    fn place(
        &self,
        world: WorldHandle,
        area: BlockBox,
        filling: Option<Filling>,
        is_meant: fn(BlockState) -> bool,
    ) {
        let state = filling.map_or("minecraft:air", |filling| filling.state(&area));
        let set = BlockState::parse(state).and_then(|state| {
            let tick_time = self.view().settings.limits.tick_time;
            let work = Work {
                world,
                state,
                left: Box::new(pieces(area)),
                at_most: Duration::from_millis(tick_time.into()),
                is_meant,
            };
            scheduler::run_on(Owner::World(world), 0, move |ctx| work.step(ctx))
        });
        note(set.map(drop));
    }

    /// Purple blocks in a portal need no frame.
    pub fn holds(&self, event: &mut PhysicsEvent<'_>) {
        let (world, at) = (event.world(), event.pos());
        // A block tells once that it has changed itself, before all around it follow. They cannot
        // be kept from that one by one.
        let is_kept = if at == event.source() {
            let view = self.0.worlds.read();
            let portals = view.portals_at(number(world));
            portals.is_some_and(|portals| portals.breaks_purple(block(at)))
        } else {
            is_purple(BlockState(event.state())) && self.keeps(world, at, None, Filling::Nether)
        };
        if is_kept {
            event.cancel();
        }
    }

    /// Water and lava in a portal stay in it.
    pub fn flows(&self, event: &mut FluidFlowEvent<'_>) {
        let (world, from, to) = (event.world(), event.from(), event.pos());
        let fluids = [Filling::Water, Filling::Lava];
        if fluids
            .into_iter()
            .any(|fluid| self.keeps(world, from, Some(to), fluid))
        {
            event.cancel();
        }
    }

    /// Whether a block belongs to a portal filled so, and the other one, if any, does not.
    fn keeps(
        &self,
        world: WorldHandle,
        at: soulkit_server::sdk::BlockPos,
        other: Option<soulkit_server::sdk::BlockPos>,
        filling: Filling,
    ) -> bool {
        let view = self.0.worlds.read();
        let Some(portals) = view.portals_at(number(world)) else {
            return false;
        };
        let mut here = portals.at(block(at));
        here.any(|portal| {
            portal.filling == Some(filling)
                && other.is_none_or(|other| !portal.area.contains(block(other)))
        })
    }
}

/// Blocks that are still to be set.
struct Work {
    world: WorldHandle,
    state: BlockState,
    left: Box<dyn Iterator<Item = BlockBox> + Send>,
    at_most: Duration,
    is_meant: fn(BlockState) -> bool,
}

impl Work {
    fn step(mut self, ctx: &Ctx<'_>) -> Result<()> {
        let began = Instant::now();
        while began.elapsed() < self.at_most {
            let Some(piece) = self.left.next() else {
                return Ok(());
            };
            self.set(ctx, piece)?;
        }
        let world = Owner::World(self.world);
        scheduler::run_on(world, 1, move |ctx| {
            timed("admin.usage.fill", || self.step(ctx))
        })
        .map(drop)
    }

    fn set(&self, ctx: &Ctx<'_>, piece: BlockBox) -> Result<()> {
        let area = soulkit_server::sdk::BlockBox {
            min: worlds::sdk_block(piece.min()),
            max: worlds::sdk_block(piece.max()),
        };
        let mut states = ctx.world(self.world).blocks(area)?;
        for state in &mut states {
            let was = BlockState(*state);
            // What is not loaded is no block, and is left out.
            *state = if *state != block_state::NONE && gives_way(was) && (self.is_meant)(was) {
                self.state.0
            } else {
                block_state::NONE
            };
        }
        let mode = set_mode::NO_PHYSICS;
        raw::blocks::set_box(ctx, self.world, area, &states, mode).map(drop)
    }
}

fn gives_way(state: BlockState) -> bool {
    /// By the server's number for the block. They do not change while it runs.
    static KINDS: OnceLock<Vec<Id>> = OnceLock::new();
    let all = || {
        GIVES_WAY
            .iter()
            .filter_map(|name| Id::of(name).ok())
            .collect()
    };
    let kinds = KINDS.get_or_init(all);
    state.kind().is_ok_and(|kind| kinds.contains(&kind))
}

/// Asked for every block that reacts to another one, so it has to be quick.
fn is_purple(state: BlockState) -> bool {
    static STATES: OnceLock<Vec<BlockState>> = OnceLock::new();
    let all = || {
        let axes = ["x", "z"].map(|axis| format!("minecraft:nether_portal[axis={axis}]"));
        axes.iter()
            .filter_map(|text| BlockState::parse(text).ok())
            .collect()
    };
    STATES.get_or_init(all).contains(&state)
}

/// The block next to a side of another one.
const fn beside(at: BlockPos, side: u32) -> BlockPos {
    let BlockPos { x, y, z } = at;
    match side {
        face::DOWN => BlockPos::new(x, y - 1, z),
        face::UP => BlockPos::new(x, y + 1, z),
        face::NORTH => BlockPos::new(x, y, z - 1),
        face::SOUTH => BlockPos::new(x, y, z + 1),
        face::WEST => BlockPos::new(x - 1, y, z),
        face::EAST => BlockPos::new(x + 1, y, z),
        _ => at,
    }
}

fn note(done: std::result::Result<(), Error>) {
    if let Err(error) = done {
        trouble::note("filling a portal", &error);
    }
}

/// Whether the main hand has done it. The other one clicks as well.
pub const fn is_main(which: u32) -> bool {
    which == hand::MAIN
}
