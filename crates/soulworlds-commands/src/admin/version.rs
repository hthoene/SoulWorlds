//! `/worlds version`: which build of the plugin runs on which server, and what it is.

use soulkit::command::About;
use soulkit::message::{Click, Message, Tone};

use crate::{Command, WORLDS};

const LINK: &str = env!("CARGO_PKG_REPOSITORY");

pub const COMMAND: Command = Command::new(&["version"], "soulworlds.core.version", |_, call| {
    let link = Message::text(LINK).tone(Tone::Accent).click(Click::Copy(LINK.to_owned()));
    Ok(vec![
        of(&call.about()),
        Message::new("admin.version.about"),
        Message::new("admin.version.link").arg(link),
    ]
    .into())
})
.within(&WORLDS)
.text("admin.version");

/// Version, build and server on one line.
pub(super) fn of(about: &About) -> Message {
    Message::new("admin.version.version")
        .arg(&*about.version)
        .arg(about.format)
        .arg(&*about.server)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{english, seen};

    #[test]
    fn it_names_version_build_and_server_to_those_with_the_permission() {
        let anna = Somebody::player(seen("version").0);
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        for line in ["/worlds version", "/soulworlds version", "/wo version"] {
            let told = typed(line, &anna);
            assert_eq!(
                told[0],
                "Version 1.2.3, native, on Soulshale 0.1.0 for Minecraft 26.4.1"
            );
            assert_eq!(told[2], "Source and guides: https://github.com/hthoene/SoulWorlds");
        }
        let anna = anna.without("soulworlds.core.version");
        assert_eq!(typed("/worlds version", &anna), ["Unknown command."]);
    }
}
