//! `worlds.yml`: a table for each world by its key, with nearly the names our properties have.

use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::foreign::{Foreign, Value};
use soulkit::message::Message;

use super::old::{Ground, Grounds, Old};
use crate::name::Key;
use crate::view::View;
use crate::work::Spawn as Start;
use crate::world::property::{self, Beings, Properties, Property, Spawn};
use crate::world::{Entry, Environment};

/// What stands there and says nothing about the world, or is read by itself.
const OTHERS: [&str; 4] = ["read-only", "version", "generator", "spawn-location"];
/// What stands in front of a generator that a plugin of that server brings.
const OF_PLUGIN: &str = "bukkit:";

/// A world of the file.
#[derive(Clone, Debug)]
pub(super) struct OldWorld {
    pub key: Key,
    /// What the other files call it.
    pub name: Box<str>,
    pub line: usize,
    pub part: Foreign,
}

impl OldWorld {
    /// A value of the part nobody can change, which earlier versions had among the others.
    fn fixed(&self, name: &str) -> Option<&str> {
        let value = self.part.get(&["read-only", name]);
        value.or_else(|| self.part.get(&[name]))?.text()
    }

    /// Its spawn; `None` if there is none or it is damaged.
    fn spawn(&self) -> Option<Start> {
        let number = |name: &str| -> Option<f64> {
            let number = self.part.get(&["spawn-location", name])?.text()?.parse();
            number.ok().filter(|number: &f64| number.is_finite())
        };
        #[allow(
            clippy::cast_possible_truncation,
            reason = "an angle needs no more than the game keeps of it"
        )]
        let angle = |name| number(name).unwrap_or_default() as f32;
        Some(Start {
            at: [number("x")?, number("y")?, number("z")?],
            yaw: angle("yaw"),
            pitch: angle("pitch"),
        })
    }

    /// The world as the file has it.
    fn entry(&self, ground: &Ground, lost: &mut Vec<Problem>) -> Entry {
        let mut say = |key: &str, line, what| lost.push(self.part.problem(key, line, what));
        let kind = self.fixed("environment").and_then(Environment::parse);
        let mut environment = kind.unwrap_or_default();
        let facts = &ground.facts;
        // The disk knows better than the file.
        if let Some(first) = facts.kinds.first()
            && !facts.kinds.contains(&environment)
        {
            let what = Message::new("moving.import.kind").arg(first.word());
            say("read-only.environment", self.line, what);
            environment = *first;
        }
        let seed = self.fixed("seed").and_then(|seed| seed.parse().ok());
        if let (Some(own), Some(disk)) = (seed, facts.seed)
            && own != disk
        {
            let what = Message::new("moving.import.seed").arg(disk.to_string());
            say("read-only.seed", self.line, what);
        }
        let mut entry = Entry::new(&*self.name, self.key.clone(), environment);
        entry.identity = facts.identity;
        entry.seed = facts.seed.or(seed);
        for one in self.part.entries() {
            let (key, line) = (&*one.key, one.line);
            match key {
                _ if OTHERS.contains(&key) => {}
                "meta" => {
                    for text in self.part.part("meta").entries() {
                        let set = entry.meta.set(&text.key, &text.value.shown());
                        if let Err(why) = set {
                            say(&format!("meta.{}", text.key), text.line, why.message());
                        }
                    }
                }
                "entry-fee" => {
                    for fee in self.part.part("entry-fee").entries() {
                        let name = format!("entryfee-{}", fee.key);
                        let set = set(property::find(&name), &mut entry.properties, &fee.value);
                        if let Err(why) = set {
                            say(&format!("entry-fee.{}", fee.key), fee.line, why);
                        }
                    }
                }
                "spawning" => spawning(&self.part.part(key), &mut entry.properties, &mut say),
                "biome" => {
                    if !one.value.shown().is_empty() {
                        say(key, line, Message::new("moving.import.biome"));
                    }
                }
                _ if ["environment", "seed"].contains(&key) => {}
                _ => {
                    if let Err(why) = set(property::find(key), &mut entry.properties, &one.value) {
                        say(key, line, why);
                    }
                }
            }
        }
        // It always writes the number, also the one the game has.
        let travel = &mut entry.properties.travel;
        let scale = travel.scale.take();
        let usual = entry.scale();
        entry.properties.travel.scale = scale.filter(|scale| (scale - usual).abs() > 1e-9);
        entry
    }
}

/// Sets a property to a value of the file. Nothing at all leaves it as it is.
fn set<T>(property: Option<&Property<T>>, of: &mut T, value: &Value) -> Result<(), Message> {
    let text = match value {
        Value::Nothing => return Ok(()),
        Value::List(list) => {
            let texts: Option<Vec<_>> = list.iter().map(Value::text).collect();
            texts.map(|texts| texts.join(","))
        }
        value => value.text().map(str::to_owned),
    };
    let Some(property) = property else {
        return Err(Message::new("common.foreign.unknown"));
    };
    let wrong = || Message::new("common.foreign.wrong").arg(value.shown());
    let text = text.ok_or_else(wrong)?;
    property.set(of, &text).map_err(|_| wrong())
}

fn spawning(
    part: &Foreign,
    properties: &mut Properties,
    say: &mut dyn FnMut(&str, usize, Message),
) {
    for one in part.entries() {
        let Some(beings) = Beings::parse(&one.key) else {
            say(
                &format!("spawning.{}", one.key),
                one.line,
                Message::new("common.foreign.unknown"),
            );
            continue;
        };
        for value in part.part(&one.key).entries() {
            let mut all = Spawn::PROPERTIES.iter();
            let property = all.find(|property| property.is_called(&value.key));
            if let Err(why) = set(property, &mut properties.spawning[beings], &value.value) {
                let key = format!("spawning.{}.{}", one.key, value.key);
                say(&key, value.line, why);
            }
        }
    }
}

/// Puts what the file says onto what is here. What somebody has set here stays and is told.
fn complete(own: &Entry, old: &Entry, say: &mut dyn FnMut(&str, String)) -> Entry {
    let mut new = own.clone();
    if own.name.eq_ignore_ascii_case(&old.name) {
        new.name.clone_from(&old.name);
    }
    for property in property::all() {
        merge(
            property,
            &mut new.properties,
            &old.properties,
            &mut |value| say(&property.name(), value),
        );
    }
    for (word, beings) in Beings::ALL {
        for property in Spawn::PROPERTIES {
            let there = &old.properties.spawning[beings];
            let is_same = property.get(&new.properties.spawning[beings]) == property.get(there);
            // Worlds share these until one differs.
            if !is_same {
                let here = &mut new.properties.spawning[beings];
                merge(property, here, there, &mut |value| {
                    say(&format!("spawning.{word}.{}", property.name()), value);
                });
            }
        }
    }
    for (key, text) in old.meta.iter() {
        match own.meta.get(key) {
            Some(own) if own != text => say(&format!("meta.{key}"), text.to_owned()),
            Some(_) => {}
            // It has fitted there.
            None => drop(new.meta.set(key, text)),
        }
    }
    new
}

fn merge<T>(property: &Property<T>, here: &mut T, there: &T, kept: &mut dyn FnMut(String)) {
    let value = property.get(there);
    if property.get(here) == value {
        return;
    }
    if property.is_default(here) {
        // It was read like this.
        drop(property.set(here, &value));
    } else {
        kept(value);
    }
}

/// The generator as we call it.
fn generator(text: &str) -> Box<str> {
    if text.is_empty() {
        return Box::default();
    }
    format!("{OF_PLUGIN}{text}").into()
}

impl Old {
    /// Where people begin in its worlds.
    pub fn spawns(&self) -> impl Iterator<Item = (&Key, Start)> {
        let all = self.worlds.iter();
        all.filter_map(|world| Some((&world.key, world.spawn()?)))
    }

    /// Answers how many worlds are new or have changed.
    pub(super) fn fill_worlds(
        &self,
        view: &mut View,
        grounds: &Grounds,
        lost: &mut Vec<Problem>,
    ) -> usize {
        let usual = Ground::default();
        let mut changed = Vec::new();
        for world in &self.worlds {
            let ground = grounds.get(&world.key).unwrap_or(&usual);
            if let Some(why) = &ground.missing {
                lost.push(world.part.problem("", world.line, why.clone()));
                continue;
            }
            let mut old = world.entry(ground, lost);
            let known = view.get(&world.key).map(|known| Arc::clone(&known.entry));
            let new = if let Some(own) = &known {
                complete(own, &old, &mut |key, value| {
                    let what = super::old::own().arg(value);
                    lost.push(world.part.problem(key, world.line, what));
                })
            } else {
                // A copy of another world gets an identity of its own when it is loaded.
                let is_same = |other: &Entry| other.identity == old.identity;
                if view.worlds().iter().any(|other| is_same(&other.entry)) {
                    old.identity = None;
                }
                let text = world.fixed("generator-settings").unwrap_or_default();
                if !text.is_empty() {
                    let what = Message::new("moving.import.generator-settings").arg(text);
                    let key = "read-only.generator-settings";
                    lost.push(world.part.problem(key, world.line, what));
                }
                let text = world.fixed("generator").unwrap_or_default();
                old.generator = generator(text);
                if !text.is_empty() {
                    let what = Message::new("moving.import.generator").arg(text);
                    lost.push(world.part.problem("generator", world.line, what));
                }
                old
            };
            if known.is_none_or(|known| *known != new) {
                changed.push(new);
            }
        }
        let count = changed.len();
        view.put_all(changed);
        self.name_missing(view, grounds, lost);
        count
    }

    /// Tells of worlds that properties name and that are not there.
    fn name_missing(&self, view: &View, grounds: &Grounds, lost: &mut Vec<Problem>) {
        for world in &self.worlds {
            if grounds
                .get(&world.key)
                .is_some_and(|ground| ground.missing.is_some())
            {
                continue;
            }
            for key in ["respawn-world", "world-blacklist"] {
                let names = match world.part.get(&[key]) {
                    Some(Value::List(names)) => names.iter().filter_map(Value::text).collect(),
                    Some(value) => value.text().into_iter().collect(),
                    None => Vec::new(),
                };
                for name in names.into_iter().filter(|name| !name.is_empty()) {
                    if view.find_named(name).is_none() {
                        let what = Message::new("moving.import.no-world").arg(name);
                        lost.push(world.part.problem(key, world.line, what));
                    }
                }
            }
        }
    }
}
