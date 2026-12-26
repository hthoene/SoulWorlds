//! Questions to other plugins. An event can only be cancelled, so who cancels it gives the reason under
//! the number of the question, as long as it is open.

use std::collections::BTreeMap;

use soulkit::message::Message;

/// Letters of a reason.
const MOST_LETTERS: usize = 256;

/// The questions that are open.
#[derive(Debug, Default)]
pub struct Questions {
    last: u64,
    open: BTreeMap<u64, Option<(Box<str>, String)>>,
}

impl Questions {
    /// The number of a new one.
    pub fn open(&mut self) -> u64 {
        self.last += 1;
        self.open.insert(self.last, None);
        self.last
    }

    /// A plugin says why it refuses. The first one counts. Answers whether there is such a question.
    pub fn explain(&mut self, number: u64, plugin: &str, text: &str) -> bool {
        let Some(reason) = self.open.get_mut(&number) else {
            return false;
        };
        let letters = text.chars().filter(|letter| !letter.is_control());
        let text: String = letters.take(MOST_LETTERS).collect();
        if !text.trim().is_empty() {
            reason.get_or_insert_with(|| (plugin.into(), text));
        }
        true
    }

    /// It is over. Answers what whoever has asked is told if it was refused.
    pub fn close(&mut self, number: u64) -> Message {
        match self.open.remove(&number).flatten() {
            Some((plugin, text)) => Message::new("work.refused")
                .arg(Message::text(plugin))
                .arg(Message::text(text)),
            None => Message::new("work.refused.somebody"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_reason_counts_as_long_as_the_question_is_open() {
        let mut questions = Questions::default();
        let (first, second) = (questions.open(), questions.open());
        assert!(questions.explain(first, "arena", " \n"));
        assert!(questions.explain(first, "arena", "A match\nis on."));
        assert!(questions.explain(first, "plots", "Never."));
        let told = questions.close(first);
        let expected = Message::new("work.refused").arg(Message::text("arena"));
        assert_eq!(told, expected.arg(Message::text("A matchis on.")));
        assert!(!questions.explain(first, "arena", "Too late."));
        assert_eq!(
            questions.close(second),
            Message::new("work.refused.somebody")
        );
    }
}
