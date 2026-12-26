//! Which worlds there are and who is in them.

use crate::Command;

soulkit::area! { Command: generators, who, whoall, worlds }

pub use generators::{BUKKIT, OWN as GENERATORS, in_use as generators_in_use, registered};

/// Players that are named at most, on one line.
const MOST: usize = 50;

/// The names of some players.
fn named(names: &[String]) -> soulkit::message::Message {
    use soulkit::message::Message;

    let shown = Message::listed(names.iter().take(MOST).map(Message::text));
    if names.len() <= MOST {
        return shown;
    }
    Message::new("list.who.more")
        .arg(shown)
        .arg(names.len() - MOST)
}
