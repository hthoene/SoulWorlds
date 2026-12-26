//! What comes over and can only be done in a world that is loaded: its spawn, and looking at what its
//! portals are filled with. Until then it stands in a file.

use std::collections::{BTreeMap, BTreeSet};

use soulkit::message::Message;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

use super::old::Old;
use crate::fields::NotRead;
use crate::name::Key;
use crate::named::Named as _;
use crate::view::View;
use crate::work::Spawn;

const DONE: &str = "done";
const SPAWNS: &str = "spawns";
const PORTALS: &str = "portals";
const HEAD: &str = "\
# What SoulWorlds still has to do in worlds it has taken over, as soon as they are loaded.
";

/// What waits in all worlds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waiting {
    /// Worlds that have got their spawn. It has perhaps been moved since then.
    done: BTreeSet<Key>,
    worlds: BTreeMap<Key, Waits>,
}

/// What waits in a world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waits {
    /// Its spawn.
    pub spawn: Option<Spawn>,
    /// The names of portals nobody has looked at yet.
    pub portals: BTreeSet<Box<str>>,
}

impl Waiting {
    /// Reads the file, or says why it cannot be read.
    pub fn read(text: &str) -> Result<Self, Message> {
        Self::parse(text).map_err(|why| why.message())
    }

    fn parse(text: &str) -> Result<Self, NotRead> {
        let file: DocumentMut = text.parse().map_err(|_| NotRead::Damaged)?;
        let mut all = Self::default();
        let names = |item: Option<&Item>| -> Option<Vec<String>> {
            let names = item?.as_array()?.iter();
            names.map(|name| Some(name.as_str()?.to_owned())).collect()
        };
        for name in names(file.get(DONE)).unwrap_or_default() {
            all.done.insert(Key::parse(&name).ok_or(NotRead::Damaged)?);
        }
        let table = |name| file.get(name).and_then(Item::as_table);
        for (key, item) in table(SPAWNS).into_iter().flat_map(Table::iter) {
            let numbers = item.as_array().into_iter().flat_map(Array::iter);
            let numbers: Option<Vec<_>> = numbers.map(Value::as_float).collect();
            let numbers: Option<[f64; 5]> = numbers.and_then(|all| all.try_into().ok());
            let [x, y, z, pitch, yaw] = numbers.ok_or(NotRead::Damaged)?;
            #[allow(
                clippy::cast_possible_truncation,
                reason = "they were written from these"
            )]
            let spawn = Spawn {
                at: [x, y, z],
                pitch: pitch as f32,
                yaw: yaw as f32,
            };
            let key = Key::parse(key).ok_or(NotRead::Damaged)?;
            all.worlds.entry(key).or_default().spawn = Some(spawn);
        }
        for (key, item) in table(PORTALS).into_iter().flat_map(Table::iter) {
            let key = Key::parse(key).ok_or(NotRead::Damaged)?;
            let names = names(Some(item)).ok_or(NotRead::Damaged)?;
            let own = &mut all.worlds.entry(key).or_default().portals;
            own.extend(names.into_iter().map(Into::into));
        }
        Ok(all)
    }

    /// As it stands in the file.
    pub fn to_text(&self) -> String {
        let mut file = DocumentMut::new();
        file.decor_mut().set_prefix(HEAD);
        let list =
            |names: &mut dyn Iterator<Item = &str>| Item::Value(names.collect::<Array>().into());
        file[DONE] = list(&mut self.done.iter().map(Key::short));
        for (key, waits) in &self.worlds {
            let mut put = |table: &str, item| {
                let table = file.entry(table).or_insert(Item::Table(Table::new()));
                if let Some(table) = table.as_table_mut() {
                    table.insert(key.short(), item);
                }
            };
            if let Some(Spawn { at, pitch, yaw }) = waits.spawn {
                let numbers = [at[0], at[1], at[2], pitch.into(), yaw.into()];
                put(SPAWNS, Item::Value(Array::from_iter(numbers).into()));
            }
            if !waits.portals.is_empty() {
                put(PORTALS, list(&mut waits.portals.iter().map(|name| &**name)));
            }
        }
        file.to_string()
    }

    /// Notes what a move leaves to be done in the worlds of a view that has it already.
    pub fn add(&mut self, old: &Old, view: &View) {
        for (key, spawn) in old.spawns() {
            if view.get(key).is_some() && !self.done.contains(key) {
                self.worlds.entry(key.clone()).or_default().spawn = Some(spawn);
            }
        }
        for one in old.portals.entries() {
            let portal = view.portals().find(&one.key);
            if let Some(portal) = portal.filter(|portal| portal.filling.is_none()) {
                let waits = self.worlds.entry(portal.world.clone()).or_default();
                waits.portals.insert(portal.name().into());
            }
        }
    }

    /// The worlds in which something waits.
    pub fn worlds(&self) -> impl Iterator<Item = &Key> {
        self.worlds.keys()
    }

    /// What waits in a world.
    pub fn get(&self, key: &Key) -> Option<&Waits> {
        self.worlds.get(key)
    }

    /// Whether there is nothing to do and nothing to remember.
    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.worlds.is_empty()
    }

    /// It is done.
    pub fn finish(&mut self, key: &Key) {
        if self
            .worlds
            .remove(key)
            .is_some_and(|waits| waits.spawn.is_some())
        {
            self.done.insert(key.clone());
        }
    }
}
