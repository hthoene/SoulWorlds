//! `/worlds inventories bulkedit undo`: takes back the last change of many players.

use soulkit::command::{Caller, Outcome};
use soulkit::message::Message;
use soulworlds_core::carried::changes::What;

use crate::{Command, Edit, SoulWorlds, WORLDS, question};

pub const COMMAND: Command = Command::new(
    &["inventories bulkedit undo", "inv bulkedit undo"],
    "soulworlds.inventories.bulkedit",
    |_, call| {
        let (agreement, sender) = (call.agreement(), call.sender());
        Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
            let own = caller.own();
            let last = own.inventories.last_change();
            let last = last.ok_or_else(|| Message::new("inventory.undo.nothing"))?;
            let minutes = own.server.now().saturating_sub(last.made) / 60;
            let why = Message::new("inventory.undo.sure").arg(minutes);
            agreement.confirm(question(&own.view.settings, why, last.number))?;
            let undo = Edit::Change(What::Undo(last.number));
            own.inventories.change_all(last.who.clone(), undo, sender)?;
            Ok(Message::new("inventory.undo.begun").into())
        }))
    },
)
.within(&WORLDS)
.text("inventory.undo");
