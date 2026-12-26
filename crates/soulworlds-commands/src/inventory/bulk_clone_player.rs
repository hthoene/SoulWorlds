//! `/worlds inventories bulkedit playerprofile clone-player`: gives players what another one has.

use soulkit::arguments;
use soulkit::command::players::{Everyone, PlayerNames, SomePlayers};
use soulkit::command::{LongSwitch, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::group::Mode;

use super::kinds::{Many, ManyPlayers, Modes, Owners, WorldsAndGroups};
use super::{check_modes, ask_and_do, check_open, nothing_meant};
use crate::seen::asker;
use crate::{Command, Edit, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        from: PlayerNames = Required(SomePlayers(Everyone::No, 1)),
        to: Many = Required(ManyPlayers),
        of: Owners = Required(WorldsAndGroups),
        modes: Option<Vec<Mode>> = Optional(Modes),
        with_worlds: bool = LongSwitch("include-groups-worlds", Some('i')),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories bulkedit playerprofile clone-player", "inv bulkedit playerprofile clone-player"],
    "soulworlds.inventories.bulkedit",
    |given, call| {
        let given = Input::read(given)?;
        let modes = given.modes.unwrap_or_default();
        check_modes(call, &modes)?;
        check_open(call)?;
        let view = &call.own().view;
        let (of, place) = (given.of.find(view, given.with_worlds)?, given.of.shown(view));
        let (agreement, asker) = (call.agreement(), asker(call.caller()));
        let to = given.to;
        given.from.look_up(call.caller(), move |players, caller| {
            let from = players.known.first().ok_or_else(nothing_meant)?;
            let ask = |who| {
                let line = Message::new("inventory.bulk.clone-player");
                line.arg(who).arg(place).arg(from.shown())
            };
            let from = from.id;
            let edit = Edit::Copy { from, of, modes };
            ask_and_do(caller, (agreement, asker), to, ask, edit)
        })
    },
)
.within(&WORLDS)
.text("inventory.clone-player")
.takes(Input::PARAMS);
