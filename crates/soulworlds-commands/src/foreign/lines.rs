//! The lines somebody would type to get something from what it is to what it shall be.

use soulworlds_core::group::{Group, Shares, Worlds};
use soulworlds_core::name::Key;
use soulworlds_core::named::Named as _;
use soulworlds_core::portal::{Portal, Rules, area_text};
use soulworlds_core::world::property::Part;

/// A line behind `/worlds`, and which value it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The value, by its name.
    pub path: String,
    /// The command.
    pub name: &'static str,
    /// What stands behind that.
    pub behind: String,
}

/// A text as one piece of a line.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Line {
    /// This one.
    pub fn new(path: impl Into<String>, name: &'static str, behind: String) -> Self {
        let path = path.into();
        Self { path, name, behind }
    }
}

/// Gives a property of a world another value, or without one its default.
pub fn world_line(world: &Key, part: Part, value: Option<&str>) -> Line {
    let (name, of) = match part {
        Part::Own(_) => ("modify", String::new()),
        Part::Of(beings, _) => ("entity-spawn-config modify", format!("{} ", beings.word())),
    };
    let (world, property) = (quoted(world.as_str()), part.short());
    let behind = match value {
        Some(value) => format!("{world} {of}set {property} {}", quoted(value)),
        None => format!("{world} {of}reset {property}"),
    };
    Line::new(part.to_string(), name, behind)
}

/// Makes a portal what it shall be. One that is new is made from the box that counts as selected.
pub fn portal_lines(old: Option<&Portal>, new: &Portal) -> Vec<Line> {
    let name = quoted(&new.name);
    let mut lines = Vec::new();
    let modify = |path: &str, value: String| {
        let behind = format!("{name} {path} {}", quoted(&value));
        Line::new(path, "portals modify", behind)
    };
    let usual = Rules::default();
    let before = if let Some(old) = old {
        if (&old.world, old.area) != (&new.world, new.area) {
            let location = format!("{}:{}", new.world.short(), area_text(&new.area));
            lines.push(modify("location", location));
        }
        &old.rules
    } else {
        lines.push(Line::new("location", "portals create", name.clone()));
        &usual
    };
    // The kind before the action, which it takes away.
    let is_other_kind = before.action_type != new.rules.action_type;
    for property in Rules::PROPERTIES {
        let (was, is) = (property.get(before), property.get(&new.rules));
        let was_cleared = is_other_kind && property.is_called("action") && !is.is_empty();
        if was != is || was_cleared {
            lines.push(modify(&property.name(), is));
        }
    }
    lines
}

/// Takes a portal away.
pub fn portal_goes(portal: &Portal) -> Line {
    Line::new("", "portals remove", quoted(&portal.name))
}

/// Makes a group what it shall be.
pub fn group_lines(old: Option<&Group>, new: &Group) -> Vec<Line> {
    let name = quoted(new.name());
    let usual = Group::new(new.name());
    let was = old.unwrap_or(&usual);
    let mut lines = Vec::new();
    let mut come = pieces(&new.worlds, &was.worlds).into_iter();
    // Whoever writes a world here that is still to come knows that.
    let skip = " --skip-exist-check";
    let mut shares = was.shares;
    if old.is_none() {
        let worlds = quoted(&come.next().unwrap_or_default());
        let behind = format!("{name} {worlds} {}{skip}", listed(new.shares));
        lines.push(Line::new("worlds", "inventories create-group", behind));
        shares = new.shares;
    }
    // What comes before what goes, so that a group is never without worlds or shares in between.
    for worlds in come {
        let behind = format!("{name} {}{skip}", quoted(&worlds));
        lines.push(Line::new("worlds", "inventories add-worlds", behind));
    }
    for worlds in pieces(&was.worlds, &new.worlds) {
        let behind = format!("{name} {}", quoted(&worlds));
        lines.push(Line::new("worlds", "inventories remove-worlds", behind));
    }
    let steps = [
        ("shares", "inventories add-shares", new.shares - shares),
        ("shares", "inventories remove-shares", shares - new.shares),
        (
            "disabled",
            "inventories add-disabled-shares",
            new.disabled - was.disabled,
        ),
        (
            "disabled",
            "inventories remove-disabled-shares",
            was.disabled - new.disabled,
        ),
    ];
    let steps = steps.into_iter().filter(|(.., shares)| !shares.is_empty());
    lines.extend(steps.map(|(path, command, shares)| {
        Line::new(path, command, format!("{name} {}", listed(shares)))
    }));
    lines
}

fn listed(shares: Shares) -> String {
    quoted(&shares.names().join(","))
}

/// The worlds that are not among the others, as arguments. A regular expression can have commas of its
/// own, so it stands alone.
fn pieces(worlds: &[Worlds], others: &[Worlds]) -> Vec<String> {
    let new = worlds.iter().filter(|one| !others.contains(one));
    let new = new.map(|one| one.text().to_owned());
    let (alone, together): (Vec<_>, Vec<_>) = new.partition(|text| text.starts_with("r="));
    let together = (!together.is_empty()).then(|| together.join(","));
    together.into_iter().chain(alone).collect()
}

/// Takes a group away.
pub fn group_goes(group: &Group) -> Line {
    Line::new("", "inventories delete-group", quoted(group.name()))
}
