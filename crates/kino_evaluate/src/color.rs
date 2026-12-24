//! From a color as it is written down to how much light that is.

use kino_document::{Color, Entity, Film, FilmId, Is, Json, Output, Project};
use kino_frame::{Finish, Transform};
use kino_math::color::Space;

/// The `color` in `json`, as a screen shows it: that of a blank shot. Black when there is none.
pub fn color(json: &Json) -> Result<[f32; 3], String> {
    match json.is {
        Is::Object(_) => shown(json.get("color")),
        _ => Err(unread()),
    }
}

/// The same for the color itself, which is also that of a sky without a day.
pub fn shown(color: Option<&Json>) -> Result<[f32; 3], String> {
    let read = |color| Color::of(color).map(on_screen).ok_or_else(unread);
    color.map_or(Ok([0.0; 3]), read)
}

/// How much light of the primaries of sRGB that is, as far as the screen can do it.
fn on_screen(color: Color) -> [f32; 3] {
    let most = if color.space.is_light() {
        f64::MAX
    } else {
        1.0
    };
    let light = color.space.to_acescg(color.v.map(|x| x.clamp(0.0, most)));
    let bright = color.nits.unwrap_or(100.0) / 100.0;
    let shown = Space::Linear.from_acescg(light.map(|x| x * bright));
    shown.map(|x| x.clamp(0.0, 1.0) as f32)
}

fn unread() -> String {
    "this color cannot be read".into()
}

/// What the material of a basic shape says about its color. `None` when it says nothing.
#[must_use]
pub fn base_color(entity: &Entity) -> Option<&Json> {
    let base = entity.materials.get("main")?.get("base")?;
    base.get("base_color")
}

/// How much of the light that falls on it a shape sends back, in ACEScg. Half of it when nobody
/// said.
pub fn sends_back(entity: &Entity) -> Option<[f32; 3]> {
    let Some(json) = base_color(entity) else {
        return Some([0.5; 3]);
    };
    let Color { space, v, .. } = Color::of(json)?;
    let light = space.to_acescg(v.map(|x| x.clamp(0.0, 1.0)));
    Some(light.map(|x| x.clamp(0.0, 1.0) as f32))
}

/// Halfway between dark and full on a screen, where nothing can be shown.
pub fn grey() -> [f32; 3] {
    [kino_math::color::light(0.5) as f32; 3]
}

/// The first film of a project.
#[must_use]
pub fn first_film(project: &Project) -> Option<FilmId> {
    let films = project.films.iter();
    films.min_by_key(|(_, film)| &film.order).map(|(id, _)| *id)
}

/// How the light of a film becomes a picture. Without one it is as in a new film.
#[must_use]
pub fn finish_of(film: Option<&Film>) -> Finish {
    let new = Film {
        output: Output::newest("aces2"),
        ..Film::default()
    };
    let Film { output, grade, .. } = film.unwrap_or(&new);
    let transform = match output.transform.as_str() {
        "aces2" if output.is_known() => Transform::Aces2,
        "agx" if output.is_known() => Transform::Agx,
        _ => Transform::Plain,
    };
    let compress = grade.compress.unwrap_or(transform == Transform::Agx);
    // Files can say anything, and pictures need numbers.
    let [bright, contrast, temperature, tint] = [
        (grade.bright, RANGES[0]),
        (grade.contrast, RANGES[1]),
        (grade.temperature, RANGES[2]),
        (grade.tint, RANGES[3]),
    ]
    .map(|(is, (_, least, most))| is.clamp(least, most));
    Finish {
        transform,
        bright,
        contrast,
        temperature,
        tint,
        compress: compress && transform != Transform::Plain,
    }
}

/// How far each number of a grade can go: where the formulas hold, and where nothing gets larger
/// than a picture can hold.
pub const RANGES: [(&str, f64, f64); 4] = [
    ("bright", -20.0, 20.0),
    ("contrast", 0.0, 10.0),
    ("temperature", 1000.0, 15000.0),
    ("tint", -150.0, 150.0),
];
