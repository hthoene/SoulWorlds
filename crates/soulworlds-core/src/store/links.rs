//! `links.toml`: a table for each world whose portals lead somewhere else than their names say.
//!
//! ```toml
//! [links.arena]
//! nether = "deep"
//! end = "arena"
//! ```

use soulkit::message::Message;
use toml_edit::Item;

use super::names::Kept;
use crate::link::{Link, Portal};
use crate::name::Key;
use crate::world::Identity;

impl Kept for Link {
    const FILE: &'static str = "links.toml";
    const TABLE: &'static str = "links";
    const HEAD: &'static str = "\
# Where the Nether and End portals of a world lead, if not where the names say. A world that leads to
# itself has this kind of portal switched off. /worlds netherportals writes here. What you change here
# yourself counts after /worlds reload.

version = 1
";
    const CLOSED: &'static str = "link.file.closed";

    fn write(&self, set: &mut dyn FnMut(&str, Item)) {
        if let Some(identity) = self.identity {
            set("identity", toml_edit::value(identity.to_string()));
        }
        for (portal, word) in Portal::ALL {
            if let Some(to) = self.to(portal) {
                set(word, toml_edit::value(to));
            }
        }
    }

    fn read(name: &str, item: &Item) -> Result<Self, Message> {
        let wrong = || Message::new("link.file.not-a-link");
        let from = Key::parse(name).ok_or_else(wrong)?;
        let table = item.as_table_like().ok_or_else(wrong)?;
        let identity = table.get("identity").and_then(Item::as_str);
        let mut link = Self::new(from, identity.and_then(Identity::parse));
        for (portal, word) in Portal::ALL {
            if let Some(to) = table.get(word) {
                link.set(portal, Some(to.as_str().ok_or_else(wrong)?));
            }
        }
        if link.is_empty() {
            Err(wrong())
        } else {
            Ok(link)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::folder;

    use super::super::Known;
    use super::super::known::Files as _;
    use super::*;

    #[test]
    fn links_come_back_and_what_is_wrong_stays_in_the_file() {
        let folder = folder("links");
        let path = folder.join(Link::FILE);
        fs::write(
            &path,
            "# mine\n[links.odd]\nend = 5\n[links.\"sky:a\"]\nend = 'b'\n",
        )
        .unwrap();
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!((problems.len(), problems[0].line), (1, Some(2)));
        let mut link = Link::new(Key::parse("arena").unwrap(), Some(Identity(7)));
        link.set(Portal::Nether, Some("Deep"));
        known.change(|view| view.links.set(link.clone()));
        known.save().unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert!(
            written.starts_with("# mine") && written.contains("[links.odd]"),
            "{written}"
        );
        let (again, _) = Known::open(folder, ());
        assert_eq!(again.view().links.find("arena"), Some(&link));
        assert_eq!(
            again.view().links.find("sky:a").unwrap().to(Portal::End),
            Some("b")
        );

        fs::write(&path, "[links").unwrap();
        assert_eq!(known.reload().worlds.len(), 2);
        let view = known.view();
        assert!(view.links.is_closed && view.links.all().len() == 2);
        known.change(|view| view.links.take("arena"));
        assert!(known.save().is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[links");
        fs::write(&path, "").unwrap();
        assert_eq!(known.reload().worlds, []);
        assert_eq!(known.view().links.all(), []);
    }
}
