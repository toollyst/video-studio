//! From a color as it is written down to how much light that is.

use kino_document::range::RANGES;
use kino_document::{Color, Film, FilmId, Json, Output, Project, ShotId};
use kino_frame::{Finish, Transform, Ways};
use kino_math::color::Space;

/// The color of a blank shot or of a sky without a day, as a screen shows it. Black when there is
/// none.
pub fn shown(color: Option<&Json>) -> Result<[f32; 3], String> {
    let read = |color| Color::of(color).map(on_screen).ok_or_else(unread);
    color.map_or(Ok([0.0; 3]), read)
}

/// How much light of the primaries of sRGB that is, as far as the screen can do it.
fn on_screen(color: Color) -> [f32; 3] {
    // Two of these can still be multiplied.
    const LARGE: f64 = 1e18;
    let most = if color.space.is_light() { LARGE } else { 1.0 };
    let light = color.space.to_acescg(color.v.map(|x| x.clamp(0.0, most)));
    let bright = color.nits.unwrap_or(100.0).clamp(0.0, LARGE) / 100.0;
    let shown = Space::Linear.from_acescg(light.map(|x| x * bright));
    shown.map(|x| x.clamp(0.0, 1.0) as f32)
}

fn unread() -> String {
    "this color cannot be read".into()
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

/// The width of a picture divided by its height, in the film of this shot. Without one as in the
/// first film.
#[must_use]
pub fn aspect_of(project: &Project, shot: Option<ShotId>) -> f64 {
    let [wide, high] = film_of(project, shot).map_or([16, 9], |film| film.size);
    f64::from(wide) / f64::from(high.max(1))
}

/// The film of this shot. Without one it is the first film.
pub(crate) fn film_of(project: &Project, shot: Option<ShotId>) -> Option<&Film> {
    let film = shot.and_then(|shot| project.shots.get(&shot));
    let film = film.map(|(film, _)| *film).or_else(|| first_film(project));
    project.films.get(&film?)
}

/// How the light of a scene becomes a picture for whoever has this film chosen: as in that film,
/// or as in the first one when it is none or gone.
#[must_use]
pub fn chosen_finish(project: &Project, film: Option<FilmId>) -> Finish {
    let film = film.filter(|film| project.films.contains_key(film));
    let film = film.or_else(|| first_film(project));
    Finish {
        ways: ways_of(project, None),
        ..finish_of(film.and_then(|film| project.films.get(&film)))
    }
}

/// The same for this shot, which can be calculated in ways of its own. It is in this film.
#[must_use]
pub fn finish_in(project: &Project, film: Option<FilmId>, shot: Option<ShotId>) -> Finish {
    Finish {
        ways: ways_of(project, shot),
        ..chosen_finish(project, film)
    }
}

/// The ways in which pictures are calculated, in this shot or anywhere else.
fn ways_of(project: &Project, shot: Option<ShotId>) -> Ways {
    let shot = shot.and_then(|shot| project.shots.get(&shot));
    let all = &project.settings.calc;
    let calc = shot.map(|(_, shot)| all.in_shot(&shot.calc));
    let calc = calc.as_ref().unwrap_or(all);
    let way = |name| u32::try_from(calc.way(name)).unwrap_or(1);
    Ways {
        color: way("color"),
        light: way("light"),
        shadow: way("shadow"),
        sky: way("sky"),
    }
}

/// How the light of a film becomes a picture, without the ways of its project. Without one it is
/// as in a new film.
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
    let [bright, contrast, temperature, tint, middle] = [
        (grade.bright, RANGES[0]),
        (grade.contrast, RANGES[1]),
        (grade.temperature, RANGES[2]),
        (grade.tint, RANGES[3]),
        (grade.middle, RANGES[4]),
    ]
    .map(|(is, (_, least, most))| is.clamp(least, most));
    Finish {
        transform,
        bright,
        contrast,
        middle,
        temperature,
        tint,
        compress: compress && transform != Transform::Plain,
        stripes: false,
        ways: Ways::default(),
    }
}

#[cfg(test)]
mod tests {
    use kino_document::Order;

    use super::*;

    #[test]
    fn a_scene_looks_as_in_the_film_that_is_chosen_or_the_first_one() {
        let [first, second, gone] = ["1", "2", "3"].map(|n| {
            let id = format!("fi_01kdvdna01e00800000000000{n}");
            FilmId::parse(&id).unwrap()
        });
        let mut project = Project::default();
        assert_eq!(chosen_finish(&project, None), finish_of(None));
        for (id, order, bright) in [(second, "a1", 2.0), (first, "a0", 1.0)] {
            let mut film = Film::default();
            (film.order, film.grade.bright) = (Order::parse(order).unwrap(), bright);
            project.films.insert(id, film);
        }
        for (film, bright) in [
            (None, 1.0),
            (Some(gone), 1.0),
            (Some(first), 1.0),
            (Some(second), 2.0),
        ] {
            assert_eq!(chosen_finish(&project, film).bright, bright);
        }
    }
}
