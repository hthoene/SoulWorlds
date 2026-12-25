//! Sending somebody to another server behind the same proxy.

use soulkit::message::Message;

/// The channel on which proxies are asked, by its public name.
pub const CHANNEL: &str = "bungeecord:main";
/// What is asked for.
const CONNECT: &str = "Connect";
/// The longest name of a server, in bytes.
const LONGEST: usize = 128;

/// Whether a server can be called so.
pub fn check(name: &str) -> Result<(), Message> {
    let is_wrong = |sign: char| sign.is_whitespace() || sign.is_control();
    if name.is_empty() || name.len() > LONGEST || name.contains(is_wrong) {
        return Err(Message::new("portal.server.name"));
    }
    Ok(())
}

/// What the proxy is told so that it sends the player there: two texts, each with its length in two
/// bytes in front.
pub fn message(name: &str) -> Result<Vec<u8>, Message> {
    check(name)?;
    let mut bytes = Vec::new();
    for text in [CONNECT, name] {
        let length = u16::try_from(text.len()).unwrap_or(u16::MAX);
        bytes.extend(length.to_be_bytes());
        bytes.extend(text.as_bytes());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_proxy_gets_two_texts() {
        assert_eq!(message("hub").unwrap(), b"\0\x07Connect\0\x03hub");
        for name in ["", "two words", "a\nb", &"x".repeat(129)] {
            assert!(message(name).is_err(), "{name}");
        }
    }
}
