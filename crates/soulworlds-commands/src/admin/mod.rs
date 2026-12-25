//! Administration.

use soulkit::message::{Message, Tone};

use crate::Command;

soulkit::area! { Command: config, reload, version }

/// These settings count only from the next start on.
fn after_restart(keys: &[String]) -> Message {
    let keys = Message::text(keys.join(", ")).tone(Tone::Value);
    Message::new("admin.restart").arg(keys).tone(Tone::Quiet)
}
