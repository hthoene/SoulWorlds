//! `/worlds inventories add-shares`: lets a group share more.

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
    &["inventories add-shares", "inv add-shares"],
    "soulworlds.inventories.addshares",
    |given, call| {
        let Input { group, shares } = Input::read(given)?;
        Ok(change_group(call, group, move |group| {
            group.shares = group.shares | shares;
        }))
    },
)
.within(&WORLDS)
.text("inventory.add-shares")
.takes(Input::PARAMS);
