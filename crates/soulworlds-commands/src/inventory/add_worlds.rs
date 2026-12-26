//! `/worlds inventories add-worlds`: adds worlds to a group.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulworlds_core::group::Worlds;
use soulkit::message::Message;

use super::change_group;
use super::kinds::{OneGroup, WorldList, unknown};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        group: String = Required(OneGroup),
        worlds: Vec<Worlds> = Required(WorldList),
        skip: bool = LongSwitch("skip-exist-check", None),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories add-worlds", "inv add-worlds"],
    "soulworlds.inventories.addworlds",
    |given, call| {
        let given = Input::read(given)?;
        let unknown = unknown(&call.own().view, &given.worlds);
        if let Some(name) = unknown.filter(|_| !given.skip) {
            return Err(Message::new("inventory.unknown-world").arg(name).into());
        }
        Ok(change_group(call, given.group, move |group| {
            for worlds in &given.worlds {
                if !group.worlds.contains(worlds) {
                    group.worlds.push(worlds.clone());
                }
            }
        }))
    },
)
.within(&WORLDS)
.text("inventory.add-worlds")
.takes(Input::PARAMS);
