//! Where Nether and End portals lead.

use soulkit::command::kind::Choice;
use soulkit::message::Message;
use soulworlds_core::link::Portal;

use crate::Command;

soulkit::area! { Command: link, list, unlink }

/// The kinds of portals.
const PORTALS: Choice<Portal> = Choice(&[(&["nether"], Portal::Nether), (&["end"], Portal::End)]);

/// All portals of a kind.
fn portals(portal: Portal) -> Message {
    Message::new(match portal {
        Portal::Nether => "link.portals.nether",
        Portal::End => "link.portals.end",
    })
}
