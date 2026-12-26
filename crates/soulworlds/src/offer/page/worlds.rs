//! The page with all worlds: their properties, and what `/worlds` can do with them.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulkit::message::Message;
use soulkit_api::panel::{Block, Choice, Mark, Noun, Options, Press, Shape, When};
use soulkit_api::{Reason, Refused};
use soulkit_server::Soon;
use soulkit_server::panel::{Ask, Asker, Beside, Did, Found, No, Objects, Step, Table};
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;
use soulworlds_api::Work;
use soulworlds_commands::foreign::{Line, quoted, world_line};
use soulworlds_commands::is_shown_to;
use soulworlds_core::name::Key;
use soulworlds_core::view::{View, World};
use soulworlds_core::world::property::{
    Access, Beings, Loading, Look, Part, Play, Properties, Property, Respawn, Travel,
};

use super::change::{self, Bad, apply};
use super::object::{self, About, Object, Sort, Values, asked, shown, texts, title, typed};
use super::press::{is_on, resets, say, text, work};
use super::{Ground, is_online, may_see};

/// What the page is called, for ever.
pub const PAGE: &str = "worlds";

/// What somebody needs to see worlds, as with `/worlds list`.
const TO_SEE: &str = "soulworlds.core.list.worlds";

/// What follows from the rest, or is changed by the buttons.
const DERIVED: [&str; 9] = [
    "name",
    "loaded",
    "players",
    "environment",
    "generator",
    "seed",
    "structures",
    "groups",
    "identity",
];

/// Those that change more than what is allowed at a place, or cost speed.
const CAREFUL: [&str; 12] = [
    "gamemode",
    "allow-flight",
    "player-limit",
    "world-blacklist",
    "entryfee-enabled",
    "entryfee-amount",
    "entryfee-currency",
    "scale",
    "auto-load",
    "unload-empty-after",
    "view-distance",
    "simulation-distance",
];

/// So many proposals an answer has.
const PROPOSED: usize = 50;

pub struct OfWorld;

impl Sort for OfWorld {
    fn tidy(path: &str, value: &Data) -> Option<Data> {
        let part = Part::find(path)?;
        let mut of = Properties::default();
        part.set(&mut of, Some(&typed(value))).ok()?;
        Some(object::value(part, &part.get(&of)))
    }
}

/// The worlds, as objects.
pub struct Worlds<G>(Arc<G>);

/// The page, for a panel.
pub fn page<G: Ground>(ground: &Arc<G>) -> Table<Worlds<G>> {
    let worlds = Arc::new(Worlds(Arc::clone(ground)));
    let (new, rules, near) = (Arc::clone(ground), Arc::clone(ground), Arc::clone(ground));
    let mut table = Table::new(PAGE, "Worlds", Arc::clone(&worlds))
        .info(|info| {
            let help = "All worlds SoulWorlds knows, loaded or not. A deleted world stays among the \
                        deleted ones for a while and can come back.";
            info.help = Some(help.to_owned());
        })
        .object(|| 0, blocks)
        .noun(Noun::new("world", "worlds"), "There is no world yet.")
        .columns(["loaded", "players", "environment", "alias", "groups"])
        .searched(["alias"])
        .filters(["loaded", "environment", "groups", "hidden"])
        .block(new_world())
        .does("new", move |press, who| make(&*new, press, who))
        .options("rule-name", move |options| {
            let all = rules.with(|caller| caller.own().server.game_rules());
            let typed = options.text.as_deref().unwrap_or_default().to_lowercase();
            let all = all.iter().filter(|rule| rule.name.to_lowercase().contains(&typed));
            let all = all.map(|rule| Choice::new(&*rule.name));
            all.take(PROPOSED).collect()
        });
    for part in Part::all() {
        let has_options = part
            .choices()
            .iter()
            .any(|choice| !matches!(choice, soulworlds_core::world::property::Choice::Word(_)));
        if has_options {
            let near = Arc::clone(&near);
            let propose = move |options: &Options| propose(&*near, part, options);
            table = table.options(&part.to_string(), propose);
        }
    }
    for id in BUTTONS {
        let worlds = Arc::clone(&worlds);
        table = table.does(id, move |press, who| worlds.press(id, press, who));
    }
    table
}

/// Worlds, and what else can be typed for a property.
fn propose<G: Ground>(ground: &G, part: Part, options: &Options) -> Vec<Choice> {
    use soulworlds_core::world::property::Choice as Kind;
    let typed = options.text.as_deref().unwrap_or_default().to_lowercase();
    let mut all = Vec::new();
    for choice in part.choices() {
        match choice {
            Kind::Word(word) => all.push(Choice::new(word)),
            Kind::World => {
                let view = ground.view();
                all.extend(
                    view.worlds()
                        .iter()
                        .map(|world| Choice::new(&*world.entry.name)),
                );
            }
            // The panel knows those of the game itself.
            _ => {}
        }
    }
    all.retain(|one| one.value.to_lowercase().contains(&typed));
    all.truncate(PROPOSED);
    all
}

fn environments() -> Shape {
    let all = [
        ("normal", "Normal"),
        ("nether", "Nether"),
        ("the_end", "End"),
    ];
    Shape::word(all.map(|(word, title)| Choice::new(word).title(title)))
}

fn reset_shape() -> Shape {
    let all = [
        ("config", "The properties"),
        ("gamerules", "The game rules"),
        ("border", "The world border"),
    ];
    Shape::list(
        Shape::word(all.map(|(word, title)| Choice::new(word).title(title))),
        3,
    )
}

fn send_away(path: &str) -> Block {
    asked(path, "Send players away first", Shape::yes_no())
        .default(false)
        .help("Players who are there go to the main world. Without it nothing is done while somebody is there.")
}

/// The button that makes a world.
fn new_world() -> Block {
    Block::button("new", "New world")
        .help("Makes a new world, as /worlds create does.")
        .mark(Mark::Careful)
        .with(
            "blocks",
            vec![
                asked("new-name", "Name", Shape::text(1, Some(100)))
                    .help("One word, such as arena. Players type it."),
                asked("new-environment", "Kind", environments()).default("normal"),
                asked("new-seed", "Seed", Shape::text(1, Some(100)))
                    .help("A number or any text. Without one it is random.")
                    .optional(),
                asked("new-generator", "Generator", Shape::text(1, Some(200)))
                    .help("What makes the ground, as /worlds generators lists it. Without one: the usual ground.")
                    .optional(),
                asked("new-structures", "Villages, temples and the like", Shape::yes_no())
                    .default(true),
            ],
        )
}

fn make<G: Ground>(ground: &G, press: &Press, who: &Asker) -> Result<Did, No> {
    let name = text(press, "new-name").ok_or_else(|| missing("a new world needs a name"))?;
    let mut create = Work::create(name);
    if let Some(environment) = text(press, "new-environment") {
        create.environment = environment;
    }
    create.seed = text(press, "new-seed");
    create.generator = text(press, "new-generator");
    create.structures = press.values.get("new-structures") != Some(&Data::Bool(false));
    work(ground, press, who, &create)
}

fn missing(text: &str) -> Refused {
    Refused::new(Reason::Invalid, text)
}

/// All of them but `new`.
const BUTTONS: [&str; 9] = [
    "load", "unload", "clone", "regen", "delete", "remove", "rules", "rule", "spawn",
];

fn buttons() -> Vec<Block> {
    let button =
        |id: &str, title: &str, mark, help: &str| Block::button(id, title).mark(mark).help(help);
    let loaded = |is: bool| When::is("loaded", [is]);
    vec![
        button("load", "Load", Mark::Normal, "Opens the world.").when(loaded(false)),
        button(
            "unload",
            "Unload",
            Mark::Careful,
            "Closes the world. It stays in the list and can be loaded again.",
        )
        .when(loaded(true))
        .with("blocks", vec![send_away("unload-away")]),
        button(
            "clone",
            "Copy",
            Mark::Careful,
            "Makes a copy with a name of its own. While that goes on the world is not loaded.",
        )
        .with(
            "blocks",
            vec![
                asked("clone-name", "Name of the copy", Shape::text(1, Some(100))),
                asked("clone-reset", "Not taken over", reset_shape()).optional(),
                send_away("clone-away"),
            ],
        ),
        button(
            "regen",
            "Make anew",
            Mark::Careful,
            "Gives the world new ground. What is built there is gone; how it was is kept for a while.",
        )
        .with(
            "blocks",
            vec![
                asked("regen-new", "Another seed", Shape::yes_no())
                    .default(false)
                    .help("Without it the ground is the same as at the beginning."),
                asked("regen-seed", "This seed", Shape::text(1, Some(100)))
                    .help("With another seed: which one. Without one it is random.")
                    .when(When::is("regen-new", [true]))
                    .optional(),
                asked("regen-reset", "Reset as well", reset_shape()).optional(),
                send_away("regen-away"),
            ],
        ),
        button(
            "delete",
            "Delete",
            Mark::Careful,
            "Deletes the world. It is kept for a while and can come back.",
        )
        .with(
            "blocks",
            vec![
                asked("delete-now", "For good", Shape::yes_no())
                    .default(false)
                    .help("Does not keep it: nothing brings it back."),
                send_away("delete-away"),
            ],
        ),
        button(
            "remove",
            "Take off the list",
            Mark::Careful,
            "SoulWorlds forgets the world with its properties. Its folder stays, and /worlds import takes it in again.",
        )
        .with("blocks", vec![send_away("remove-away")]),
    ]
}

/// What the server keeps itself, which needs a loaded world.
fn server_buttons() -> Vec<Block> {
    let is_loaded = || When::is("loaded", [true]);
    vec![
        Block::button("rules", "Show the game rules")
            .mark(Mark::Normal)
            .help("Lists all of them with their values.")
            .when(is_loaded()),
        Block::button("rule", "Set a game rule")
            .mark(Mark::Careful)
            .when(is_loaded())
            .with(
                "blocks",
                vec![
                    asked("rule-name", "Game rule", Shape::text(1, Some(100))).options(),
                    asked("rule-value", "Value", Shape::text(1, Some(100)))
                        .help("true, false or a number."),
                ],
            ),
        Block::button("spawn", "Move the spawn")
            .mark(Mark::Normal)
            .when(is_loaded())
            .with(
                "blocks",
                vec![
                    asked("spawn-at", "Where to", Shape::text(1, Some(100)))
                        .help("x,y,z such as 0.5,64,0.5. In the game /worlds setspawn takes where you stand."),
                ],
            ),
    ]
}

impl<G: Ground> Worlds<G> {
    fn press(&self, id: &str, press: &Press, who: &Asker) -> Result<Did, No> {
        let name = press.object.as_deref().unwrap_or_default();
        let view = self.0.view();
        let key = find(&view, name).map(|world| world.entry.key.clone());
        let key = key.ok_or_else(|| Refused::not_found(&format!("world {name}")))?;
        let world = key.as_str();
        let mut wanted = match id {
            "load" => Work::load(world),
            "unload" => Work::unload(world),
            "clone" => {
                let to = text(press, "clone-name");
                Work::copy(world, to.ok_or_else(|| missing("the copy needs a name"))?)
            }
            "regen" => {
                let mut regen = Work::regenerate(world);
                if is_on(press, "regen-new") {
                    regen.seed = text(press, "regen-seed");
                    regen.new_seed = true;
                }
                regen
            }
            "delete" => {
                let mut delete = Work::delete(world);
                delete.now = is_on(press, "delete-now");
                delete
            }
            "remove" => Work::remove(world),
            _ => {
                let line = line(id, press, world)?;
                let done = say(&*self.0, press, who, &line)?;
                return Ok(match id {
                    // The world answers later: it looks at the place first.
                    "spawn" => {
                        let text =
                            "The spawn is being moved. The console says so if it cannot be there.";
                        soulkit_api::panel::Pressed::text(text).into()
                    }
                    _ => done,
                });
            }
        };
        wanted.reset = resets(press, &format!("{id}-reset"));
        wanted.send_away = is_on(press, &format!("{id}-away"));
        work(&*self.0, press, who, &wanted)
    }

    fn value(&self, view: &View, world: &World, path: &str) -> Option<Data> {
        let entry = &world.entry;
        Some(match path {
            "name" => (&*entry.name).into(),
            "loaded" => world.is_open().into(),
            "players" => {
                let players = if world.is_open() {
                    self.0.players_in(&entry.key)
                } else {
                    0
                };
                Data::Int(i64::try_from(players).unwrap_or(i64::MAX))
            }
            "environment" => entry.environment.word().into(),
            "generator" if entry.generator.is_empty() => return None,
            "generator" => (&*entry.generator).into(),
            "seed" => entry.seed?.to_string().into(),
            "structures" => entry.has_structures.into(),
            "groups" => groups(view, world),
            "identity" => soulkit::uuid::write(entry.identity?.0).into(),
            _ => {
                let part = Part::find(path)?;
                object::value(part, &part.get(&entry.properties))
            }
        })
    }
}

/// The groups for inventories a world is in.
fn groups(view: &View, world: &World) -> Data {
    let (name, key) = (&*world.entry.name, &world.entry.key);
    if let Some(group) = view.claimed_group(name, key) {
        return texts([group]);
    }
    let all = view.groups().all().iter();
    texts(
        all.filter(|group| group.has(name, key))
            .map(|group| soulworlds_core::named::Named::name(&**group)),
    )
}

/// The line of a button that is over at once.
fn line(id: &str, press: &Press, world: &str) -> Result<Line, Refused> {
    let needed = |field: &str| text(press, field).ok_or_else(|| missing("a value is missing"));
    let line = match id {
        "rules" => Line::new("", "gamerule list", format!("{} --page 1", quoted(world))),
        "rule" => {
            let (rule, value) = (needed("rule-name")?, needed("rule-value")?);
            let behind = format!("{} {} {}", quoted(&rule), quoted(&value), quoted(world));
            Line::new("", "gamerule set", behind)
        }
        "spawn" => {
            let at = needed("spawn-at")?.split_whitespace().collect::<String>();
            Line::new("", "setspawn", quoted(&format!("{world}:{at}")))
        }
        _ => return Err(Refused::not_found("such button")),
    };
    if line.behind.contains(char::is_control) {
        return Err(missing("it has to be one line"));
    }
    Ok(line)
}

/// The world with this name on the page, which is its id.
fn find<'v>(view: &'v View, name: &str) -> Option<&'v World> {
    let world = view.get(&Key::parse(name)?)?;
    // One name only.
    (world.entry.key.as_str() == name).then_some(world)
}

/// Everything somebody can change about it.
fn read(world: &World) -> Values {
    let of = &world.entry.properties;
    let all = Part::all().map(|part| (part.to_string(), object::value(part, &part.get(of))));
    all.collect()
}

fn lines(
    _: &View,
    name: &str,
    before: Option<&Values>,
    after: Option<&Values>,
) -> Result<change::Lines, Bad> {
    let key = Key::parse(name);
    let (Some(key), Some(before), Some(after)) = (key, before, after) else {
        return Err(Bad(
            String::new(),
            Message::text("a button makes and deletes worlds"),
        ));
    };
    let differs = after
        .iter()
        .filter(|(path, value)| before.get(*path) != Some(*value));
    let lines = differs
        .filter_map(|(path, value)| Some(world_line(&key, Part::find(path)?, Some(&typed(value)))));
    Ok((lines.collect(), None))
}

/// The page of a world.
fn blocks() -> Vec<Block> {
    let field = |part: Part| {
        let path = part.to_string();
        let of = Properties::default();
        let is_careful = CAREFUL.contains(&&*path)
            || part.short().ends_with("rate")
            || part.short().ends_with("limit");
        About {
            title: title(&part.short()),
            help: part.about(),
            shape: part.shape(),
            is_list: part.is_list(),
            choices: part.choices(),
            none: part.none(),
            default: object::value(part, &part.get(&of)),
            path,
        }
        .field(if is_careful {
            Mark::Careful
        } else {
            Mark::Normal
        })
    };
    let section = |id: &str, title: &str, all: &'static [Property<Properties>]| {
        Block::section(id, title, all.iter().map(|one| field(Part::Own(one))))
    };
    let spawning = Beings::ALL.into_iter().map(|(word, beings)| {
        let all = Part::all().filter(|part| matches!(part, Part::Of(of, _) if *of == beings));
        Block::section(
            format!("spawning-{word}"),
            format!("Spawning: {}", word.replace('_', " ")),
            all.map(field),
        )
    });
    let mut all = vec![
        Block::section(
            "about",
            "World",
            [
                shown("name", "Name", Shape::text(1, None)),
                shown("loaded", "Loaded", Shape::yes_no()),
                shown("players", "Players", Shape::whole(0, i64::MAX)),
                shown("environment", "Kind", environments()),
                shown("generator", "Generator", Shape::text(1, None)).optional(),
                shown("seed", "Seed", Shape::text(1, None)).optional(),
                shown("structures", "Villages, temples and the like", Shape::yes_no()),
                shown("groups", "Inventory groups", Shape::list(Shape::text(1, None), 1000)),
                shown("identity", "Identity", Shape::text(1, None))
                    .help("Stays the same when the world is renamed, made anew, or deleted and restored.")
                    .optional(),
            ],
        ),
        section("look", "How it is shown", Look::PROPERTIES),
        section("play", "Playing there", Play::PROPERTIES),
        section("access", "Who may go there", Access::PROPERTIES),
        section("respawn", "Dying and beds", Respawn::PROPERTIES),
        section("travel", "Portals", Travel::PROPERTIES),
        section("loading", "Loading", Loading::PROPERTIES),
        Block::section("server", "Game rules and spawn", server_buttons()),
    ];
    all.extend(spawning);
    all.push(Block::section("works", "What can be done", buttons()));
    all
}

impl<G: Ground> Objects for Worlds<G> {
    type Object = Object<OfWorld>;

    fn list(&self, ask: &Ask) -> Found<Self::Object> {
        let view = self.0.view();
        let all = view.worlds().iter();
        let all = all.filter(|world| self.shows(&ask.who, world));
        let all = all.map(|world| (world.entry.key.as_str().to_owned(), world));
        let value = |world: &&World, path: &str| self.value(&view, world, path);
        let found = ask.find_with(all, value, |name, world, text| {
            let alias = &world.entry.properties.look.alias;
            [name, &world.entry.name, alias]
                .iter()
                .any(|one| one.to_lowercase().contains(text))
        });
        let objects = found.objects.into_iter();
        let objects = objects.map(|(name, world)| (name, Object::new(read(world))));
        let mut answer = Found::new(objects.collect());
        (answer.next, answer.total) = (found.next, found.total);
        answer
    }

    fn get(&self, name: &str) -> Option<Self::Object> {
        Some(Object::new(read(find(&self.0.view(), name)?)))
    }

    fn apply(&self, step: &mut Step<Self::Object>) -> Result<(), No> {
        apply(
            &*self.0,
            step,
            |view, name| Some(read(find(view, name)?)),
            lines,
        )
    }

    fn saving(&self) -> Option<&Soon> {
        Some(self.0.saving())
    }

    /// Commands are run, which may ask other plugins and wait for them.
    fn touches_files(&self) -> bool {
        true
    }

    fn beside(&self, name: &str) -> Beside {
        let view = self.0.view();
        let Some(world) = find(&view, name) else {
            return Beside::default();
        };
        let value = |path: &&str| Some(((*path).to_owned(), self.value(&view, world, path)?));
        Beside {
            derived: DERIVED.iter().filter_map(value).collect::<BTreeMap<_, _>>(),
            ..Beside::default()
        }
    }

    fn may_see(&self, who: &Asker) -> bool {
        may_see(&*self.0, who, TO_SEE)
    }

    fn may_read(&self, who: &Asker, name: &str) -> bool {
        let view = self.0.view();
        find(&view, name).is_none_or(|world| self.shows(who, world))
    }

    fn unsaved(&self, _: &str) -> Option<String> {
        self.0.written().problem
    }

    fn title(&self, name: &str, object: &Self::Object) -> Option<String> {
        let _ = object;
        Some(find(&self.0.view(), name)?.entry.name.to_string())
    }
}

impl<G: Ground> Worlds<G> {
    /// Whether a world is in lists for somebody, as with `/worlds list`.
    fn shows(&self, who: &Asker, world: &World) -> bool {
        let ground = &*self.0;
        let player = who.person.player.map(Uuid::to_u128);
        let player = player.filter(|player| is_online(ground, *player));
        let own = who.person.kind == soulkit_api::panel::Asks::Player;
        ground.with(|caller| match player.filter(|_| own) {
            Some(player) => {
                is_shown_to(world, &caller.own().view, &|node| ground.may(player, node))
            }
            None => is_shown_to(world, &caller.own().view, &|_| true),
        })
    }
}
