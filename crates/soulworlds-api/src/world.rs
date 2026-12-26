//! The worlds SoulWorlds knows, and changing them.

use std::collections::BTreeMap;

use soulkit_api::sdk::{Ctx, Uuid};
use soulkit_api::{Event, Fault, Function, Stored, Version, Versions, record};

use crate::{SOULWORLDS, Was};

record! {
    /// A world in a list.
    #[non_exhaustive]
    pub struct Listed {
        /// The name players type.
        name: String,
        /// The id for the server, `minecraft:arena`.
        world: String,
        /// The identity of its folder. Missing as long as nobody has opened it.
        identity: Option<Uuid>,
        /// Whether it is open now.
        loaded: bool,
        /// `normal`, `nether` or `the_end`.
        environment: String,
        /// What makes its ground. Empty: the usual one.
        generator: String,
        /// Its seed, as far as SoulWorlds knows it.
        seed: Option<i64>,
    }
}

impl Listed {
    /// A world with this name and id.
    pub const fn new(name: String, world: String, environment: String) -> Self {
        Self {
            name,
            world,
            identity: None,
            loaded: false,
            environment,
            generator: String::new(),
            seed: None,
        }
    }
}

record! {
    /// A world that was deleted, regenerated or exchanged and can come back.
    #[non_exhaustive]
    pub struct Kept {
        /// Its number, for [`Work::restore`](crate::Work::restore).
        number: u64,
        /// How it was called.
        name: String,
        /// Its id at that time.
        world: String,
        /// Its identity.
        identity: Option<Uuid>,
        /// Why it is kept.
        was: Was,
        /// Since when, in seconds since 1970.
        since: u64,
        /// When it is deleted for good, in seconds since 1970. Missing: nobody knows yet.
        until: Option<u64>,
        /// The size of its folder in bytes.
        bytes: u64,
    }
}

impl Kept {
    /// A kept world.
    pub fn new(number: u64, [name, world]: [String; 2], was: Was, since: u64) -> Self {
        Self {
            number,
            name,
            world,
            identity: None,
            was,
            since,
            until: None,
            bytes: 0,
        }
    }
}

record! {
    /// All worlds.
    #[non_exhaustive]
    pub struct Worlds {
        /// Those that are known, in the order of their file.
        worlds: Vec<Listed>,
        /// Those that are gone and can come back, oldest first.
        kept: Vec<Kept>,
    }
}

impl Worlds {
    /// These.
    pub const fn new(worlds: Vec<Listed>, kept: Vec<Kept>) -> Self {
        Self { worlds, kept }
    }
}

record! {
    /// Which world is meant.
    pub struct Which {
        /// Its name or id.
        world: String,
        /// Whether the answer has the versions of its properties.
        versions: bool = false,
    }
}

record! {
    /// A world with everything an operator can change about it.
    #[non_exhaustive]
    pub struct Details {
        /// The world.
        world: Listed,
        /// Its properties by the names `/worlds modify` knows, as players type them. Those of a kind of
        /// beings are called `spawning.monster.spawn`.
        properties: BTreeMap<String, String>,
        /// If they were asked for: the version of each property.
        versions: Option<Versions>,
    }
}

impl Details {
    /// This world.
    pub const fn new(world: Listed, properties: BTreeMap<String, String>) -> Self {
        Self {
            world,
            properties,
            versions: None,
        }
    }
}

record! {
    /// What shall be different at a world. [`Change::of`] begins one.
    #[non_exhaustive]
    pub struct Change {
        /// Its name or id.
        world: String,
        /// The new values as players type them; `null` for the default.
        properties: BTreeMap<String, Option<String>>,
        /// What the caller has seen: versions of properties, by their names, as `world.get` gives them. If
        /// one is another by now, nothing changes, and the call is refused with `conflict`. Properties that
        /// are not named here are not compared.
        expects: Versions = Versions::new(),
        /// Whether the answer has the versions of what was changed.
        versions: bool = false,
    }
}

impl Change {
    /// Changes nothing yet.
    pub fn of(world: impl Into<String>) -> Self {
        Self {
            world: world.into(),
            properties: BTreeMap::new(),
            expects: Versions::new(),
            versions: false,
        }
    }

    /// The value of a property, as players type it.
    #[must_use]
    pub fn set(mut self, property: impl Into<String>, value: impl Into<String>) -> Self {
        self.properties.insert(property.into(), Some(value.into()));
        self
    }

    /// A property gets its default.
    #[must_use]
    pub fn reset(mut self, property: impl Into<String>) -> Self {
        self.properties.insert(property.into(), None);
        self
    }

    /// Only if this property still has the version the caller has seen.
    #[must_use]
    pub fn expect(mut self, property: impl Into<String>, version: Version) -> Self {
        self.expects.insert(property.into(), version);
        self
    }

    /// With the new versions in the answer.
    #[must_use]
    pub fn with_versions(self) -> Self {
        Self {
            versions: true,
            ..self
        }
    }
}

record! {
    /// What a change has done.
    #[non_exhaustive]
    pub struct Changed {
        /// The properties that are different now. Empty if everything was so already.
        differs: Vec<String>,
        /// If they were asked for: the versions of what the call names, as they are after it.
        versions: Option<Versions>,
    }
}

impl Changed {
    /// These properties.
    pub const fn new(differs: Vec<String>, versions: Option<Versions>) -> Self {
        Self { differs, versions }
    }
}

/// How many worlds one call of [`ARE_SAVED`] can be about.
pub const MOST_SEEN: usize = 1000;

record! {
    /// A world as somebody has seen it.
    pub struct Seen {
        /// Its name or id.
        world: String,
        /// Versions of its properties, by their names.
        versions: Versions,
    }
}

record! {
    /// Worlds of which somebody wants to know whether they are on the disk.
    pub struct Unsure {
        /// Up to 1000, each with the versions that are meant, as `world.change` has answered them.
        worlds: Vec<Seen>,
    }
}

record! {
    /// What is on the disk.
    #[non_exhaustive]
    pub struct OnDisk {
        /// Why the last attempt to write the file has failed. Missing: it has not.
        text: Option<String>,
        /// For each of the worlds, in the same order, what has become of those versions.
        worlds: Vec<Stored>,
    }
}

impl OnDisk {
    /// What the file has.
    pub const fn new(text: Option<String>, worlds: Vec<Stored>) -> Self {
        Self { text, worlds }
    }
}

record! {
    /// The file of the worlds was written, or could not be.
    #[non_exhaustive]
    pub struct Saved {
        /// Why it could not be written. It is tried again until it works.
        text: Option<String>,
    }
}

impl Saved {
    /// Written, or not for this reason.
    pub const fn new(text: Option<String>) -> Self {
        Self { text }
    }
}

/// All worlds.
pub const LIST: Function<(), Worlds> = Function::open(
    "worlds.list",
    "The worlds SoulWorlds knows, loaded or not, and those that are gone and can come back.",
);

/// One world; [`world`] calls it.
pub const GET: Function<Which, Details> = Function::open(
    "world.get",
    "A world with its properties as `/worlds info` and `/worlds modify` know them, and with a version of \
     each if you ask for them. A version is another one as soon as the value is.",
);

/// Changes a world; [`change`] calls it.
pub const CHANGE: Function<Change, Changed> = Function::change(
    "world.change",
    "Changes properties of a world as `/worlds modify` does, all or nothing. Other plugins are asked \
     about each that would be different, with `soulworlds:ask`. It counts at once, and the file follows \
     half a second later. A refusal says in `field` which property is to blame, if it is one.",
);

/// Whether changes are on the disk; [`SAVED`] tells when it is worth asking.
pub const ARE_SAVED: Function<Unsure, OnDisk> = Function::restricted(
    "worlds.saved",
    "Whether properties are on the disk, by their versions. It waits for nothing, and knows it after \
     SoulWorlds was loaded anew or the server has crashed as well.",
);

/// The file of the worlds was written.
pub const SAVED: Event<Saved> = Event::new(
    "soulworlds:saved",
    "The file of the worlds was written, or could not be: a good moment to ask `worlds.saved`.",
);

/// A world with its properties and their versions.
pub fn world(ctx: &Ctx<'_>, world: impl Into<String>) -> Result<Details, Fault> {
    let which = Which {
        world: world.into(),
        versions: true,
    };
    SOULWORLDS.call(ctx, &GET, which)
}

/// Changes a world, all or nothing, and answers what is different now.
pub fn change(ctx: &Ctx<'_>, change: Change) -> Result<Changed, Fault> {
    SOULWORLDS.call(ctx, &CHANGE, change)
}
