//! `/worlds anchor delete`: takes the name from a place.

use soulkit::arguments;
use soulkit::command::Required;
use soulkit::message::Message;

use super::kinds::OneAnchor;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        name: Box<str> = Required(OneAnchor),
    }
}

pub const COMMAND: Command = Command::new(
    &["anchor delete"],
    "soulworlds.core.anchor.delete",
    |given, call| {
        let name = Input::read(given)?.name;
        let mut is_closed = false;
        call.own().server.change(call.sender(), &mut |view| {
            is_closed = view.anchors.is_closed;
            if !is_closed {
                view.anchors.take(&name);
            }
        });
        if is_closed {
            return Err(Message::new("travel.anchor.closed").into());
        }
        Ok(Message::new("travel.anchor.deleted").arg(&*name).into())
    },
)
.within(&WORLDS)
.text("travel.anchor.delete-command")
.takes(Input::PARAMS);
