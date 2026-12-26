//! Portals, their properties and what these can be, as arguments.

use soulkit::command::kind::Rest;
use soulkit::command::{Caller, Fault, Kind, Offers, Sender};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::portal::{ActionType, Portal, Rules, area_text, check_name, find};
use soulworlds_core::world::property::Property;

use crate::SoulWorlds;
use crate::kind::{KnownWorld, offer_values};
use crate::pages::{Filter, OneFilter};
use crate::travel::AnyDestination;
pub use crate::travel::reading;

/// Stands for the box that is selected.
pub const SELECTED: &str = "@selected-region";

/// A portal by its name.
#[derive(Clone, Copy, Debug)]
pub struct OnePortal;

impl Kind<SoulWorlds> for OnePortal {
    type Value = Portal;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Portal, Fault> {
        let portal = caller.own().view.portals().find(text).cloned();
        portal.ok_or_else(|| Fault::all(text, Message::new("portal.none").arg(text)))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for portal in caller.own().view.portals().all() {
            offers.add(&portal.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("portal.kind.portal")
    }
}

/// A name no portal has yet.
#[derive(Clone, Copy, Debug)]
pub struct NewPortal;

impl Kind<SoulWorlds> for NewPortal {
    type Value = String;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        check_name(text).map_err(|what| Fault::all(text, what))?;
        if caller.own().view.portals().find(text).is_some() {
            return Err(Fault::all(text, Message::new("portal.exists").arg(text)));
        }
        Ok(text.to_owned())
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("portal.kind.new")
    }
}

/// A destination as it was typed. It is read again whenever somebody goes there.
#[derive(Clone, Copy, Debug)]
pub struct TypedDestination;

impl Kind<SoulWorlds> for TypedDestination {
    type Value = String;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        AnyDestination.parse(text, caller)?;
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        AnyDestination.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        AnyDestination.explain()
    }
}

/// What can be changed about a portal.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// Where it is.
    Location,
    /// Where it leads: its kind and its action at once.
    Destination,
    /// Anything else.
    Rule(&'static Property<Rules>),
}

impl Part {
    fn find(name: &str) -> Option<Self> {
        match &*name.to_ascii_lowercase() {
            "location" => Some(Self::Location),
            "destination" | "dest" => Some(Self::Destination),
            name => find(name).map(Self::Rule),
        }
    }
}

/// Reads a [`Part`].
#[derive(Clone, Copy, Debug)]
pub struct OnePart;

impl Kind<SoulWorlds> for OnePart {
    type Value = Part;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Part, Fault> {
        let unknown = || Fault::all(text, Message::new("modify.change.unknown").arg(text));
        Part::find(text).ok_or_else(unknown)
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for name in ["destination", "location"] {
            offers.add(name);
        }
        for property in Rules::PROPERTIES {
            offers.add(&property.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("modify.change.property")
    }
}

/// What it shall be, up to the end of the line.
#[derive(Clone, Copy, Debug)]
pub struct NewValue;

impl Kind<SoulWorlds> for NewValue {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let portals = caller.own().view.portals();
        let named = offers.earlier("portal").and_then(|name| portals.find(name));
        let chosen = || match caller.sender() {
            Sender::Player(player) => portals.find(&caller.own().portals.chosen(player)?),
            _ => None,
        };
        let portal = named.or_else(chosen);
        match offers.earlier("property").and_then(Part::find) {
            Some(Part::Destination) => AnyDestination.suggest(caller, offers),
            Some(Part::Location) => {
                offers.add(SELECTED);
                if let Some(portal) = portal {
                    let area = area_text(&portal.area);
                    offers.add(&format!("{}:{area}", portal.world.short()));
                }
            }
            Some(Part::Rule(property)) => {
                let kind = portal.map(|portal| portal.rules.action_type);
                if property.is_called("action") && kind == Some(ActionType::Destination) {
                    AnyDestination.suggest(caller, offers);
                }
                offer_values(property, caller, offers);
            }
            None => {}
        }
    }

    fn explain(&self) -> Message {
        Message::new("portal.kind.value")
    }

    fn rest(&self) -> Rest {
        Rest::ButFlags
    }
}

/// Which portals somebody wants to see.
#[derive(Clone, Debug)]
pub enum Which {
    /// Those of a world.
    In(Key),
    /// Those that fit.
    Like(Filter),
}

/// Reads a [`Which`]. A number alone is that of a page.
#[derive(Clone, Copy, Debug)]
pub struct WorldOrFilter;

impl Kind<SoulWorlds> for WorldOrFilter {
    type Value = Which;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Which, Fault> {
        let world = KnownWorld.parse(text, caller);
        world
            .map(Which::In)
            .or_else(|_| OneFilter.parse(text, caller).map(Which::Like))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        KnownWorld.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("portal.kind.which")
    }

    fn fits(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> bool {
        !text.bytes().all(|sign| sign.is_ascii_digit())
    }
}
