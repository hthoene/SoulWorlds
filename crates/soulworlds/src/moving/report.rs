//! The file in which everything stands that was taken over and what was not.

use std::fs::OpenOptions;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use soulkit::files::{self, Problem};
use soulkit::message::Message;
use soulkit_server::trouble;

use crate::worlds::Worlds;

/// It, beside our settings.
pub const FILE: &str = "import-report.txt";

/// It grows while players are taken over.
#[derive(Debug)]
pub struct Report {
    worlds: Worlds,
    path: PathBuf,
    /// Lines of two players do not mix.
    writing: Mutex<()>,
}

impl Report {
    /// The one of an earlier start, or none yet.
    pub fn new(worlds: Worlds, folder: &std::path::Path) -> Self {
        Self {
            worlds,
            path: folder.join(FILE),
            writing: Mutex::default(),
        }
    }

    /// Begins it anew.
    pub fn begin(&self, lines: &[Message]) -> io::Result<()> {
        files::write(&self.path, self.text(lines).as_bytes())
    }

    /// Adds lines. They stand in the file when this returns.
    pub fn add(&self, lines: &[Message]) {
        if lines.is_empty() {
            return;
        }
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path);
        let written = file.and_then(|mut file| file.write_all(self.text(lines).as_bytes()));
        if let Err(why) = written {
            trouble::note("the report of an import", &why);
            // Then at least the log has them.
            self.worlds.log(&[Problem::failed(FILE, &why)]);
        }
    }

    fn text(&self, lines: &[Message]) -> String {
        let mut text = String::new();
        if let Some(texts) = self.worlds.texts() {
            for line in lines {
                text.push_str(&texts.plain(line));
                text.push('\n');
            }
        }
        text
    }
}
