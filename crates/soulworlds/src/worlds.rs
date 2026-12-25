//! The worlds in force. Whoever changes them does it here, so that handlers and files follow.

use std::io;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::state::Follow as _;
use soulkit_server::{Soon, Texts, Wait, Wake};
use soulworlds_core::store::{Configured, FILE, Files, Known, Renewed};
use soulworlds_core::view::{Need, View};

use crate::needs::Handlers;

/// A command that changes much is written once, and nothing is missing for long.
const WAIT: Wait = Wait {
    quiet: Duration::from_millis(500),
    most: Duration::from_secs(1),
};

/// The worlds, for everybody who asks or changes. Clones share them.
#[derive(Clone, Debug)]
pub struct Worlds {
    known: Arc<Known<Handlers>>,
    saving: Soon,
    /// They take their colours and the name from the settings. The commands bring them, which need
    /// the worlds themselves.
    texts: Arc<OnceLock<Arc<Texts>>>,
}

impl Worlds {
    /// Reads the files and puts the handlers to rest that nobody needs.
    pub fn open(folder: PathBuf, wake: Wake<Need>) -> (Self, Vec<Problem>) {
        let (known, problems) = Known::open(folder, Handlers(wake));
        known.follow().after(&known.view());
        let known = Arc::new(known);
        let file = Arc::clone(&known);
        let saving = Soon::new(FILE, WAIT, move || {
            // The console has said so, and a repaired file is written after it has been read.
            if file.read().is_closed {
                return Ok(());
            }
            file.save()
        });
        let worlds = Self {
            known,
            saving,
            texts: Arc::default(),
        };
        (worlds, problems)
    }

    /// The worlds for one question, to be let go soon.
    #[inline]
    #[allow(dead_code, reason = "the first handler asks")]
    pub fn read(&self) -> impl Deref<Target = Arc<View>> + use<> {
        self.known.read()
    }

    /// The worlds to keep.
    pub fn view(&self) -> Arc<View> {
        self.known.view()
    }

    /// Changes the worlds, from any thread. `edit` gets the newest ones and must neither call the
    /// server nor change them another time. The file follows within a second.
    pub fn change<R>(&self, edit: impl FnOnce(&mut View) -> R) -> R {
        let result = self.known.change(edit);
        self.saving.ask();
        result
    }

    /// Writes what has changed. When this returns, it is on the disk. Beside the tick only.
    pub fn save(&self) -> io::Result<()> {
        self.known.save()
    }

    /// Writes what is left, for the end of the plugin.
    pub fn finish(&self) {
        self.saving.finish();
    }

    /// These texts look as the settings say from now on.
    pub fn speak_with(&self, texts: &Arc<Texts>) {
        let texts = self.texts.get_or_init(|| Arc::clone(texts));
        let settings = &self.view().settings;
        texts.use_palette(settings.colors.palette());
        texts.use_name(&settings.messages.prefix);
    }

    /// Tells somebody something; what is for no player goes to the log.
    pub fn tell(&self, to: Sender, what: Message) {
        if let Some(texts) = self.texts.get() {
            texts.send(to, vec![what]);
        }
    }

    /// Writes problems to the log.
    pub fn log(&self, problems: &[Problem]) {
        if let Some(texts) = self.texts.get() {
            texts.log(problems);
        }
    }

    fn look_again(&self) {
        if let Some(texts) = self.texts.get() {
            self.speak_with(texts);
        }
    }
}

impl Files for Worlds {
    fn reload(&self) -> Renewed {
        let renewed = self.known.reload();
        self.look_again();
        // What could not be written into a file that was damaged until now.
        self.saving.ask();
        renewed
    }

    fn configure(&self, key: &str, typed: &str) -> Result<Configured, Vec<Problem>> {
        let set = self.known.configure(key, typed);
        self.look_again();
        set
    }
}
