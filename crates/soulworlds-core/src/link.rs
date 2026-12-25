//! Where the Nether and End portals of a world lead: to the world an operator has linked, else to
//! the one whose name says that it belongs to it, such as `arena_nether` to `arena`.

use crate::name::Key;
use crate::named::{All, Named};
use crate::view::{View, World};
use crate::world::{Entry, Environment, Identity};

/// The server takes no place farther out than this.
const FARTHEST: f64 = 29_999_872.0;

/// The kinds of portals the game has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Portal {
    /// One of obsidian.
    Nether,
    /// One of a stronghold, and the way out of an End.
    End,
}

impl Portal {
    /// Both, by the word commands and files use.
    pub const ALL: [(Self, &'static str); 2] = [(Self::Nether, "nether"), (Self::End, "end")];

    /// Where the server itself leads from a kind of world; `None`: out of the End, to where the
    /// player respawns.
    const fn usual(self, from: Environment) -> Option<&'static str> {
        match (self, from) {
            (Self::Nether, Environment::Nether) => Some("overworld"),
            (Self::Nether, _) => Some("the_nether"),
            (Self::End, Environment::End) => None,
            (Self::End, _) => Some("the_end"),
        }
    }
}

/// Where the portals of one world lead because an operator says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    from: Key,
    /// Which world it was made for. Another one that has got the name since then is not meant.
    pub identity: Option<Identity>,
    nether: Option<Box<str>>,
    end: Option<Box<str>>,
}

/// All of them, by the short keys of the worlds they lead out of.
pub type Links = All<Link>;

impl Named for Link {
    fn name(&self) -> &str {
        self.from.short()
    }
}

impl Link {
    /// One that leads nowhere yet.
    pub const fn new(from: Key, identity: Option<Identity>) -> Self {
        Self {
            from,
            identity,
            nether: None,
            end: None,
        }
    }

    /// The world whose portals are meant.
    pub const fn from(&self) -> &Key {
        &self.from
    }

    /// The name of the world a kind of portal leads to, as it was typed.
    pub fn to(&self, portal: Portal) -> Option<&str> {
        match portal {
            Portal::Nether => self.nether.as_deref(),
            Portal::End => self.end.as_deref(),
        }
    }

    /// Lets a kind of portal lead to the world with this name.
    pub fn set(&mut self, portal: Portal, to: Option<&str>) {
        let own = match portal {
            Portal::Nether => &mut self.nether,
            Portal::End => &mut self.end,
        };
        *own = to.map(Into::into);
    }

    /// Whether nothing is linked any more.
    pub const fn is_empty(&self) -> bool {
        self.nether.is_none() && self.end.is_none()
    }

    /// Whether it was made for another world that had the same name.
    pub fn is_lost(&self, world: &Entry) -> bool {
        matches!((self.identity, world.identity), (Some(own), Some(now)) if own != now)
    }
}

/// What a kind of portal in a world does.
#[derive(Clone, Copy, Debug)]
pub enum Way<'a> {
    /// What the server does.
    Usual,
    /// It leads to this world.
    To(&'a World),
    /// It is switched off: the world is linked to itself.
    Off,
    /// It leads to a world that is not known.
    Nowhere,
}

/// The name of the world a kind of portal leads to by the names alone, whether there is one or not.
fn name_for(view: &View, from: &Entry, portal: Portal) -> Option<String> {
    let names = &view.settings.netherportals.portal_auto_link_when;
    let (prefix, suffix) = match portal {
        Portal::Nether => (&names.nether.prefix, &names.nether.suffix),
        Portal::End => (&names.end.prefix, &names.end.suffix),
    };
    if prefix.is_empty() && suffix.is_empty() {
        return None;
    }
    let name = &*from.name;
    let bare = cut(name, prefix, suffix).map(str::to_owned);
    Some(bare.unwrap_or_else(|| format!("{prefix}{name}{suffix}")))
}

/// The name without its beginning and end, if it has both and something is left.
fn cut<'a>(name: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    let end = name.len().checked_sub(suffix.len())?;
    let (start, rest) = (name.get(..prefix.len())?, name.get(end..)?);
    let bare = name
        .get(prefix.len()..end)
        .filter(|bare| !bare.is_empty())?;
    let is_same = start.eq_ignore_ascii_case(prefix) && rest.eq_ignore_ascii_case(suffix);
    is_same.then_some(bare)
}

/// The link an operator has made for a kind of portal in a world.
pub fn made<'a>(view: &'a View, from: &Entry, portal: Portal) -> Option<&'a str> {
    let link = view.links.find(from.key.short())?;
    if link.is_lost(from) {
        return None;
    }
    link.to(portal)
}

/// The world a kind of portal leads to by the names alone.
pub fn by_name<'a>(view: &'a View, from: &Entry, portal: Portal) -> Option<&'a World> {
    let to = view.find_named(&name_for(view, from, portal)?)?;
    (to.entry.key != from.key).then_some(to)
}

/// Where a kind of portal leads out of a world, by link or by name, also if the server would do
/// the same.
pub fn leads<'a>(view: &'a View, from: &Entry, portal: Portal) -> Way<'a> {
    if let Some(name) = made(view, from, portal) {
        return match view.find_named(name) {
            Some(to) if to.entry.key == from.key => Way::Off,
            Some(to) => Way::To(to),
            None => Way::Nowhere,
        };
    }
    match by_name(view, from, portal) {
        Some(to) => Way::To(to),
        // Out of an End everybody gets somehow.
        None if from.key.is_main() || portal.usual(from.environment).is_none() => Way::Usual,
        None => Way::Nowhere,
    }
}

/// What has to be done about a kind of portal: [`Way::Usual`] wherever the server does the right
/// thing by itself.
pub fn way<'a>(view: &'a View, from: &Entry, portal: Portal) -> Way<'a> {
    let set = &view.settings.netherportals;
    let is_exit = portal.usual(from.environment).is_none();
    if is_exit && !set.handle_end_exit_respawn {
        return Way::Usual;
    }
    let way = leads(view, from, portal);
    let Way::To(to) = way else {
        return way;
    };
    let is_usual = if is_exit {
        // The server takes everybody to the main world, or to their beds.
        to.entry.key.short() == "overworld"
    } else {
        portal.usual(from.environment) == Some(to.entry.key.short())
    };
    let is_scaled = |world: &Entry| world.properties.travel.scale.is_some();
    let is_other = portal == Portal::Nether
        && (is_scaled(from) || is_scaled(&to.entry) || set.portal.use_custom_portal_search);
    if is_usual && !is_other {
        Way::Usual
    } else {
        way
    }
}

/// Whether a world has a portal the server alone would treat otherwise.
pub(crate) fn is_ours(view: &View, from: &Entry) -> bool {
    let mut all = Portal::ALL.into_iter();
    all.any(|(portal, _)| !matches!(way(view, from, portal), Way::Usual))
}

/// Where a Nether portal at a place comes out in another world. The game looks for one around it.
pub fn beyond(from: &Entry, to: &Entry, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let times = from.scale() / to.scale();
    let there = |axis: f64| (axis * times).clamp(-FARTHEST, FARTHEST);
    [there(x), y, there(z)]
}

/// How many blocks around that place an existing portal counts.
pub fn reach(view: &View, to: &Entry) -> u32 {
    let set = &view.settings.netherportals.portal;
    if set.use_custom_portal_search {
        return set.custom_portal_search_radius;
    }
    match to.environment {
        Environment::Nether => 16,
        Environment::Normal | Environment::End => 128,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::name::new_world;
    use crate::settings::Settings;
    use crate::view::{Need, Status, WorldNumber};

    fn key(text: &str) -> Key {
        Key::parse(text).unwrap()
    }

    fn view(worlds: &[(&str, Environment)]) -> View {
        let mains = [
            ("world", "overworld", Environment::Normal),
            ("world_nether", "the_nether", Environment::Nether),
            ("world_the_end", "the_end", Environment::End),
        ];
        let mains = mains.map(|(name, main, kind)| Entry::new(name, key(main), kind));
        let others = worlds.iter().map(|(name, kind)| {
            let (name, key) = new_world(name).unwrap();
            Entry::new(name, key, *kind)
        });
        let mut view = View::new(Arc::default(), mains.into_iter().chain(others).collect());
        view.has_links = true;
        view
    }

    fn link(view: &mut View, from: &str, portal: Portal, to: &str) {
        let mut link = Link::new(key(from), None);
        link.set(portal, Some(to));
        view.links.set(link);
    }

    fn told(view: &View, from: &str, portal: Portal) -> String {
        match way(view, &view.find(from).unwrap().entry, portal) {
            Way::Usual => "usual".into(),
            Way::To(world) => world.entry.name.to_string(),
            Way::Off => "off".into(),
            Way::Nowhere => "nowhere".into(),
        }
    }

    #[test]
    fn names_link_worlds_and_the_main_ones_stay_with_the_server() {
        let view = view(&[
            ("Arena", Environment::Normal),
            ("arena_NETHER", Environment::Nether),
            ("arena_the_end", Environment::End),
            ("lonely", Environment::Normal),
            ("sky", Environment::End),
        ]);
        for (from, nether, end) in [
            ("world", "usual", "usual"),
            ("world_nether", "usual", "usual"),
            ("world_the_end", "usual", "usual"),
            ("arena", "arena_NETHER", "arena_the_end"),
            ("arena_nether", "Arena", "nowhere"),
            ("arena_the_end", "nowhere", "Arena"),
            ("lonely", "nowhere", "nowhere"),
            ("sky", "nowhere", "usual"),
        ] {
            let found = [Portal::Nether, Portal::End].map(|portal| told(&view, from, portal));
            assert_eq!(found, [nether, end], "{from}");
        }
    }

    #[test]
    fn a_link_wins_over_names_as_long_as_it_is_the_same_world() {
        let mut view = view(&[
            ("arena", Environment::Normal),
            ("arena_nether", Environment::Nether),
            ("deep", Environment::Nether),
            ("e", Environment::End),
        ]);
        for (to, found) in [("Deep", "deep"), ("ARENA", "off"), ("gone", "nowhere")] {
            link(&mut view, "arena", Portal::Nether, to);
            assert_eq!(told(&view, "arena", Portal::Nether), found);
        }
        let mut old = Link::new(key("arena"), Some(Identity(1)));
        old.set(Portal::Nether, Some("deep"));
        view.links.set(old);
        assert_eq!(told(&view, "arena", Portal::Nether), "deep");
        view.edit(&key("arena"), |entry| entry.identity = Some(Identity(2)));
        assert_eq!(told(&view, "arena", Portal::Nether), "arena_nether");

        link(&mut view, "e", Portal::End, "arena");
        assert_eq!(told(&view, "e", Portal::End), "arena");
        let mut settings = Settings::default();
        settings.netherportals.handle_end_exit_respawn = false;
        settings.netherportals.portal_auto_link_when.nether.suffix = String::new();
        view.settings = Arc::new(settings);
        assert_eq!(told(&view, "e", Portal::End), "usual");
        assert_eq!(told(&view, "arena", Portal::Nether), "nowhere");
    }

    #[test]
    fn handlers_wake_only_for_worlds_the_server_would_treat_otherwise() {
        let mut view = view(&[("arena", Environment::Normal)]);
        let open = |view: &mut View, world, index| {
            let generation = 1;
            view.set_status(&key(world), Status::Open(WorldNumber { index, generation }));
            view.needs().has(Need::Links)
        };
        assert!(!open(&mut view, "overworld", 0) && !open(&mut view, "the_nether", 1));
        assert!(open(&mut view.clone(), "arena", 2));
        let mut scaled = view.clone();
        scaled.edit(&key("overworld"), |world| {
            world.properties.travel.scale = Some(2.0);
        });
        assert!(scaled.needs().has(Need::Links));
        link(&mut view, "overworld", Portal::End, "arena");
        assert!(view.needs().has(Need::Links));
        view.has_links = false;
        assert!(!view.needs().has(Need::Links));
    }

    #[test]
    fn coordinates_follow_the_scale_and_stay_in_the_world() {
        let view = view(&[]);
        let [over, nether] =
            ["overworld", "the_nether"].map(|name| view.find_named(name).unwrap().entry.clone());
        let there = beyond(&over, &nether, [800.0, 70.0, -80.0]);
        assert_eq!(there.map(f64::round), [100.0, 70.0, -10.0]);
        let far = beyond(&nether, &over, [29_000_000.0, 70.0, 0.0]);
        assert_eq!(far.map(f64::round), [FARTHEST, 70.0, 0.0]);
        assert_eq!((reach(&view, &over), reach(&view, &nether)), (128, 16));
    }
}
