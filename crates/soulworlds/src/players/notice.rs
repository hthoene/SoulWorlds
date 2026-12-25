//! What the console is told about separate inventories at the start: other plugins that keep them apart
//! as well, and groups that want the same share of the same world.

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::plugins;
use soulworlds_core::group;

use crate::worlds::Worlds;

/// Plugins that keep inventories of worlds apart, by their id in small letters without signs.
const OTHERS: &[&str] = &[
    "multiinv",
    "multiverseinventories",
    "myworlds",
    "perworldinventories",
    "perworldinventory",
    "worldinventories",
];
/// So many conflicts are named one by one.
const MOST: usize = 10;

/// Says what is different from now on to somebody who has it for the first time.
pub fn first(worlds: &Worlds) {
    if worlds.read().has_inventories {
        worlds.tell(Sender::Console, Message::new("players.first"));
    }
}

/// Names other plugins that would exchange the same inventories.
pub fn others(worlds: &Worlds) {
    if !worlds.read().has_inventories {
        return;
    }
    for (id, _) in plugins().unwrap_or_default() {
        if is_other(&id) {
            let line = Message::new("players.other-plugin").arg(Message::text(id));
            worlds.tell(Sender::Console, line.tone(Tone::Error));
        }
    }
}

fn is_other(id: &str) -> bool {
    let id = id.chars().filter(char::is_ascii_alphanumeric);
    let id: String = id.map(|sign| sign.to_ascii_lowercase()).collect();
    OTHERS.contains(&&*id)
}

/// Names groups that share the same in the same world.
pub fn conflicts(worlds: &Worlds) {
    let view = worlds.view();
    if !view.has_inventories {
        return;
    }
    let all = view.worlds().iter();
    let all = all.map(|world| (&*world.entry.name, &world.entry.key));
    let found = group::conflicts(view.groups(), all);
    for one in found.iter().take(MOST) {
        let line = Message::new("group.conflict").arg(Message::text(one.world.clone()));
        let line = line.arg(Message::text(one.first.clone()));
        let line = line.arg(Message::text(one.second.clone()));
        let line = line.arg(Message::text(one.shares.names().join(", ")));
        worlds.tell(Sender::Console, line.tone(Tone::Error));
    }
    if found.len() > MOST {
        let line = Message::new("group.more-conflicts").arg(found.len() - MOST);
        worlds.tell(Sender::Console, line.tone(Tone::Error));
    }
}

#[cfg(test)]
mod tests {
    use super::is_other;

    #[test]
    fn other_plugins_are_known_however_their_name_is_written() {
        assert!(is_other("Multiverse-Inventories") && is_other("per_world_inventory"));
        assert!(!is_other("soulworlds"));
    }
}
