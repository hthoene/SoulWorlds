//! Running a command.

use soulkit::message::Message;

/// In front of a command that the console runs.
const CONSOLE: &str = "console:";
/// In front of one that the original runs with the rights of an operator, which a crash would leave
/// to the player.
const OPERATOR: &str = "op:";

/// A command that can be run now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Whether the console runs it instead of the player.
    pub by_console: bool,
    /// The command without its slash.
    pub text: String,
}

/// Whether a command can be meant.
pub fn check(action: &str) -> Result<(), Message> {
    if cut(action, OPERATOR).is_some() {
        return Err(Message::new("portal.command.no-op").arg(CONSOLE));
    }
    let text = cut(action, CONSOLE).unwrap_or(action);
    if text.trim_start_matches('/').trim().is_empty() {
        return Err(Message::new("portal.command.empty"));
    }
    Ok(())
}

fn cut<'a>(action: &'a str, word: &str) -> Option<&'a str> {
    let start = action.get(..word.len())?;
    start
        .eq_ignore_ascii_case(word)
        .then(|| &action[word.len()..])
}

/// The command for a player in a world. `other` knows the placeholders of other plugins, by what
/// stands between the signs; what nobody knows stays as it is.
pub fn line(
    action: &str,
    player: &str,
    world: &str,
    other: &dyn Fn(&str) -> Option<String>,
) -> Result<Line, Message> {
    check(action)?;
    let console = cut(action, CONSOLE);
    let mut rest = console.unwrap_or(action).trim();
    rest = rest.strip_prefix('/').unwrap_or(rest);
    let mut text = String::with_capacity(rest.len());
    while let Some((before, behind)) = rest.split_once('%') {
        text.push_str(before);
        let name = behind.split_once('%').map(|(name, _)| name);
        let name = name.filter(|name| !name.is_empty() && !name.contains(char::is_whitespace));
        let value = name.and_then(|name| match name {
            "player" => Some(player.to_owned()),
            "world" => Some(world.to_owned()),
            _ => other(name).map(|value| one_word(&value)),
        });
        if let (Some(name), Some(value)) = (name, value) {
            text.push_str(&value);
            rest = &behind[name.len() + 1..];
        } else {
            text.push('%');
            rest = behind;
        }
    }
    text.push_str(rest);
    Ok(Line {
        by_console: console.is_some(),
        text,
    })
}

/// What another plugin says cannot add an argument or a line.
fn one_word(value: &str) -> String {
    let is_part = |sign: &char| !sign.is_whitespace() && !sign.is_control();
    value.chars().filter(is_part).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(action: &str) -> Line {
        let other = |name: &str| (name == "team").then(|| "red one\nstop".to_owned());
        line(action, "Kim", "arena", &other).unwrap()
    }

    #[test]
    fn names_stand_for_the_player_the_world_and_one_word_of_others() {
        for (action, by_console, text) in [
            ("/say %player% in %world%", false, "say Kim in arena"),
            ("Console: give %player% dirt", true, "give Kim dirt"),
            ("team %team% x", false, "team redonestop x"),
            ("say 100% of %player%", false, "say 100% of Kim"),
            ("say %what% %player", false, "say %what% %player"),
            ("say 5%%player%", false, "say 5%Kim"),
        ] {
            let text = text.to_owned();
            assert_eq!(typed(action), Line { by_console, text }, "{action}");
        }
    }

    #[test]
    fn nobody_becomes_an_operator() {
        for action in ["op: stop", "OP:/stop", "console:", "/", " "] {
            assert!(check(action).is_err(), "{action}");
            assert!(line(action, "Kim", "arena", &|_| None).is_err(), "{action}");
        }
        assert_eq!(check("opt in"), Ok(()));
        assert_eq!(check("ä"), Ok(()));
    }
}
