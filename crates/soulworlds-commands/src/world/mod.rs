//! Making worlds, and having them loaded or not. These commands read what was typed and hand an
//! operation over; what it needs and what refuses it stands in `soulworlds_core::work`.

use soulkit::command::{Call, Failure, Outcome};
use soulkit::message::Message;
use soulworlds_core::view::World;
use soulworlds_core::work::{Operation, People};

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
    let server = &call.own().server;
    server.work(Box::new(operation), call.sender())?;
    Ok(Message::new(begun).arg(name).into())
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
