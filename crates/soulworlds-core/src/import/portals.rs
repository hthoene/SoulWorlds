//! `portals.yml`: a table for each portal with its box, what it does and what holds for it.

use soulkit::files::Problem;
use soulkit::foreign::{Foreign, Value};
use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};

use super::old::{Old, own};
use crate::destination::Reader;
use crate::name::Key;
use crate::named::Named as _;
use crate::portal::{self, ActionType, Portal, action, check_name, is_there};
use crate::view::View;

/// Where our properties stand there. The rest has the same name.
const NAMES: &[(&[&str], &str)] = &[
    (&["action", "type"], "action-type"),
    (&["action", "value"], "action"),
    (&["entry-fee", "currency"], "currency"),
    (&["entry-fee", "price"], "price"),
    (&["message", "action-success"], "action-success-message"),
    (&["message", "no-permission"], "no-permission-message"),
    (&["check-destination-safety"], "check-destination-safety"),
    (&["safe-teleport"], "safe-teleport"),
    (&["teleport-non-players"], "teleport-non-players"),
    (&["owner"], "owner"),
    // What earlier versions had instead of an action.
    (&["destination"], "action"),
];
/// What else stands there.
const OTHERS: [&str; 2] = ["location", "version"];
/// The item that stands there if a portal costs nothing.
const NO_ITEM: &str = "air";
/// In front of a command that runs with all rights, and what the console runs.
const OPERATOR: &str = "op:";
const CONSOLE: &str = "console:";
/// What a command names the player with.
const PLAYER: &str = "%player%";
/// A text of the language file.
const OF_LANGUAGE: &str = "@@";

impl Old {
    /// Answers how many are new.
    pub(super) fn fill_portals(&self, view: &mut View, lost: &mut Vec<Problem>) -> usize {
        let mut new = Vec::new();
        for one in self.portals.entries() {
            let part = self.portals.part(&one.key);
            match self.portal(&one.key, &part, view, lost) {
                Ok(portal) => match view.portals().find(&portal.name) {
                    None => new.push((portal, part, one.line)),
                    Some(there) if is_same(there, &portal) => {}
                    Some(_) => {
                        let what = own().arg(&*one.key);
                        lost.push(self.portals.problem(&one.key, one.line, what));
                    }
                },
                Err(what) => lost.push(self.portals.problem(&one.key, one.line, what)),
            }
        }
        let count = new.len();
        view.change_portals(|all| {
            for (portal, ..) in &new {
                all.set(portal.clone());
            }
        });
        // A portal can lead to another one.
        let reader = Reader {
            view,
            loaded: &|_| None,
        };
        for (portal, part, line) in &new {
            let rules = &portal.rules;
            if let Err(why) = action::check(rules.action_type, &rules.action, &reader) {
                lost.push(part.problem("action", *line, why));
            } else if rules.action_type == ActionType::Command && is_theirs(&rules.action) {
                let what = Message::new("moving.import.command").arg(&*rules.action);
                lost.push(part.problem("action", *line, what));
            }
        }
        count
    }

    fn portal(
        &self,
        name: &str,
        part: &Foreign,
        view: &View,
        lost: &mut Vec<Problem>,
    ) -> Result<Portal, Message> {
        check_name(name)?;
        let location = part.get(&["location"]).and_then(Value::text);
        let location = location.unwrap_or_default();
        let wrong = || Message::new("portal.not-a-location").arg(location);
        let (world, area) = place(location).ok_or_else(wrong)?;
        let no_world = || Message::new("moving.import.no-world").arg(world);
        let world: Key = self.key(world).ok_or_else(no_world)?;
        view.get(&world).ok_or_else(no_world)?;
        let mut portal = Portal::new(name, world, area, view);
        for (path, own) in NAMES {
            let text = part.get(path).and_then(Value::text);
            let Some(text) = text.filter(|text| !text.is_empty() && *text != NO_ITEM) else {
                continue;
            };
            let set = portal::find(own).map(|property| property.set(&mut portal.rules, text));
            let mut say =
                |what| lost.push(part.problem(&path.join("."), line_of(part, path), what));
            if let Some(Err(_)) = set {
                say(Message::new("common.foreign.wrong").arg(text));
            } else if text.starts_with(OF_LANGUAGE) {
                say(Message::new("moving.import.language").arg(text));
            }
        }
        if let Some(text) = as_console(&portal.rules.action)
            && portal.rules.action_type == ActionType::Command
        {
            portal.rules.action = text;
        }
        for one in part.entries() {
            let is_known = |(path, _): &(&[&str], _)| path[0] == one.key;
            if !NAMES.iter().any(is_known) && !OTHERS.contains(&&*one.key) {
                let what = Message::new("common.foreign.unknown");
                lost.push(part.problem(&one.key, one.line, what));
            }
        }
        Ok(portal)
    }
}

fn line_of(part: &Foreign, path: &[&str]) -> usize {
    let first = part.entries().iter().find(|one| one.key == path[0]);
    let Some(first) = first else {
        return 0;
    };
    let inner = match (&first.value, path.get(1)) {
        (Value::Map(inner), Some(name)) => inner.iter().find(|one| one.key == *name),
        _ => None,
    };
    inner.unwrap_or(first).line
}

/// Whether both do the same in the same place. What fills one came later.
fn is_same(one: &Portal, other: &Portal) -> bool {
    (one.name(), &one.world, one.area, &one.rules)
        == (other.name(), &other.world, other.area, &other.rules)
}

/// Reads `world:x,y,z:x,y,z`; its blocks have a decimal point.
fn place(text: &str) -> Option<(&str, BlockBox)> {
    let mut parts = text.rsplitn(3, ':');
    let (end, start, world) = (parts.next()?, parts.next()?, parts.next()?);
    let corner = |text: &str| {
        let mut axes = text.split(',').map(|axis| {
            let axis: f64 = axis.trim().parse().ok()?;
            #[allow(
                clippy::cast_possible_truncation,
                reason = "a cast to a smaller number stops at its limits, and those are refused"
            )]
            Some(axis.floor() as i32)
        });
        let at = BlockPos::new(axes.next()??, axes.next()??, axes.next()??);
        (is_there(at) && axes.next().is_none()).then_some(at)
    };
    Some((world, BlockBox::new(corner(start)?, corner(end)?)))
}

/// A command with all rights as the console runs it: one that names the player and no place counted
/// from them.
fn as_console(action: &str) -> Option<Box<str>> {
    let start = action.get(..OPERATOR.len())?;
    let command = action.get(OPERATOR.len()..)?;
    let is_free = start.eq_ignore_ascii_case(OPERATOR)
        && command.contains(PLAYER)
        && !command.contains(['~', '^']);
    is_free.then(|| format!("{CONSOLE}{command}").into())
}

/// Whether a command begins as those of the original do, which are not called so here.
fn is_theirs(action: &str) -> bool {
    let command = action.strip_prefix(CONSOLE).unwrap_or(action).trim();
    let word = command.trim_start_matches('/').split(' ').next();
    let word = word.unwrap_or_default().to_ascii_lowercase();
    word.starts_with("mv") || word.starts_with("multiverse")
}
