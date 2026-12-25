//! Safe ground beside a portal, for whoever it does not take at once.
//!
//! Below a portal there may be lava or nothing at all, and whoever waits in it, or is refused, falls.
//! So they are put down beside it before anything is asked, and whatever comes of the journey, also
//! that they leave the server, finds them there. Nothing has to be taken back afterwards.

use soulkit::place::{Block, Footing, Ground, Search, Wish, find};
use soulkit::pos::BlockPos;
use soulkit_server::sdk::{Ctx, Location, Result, Uuid, Vec3, World};
use soulkit_server::travel::Land;
use soulkit_server::worlds;

/// Somewhere around a portal there is what one has come from.
const AROUND: Search = Search {
    across: Search::MOST_ACROSS,
    up_down: 16,
    footing: Footing::Safe,
};
/// Nobody falls farther in a tick, so whoever has met a portal is no farther below it.
const FALL: i32 = 4;

/// Puts somebody or something with all its riders beside the portal they are in, on the owner of
/// their world. Only loaded blocks count; without safe ground they stay where they are. `is_portal`
/// knows the blocks of the portal.
pub fn put_beside(ctx: &Ctx<'_>, one: Uuid, is_portal: impl Fn(BlockPos) -> bool) -> Result<()> {
    let being = ctx.entity(one);
    // They may walk into it again at once, and nobody would be asked while it rests.
    being.set_portal_cooldown(0)?;
    let at = being.location()?;
    let BlockPos { x, y, z } = worlds::block(at.pos);
    let mut floor = met(at.pos, &is_portal).unwrap_or(y);
    while is_portal(BlockPos::new(x, floor.saturating_sub(1), z)) {
        floor -= 1;
    }
    let ground = Beside {
        land: Land::new(ctx, World(at.world)),
        is_portal,
        floor,
    };
    let wish = Wish {
        x,
        y: Some(floor),
        z,
    };
    let Some(found) = find(&ground, wish, AROUND) else {
        return Ok(());
    };
    being.teleport(&Location {
        pos: Vec3 {
            x: f64::from(found.x) + 0.5,
            y: found.y.into(),
            z: f64::from(found.z) + 0.5,
        },
        ..at
    })?;
    // The fall has ended here.
    being.set_fall_distance(0.0)
}

/// The height of the portal block that somebody at a place is in, or has just fallen through.
pub fn met(at: Vec3, is_portal: impl Fn(BlockPos) -> bool) -> Option<i32> {
    let BlockPos { x, y, z } = worlds::block(at);
    let mut heights = y..=y.saturating_add(FALL);
    heights.find(|&y| is_portal(BlockPos::new(x, y, z)))
}

/// The land without the portal, and without what lies below it.
struct Beside<'a, P> {
    land: Land<'a>,
    is_portal: P,
    /// The lowest height one may stand at.
    floor: i32,
}

impl<P: Fn(BlockPos) -> bool> Ground for Beside<'_, P> {
    fn limits(&self) -> Option<[i32; 2]> {
        self.land.limits()
    }

    fn has_column(&self, x: i32, z: i32) -> bool {
        self.land.has_column(x, z)
    }

    fn top(&self, x: i32, z: i32) -> Option<i32> {
        self.land.top(x, z)
    }

    fn block(&self, at: BlockPos) -> Block {
        if at.y < self.floor - 1 {
            Block::Open
        } else if (self.is_portal)(at) {
            Block::Thorny
        } else {
            self.land.block(at)
        }
    }
}
