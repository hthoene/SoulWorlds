//! What becomes of the vehicle of somebody who goes, and of those who ride on them:
//! `teleport.passenger-mode`.

use soulkit_server::sdk::{Ctx, Location, Owner, Player, Result, Uuid, World, raw, scheduler};
use soulworlds_core::settings::PassengerMode;

/// Lets go of what stays behind. Answers whether something is left that has to be taken along. On
/// the owner of the player.
pub fn part(ctx: &Ctx<'_>, player: Uuid, mode: PassengerMode, is_same: bool) -> Result<bool> {
    let me = ctx.entity(player);
    if mode.drops_passengers() {
        for rider in me.passengers()? {
            ctx.entity(rider).dismount()?;
        }
    }
    if mode.drops_vehicle() && me.vehicle()?.is_some() {
        me.dismount()?;
    }
    if !mode.keeps() {
        return Ok(false);
    }
    let is_me = |one: Uuid| one.to_u128() == player.to_u128();
    let first = lowest(ctx, player)?;
    let mut open = vec![first];
    while let Some(one) = open.pop() {
        for rider in ctx.entity(one).passengers()? {
            // Nobody has asked whether other players may go to that world.
            if !is_me(rider) && !is_same && Player::new(rider).position().is_ok() {
                ctx.entity(rider).dismount()?;
            } else {
                open.push(rider);
            }
        }
    }
    Ok(!is_me(first) || !me.passengers()?.is_empty())
}

/// Takes a player there together with the vehicle and those who ride along.
pub fn carry(player: Uuid, to: Location) -> Result<()> {
    let is_same = World(Player::new(player).position()?.world) == World(to.world);
    // Only while no world ticks can a vehicle change its world.
    let owner = if is_same {
        Owner::of_entity(player)
    } else {
        Owner::Exclusive
    };
    scheduler::run_on(owner, 0, move |ctx| {
        let first = lowest(ctx, player)?;
        if is_same {
            raw::entities::teleport_with(ctx, first, &to, 0)
        } else {
            raw::entities::move_now(ctx, first, &to, 0)
        }
    })?;
    Ok(())
}

/// What carries all the others.
fn lowest(ctx: &Ctx<'_>, mut one: Uuid) -> Result<Uuid> {
    while let Some(vehicle) = ctx.entity(one).vehicle()? {
        one = vehicle;
    }
    Ok(one)
}
