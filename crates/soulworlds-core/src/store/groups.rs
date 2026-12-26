//! `groups.toml`: a table for each group of worlds.
//!
//! ```toml
//! [groups.arenas]
//! worlds = ["arena_*", "lobby"]
//! shares = ["all", "-last_location"]
//! ```

use soulkit::message::Message;
use toml_edit::{Array, Item, TableLike};

use super::names::Kept;
use crate::group::{self, Group, Shares, Worlds};
use crate::named::Named as _;

/// What a group may have, so that a slip of the pen does not go unseen.
const KEYS: &[&str] = &["id", "worlds", "shares", "disabled-shares"];

impl Kept for Group {
    const FILE: &'static str = group::FILE;
    const TABLE: &'static str = "groups";
    const HEAD: &'static str = "\
# Groups of worlds that share what a player carries. Everything else each world has for itself.
#
# worlds: names, patterns such as \"arena_*\", or \"r=\" and a regular expression.
# shares: \"all\", or some of inventory, health, hunger, experience, stats, potion_effects, bed_spawn, ...
#         A minus takes one out: [\"all\", \"-ender_chest\"].
# disabled-shares: what stays as it is, whoever comes to a world of the group.
#
# Changes count after /worlds reload, for each player at their next change of world. With a mistake in
# this file nobody's inventory is changed until it is mended.

version = 1
";
    const CLOSED: &'static str = "group.file.closed";
    // Without one of the groups its players would get the sets of single worlds.
    const IS_WHOLE: bool = true;

    fn write(&self, set: &mut dyn FnMut(&str, Item)) {
        if self.number != Self::new(self.name()).number {
            set("id", toml_edit::value(format!("{:016x}", self.number)));
        }
        let list = |names: Vec<String>| toml_edit::value(Array::from_iter(names));
        let worlds = self.worlds.iter().map(|worlds| worlds.text().to_owned());
        set("worlds", list(worlds.collect()));
        set("shares", list(self.shares.names()));
        if !self.disabled.is_empty() {
            set("disabled-shares", list(self.disabled.names()));
        }
    }

    fn read(name: &str, item: &Item) -> Result<Self, Message> {
        let wrong = || Message::new("group.file.not-a-group");
        let table = item.as_table_like().ok_or_else(wrong)?;
        if let Some((key, _)) = table.iter().find(|(key, _)| !KEYS.contains(key)) {
            return Err(Message::new("group.file.unknown").arg(key));
        }
        let mut group = Self::new(name);
        if let Some(id) = table.get("id") {
            let id = id.as_str().filter(|id| id.len() == 16);
            let number = id.and_then(|id| u64::from_str_radix(id, 16).ok());
            group.number = number.ok_or_else(|| Message::new("group.file.id"))?;
        }
        let worlds = words(table, "worlds").ok_or_else(wrong)?;
        let worlds = worlds.into_iter().map(Worlds::read);
        group.worlds = worlds.collect::<Result<_, _>>()?;
        group.shares = Shares::read(words(table, "shares").ok_or_else(wrong)?)?;
        group.disabled = Shares::read(words(table, "disabled-shares").ok_or_else(wrong)?)?;
        Ok(group)
    }

    fn first() -> Vec<Self> {
        vec![Self::first()]
    }

    fn check(all: &[Self]) -> Result<(), (&str, Message)> {
        for (at, group) in all.iter().enumerate() {
            let same = all[..at].iter().find(|other| other.number == group.number);
            if let Some(same) = same {
                let what = Message::new("group.file.same").arg(Message::text(same.name()));
                return Err((group.name(), what));
            }
        }
        Ok(())
    }
}

/// A list of texts; none if it is not there, `None` if it is something else.
fn words<'a>(table: &'a dyn TableLike, name: &str) -> Option<Vec<&'a str>> {
    let Some(item) = table.get(name) else {
        return Some(Vec::new());
    };
    item.as_array()?
        .iter()
        .map(toml_edit::Value::as_str)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing;

    use super::*;
    use crate::group::{DEFAULT, Share};
    use crate::store::{Files as _, Known};

    #[test]
    fn the_first_group_is_there_until_somebody_takes_it_out() {
        let folder = testing::folder("groups-first");
        let path = folder.join("groups.toml");
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        assert_eq!(known.view().groups().find(DEFAULT), Some(&Group::first()));
        known.save().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(r#"worlds = ["overworld", "the_nether", "the_end"]"#),
            "{text}"
        );
        assert!(
            text.contains(r#"shares = ["all"]"#) && !text.contains("id ="),
            "{text}"
        );

        known.change(|view| view.change_groups(|all| all.take(DEFAULT)));
        known.save().unwrap();
        let (again, _) = Known::open(folder, ());
        assert_eq!(again.view().groups().all(), []);
    }

    #[test]
    fn a_group_reads_what_it_writes_and_a_mistake_closes_all() {
        let folder = testing::folder("groups");
        let path = folder.join("groups.toml");
        let (known, _) = Known::open(folder.clone(), ());
        let mut group = Group::new("Arenas");
        group.number = 7;
        group.worlds = ["arena_*", "r=b[0-9]"]
            .map(|one| Worlds::read(one).unwrap())
            .into();
        group.shares = Shares::read(["all", "-xp"]).unwrap();
        group.disabled = Shares::of(&[Share::LastLocation]);
        known.change(|view| view.change_groups(|all| all.set(group)));
        known.save().unwrap();
        let (again, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        let good = known.view();
        assert_eq!(again.view().groups().all(), good.groups().all());

        let text = fs::read_to_string(&path).unwrap();
        // The examples in the comments would be meant first.
        let text = text.rsplit("\n#").next().unwrap().to_owned();
        for (old, new) in [
            ("\"arena_*\"", "\"r=(\""),
            ("\"-xp\"", "\"-exp_\""),
            ("shares = ", "share = "),
            ("0000000000000007", "7"),
            ("[\"last_location\"]", "\"last_location\""),
            (
                "[groups.default]",
                "[groups.default]\nid = \"0000000000000007\"",
            ),
        ] {
            assert!(text.contains(old), "{old}");
            let damaged = text.replacen(old, new, 1);
            fs::write(&path, &damaged).unwrap();
            let renewed = again.reload();
            assert_eq!(renewed.worlds.len(), 2, "{new}");
            assert!(renewed.worlds[0].line.is_some(), "{new}");
            let view = again.view();
            assert!(view.groups().is_closed);
            assert_eq!(
                view.groups().all(),
                good.groups().all(),
                "earlier ones hold"
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
            let (fresh, _) = Known::open(folder.clone(), ());
            assert!(fresh.view().groups().is_closed && fresh.view().groups().all().is_empty());
        }
    }
}
