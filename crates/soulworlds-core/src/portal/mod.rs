//! Portals: boxes in a world that do something with whoever enters them.
//!
//! | Module | For |
//! |---|---|
//! | `rules` | what holds for a portal and can be changed |
//! | `table` | which portal a block belongs to, found by chunk |
//! | `area` | boxes as they are typed |
//! | `action` | what a portal does, one file for each kind |
//! | `filling` | what a portal is filled with |

pub mod action;
mod area;
mod filling;
mod rules;
mod table;

use soulkit::message::Message;
use soulkit::pos::BlockBox;
use soulkit::price::Price;

pub use area::{Selected, area_text, is_there, read_location, selected};
pub use filling::{Filling, pieces};
pub use rules::{ActionType, Rules, find};
pub use table::Table;

use crate::access::{May, node};
use crate::anchor;
use crate::name::Key;
use crate::named::{All, Named};
use crate::view::View;
use crate::world::{Entry, Identity};

/// Followed by the name of a portal: may use it, if the setting `enforce-portal-access` asks for it.
pub const ACCESS: &str = "soulworlds.portal.access";
/// Followed by the name of a portal: pays nothing for it.
pub const EXEMPT: &str = "soulworlds.portal.exempt";
/// Followed by the name of a portal: may fill it.
pub const FILL: &str = "soulworlds.portal.fill";

/// The word for the text SoulWorlds has.
const DEFAULT: &str = "@default";
/// The word for no text.
const DISABLED: &str = "@disabled";

/// A box that does something with whoever enters it.
#[derive(Clone, Debug, PartialEq)]
pub struct Portal {
    /// What it is called, with its capitals.
    pub name: Box<str>,
    /// Which world it is in.
    pub world: Key,
    /// Which world it was made in. Another one that has got the name since then is not meant.
    pub identity: Option<Identity>,
    /// Its blocks.
    pub area: BlockBox,
    /// What it has been filled with, so that it stays.
    pub filling: Option<Filling>,
    /// What holds for it.
    pub rules: Rules,
}

/// All of them.
pub type Portals = All<Portal>;

impl Named for Portal {
    fn name(&self) -> &str {
        &self.name
    }
}

impl Portal {
    /// One that does nothing yet, in the world that has this name now.
    pub fn new(name: &str, world: Key, area: BlockBox, view: &View) -> Self {
        let mut portal = Self {
            name: name.into(),
            world,
            identity: None,
            area,
            filling: None,
            rules: Rules::default(),
        };
        portal.belong(view);
        portal
    }

    /// Moves it.
    pub fn put(&mut self, world: Key, area: BlockBox, view: &View) {
        (self.world, self.area, self.filling) = (world, area, None);
        self.belong(view);
    }

    fn belong(&mut self, view: &View) {
        let world = view.get(&self.world);
        self.identity = world.and_then(|world| world.entry.identity);
    }

    /// Whether it was made in another world that had the same name.
    pub fn is_lost(&self, world: &Entry) -> bool {
        matches!((self.identity, world.identity), (Some(own), Some(now)) if own != now)
    }

    /// Whether its world is gone, or another one has its name now.
    pub fn is_gone(&self, view: &View) -> bool {
        let world = view.get(&self.world);
        world.is_none_or(|world| self.is_lost(&world.entry))
    }

    /// What somebody pays who uses it.
    pub fn price(&self, may: May<'_>) -> Option<Price> {
        let price = self.rules.currency.price(self.rules.price)?;
        (!may(&node(EXEMPT, &self.name))).then_some(price)
    }

    /// Where the feet of somebody are who comes out in it: in the middle, at the bottom.
    pub fn middle(&self) -> [f64; 3] {
        let (min, max) = (self.area.min(), self.area.max());
        let between = |low: i32, high: i32| (f64::from(low) + f64::from(high) + 1.0) / 2.0;
        [
            between(min.x, max.x),
            f64::from(min.y),
            between(min.z, max.z),
        ]
    }
}

/// Whether a portal can be called so; otherwise what is wrong.
pub fn check_name(name: &str) -> Result<(), Message> {
    // It stands in the same places as that of an anchor.
    anchor::check_name(name).map_err(|_| Message::new("portal.name").arg(anchor::LONGEST))
}

/// A text of an operator for a player: `@default` for `usual`, `@disabled` for none, `@@<key>` for
/// one from the language file. `{player}` and `{portal}` stand for their names.
pub fn told(text: &str, usual: &'static str, player: &str, portal: &str) -> Option<Message> {
    if text.is_empty() || text.eq_ignore_ascii_case(DISABLED) {
        return None;
    }
    if text.eq_ignore_ascii_case(DEFAULT) {
        return Some(Message::new(usual).arg(portal));
    }
    if let Some(key) = text.strip_prefix("@@") {
        return Some(Message::new(key.to_owned()).arg(portal).arg(player));
    }
    let text = text.replace("{player}", player).replace("{portal}", portal);
    Some(Message::markup(text))
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockPos;

    use super::*;

    #[test]
    fn a_text_is_that_of_the_operator_ours_or_none() {
        let told = |text| told(text, "portal.no-right", "Kim", "exit");
        assert!(told("@disabled").is_none() && told("").is_none());
        let usual = Message::new("portal.no-right").arg("exit");
        assert_eq!(told("@Default"), Some(usual));
        let own = Message::markup("&aKim uses exit");
        assert_eq!(told("&a{player} uses {portal}"), Some(own));
        assert!(told("@@mine.hello").is_some());
    }

    #[test]
    fn one_comes_out_in_the_middle_at_the_bottom() {
        let area = BlockBox::new(BlockPos::new(-3, 70, 5), BlockPos::new(0, 64, 5));
        let world = Key::parse("arena").unwrap();
        let portal = Portal::new("a", world, area, &View::default());
        assert_eq!(portal.middle().map(|axis| axis * 2.0), [-2.0, 128.0, 11.0]);
    }
}
