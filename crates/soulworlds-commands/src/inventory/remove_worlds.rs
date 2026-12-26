//! `/worlds inventories remove-worlds`: takes worlds out of a group.

use soulkit::arguments;
use soulkit::command::Required;
use soulworlds_core::group::Worlds;
use soulkit::message::Message;

use super::change_group;
use super::kinds::{OneGroup, WorldList};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        group: String = Required(OneGroup),
        worlds: Vec<Worlds> = Required(WorldList),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories remove-worlds", "inv remove-worlds"],
    "soulworlds.inventories.removeworlds",
    |given, call| {
        let Input { group, worlds } = Input::read(given)?;
        let is_same = |one: &Worlds, other: &Worlds| one.text().eq_ignore_ascii_case(other.text());
        let own = call.own().view.groups().find(&group);
        let has = |one: &Worlds| {
            let mut own = own.iter().flat_map(|group| &group.worlds);
            own.any(|own| is_same(own, one))
        };
        if let Some(none) = worlds.iter().find(|one| !has(one)) {
            let line = Message::new("inventory.not-in-group").arg(none.text());
            return Err(line.arg(group).into());
        }
        Ok(change_group(call, group, move |group| {
            group.worlds.retain(|own| !worlds.iter().any(|one| is_same(own, one)));
        }))
    },
)
.within(&WORLDS)
.text("inventory.remove-worlds")
.takes(Input::PARAMS);
