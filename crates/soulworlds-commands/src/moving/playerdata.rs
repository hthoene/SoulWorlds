//! `/worlds inventories playerdata import`: takes over what players have in files of another server.

use soulkit::arguments;
use soulkit::command::kind::Word;
use soulkit::command::{Caller, LongSwitch, Optional, Outcome, Required};
use soulworlds_core::name::Key;

use crate::seen::asker;
use crate::kind::KnownWorld;
use crate::{Command, Moving, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorld),
        folder: Option<String> = Optional(Word),
        replaces: bool = LongSwitch("replace", None),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories playerdata import"],
    "soulworlds.inventories.importplayerdata",
    |given, call| {
        let Input {
            world,
            folder,
            replaces,
        } = Input::read(given)?;
        let asker = asker(call.caller());
        let what = Moving::PlayerData {
            world,
            folder,
            replaces,
        };
        Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
            Ok(caller.own().server.take_over(what, asker)?.into())
        }))
    },
)
.within(&WORLDS)
.text("moving.playerdata")
.takes(Input::PARAMS);
