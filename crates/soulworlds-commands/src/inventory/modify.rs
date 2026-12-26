//! `/worlds inventories modify`: the same menu, to take items out and put some in.

use soulkit::arguments;
use soulkit::command::players::{Everyone, PlayerNames, SomePlayers};
use soulkit::command::{LongSwitch, Optional, Required};
use soulworlds_core::group::Mode;

use super::kinds::{OneMode, OnePlace, Place};
use super::view::show;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        player: PlayerNames = Required(SomePlayers(Everyone::No, 1)),
        place: Place = Required(OnePlace),
        mode: Option<Mode> = Optional(OneMode),
        ender_chest: bool = LongSwitch("ender-chest", Some('e')),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories modify", "inv modify"],
    "soulworlds.inventories.view.modify",
    |given, call| {
        let given = Input::read(given)?;
        show(call, given.player, (given.place, given.mode, given.ender_chest), true)
    },
)
.within(&WORLDS)
.text("inventory.modify")
.takes(Input::PARAMS);
