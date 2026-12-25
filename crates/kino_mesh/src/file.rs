//! A shape as a file, `.kinomesh`. All numbers have their smallest byte first, and everything is
//! filled up with zeros to a multiple of 4 bytes.
//!
//! ```text
//! "kinomesh"  u32 version  u32 bytes until the first list begins  u32 how many lists
//! for each:   u8 of  u8 sort  u16 wide  u32 0  u64 rows  what  name  note
//! then the values of each list, in the same order and with nothing in between
//! ```
//!
//! `what`, `name` and `note` are texts: a u32 with their length, and UTF-8. `of` says what the
//! rows are of: 1 points, 2 faces, 3 corners, 4 the edges that are written, and 0 something else.
//! `sort` is 1 for u8, 2 for u32, 3 for f32, and 4 for texts one after another, of which `rows`
//! counts the bytes. In a row are `wide` values.
//!
//! A new list needs no new version and comes at the end: who does not know it keeps it. A new
//! version is for when one of these means something else, and for another `of` or `sort`. The
//! head says nothing about the values, such as how large the shape is, so that it stays the same
//! when a point moves.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use crate::model::{Broken, Colors, Column, Edge, Groups, Model, Moved, Uv, named};

const MAGIC: &[u8; 8] = b"kinomesh";
const VERSION: u32 = 1;
/// The bytes before the first list is described, and the fewest that describe one.
const BEGIN: usize = 20;
const LEAST: usize = 28;
/// About as many bytes are in a piece.
const PIECE: usize = 256 << 10;

const BYTE: u8 = 1;
const WHOLE: u8 = 2;
const REAL: u8 = 3;
pub(crate) const TEXT: u8 = 4;

/// The `of`, `sort` and `wide` of a list that has a place in [`Model`].
pub(crate) fn known(what: &str) -> Option<(u8, u8, u16)> {
    Some(match what {
        "point" => (1, REAL, 3),
        "size" => (2, WHOLE, 1),
        "corner" => (3, WHOLE, 1),
        "edge" => (4, WHOLE, 2),
        "crease" => (4, REAL, 1),
        "mark" => (4, BYTE, 1),
        "normal" => (3, REAL, 3),
        "uv" => (3, REAL, 2),
        "color" => (3, REAL, 4),
        "group.names" | "part.names" | "bone.names" => (0, TEXT, 1),
        "group" | "part" => (2, WHOLE, 1),
        "bone.count" => (1, WHOLE, 1),
        "bone" | "moved.point" => (0, WHOLE, 1),
        "weight" => (0, REAL, 1),
        "moved.by" => (0, REAL, 3),
        _ => return None,
    })
}

/// The bytes of a row. `None` when nobody knows them here.
pub(crate) fn count_of_row(sort: u8, wide: u16) -> Option<usize> {
    let one = match sort {
        BYTE => 1,
        TEXT if wide == 1 => 1,
        WHOLE | REAL => 4,
        _ => return None,
    };
    (wide > 0).then(|| one * usize::from(wide))
}

/// Why there is no shape in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// It has no meaning.
    Broken(Broken),
    /// A newer version wrote it, with this number.
    Newer(u32),
}

impl From<Broken> for Unreadable {
    fn from(broken: Broken) -> Self {
        Self::Broken(broken)
    }
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Broken(broken) => broken.fmt(f),
            Self::Newer(version) => {
                write!(
                    f,
                    "a newer version wrote it: {version}, and here it is {VERSION}"
                )
            }
        }
    }
}

impl std::error::Error for Unreadable {}

enum Values<'a> {
    Bytes(Cow<'a, [u8]>),
    Whole(Cow<'a, [u32]>),
    Real(Cow<'a, [f32]>),
}

/// The head that is being written, and what comes after it.
#[derive(Default)]
struct Writer<'a> {
    count: u32,
    head: Vec<u8>,
    values: Vec<Values<'a>>,
}

impl<'a> Writer<'a> {
    fn put(&mut self, what: &str, [name, note]: [&str; 2], values: Values<'a>) {
        let Some((of, sort, wide)) = known(what) else {
            return;
        };
        self.describe([of, sort], wide, [what, name, note], values);
    }

    fn describe(&mut self, kind: [u8; 2], wide: u16, texts: [&str; 3], values: Values<'a>) {
        let count = match &values {
            Values::Bytes(all) => all.len(),
            Values::Whole(all) => all.len() * 4,
            Values::Real(all) => all.len() * 4,
        };
        let rows = count / count_of_row(kind[1], wide).unwrap_or(1);
        self.count += 1;
        self.head.extend(kind);
        self.head.extend(wide.to_le_bytes());
        self.head.extend(0_u32.to_le_bytes());
        self.head.extend((rows as u64).to_le_bytes());
        for text in texts {
            put_text(&mut self.head, text);
            fill(&mut self.head);
        }
        self.values.push(values);
    }

    /// The same, but not when there is nothing in it.
    fn some(&mut self, what: &str, values: Values<'a>) {
        let empty = match &values {
            Values::Bytes(all) => all.is_empty(),
            Values::Whole(all) => all.is_empty(),
            Values::Real(all) => all.is_empty(),
        };
        if !empty {
            self.put(what, [""; 2], values);
        }
    }

    fn end(self) -> Vec<u8> {
        let values = self.values.iter().map(|values| match values {
            Values::Bytes(all) => all.len().next_multiple_of(4),
            Values::Whole(all) => all.len() * 4,
            Values::Real(all) => all.len() * 4,
        });
        let begin = BEGIN + self.head.len();
        let mut to = Vec::with_capacity(begin + values.sum::<usize>());
        to.extend(MAGIC);
        to.extend(VERSION.to_le_bytes());
        to.extend((begin as u32).to_le_bytes());
        to.extend(self.count.to_le_bytes());
        to.extend(self.head);
        for values in self.values {
            match values {
                Values::Bytes(all) => to.extend(&*all),
                Values::Whole(all) => to.extend(all.iter().flat_map(|x| x.to_le_bytes())),
                Values::Real(all) => to.extend(all.iter().flat_map(|x| x.to_le_bytes())),
            }
            fill(&mut to);
        }
        to
    }
}

fn put_text(to: &mut Vec<u8>, text: &str) {
    to.extend((text.len() as u32).to_le_bytes());
    to.extend(text.as_bytes());
}

fn fill(to: &mut Vec<u8>) {
    to.resize(to.len().next_multiple_of(4), 0);
}

fn whole(all: &[u32]) -> Values<'_> {
    Values::Whole(all.into())
}

fn real(all: &[f32]) -> Values<'_> {
    Values::Real(all.into())
}

fn texts(all: &[String]) -> Values<'static> {
    let mut to = Vec::new();
    all.iter().for_each(|text| put_text(&mut to, text));
    Values::Bytes(to.into())
}

impl Model {
    /// The file. The same shape always gives the same bytes.
    ///
    /// # Errors
    /// When [`Model::check`] has something against it.
    pub fn write(&self) -> Result<Vec<u8>, Broken> {
        self.check()?;
        let mut to = Writer::default();
        to.some("point", real(self.points.as_flattened()));
        to.some("size", whole(&self.sizes));
        to.some("corner", whole(&self.corners));
        let ends = self.edges.iter().flat_map(|edge| edge.points);
        to.some("edge", Values::Whole(ends.collect()));
        let creases = self.edges.iter().map(|edge| edge.crease);
        to.some("crease", Values::Real(creases.collect()));
        let marks = self.edges.iter().map(|edge| edge.mark);
        to.some("mark", Values::Bytes(marks.collect()));
        to.some("normal", real(self.normals.as_flattened()));
        for uv in &self.uvs {
            to.put("uv", [&uv.name, ""], real(uv.at.as_flattened()));
        }
        for is in &self.colors {
            to.put("color", [&is.name, &is.space], real(is.at.as_flattened()));
        }
        for groups in &self.groups {
            to.put("group.names", [&groups.name, ""], texts(&groups.names));
            to.put("group", [&groups.name, ""], whole(&groups.of));
        }
        to.some("part.names", texts(&self.parts));
        to.some("part", whole(&self.part));
        to.some("bone.names", texts(&self.bones.names));
        to.some("bone.count", whole(&self.bones.counts));
        to.some("bone", whole(&self.bones.bone));
        to.some("weight", real(&self.bones.weight));
        for moved in &self.moved {
            to.put("moved.point", [&moved.name, ""], whole(&moved.points));
            to.put("moved.by", [&moved.name, ""], real(moved.by.as_flattened()));
        }
        for one in &self.others {
            let texts = [&*one.what, &one.name, &one.note];
            let values = Values::Bytes((&one.bytes).into());
            to.describe([one.of, one.sort], one.wide, texts, values);
        }
        if BEGIN + to.head.len() > u32::MAX as usize {
            return Err(broken("the names in it are too long"));
        }
        Ok(to.end())
    }

    /// Reads a file. Never makes room for more than there is in it.
    ///
    /// # Errors
    /// When it is broken, or a newer version wrote it.
    pub fn read(file: &[u8]) -> Result<Self, Unreadable> {
        let (lists, mut rest) = lists(file)?;
        let mut model = Self::default();
        let (mut creases, mut marks) = (Vec::new(), Vec::new());
        let mut seen: Vec<&str> = Vec::new();
        for list in lists {
            let (bytes, after) = rest.split_at(list.bytes);
            rest = after;
            let (bytes, filled) = bytes.split_at(list.used);
            let of = || named(&format!("{:?}", list.what), list.name);
            let fail = |why| Unreadable::from(Broken::new(of(), None, why));
            if filled.iter().any(|byte| *byte != 0) {
                return Err(fail("something is where nothing should be"));
            }
            let List { what, name, .. } = list;
            let Some(kind) = known(what) else {
                model.others.push(Column {
                    of: list.of,
                    sort: list.sort,
                    wide: list.wide,
                    what: what.into(),
                    name: name.into(),
                    note: list.note.into(),
                    bytes: bytes.into(),
                });
                continue;
            };
            if kind != (list.of, list.sort, list.wide) {
                return Err(fail("its values are of another sort than they should be"));
            }
            let several = matches!(
                what,
                "uv" | "color" | "group" | "group.names" | "moved.point" | "moved.by"
            );
            if !several {
                if seen.contains(&what) || !name.is_empty() {
                    return Err(fail("there can be only one of it, without a name"));
                }
                seen.push(what);
            }
            if !list.note.is_empty() && what != "color" {
                return Err(fail("nobody knows here what its note means"));
            }
            let texts = || read_texts(bytes).ok_or_else(|| fail(NO_TEXT));
            match what {
                "point" => model.points = reals(bytes),
                "size" => model.sizes = wholes(bytes),
                "corner" => model.corners = wholes(bytes),
                "edge" => {
                    let ends = bytes.as_chunks::<8>().0.iter().map(|two| {
                        let [a, b, c, d, e, f, g, h] = *two;
                        [[a, b, c, d], [e, f, g, h]].map(u32::from_le_bytes)
                    });
                    let edges = ends.map(|points| Edge {
                        points,
                        ..Edge::default()
                    });
                    model.edges = edges.collect();
                }
                "crease" => creases = reals::<1>(bytes),
                "mark" => marks = bytes.to_vec(),
                "normal" => model.normals = reals(bytes),
                "uv" => model.uvs.push(Uv {
                    name: name.into(),
                    at: reals(bytes),
                }),
                "color" => model.colors.push(Colors {
                    name: name.into(),
                    space: list.note.into(),
                    at: reals(bytes),
                }),
                "group.names" => {
                    seen.push("groups");
                    model.groups.push(Groups {
                        name: name.into(),
                        names: texts()?,
                        of: Vec::new(),
                    });
                }
                "group" => match (seen.pop_if(|is| *is == "groups"), model.groups.last_mut()) {
                    (Some(_), Some(last)) if last.name == name => last.of = wholes(bytes),
                    _ => return Err(fail("the names of its groups come right before it")),
                },
                "part.names" => model.parts = texts()?,
                "part" => model.part = wholes(bytes),
                "bone.names" => model.bones.names = texts()?,
                "bone.count" => model.bones.counts = wholes(bytes),
                "bone" => model.bones.bone = wholes(bytes),
                "weight" => model.bones.weight = reals::<1>(bytes).into_flattened(),
                "moved.point" => {
                    seen.push("moves");
                    model.moved.push(Moved {
                        name: name.into(),
                        points: wholes(bytes),
                        by: Vec::new(),
                    });
                }
                _ => match (seen.pop_if(|is| *is == "moves"), model.moved.last_mut()) {
                    (Some(_), Some(last)) if last.name == name => last.by = reals(bytes),
                    _ => return Err(fail("its points come right before it")),
                },
            }
        }
        if let Some(alone) = seen.iter().find(|is| matches!(**is, "groups" | "moves")) {
            return Err(Broken::new(*alone, None, "one of them is not complete").into());
        }
        if creases.len() != model.edges.len() || marks.len() != model.edges.len() {
            let why = "there is not one crease and one mark for each";
            return Err(Broken::new("edge", None, why).into());
        }
        for (edge, ([crease], mark)) in model.edges.iter_mut().zip(creases.into_iter().zip(marks)) {
            (edge.crease, edge.mark) = (crease, mark);
        }
        model.check()?;
        Ok(model)
    }
}

/// Where to cut a file into pieces, so that no row is torn apart. What is changed in place
/// changes only the pieces it is in, because no list moves the pieces of the others: a long one
/// begins with a piece of its own, and short ones are together in one.
///
/// # Errors
/// When this is no file of a shape.
pub fn pieces(file: &[u8]) -> Result<Vec<Range<usize>>, Unreadable> {
    let (lists, values) = lists(file)?;
    let mut at = file.len() - values.len();
    let (mut all, mut from) = (Vec::new(), at);
    all.push(0..at);
    for list in lists {
        let end = at + list.bytes;
        if end - from > PIECE {
            all.push(from..at);
            from = at;
        }
        if list.bytes > PIECE {
            // Bytes only come to an even end after four rows.
            let row = list.row * if list.row.is_multiple_of(4) { 1 } else { 4 };
            let step = row * (PIECE / row).max(1);
            all.extend(
                (at..end)
                    .step_by(step)
                    .map(|from| from..end.min(from + step)),
            );
            from = end;
        }
        at = end;
    }
    all.push(from..at);
    all.retain(|piece| !piece.is_empty());
    Ok(all)
}

/// What the head says about a list.
struct List<'a> {
    of: u8,
    sort: u8,
    wide: u16,
    what: &'a str,
    name: &'a str,
    note: &'a str,
    row: usize,
    /// The bytes of its values, and with the zeros after them.
    used: usize,
    bytes: usize,
}

pub(crate) const NO_TEXT: &str = "this is no text";

fn broken(why: &'static str) -> Broken {
    Broken::new("the file", None, why)
}

/// All lists, and the bytes with their values, which are exactly as long as the head says.
fn lists(file: &[u8]) -> Result<(Vec<List<'_>>, &[u8]), Unreadable> {
    let short = || broken("it ends too early");
    let mut head = Reader(file);
    if head.take(8) != Some(MAGIC) {
        return Err(broken("this is no shape").into());
    }
    let version = head.whole().ok_or_else(short)?;
    if version > VERSION {
        return Err(Unreadable::Newer(version));
    }
    if version == 0 {
        return Err(broken("there is no version 0").into());
    }
    let begin = head.whole().ok_or_else(short)? as usize;
    let count = head.whole().ok_or_else(short)? as usize;
    let (known, mut values) = file.split_at_checked(begin).ok_or_else(short)?;
    let mut head = Reader(known.get(BEGIN..).ok_or_else(short)?);
    if count > head.0.len() / LEAST {
        return Err(short().into());
    }
    let mut lists = Vec::with_capacity(count);
    let all = values;
    for at in 0..count {
        let wrong = |why| Broken::new("list", Some(at), why);
        let list = head.list();
        let (list, rows) = list.ok_or_else(|| wrong("it cannot be read"))?;
        let row = count_of_row(list.sort, list.wide);
        let row = row.ok_or_else(|| wrong("nobody knows here how long it is"))?;
        let used = usize::try_from(rows).ok();
        let used = used.and_then(|rows| rows.checked_mul(row));
        let bytes = used.and_then(|used| used.checked_next_multiple_of(4));
        let after = bytes.and_then(|bytes| values.get(bytes..));
        let (Some(used), Some(after)) = (used, after) else {
            return Err(wrong("the file is too short for it").into());
        };
        let bytes = values.len() - after.len();
        values = after;
        lists.push(List {
            row,
            used,
            bytes,
            ..list
        });
    }
    if !head.0.is_empty() || !values.is_empty() {
        return Err(broken("there is more in it than it says").into());
    }
    Ok((lists, all))
}

/// What is left of some bytes. Everything is `None` when there are not enough.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn whole(&mut self) -> Option<u32> {
        let bytes = self.take(4)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    }

    fn text(&mut self) -> Option<&'a str> {
        let count = self.whole()? as usize;
        str::from_utf8(self.take(count)?).ok()
    }

    /// A list and how many rows it has. How long it is comes later.
    fn list(&mut self) -> Option<(List<'a>, u64)> {
        let [of, sort, a, b] = *self.take(4)?.first_chunk()?;
        if self.whole()? != 0 {
            return None;
        }
        let rows = u64::from_le_bytes(self.take(8)?.try_into().ok()?);
        let mut texts = [""; 3];
        for text in &mut texts {
            *text = self.text()?;
            let filled = self.take(text.len().wrapping_neg() % 4)?;
            if filled.iter().any(|byte| *byte != 0) {
                return None;
            }
        }
        let [what, name, note] = texts;
        let list = List {
            of,
            sort,
            wide: u16::from_le_bytes([a, b]),
            what,
            name,
            note,
            row: 0,
            used: 0,
            bytes: 0,
        };
        Some((list, rows))
    }
}

pub(crate) fn read_texts(bytes: &[u8]) -> Option<Vec<String>> {
    let (mut all, mut rest) = (Vec::new(), Reader(bytes));
    while !rest.0.is_empty() {
        all.push(rest.text()?.into());
    }
    Some(all)
}

fn wholes(bytes: &[u8]) -> Vec<u32> {
    let all = bytes.as_chunks::<4>().0.iter();
    all.map(|bytes| u32::from_le_bytes(*bytes)).collect()
}

fn reals<const N: usize>(bytes: &[u8]) -> Vec<[f32; N]> {
    let (all, _) = bytes.as_chunks::<4>();
    let (rows, _) = all.as_chunks::<N>();
    let rows = rows.iter().map(|row| row.map(f32::from_le_bytes));
    rows.collect()
}
