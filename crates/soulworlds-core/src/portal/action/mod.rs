//! What a portal does with whoever enters it. A new kind is one file here, its word in
//! [`ActionType`] and its line in [`check`].

pub mod command;
pub mod server;

use soulkit::message::Message;

use super::ActionType;
use crate::destination::Reader;

/// Whether a portal of this kind could do this, or what is wrong with it. Nothing at all is fine.
pub fn check(kind: ActionType, action: &str, reader: &Reader<'_>) -> Result<(), Message> {
    if action.is_empty() {
        return Ok(());
    }
    match kind {
        ActionType::Destination => reader.read(action).map(drop),
        ActionType::Command => command::check(action),
        ActionType::Server => server::check(action),
    }
}
