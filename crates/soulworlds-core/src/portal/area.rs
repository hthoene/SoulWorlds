//! Boxes as they are typed, and as a plugin for selections tells them.

use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::selection::{Area, Selection, read};

use crate::destination::Reader;
use crate::name::Key;

/// No world goes farther than this to the sides, up or down.
const FARTHEST: i32 = 30_000_000;
const HIGHEST: i32 = 4096;

/// A box somebody has selected.
pub type Selected = (Key, BlockBox);

/// A box as it is typed: `10,64,-3:12,66,-3`.
pub fn area_text(area: &BlockBox) -> String {
    let corner = |at: BlockPos| format!("{},{},{}", at.x, at.y, at.z);
    format!("{}:{}", corner(area.min()), corner(area.max()))
}

/// Whether there can be a block.
pub fn is_there(at: BlockPos) -> bool {
    let is_near = |axis: i32, most: i32| (-most..=most).contains(&axis);
    is_near(at.x, FARTHEST) && is_near(at.y, HIGHEST) && is_near(at.z, FARTHEST)
}

/// Reads `<world>:<x>,<y>,<z>:<x>,<y>,<z>`.
pub fn read_location(text: &str, reader: &Reader<'_>) -> Result<Selected, Message> {
    let wrong = || Message::new("portal.not-a-location").arg(text);
    // The key of a world can have a colon itself.
    let mut parts = text.rsplitn(3, ':');
    let (end, start, world) = (parts.next(), parts.next(), parts.next());
    let corner = |text: Option<&str>| {
        let mut numbers = text?.split(',').map(|axis| axis.trim().parse::<i32>().ok());
        let (x, y, z) = (numbers.next()??, numbers.next()??, numbers.next()??);
        let at = BlockPos::new(x, y, z);
        (is_there(at) && numbers.next().is_none()).then_some(at)
    };
    let (start, end) = (
        corner(start).ok_or_else(wrong)?,
        corner(end).ok_or_else(wrong)?,
    );
    let world = reader.world(world.ok_or_else(wrong)?)?;
    Ok((world, BlockBox::new(start, end)))
}

/// The box in the answer of the plugin that keeps selections.
pub fn selected(text: &str) -> Result<Selected, Message> {
    let nothing = || Message::new("portal.nothing-selected");
    let selection = read(text).map_err(|_| nothing())?.ok_or_else(nothing)?;
    match selection {
        Selection::Area {
            world,
            area: Area::Cuboid([a, b]),
        } => {
            let world = Key::parse(&world).ok_or_else(nothing)?;
            Ok((world, BlockBox::new(a, b)))
        }
        _ => Err(Message::new("portal.not-a-box")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::View;

    #[test]
    fn a_location_reads_what_it_writes() {
        let view = View::default();
        let reader = Reader {
            view: &view,
            loaded: &Key::parse,
        };
        let read = |text| read_location(text, &reader);
        let (world, area) = read("sky:arena:3,70,-3:1,64,5").unwrap();
        assert_eq!(
            (world.as_str(), &*area_text(&area)),
            ("sky:arena", "1,64,-3:3,70,5")
        );
        for text in [
            "",
            "arena",
            "arena:1,2,3",
            "1,2,3:1,2,3",
            "a:1,2:1,2,3",
            "a:1,2,3,4:1,2,3",
            "a:1,9999,3:1,2,3",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn only_a_box_is_taken_from_a_selection() {
        let (world, area) = selected("cuboid minecraft:arena 3,2,1 0,0,0").unwrap();
        assert_eq!((world.short(), area.volume()), ("arena", 24));
        let nothing = Message::new("portal.nothing-selected");
        for text in ["", "cuboid"] {
            assert_eq!(selected(text), Err(nothing.clone()), "{text}");
        }
        for text in ["other sphere", "poly2d a 0 1 0,0 1,0 0,1"] {
            assert_eq!(selected(text), Err(Message::new("portal.not-a-box")));
        }
    }
}
