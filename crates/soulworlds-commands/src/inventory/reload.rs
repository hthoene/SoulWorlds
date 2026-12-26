//! `/worlds inventories reload`: reads all files again, those of the groups among them.

use crate::admin::reload;
use crate::{Command, WORLDS};

pub const COMMAND: Command = Command::new(
    &["inventories reload", "inv reload"],
    "soulworlds.inventories.reload",
    |_, _| {
        Ok(reload())
    },
)
.within(&WORLDS)
.text("inventory.reload");
