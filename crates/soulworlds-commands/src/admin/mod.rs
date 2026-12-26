//! Administration.

use soulkit::message::{Message, Tone};

use crate::Command;

soulkit::area! { Command: config, confirm, debug, help, reload, usage, version }

pub use config::{SettingOf, configure};
pub use confirm::question;
pub use reload::reload;

/// These settings count only from the next start on.
fn after_restart(keys: &[String]) -> Message {
    let keys = Message::text(keys.join(", ")).tone(Tone::Value);
    Message::new("admin.restart").arg(keys).tone(Tone::Quiet)
}
