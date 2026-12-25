//! The border of a world: what a command changes about it, and times as commands take them.

use soulkit::message::Message;

/// The ticks of a second.
const SECOND: f64 = 20.0;
/// The ticks of a day of the game.
const DAY: f64 = 24_000.0;
/// The largest diameter the game knows.
pub const WIDEST: f64 = 59_999_968.0;
/// The farthest its centre can be away along an axis.
pub const FARTHEST: f64 = 29_999_984.0;

/// A border as the server has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// Its centre, x and z.
    pub center: [f64; 2],
    /// How many blocks it is wide now.
    pub width: f64,
    /// How wide it will be.
    pub target: f64,
    /// The ticks until then.
    pub ticks: i64,
    /// The damage per second for each block somebody is too far outside.
    pub damage: f64,
    /// How many blocks outside do not hurt.
    pub buffer: f64,
    /// From how many blocks on players are warned.
    pub warning_blocks: i32,
    /// From how many seconds on before a border that comes closer reaches them.
    pub warning_seconds: i32,
}

/// What a command changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// It becomes so wide within these ticks.
    Set(f64, i64),
    /// It becomes wider by this, or narrower, within these ticks.
    Add(f64, i64),
    /// Its centre.
    Center([f64; 2]),
    /// See [`Border::damage`].
    Damage(f64),
    /// See [`Border::buffer`].
    Buffer(f64),
    /// See [`Border::warning_blocks`].
    WarningBlocks(i32),
    /// See [`Border::warning_seconds`], here in ticks.
    WarningTicks(i64),
}

impl Border {
    /// The border after a change, or why there is none like that.
    pub fn with(mut self, change: Change) -> Result<Self, Message> {
        let (width, ticks) = match change {
            Change::Set(width, ticks) => (width, ticks),
            // What is under way counts as done, or two commands would not add up.
            Change::Add(by, ticks) => (self.target + by, ticks),
            Change::Center(center) => {
                self.center = center;
                return Ok(self);
            }
            Change::Damage(damage) => {
                self.damage = damage;
                return Ok(self);
            }
            Change::Buffer(blocks) => {
                self.buffer = blocks;
                return Ok(self);
            }
            Change::WarningBlocks(blocks) => {
                self.warning_blocks = blocks;
                return Ok(self);
            }
            Change::WarningTicks(ticks) => {
                // The server counts whole seconds here.
                let seconds = ticks.div_euclid(20) + i64::from(ticks.rem_euclid(20) > 0);
                self.warning_seconds = i32::try_from(seconds).unwrap_or(i32::MAX);
                return Ok(self);
            }
        };
        if !(1.0..=WIDEST).contains(&width) {
            return Err(Message::new("rule.border.not-a-width").arg(1).arg(WIDEST));
        }
        self.target = width;
        self.ticks = ticks;
        if ticks == 0 {
            self.width = width;
        }
        Ok(self)
    }
}

/// Reads a time in ticks: a bare number, `10s` for seconds or `2d` for days of the game.
pub fn ticks(text: &str) -> Option<i64> {
    let ends = [("d", DAY), ("s", SECOND), ("t", 1.0), ("", 1.0)];
    let split = |(end, ticks)| Some((text.strip_suffix(end)?, ticks));
    let (number, ticks) = ends.into_iter().find_map(split)?;
    let number: f64 = number.parse().ok()?;
    let ticks = (number * ticks).round();
    #[allow(clippy::cast_possible_truncation, reason = "it was compared before")]
    (0.0..=f64::from(i32::MAX))
        .contains(&ticks)
        .then_some(ticks as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Border = Border {
        center: [0.0, 0.0],
        width: 100.0,
        target: 200.0,
        ticks: 50,
        damage: 0.2,
        buffer: 5.0,
        warning_blocks: 5,
        warning_seconds: 15,
    };

    #[test]
    fn it_grows_from_where_it_is_going() {
        let grown = WIDE.with(Change::Add(50.0, 20)).unwrap();
        assert_eq!((grown.width, grown.target, grown.ticks), (100.0, 250.0, 20));
        let set = WIDE.with(Change::Set(30.0, 0)).unwrap();
        assert_eq!((set.width, set.target, set.ticks), (30.0, 30.0, 0));
        for wrong in [
            Change::Add(-200.0, 0),
            Change::Set(6e7, 0),
            Change::Set(f64::NAN, 0),
        ] {
            assert!(WIDE.with(wrong).is_err(), "{wrong:?}");
        }
        assert_eq!(
            WIDE.with(Change::WarningTicks(21)).unwrap().warning_seconds,
            2
        );
    }

    #[test]
    fn times_are_ticks_seconds_and_days() {
        for (text, wanted) in [
            ("20", Some(20)),
            ("10s", Some(200)),
            ("0.5s", Some(10)),
            ("2d", Some(48_000)),
            ("-1", None),
            ("9999999d", None),
            ("s", None),
            ("ä", None),
            ("nan", None),
        ] {
            assert_eq!(ticks(text), wanted, "{text}");
        }
    }
}
