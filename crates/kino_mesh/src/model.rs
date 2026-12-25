use std::fmt;

use crate::file::{NO_TEXT, TEXT, count_of_row, known, read_texts};

/// A shape as it was made: faces with any number of corners, and everything that was said about
/// them. The place of something in its list is its number, and nothing here ever changes the
/// order. What is drawn is made from it, see [`Model::draw`].
///
/// Whoever fills one asks [`Model::check`] before using it. All that is refused there is what
/// has no meaning: a face without an inside, or a point that no face uses, is fine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// Where each point is, in metres.
    pub points: Vec<[f32; 3]>,
    /// How many corners each face has, 3 or more.
    pub sizes: Vec<u32>,
    /// The point at every corner, face after face, counterclockwise when seen from outside.
    pub corners: Vec<u32>,
    /// Only those edges that something is said about.
    pub edges: Vec<Edge>,
    /// Ways to lay the surface flat.
    pub uvs: Vec<Uv>,
    /// Which way the surface faces at every corner. When it is empty, [`Model::corner_normals`]
    /// makes them.
    pub normals: Vec<[f32; 3]>,
    /// Colors at the corners.
    pub colors: Vec<Colors>,
    /// Ways to sort the faces, such as by what they are made of.
    pub groups: Vec<Groups>,
    /// The ids of the parts.
    pub parts: Vec<String>,
    /// The part of each face: 0 for none, n for `parts[n - 1]`. Or nothing at all.
    pub part: Vec<u32>,
    /// Which bones move the points.
    pub bones: Bones,
    /// Other places for some of the points, such as for a smile.
    pub moved: Vec<Moved>,
    /// What a newer version wrote. It is kept and written again.
    pub others: Vec<Column>,
}

/// Something about the edge between two points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edge {
    /// The smaller number first. No edge is there twice.
    pub points: [u32; 2],
    /// How sharp it stays when the surface is made smooth, from 0 to 10, which is for good. The
    /// same scale as in OpenSubdiv.
    pub crease: f32,
    /// [`SEAM`], [`HARD`], and bits that somebody else knows.
    pub mark: u8,
}

/// The surface is cut here to lay it flat.
pub const SEAM: u8 = 1;
/// The light on the surface breaks here, although nothing is cut or sharp.
pub const HARD: u8 = 2;

/// A place on a flat picture for every corner. (0, 0) is the top left of the picture. What is
/// not between 0 and 1 is on another tile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Uv {
    /// What it is called.
    pub name: String,
    /// One for every corner.
    pub at: Vec<[f32; 2]>,
}

/// A color for every corner: red, green, blue and how much of it there is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Colors {
    /// What they are called.
    pub name: String,
    /// The space of the colors, in the same words as for pictures. Empty when nobody said it.
    pub space: String,
    /// One for every corner.
    pub at: Vec<[f32; 4]>,
}

/// One way to sort the faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    /// By what: `material`, or anything else.
    pub name: String,
    /// What the groups are called.
    pub names: Vec<String>,
    /// The group of each face: 0 for none, n for `names[n - 1]`.
    pub of: Vec<u32>,
}

/// How much each point goes with which bones. There can be any number of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bones {
    /// The names of the bones.
    pub names: Vec<String>,
    /// How many bones each point has. Or nothing at all.
    pub counts: Vec<u32>,
    /// Those of all points, one after another, as places in `names`.
    pub bone: Vec<u32>,
    /// How much, as it came. It does not have to be 1 together.
    pub weight: Vec<f32>,
}

/// How far some points are moved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moved {
    /// What it is called.
    pub name: String,
    /// The points, the smallest number first.
    pub points: Vec<u32>,
    /// How far each of them.
    pub by: Vec<[f32; 3]>,
}

/// A list that is not known here, as it stands in the file. See `file.rs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    /// What the rows are of.
    pub of: u8,
    /// What sort of values.
    pub sort: u8,
    /// How many of them in each row.
    pub wide: u16,
    /// What it says.
    pub what: String,
    /// What it is called.
    pub name: String,
    /// Something more about it.
    pub note: String,
    /// The values.
    pub bytes: Vec<u8>,
}

/// Why a shape has no meaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// The list in which it is, as it is called in a file.
    pub list: String,
    /// Where in it, counted from 0. `None` when it is about the whole list.
    pub at: Option<usize>,
    /// What is wrong.
    pub why: &'static str,
}

impl Broken {
    pub(crate) fn new(list: impl Into<String>, at: Option<usize>, why: &'static str) -> Self {
        let list = list.into();
        Self { list, at, why }
    }
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.list)?;
        if let Some(at) = self.at {
            write!(f, " {at}")?;
        }
        write!(f, ": {}", self.why)
    }
}

impl std::error::Error for Broken {}

const MANY: &str = "there are more than can be counted here";
const LONG: &str = "it is not as long as it has to be";
const NUMBER: &str = "this is no number that can be calculated with";

impl Model {
    /// The points of each face.
    pub fn faces(&self) -> impl Iterator<Item = &[u32]> {
        let mut rest = &self.corners[..];
        self.sizes.iter().map(move |size| {
            let (face, others) = rest.split_at(rest.len().min(*size as usize));
            rest = others;
            face
        })
    }

    /// How many triangles are drawn for it.
    #[must_use]
    pub fn triangles(&self) -> usize {
        let each = self
            .sizes
            .iter()
            .map(|size| size.saturating_sub(2) as usize);
        each.sum()
    }

    /// Whether everything in it has a meaning. Whatever only looks bad is fine.
    ///
    /// # Errors
    /// Says which list is wrong, and where.
    pub fn check(&self) -> Result<(), Broken> {
        let (points, corners, faces) = (self.points.len(), self.corners.len(), self.sizes.len());
        for (list, len) in [("point", points), ("corner", corners), ("size", faces)] {
            if u32::try_from(len).is_err() {
                return Err(Broken::new(list, None, MANY));
            }
        }
        numbers("point", self.points.as_flattened(), 3)?;
        let small = self.sizes.iter().position(|size| *size < 3);
        no(small, "size", "a face has at least 3 corners")?;
        let all: u64 = self.sizes.iter().map(|size| u64::from(*size)).sum();
        long("corner", all == corners as u64)?;
        below("corner", &self.corners, points, "there is no such point")?;

        let ends: Vec<[u32; 2]> = self.edges.iter().map(|edge| edge.points).collect();
        below(
            "edge",
            ends.as_flattened(),
            points,
            "there is no such point",
        )
        .map_err(|broken| Broken {
            at: broken.at.map(|at| at / 2),
            ..broken
        })?;
        let turned = ends.iter().position(|[a, b]| a >= b);
        no(turned, "edge", "the smaller number comes first")?;
        let order = in_order(points, ends.len(), |at| ends[at]);
        let twice = order.windows(2).find(|two| ends[two[0]] == ends[two[1]]);
        no(twice.map(|two| two[1]), "edge", "it is there twice")?;
        let crease = |edge: &Edge| !(0.0..=10.0).contains(&edge.crease);
        let crease = self.edges.iter().position(crease);
        no(crease, "crease", "this goes from 0 to 10")?;

        for uv in &self.uvs {
            let list = named("uv", &uv.name);
            long(&list, uv.at.len() == corners)?;
            numbers(&list, uv.at.as_flattened(), 2)?;
        }
        long("normal", [0, corners].contains(&self.normals.len()))?;
        numbers("normal", self.normals.as_flattened(), 3)?;
        for colors in &self.colors {
            let list = named("color", &colors.name);
            long(&list, colors.at.len() == corners)?;
            numbers(&list, colors.at.as_flattened(), 4)?;
        }
        for groups in &self.groups {
            let list = named("group", &groups.name);
            long(&list, groups.of.len() == faces)?;
            let names = groups.names.len().saturating_add(1);
            below(&list, &groups.of, names, "there is no such group")?;
        }
        long("part", [0, faces].contains(&self.part.len()))?;
        let names = self.parts.len().saturating_add(1);
        below("part", &self.part, names, "there is no such part")?;

        let Bones {
            names,
            counts,
            bone,
            weight,
        } = &self.bones;
        long("bone.count", [0, points].contains(&counts.len()))?;
        let all: u64 = counts.iter().map(|count| u64::from(*count)).sum();
        long("bone", all == bone.len() as u64)?;
        long("weight", weight.len() == bone.len())?;
        below("bone", bone, names.len(), "there is no such bone")?;
        numbers("weight", weight, 1)?;
        for moved in &self.moved {
            let list = named("moved.point", &moved.name);
            below(&list, &moved.points, points, "there is no such point")?;
            let before = moved.points.windows(2).position(|two| two[0] >= two[1]);
            let why = "the smallest number comes first, and none twice";
            no(before.map(|at| at + 1), &list, why)?;
            let list = named("moved.by", &moved.name);
            long(&list, moved.by.len() == moved.points.len())?;
            numbers(&list, moved.by.as_flattened(), 3)?;
        }
        self.others.iter().try_for_each(|one| self.check_other(one))
    }

    fn check_other(&self, one: &Column) -> Result<(), Broken> {
        let list = named(&format!("{:?}", one.what), &one.name);
        let whole = |why| Err(Broken::new(&*list, None, why));
        if known(&one.what).is_some() {
            return whole("this has a place of its own");
        }
        let Some(row) = count_of_row(one.sort, one.wide) else {
            return whole("nobody knows here how long it is");
        };
        let (rows, rest) = (one.bytes.len() / row, one.bytes.len() % row);
        if one.sort == TEXT && read_texts(&one.bytes).is_none() {
            return whole(NO_TEXT);
        }
        let should = match one.of {
            0 => rows,
            1 => self.points.len(),
            2 => self.sizes.len(),
            3 => self.corners.len(),
            4 => self.edges.len(),
            _ => return whole("nobody knows here what it is of"),
        };
        long(&list, rest == 0 && rows == should)
    }
}

/// What to call a list of which there can be several.
pub(crate) fn named(what: &str, name: &str) -> String {
    // A name can come from anybody, and is shown in a terminal.
    if name.is_empty() {
        what.into()
    } else {
        format!("{what} {name:?}")
    }
}

fn long(list: &str, is: bool) -> Result<(), Broken> {
    is.then_some(())
        .ok_or_else(|| Broken::new(list, None, LONG))
}

fn no(at: Option<usize>, list: &str, why: &'static str) -> Result<(), Broken> {
    at.map_or(Ok(()), |at| Err(Broken::new(list, Some(at), why)))
}

fn below(list: &str, all: &[u32], count: usize, why: &'static str) -> Result<(), Broken> {
    no(all.iter().position(|one| *one as usize >= count), list, why)
}

fn numbers(list: &str, all: &[f32], wide: usize) -> Result<(), Broken> {
    let at = all.iter().position(|x| !x.is_finite());
    no(at.map(|at| at / wide), list, NUMBER)
}

/// The numbers from 0 to `count`, those with equal ends beside each other. That takes no longer
/// for each, however many there are.
pub(crate) fn in_order(
    points: usize,
    count: usize,
    ends: impl Fn(usize) -> [u32; 2],
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count).collect();
    if count < 2 {
        return order;
    }
    for end in [1, 0] {
        let mut from = vec![0; points + 1];
        for at in &order {
            from[ends(*at)[end] as usize + 1] += 1;
        }
        for point in 1..=points {
            from[point] += from[point - 1];
        }
        let mut next = vec![0; count];
        for at in order {
            let place = &mut from[ends(at)[end] as usize];
            next[*place] = at;
            *place += 1;
        }
        order = next;
    }
    order
}
