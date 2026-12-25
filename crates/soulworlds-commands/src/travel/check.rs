//! `/worlds check`: whether the sender could go somewhere, and if not, why.

use soulkit::arguments;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;
use soulworlds_core::destination::Read;

use super::kinds::AnyDestination;
use super::{TELEPORT_SELF, has_right};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        destination: Read = Required(AnyDestination),
    }
}

pub const COMMAND: Command = Command::new(&["check"], "soulworlds.core.check", |given, call| {
    let to = Input::read(given)?.destination;
    let player = call.player()?;
    let right = format!("{TELEPORT_SELF}.{}", to.kind());
    has_right(call, &right, &to.name(&call.own().view))?;
    call.own().travel.check(player, to);
    Ok(Outcome::Reply(Vec::<Message>::new()))
})
.within(&WORLDS)
.player()
.text("travel.check")
.takes(Input::PARAMS);
