//! What has become of a world stays written down until those who keep something for it have followed:
//! after a crash they hear it again.

use std::collections::BTreeMap;

/// What has been told and who still follows. `T` goes on once nobody does.
#[derive(Debug)]
pub struct Following<T> {
    last: u64,
    open: BTreeMap<u64, News<T>>,
}

#[derive(Debug)]
struct News<T> {
    /// The plugins that are not done.
    by: Vec<Box<str>>,
    then: Option<T>,
}

impl<T> Default for Following<T> {
    fn default() -> Self {
        Self {
            last: 0,
            open: BTreeMap::new(),
        }
    }
}

impl<T> Following<T> {
    /// The number of something that is about to be told.
    pub fn open(&mut self) -> u64 {
        self.last += 1;
        let (by, then) = (Vec::new(), None);
        self.open.insert(self.last, News { by, then });
        self.last
    }

    /// A plugin asks to be waited for. Answers whether that is still possible.
    pub fn wait(&mut self, number: u64, plugin: &str) -> bool {
        let Some(news) = self.open.get_mut(&number) else {
            return false;
        };
        if !news.by.iter().any(|by| **by == *plugin) {
            news.by.push(plugin.into());
        }
        true
    }

    /// Everybody has been told. Gives `then` back if nobody follows, and keeps it otherwise.
    pub fn told(&mut self, number: u64, then: T) -> Option<T> {
        match self.open.get_mut(&number) {
            Some(news) if !news.by.is_empty() => {
                news.then = Some(then);
                None
            }
            _ => {
                self.open.remove(&number);
                Some(then)
            }
        }
    }

    /// A plugin is done. Answers whether it was waited for, and what goes on now.
    pub fn done(&mut self, number: u64, plugin: &str) -> (bool, Option<T>) {
        let Some(news) = self.open.get_mut(&number) else {
            return (false, None);
        };
        let before = news.by.len();
        news.by.retain(|by| **by != *plugin);
        let was_there = news.by.len() < before;
        // While it is still being told, `told` looks after the rest.
        if !news.by.is_empty() || news.then.is_none() {
            return (was_there, None);
        }
        let news = self.open.remove(&number);
        (was_there, news.and_then(|news| news.then))
    }

    /// Nobody is waited for any longer. Gives what goes on now, and who was not done.
    pub fn give_up(&mut self, number: u64) -> Option<(T, String)> {
        let news = self.open.remove(&number)?;
        Some((news.then?, news.by.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_on_once_the_last_one_is_done() {
        let mut following = Following::default();
        let (first, second, third) = (following.open(), following.open(), following.open());
        assert_eq!(following.told(first, "one"), Some("one"));
        assert!(!following.wait(first, "guard"));

        assert!(following.wait(second, "guard") && following.wait(second, "plots"));
        assert!(following.wait(second, "guard"));
        // Done before all have been told.
        assert_eq!(following.done(second, "guard"), (true, None));
        assert_eq!(following.told(second, "two"), None);
        assert_eq!(following.done(second, "guard"), (false, None));
        assert_eq!(following.done(second, "plots"), (true, Some("two")));
        assert_eq!(following.give_up(second), None);

        assert!(following.wait(third, "guard") && following.wait(third, "plots"));
        assert_eq!(following.told(third, "three"), None);
        let late = following.give_up(third);
        assert_eq!(late, Some(("three", "guard, plots".to_owned())));
        assert_eq!(following.done(third, "guard"), (false, None));
    }
}
