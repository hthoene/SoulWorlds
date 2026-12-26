//! What holds for a portal and can be changed.

use crate::world::property::kind::{Decimal, Line, OneOf, Switch};
use crate::world::property::{AnyCurrency, Currency, Property, properties};

/// What a portal does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionType {
    /// Takes somebody to a destination.
    Destination,
    /// Runs a command.
    Command,
    /// Sends somebody to another server behind the same proxy.
    Server,
}

impl ActionType {
    /// The word for it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Destination => "destination",
            Self::Command => "command",
            Self::Server => "server",
        }
    }
}

/// The second word is the one of the original for the first.
const TYPES: OneOf<ActionType> = OneOf(&[
    ("destination", ActionType::Destination),
    ("multiverse-destination", ActionType::Destination),
    ("command", ActionType::Command),
    ("server", ActionType::Server),
]);

properties! {
    /// What holds for a portal.
    pub struct Rules of Rules, |at| at, {
        /// What happens to whoever enters: "destination" takes them there, "command" runs a command,
        /// "server" sends them to another server behind the same proxy.
        action_type: ActionType = ActionType::Destination => TYPES,
        /// The destination, the command or the name of the server. Without one nothing happens. A
        /// command that begins with console: is run by the console; %player% and %world% stand for
        /// the player and their world, and placeholders of other plugins for one word.
        action: Box<str> = "".into() => Line,
        /// Whether a safe place is looked for at the destination. Only if safe-teleport is on as well.
        check_destination_safety: bool = true => Switch,
        /// The same; both have to be on.
        safe_teleport: bool = true => Switch,
        /// Whether beings and vehicles without players go through as well. The settings
        /// teleport-entities and teleport-vehicles say which.
        teleport_non_players: bool = false => Switch,
        /// How much it costs to go through.
        price: f64 = 0.0 => Decimal(0.0, 1e15),
        /// What is paid with: @economy for money, or an item such as minecraft:diamond.
        currency: Currency = Currency::Money => AnyCurrency,
        /// What a player is told who has gone through: a text with {player} and {portal}, @disabled
        /// for nothing, @default for the usual text, or @@ and a key of the language file.
        action_success_message: Box<str> = "@disabled".into() => Line,
        /// The same for whoever may not use it.
        no_permission_message: Box<str> = "@default".into() => Line,
        /// Whose portal it is. Only shown.
        owner: Box<str> = "".into() => Line,
    }
}

impl Rules {
    /// Whether a safe place is looked for.
    pub const fn is_safe(&self) -> bool {
        self.check_destination_safety && self.safe_teleport
    }
}

/// The property with this name, or one of the short ones of the original.
pub fn find(name: &str) -> Option<&'static Property<Rules>> {
    let name = if name.eq_ignore_ascii_case("safe") {
        "safe-teleport"
    } else {
        name
    };
    Rules::PROPERTIES.iter().find(|one| one.is_called(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_property_reads_what_it_writes() {
        for property in Rules::PROPERTIES {
            let mut rules = Rules::default();
            let default = property.get(&rules);
            assert_eq!(property.set(&mut rules, &default), Ok(()), "{property:?}");
            assert!(property.is_default(&rules), "{property:?}");
            assert_eq!(rules, Rules::default(), "{property:?}");
            assert!(property.about.trim().ends_with('.'), "{property:?}");
        }
    }

    #[test]
    fn short_and_former_names_are_understood() {
        let mut rules = Rules::default();
        find("SAFE").unwrap().set(&mut rules, "no").unwrap();
        assert!(!rules.safe_teleport && !rules.is_safe());
        let kind = find("action-type").unwrap();
        kind.set(&mut rules, "command").unwrap();
        assert_eq!(rules.action_type, ActionType::Command);
        kind.set(&mut rules, "multiverse-destination").unwrap();
        assert_eq!(kind.get(&rules), "destination");
        assert!(find("moon").is_none());
    }
}
