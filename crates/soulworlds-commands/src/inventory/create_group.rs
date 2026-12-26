//! `/worlds inventories create-group`: makes a group of worlds.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulkit::message::Message;
use soulworlds_core::group::{Group, Shares, Worlds};
use soulworlds_core::named::Named as _;

use super::kinds::{NewGroup, ShareList, WorldList, unknown};
use super::{change_groups, shares_what};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        name: String = Required(NewGroup),
        worlds: Vec<Worlds> = Required(WorldList),
        shares: Shares = Required(ShareList),
        skip: bool = LongSwitch("skip-exist-check", None),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories create-group", "inv create-group"],
    "soulworlds.inventories.creategroup",
    |given, call| {
        let given = Input::read(given)?;
        let unknown = unknown(&call.own().view, &given.worlds);
        if let Some(name) = unknown.filter(|_| !given.skip) {
            return Err(Message::new("inventory.unknown-world").arg(name).into());
        }
        let mut group = Group::new(&given.name);
        group.worlds = given.worlds;
        group.shares = given.shares;
        let new = group.clone();
        Ok(change_groups(
            call.sender(),
            move |groups| {
                if groups.find(new.name()).is_some() {
                    return Err(Message::new("inventory.group-exists").arg(new.name()));
                }
                // The number of a group whose name was changed in the file.
                if groups.all().iter().any(|own| own.number == new.number) {
                    return Err(Message::new("inventory.group-number").arg(new.name()));
                }
                groups.set(new.clone());
                Ok(())
            },
            move |_, after| {
                let mut lines = vec![shares_what(&group)];
                let mut own = after.worlds().iter().map(|world| &world.entry);
                let first = own.find(|entry| group.has(&entry.name, &entry.key));
                if let Some(first) = first {
                    let name = group.name();
                    lines.push(Message::new("inventory.new-group").arg(Message::typed(format!(
                        "/worlds inventories bulkedit playerprofile clone-world-group @all \
                         world={} group={name}",
                        first.key.short()
                    ))));
                }
                lines
            },
        ))
    },
)
.within(&WORLDS)
.text("inventory.create-group")
.takes(Input::PARAMS);
