//! `/worlds portals wand`: gives the tool that selects a box.

use crate::{Command, WORLDS};

pub const COMMAND: Command = Command::new(
    &["portals wand", "p wand"],
    "soulworlds.portal.givewand",
    |_, call| Ok(call.own().portals.give_wand(call.player()?)?.into()),
)
.within(&WORLDS)
.text("portal.wand");
