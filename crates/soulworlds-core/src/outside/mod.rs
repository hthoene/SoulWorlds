//! What other plugins hear, read and claim of worlds, as texts that need no version in common with
//! them.
//!
//! | File | For |
//! |---|---|
//! | `event` | the data of SoulWorlds' own events |
//! | `following` | who has not yet followed what was told |
//! | `claim` | worlds another plugin looks after itself |
//! | `question` | which of them are being asked, and why they refuse |
//! | `placeholder` | the values of the placeholders `%soulworlds_…%` |

mod claim;
mod event;
mod following;
mod placeholder;
mod question;

pub use claim::{Claim, Claims};
pub use event::{ASK, Deed, Lines, What, World, ask, changes, dressed, travelled, used};
pub use following::Following;
pub use placeholder::{Around, Asked, Placeholder};
pub use question::Questions;
