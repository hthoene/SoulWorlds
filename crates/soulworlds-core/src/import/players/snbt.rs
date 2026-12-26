//! The game's own way of writing values as text, turned into its binary format.

/// Values within values. The game allows 512.
const DEEPEST: usize = 256;

/// A value as bytes: its kind and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tag {
    kind: u8,
    bytes: Vec<u8>,
}

const BYTE: u8 = 1;
const SHORT: u8 = 2;
const INT: u8 = 3;
const LONG: u8 = 4;
const FLOAT: u8 = 5;
const DOUBLE: u8 = 6;
const BYTES: u8 = 7;
const TEXT: u8 = 8;
const LIST: u8 = 9;
const GROUP: u8 = 10;
const INTS: u8 = 11;
const LONGS: u8 = 12;

/// A group that is being written.
#[derive(Clone, Debug, Default)]
pub(super) struct Writer(Vec<u8>);

impl Writer {
    pub fn put(&mut self, name: &str, tag: Tag) -> Option<()> {
        self.0.push(tag.kind);
        put_text(&mut self.0, name)?;
        self.0.extend(tag.bytes);
        Some(())
    }

    /// The group within another one.
    pub fn end(mut self) -> Tag {
        self.0.push(0);
        Tag {
            kind: GROUP,
            bytes: self.0,
        }
    }

    /// The group as a file.
    pub fn file(self) -> Vec<u8> {
        // The outermost one has an empty name.
        let mut out = vec![GROUP, 0, 0];
        out.extend(self.end().bytes);
        out
    }
}

/// A text.
pub(super) fn text(text: &str) -> Option<Tag> {
    let mut bytes = Vec::new();
    put_text(&mut bytes, text)?;
    Some(Tag { kind: TEXT, bytes })
}

/// A whole number.
pub(super) fn whole(number: i32) -> Tag {
    Tag {
        kind: INT,
        bytes: number.to_be_bytes().into(),
    }
}

/// As Java writes them: signs beyond 16 bits as two, and no zero byte.
fn put_text(out: &mut Vec<u8>, text: &str) -> Option<()> {
    let mut bytes = Vec::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '\0' => bytes.extend([0xc0, 0x80]),
            '\u{10000}'.. => {
                for half in sign.encode_utf16(&mut [0; 2]) {
                    let [high, low] = half.to_be_bytes();
                    bytes.extend([
                        0xe0 | high >> 4,
                        0x80 | (high & 0xf) << 2 | low >> 6,
                        0x80 | low & 0x3f,
                    ]);
                }
            }
            _ => bytes.extend(sign.encode_utf8(&mut [0; 4]).bytes()),
        }
    }
    out.extend(u16::try_from(bytes.len()).ok()?.to_be_bytes());
    out.extend(bytes);
    Some(())
}

/// Reads a value. `None` if it is damaged.
pub(super) fn read(text: &str) -> Option<Tag> {
    let mut reader = Reader(text);
    let tag = reader.value(0)?;
    reader.0.trim_start().is_empty().then_some(tag)
}

struct Reader<'a>(&'a str);

impl Reader<'_> {
    /// Passes over a sign if it comes next.
    fn takes(&mut self, sign: char) -> bool {
        self.0 = self.0.trim_start();
        let rest = self.0.strip_prefix(sign);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    /// Whether another value comes in a list that ends with a sign.
    fn has_more(&mut self, end: char, is_first: &mut bool) -> Option<bool> {
        if self.takes(end) {
            return Some(false);
        }
        if !std::mem::take(is_first) && !self.takes(',') {
            return None;
        }
        // One comma too much at the end does no harm.
        Some(!self.takes(end))
    }

    fn value(&mut self, depth: usize) -> Option<Tag> {
        if depth > DEEPEST {
            return None;
        }
        if self.takes('{') {
            return self.group(depth);
        }
        if self.takes('[') {
            return self.list(depth);
        }
        match self.0.chars().next()? {
            '"' | '\'' => text(&self.quoted()?),
            _ => plain(self.word()?),
        }
    }

    fn group(&mut self, depth: usize) -> Option<Tag> {
        let mut out = Writer::default();
        let mut is_first = true;
        while self.has_more('}', &mut is_first)? {
            self.0 = self.0.trim_start();
            let name = if self.0.starts_with(['"', '\'']) {
                self.quoted()?
            } else {
                self.word()?.to_owned()
            };
            if !self.takes(':') {
                return None;
            }
            out.put(&name, self.value(depth + 1)?)?;
        }
        Some(out.end())
    }

    fn list(&mut self, depth: usize) -> Option<Tag> {
        for (start, kind, own) in [("B;", BYTES, BYTE), ("I;", INTS, INT), ("L;", LONGS, LONG)] {
            if let Some(rest) = self.0.trim_start().strip_prefix(start) {
                self.0 = rest;
                return self.numbers(kind, own);
            }
        }
        let mut all = Vec::new();
        let mut is_first = true;
        while self.has_more(']', &mut is_first)? {
            all.push(self.value(depth + 1)?);
        }
        let kind = all.first().map_or(0, |first| first.kind);
        let is_mixed = all.iter().any(|one| one.kind != kind);
        let mut bytes = vec![if is_mixed { GROUP } else { kind }];
        bytes.extend(i32::try_from(all.len()).ok()?.to_be_bytes());
        for one in all {
            // Those of several kinds stand in a group each, under no name.
            if is_mixed && one.kind != GROUP {
                let mut own = Writer::default();
                own.put("", one)?;
                bytes.extend(own.end().bytes);
            } else {
                bytes.extend(one.bytes);
            }
        }
        Some(Tag { kind: LIST, bytes })
    }

    fn numbers(&mut self, kind: u8, own: u8) -> Option<Tag> {
        let mut all = Vec::new();
        let (mut count, mut is_first) = (0i32, true);
        while self.has_more(']', &mut is_first)? {
            self.0 = self.0.trim_start();
            let word = self.word()?.trim_end_matches(['b', 'B', 'l', 'L']);
            let number: i64 = match word {
                "true" => 1,
                "false" => 0,
                word => word.parse().ok()?,
            };
            match own {
                BYTE => all.extend(i8::try_from(number).ok()?.to_be_bytes()),
                INT => all.extend(i32::try_from(number).ok()?.to_be_bytes()),
                _ => all.extend(number.to_be_bytes()),
            }
            count = count.checked_add(1)?;
        }
        let mut bytes = count.to_be_bytes().to_vec();
        bytes.extend(all);
        Some(Tag { kind, bytes })
    }

    /// Everything up to the next sign that means something.
    fn word(&mut self) -> Option<&str> {
        let is_end = |sign: char| sign.is_whitespace() || ",:{}[]\"'".contains(sign);
        let (word, rest) = self.0.split_at(self.0.find(is_end).unwrap_or(self.0.len()));
        self.0 = rest;
        (!word.is_empty()).then_some(word)
    }

    fn quoted(&mut self) -> Option<String> {
        let mut signs = self.0.chars();
        let end = signs.next()?;
        // Signs beyond 16 bits can stand there as two.
        let mut out: Vec<u16> = Vec::new();
        loop {
            let mut sign = signs.next()?;
            if sign == end {
                break;
            }
            if sign == '\\' {
                let digits = match signs.next()? {
                    'x' => 2,
                    'u' => 4,
                    'U' => 8,
                    letter => {
                        sign = match letter {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            'b' => '\u{8}',
                            'f' => '\u{c}',
                            's' => ' ',
                            other => other,
                        };
                        0
                    }
                };
                if digits > 0 {
                    let digits = signs.as_str().get(..digits)?;
                    let number = u32::from_str_radix(digits, 16).ok()?;
                    signs = signs.as_str()[digits.len()..].chars();
                    if let Ok(half) = u16::try_from(number) {
                        out.push(half);
                        continue;
                    }
                    sign = char::from_u32(number)?;
                }
            }
            out.extend(sign.encode_utf16(&mut [0; 2]).iter());
        }
        self.0 = signs.as_str();
        String::from_utf16(&out).ok()
    }
}

/// A word without quotes: a number, a switch, or a text.
fn plain(word: &str) -> Option<Tag> {
    let tag = |kind, bytes: &[u8]| {
        Some(Tag {
            kind,
            bytes: bytes.into(),
        })
    };
    match word {
        "true" => return tag(BYTE, &[1]),
        "false" => return tag(BYTE, &[0]),
        _ => {}
    }
    let is_number = word.starts_with(|sign: char| sign.is_ascii_digit() || "+-.".contains(sign));
    let bare = word.get(..word.len() - 1).filter(|_| is_number);
    if let Some(bare) = bare {
        let found = match word.as_bytes()[word.len() - 1].to_ascii_lowercase() {
            b'b' => bare
                .parse()
                .ok()
                .and_then(|one: i8| tag(BYTE, &one.to_be_bytes())),
            b's' => bare
                .parse()
                .ok()
                .and_then(|one: i16| tag(SHORT, &one.to_be_bytes())),
            b'l' => bare
                .parse()
                .ok()
                .and_then(|one: i64| tag(LONG, &one.to_be_bytes())),
            b'f' => bare
                .parse()
                .ok()
                .and_then(|one: f32| tag(FLOAT, &one.to_be_bytes())),
            b'd' => bare
                .parse()
                .ok()
                .and_then(|one: f64| tag(DOUBLE, &one.to_be_bytes())),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        if let Ok(number) = word.parse::<i32>() {
            return Some(whole(number));
        }
        // Without a point it would be a whole number that is too large, which is a text.
        if word.contains(['.', 'e', 'E'])
            && let Ok(number) = word.parse::<f64>()
        {
            return tag(DOUBLE, &number.to_be_bytes());
        }
    }
    text(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> (u8, Vec<u8>) {
        let tag = read(text).unwrap_or_else(|| panic!("{text}"));
        (tag.kind, tag.bytes)
    }

    #[test]
    fn values_become_what_the_game_would_write() {
        assert_eq!(bytes("5b"), (BYTE, vec![5]));
        assert_eq!(bytes("true"), (BYTE, vec![1]));
        assert_eq!(bytes("-2s"), (SHORT, vec![0xff, 0xfe]));
        assert_eq!(bytes(" 7 "), (INT, vec![0, 0, 0, 7]));
        assert_eq!(bytes("1.5f"), (FLOAT, 1.5f32.to_be_bytes().into()));
        assert_eq!(bytes("1.5"), (DOUBLE, 1.5f64.to_be_bytes().into()));
        assert_eq!(bytes("9L"), (LONG, 9i64.to_be_bytes().into()));
        assert_eq!(bytes("oak_log"), (TEXT, b"\0\x07oak_log".into()));
        assert_eq!(bytes(r#""a\"b""#), (TEXT, b"\0\x03a\"b".into()));
        assert_eq!(bytes(r"'\u0041\x42'"), (TEXT, b"\0\x02AB".into()));
        assert_eq!(
            bytes("[I;1,2]"),
            (INTS, [0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2].into())
        );
        assert_eq!(bytes("[]"), (LIST, vec![0, 0, 0, 0, 0]));
        assert_eq!(bytes("[1b,2b]"), (LIST, vec![BYTE, 0, 0, 0, 2, 1, 2]));
        // Two kinds in one list.
        let mixed = vec![
            GROUP, 0, 0, 0, 2, BYTE, 0, 0, 1, 0, TEXT, 0, 0, 0, 1, b'a', 0,
        ];
        assert_eq!(bytes("[1b,a]"), (LIST, mixed));
        let group = b"\x01\0\x01a\x01\x08\0\x0dminecraft:big\0\x01x\0".to_vec();
        assert_eq!(bytes("{a:1b,\"minecraft:big\":\"x\"}"), (GROUP, group));
        // A face takes two halves with three bytes each.
        assert_eq!(bytes("'😀'").1.len(), 8);
        assert_eq!(bytes(r"'\ud83d\ude00'"), bytes("'😀'"));
    }

    #[test]
    fn damaged_ones_are_refused() {
        let deep = "[".repeat(5000);
        for text in [
            "", "{", "{a", "{a:}", "[1", "[1 2]", "'a", "5b 6", "[I;a]", r"'\u12'", &deep,
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }
}
