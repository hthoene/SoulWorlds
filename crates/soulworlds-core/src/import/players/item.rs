//! An item: a description, or the game's own form as text.

use std::io::Read as _;
use std::sync::Arc;

use flate2::read::GzDecoder;
use serde_json::{Map, Value};
use soulkit::message::Message;

use super::snbt::{self, Writer};
use crate::carried::{Form, Stored};
use crate::name::Key;
use crate::work::Tag;

/// No item the game saves is larger.
const LARGEST: u64 = 16 << 20;
/// What lies in an empty slot.
const EMPTY: &str = "minecraft:air";

/// Reads one; `None` for nothing.
pub(super) fn read(value: &Value) -> Result<Option<Stored>, Message> {
    let item = match value {
        Value::Null => return Ok(None),
        Value::String(text) => packed(text),
        Value::Object(value) if value.contains_key("DataVersion") => described(value),
        Value::Object(value) => return old(value),
        _ => None,
    };
    let item = item.ok_or_else(|| Message::new("moving.players.damaged-item"))?;
    let is_air = matches!(&item.form, Form::Plain(id) if **id == *EMPTY);
    Ok((item.count > 0 && !is_air).then_some(item))
}

/// The bytes of the game, packed and written as text.
fn packed(text: &str) -> Option<Stored> {
    let bytes = base64(text)?;
    let mut form = Vec::new();
    GzDecoder::new(&*bytes)
        .take(LARGEST)
        .read_to_end(&mut form)
        .ok()?;
    let item = Tag::read(&form)?;
    let number = |name| match item.at(&[name])? {
        Tag::Number(number) => i32::try_from(*number).ok(),
        _ => None,
    };
    let Tag::Text(id) = item.at(&["id"])? else {
        return None;
    };
    let id = Key::parse(id)?;
    let is_plain = ["components", "tag"]
        .iter()
        .all(|more| item.at(&[more]).is_none());
    Some(Stored {
        version: number("DataVersion")?,
        // It leaves out a single one.
        count: number("count")
            .or_else(|| number("Count"))
            .map_or(1, |count| count.max(0))
            .cast_unsigned(),
        form: if is_plain {
            Form::Plain(id.as_str().into())
        } else {
            Form::Whole(form.into())
        },
    })
}

/// An item with the parts it has, each as text in the game's own way of writing.
fn described(value: &Map<String, Value>) -> Option<Stored> {
    let number = |name: &str| i32::try_from(value.get(name)?.as_i64()?).ok();
    let id = Key::parse(value.get("id")?.as_str()?)?;
    let parts = value.get("components").and_then(Value::as_object);
    let form = match parts.filter(|parts| !parts.is_empty()) {
        None => Form::Plain(id.as_str().into()),
        Some(parts) => {
            let mut own = Writer::default();
            for (name, text) in parts {
                own.put(name, snbt::read(text.as_str()?)?)?;
            }
            let mut item = Writer::default();
            item.put("id", snbt::text(id.as_str())?)?;
            item.put("count", snbt::whole(1))?;
            item.put("components", own.end())?;
            Form::Whole(Arc::from(item.file()))
        }
    };
    Some(Stored {
        version: number("DataVersion")?,
        count: number("count")
            .map_or(1, |count| count.max(0))
            .cast_unsigned(),
        form,
    })
}

/// The form of earlier versions, as far as nothing special is about it.
fn old(value: &Map<String, Value>) -> Result<Option<Stored>, Message> {
    let read = || {
        let whole = |name: &str| i32::try_from(value.get(name)?.as_i64()?).ok();
        let id = Key::parse(value.get("type")?.as_str()?)?;
        Some(Stored {
            version: whole("v")?,
            count: whole("amount")
                .map_or(1, |count| count.max(0))
                .cast_unsigned(),
            form: Form::Plain(id.as_str().into()),
        })
    };
    if value.contains_key("meta") {
        return Err(Message::new("moving.players.old-item"));
    }
    let item = read().ok_or_else(|| Message::new("moving.players.damaged-item"))?;
    let is_air = matches!(&item.form, Form::Plain(id) if **id == *EMPTY);
    Ok((item.count > 0 && !is_air).then_some(item))
}

/// Reads bytes written with 64 signs.
fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    let signs = text.trim_end_matches('=').bytes();
    for sign in signs.filter(|sign| !sign.is_ascii_whitespace()) {
        let value = match sign {
            b'A'..=b'Z' => sign - b'A',
            b'a'..=b'z' => sign - b'a' + 26,
            b'0'..=b'9' => sign - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            #[allow(
                clippy::cast_possible_truncation,
                reason = "the lowest eight bits are meant"
            )]
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn bytes_come_back_from_text() {
        for (text, bytes) in [
            ("", ""),
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9v\nYmE=", "fooba"),
        ] {
            assert_eq!(base64(text).unwrap(), bytes.as_bytes());
        }
        assert_eq!(base64("a*b"), None);
    }
}
