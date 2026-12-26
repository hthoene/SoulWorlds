//! Worlds that are deleted, or the old state of one that was made anew, and can still be brought back.
//!
//! Each lies in `deleted/<number>/`: `kept.toml` with everything known about it, written before the
//! world's folder comes as `world/`. Here is what stands in that file and which of them have to go.

use std::sync::Arc;

use soulkit::message::Message;

use crate::belongings::Belongings;
use crate::fields::{Fields, NotRead};
use crate::name::Key;
use crate::settings::DeletedWorlds;
use crate::world::{Entry, Environment, Identity};

/// How long the newest one is safe from the limit of space, in seconds.
const SAFE: u64 = 60 * 60;
const HOUR: u64 = 60 * 60;
const GIGABYTE: u64 = 1_000_000_000;

/// Why a world is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Somebody has deleted it.
    Deleted,
    /// It was made anew, and this is what it was before.
    Regenerated,
    /// Another kept world was brought back in its place.
    Exchanged,
}

impl Reason {
    const ALL: [(&'static str, Self); 3] = [
        ("deleted", Self::Deleted),
        ("regenerated", Self::Regenerated),
        ("exchanged", Self::Exchanged),
    ];

    /// Its word in files.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Deleted => "deleted",
            Self::Regenerated => "regenerated",
            Self::Exchanged => "exchanged",
        }
    }
}

/// A world that is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// Its number, which no other gets.
    pub number: u64,
    /// Why it is kept.
    pub reason: Reason,
    /// Everything known about it, with its former name.
    pub entry: Entry,
    /// What belongs to it besides.
    pub belongings: Belongings,
    /// Since when, in seconds since 1970.
    pub since: u64,
    /// The bytes of its files.
    pub bytes: u64,
    /// Whether it was loaded.
    pub was_loaded: bool,
    /// Whether it lay in a folder of its own beside the main world, as older servers have it.
    pub has_own_folder: bool,
    /// Whether `kept.toml` cannot be read, so that nearly nothing is known.
    pub is_damaged: bool,
}

impl Kept {
    /// One whose `kept.toml` cannot be read.
    pub(crate) fn damaged(
        number: u64,
        environment: Environment,
        identity: Option<Identity>,
    ) -> Option<Self> {
        let name = format!("kept-{number}");
        let mut entry = Entry::new(&*name, Key::parse(&name)?, environment);
        entry.identity = identity;
        Some(Self {
            number,
            reason: Reason::Deleted,
            entry,
            belongings: Belongings::default(),
            since: 0,
            bytes: 0,
            was_loaded: false,
            has_own_folder: false,
            is_damaged: true,
        })
    }

    pub(crate) fn to_text(&self) -> String {
        let mut fields = Fields::default();
        fields.put_whole("number", self.number);
        fields.put("reason", self.reason.word());
        fields.put_whole("since", self.since);
        fields.put_whole("bytes", self.bytes);
        fields.put_flag("loaded", self.was_loaded);
        fields.put_flag("own-folder", self.has_own_folder);
        self.belongings.write(&mut fields);
        fields.put_entry("world", &self.entry);
        fields.to_string()
    }

    pub(crate) fn from_text(text: &str) -> Result<Self, NotRead> {
        let fields = Fields::read(text)?;
        let entry = fields.entry("world")?;
        let word = fields.text("reason")?;
        let reason = Reason::ALL.iter().find(|(own, _)| *own == word);
        Ok(Self {
            number: fields.whole("number")?,
            reason: reason.ok_or(NotRead::Missing("reason"))?.1,
            belongings: Belongings::read(&fields)?,
            since: fields.whole("since")?,
            bytes: fields.whole("bytes")?,
            was_loaded: fields.flag("loaded")?,
            has_own_folder: fields.flag("own-folder")?,
            entry,
            is_damaged: false,
        })
    }

    /// When it goes by itself, in seconds since 1970; `None` for never.
    pub fn until(&self, limits: &DeletedWorlds) -> Option<u64> {
        let end = self.since.saturating_add(u64::from(limits.keep_for) * HOUR);
        (!self.is_damaged).then_some(end)
    }

    /// Its name in answers, with its number.
    pub fn shown(&self) -> Message {
        Message::text(format!("{} (#{})", self.entry.name, self.number))
    }

    /// The key that stands for it as long as something is done with it, so that nothing else is.
    pub(crate) fn place(number: u64) -> Option<Key> {
        Key::parse(&format!("soulworlds:kept/{number}"))
    }
}

/// The number of the kept world this key stands for.
pub fn number_of(key: &Key) -> Option<u64> {
    let path = (key.namespace() == "soulworlds").then_some(key.path())?;
    path.strip_prefix("kept/")?.parse().ok()
}

/// All kept worlds, by number. Cheap to clone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AllKept(Arc<Vec<Arc<Kept>>>);

impl AllKept {
    /// These.
    pub fn new(all: impl IntoIterator<Item = Kept>) -> Self {
        let mut these = Self::default();
        all.into_iter().for_each(|one| these.add(one));
        these
    }

    /// All, oldest first.
    pub fn all(&self) -> &[Arc<Kept>] {
        &self.0
    }

    /// The one with this number.
    pub fn find(&self, number: u64) -> Option<&Arc<Kept>> {
        self.place(number).ok().map(|at| &self.0[at])
    }

    /// Those that had this name or key, in any case, oldest first.
    pub fn called<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Arc<Kept>> {
        let key = Key::parse(name);
        self.0.iter().filter(move |kept| {
            kept.entry.name.eq_ignore_ascii_case(name) || Some(&kept.entry.key) == key.as_ref()
        })
    }

    pub(crate) fn add(&mut self, kept: Kept) {
        let at = self.place(kept.number);
        let all = Arc::make_mut(&mut self.0);
        match at {
            Ok(at) => all[at] = Arc::new(kept),
            Err(at) => all.insert(at, Arc::new(kept)),
        }
    }

    pub(crate) fn remove(&mut self, number: u64) {
        if let Ok(at) = self.place(number) {
            Arc::make_mut(&mut self.0).remove(at);
        }
    }

    fn place(&self, number: u64) -> Result<usize, usize> {
        self.0.binary_search_by_key(&number, |kept| kept.number)
    }

    /// Those that have to go now, by time and by space, the oldest first.
    pub fn over(&self, limits: &DeletedWorlds, now: u64) -> Vec<u64> {
        let mut bytes = self.0.iter().map(|kept| kept.bytes).sum::<u64>();
        let most = match limits.at_most {
            0 => u64::MAX,
            most => u64::from(most) * GIGABYTE,
        };
        // Numbers only grow, so the last one is the newest.
        let newest = self.0.last().map(|kept| kept.number);
        let mut over = Vec::new();
        for kept in self.0.iter().filter(|kept| !kept.is_damaged) {
            let is_safe = Some(kept.number) == newest && now < kept.since.saturating_add(SAFE);
            let is_due = kept.until(limits).is_some_and(|until| until <= now);
            if is_due || bytes > most && !is_safe {
                bytes -= kept.bytes;
                over.push(kept.number);
            }
        }
        over
    }

    /// The seconds until one of them may have to go; `None` if none will.
    pub fn next_end(&self, limits: &DeletedWorlds, now: u64) -> Option<u64> {
        let ends = self.0.iter().filter_map(|kept| kept.until(limits));
        let last = self.0.last().filter(|kept| !kept.is_damaged);
        // Then the newest one is not safe any more.
        let unsafe_from = last.map(|kept| kept.since.saturating_add(SAFE));
        let ends = ends.chain(unsafe_from.filter(|&end| end > now));
        ends.min().map(|end| end.saturating_sub(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::{Link, Portal};

    fn kept(number: u64, since: u64, gigabytes: u64) -> Kept {
        let mut entry = Entry::new("Arena", Key::parse("arena").unwrap(), Environment::Nether);
        entry.identity = Some(Identity(number.into()));
        entry.properties.play.pvp = false;
        entry.meta.set("a", "b \"\"\" \\ \n c").unwrap();
        Kept {
            number,
            reason: Reason::Exchanged,
            entry,
            belongings: Belongings::default(),
            since,
            bytes: gigabytes * GIGABYTE,
            was_loaded: true,
            has_own_folder: true,
            is_damaged: false,
        }
    }

    #[test]
    fn a_kept_world_comes_back_from_its_text() {
        let mut one = kept(17, 1_800_000_000, 3);
        assert_eq!(Kept::from_text(&one.to_text()), Ok(one.clone()));
        let mut link = Link::new(one.entry.key.clone(), one.entry.identity);
        link.set(Portal::End, Some("Deep"));
        one.belongings.link = Some(Arc::new(link));
        assert_eq!(Kept::from_text(&one.to_text()), Ok(one.clone()));
        for end in 0..one.to_text().len() {
            if let Some(part) = one.to_text().get(..end) {
                let _ = Kept::from_text(part);
            }
        }
    }

    #[test]
    fn they_go_by_time_and_the_oldest_first_by_space() {
        let limits = DeletedWorlds::default();
        let day = 24 * HOUR;
        let mut all = AllKept::new([kept(2, 500, 8), kept(1, 100, 8), kept(5, 900, 30)]);
        assert_eq!(all.over(&limits, 1000), [1, 2]);
        assert_eq!(all.over(&limits, 900 + SAFE), [1, 2, 5]);
        assert_eq!(all.next_end(&limits, 1000), Some(900 + SAFE - 1000));
        all.remove(5);
        assert_eq!(all.over(&limits, 1000), Vec::<u64>::new());
        assert_eq!(all.over(&limits, 100 + day), [1]);
        assert_eq!(
            all.next_end(&limits, 500 + SAFE),
            Some(100 + day - 500 - SAFE)
        );
        assert_eq!(all.called("ARENA").count(), 2);
        // Nobody knows how old one is that cannot be read.
        let odd = Kept::damaged(9, Environment::Normal, None).unwrap();
        let all = AllKept::new([odd]);
        assert_eq!(
            (all.over(&limits, u64::MAX), all.next_end(&limits, 5)),
            (vec![], None)
        );
    }
}
