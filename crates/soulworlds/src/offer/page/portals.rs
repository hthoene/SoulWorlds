//! The page with portals: boxes that do something with whoever enters them.

use std::sync::Arc;

use soulkit::message::Message;
use soulkit_api::panel::{Block, Making, Mark, Noun, Shape};
use soulkit_server::Soon;
use soulkit_server::panel::{Ask, Asker, Found, No, Objects, Step, Table};
use soulkit_server::sdk::calls::Data;
use soulworlds_commands::foreign::{portal_goes, portal_lines};
use soulworlds_core::portal::{Portal, Rules, find as property, selected};
use soulworlds_core::view::View;

use super::change::{self, Bad, apply};
use super::object::{About, Object, Sort, Values, title, typed, value_of};
use super::{Ground, may_see};

/// What the page is called, for ever.
pub const PAGE: &str = "portals";

/// What somebody needs to see them, as with `/worlds portals list`.
const TO_SEE: &str = "soulworlds.portal.list";

const AREA: &str = "area";

pub struct OfPortal;

impl Sort for OfPortal {
    fn tidy(path: &str, value: &Data) -> Option<Data> {
        let text = typed(value);
        if path == AREA {
            let (world, area) = selected(&text).ok()?;
            return Some(area_text(world.as_str(), area).into());
        }
        let property = property(path)?;
        let mut of = Rules::default();
        property.set(&mut of, &text).ok()?;
        Some(value_of(property, &of))
    }

    fn usual() -> Values {
        rules(&Rules::default()).collect()
    }
}

/// A box as a panel names one.
fn area_text(world: &str, area: soulkit::pos::BlockBox) -> String {
    let corner = |at: soulkit::pos::BlockPos| format!("{},{},{}", at.x, at.y, at.z);
    format!(
        "cuboid {world} {} {}",
        corner(area.min()),
        corner(area.max())
    )
}

/// The portals, as objects.
pub struct Portals<G>(Arc<G>);

/// The page, for a panel.
pub fn page<G: Ground>(ground: &Arc<G>) -> Table<Portals<G>> {
    Table::new(PAGE, "Portals", Arc::new(Portals(Arc::clone(ground))))
        .info(|info| {
            let help = "Boxes that take whoever enters them somewhere, run a command or send them to \
                        another server. In the game /worlds portals wand selects a box, and /worlds \
                        portals create makes a portal of it.";
            info.help = Some(help.to_owned());
        })
        .object(|| 0, blocks)
        .noun(Noun::new("portal", "portals"), "There is no portal yet.")
        .columns([AREA, "action-type", "action", "price"])
        .searched([AREA, "action"])
        .filters(["action-type"])
        .can_make(Mark::Careful)
        .making(Making::new("One word, such as to-the-arena.").title("Name"))
        .can_remove("The portal does nothing any more. What it was filled with goes as well.")
}

fn blocks() -> Vec<Block> {
    let usual = Rules::default();
    let fields = Rules::PROPERTIES.iter().map(|property| {
        let path = property.name();
        // Such a portal can run commands of the console, or costs something.
        let mark = match &*path {
            "action" | "action-type" => Mark::Power,
            "price" | "currency" => Mark::Careful,
            _ => Mark::Normal,
        };
        About {
            title: title(&path),
            help: property.about,
            shape: property.shape(),
            is_list: false,
            // Whatever is no word the panel would not know the proposals of.
            choices: Vec::new(),
            none: property.none(),
            default: value_of(property, &usual),
            path,
        }
        .field(mark)
    });
    let area = Block::field(AREA, "Box", Shape::area())
        .help("The world and two corners.")
        .mark(Mark::Careful);
    vec![
        Block::section("where", "Where it is", [area]),
        Block::section("does", "What it does", fields),
    ]
}

fn rules(rules: &Rules) -> impl Iterator<Item = (String, Data)> {
    let all = Rules::PROPERTIES.iter();
    all.map(|property| (property.name(), value_of(property, rules)))
}

fn read(portal: &Portal) -> Values {
    let area = area_text(portal.world.as_str(), portal.area);
    rules(&portal.rules)
        .chain([(AREA.to_owned(), area.into())])
        .collect()
}

/// The names of a page are as they are written; `/worlds` finds them in other letters as well.
fn find(view: &View, name: &str) -> Option<Values> {
    view.portals()
        .find(name)
        .filter(|portal| *portal.name == *name)
        .map(read)
}

fn lines(
    view: &View,
    name: &str,
    _: Option<&Values>,
    after: Option<&Values>,
) -> Result<change::Lines, Bad> {
    let old = view.portals().find(name);
    let Some(after) = after else {
        return Ok((old.map(portal_goes).into_iter().collect(), None));
    };
    let area = after.get(AREA).map(typed).unwrap_or_default();
    let (world, area) = selected(&area).map_err(|why| Bad(AREA.to_owned(), why))?;
    if view.get(&world).is_none() {
        let why = Message::new("travel.not-loaded").arg(world.short());
        return Err(Bad(AREA.to_owned(), why));
    }
    let mut new = match old {
        Some(old) => old.clone(),
        None => Portal::new(name, world.clone(), area, view),
    };
    if (&new.world, new.area) != (&world, area) {
        new.put(world.clone(), area, view);
    }
    for (path, value) in after {
        if let Some(property) = property(path) {
            let set = property.set(&mut new.rules, &typed(value));
            set.map_err(|why| Bad(path.clone(), why))?;
        }
    }
    Ok((portal_lines(old, &new), Some((world, area))))
}

impl<G: Ground> Objects for Portals<G> {
    type Object = Object<OfPortal>;

    fn list(&self, ask: &Ask) -> Found<Self::Object> {
        let view = self.0.view();
        let all = view.portals().all().iter();
        ask.find(all.map(|portal| (portal.name.to_string(), Object::new(read(portal)))))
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
