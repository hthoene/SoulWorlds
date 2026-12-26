//! Who may come into a world, and for what.

use soulkit::message::Message;
use soulkit::price::Price;

use super::kind::{Choice, Decimal, Form, Kind, List, OneWorld, Switch, Whole};
use super::{Properties, properties};
use crate::name::id;

/// The word for money.
const MONEY: &str = "@economy";
/// The same in files of the original.
const FORMER_MONEY: &str = "@vault-economy";

/// What an entry fee is paid with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Currency {
    /// Money, through the plugin that keeps it.
    #[default]
    Money,
    /// An item, such as `minecraft:diamond`.
    Item(Box<str>),
}

impl Currency {
    /// So much of it; `None` for nothing.
    pub fn price(&self, amount: f64) -> Option<Price> {
        if amount <= 0.0 {
            return None;
        }
        Some(match self {
            Self::Money => Price::Money(amount),
            Self::Item(item) => Price::Items {
                item: item.to_string(),
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "it is above 0, and a cast to a smaller number stops at its limits"
                )]
                count: amount.ceil() as u32,
            },
        })
    }
}

/// Reads a [`Currency`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnyCurrency;

impl Kind for AnyCurrency {
    type Value = Currency;
    const FORM: Form = Form::Text;

    fn read(&self, text: &str) -> Result<Currency, Message> {
        let text = text.to_ascii_lowercase();
        if [MONEY, FORMER_MONEY].contains(&&*text) {
            return Ok(Currency::Money);
        }
        let item = id(&text).map(|id| Currency::Item(id.into()));
        item.ok_or_else(|| Message::new("world.property.not-a-currency").arg(MONEY))
    }

    fn write(&self, value: &Currency) -> String {
        match value {
            Currency::Money => MONEY.to_owned(),
            Currency::Item(id) => id.to_string(),
        }
    }

    fn choices(&self) -> Vec<Choice> {
        vec![Choice::Word(MONEY), Choice::Item]
    }
}

properties! {
    /// Who may come into a world, and for what.
    pub struct Access of Properties, |at| at.access, {
        /// How many players may be here at a time. -1: any number.
        player_limit: i32 = -1 => Whole(-1, i32::MAX),
        /// Worlds nobody can go to from here.
        world_blacklist: Box<[Box<str>]> = Box::default() => List(OneWorld, 1000),
        /// Whether coming here costs something.
        entryfee_enabled: bool = false => Switch,
        /// How much of it.
        entryfee_amount: f64 = 0.0 => Decimal(0.0, 1e15),
        /// What is paid with: @economy for money, or an item such as minecraft:diamond.
        entryfee_currency: Currency = Currency::Money => AnyCurrency,
    }
}
