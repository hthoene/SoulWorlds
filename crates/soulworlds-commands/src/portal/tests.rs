use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::{Somebody, complete_line, type_line};
use soulworlds_core::name::Key;

use crate::COMMANDS;
use crate::testing::{Town, english};

fn typed(town: &Town, line: &str) -> Vec<String> {
    let anna = Somebody::player(town.seen());
    type_line(COMMANDS, line, &anna, &english()).lines
}

fn select(town: &Town, world: &str, end: [i32; 3]) {
    let [x, y, z] = end;
    let area = BlockBox::new(BlockPos::new(0, 64, 0), BlockPos::new(x, y, z));
    town.select(Key::parse(world).unwrap(), area);
}

#[test]
fn a_portal_is_made_changed_and_removed() {
    let town = Town::new("portals", &["overworld", "Arena"]);
    let typed = |line: &str| typed(&town, line);
    assert_eq!(
        typed("/wo p create exit"),
        ["Select a box first. /worlds portals wand gives you the tool for it."]
    );
    select(&town, "arena", [2, 66, 0]);
    assert_eq!(
        typed("/worlds portals create Exit"),
        [
            "The portal Exit is in Arena, with 9 blocks.",
            "It does nothing yet. /worlds portals modify destination says where it leads.",
        ]
    );
    assert!(typed("/wo p create EXIT")[0].contains("There is a portal EXIT already."));
    // It is selected as well.
    assert_eq!(
        typed("/wo p modify dest overworld"),
        ["destination of Exit is now overworld."]
    );
    assert_eq!(
        typed("/wo p list"),
        ["Portals", "Exit · Arena · leads to overworld"]
    );
    assert_eq!(
        typed("/wo p list overworld"),
        ["There are no portals here yet."]
    );
    assert_eq!(
        typed("/wo p modify exit action-type command"),
        [
            "action-type of Exit is now command.",
            "What it did before does not fit this kind, so it does nothing now.",
        ]
    );
    assert!(typed("/wo p modify exit action op:stop")[0].contains("Nobody becomes an operator"));
    typed("/wo p modify exit action console: say %player% is here");
    typed("/wo p modify safe no");
    typed("/wo p modify location overworld:5,64,5:6,64,5");
    let info = typed("/wo p info");
    for line in [
        "world: overworld",
        "location: 5,64,5:6,64,5",
        "action: console: say %player% is here",
        "safe-teleport: false",
        "owner: Anna",
    ] {
        assert!(info.iter().any(|own| own == line), "{line} in {info:?}");
    }
    assert!(typed("/wo p modify exit price -1").len() > 1);
    assert_eq!(typed("/wo p remove exit"), ["The portal Exit is gone."]);
    assert_eq!(typed("/wo p list"), ["There are no portals here yet."]);
}

#[test]
fn a_large_box_is_asked_about() {
    let town = Town::new("large-portal", &["overworld"]);
    town.configure("command.use-confirm-otp", "false");
    select(&town, "overworld", [99, 163, 99]);
    let asked = typed(&town, "/wo p create sky");
    assert!(asked[0].contains("1000000 blocks"), "{asked:?}");
    assert_eq!(town.seen().view.portals().all(), []);
    town.configure("portals.portal-creation.ask-above", "1000000");
    typed(&town, "/wo p create sky");
    assert_eq!(town.seen().view.portals().all().len(), 1);
}

#[test]
fn what_fits_is_offered() {
    let town = Town::new("portal-offers", &["overworld", "arena"]);
    select(&town, "arena", [0, 64, 0]);
    typed(&town, "/wo p create exit arena");
    let offered = |line: &str| {
        let anna = Somebody::player(town.seen());
        let before = line.rfind(' ').map_or(0, |at| at + 1);
        let all = complete_line(COMMANDS, line, &anna).into_iter();
        all.map(|whole| whole[before..].to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(offered("/wo p remove e"), ["exit"]);
    let actions = ["action-type", "action", "action-success-message"];
    assert_eq!(offered("/wo p modify exit act"), actions);
    assert_eq!(offered("/wo p modify exit action-type c"), ["command"]);
    assert_eq!(
        offered("/wo p modify exit location a"),
        ["arena:0,64,0:0,64,0"]
    );
    assert_eq!(offered("/wo tp p:"), ["p:exit"]);
    let settings = offered("/wo p config portal-u");
    assert!(
        settings.contains(&"portal-usage.portal-cooldown".to_owned()),
        "{settings:?}"
    );
}

#[test]
fn portals_have_settings_of_their_own() {
    let town = Town::new("portal-config", &[]);
    assert_eq!(
        typed(&town, "/wo p config portal-usage.portal-cooldown 5"),
        ["portals.portal-usage.portal-cooldown is now 5."]
    );
    let other = typed(&town, "/wo p config teleport.wait-at-most 5");
    assert_eq!(
        town.seen().view.settings.teleport.wait_at_most,
        20,
        "{other:?}"
    );
}
