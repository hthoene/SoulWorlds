//! Lists: a page of them in the chat, all of it on the console, and only what fits a filter.

use regex_lite::{Regex, RegexBuilder};
use soulkit::command::page::page_turned;
use soulkit::command::run::Answer;
use soulkit::command::{Call, Caller, Fault, Kind, Offers, Outcome, Sender};
use soulkit::message::Message;

use crate::SoulWorlds;

/// The longest filter, in characters.
const LONGEST: usize = 100;
/// The bytes a regular expression may take. The time for a text grows with it.
const LARGEST: usize = 16 << 10;

/// What has to be in a line: a part of its text or a regular expression, in any case.
#[derive(Clone, Debug)]
pub struct Filter {
    typed: String,
    pattern: Option<Regex>,
}

/// Reads a [`Filter`].
#[derive(Clone, Copy, Debug)]
pub struct OneFilter;

impl Kind<SoulWorlds> for OneFilter {
    type Value = Filter;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Filter, Fault> {
        if text.chars().count() > LONGEST {
            let what = Message::new("kind.filter.too-long").arg(LONGEST);
            return Err(Fault::all(text, what));
        }
        let mut pattern = RegexBuilder::new(text);
        // What is none, or too large, still counts as a part of the text.
        let pattern = pattern
            .case_insensitive(true)
            .size_limit(LARGEST)
            .build()
            .ok();
        Ok(Filter {
            typed: text.to_owned(),
            pattern,
        })
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("kind.filter")
    }
}

impl Filter {
    fn fits(&self, text: &str) -> bool {
        text.to_lowercase().contains(&self.typed.to_lowercase())
            || self
                .pattern
                .as_ref()
                .is_some_and(|pattern| pattern.is_match(text))
    }

    /// The filter as it is typed.
    fn quoted(&self) -> String {
        let typed = self.typed.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{typed}\"")
    }
}

/// A list that has been asked for.
#[derive(Debug)]
pub struct List {
    /// Its title.
    pub title: Message,
    /// Its lines, each with the text a filter looks at.
    pub lines: Vec<(String, Message)>,
    /// What stands there instead if there are none.
    pub nothing: Message,
    /// The command that shows it, without page and filter.
    pub command: String,
    /// The page somebody wants.
    pub page: Option<usize>,
    /// What the lines have to fit.
    pub filter: Option<Filter>,
}

impl List {
    /// The answer to whoever has asked.
    pub fn answer(mut self, call: &Call<'_, SoulWorlds>) -> Answer<SoulWorlds> {
        let is_whole = call.sender() == Sender::Console && self.page.is_none();
        let Some(filter) = self.filter.take() else {
            return Ok(self.shown(is_whole)?.into());
        };
        // Somebody else's expression over many lines takes its time.
        Ok(Outcome::later(move |_: &dyn Caller<SoulWorlds>| {
            self.lines.retain(|(text, _)| filter.fits(text));
            self.nothing = Message::new("kind.filter.nothing").arg(&*filter.typed);
            self.command = format!("{} --filter {}", self.command, filter.quoted());
            Ok(self.shown(is_whole)?.into())
        }))
    }

    fn shown(self, is_whole: bool) -> Result<Vec<Message>, Fault> {
        if self.lines.is_empty() {
            return Ok(vec![self.nothing]);
        }
        if is_whole {
            let lines = self.lines.into_iter().map(|(_, line)| line);
            return Ok(std::iter::once(self.title.heading()).chain(lines).collect());
        }
        let turn = |to| format!("{} --page {to}", self.command);
        page_turned(self.title, &self.lines, self.page, turn, |(_, line)| {
            line.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Somebody;

    use super::*;
    use crate::testing::seen;

    fn fits(filter: &str, text: &str) -> bool {
        let anna = Somebody::player(seen("filter").0);
        OneFilter.parse(filter, &anna).unwrap().fits(text)
    }

    #[test]
    fn a_filter_is_a_part_of_the_text_or_an_expression() {
        assert!(fits("REN", "Arena") && fits("^a.*a$", "Arena") && !fits("^r", "Arena"));
        // Neither of these is an expression that is taken.
        assert!(fits("a(", "a(b") && !fits("a(", "ab"));
        assert!(!fits("((a{100}){100}){100}", "a"));
    }
}
