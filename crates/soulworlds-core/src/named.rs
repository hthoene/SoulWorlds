//! Things with names that a file keeps, such as places and links.

use std::sync::Arc;

/// Something that is found by its name, in any case.
pub trait Named {
    /// The name, with its capitals.
    fn name(&self) -> &str;
}

/// All of a kind. Cheap to clone.
#[derive(Debug)]
pub struct All<T> {
    /// By name in small letters.
    all: Arc<Vec<Arc<T>>>,
    /// Whether their file cannot be read. As long as it is so, none is changed.
    pub is_closed: bool,
}

impl<T> Clone for All<T> {
    fn clone(&self) -> Self {
        Self {
            all: Arc::clone(&self.all),
            is_closed: self.is_closed,
        }
    }
}

impl<T> Default for All<T> {
    fn default() -> Self {
        Self {
            all: Arc::default(),
            is_closed: false,
        }
    }
}

impl<T: Named> All<T> {
    /// These. Of several with the same name the last one counts.
    pub fn new(all: impl IntoIterator<Item = T>) -> Self {
        let mut these = Self::default();
        for one in all {
            these.set(one);
        }
        these
    }

    /// All by name.
    pub fn all(&self) -> &[Arc<T>] {
        &self.all
    }

    /// The one with this name, in any case.
    pub fn find(&self, name: &str) -> Option<&T> {
        self.place(name).ok().map(|at| &*self.all[at])
    }

    /// Puts one in; one with the same name goes.
    pub fn set(&mut self, one: T) {
        let at = self.place(one.name());
        let all = Arc::make_mut(&mut self.all);
        match at {
            Ok(at) => all[at] = Arc::new(one),
            Err(at) => all.insert(at, Arc::new(one)),
        }
    }

    /// Takes one out.
    pub fn take(&mut self, name: &str) -> Option<Arc<T>> {
        let at = self.place(name).ok()?;
        Some(Arc::make_mut(&mut self.all).remove(at))
    }

    fn place(&self, name: &str) -> Result<usize, usize> {
        let name = name.to_lowercase();
        self.all
            .binary_search_by(|one| one.name().to_lowercase().cmp(&name))
    }
}
