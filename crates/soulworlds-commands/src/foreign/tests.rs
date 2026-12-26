use std::sync::Arc;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::Somebody;
use soulworlds_core::group::{Group, Shares, Worlds};
use soulworlds_core::name::Key;
use soulworlds_core::portal::Portal;
use soulworlds_core::world::property::Part;

use super::*;
use crate::testing::{Town, english};

const BEN: u128 = 2;

fn key(name: &str) -> Key {
    Key::parse(name).unwrap()
}

/// Runs lines on one trial, each as the one before has left it.
fn tried(town: &Town, player: Option<u128>, lines: &[Line]) -> Result<Arc<Trial>, Stopped> {
    let console = Somebody::console(town.seen());
    let trial = Arc::new(Trial::new(town.seen().view));
    for line in lines {
        let may = |_, node: &str| !node.contains("modify") || player != Some(BEN);
        let own = Behalf::new(&console, &may, "panel", player).trying(&trial);
        own.run(line, true)?;
    }
    Ok(trial)
}

#[test]
fn lines_count_together_and_not_over_somebody_else() {
    let town = Town::new("through-worlds", &["Arena", "lobby"]);
    let part = |name: &str| Part::find(name).unwrap();
    let lines = [
        world_line(&key("arena"), part("alias"), Some("The \"Big\" Hall")),
        world_line(&key("arena"), part("spawning.monster.spawn"), Some("false")),
        world_line(&key("lobby"), part("pvp"), Some("false")),
    ];
    let trial = tried(&town, None, &lines).unwrap();
    assert!(town.entry("arena").properties.look.alias.is_empty());
    assert_eq!(
        trial.commit(&town.seen(), Sender::Console),
        Ok(Committed::Done)
    );
    let arena = town.entry("arena").properties;
    assert_eq!(&*arena.look.alias, "The \"Big\" Hall");
    assert_eq!(part("spawning.monster.spawn").get(&arena), "false");
    assert!(!town.entry("lobby").properties.play.pvp);

    let back = [world_line(&key("arena"), part("alias"), None)];
    let trial = tried(&town, None, &back).unwrap();
    town.edit("arena", |entry| entry.properties.play.hunger = false);
    let late = trial.commit(&town.seen(), Sender::Console);
    assert_eq!(late, Ok(Committed::TooLate));
    assert!(!town.entry("arena").properties.look.alias.is_empty());

    let refused = tried(&town, Some(BEN), &back).unwrap_err();
    let Stopped::NotAllowed(why) = refused else {
        panic!("{refused:?}")
    };
    let told = english().text(&why);
    assert_eq!(
        told,
        "You need the permission soulworlds.core.modify for that."
    );
    let wrong = [world_line(&key("arena"), part("pvp"), Some("maybe"))];
    assert!(matches!(
        tried(&town, None, &wrong),
        Err(Stopped::Refused(_))
    ));
}

#[test]
fn portals_and_groups_become_what_they_shall_be() {
    let town = Town::new("through-tables", &["Arena", "lobby"]);
    let area = BlockBox::new(BlockPos::new(0, 60, 0), BlockPos::new(2, 63, 0));
    let mut gate = Portal::new("Gate", key("arena"), area, &town.seen().view);
    gate.rules.action = "w:lobby".into();
    gate.rules.price = 2.5;
    let console = Somebody::console(town.seen());
    let trial = Arc::new(Trial::new(town.seen().view));
    for line in portal_lines(None, &gate) {
        let own = Behalf::new(&console, &|_, _| true, "panel", None);
        let own = own.trying(&trial).at(Some((gate.world.clone(), gate.area)));
        own.run(&line, true).unwrap();
    }
    assert_eq!(
        trial.commit(&town.seen(), Sender::Console),
        Ok(Committed::Done)
    );
    assert_eq!(town.seen().view.portals().find("gate"), Some(&gate));

    let mut command = gate.clone();
    command.rules.action_type = soulworlds_core::portal::ActionType::Command;
    command.rules.action = "spawn".into();
    let trial = tried(&town, None, &portal_lines(Some(&gate), &command)).unwrap();
    assert_eq!(trial.view().portals().find("gate"), Some(&command));

    let worlds = |names: &[&str]| {
        names
            .iter()
            .map(|name| Worlds::read(name).unwrap())
            .collect()
    };
    let mut games = Group::new("Games");
    games.worlds = worlds(&["arena", "r=game_[0-9]{1,2}", "later"]);
    games.shares = Shares::read(["inventory", "xp"]).unwrap();
    let trial = tried(&town, None, &group_lines(None, &games)).unwrap();
    assert_eq!(
        trial.commit(&town.seen(), Sender::Console),
        Ok(Committed::Done)
    );
    let made = town.seen().view.groups().find("games").cloned().unwrap();
    assert_eq!((made.shares, made.worlds.len()), (games.shares, 3));

    let mut other = made.clone();
    other.worlds = worlds(&["lobby", "r=game_[0-9]{1,2}"]);
    other.shares = Shares::read(["health"]).unwrap();
    other.disabled = Shares::read(["xp"]).unwrap();
    let trial = tried(&town, None, &group_lines(Some(&made), &other)).unwrap();
    let now = trial.view().groups().find("games").cloned().unwrap();
    assert_eq!((now.shares, now.disabled), (other.shares, other.disabled));
    assert!(now.worlds.len() == 2 && other.worlds.iter().all(|one| now.worlds.contains(one)));
    let trial = tried(&town, None, &[group_goes(&made)]).unwrap();
    assert!(trial.view().groups().find("games").is_none());
}

#[test]
fn work_asks_first_and_belongs_to_its_order() {
    let town = Town::new("through-work", &["Arena"]);
    let console = Somebody::console(town.seen());
    let delete = Line::new("", "delete", quoted("arena"));
    let order = Arc::new(Order {
        id: 5,
        plugin: "panel".into(),
        work: "delete".into(),
        world: "arena".into(),
    });
    let run = |is_agreed| {
        let own = Behalf::new(&console, &|_, _| true, "panel", None);
        own.ordering(Arc::clone(&order)).run(&delete, is_agreed)
    };
    let Err(Stopped::Ask(why)) = run(false) else {
        panic!("nobody was asked")
    };
    assert!(english().text(&why).starts_with("Delete Arena?"));
    assert_eq!(town.asked(), [] as [String; 0]);
    assert_eq!(
        run(true).unwrap(),
        [Message::new("kept.delete.begun").arg("Arena")]
    );
    assert_eq!(town.asked().len(), 1);
    assert_eq!(*town.orders.lock().unwrap(), [order]);
}
