//! `/worlds inventories view`: shows what a player has in a world, wherever they are.

use soulkit::arguments;
use soulkit::command::players::{Everyone, PlayerNames, SomePlayers};
use soulkit::command::run::Answer;
use soulkit::command::{Call, LongSwitch, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::group::Mode;

use super::kinds::{OneMode, OnePlace, Place};
use super::{check_modes, nothing_meant};
use crate::Show;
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
    &["inventories view", "inv view"],
    "soulworlds.inventories.view",
    |given, call| {
        let given = Input::read(given)?;
        show(call, given.player, (given.place, given.mode, given.ender_chest), false)
    },
)
.within(&WORLDS)
.text("inventory.view")
.takes(Input::PARAMS);

/// Opens the menu for whoever has typed it.
pub fn show(
    call: &Call<'_, SoulWorlds>,
    player: PlayerNames,
    (place, mode, is_ender_chest): (Place, Option<Mode>, bool),
    can_change: bool,
) -> Answer<SoulWorlds> {
    let viewer = call.player()?;
    check_modes(call, mode.as_slice())?;
    if place.of.is_empty() {
        return Err(Message::new("inventory.not-kept").arg(place.name).into());
    }
    player.look_up(call.caller(), move |players, caller| {
        let player = players.known.first().ok_or_else(nothing_meant)?;
        let show = Show {
            player: player.id,
            name: player.shown(),
            place: place.name,
            of: place.of,
            mode,
            is_ender_chest,
            can_change,
        };
        caller.own().inventories.show(viewer, show);
        Ok(Vec::new().into())
    })
}
