//! `/worlds inventories check-group-conflicts`: groups that share the same in the same world.

use soulkit::message::Message;

use super::found;
use crate::{Command, WORLDS};

pub const COMMAND: Command = Command::new(
    &["inventories check-group-conflicts", "inv check-group-conflicts"],
    "soulworlds.inventories.checkgroupconflict",
    |_, call| {
        let all = found(&call.own().view).into_iter().map(|one| {
            Message::new("group.conflict")
                .arg(&*one.world)
                .arg(&*one.first)
                .arg(&*one.second)
                .arg(one.shares.names().join(", "))
        });
        let mut lines: Vec<_> = all.collect();
        if lines.is_empty() {
            lines.push(Message::new("inventory.check.none"));
        }
        Ok(lines.into())
    },
)
.within(&WORLDS)
.text("inventory.check");
