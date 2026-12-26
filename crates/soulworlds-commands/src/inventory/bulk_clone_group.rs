//! `/worlds inventories bulkedit playerprofile clone-world-group`: gives worlds and groups what many players have in another one.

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
        from: Owners = Required(WorldsAndGroups),
        to: Owners = Required(WorldsAndGroups),
        modes: Option<Vec<Mode>> = Optional(Modes),
        with_worlds: bool = LongSwitch("include-groups-worlds", Some('i')),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories bulkedit playerprofile clone-world-group", "inv bulkedit playerprofile clone-world-group"],
    "soulworlds.inventories.bulkedit",
    |given, call| {
        let given = Input::read(given)?;
        let modes = given.modes.unwrap_or_default();
        check_modes(call, &modes)?;
        let view = &call.own().view;
        let from = given.from.find(view, false)?.unwrap_or_default();
        let to = given.to.find(view, given.with_worlds)?.unwrap_or_default();
        let ([from], false) = (&*from, to.is_empty()) else {
            return Err(Message::new("inventory.bulk.one-source").into());
        };
        if to.contains(from) {
            return Err(Message::new("inventory.bulk.itself").into());
        }
        let what = What::Copy {
            from: *from,
            to: to.into_iter().map(|own| (own, Shares::ALL)).collect(),
            modes,
        };
        let (source, place) = (given.from.shown(view), given.to.shown(view));
        let ask = |who| {
            let line = Message::new("inventory.bulk.clone-group").arg(place);
            line.arg(who).arg(source)
        };
        for_many(call, given.players, ask, Edit::Change(what))
    },
)
.within(&WORLDS)
.text("inventory.clone-world-group")
.takes(Input::PARAMS);
