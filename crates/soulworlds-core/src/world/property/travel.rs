//! The game's own portals in a world.

use super::kind::{Decimal, OneOf, Unset};
use super::{Properties, properties};

/// Which portals may be lit or completed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PortalForm {
    /// Both kinds.
    #[default]
    All,
    /// None at all.
    None,
    /// Those to the Nether.
    Nether,
    /// Those to the End.
    End,
}

const FORMS: OneOf<PortalForm> = OneOf(&[
    ("all", PortalForm::All),
    ("none", PortalForm::None),
    ("nether", PortalForm::Nether),
    ("end", PortalForm::End),
]);

properties! {
    /// The game's own portals in a world.
    pub struct Travel of Properties, |at| at.travel, {
        /// Which of the game's portals can be lit or completed here: all, none, nether or end.
        portal_form: PortalForm = PortalForm::All => FORMS,
        /// What one block here is worth on the way through a Nether portal. @unset: 8 in a Nether,
        /// 1 elsewhere.
        // The bounds are those of the game.
        scale: Option<f64> = None => Unset(Decimal(0.000_01, 30_000_000.0)),
    }
}
