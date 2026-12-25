//! As much of the game's binary format as it takes to look into the small files of a world.

use std::io::Read as _;

use flate2::read::GzDecoder;

/// More than any such file has.
const LARGEST: u64 = 16 << 20;
/// Values within values. The game allows 512 and needs a few.
const DEEPEST: usize = 64;

/// A value.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tag {
    Number(i64),
    Angle(f32),
    Text(String),
    Numbers(Vec<i32>),
    Group(Vec<(String, Tag)>),
    /// What nobody here asks for.
    Other,
}

impl Tag {
    /// Reads a file, packed or not. `None` if it is damaged.
    pub(super) fn read(file: &[u8]) -> Option<Self> {
        let mut unpacked = Vec::new();
        let bytes = if file.starts_with(&[0x1f, 0x8b]) {
            let mut unpack = GzDecoder::new(file).take(LARGEST);
            unpack.read_to_end(&mut unpacked).ok()?;
            &unpacked
        } else {
            file
        };
        let mut reader = Reader(bytes);
        let kind = reader.byte()?;
        reader.text()?;
        reader.value(kind, 0)
    }

    /// The value at a path.
    pub(super) fn at(&self, path: &[&str]) -> Option<&Self> {
        path.iter().try_fold(self, |tag, name| {
            let (_, value) = tag.entries().iter().find(|(own, _)| own == name)?;
            Some(value)
        })
    }

    /// What a group holds.
    pub(super) fn entries(&self) -> &[(String, Self)] {
        match self {
            Self::Group(entries) => entries,
            _ => &[],
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn byte(&mut self) -> Option<u8> {
        self.array().map(|[byte]| byte)
    }

    fn text(&mut self) -> Option<String> {
        let length = u16::from_be_bytes(self.array()?);
        let text = self.take(length.into())?;
        Some(String::from_utf8_lossy(text).into_owned())
    }

    fn length(&mut self) -> Option<usize> {
        // The game takes a negative one for none.
        Some(usize::try_from(i32::from_be_bytes(self.array()?)).unwrap_or(0))
    }

    /// Passes over an array with elements of so many bytes.
    fn pass(&mut self, size: usize) -> Option<Tag> {
        let bytes = self.length()?.checked_mul(size)?;
        self.take(bytes).map(|_| Tag::Other)
    }

    fn value(&mut self, kind: u8, depth: usize) -> Option<Tag> {
        if depth > DEEPEST {
            return None;
        }
        Some(match kind {
            1 => Tag::Number(i8::from_be_bytes(self.array()?).into()),
            2 => Tag::Number(i16::from_be_bytes(self.array()?).into()),
            3 => Tag::Number(i32::from_be_bytes(self.array()?).into()),
            4 => Tag::Number(i64::from_be_bytes(self.array()?)),
            5 => Tag::Angle(f32::from_be_bytes(self.array()?)),
            6 => self.take(8).map(|_| Tag::Other)?,
            7 => self.pass(1)?,
            8 => Tag::Text(self.text()?),
            9 => {
                let kind = self.byte()?;
                let length = self.length()?;
                // An empty list has no kind.
                if kind != 0 {
                    for _ in 0..length {
                        self.value(kind, depth + 1)?;
                    }
                }
                Tag::Other
            }
            10 => {
                let mut entries = Vec::new();
                loop {
                    let kind = self.byte()?;
                    if kind == 0 {
                        break Tag::Group(entries);
                    }
                    let name = self.text()?;
                    entries.push((name, self.value(kind, depth + 1)?));
                }
            }
            11 => {
                let bytes = self.length()?.checked_mul(4)?;
                let (numbers, _) = self.take(bytes)?.as_chunks();
                Tag::Numbers(numbers.iter().map(|&one| i32::from_be_bytes(one)).collect())
            }
            12 => self.pass(8)?,
            _ => return None,
        })
    }
}

/// Writes a small file as the server does.
#[cfg(test)]
pub(super) fn write(tag: &Tag) -> Vec<u8> {
    use std::io::Write as _;

    fn text(text: &str, out: &mut Vec<u8>) {
        out.extend(u16::try_from(text.len()).unwrap().to_be_bytes());
        out.extend(text.as_bytes());
    }
    fn kind(tag: &Tag) -> u8 {
        match tag {
            Tag::Number(_) => 4,
            Tag::Angle(_) => 5,
            Tag::Text(_) => 8,
            Tag::Numbers(_) => 11,
            Tag::Group(_) => 10,
            Tag::Other => 9,
        }
    }
    fn value(tag: &Tag, out: &mut Vec<u8>) {
        match tag {
            Tag::Number(number) => out.extend(number.to_be_bytes()),
            Tag::Angle(angle) => out.extend(angle.to_be_bytes()),
            Tag::Text(own) => text(own, out),
            Tag::Numbers(numbers) => {
                out.extend(u32::try_from(numbers.len()).unwrap().to_be_bytes());
                out.extend(numbers.iter().flat_map(|number| number.to_be_bytes()));
            }
            Tag::Group(entries) => {
                for (name, tag) in entries {
                    out.push(kind(tag));
                    text(name, out);
                    value(tag, out);
                }
                out.push(0);
            }
            // A list of two bytes.
            Tag::Other => out.extend([1, 0, 0, 0, 2, 7, 7]),
        }
    }
    let mut out = vec![kind(tag), 0, 0];
    value(tag, &mut out);
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    packed.write_all(&out).unwrap();
    packed.finish().unwrap()
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Rng;

    use super::*;

    fn sample() -> Tag {
        let uuid = Tag::Numbers(vec![1, -2, 3, -4]);
        let data = vec![
            ("list".to_owned(), Tag::Other),
            ("uuid".to_owned(), uuid),
            ("seed".to_owned(), Tag::Number(-5)),
            ("yaw".to_owned(), Tag::Angle(-90.5)),
            ("name".to_owned(), Tag::Text("Arena".to_owned())),
        ];
        Tag::Group(vec![("data".to_owned(), Tag::Group(data))])
    }

    #[test]
    fn values_are_found_by_their_path() {
        let file = Tag::read(&write(&sample())).unwrap();
        assert_eq!(file, sample());
        assert_eq!(file.at(&["data", "seed"]), Some(&Tag::Number(-5)));
        assert_eq!(file.at(&["data", "nothing"]), None);
        assert_eq!(file.at(&["data", "seed", "deeper"]), None);
    }

    #[test]
    fn damaged_files_do_no_harm() {
        let packed = write(&sample());
        let mut plain = Vec::new();
        let mut unpack = GzDecoder::new(&*packed);
        unpack.read_to_end(&mut plain).unwrap();
        for end in 0..plain.len() {
            assert_eq!(Tag::read(&plain[..end]), None);
        }
        let mut random = Rng::new(5);
        for file in [packed, plain] {
            for _ in 0..2000 {
                let mut file = file.clone();
                for _ in 0..3 {
                    let at = random.below(u32::try_from(file.len()).unwrap()) as usize;
                    file[at] = random.next_u64().to_le_bytes()[0];
                }
                // Whatever it says, it ends.
                let _ = Tag::read(&file);
            }
        }
        // Lists in lists without end.
        let deep: Vec<u8> = [9, 0, 0]
            .into_iter()
            .chain([9, 0, 0, 0, 1].repeat(1000))
            .collect();
        assert_eq!(Tag::read(&deep), None);
    }
}
