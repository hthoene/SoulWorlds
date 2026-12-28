//! Work other plugins order: the line of `/worlds` that does it, and what has become of it.

use std::sync::Arc;

use soulkit_api::{Fault, Refused, Taken, Wrong};
use soulkit_server::sdk::{Uuid, scheduler};
use soulworlds_api::{self as api, Deed, Reset};
use soulworlds_commands::foreign::{Line, Stopped, quoted};
use soulworlds_core::work::Ending;
use soulworlds_core::work::order::Order;

use super::caller::Outside;
use crate::orders::{Orders, Standing, done};
use crate::works::Works;

fn missing(field: &'static str) -> Wrong {
    Wrong::new("this work needs it").within(field)
}

/// The line that does this work, and the name of the world it is about.
pub fn line(asked: &api::Work) -> Result<(Line, String), Wrong> {
    let world = || asked.world.as_deref().ok_or_else(|| missing("world"));
    let kept = || Ok(format!("#{}", asked.kept.ok_or_else(|| missing("kept"))?));
    let mut words = Vec::new();
    let mut add = |word: &str| words.push(word.to_owned());
    let mut resets = || {
        for reset in &asked.reset {
            add(match reset {
                Reset::Config => "--reset-world-config",
                Reset::GameRules => "--reset-gamerules",
                Reset::Border => "--reset-world-border",
                _ => return Err(Wrong::new("nobody knows this word").within("reset")),
            });
        }
        Ok(())
    };
    let (name, about) = match asked.work {
        Deed::Create => {
            add(&quoted(world()?));
            add(&quoted(&asked.environment));
            if let Some(seed) = &asked.seed {
                add(&format!("--seed {}", quoted(seed)));
            }
            if let Some(generator) = &asked.generator {
                add(&format!("--generator {}", quoted(generator)));
            }
            if !asked.structures {
                add("--no-structures");
            }
            if !asked.properties.is_empty() {
                let all = asked.properties.iter();
                let all: Vec<_> = all.map(|(name, value)| format!("{name}={value}")).collect();
                add(&format!("--properties {}", quoted(&all.join(","))));
            }
            ("create", world()?.to_owned())
        }
        Deed::Clone => {
            let to = asked.to.as_deref().ok_or_else(|| missing("to"))?;
            resets()?;
            words.splice(0..0, [quoted(world()?), quoted(to)]);
            ("clone", world()?.to_owned())
        }
        Deed::Regenerate => {
            resets()?;
            words.insert(0, quoted(world()?));
            match &asked.seed {
                Some(seed) => words.push(format!("--seed {}", quoted(seed))),
                None if asked.new_seed => words.push("--seed".to_owned()),
                None => {}
            }
            ("regen", world()?.to_owned())
        }
        Deed::Load | Deed::Unload | Deed::Remove => {
            add(&quoted(world()?));
            let name = match asked.work {
                Deed::Load => "load",
                Deed::Unload => "unload",
                _ => "remove",
            };
            (name, world()?.to_owned())
        }
        Deed::Delete => {
            add(&quoted(world()?));
            if asked.now {
                add("--now");
            }
            ("delete", world()?.to_owned())
        }
        Deed::Restore => {
            let kept = kept()?;
            add(&kept);
            match (&asked.to, asked.exchange) {
                (Some(_), true) => {
                    let wrong = Wrong::new("there is `exchange` already, only one is possible");
                    return Err(wrong.within("to"));
                }
                (Some(to), false) => add(&format!("as {}", quoted(to))),
                (None, true) => add("exchange"),
                (None, false) => {}
            }
            ("restore", kept)
        }
        Deed::Purge => {
            let kept = kept()?;
            add(&kept);
            ("purge-deleted", kept)
        }
        _ => return Err(Wrong::new("nobody knows this word").within("work")),
    };
    // Those that touch a world somebody can be in.
    let can_be_there = matches!(
        asked.work,
        Deed::Unload | Deed::Remove | Deed::Clone | Deed::Regenerate | Deed::Delete
    ) || asked.exchange;
    if asked.send_away && can_be_there {
        words.push("--remove-players".to_owned());
    }
    Ok((Line::new("", name, words.join(" ")), about))
}

/// Takes an order. `most` of a plugin can be open.
pub fn work(
    outside: &Outside,
    works: &Works,
    most: usize,
    by: &str,
    asked: &api::Work,
) -> Result<Taken<api::Done>, Fault> {
    let orders = works.orders();
    let id = asked.id.to_u128();
    // First of all: a repeated call gets its answer even if the work were refused now.
    if let Some(taken) = known(&orders.standing(by, id)) {
        return Ok(taken);
    }
    let (line, world) = line(asked)?;
    let order = Arc::new(Order {
        id,
        plugin: by.into(),
        work: asked.work.word().into(),
        world: world.into(),
    });
    if let Some(taken) = known(&orders.take(&order, most)?) {
        return Ok(taken);
    }
    let (outside, works, own) = (outside.clone(), works.clone(), Arc::clone(&order));
    // It may look into folders before it begins.
    let begun = scheduler::run_async(move || {
        let call = outside.call(None);
        let behalf = call.plugin(&own.plugin).ordering(Arc::clone(&own));
        let Err(Stopped::Ask(why) | Stopped::NotAllowed(why) | Stopped::Refused(why)) =
            behalf.run(&line, true)
        else {
            return;
        };
        works.end(Some(own), Ending::Failed(why));
    });
    if let Err(error) = begun {
        orders.forget(&order);
        return Err(error.into());
    }
    Ok(Taken { end: None })
}

/// What a call is answered that gives an order again.
fn known(standing: &Standing) -> Option<Taken<api::Done>> {
    let end = match standing {
        Standing::Unread | Standing::Unknown => return None,
        Standing::Waiting | Standing::Running(_) => None,
        Standing::Ended(ended) => Some(done(ended)),
    };
    Some(Taken { end })
}

/// How far an order of the plugin `by` is.
pub fn progress(orders: &Orders, by: &str, id: Uuid) -> Result<api::Progress, Fault> {
    Ok(match orders.standing(by, id.to_u128()) {
        Standing::Unknown => return Err(Refused::not_found("order").into()),
        Standing::Unread | Standing::Waiting => api::Progress::new(api::State::Waiting),
        Standing::Running(_) => api::Progress::new(api::State::Running),
        Standing::Ended(ended) => api::Progress::ended(done(&ended)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_a_line_of_the_command() {
        let lined = |work: &api::Work| {
            let (line, _) = line(work).unwrap();
            format!("{} {}", line.name, line.behind)
        };
        let create = api::Work::create("Arena")
            .environment("the_end")
            .seed("a b");
        let create = create.with("pvp", "false").with("alias", "\"A\"");
        assert_eq!(
            lined(&create),
            r#"create "Arena" "the_end" --seed "a b" --properties "alias=\"A\",pvp=false""#
        );
        let mut clone = api::Work::copy("arena", "Twin").sending_away();
        clone.reset = vec![Reset::GameRules, Reset::Border];
        assert_eq!(
            lined(&clone),
            r#"clone "arena" "Twin" --reset-gamerules --reset-world-border --remove-players"#
        );
        let mut regen = api::Work::regenerate("arena");
        assert_eq!(lined(&regen), r#"regen "arena""#);
        regen.new_seed = true;
        assert_eq!(lined(&regen), r#"regen "arena" --seed"#);
        let mut restore = api::Work::restore(3).sending_away();
        assert_eq!(lined(&restore), "restore #3");
        restore.exchange = true;
        assert_eq!(lined(&restore), "restore #3 exchange --remove-players");
        restore.to = Some("Old".to_owned());
        assert!(line(&restore).is_err());
        restore.exchange = false;
        assert_eq!(lined(&restore), r#"restore #3 as "Old""#);
    }
}
