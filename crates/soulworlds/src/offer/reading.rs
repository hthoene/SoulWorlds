//! The worlds for other plugins, with the versions of their properties, and changing them.

use std::sync::Arc;

use soulkit::command::Sender;
use soulkit_api::{Conflict, Conflicts, Fault, Reason, Refused, Stored, Version, Versions, Wrong};
use soulkit_server::api::version;
use soulkit_server::sdk::calls::Data;
use soulkit_server::sdk::{Ctx, Uuid};
use soulworlds_api as api;
use soulworlds_commands::foreign::{Committed, Trial, world_line};
use soulworlds_core::kept;
use soulworlds_core::store::Written;
use soulworlds_core::view::{View, World};
use soulworlds_core::world::property::{Part, Properties};

use super::caller::{Call, Outside};

/// So often a change is tried again if somebody else changes the same at the same moment.
pub const TRIES: usize = 5;

pub fn version_of(of: &Properties, part: Part) -> Version {
    version(Some(&Data::from(part.get(of))))
}

fn listed(world: &World) -> api::Listed {
    let entry = &world.entry;
    let environment = entry.environment.word().to_owned();
    let mut listed = api::Listed::new(
        entry.name.to_string(),
        entry.key.as_str().to_owned(),
        environment,
    );
    listed.identity = entry.identity.map(|id| Uuid::from_u128(id.0));
    listed.loaded = world.is_open();
    listed.generator = entry.generator.to_string();
    listed.seed = entry.seed;
    listed
}

/// Why a world is kept, for other plugins.
const fn was(reason: kept::Reason) -> api::Was {
    match reason {
        kept::Reason::Deleted => api::Was::Deleted,
        kept::Reason::Regenerated => api::Was::Regenerated,
        kept::Reason::Exchanged => api::Was::Exchanged,
    }
}

pub fn all(view: &View) -> api::Worlds {
    let limits = &view.settings.deleted_worlds;
    let kept = view.kept.all().iter().map(|world| {
        let entry = &world.entry;
        let names = [entry.name.to_string(), entry.key.as_str().to_owned()];
        let mut kept = api::Kept::new(world.number, names, was(world.reason), world.since);
        kept.identity = entry.identity.map(|id| Uuid::from_u128(id.0));
        kept.until = world.until(limits);
        kept.bytes = world.bytes;
        kept
    });
    api::Worlds::new(view.worlds().iter().map(listed).collect(), kept.collect())
}

fn find<'v>(view: &'v View, name: &str) -> Result<&'v World, Refused> {
    let world = view.find(name);
    world.ok_or_else(|| Refused::not_found(&format!("world {name}")))
}

fn part(name: &str) -> Result<Part, Wrong> {
    Part::find(name).ok_or_else(|| Wrong::new("there is no such property").within(name))
}

pub fn one(view: &View, which: &api::Which) -> Result<api::Details, Refused> {
    let world = find(view, &which.world)?;
    let of = &world.entry.properties;
    let properties = Part::all().map(|part| (part.to_string(), part.get(of)));
    let mut details = api::Details::new(listed(world), properties.collect());
    details.versions = which.versions.then(|| {
        let versions = Part::all().map(|part| (part.to_string(), version_of(of, part)));
        versions.collect()
    });
    Ok(details)
}

/// Refuses whoever has seen other values.
fn compare(world: &World, expects: &[(&String, &Version, Part)]) -> Result<(), Refused> {
    let of = &world.entry.properties;
    let mut conflicts = Conflicts::default();
    let mut first = None;
    for (name, seen, part) in expects {
        let now = version_of(of, *part);
        if now != **seen {
            first.get_or_insert(*name);
            conflicts.add(Conflict::new(name.as_str()).now(Data::from(part.get(of)), now));
        }
    }
    let Some(first) = first else { return Ok(()) };
    let text = format!(
        "{first} of the world {} is not as it was seen",
        world.entry.name
    );
    Err(conflicts.refused(text))
}

/// Changes a world by the same lines somebody would type.
pub fn change(
    outside: &Outside,
    ctx: &Ctx<'_>,
    by: &str,
    asked: &api::Change,
) -> Result<api::Changed, Fault> {
    let parts = asked.properties.iter().map(|(name, value)| {
        let part = part(name).map_err(|wrong| wrong.within("properties"))?;
        Ok((name, value.as_deref(), part))
    });
    let parts = parts.collect::<Result<Vec<_>, Wrong>>()?;
    let expects = asked.expects.iter().map(|(name, seen)| {
        let part = part(name).map_err(|wrong| wrong.within("expects"))?;
        Ok((name, seen, part))
    });
    let expects = expects.collect::<Result<Vec<_>, Wrong>>()?;
    for _ in 0..TRIES {
        let view = outside.worlds().view();
        let world = find(&view, &asked.world)?;
        compare(world, &expects)?;
        let key = &world.entry.key;
        let trial = Arc::new(Trial::new(Arc::clone(&view)));
        for (name, value, part) in &parts {
            let call: Call<'_> = outside.call(Some(ctx));
            let line = world_line(key, *part, *value);
            let done = call.plugin(by).trying(&trial).run(&line, true);
            done.map_err(|why| outside.refused(&why).with("field", (*name).clone()))?;
        }
        let new = trial.view();
        let after = &find(&new, key.as_str())?.entry.properties;
        let before = &world.entry.properties;
        let differs = parts
            .iter()
            .filter(|(.., part)| part.get(before) != part.get(after));
        let differs = differs.map(|(.., part)| part.to_string()).collect();
        let named = parts.iter().map(|(name, _, part)| (*name, *part));
        let named = named.chain(expects.iter().map(|(name, _, part)| (*name, *part)));
        let versions: Versions = named
            .map(|(name, part)| (name.clone(), version_of(after, part)))
            .collect();
        let call = outside.call(Some(ctx));
        let done = trial.commit(soulkit::command::Caller::own(&call), Sender::Console);
        let done = done.map_err(|why| Refused::new(Reason::Invalid, outside.text(&why)))?;
        if done == Committed::Done {
            let versions = asked.versions.then_some(versions);
            return Ok(api::Changed::new(differs, versions));
        }
    }
    let text = "others are changing the world all the time: try it again in a moment";
    Err(Refused::new(Reason::Busy, text).into())
}

/// What has become of properties with these versions. `written` is older than `view`.
pub fn are_saved(
    view: &View,
    written: &Written,
    asked: &[api::Seen],
) -> Result<api::OnDisk, Fault> {
    if asked.len() > api::MOST_SEEN {
        let most = api::MOST_SEEN;
        let text = format!("one call is about at most {most} worlds");
        let refused = Refused::new(Reason::Limit, text).with("limit", 1000_u32);
        return Err(refused.with("field", "worlds".to_owned()).into());
    }
    let states = asked.iter().enumerate().map(|(index, seen)| {
        let at = |refused: Refused| refused.with("index", u32::try_from(index).unwrap_or(u32::MAX));
        let world = find(view, &seen.world).map_err(at)?;
        let mut versions = Vec::with_capacity(seen.versions.len());
        for (name, version) in &seen.versions {
            let part = part(name);
            let part = part.map_err(|wrong| wrong.within("versions").at(index).within("worlds"))?;
            versions.push((part, version));
        }
        let has = |of: &Properties| {
            let mut all = versions.iter();
            all.all(|(part, version)| version_of(of, *part) == **version)
        };
        let on_disk = written.get(&world.entry.key);
        Ok(Stored::of(
            has(&world.entry.properties),
            on_disk.is_some_and(|entry| has(&entry.properties)),
            written.problem.is_some(),
        ))
    });
    let states = states.collect::<Result<_, Fault>>()?;
    Ok(api::OnDisk::new(written.problem.clone(), states))
}

#[cfg(test)]
mod tests {
    use soulworlds_core::name::Key;
    use soulworlds_core::world::{Entry, Environment};

    use super::*;

    fn view(pvp: &str) -> View {
        let mut entry = Entry::new("Arena", Key::parse("arena").unwrap(), Environment::Normal);
        let part = Part::find("pvp").unwrap();
        part.set(&mut entry.properties, Some(pvp)).unwrap();
        View::new(Arc::default(), vec![entry])
    }

    #[test]
    fn versions_say_who_was_faster_and_what_is_on_the_disk() {
        let (old, new) = (view("false"), view("true"));
        let which = api::Which {
            world: "arena".to_owned(),
            versions: true,
        };
        let seen = one(&old, &which).unwrap();
        assert_eq!(seen.properties["pvp"], "false");
        let versions = seen.versions.unwrap();
        let part = Part::find("pvp").unwrap();
        let name = "pvp".to_owned();
        let expects = [(&name, &versions["pvp"], part)];
        compare(&old.worlds()[0], &expects).unwrap();
        let refused = compare(&new.worlds()[0], &expects).unwrap_err();
        assert_eq!(refused.reason, Reason::Conflict);
        assert_eq!(refused.conflicts()[0].value, Some(Data::from("true")));

        let written = |view: &View, problem| Written {
            entries: view
                .worlds()
                .iter()
                .map(|one| Arc::clone(&one.entry))
                .collect(),
            problem,
        };
        let asked = [api::Seen {
            world: "Arena".to_owned(),
            versions: [(name.clone(), versions["pvp"].clone())].into(),
        }];
        let state = |now, written| are_saved(now, &written, &asked).unwrap().worlds[0].clone();
        assert_eq!(state(&old, written(&old, None)), Stored::Saved);
        assert_eq!(state(&old, written(&new, None)), Stored::Waiting);
        let full = Some("the disk is full".to_owned());
        assert_eq!(state(&old, written(&new, full)), Stored::Failed);
        assert_eq!(state(&new, written(&old, None)), Stored::Different);
    }
}
