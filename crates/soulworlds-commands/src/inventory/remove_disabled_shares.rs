//! `/worlds inventories remove-disabled-shares`: lets a group care for shares again.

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
    &["inventories remove-disabled-shares", "inv remove-disabled-shares"],
    "soulworlds.inventories.removedisabledshares",
    |given, call| {
        let Input { group, shares } = Input::read(given)?;
        Ok(change_group(call, group, move |group| {
            group.disabled = group.disabled - shares;
        }))
    },
)
.within(&WORLDS)
.text("inventory.remove-disabled-shares")
.takes(Input::PARAMS);
