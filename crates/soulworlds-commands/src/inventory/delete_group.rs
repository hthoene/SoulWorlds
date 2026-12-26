//! `/worlds inventories delete-group`: takes a group away. Its worlds begin with a copy of what players had in it.

use soulkit::arguments;
use soulkit::command::Required;
use soulkit::message::Message;

use super::change_groups;
use super::kinds::OneGroup;
use crate::{Command, SoulWorlds, WORLDS};
use crate::question;

arguments! {
    struct Input for SoulWorlds {
        group: String = Required(OneGroup),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories delete-group", "inv delete-group"],
    "soulworlds.inventories.deletegroup",
    |given, call| {
        let name = Input::read(given)?.group;
        let settings = &call.own().view.settings;
        let why = Message::new("inventory.delete-group.sure").arg(&*name);
        call.confirm(question(settings, why, &name))?;
        let gone = Message::new("inventory.delete-group.done").arg(&*name);
        Ok(change_groups(
            call.sender(),
            move |groups| {
                groups.take(&name);
                Ok(())
            },
            move |_, _| vec![gone],
        ))
    },
)
.within(&WORLDS)
.text("inventory.delete-group")
.takes(Input::PARAMS);
