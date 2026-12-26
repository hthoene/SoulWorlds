//! `/worlds inventories bulkedit playerprofile clear`: empties sets of many players.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::carried::changes::What;
use soulworlds_core::group::{Mode, Shares};

use super::kinds::{Many, ManyPlayers, Modes, Owners, WorldsAndGroups};
use super::{check_modes, for_many};
use crate::{Command, Edit, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        players: Many = Required(ManyPlayers),
        of: Owners = Required(WorldsAndGroups),
        modes: Option<Vec<Mode>> = Optional(Modes),
        with_worlds: bool = LongSwitch("include-groups-worlds", Some('i')),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories bulkedit playerprofile clear", "inv bulkedit playerprofile clear"],
    "soulworlds.inventories.bulkedit",
    |given, call| {
        let given = Input::read(given)?;
        let modes = given.modes.unwrap_or_default();
        check_modes(call, &modes)?;
        let view = &call.own().view;
        let what = What::Clear {
            of: given.of.find(view, given.with_worlds)?,
            shares: Shares::ALL,
            modes,
        };
        let place = given.of.shown(view);
        let ask = |who| Message::new("inventory.bulk.clear").arg(who).arg(place);
        for_many(call, given.players, ask, Edit::Change(what))
    },
)
.within(&WORLDS)
.text("inventory.clear")
.takes(Input::PARAMS);
