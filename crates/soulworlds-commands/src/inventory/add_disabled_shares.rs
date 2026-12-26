//! `/worlds inventories add-disabled-shares`: lets a group leave shares alone.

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
    &["inventories add-disabled-shares", "inv add-disabled-shares"],
    "soulworlds.inventories.adddisabledshares",
    |given, call| {
        let Input { group, shares } = Input::read(given)?;
        Ok(change_group(call, group, move |group| {
            group.disabled = group.disabled | shares;
        }))
    },
)
.within(&WORLDS)
.text("inventory.add-disabled-shares")
.takes(Input::PARAMS);
