//! `/worlds inventories remove-shares`: lets the worlds of a group have more for themselves.

use soulkit::arguments;
use soulkit::command::Required;
use soulworlds_core::group::Shares;

use super::change_group;
use super::kinds::{OneGroup, ShareList};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        group: String = Required(OneGroup),
        shares: Shares = Required(ShareList),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories remove-shares", "inv remove-shares"],
    "soulworlds.inventories.removeshares",
    |given, call| {
        let Input { group, shares } = Input::read(given)?;
        Ok(change_group(call, group, move |group| {
            group.shares = group.shares - shares;
        }))
    },
)
.within(&WORLDS)
.text("inventory.remove-shares")
.takes(Input::PARAMS);
