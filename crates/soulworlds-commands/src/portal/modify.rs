//! `/worlds portals modify`: changes a portal.

use soulkit::arguments;
use soulkit::command::{Call, Failure, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::portal::{ActionType, Portal, area_text, read_location};

use super::kinds::{NewValue, OnePart, OnePortal, Part, SELECTED, reading};
use super::{ask_if_large, change, check_action, fits, one, selected, shown};
use crate::modify::at_value;
use crate::{Command, SoulWorlds, WORLDS, look};

pub const NODE: &str = "soulworlds.portal.modify";

arguments! {
    struct Input for SoulWorlds {
        portal: Option<Portal> = Optional(OnePortal),
        property: Part = Required(OnePart),
        value: String = Required(NewValue),
    }
}

pub const COMMAND: Command = Command::new(&["portals modify", "p modify"], NODE, |given, call| {
    let Input {
        portal,
        property,
        value,
    } = Input::read(given)?;
    let portal = one(call, portal)?;
    let (name, now, is_cleared) = match property {
        Part::Location => ("location".to_owned(), move_it(call, &portal, &value)?, false),
        Part::Destination => {
            let kind = ActionType::Destination;
            check_action(call, kind, &value).map_err(|why| at_value(call, &value, why))?;
            edit(call, &portal, |to| {
                (to.rules.action_type, to.rules.action) = (kind, value.as_str().into());
                Ok(())
            })?;
            ("destination".to_owned(), value.clone(), false)
        }
        Part::Rule(property) => {
            // Everything is tried before anything is changed.
            let mut tried = portal.clone();
            let wrong = |why| at_value(call, &value, why);
            property.set(&mut tried.rules, &value).map_err(wrong)?;
            // What one kind of portal does means something else, or nothing, for another one.
            let is_cleared = tried.rules.action_type != portal.rules.action_type
                && !portal.rules.action.is_empty();
            if property.is_called("action") {
                check_action(call, tried.rules.action_type, &value).map_err(wrong)?;
            }
            edit(call, &portal, |to| {
                property.set(&mut to.rules, &value)?;
                if is_cleared {
                    to.rules.action = "".into();
                }
                Ok(())
            })?;
            (property.name(), property.get(&tried.rules), is_cleared)
        }
    };
    let mut lines = vec![
        Message::new("modify.change.done")
            .arg(name)
            .arg(shown(&portal))
            .arg(look::text(now)),
    ];
    if is_cleared {
        lines.push(Message::new("portal.action-cleared"));
    }
    Ok(lines.into())
})
.within(&WORLDS)
.text("portal.modify")
.takes(Input::PARAMS);

/// Moves a portal, and answers where it is now.
fn move_it(
    call: &Call<'_, SoulWorlds>,
    portal: &Portal,
    value: &str,
) -> Result<String, Failure> {
    let (world, area) = if value.eq_ignore_ascii_case(SELECTED) {
        selected(call)?
    } else {
        let read = reading(call.caller(), |reader| read_location(value, reader));
        read.and_then(|read| fits(&call.own().view, read))
            .map_err(|why| at_value(call, value, why))?
    };
    ask_if_large(call, &portal.name, &area)?;
    let view = &call.own().view;
    edit(call, portal, |to| {
        to.put(world.clone(), area, view);
        Ok(())
    })?;
    Ok(format!("{}:{}", world.short(), area_text(&area)))
}

/// Changes a portal, whatever has become of it since the line was typed.
fn edit(
    call: &Call<'_, SoulWorlds>,
    portal: &Portal,
    edit: impl Fn(&mut Portal) -> Result<(), Message>,
) -> Result<(), Message> {
    change(call, &mut |view| {
        view.change_portals(|all| {
            let now = all.find(&portal.name).cloned();
            let mut now = now.ok_or_else(|| Message::new("portal.none").arg(&*portal.name))?;
            edit(&mut now)?;
            all.set(now);
            Ok(())
        })
    })
}
