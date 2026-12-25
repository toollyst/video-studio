//! Data too big for a text, such as the points of a model. It is in pieces, each a file of its
//! own, and the record only says which ones. So a change of one of them is as small as its name.

use std::fmt;

use crate::change::{Change, Place, wrong};
use crate::field::{Field, Notes, Plain, record};
use crate::files::Project;
use crate::id::DataId;
use crate::json::{Is, Json, Problem};
use crate::records::empty;

record! {
    /// `parts`, one after another, are all of it. So many bytes as `item` says belong together,
    /// like a point, and are never in two parts. After every `word` bytes comes something of the
    /// same kind, which only helps to write it down shorter. `space` is the one of the colors in
    /// it, and `import` is how it was brought in.
    Data {
        id: DataId, name: String = String::new(), mime: String = String::new(), item: u32 = 1,
        word: u32 = 1, parts: Vec<Piece> = vec![], space: String = String::new() => asleep,
        import: Json = empty() => asleep,
    }
    /// The hash of its file, how many bytes that has, and how many come out of it.
    Piece { hash: Hash, bytes: u32, full: u32, }
    /// What stands at `index` before and after. Only at the end there can be nothing.
    Swap { index: i64, from: Option<Piece> = None, to: Option<Piece> = None, }
}

/// The SHA-256 of a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hash(pub [u8; 32]);

impl Hash {
    /// `None` when these are not 64 digits as an asset has them in its name.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        };
        let (two, rest) = text.as_bytes().as_chunks::<2>();
        let all = two.iter().map(|[a, b]| Some(digit(*a)? << 4 | digit(*b)?));
        let all: Vec<u8> = all.collect::<Option<_>>()?;
        Some(Self(all.try_into().ok().filter(|_| rest.is_empty())?))
    }

    /// Where the file of a piece is.
    #[must_use]
    pub fn path(&self) -> String {
        format!("assets/{:02x}/{self}.part", self.0[0])
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl Field for Hash {
    fn read(&mut self, json: Json, _: &mut Notes) -> Result<(), Problem> {
        let hash = json.is.text().and_then(Self::parse);
        *self = hash.ok_or_else(|| Problem::new(json.line, "should be a SHA-256 of 64 digits"))?;
        Ok(())
    }
    fn write(&self) -> Json {
        Is::Text(self.to_string()).into()
    }
    #[cfg(test)]
    fn shape(_: &mut crate::shape::Shapes) -> String {
        "SHA-256".into()
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        self.0 = std::array::from_fn(|_| random.next() as u8);
    }
}

impl Swap {
    /// Short, as it stands in a journal: `[3, ["9f86…", 181204, 262140], null]`.
    pub(crate) fn write_short(&self) -> Json {
        let piece = |piece: &Option<Piece>| match piece {
            Some(is) if is.unknown.is_empty() => {
                Is::List(vec![is.hash.write(), is.bytes.write(), is.full.write()]).into()
            }
            piece => piece.write(),
        };
        let all = vec![self.index.write(), piece(&self.from), piece(&self.to)];
        Is::List(all).into()
    }

    pub(crate) fn read_short(json: Json) -> Option<Self> {
        let piece = |json: Json| match &json.is {
            Is::Nothing => Some(None),
            Is::List(all) => {
                let [hash, bytes, full] = &all[..] else {
                    return None;
                };
                Some(Some(Piece {
                    hash: Hash::parse(hash.is.text()?)?,
                    bytes: Plain::of(&bytes.is)?,
                    full: Plain::of(&full.is)?,
                    ..Piece::default()
                }))
            }
            _ => json.to().ok().map(Some),
        };
        let Is::List(all) = json.is else { return None };
        let [index, from, to]: [Json; 3] = all.try_into().ok()?;
        Some(Self {
            index: Plain::of(&index.is)?,
            from: piece(from)?,
            to: piece(to)?,
            ..Self::default()
        })
    }
}

impl Project {
    /// Swaps pieces of data one after another. Gives the change that undoes it, and whether
    /// anything is different now.
    ///
    /// # Errors
    /// When there is something else than a swap says. Then nothing has changed.
    pub(crate) fn swap(&mut self, at: Place, swaps: &[Swap]) -> Result<(Change, bool), Problem> {
        let data = match at {
            Place::Data(id) => self.data.get_mut(&id),
            _ => None,
        };
        let parts = &mut data
            .ok_or_else(|| wrong(format!("there is no data {}", at.what())))?
            .parts;
        let before = parts.clone();
        for swap in swaps {
            if let Err(why) = put(parts, swap) {
                *parts = before;
                return Err(why);
            }
        }
        let differs = *parts != before;
        let back = swaps.iter().rev().map(|swap| Swap {
            from: swap.to.clone(),
            to: swap.from.clone(),
            ..swap.clone()
        });
        let swaps = back.collect();
        Ok((Change::Parts { at, swaps }, differs))
    }
}

fn put(parts: &mut Vec<Piece>, swap: &Swap) -> Result<(), Problem> {
    let (len, index) = (parts.len(), swap.index);
    let at = usize::try_from(index).unwrap_or(usize::MAX);
    if parts.get(at) != swap.from.as_ref() {
        let is = parts.get(at);
        let is = is.map_or("nothing".into(), |is| format!("the piece {}", is.hash));
        return Err(wrong(format!("something else is at {index} now: {is}")));
    }
    match (&swap.from, &swap.to) {
        (Some(_), Some(to)) => parts[at] = to.clone(),
        (None, Some(to)) if at == len => parts.push(to.clone()),
        (Some(_), None) if at + 1 == len => _ = parts.pop(),
        _ => {
            let why = "pieces come and go only at the end, and there are";
            return Err(wrong(format!("{why} {len}, so not at {index}")));
        }
    }
    Ok(())
}

impl Change {
    /// Tells of every piece of data in it: those that were there before, and those after it.
    pub fn pieces(&self, to: &mut dyn FnMut(&Piece)) {
        fn find(json: &Json, to: &mut dyn FnMut(&Piece)) {
            match &json.is {
                Is::List(all) => all.iter().for_each(|one| find(one, to)),
                Is::Object(_) if json.get("hash").is_some() => {
                    json.clone().to().iter().for_each(to);
                }
                Is::Object(all) => all.iter().for_each(|(_, one)| find(one, to)),
                _ => {}
            }
        }
        match self {
            Self::Parts { swaps, .. } => {
                let both = swaps.iter().flat_map(|swap| [&swap.from, &swap.to]);
                both.flatten().for_each(to);
            }
            Self::Create { at, is } | Self::Insert { at, is, .. } if at.is_data() => find(is, to),
            Self::Set {
                at, to: Some(is), ..
            } if at.is_data() => find(is, to),
            _ => {}
        }
    }
}

impl Place {
    fn is_data(self) -> bool {
        matches!(self, Self::Data(_))
    }
}
