//! The page with groups of worlds between which players keep their things.

use std::sync::Arc;

use soulkit::message::Message;
use soulkit_api::panel::{Block, Choice, Making, Mark, Noun, Shape};
use soulkit_server::Soon;
use soulkit_server::panel::{Ask, Asker, Found, No, Objects, Step, Table};
use soulkit_server::sdk::calls::Data;
use soulworlds_commands::foreign::{group_goes, group_lines};
use soulworlds_core::group::{Group, Shares, Worlds};
use soulworlds_core::named::Named as _;
use soulworlds_core::view::View;

use super::change::{self, Bad, apply};
use super::object::{Object, Sort, Values, texts, typed};
use super::{Ground, may_see};

/// What the page is called, for ever.
pub const PAGE: &str = "groups";

/// What somebody needs to see them, as with `/worlds inventories list`.
const TO_SEE: &str = "soulworlds.inventories.list";

/// So many worlds a group names at most.
const MOST: usize = 1000;

pub struct OfGroup;

impl Sort for OfGroup {
    fn tidy(path: &str, value: &Data) -> Option<Data> {
        let all = entries(value);
        match path {
            "worlds" => {
                let read = all.iter().map(|one| Worlds::read(one).ok());
                Some(worlds(&read.collect::<Option<Vec<_>>>()?))
            }
            "shares" | "disabled" => Some(texts(shares(&all).ok()?.plain_names())),
            _ => None,
        }
    }

    fn usual() -> Values {
        [("disabled".to_owned(), Data::List(Vec::new()))].into()
    }
}

fn entries(value: &Data) -> Vec<String> {
    let Data::List(all) = value else {
        return Vec::new();
    };
    let all = all.iter().map(|one| typed(one).trim().to_owned());
    all.filter(|one| !one.is_empty()).collect()
}

/// In one order, as nothing depends on it, and each once.
fn worlds(all: &[Worlds]) -> Data {
    let mut all: Vec<_> = all.iter().map(|one| one.text().to_owned()).collect();
    all.sort_unstable();
    all.dedup();
    texts(all)
}

fn shares(names: &[String]) -> Result<Shares, Message> {
    if names.is_empty() {
        return Ok(Shares::NONE);
    }
    Shares::read(names.iter().map(String::as_str))
}

/// The groups, as objects.
pub struct Groups<G>(Arc<G>);

/// The page, for a panel.
pub fn page<G: Ground>(ground: &Arc<G>) -> Table<Groups<G>> {
    let known = Arc::clone(ground);
    Table::new(PAGE, "Inventory groups", Arc::new(Groups(Arc::clone(ground))))
        .info(|info| {
            let help = "Worlds in one group have the same inventory, health and so on, as far as the \
                        group shares it. A player who goes to a world of another group finds what they \
                        had there.";
            info.help = Some(help.to_owned());
        })
        .object(|| 0, blocks)
        .noun(
            Noun::new("group", "groups"),
            "There is no group: each world has inventories of its own.",
        )
        .columns(["worlds", "shares", "disabled"])
        .searched(["worlds"])
        .options("worlds", move |options| {
            let typed = options.text.as_deref().unwrap_or_default().to_lowercase();
            let view = known.view();
            let all = view.worlds().iter().map(|world| &*world.entry.name);
            let all = all.filter(|name| name.to_lowercase().contains(&typed));
            all.take(50).map(Choice::new).collect()
        })
        .can_make(Mark::Careful)
        .making(
            Making::new(
                "One word, such as games. The group begins with the world of this name and shares \
                 everything, which can be changed on its page.",
            )
            .title("Name"),
        )
        .can_remove(
            "Each of its worlds gets inventories of its own again, unless another group has them. Players \
             take along what they carry there now.",
        )
}

fn blocks() -> Vec<Block> {
    let list = || {
        let words = Shares::words().map(Choice::new);
        Shape::list(Shape::word(words), Shares::words().count())
    };
    vec![
        Block::field("worlds", "Worlds", Shape::list(Shape::text(1, None), MOST))
            .help("Names of worlds, also with *, or r= and a regular expression.")
            .options()
            .mark(Mark::Careful),
        Block::field("shares", "What they share", list())
            .help("all stands for everything, stats for health, hunger, experience and effects.")
            .mark(Mark::Careful),
        Block::field("disabled", "Left out", list())
            .help("What each world has for itself although it is shared above.")
            .default(Data::List(Vec::new()))
            .mark(Mark::Careful),
    ]
}

fn read(group: &Group) -> Values {
    [
        ("worlds".to_owned(), worlds(&group.worlds)),
        ("shares".to_owned(), texts(group.shares.plain_names())),
        ("disabled".to_owned(), texts(group.disabled.plain_names())),
    ]
    .into()
}

fn find(view: &View, name: &str) -> Option<Values> {
    view.groups()
        .find(name)
        .filter(|group| *group.name() == *name)
        .map(read)
}

fn lines(
    view: &View,
    name: &str,
    _: Option<&Values>,
    after: Option<&Values>,
) -> Result<change::Lines, Bad> {
    let old = view.groups().find(name);
    let Some(after) = after else {
        return Ok((old.map(group_goes).into_iter().collect(), None));
    };
    // A panel may ask for the name alone, and a group cannot be without these.
    let begins = |path: &str| match path {
        "worlds" if old.is_none() => vec![name.to_owned()],
        "shares" if old.is_none() => vec!["all".to_owned()],
        _ => Vec::new(),
    };
    let of = |path: &str| after.get(path).map_or_else(|| begins(path), entries);
    let bad = |path: &'static str| move |why| Bad(path.to_owned(), why);
    let mut new = old.cloned().unwrap_or_else(|| Group::new(name));
    let worlds = of("worlds");
    let worlds = worlds.iter().map(|one| Worlds::read(one));
    new.worlds = worlds.collect::<Result<_, _>>().map_err(bad("worlds"))?;
    if new.worlds.is_empty() {
        return Err(Bad(
            "worlds".to_owned(),
            Message::text("a group needs at least one world"),
        ));
    }
    if of("shares").is_empty() {
        return Err(Bad(
            "shares".to_owned(),
            Message::text("a group shares at least one thing"),
        ));
    }
    new.shares = shares(&of("shares")).map_err(bad("shares"))?;
    new.disabled = shares(&of("disabled")).map_err(bad("disabled"))?;
    Ok((group_lines(old, &new), None))
}

impl<G: Ground> Objects for Groups<G> {
    type Object = Object<OfGroup>;

    fn list(&self, ask: &Ask) -> Found<Self::Object> {
        let view = self.0.view();
        let all = view.groups().all().iter();
        ask.find(all.map(|group| (group.name().to_owned(), Object::new(read(group)))))
    }

    fn get(&self, name: &str) -> Option<Self::Object> {
        find(&self.0.view(), name).map(Object::new)
    }

    fn apply(&self, step: &mut Step<Self::Object>) -> Result<(), No> {
        apply(&*self.0, step, find, lines)
    }

    fn saving(&self) -> Option<&Soon> {
        Some(self.0.saving())
    }

    fn touches_files(&self) -> bool {
        true
    }

    fn may_see(&self, who: &Asker) -> bool {
        may_see(&*self.0, who, TO_SEE)
    }
}
