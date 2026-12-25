//! What other plugins hear, read and claim of worlds, as texts that need no version in common with
//! them.
//!
//! | File | For |
//! |---|---|
//! | `event` | the data of SoulWorlds' own events |
//! | `claim` | worlds another plugin looks after itself |
//! | `placeholder` | the values of the placeholders `%soulworlds_…%` |

mod claim;
mod event;
mod placeholder;

pub use claim::{Claim, Claims};
pub use event::{ASK, Deed, Lines, What, World, ask, changes, travelled, used};
pub use placeholder::{Around, Asked, Placeholder};
