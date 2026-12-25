//! `/worlds portals remove`: takes a portal away. Its blocks stay, unless the settings say
//! otherwise.

use soulkit::arguments;
use soulkit::command::Required;
use soulkit::message::Message;
use soulworlds_core::portal::Portal;

use super::change;
use super::kinds::OnePortal;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        portal: Portal = Required(OnePortal),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals remove", "p remove"],
    "soulworlds.portal.remove",
    |given, call| {
        let portal = Input::read(given)?.portal;
        let mut taken = None;
        change(call, &mut |view| {
            taken = view.change_portals(|all| all.take(&portal.name));
            Ok(())
        })?;
        let gone = || Message::new("portal.none").arg(&*portal.name);
        let taken = taken.ok_or_else(gone)?;
        let creation = &call.own().view.settings.portals.portal_creation;
        if creation.clear_on_remove && taken.filling.is_some() {
            call.own().portals.clear(&taken);
        }
        Ok(Message::new("portal.removed").arg(&*taken.name).into())
    },
)
.within(&WORLDS)
.text("portal.remove")
.takes(Input::PARAMS);
