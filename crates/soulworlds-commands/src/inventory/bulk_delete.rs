//! `/worlds inventories bulkedit playerprofile delete`: empties one share of many players.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::carried::changes::What;
use soulworlds_core::group::{Mode, Shares};

use super::kinds::{Many, ManyPlayers, Modes, Owners, ShareList, WorldsAndGroups};
use super::{check_modes, for_many};
use crate::{Command, Edit, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        shares: Shares = Required(ShareList),
        players: Many = Required(ManyPlayers),
        of: Owners = Required(WorldsAndGroups),
        modes: Option<Vec<Mode>> = Optional(Modes),
        with_worlds: bool = LongSwitch("include-groups-worlds", Some('i')),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories bulkedit playerprofile delete", "inv bulkedit playerprofile delete"],
    "soulworlds.inventories.bulkedit",
    |given, call| {
        let given = Input::read(given)?;
        let modes = given.modes.unwrap_or_default();
        check_modes(call, &modes)?;
        let view = &call.own().view;
        let what = What::Clear {
            of: given.of.find(view, given.with_worlds)?,
            shares: given.shares,
            modes,
        };
        let (place, shares) = (given.of.shown(view), given.shares.names().join(", "));
        let ask = |who| {
            let line = Message::new("inventory.bulk.delete").arg(shares);
            line.arg(who).arg(place)
        };
        for_many(call, given.players, ask, Edit::Change(what))
    },
)
.within(&WORLDS)
.text("inventory.delete")
.takes(Input::PARAMS);
