//! `portals.toml`: a table for each portal, with what differs from the defaults.
//!
//! ```toml
//! [portals.exit]
//! world = "arena"
//! from = [10, 64, -3]
//! to = [12, 66, -3]
//! action = "a:hub"
//! ```

use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};
use toml_edit::{Array, Item, TableLike};

use super::names::Kept;
use super::worlds::{typed, value_of};
use crate::name::Key;
use crate::portal::{Filling, Portal, Rules, check_name, is_there};
use crate::world::Identity;

impl Kept for Portal {
    const FILE: &'static str = "portals.toml";
    const TABLE: &'static str = "portals";
    const HEAD: &'static str = "\
# Boxes that do something with whoever enters them. /worlds portals writes here. What you change here
# yourself counts after /worlds reload.

version = 1
";
    const CLOSED: &'static str = "portal.file.closed";

    fn write(&self, set: &mut dyn FnMut(&str, Item)) {
        set("world", toml_edit::value(self.world.short()));
        if let Some(identity) = self.identity {
            set("identity", toml_edit::value(identity.to_string()));
        }
        for (name, at) in [("from", self.area.min()), ("to", self.area.max())] {
            let axes = [at.x, at.y, at.z].map(i64::from);
            set(name, toml_edit::value(Array::from_iter(axes)));
        }
        if let Some(filling) = self.filling {
            set("filling", toml_edit::value(filling.word()));
        }
        for property in Rules::PROPERTIES {
            if !property.is_default(&self.rules) {
                set(
                    &property.name(),
                    Item::Value(value_of(property, &self.rules)),
                );
            }
        }
    }

    fn read(name: &str, item: &Item) -> Result<Self, Message> {
        check_name(name)?;
        let wrong = || Message::new("portal.file.not-a-portal");
        let table = item.as_table_like().ok_or_else(wrong)?;
        let word = |name| table.get(name).and_then(Item::as_str);
        let world = word("world").and_then(Key::parse).ok_or_else(wrong)?;
        let corner = |name| corner(table, name).ok_or_else(wrong);
        let mut rules = Rules::default();
        for property in Rules::PROPERTIES {
            if let Some(item) = table.get(&property.name()) {
                property.set(&mut rules, &typed(item).ok_or_else(wrong)?)?;
            }
        }
        Ok(Self {
            name: name.into(),
            world,
            identity: word("identity").and_then(Identity::parse),
            area: BlockBox::new(corner("from")?, corner("to")?),
            filling: word("filling").and_then(Filling::find),
            rules,
        })
    }
}

fn corner(table: &dyn TableLike, name: &str) -> Option<BlockPos> {
    let axes = table.get(name)?.as_array()?.iter();
    let axes: Option<Vec<_>> = axes
        .map(|axis| axis.as_integer().and_then(|axis| i32::try_from(axis).ok()))
        .collect();
    let [x, y, z] = <[i32; 3]>::try_from(axes?).ok()?;
    let at = BlockPos::new(x, y, z);
    is_there(at).then_some(at)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing;

    use super::*;
    use crate::portal::ActionType;
    use crate::store::{Files as _, Known};

    #[test]
    fn a_portal_reads_what_it_writes_and_one_that_is_wrong_stays_in_the_file() {
        let folder = testing::folder("portals");
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        let area = BlockBox::new(BlockPos::new(-3, 66, 5), BlockPos::new(0, 64, 5));
        known.change(|view| {
            let world = Key::parse("sky:arena").unwrap();
            let mut portal = Portal::new("Exit", world, area, view);
            portal.filling = Some(Filling::Water);
            portal.rules.action_type = ActionType::Command;
            portal.rules.action = "say \"hello\"".into();
            portal.rules.price = 2.5;
            view.change_portals(|all| all.set(portal));
        });
        known.save().unwrap();
        let path = folder.join("portals.toml");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("from = [-3, 64, 5]") && !text.contains("safe-teleport"));
        let (again, problems) = Known::open(folder.clone(), ());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(again.view().portals().all(), known.view().portals().all());

        for own in ["from = [1, 2]", "from = [1, 2, 99999999]", "price = -3"] {
            let old = own.split(' ').next().unwrap();
            let lines = text.lines().map(|line| {
                let is_meant = line.starts_with(old);
                if is_meant { own } else { line }
            });
            fs::write(&path, lines.collect::<Vec<_>>().join("\n")).unwrap();
            let renewed = again.reload();
            assert_eq!(renewed.worlds.len(), 1, "{own}");
            assert!(again.view().portals().all().is_empty(), "{own}");
            assert!(fs::read_to_string(&path).unwrap().contains(own));
        }
    }
}
