//! Rules of the game and times as arguments.

use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::rule::border;
use soulworlds_core::rule::game::{GameRule, find};

use crate::SoulWorlds;

/// A rule by its name, also an old one, with whether that says the opposite.
#[derive(Clone, Copy, Debug)]
pub struct OneRule;

impl Kind<SoulWorlds> for OneRule {
    type Value = (GameRule, bool);

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Self::Value, Fault> {
        let rules = caller.own().server.game_rules();
        let found = find(&rules, text).map(|(rule, opposite)| (rule.clone(), opposite));
        found.ok_or_else(|| Fault::all(text, Message::new("rule.game.unknown").arg(text)))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for rule in caller.own().server.game_rules().iter() {
            offers.add(&rule.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("rule.game.kind")
    }
}

/// The value of the rule in front of it. The command reads it.
#[derive(Clone, Copy, Debug)]
pub struct RuleValue;

impl Kind<SoulWorlds> for RuleValue {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let rules = caller.own().server.game_rules();
        let rule = offers.earlier("rule").and_then(|rule| find(&rules, rule));
        match rule {
            Some((rule, _)) if rule.range.is_some() => offers.add(&rule.default),
            Some(_) => ["true", "false"].iter().for_each(|word| offers.add(word)),
            None => {}
        }
    }

    fn explain(&self) -> Message {
        Message::new("rule.game.value")
    }
}

/// A time in ticks: `200`, `10s` or `2d`.
#[derive(Clone, Copy, Debug)]
pub struct Time;

impl Kind<SoulWorlds> for Time {
    type Value = i64;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<i64, Fault> {
        let wrong = || Fault::all(text, Message::new("rule.border.not-a-time"));
        border::ticks(text).ok_or_else(wrong)
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("rule.border.time")
    }

    fn fits(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> bool {
        // So that a time that is too long is not taken for a world.
        text.starts_with(|first: char| first.is_ascii_digit() || "-.".contains(first))
    }
}
