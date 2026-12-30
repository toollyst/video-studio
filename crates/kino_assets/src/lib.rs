//! The pictures that come with a project: what they are called, what their colors mean, and all
//! their sizes as a graphics card wants them.
//!
//! The same file always gives the same bytes, on every system. Nothing here touches a disk or a
//! graphics card.

mod cache;
mod levels;
mod sky;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod sky_tests;
mod space;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests;

pub use cache::{Found, Sun, cached};
use kino_frame::{PictureKind, PictureShape};
use kino_math::color::Space;
pub use kino_media::{AboutPicture, NoPicture, PictureFormat};
use kino_media::{about_picture, read_picture, upright};
pub use levels::Levels;
use sha2::{Digest, Sha256};
pub use space::said;

/// What is known of a file that somebody brings along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    /// The SHA-256 of all its bytes, which is what a project calls it.
    pub hash: String,
    /// What stands in front of its points.
    pub about: AboutPicture,
    /// What its colors are, and whether that is only guessed.
    pub space: (Space, bool),
}

impl Asset {
    /// Reads only what stands in front of the points.
    ///
    /// # Errors
    /// When it is no picture that can be used.
    pub fn of(bytes: &[u8]) -> Result<Self, NoPicture> {
        let about = about_picture(bytes)?;
        let hash = Sha256::digest(bytes);
        Ok(Self {
            hash: hash.iter().map(|byte| format!("{byte:02x}")).collect(),
            space: said(&about.marks),
            about,
        })
    }

    /// Where it is in the folder of a project.
    #[must_use]
    pub fn path(&self) -> String {
        path_of(&self.hash, self.about.format)
    }
}

fn path_of(hash: &str, format: PictureFormat) -> String {
    let folder = hash.get(..2).unwrap_or_default();
    format!("assets/{folder}/{hash}.{}", format.ending())
}

/// Every place where the file with this hash can be: a project does not say of what sort it is.
#[must_use]
pub fn paths_of(hash: &str) -> [String; 5] {
    use PictureFormat::{Exr, Hdr, Jpeg, Png, Webp};
    [Png, Jpeg, Webp, Hdr, Exr].map(|format| path_of(hash, format))
}

/// Gets a picture ready for what it is `wanted` for: `srgb`, `p3`, `linear` and `acescg` are
/// colors, `file` is whichever of them it says itself, `data` are numbers, `normal` is which way
/// a surface faces, and `normal-curved` the same along the curve of sRGB. With `-upright` at its
/// end the picture is first turned as its file says, and otherwise it is as its points stand
/// there. `sky` is everything that is around, `sky-light` is what it gives, with fewer points,
/// and `sky-shade` the same without its sun: see [`PictureShape::SKY`] and [`Found::sun`]. Behind
/// these two there can be what is taken for a sun, as in `sky-shade-3-4.5-10-0.1`: within how many
/// degrees it shines, up to how many the sky beside it is, how many times as bright it is as that,
/// and how much light it gives at least to what faces it, as a part of all light on a level floor.
/// The levels come one after another, the largest first.
///
/// # Errors
/// When it cannot be read, or nobody knows what `wanted` means.
pub fn prepare(bytes: &[u8], wanted: &str) -> Result<(Found, Levels), String> {
    let about = about_picture(bytes).map_err(|no| no.why().to_string())?;
    if let Some(which) = wanted.strip_prefix("sky") {
        let (how, finds) = match which {
            "" => ((true, false), ""),
            _ => match (which.strip_prefix("-light"), which.strip_prefix("-shade")) {
                (Some(finds), _) => ((false, false), finds),
                (_, Some(finds)) => ((false, true), finds),
                _ => return Err(format!("nothing is known of \"{wanted}\"")),
            },
        };
        let finds = sky::Finds::read(finds.strip_prefix('-').unwrap_or(finds));
        let finds = finds.ok_or_else(|| format!("nothing is known of \"{wanted}\""))?;
        let points = read_picture(bytes).map_err(|no| no.why().to_string())?;
        let points = upright(points, about.size, about.orientation);
        let size = about.upright_size();
        return Ok(sky::prepare(
            points,
            (&about, size),
            said(&about.marks),
            how,
            &finds,
        ));
    }
    let turned = wanted.strip_suffix("-upright");
    let wanted = turned.unwrap_or(wanted);
    let (space, guessed) = match wanted {
        "file" => {
            let (space, guessed) = said(&about.marks);
            (Some(space), guessed)
        }
        "data" | "normal" | "normal-curved" => (None, false),
        name => {
            let known = Space::named(name);
            let known = known.ok_or_else(|| format!("nothing is known of \"{name}\""))?;
            (Some(known), false)
        }
    };
    let kind = match space {
        _ if about.bits > 8 => PictureKind::Light16f,
        Some(Space::Srgb | Space::P3) => PictureKind::Curved8,
        _ => PictureKind::Flat8,
    };
    let size = match turned {
        Some(_) => about.upright_size(),
        None => about.size,
    };
    let shape = PictureShape { size, kind, space };
    let curved = wanted == "normal-curved" || space.is_some_and(|space| !space.is_light());
    let mut points = read_picture(bytes).map_err(|no| no.why().to_string())?;
    if turned.is_some() {
        points = upright(points, about.size, about.orientation);
    }
    let levels = Levels::new(shape, points, curved, wanted.starts_with("normal"));
    let found = Found {
        shape,
        guessed,
        sun: None,
    };
    Ok((found, levels))
}
