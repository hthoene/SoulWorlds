//! The platform on which one arrives in an End.

use soulkit_server::sdk::abi::blocks::destroy_flag;
use soulkit_server::sdk::abi::item_stack::EMPTY;
use soulkit_server::sdk::{BlockPos, BlockState, Ctx, Result, Uuid, Vec3, World, raw};

/// Where players stand on it.
pub const FOOT: Vec3 = Vec3 {
    x: 100.5,
    y: 49.0,
    z: 0.5,
};
/// Where everything else appears.
pub const ABOVE: Vec3 = Vec3 { y: 50.0, ..FOOT };

/// Its two chunks and the rows of it that lie in them.
const CHUNKS: [(i32, [i32; 2]); 2] = [(-1, [-2, -1]), (0, [0, 2])];
const CHUNK_X: i32 = 6;
const WIDTH: [i32; 2] = [98, 102];
const FLOOR: i32 = 48;
/// The highest block that has to be free.
const TOP: i32 = 51;

/// Builds it where its chunks are loaded.
pub fn build(ctx: &Ctx<'_>, world: World, drops: bool) -> Result<()> {
    CHUNKS
        .iter()
        .try_for_each(|(_, rows)| rows_of(ctx, world, *rows, drops))
}

/// Loads its chunks without a tick that waits, builds it, and goes on.
pub fn prepare(world: World, drops: bool, then: impl FnOnce() + Send + 'static) -> Result<()> {
    let [(first, rows), (second, others)] = CHUNKS;
    world.request_chunk(CHUNK_X, first, true, move |ctx| {
        rows_of(ctx, world, rows, drops)?;
        world.request_chunk(CHUNK_X, second, true, move |ctx| {
            rows_of(ctx, world, others, drops)?;
            then();
            Ok(())
        })?;
        Ok(())
    })?;
    Ok(())
}

fn rows_of(ctx: &Ctx<'_>, world: World, rows: [i32; 2], drops: bool) -> Result<()> {
    let (floor, air) = (
        BlockState::parse("minecraft:obsidian")?,
        BlockState::parse("minecraft:air")?,
    );
    let [first, last] = rows;
    let [left, right] = WIDTH;
    let level = ctx.world(world.0);
    for z in first..=last {
        for x in left..=right {
            for y in FLOOR..=TOP {
                let pos = BlockPos { x, y, z };
                let wanted = if y == FLOOR { floor } else { air };
                if level.block(pos)? == wanted {
                    continue;
                }
                if drops {
                    let (hand, nobody) = (EMPTY, Uuid::NIL);
                    raw::blocks::destroy(
                        ctx,
                        world.0,
                        pos,
                        hand,
                        nobody,
                        destroy_flag::DROP_ITEMS,
                    )?;
                }
                level.set_block(pos, wanted)?;
            }
        }
    }
    Ok(())
}
