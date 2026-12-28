//! Making worlds, and having them loaded or not. These commands read what was typed and hand an
//! operation over; what it needs and what refuses it stands in `soulworlds_core::work`.

use std::time::Duration;

use soulkit::command::{Call, Failure, Outcome};
use soulkit::message::Message;
use soulworlds_core::view::World;
use soulworlds_core::work::{Operation, People};

use crate::seen::asker;
use crate::{Command, SoulWorlds};

mod generator;
pub(crate) mod new;

soulkit::area! { Command: create, import, load, remove, unload }

/// Hands an operation over and answers that it has begun. Its end is told by whoever does it.
pub(crate) fn begin(
    call: &Call<'_, SoulWorlds>,
    operation: impl Operation + 'static,
    begun: &'static str,
    name: &str,
) -> Result<Outcome<SoulWorlds>, Failure> {
    begin_and_say(call, operation, Message::new(begun).arg(name), None)
}

/// The same with another line behind it.
fn begin_and_say(
    call: &Call<'_, SoulWorlds>,
    operation: impl Operation + 'static,
    begun: Message,
    more: Option<Message>,
) -> Result<Outcome<SoulWorlds>, Failure> {
    call.own().work(Box::new(operation), asker(call.caller()))?;
    let lines = std::iter::once(begun).chain(more);
    Ok(lines.collect::<Vec<_>>().into())
}

/// Says from when the state is that a world has on the disk, for one that goes without being saved.
fn state_on_disk(call: &Call<'_, SoulWorlds>, world: &World) -> Option<Message> {
    if is_unloaded(world) {
        return None;
    }
    let server = &call.own().server;
    // Whoever does not know it says nothing about it.
    let saved = server.last_save(&world.entry.key).ok()?;
    Some(saved.map_or_else(
        || Message::new("world.unload.never-saved"),
        |saved| {
            let ago = Duration::from_secs(server.now().saturating_sub(saved));
            Message::new("world.unload.saved").arg(Message::ago(ago))
        },
    ))
}

/// What `--remove-players` says.
pub(crate) const fn people(leave: bool) -> People {
    if leave { People::Leave } else { People::Stay }
}

fn is_loaded(world: &World) -> bool {
    !is_unloaded(world)
}

const fn is_unloaded(world: &World) -> bool {
    matches!(world.status, soulworlds_core::view::Status::Unloaded(_))
}
