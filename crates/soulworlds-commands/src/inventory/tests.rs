//! What is typed, what is asked, and what comes of it.

use soulkit::testing::{Somebody, complete_line, type_line};
use soulworlds_core::world::Identity;

use crate::COMMANDS;
use crate::testing::{Town, english};

fn town(name: &str) -> Town {
    let town = Town::new(name, &["overworld", "arena", "mine"]);
    for (number, name) in (1..).zip(["overworld", "arena", "mine"]) {
        town.edit(name, |entry| entry.identity = Some(Identity(number)));
    }
    town
}

/// Types it below `/worlds inventories`, with what the town is by then.
fn typed(town: &Town, line: &str) -> Vec<String> {
    let anna = Somebody::player(town.seen());
    let line = format!("/worlds inventories {line}");
    type_line(COMMANDS, &line, &anna, &english()).lines
}

/// Types it, agrees, and answers the question.
fn agreed(town: &Town, line: &str) -> String {
    let anna = Somebody::player(town.seen());
    let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
    let asked = typed(&format!("/worlds inventories {line}"));
    assert!(
        asked[1].starts_with("Type /worlds confirm 123"),
        "{asked:?}"
    );
    assert_eq!(town.asked(), Vec::<String>::new());
    typed("/worlds confirm 123");
    asked[0].clone()
}

#[test]
fn groups_are_made_changed_and_shown() {
    let town = town("groups");
    let told = typed(&town, "create-group games arena all");
    assert_eq!(told[0], "games: the worlds arena share all.");
    assert!(told[1].ends_with(
        "/worlds inventories bulkedit playerprofile clone-world-group @all world=arena group=games"
    ));
    assert_eq!(
        typed(&town, "create-group Games mine all")[0],
        "There is a group Games already."
    );
    assert!(typed(&town, "add-worlds games moon")[0].starts_with("There is no world moon."));
    let told = typed(&town, "add-worlds games mine,sky_* --skip-exist-check");
    assert_eq!(told, ["games: the worlds arena, mine, sky_* share all."]);
    let told = typed(&town, "remove-shares games health");
    assert!(told[0].contains("arena, mine, sky_* share "), "{told:?}");
    let told = typed(&town, "add-disabled-shares games xp");
    assert!(told[0].ends_with("They leave xp alone."), "{told:?}");
    assert!(typed(&town, "remove-worlds games moon")[0].starts_with("moon does not stand"));
    typed(&town, "remove-worlds games MINE");
    let told = typed(&town, "info games").join("\n");
    assert!(
        told.contains("Group games") && told.contains("arena, sky_*"),
        "{told}"
    );
    let told = typed(&town, "info arena").join("\n");
    assert!(
        told.contains("games") && told.contains("for itself"),
        "{told}"
    );
    assert_eq!(typed(&town, "list").len(), 3);
    assert!(agreed(&town, "delete-group games").starts_with("Delete the group games?"));
    assert_eq!(
        typed(&town, "info games")[0],
        "There is no world or group games."
    );
}

#[test]
fn a_conflict_is_refused_and_one_that_is_there_can_shrink() {
    let town = town("conflict");
    typed(&town, "create-group one arena inventory");
    let told = typed(&town, "create-group two arena all");
    assert!(
        told[0].starts_with("Then one and two would both share this in arena:"),
        "{told:?}"
    );
    typed(&town, "create-group two mine all");
    assert!(typed(&town, "add-worlds two arena")[0].starts_with("Then one and two"));
    assert_eq!(
        typed(&town, "check-group-conflicts"),
        ["No two groups share the same in one world."]
    );
    // By hand it can be made all the same.
    let town = self::town("conflict-by-hand");
    let file = "[groups.one]\nworlds = ['arena']\nshares = ['inventory']\n\
        [groups.two]\nworlds = ['arena']\nshares = ['all']\n";
    std::fs::write(town.folder.join("groups.toml"), file).unwrap();
    let told = typed(&town, "reload");
    assert_eq!(told, ["Settings and texts are up to date."]);
    assert!(
        typed(&town, "check-group-conflicts")[0].starts_with("In arena the groups one and two")
    );
    let told = typed(&town, "remove-shares two armor");
    assert!(told[0].starts_with("two: "), "{told:?}");
}

#[test]
fn an_optional_share_is_switched() {
    let town = town("toggle");
    assert_eq!(
        typed(&town, "toggle last_location"),
        ["last_location is on now."]
    );
    assert_eq!(
        typed(&town, "toggle last_location"),
        ["last_location is off now."]
    );
    assert!(typed(&town, "toggle xp")[0].starts_with("xp is always on."));
}

#[test]
fn sets_are_shown_and_given_to() {
    let town = town("sets");
    assert_eq!(typed(&town, "view Ben arena"), Vec::<String>::new());
    typed(&town, "modify Cleo group=default -e");
    let asked = town.asked();
    assert!(asked[0].starts_with("show 1 2 arena world-2:"), "{asked:?}");
    assert!(
        asked[0].ends_with("None chest false change false"),
        "{asked:?}"
    );
    assert!(asked[1].starts_with("show 1 3 default group:"), "{asked:?}");
    assert!(asked[1].ends_with("chest true change true"), "{asked:?}");
    assert!(typed(&town, "view Ben arena creative")[0].starts_with("Game modes have no"));
    typed(&town, "give Ben arena stone 65");
    assert_eq!(town.asked(), ["give 2 arena None stone 65"]);
    town.configure(
        "inventories.share-handling.enable-gamemode-share-handling",
        "true",
    );
    typed(&town, "give Ben arena creative stone");
    assert_eq!(town.asked(), ["give 2 arena Some(1) stone 1"]);
    assert_eq!(
        typed(&town, "give Ben arena survival moon"),
        ["No such item."]
    );
}

#[test]
fn many_players_are_changed_after_a_question_and_changed_back() {
    let town = town("many");
    let clear = "bulkedit playerprofile clear @all world=arena;group=default";
    let asked = agreed(&town, clear);
    assert_eq!(
        asked,
        "Empty everything of all 12 players in arena, the group default?"
    );
    let done = town.asked();
    assert!(
        done[0].starts_with(
            "All Change(Clear { of: Some([World(00000000-0000-0000-0000-000000000002), Group("
        ),
        "{done:?}"
    );
    let asked = agreed(&town, "bulkedit undo");
    assert_eq!(
        asked,
        "Take back the last change of many players, made 2 minutes ago?"
    );
    assert!(town.asked()[0].starts_with("All Change(Undo(1))"));
    assert!(typed(&town, "bulkedit undo")[0].starts_with("There is nothing to take back."));

    let asked = agreed(&town, "bulkedit playerprofile delete xp,lvl Ben,Cleo @all");
    assert_eq!(
        asked,
        "Empty xp, lvl of Ben, Cleo in all worlds and groups?"
    );
    assert!(town.asked()[0].starts_with("These([2, 3]) Change(Clear { of: None, "));
    let line = "bulkedit playerprofile clone-world-group @all world=arena group=default";
    let asked = agreed(&town, line);
    assert!(asked.ends_with("with what they have in arena?"), "{asked}");
    assert!(town.asked()[0].starts_with(
        "All Change(Copy { from: World(00000000-0000-0000-0000-000000000002), to: [(Group("
    ));
    let asked = agreed(
        &town,
        "bulkedit playerprofile clone-player Cleo Ben world=mine",
    );
    assert_eq!(
        asked,
        "Replace what Ben have in mine with what Cleo has there?"
    );
    assert!(town.asked()[0].starts_with(
        "These([2]) Copy { from: 3, of: Some([World(00000000-0000-0000-0000-000000000003)])"
    ));

    let same = "bulkedit playerprofile clone-world-group @all world=arena world=arena";
    assert!(typed(&town, same)[0].starts_with("A world or group cannot"));
    let modes = "bulkedit playerprofile clear @all @all creative";
    assert!(typed(&town, modes)[0].starts_with("Game modes have no"));
    let with = "bulkedit playerprofile clear @all group=default -i";
    agreed(&town, with);
    assert!(town.asked()[0].contains("World(00000000-0000-0000-0000-000000000001)"));
}

#[test]
fn a_selector_is_completed_piece_by_piece() {
    let town = town("selector");
    let anna = Somebody::player(town.seen());
    let offered = |typed: &str| {
        let line = format!("/worlds inv bulkedit playerprofile clear @all {typed}");
        let ends = complete_line(COMMANDS, &line, &anna).into_iter();
        let ends = ends.map(|own| own.rsplit(' ').next().unwrap_or_default().to_owned());
        ends.collect::<Vec<_>>()
    };
    assert_eq!(offered("w"), ["world="]);
    assert_eq!(offered("world=arena,mi"), ["world=arena,mine"]);
    assert_eq!(
        offered("world=arena;group=d"),
        ["world=arena;group=default"]
    );
}
