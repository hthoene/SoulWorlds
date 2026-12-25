//! Going somewhere, and the places that have names.

mod kinds;

pub use kinds::{AnyDestination, reading};

use soulkit::command::{Call, Sender};
use soulkit::message::Message;
use soulworlds_core::access::node;

use crate::{Command, SoulWorlds};

soulkit::area! { Command: anchor_delete, anchor_list, anchor_set, check, setspawn, spawn, tp }

/// Followed by the kind of a destination and its name: may go there.
const TELEPORT_SELF: &str = "soulworlds.teleport.self";
/// The same for sending others there.
const TELEPORT_OTHER: &str = "soulworlds.teleport.other";
/// May go to the spawn of the world they are in, perhaps with its name behind.
const SPAWN_SELF: &str = "soulworlds.core.spawn.self";
/// May send others to the spawn of the world these are in.
const SPAWN_OTHER: &str = "soulworlds.core.spawn.other";

/// The permissions that are asked for besides those of the commands, for the server to know.
pub const NODES: &[&str] = &[
    "soulworlds.teleport.self.w",
    "soulworlds.teleport.self.a",
    "soulworlds.teleport.self.e",
    "soulworlds.teleport.self.pl",
    "soulworlds.teleport.self.ca",
    "soulworlds.teleport.self.r",
    "soulworlds.teleport.self.p",
    "soulworlds.teleport.other.w",
    "soulworlds.teleport.other.a",
    "soulworlds.teleport.other.e",
    "soulworlds.teleport.other.pl",
    "soulworlds.teleport.other.ca",
    "soulworlds.teleport.other.r",
    "soulworlds.teleport.other.p",
    SPAWN_SELF,
    SPAWN_OTHER,
];

/// Whether the sender has a permission, and the one with the name behind it if the settings ask
/// for that.
fn has_right(call: &Call<'_, SoulWorlds>, right: &str, name: &str) -> Result<(), Message> {
    let is_finer = call
        .own()
        .view
        .settings
        .teleport
        .use_finer_teleport_permissions;
    let finer = is_finer.then(|| node(right, name));
    let missing = [Some(right.to_owned()), finer]
        .into_iter()
        .flatten()
        .find(|node| !call.may(node));
    missing.map_or(
        Ok(()),
        |node| Err(Message::new("travel.no-right").arg(node)),
    )
}

/// Whether somebody is the sender.
fn is_sender(call: &Call<'_, SoulWorlds>, player: u128) -> bool {
    call.sender() == Sender::Player(player)
}

/// Coordinates as people read them.
pub fn coordinates(at: [f64; 3]) -> String {
    let [x, y, z] = at.map(|axis| (axis * 10.0).round() / 10.0);
    format!("{x}, {y}, {z}")
}
