//! A picture that is ready is kept, so that it does not have to be read again. This can be thrown
//! away at any time.

use kino_frame::{PictureKind, PictureShape};
use kino_math::color::Space;

/// Changes with the way a picture is made ready.
const FORMAT: &str = "kino-picture/1";

const KINDS: [(&str, PictureKind); 3] = [
    ("curved8", PictureKind::Curved8),
    ("flat8", PictureKind::Flat8),
    ("light16f", PictureKind::Light16f),
];

/// What a picture is once it is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// How large it is and what its numbers mean.
    pub shape: PictureShape,
    /// Whether nothing in the file says what its colors are.
    pub guessed: bool,
}

impl Found {
    /// All of it in one line. In a file that is kept, the levels come right after it.
    #[must_use]
    pub fn line(&self) -> String {
        let PictureShape { size, kind, space } = self.shape;
        let kind = KINDS.iter().find(|(_, is)| *is == kind);
        let kind = kind.map_or("", |(name, _)| name);
        let space = Space::ALL.iter().find(|(_, is)| Some(*is) == space);
        let space = space.map_or("data", |(name, _)| name);
        let guessed = if self.guessed { "guessed" } else { "said" };
        let [width, height] = size;
        format!("{FORMAT} {width} {height} {kind} {space} {guessed}\n")
    }

    /// Reads such a line. `None` when another version made it.
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let all: Vec<_> = line.trim_end().split(' ').collect();
        let [FORMAT, width, height, kind, space, guessed] = all[..] else {
            return None;
        };
        let shape = PictureShape {
            size: [width.parse().ok()?, height.parse().ok()?],
            kind: KINDS.iter().find(|(name, _)| *name == kind)?.1,
            space: match space {
                "data" => None,
                name => Some(Space::named(name)?),
            },
        };
        (!shape.size.contains(&0)).then_some(Self {
            shape,
            guessed: guessed == "guessed",
        })
    }
}

/// What a file that was kept has in it, and where the first level begins. `start` are its first
/// 200 bytes, and `size` is how many it has. `None` when it is not whole, or of another version.
#[must_use]
pub fn cached(start: &[u8], size: u64) -> Option<(Found, u64)> {
    let end = 1 + start.iter().take(200).position(|byte| *byte == b'\n')?;
    let found = Found::read(str::from_utf8(&start[..end]).ok()?)?;
    let end = end as u64;
    (size == end + found.shape.bytes() as u64).then_some((found, end))
}
