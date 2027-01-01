use std::time::Duration;

use soulkit::command::Caller;
use soulkit::command::caller::OnlinePlayer;
use soulkit::testing::{English, Somebody};
use soulkit_api::panel::testing::Trial;
use soulkit_api::panel::{
    Apply, Asked, Asks, Change, Changed, End, Order, Outcome, Owner as _, Person as Who, Press,
    Reader,
};
use soulkit_api::{Fault, Reason, Refused};
use soulkit_server::Wait;
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;
use soulworlds_commands::testing::{Town, english};
use soulworlds_core::work::order::How;
use soulworlds_core::work::{Far, Places};
use soulworlds_core::world::property::Part;

use super::*;
use crate::orders::Standing;

const ANNA: u128 = 1;
const BEN: u128 = 2;

/// The small server of the commands. Anna and Ben are in the game; Ben may only look.
struct Square {
    town: Town,
    saving: Soon,
    english: English,
    orders: Orders,
    places: Places,
}

impl Ground for Square {
    fn view(&self) -> Arc<View> {
        self.town.seen().view
    }

    fn written(&self) -> Written {
        self.town.written()
    }

    fn saving(&self) -> &Soon {
        &self.saving
    }

    fn with<R>(&self, run: impl FnOnce(&dyn Caller<Commands>) -> R) -> R {
        let mut server = Somebody::console(self.town.seen());
        server.others = [(ANNA, "Anna"), (BEN, "Ben")]
            .map(|(id, name)| OnlinePlayer {
                id,
                name: name.to_owned(),
            })
            .into();
        run(&server)
    }

    fn may(&self, player: u128, node: &str) -> bool {
        player == ANNA || node.contains(".list")
    }

    fn players_in(&self, _: &Key) -> usize {
        2
    }

    fn say(&self, message: &Message) -> String {
        self.english.text(message)
    }

    fn orders(&self) -> &Orders {
        &self.orders
    }

    fn most_orders(&self) -> usize {
        2
    }
}

fn square(name: &str) -> (Arc<Square>, Pages) {
    let town = Town::new(&format!("page-{name}"), &["Arena", "lobby"]);
    town.open("arena", 1);
    town.keep(3, "old", 2);
    let wait = Wait {
        quiet: Duration::ZERO,
        most: Duration::ZERO,
    };
    let places = Places {
        server: town.folder.clone(),
        level: town.folder.join("world"),
        own: town.folder.clone(),
    };
    let orders = Orders::default();
    assert_eq!(orders.read(&places, []), []);
    let writes = town.clone();
    let square = Arc::new(Square {
        saving: Soon::new("Trying", wait, move || {
            writes.save();
            Ok::<_, String>(())
        }),
        english: english(),
        orders,
        places,
        town,
    });
    let town = square.town.clone();
    let rules = Rules::of(square.town.settings(), Vec::new, move || {
        town.use_settings();
    });
    let pages = panel(&square, &rules);
    (square, pages)
}

fn reader(pages: &Pages, who: Who) -> Reader<'_> {
    let ask = |function: &str, request: Data| Ok(pages.answer(function, &request));
    Reader::new(ask, Asked::by(who))
}

fn console(pages: &Pages) -> Reader<'_> {
    reader(pages, Who::new(Asks::Console))
}

fn player(pages: &Pages, id: u128) -> Reader<'_> {
    reader(pages, Who::player(Uuid::from_u128(id), "Somebody"))
}

/// Sets one value as somebody who has just looked.
fn set(
    who: &Reader<'_>,
    id: &str,
    (page, object): (&str, &str),
    (path, value): (&str, impl Into<Data>),
) -> Result<Outcome<Vec<Changed>>, Fault> {
    let seen = who.read_all(page, Some(object)).unwrap();
    let version = seen.values[path].version.clone();
    let change = Change::on(page, Some(object)).set(path, value, version);
    who.apply(Apply::new(id, vec![change]))
}

fn refusal<T: std::fmt::Debug>(answer: Result<T, Fault>) -> Refused {
    match answer {
        Err(Fault::Refused(refused)) => refused,
        other => panic!("{other:?}"),
    }
}

fn list(names: &[&str]) -> Data {
    object::texts(names.iter().copied())
}

const ARENA: (&str, &str) = (worlds::PAGE, "minecraft:arena");

/// `UPDATE_PAGES=1` writes what the pages say of themselves into `lang/pages`.
#[test]
fn pages_have_their_texts() {
    let (_, pages) = square("texts");
    pages.check_texts(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang/pages"));
}

/// `RECORD_PAGES=<folder>` writes down there what is said, as SoulKit keeps it of every version.
#[test]
fn the_pages_keep_to_the_interface() {
    let (square, pages) = square("trial");
    let gate = Values::from([(
        "area".to_owned(),
        "cuboid minecraft:arena 0,60,0 2,63,0".into(),
    )]);
    let games = Values::from([
        ("worlds".to_owned(), list(&["arena"])),
        ("shares".to_owned(), list(&["inventory"])),
    ]);
    let mut trial = Trial::new(&pages)
        .settled(|| square.saving.finish())
        .example(portals::PAGE, "gate", gate)
        .example(groups::PAGE, "games", games)
        .value("entryfee-currency", "minecraft:diamond")
        .value("currency", "minecraft:diamond")
        .value("respawn-world", "lobby")
        .value("world-blacklist", list(&["lobby"]))
        .value("spawning.monster.exceptions", list(&["zombie"]))
        .value("spawning.animal.exceptions", list(&["cow"]))
        .value("area", "cuboid minecraft:arena 0,61,0 2,64,0")
        .value("worlds", list(&["arena", "lobby"]));
    if let Some(folder) = std::env::var_os("RECORD_PAGES") {
        trial = trial.write_down(folder, "soulworlds");
    }
    let tried = trial.run();
    assert_eq!(tried.pages, 5, "{tried:?}");
}

type Values = object::Values;

#[test]
fn a_change_needs_the_permission_of_the_command_and_what_was_seen() {
    let (square, pages) = square("rights");
    let (anna, ben) = (player(&pages, ANNA), player(&pages, BEN));
    let pvp = |who: &Reader<'_>, id: &str| set(who, id, ARENA, ("pvp", false));
    let refused = refusal(pvp(&ben, "1"));
    assert_eq!(refused.reason, Reason::NotAllowed, "{refused}");
    assert_eq!(refused.places()[0].path.as_deref(), Some("pvp"));
    assert_eq!(
        refusal(pvp(&player(&pages, 7), "2")).reason,
        Reason::Offline
    );
    let guest = reader(&pages, Who::new(Asks::Guest));
    assert_eq!(refusal(pvp(&guest, "3")).reason, Reason::NotAllowed);
    assert!(square.town.entry("arena").properties.play.pvp);

    // Two have the same page open, and the second one has not seen what the first one did.
    let seen = anna.read_all(ARENA.0, Some(ARENA.1)).unwrap();
    assert!(matches!(pvp(&anna, "4"), Ok(Outcome::Done { .. })));
    assert!(!square.town.entry("arena").properties.play.pvp);
    let version = seen.values["pvp"].version.clone();
    let late = Change::on(ARENA.0, Some(ARENA.1)).set("pvp", false, version);
    let refused = refusal(console(&pages).apply(Apply::new("5", vec![late])));
    assert_eq!(refused.reason, Reason::Conflict);

    let console = console(&pages);
    let wrong = refusal(set(&console, "6", ARENA, ("respawn-world", "a b c")));
    assert_eq!(wrong.places()[0].path.as_deref(), Some("respawn-world"));
    let done = set(&console, "7", ARENA, ("alias", "&6The \"Big\", Hall"));
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    assert_eq!(
        &*square.town.entry("arena").properties.look.alias,
        "&6The \"Big\", Hall"
    );
}

#[test]
fn work_begins_once_is_asked_about_and_known_when_it_is_over() {
    let (square, pages) = square("work");
    let anna = player(&pages, ANNA);
    let new = |id: &str, name: &str| {
        let mut press = Press::new(id, worlds::PAGE, "new");
        press.values.insert("new-name".to_owned(), name.into());
        press.values.insert("new-seed".to_owned(), "5".into());
        press
    };
    assert_eq!(
        refusal(anna.press(new("1", "lobby"))).reason,
        Reason::Invalid
    );
    let refused = refusal(player(&pages, BEN).press(new("2", "Sky")));
    assert_eq!(refused.reason, Reason::NotAllowed, "{refused}");
    let begun = anna.press(new("3", "Sky"));
    assert!(matches!(begun, Ok(Outcome::Order(_))), "{begun:?}");
    assert_eq!(square.town.asked().len(), 1);
    let far = |id: &str| anna.order(Order::new(id));
    let going = far("3").unwrap();
    assert_eq!((going.end, going.cancel), (None, None));

    let delete = |id: &str, asked: bool| {
        let mut press = Press::new(id, worlds::PAGE, "delete");
        press.object = Some("minecraft:lobby".to_owned());
        press.asked = asked;
        anna.press(press)
    };
    let Ok(Outcome::Ask(what)) = delete("4", false) else {
        panic!("it has to ask")
    };
    assert!(what.contains("Delete lobby?"), "{what}");
    assert_eq!(square.town.asked(), [] as [String; 0]);
    let begun = delete("6", true);
    assert!(matches!(begun, Ok(Outcome::Order(_))), "{begun:?}");
    let mut third = Press::new("5", kept::PAGE, "restore");
    third.object = Some("3".to_owned());
    assert_eq!(refusal(anna.press(third.clone())).reason, Reason::Limit);

    let orders = square.town.orders.lock().unwrap().clone();
    let copied = Far {
        done: 200_000_000,
        all: 800_000_000,
    };
    square.orders.runs(&orders[0]);
    let runs = far("3").unwrap().text;
    square.orders.copies(&orders[0], Some(copied));
    let told = far("3").unwrap().text.unwrap();
    assert!(told.contains("200 of 800 MB"), "{told}");
    square.orders.copies(&orders[0], None);
    assert_eq!(far("3").unwrap().text, runs);
    let end = |order, how, why| {
        square
            .orders
            .end(&square.places, order, (how, why))
            .unwrap();
    };
    end(&orders[0], How::Done, None);
    end(
        &orders[1],
        How::Failed,
        Some("The disk is full.".to_owned()),
    );
    assert_eq!(far("3").unwrap().end, Some(End::Done));
    let failed = far("6").unwrap();
    assert_eq!(failed.end, Some(End::Failed));
    assert_eq!(failed.text.as_deref(), Some("The disk is full."));
    // Another start of the server, which has only the files.
    let after = Orders::default();
    assert_eq!(after.read(&square.places, []), []);
    assert!(matches!(
        after.standing(&orders[0].plugin, orders[0].id),
        Standing::Ended(_)
    ));
    third.id = "7".to_owned();
    assert!(matches!(anna.press(third), Ok(Outcome::Order(_))));
}

#[test]
fn a_new_one_needs_no_more_than_a_panel_asks_for() {
    let (square, pages) = square("made");
    let anna = player(&pages, ANNA);
    let make = |id: &str, page: &str, name: &str, values: Values| {
        let change = Change::on(page, Some(name)).make(values);
        let done = anna.apply(Apply::new(id, vec![change]));
        assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    };
    let area = "cuboid minecraft:arena 0,60,0 2,63,0".into();
    let area = Values::from([("area".to_owned(), area)]);
    make("1", portals::PAGE, "gate", area);
    make("2", groups::PAGE, "games", Values::new());
    assert!(square.view().portals().find("gate").is_some());
    assert!(square.view().groups().find("games").is_some());
}

#[test]
fn settings_count_at_once() {
    let (square, pages) = square("settings");
    let console = console(&pages);
    let seen = console.read_all(settings::PAGE, None).unwrap();
    let path = "deleted-worlds.keep-for";
    let version = seen.values[path].version.clone();
    let change = Change::on(settings::PAGE, None).set(path, 5, version);
    let done = console.apply(Apply::new("1", vec![change]));
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    assert_eq!(square.view().settings.deleted_worlds.keep_for, 5);
}

#[test]
fn only_what_is_different_is_told() {
    let (square, _) = square("news");
    let old = square.view();
    square.town.edit("lobby", |entry| {
        Part::find("pvp")
            .unwrap()
            .set(&mut entry.properties, Some("false"))
            .unwrap();
    });
    square.town.keep(4, "gone", 1);
    let [worlds, kept, portals, groups] = changed(&old, &square.view());
    assert_eq!(worlds, (worlds::PAGE, vec!["minecraft:lobby".to_owned()]));
    assert_eq!(kept, (kept::PAGE, vec!["4".to_owned()]));
    assert!(portals.1.is_empty() && groups.1.is_empty());
}
