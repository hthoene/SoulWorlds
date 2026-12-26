//! `/worlds inventories toggle`: switches an optional share on or off.

use soulkit::arguments;
use soulkit::command::Required;
use soulkit::command::{Caller, Outcome};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulworlds_core::group::Share;

use super::kinds::OptionalShare;
use crate::{Command, SoulWorlds, WORLDS};

const SETTING: &str = "inventories.share-handling.active-optional-shares";

arguments! {
    struct Input for SoulWorlds {
        share: Share = Required(OptionalShare),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories toggle", "inv toggle"],
    "soulworlds.inventories.toggle",
    |given, call| {
        let share = Input::read(given)?.share;
        let set = &call.own().view.settings.inventories.share_handling;
        let mut on = set.active_optional_shares.clone();
        let was_on = on.contains(&share);
        on.retain(|own| *own != share);
        if !was_on {
            on.push(share);
        }
        let on: Vec<_> = on.into_iter().map(Share::name).collect();
        let on = format!("{on:?}");
        Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
            if let Err(problems) = caller.own().files.configure(SETTING, &on) {
                let lines: Vec<_> = problems.iter().map(Problem::message).collect();
                return Ok(lines.into());
            }
            let key = if was_on {
                "inventory.toggle.off"
            } else {
                "inventory.toggle.on"
            };
            Ok(Message::new(key).arg(share.name()).into())
        }))
    },
)
.within(&WORLDS)
.text("inventory.toggle")
.takes(Input::PARAMS);
