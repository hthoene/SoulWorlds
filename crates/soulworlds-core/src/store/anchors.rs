//! `anchors.toml`: a table for each place with a name.
//!
//! ```toml
//! [anchors.hub]
//! world = "arena"
//! at = [10.5, 64.0, -3.5]
//! pitch = 0.0
//! yaw = 90.0
//! ```

use soulkit::message::Message;
use toml_edit::{Array, Item};

use super::names::Kept;
use crate::anchor::{Anchor, check_name};
use crate::destination::Place;
use crate::name::Key;
use crate::world::Identity;

impl Kept for Anchor {
    const FILE: &'static str = "anchors.toml";
    const TABLE: &'static str = "anchors";
    const HEAD: &'static str = "\
# Places with names, for destinations such as a:hub. /worlds anchor writes here. What you change here
# yourself counts after /worlds reload.

version = 1
";
    const CLOSED: &'static str = "travel.file.closed";

    fn write(&self, set: &mut dyn FnMut(&str, Item)) {
        let Place {
            world,
            at,
            pitch,
            yaw,
        } = &self.place;
        set("world", toml_edit::value(world.short()));
        if let Some(identity) = self.identity {
            set("identity", toml_edit::value(identity.to_string()));
        }
        set(
            "at",
            toml_edit::value(at.iter().copied().collect::<Array>()),
        );
        set("pitch", toml_edit::value(f64::from(*pitch)));
        set("yaw", toml_edit::value(f64::from(*yaw)));
    }

    fn read(name: &str, item: &Item) -> Result<Self, Message> {
        check_name(name)?;
        let get = |name: &str| item.as_table_like().and_then(|table| table.get(name));
        let number = |item: &Item| {
            let whole = item.as_integer().and_then(|n| i32::try_from(n).ok());
            item.as_float()
                .or(whole.map(f64::from))
                .filter(|n| n.is_finite())
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "an angle needs no more digits"
        )]
        let angle = |name| get(name).and_then(number).unwrap_or(0.0) as f32;
        let at = get("at").and_then(Item::as_array).map(|array| {
            let numbers = array
                .iter()
                .map(|value| number(&Item::Value(value.clone())));
            numbers.collect::<Option<Vec<_>>>()
        });
        let at = at.flatten().and_then(|at| <[f64; 3]>::try_from(at).ok());
        let world = get("world").and_then(Item::as_str).and_then(Key::parse);
        let (Some(world), Some(at)) = (world, at) else {
            return Err(Message::new("travel.file.not-an-anchor"));
        };
        let identity = get("identity").and_then(Item::as_str);
        Ok(Self {
            name: name.into(),
            place: Place {
                world,
                at,
                pitch: angle("pitch"),
                yaw: angle("yaw"),
            },
            identity: identity.and_then(Identity::parse),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::folder;

    use super::super::Known;
    use super::super::known::Files as _;
    use super::*;

    const FILE: &str = Anchor::FILE;

    fn place(x: f64) -> Place {
        Place {
            world: Key::parse("sky:arena").unwrap(),
            at: [x, 64.0, -3.5],
            pitch: 10.0,
            yaw: -90.5,
        }
    }

    #[test]
    fn anchors_come_back_and_what_is_wrong_stays_in_the_file() {
        let folder = folder("anchors");
        let edited =
            "# mine\n[anchors.odd]\nworld = 5\n[anchors.Hub]\nworld = 'a'\nat = [1, 2, 3]\n";
        fs::write(folder.join(FILE), edited).unwrap();
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!((problems.len(), problems[0].line), (1, Some(2)));
        let hub = known.view().anchors.find("hub").cloned().unwrap();
        assert_eq!(
            (&*hub.name, hub.place.at, hub.place.yaw),
            ("Hub", [1.0, 2.0, 3.0], 0.0)
        );

        known.change(|view| {
            let anchor = Anchor::new("hub", place(0.1), view);
            view.anchors.set(anchor);
            let other = Anchor::new("b.c", place(-7.0), view);
            view.anchors.set(other);
        });
        known.save().unwrap();
        let written = fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(
            written.starts_with("# mine") && written.contains("[anchors.odd]"),
            "{written}"
        );
        assert!(!written.contains("Hub"), "{written}");
        let (again, _) = Known::open(folder.clone(), ());
        assert_eq!(again.view().anchors.all(), known.view().anchors.all());
        assert_eq!(again.view().anchors.find("B.C").unwrap().place, place(-7.0));

        known.change(|view| view.anchors.take("HUB"));
        known.save().unwrap();
        again.reload();
        assert_eq!(again.view().anchors.all().len(), 1);
    }

    #[test]
    fn a_damaged_file_is_never_written() {
        let folder = folder("anchors-damaged");
        fs::write(folder.join(FILE), "[anchors").unwrap();
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems.len(), 2);
        let view = known.view();
        assert!(view.anchors.is_closed && !view.is_closed);
        known.change(|view| view.anchors.set(Anchor::new("a", place(1.0), view)));
        assert!(known.save().is_err());
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), "[anchors");
        fs::write(folder.join(FILE), "").unwrap();
        assert!(known.reload().worlds.is_empty() && !known.view().anchors.is_closed);
    }
}
