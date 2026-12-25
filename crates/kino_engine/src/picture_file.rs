use kino_assets::{Asset, NoPicture};
use kino_commands::Refusal;
use kino_document::Field;
use kino_math::color::Space;

use crate::answer::line;
use crate::outline::{object, text};

/// The answer to `picture.add`: what this file is, and where in a project it has to be kept.
/// `width` and `height` are those of the picture when it stands upright.
/// `space` is what its colors are taken for, and `guessed` that nothing in it says so.
///
/// ```json
/// {"asset":"9f86…", "name":"brick.jpg", "width":2048, "height":2048, "bits":8, "space":"srgb",
///  "guessed":true}
/// ```
///
/// # Errors
/// When it is no picture that can be used.
pub fn picture_file(name: &str, bytes: &[u8]) -> Result<(String, String), Refusal> {
    let asset = Asset::of(bytes).map_err(|no| match no {
        NoPicture::Bad(why) => Refusal::bad(format!("{name}: {why}")),
        NoPicture::Large(why) => Refusal::range(format!("{name}: {why}")),
    })?;
    let ([width, height], (space, guessed)) = (asset.about.upright_size(), asset.space);
    let space = Space::ALL.iter().find(|(_, is)| *is == space);
    let is = object([
        ("asset", text(&asset.hash)),
        ("name", text(name)),
        ("width", i64::from(width).write()),
        ("height", i64::from(height).write()),
        ("bits", i64::from(asset.about.bits).write()),
        ("space", text(space.map_or("", |(name, _)| name))),
        ("guessed", guessed.write()),
    ]);
    Ok((asset.path(), line(&is)))
}
