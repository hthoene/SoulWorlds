//! Which operation begins when, and which worlds are taken.

use std::collections::VecDeque;

use soulkit::message::Message;

use crate::name::Key;

/// Worlds that are opened beside each other.
const OPENING: usize = 2;
/// Operations that wait. Each world is in one at most, so only somebody who invents names gets there.
const MOST: usize = 2000;

/// What an operation may run beside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// Everything.
    Light,
    /// One other that opens a world, and everything light.
    Opening,
    /// So many others that make a world as the settings say, and everything lighter.
    Creating,
    /// Everything lighter than making a world.
    Heavy,
}

/// Whose turn comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turns {
    /// Somebody waits for it.
    Asked,
    /// It comes after everything somebody waits for.
    AtLast,
}

/// Why an operation is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Busy {
    /// Another one has the world.
    Taken,
    /// Too many wait.
    Full,
}

impl Busy {
    /// What is wrong.
    pub fn message(&self, name: &str) -> Message {
        match self {
            Self::Taken => Message::new("work.busy").arg(Message::text(name)),
            Self::Full => Message::new("work.full"),
        }
    }
}

/// Operations that wait and those that run. `T` is what the owner needs to begin one.
#[derive(Debug)]
pub struct Queue<T> {
    waiting: VecDeque<Waiting<T>>,
    running: Vec<(Vec<Key>, Weight)>,
}

#[derive(Debug)]
struct Waiting<T> {
    keys: Vec<Key>,
    weight: Weight,
    turns: Turns,
    what: T,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            running: Vec::new(),
        }
    }
}

impl<T> Queue<T> {
    /// Takes an operation and its worlds, of which the first stands for it.
    pub fn add(
        &mut self,
        keys: Vec<Key>,
        weight: Weight,
        turns: Turns,
        what: T,
    ) -> Result<(), Busy> {
        if keys.iter().any(|key| self.has(key)) {
            return Err(Busy::Taken);
        }
        if self.waiting.len() >= MOST {
            return Err(Busy::Full);
        }
        let at = match turns {
            Turns::Asked => self
                .waiting
                .partition_point(|other| other.turns == Turns::Asked),
            Turns::AtLast => self.waiting.len(),
        };
        let one = Waiting {
            keys,
            weight,
            turns,
            what,
        };
        self.waiting.insert(at, one);
        Ok(())
    }

    /// The next operation that may begin, if `at_once` worlds may be made beside each other. It runs
    /// until it is [over](Self::over).
    pub fn begin(&mut self, at_once: usize) -> Option<T> {
        // Nothing overtakes a heavy one with other heavy ones, or it would never get its turn.
        let mut is_blocked = false;
        let at = self.waiting.iter().position(|one| {
            let is_heavy = matches!(one.weight, Weight::Creating | Weight::Heavy);
            let may = self.may_run(one.weight, at_once) && !(is_heavy && is_blocked);
            is_blocked |= is_heavy;
            may
        })?;
        let one = self.waiting.remove(at)?;
        self.running.push((one.keys, one.weight));
        Some(one.what)
    }

    fn may_run(&self, weight: Weight, at_once: usize) -> bool {
        let count = |weight| {
            self.running
                .iter()
                .filter(|(_, own)| *own == weight)
                .count()
        };
        match weight {
            Weight::Light => true,
            Weight::Opening => count(Weight::Opening) < OPENING,
            Weight::Creating => {
                count(Weight::Heavy) == 0 && count(Weight::Creating) < at_once.max(1)
            }
            Weight::Heavy => count(Weight::Heavy) + count(Weight::Creating) == 0,
        }
    }

    /// The operation this world stands for has ended.
    pub fn over(&mut self, key: &Key) {
        self.running.retain(|(own, _)| own.first() != Some(key));
    }

    /// Whether an operation has this world.
    pub fn has(&self, key: &Key) -> bool {
        let waiting = self.waiting.iter().map(|one| &one.keys);
        let running = self.running.iter().map(|(own, _)| own);
        running.chain(waiting).any(|own| own.contains(key))
    }

    /// Whether nothing waits and nothing runs.
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty() && self.running.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> Key {
        Key::parse(name).unwrap()
    }

    fn add(queue: &mut Queue<&'static str>, name: &'static str, weight: Weight) {
        let added = queue.add(vec![key(name)], weight, Turns::Asked, name);
        assert_eq!(added, Ok(()));
    }

    #[test]
    fn heavy_ones_wait_for_each_other_and_light_ones_for_nobody() {
        let mut queue = Queue::default();
        add(&mut queue, "a", Weight::Creating);
        add(&mut queue, "b", Weight::Creating);
        add(&mut queue, "c", Weight::Heavy);
        add(&mut queue, "d", Weight::Creating);
        add(&mut queue, "e", Weight::Light);
        let taken = queue.add(vec![key("x"), key("b")], Weight::Light, Turns::Asked, "b");
        assert_eq!(taken, Err(Busy::Taken));

        assert_eq!(queue.begin(1), Some("a"));
        assert_eq!(queue.begin(1), Some("e"));
        assert_eq!(queue.begin(1), None);
        assert_eq!(queue.begin(2), Some("b"));
        // The heavy one is next, so no other may make a world before it.
        assert_eq!(queue.begin(9), None);
        queue.over(&key("a"));
        assert_eq!(queue.begin(9), None);
        queue.over(&key("b"));
        assert_eq!(queue.begin(9), Some("c"));
        assert_eq!(queue.begin(9), None);
        queue.over(&key("c"));
        assert_eq!(queue.begin(9), Some("d"));
        assert!(!queue.has(&key("a")) && queue.has(&key("d")));
        queue.over(&key("d"));
        queue.over(&key("e"));
        assert!(queue.is_empty());
    }

    #[test]
    fn worlds_of_the_start_come_after_those_somebody_waits_for() {
        let mut queue = Queue::default();
        for name in ["a", "b", "c"] {
            let added = queue.add(vec![key(name)], Weight::Opening, Turns::AtLast, name);
            assert_eq!(added, Ok(()));
        }
        assert_eq!((queue.begin(1), queue.begin(1)), (Some("a"), Some("b")));
        add(&mut queue, "x", Weight::Opening);
        add(&mut queue, "y", Weight::Opening);
        assert_eq!(queue.begin(1), None);
        for (over, next) in [("a", "x"), ("b", "y"), ("x", "c")] {
            queue.over(&key(over));
            assert_eq!(queue.begin(1), Some(next));
        }
    }

    #[test]
    fn there_is_a_bound() {
        let mut queue = Queue::default();
        for number in 0..MOST {
            let key = key(&format!("w{number}"));
            assert_eq!(
                queue.add(vec![key], Weight::Heavy, Turns::Asked, ()),
                Ok(())
            );
        }
        let more = queue.add(vec![key("more")], Weight::Heavy, Turns::Asked, ());
        assert_eq!(more, Err(Busy::Full));
    }
}
