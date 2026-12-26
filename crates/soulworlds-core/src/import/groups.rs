//! `groups.yml`: the groups of worlds.

use soulkit::files::Problem;
use soulkit::foreign::{Foreign, Value};
use soulkit::message::Message;

use super::old::{Old, own};
use crate::group::{DEFAULT, Group, Shares, Worlds, conflicts};
use crate::named::Named as _;
use crate::view::View;

impl Old {
    /// Answers how many are new or have changed.
    pub(super) fn fill_groups(&self, view: &mut View, lost: &mut Vec<Problem>) -> usize {
        if self.groups.is_empty() {
            return 0;
        }
        let mut new = Vec::new();
        for one in self.groups.entries() {
            let group = group(&one.key, &self.groups.part(&one.key), lost);
            match view.groups().find(&one.key) {
                Some(there) if is_same(there, &group) => {}
                Some(there) if *there != Group::first() => {
                    let what = own().arg(&*one.key);
                    lost.push(self.groups.problem(&one.key, one.line, what));
                }
                _ => new.push(group),
            }
        }
        // The one that is here from the start would share what was apart there.
        let has_default = self.groups.get(&[DEFAULT]).is_some();
        let there = view.groups().find(DEFAULT);
        let is_ours = !has_default && there == Some(&Group::first());
        let count = new.len();
        if count > 0 || is_ours {
            view.change_groups(|all| {
                if is_ours {
                    all.take(DEFAULT);
                }
                for group in new {
                    all.set(group);
                }
            });
        }
        let worlds = view.worlds().iter();
        let worlds = worlds.map(|world| (&*world.entry.name, &world.entry.key));
        for conflict in conflicts(view.groups(), worlds) {
            let what = Message::new("group.conflict").arg(Message::text(conflict.world));
            let what = what.arg(Message::text(conflict.first));
            let what = what.arg(Message::text(&*conflict.second));
            let what = what.arg(conflict.shares.names().join(", "));
            lost.push(self.groups.problem(&conflict.second, 0, what));
        }
        count
    }
}

fn is_same(one: &Group, other: &Group) -> bool {
    let rest = |group: &Group| (group.worlds.clone(), group.shares, group.disabled);
    one.name().eq_ignore_ascii_case(other.name()) && rest(one) == rest(other)
}

fn group(name: &str, part: &Foreign, lost: &mut Vec<Problem>) -> Group {
    let mut group = Group::new(name);
    for one in part.entries() {
        let mut say = |what| lost.push(part.problem(&one.key, one.line, what));
        let texts: Vec<_> = match &one.value {
            Value::List(list) => list.iter().filter_map(Value::text).collect(),
            value => value.text().into_iter().collect(),
        };
        match &*one.key {
            "worlds" => {
                for text in texts {
                    match Worlds::read(text) {
                        Ok(worlds) => group.worlds.push(worlds),
                        Err(why) => say(why),
                    }
                }
            }
            "shares" => group.shares = shares(texts, &mut say),
            "disabled-shares" => group.disabled = shares(texts, &mut say),
            _ => say(Message::new("common.foreign.unknown")),
        }
    }
    group
}

/// Reads names. Those we do not have yet are told, unless they are taken out anyway.
fn shares(mut names: Vec<&str>, say: &mut dyn FnMut(Message)) -> Shares {
    names.retain(|name| match Shares::read([name.trim_start_matches('-')]) {
        Ok(_) => true,
        Err(why) => {
            if !name.starts_with('-') {
                say(why);
            }
            false
        }
    });
    Shares::read(names).unwrap_or_default()
}
