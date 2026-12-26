//! Makes things what they shall be: runs the lines of `/worlds` for that on a copy of the worlds, which
//! counts if all of them agree and lead to what was wanted.

use std::sync::Arc;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_api::{Reason, Refused};
use soulkit_server::panel::{No, Ready, Step};
use soulworlds_commands::foreign::{Behalf, Committed, Line, Stopped, Trial};
use soulworlds_core::portal::Selected;
use soulworlds_core::view::View;

use super::object::{Object, Sort, Values, other, typed};
use super::{Ground, person};
use crate::offer::reading::TRIES;

/// The lines for one thing, and the box that counts as selected for them.
pub type Lines = (Vec<Line>, Option<Selected>);

/// A value that cannot be, by its path, and why.
pub struct Bad(pub String, pub Message);

/// Changes what a step wants. `find`: a thing of the page in these worlds. `lines`: what makes one that
/// was so, if it was there, to what it shall be, if it shall be there.
pub fn apply<G: Ground, S: Sort>(
    ground: &G,
    step: &mut Step<Object<S>>,
    find: impl Fn(&View, &str) -> Option<Values>,
    lines: impl Fn(&View, &str, Option<&Values>, Option<&Values>) -> Result<Lines, Bad>,
) -> Result<(), No> {
    let person = if step.is_back() {
        // Nobody is asked what they may do.
        None
    } else {
        person(ground, step.who())?
    };
    let plugin = step.who().plugin.clone();
    for _ in 0..TRIES {
        let view = ground.view();
        step.compare(|name| find(&view, name).map(Object::new))?;
        let trial = Arc::new(Trial::new(Arc::clone(&view)));
        for ready in step.wanted() {
            let of = |one: &Option<Object<S>>| one.as_ref().map(|one| one.0.clone());
            let (before, mut after) = (of(&ready.before), of(&ready.after));
            // Whoever makes one says only what is not as usual.
            let said = after.clone().unwrap_or_default();
            if let (None, Some(after)) = (&before, &mut after) {
                for (path, value) in S::usual() {
                    after.entry(path).or_insert(value);
                }
            }
            let made = lines(&trial.view(), &ready.name, before.as_ref(), after.as_ref());
            let (lines, area) = made
                .map_err(|Bad(path, why)| No::from(step.refuse(ready, &path, ground.say(&why))))?;
            for line in &lines {
                let done = ground.with(|caller| {
                    let may = |player, node: &str| ground.may(player, node);
                    let own = Behalf::new(caller, &may, &plugin, person);
                    own.trying(&trial)
                        .at(area.clone())
                        .run(line, step.is_agreed())
                });
                done.map_err(|why| stopped(ground, step, ready, line, &why))?;
            }
            // A command may do less than was wanted, or something besides.
            let mut is = find(&trial.view(), &ready.name).unwrap_or_default();
            if before.is_none() && !is.is_empty() {
                // Such as whose it is, which the command knows.
                is.retain(|path, _| said.contains_key(path));
            }
            if let Some((path, is)) = other(&said, &is) {
                let why = match is {
                    Some(is) => format!("{path} would become {}", typed(&is)),
                    None => "it would be gone".to_owned(),
                };
                return Err(step.refuse(ready, &path, why).into());
            }
        }
        if step.take().is_empty() {
            return Ok(());
        }
        let by = person.map_or(Sender::Console, Sender::Player);
        let done = ground.with(|caller| trial.commit(caller.own(), by));
        match done {
            Ok(Committed::Done) => return Ok(()),
            Ok(Committed::TooLate) => {}
            Err(why) => return Err(Refused::new(Reason::Closed, ground.say(&why)).into()),
        }
    }
    let text = "others are changing this all the time: try it again in a moment";
    Err(Refused::new(Reason::Busy, text).into())
}

fn stopped<G: Ground, S: Sort>(
    ground: &G,
    step: &Step<Object<S>>,
    ready: &Ready<Object<S>>,
    line: &Line,
    why: &Stopped,
) -> No {
    let at = |why: &Message| {
        let text = ground.say(why);
        if line.path.is_empty() {
            step.refuse_whole(ready, text)
        } else {
            step.refuse(ready, &line.path, text)
        }
    };
    match why {
        Stopped::Ask(what) => No::Ask(ground.say(what)),
        Stopped::Refused(why) => at(why).into(),
        Stopped::NotAllowed(why) => {
            let mut refused = at(why);
            refused.reason = Reason::NotAllowed;
            refused.into()
        }
    }
}
