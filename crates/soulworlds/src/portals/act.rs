//! What a portal does with somebody who may use it. A new kind has its rules in
//! `soulworlds_core::portal::action` and its line in [`Gates::act`].

use std::sync::Arc;

use soulkit::command::OnlinePlayer;
use soulkit::message::{Message, Tone};

use soulkit_server::sdk::{
    Ctx, Error, Owner, Player, Sender as By, Uuid, World, run_console, scheduler, services,
};
use soulkit_server::trouble;
use soulworlds_core::destination::{Read, Reader};
use soulworlds_core::name::Key;
use soulworlds_core::outside::{self, World as Named};
use soulworlds_core::portal::action::command::Line;
use soulworlds_core::portal::action::{command, server};
use soulworlds_core::portal::{ActionType, Portal, told};
use soulworlds_core::view::View;

use super::Gates;
use super::enter::{Guest, catch, name_of};
use crate::opened::find;
use crate::travel::{Seats, Toll, companions, may};

/// What is done with a player who has paid.
enum Deed {
    Run(World, Line),
    Send(Vec<u8>),
}

impl Gates {
    pub(super) fn act(&self, ctx: &Ctx<'_>, guest: &Guest<'_>) {
        let (player, portal) = (guest.player, guest.portal);
        let others = if guest.rides {
            companions(ctx, Uuid::from_u128(player))
        } else {
            Vec::new()
        };
        if portal.rules.action_type == ActionType::Destination {
            let led = read(&self.view(), portal).and_then(|to| self.lead(guest, to, others));
            if let Err(why) = led {
                self.tell(player, why.tone(Tone::Error));
            }
            // The world may still open, or refuse them.
            return catch(ctx, guest);
        }
        for one in std::iter::once(player).chain(others) {
            match self.deed(guest, one) {
                Ok(deed) => self.pay_and_do(ctx, one, portal, deed),
                Err(why) => self.tell(one, why.tone(Tone::Error)),
            }
        }
    }

    /// Sends somebody on a journey, with everybody on the same vehicle.
    fn lead(&self, guest: &Guest<'_>, to: Read, others: Vec<u128>) -> Result<(), Message> {
        let (player, portal, view) = (guest.player, guest.portal, self.view());
        let rules = &portal.rules;
        // Nobody can pay for somebody who is taken along.
        let pays = |one: &u128| portal.price(&|node| may(*one, node)).is_some();
        if others.iter().any(pays) {
            return Err(Message::new("portal.rider.pays"));
        }
        let name = name_of(player);
        let toll = Toll {
            name: portal.name.clone(),
            price: portal.price(&|node| may(player, node)),
            is_together: guest.rides,
            sways: view.settings.portals.portal_usage.nether_animation,
            greeting: told(
                &rules.action_success_message,
                "portal.used",
                &name,
                &portal.name,
            ),
        };
        let who = OnlinePlayer { id: player, name };
        let seats = Seats {
            others,
            is_unsafe: !rules.is_safe(),
        };
        self.0.journeys.through_box(who, to, toll, seats);
        Ok(())
    }

    fn deed(&self, guest: &Guest<'_>, player: u128) -> Result<Deed, Message> {
        let action = &guest.portal.rules.action;
        if guest.portal.rules.action_type == ActionType::Server {
            return server::message(action).map(Deed::Send);
        }
        let view = self.view();
        let world = view.at(crate::opened::number(guest.world.0));
        let world = world.map_or("", |world| &*world.entry.name);
        let other = |name: &str| {
            let (space, rest) = name.split_once('_')?;
            let value = services::placeholder(space, rest, Some(Uuid::from_u128(player)));
            value.ok().flatten()
        };
        let line = command::line(action, &name_of(player), world, &other)?;
        Ok(Deed::Run(guest.world, line))
    }

    /// Takes the price, and then does it.
    fn pay_and_do(&self, ctx: &Ctx<'_>, player: u128, portal: &Portal, deed: Deed) {
        let name = name_of(player);
        let text = &portal.rules.action_success_message;
        let greeting = told(text, "portal.used", &name, &portal.name);
        let (me, world, used) = (self.clone(), portal.world.clone(), portal.name.clone());
        let action = portal.rules.action_type.word();
        let act = move || {
            if let Err(error) = deed.run(player) {
                trouble::note("what a portal does", &error);
                let why = Message::new("travel.failed").arg(error.to_string());
                me.tell(player, why.tone(Tone::Error));
                return false;
            }
            if let Some(greeting) = greeting {
                me.tell(player, greeting);
            }
            let event = me.0.worlds.others().portal;
            if event.is_heard() {
                let world = Named::of(&me.view(), &world);
                event.tell_soon(vec![outside::used(player, &world, &used, action)]);
            }
            true
        };
        match portal.price(&|node| may(player, node)) {
            Some(price) => self.0.journeys.pay(ctx, player, &price, &portal.name, act),
            None => drop(act()),
        }
    }
}

impl Deed {
    /// From any thread.
    fn run(self, player: u128) -> Result<(), Error> {
        let one = Uuid::from_u128(player);
        match self {
            Self::Send(message) => Player::new(one).plugin_message(server::CHANNEL, &message),
            Self::Run(_, Line { by_console, text }) if by_console => {
                scheduler::run_on(Owner::Global, 0, move |_| run_console(&text)).map(drop)
            }
            // Not within the step, in which they cannot be sent elsewhere.
            Self::Run(world, Line { text, .. }) => {
                scheduler::run_on(Owner::of_entity(one), 0, move |ctx| {
                    let there = ctx.world(world.0);
                    there.run_command(By::Player(one), &text).map(drop)
                })
                .map(drop)
            }
        }
    }
}

/// Where a portal leads, as the worlds are now.
pub(super) fn read(view: &Arc<View>, portal: &Portal) -> Result<Read, Message> {
    let loaded = |text: &str| {
        let key = Key::parse(text)?;
        find(&key).ok().flatten().map(|_| key)
    };
    let reader = Reader {
        view,
        loaded: &loaded,
    };
    reader.read(&portal.rules.action)
}
