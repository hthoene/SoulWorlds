//! Commands that a plugin or a page of a panel runs for somebody: the same lines somebody would type,
//! with the same permissions, checks and questions, and the same questions to other plugins.
//!
//! | File | For |
//! |---|---|
//! | `behalf` | runs one line in the name of somebody |
//! | `trial` | a copy of the worlds that several lines change; it counts if all of them agree |
//! | `lines` | the lines for what shall be different |

mod behalf;
mod lines;
mod trial;

pub use behalf::{Behalf, Stopped};
pub use lines::{Line, group_goes, group_lines, portal_goes, portal_lines, quoted, world_line};
pub use trial::{Committed, Trial};

use std::sync::Arc;

use soulworlds_core::portal::Selected;
use soulworlds_core::work::order::Order;

/// What is different if a plugin or a page runs a command.
#[derive(Clone, Debug, Default)]
pub struct Through {
    /// What is changed, instead of the worlds in force.
    pub trial: Option<Arc<Trial>>,
    /// The order that work belongs to.
    pub order: Option<Arc<Order>>,
    /// The box somebody has named, instead of the one they have selected.
    pub area: Option<Selected>,
}

#[cfg(test)]
mod tests;
