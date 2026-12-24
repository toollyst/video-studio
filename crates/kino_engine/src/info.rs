//! How much there is in a project, for those who ask from outside.

use std::fmt::Write;

use kino_document::{Field, Files, Is, Json, Project, WAYS, kind_at};
use kino_evaluate::FilmFrames;
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::answer::line;
use crate::film::is_camera;
use crate::outline::{object, or_nothing, raised, text};

/// Counts what is in `project`, which was opened from `files`: a text for people, or one line of
/// JSON for programs, where `length` is in flicks. Needs no graphics card.
///
/// # Errors
/// When the frames of a film cannot be counted.
pub fn info(files: &Files, project: &Project, json: bool) -> Result<String, String> {
    let name = &project.settings.name;
    let format = format_of(files).unwrap_or_default();
    let (entities, scenes) = (project.entities.len(), project.scenes.len());
    let (placements, shots) = (project.placements.len(), project.shots.len());
    let cameras = project.placements.values();
    let cameras = cameras.filter(|(_, placement)| is_camera(project, placement));
    let cameras = cameras.count();
    let mut films: Vec<_> = project.films.iter().collect();
    kino_math::sort_by(&mut films, |a, b| a.1.order.cmp(&b.1.order));
    let films = films
        .into_iter()
        .map(|(id, film)| Ok((id, film, FilmFrames::of(project, *id)?)));
    let films = films.collect::<Result<Vec<_>, String>>()?;

    if json {
        let count = |count: usize| (count as i64).write();
        let films = films.iter().map(|(id, film, all)| {
            object([
                ("id", text(id)),
                ("name", text(&film.name)),
                ("frames", all.frames.write()),
                ("length", all.length.write()),
                ("fps", film.fps.write()),
                ("size", film.size.write()),
            ])
        });
        let said = line(&object([
            ("name", text(name)),
            ("format", text(format)),
            ("entities", count(entities)),
            ("scenes", count(scenes)),
            ("placements", count(placements)),
            ("cameras", count(cameras)),
            ("shots", count(shots)),
            ("calc", project.settings.calc.write()),
            ("raised", raised(project)),
            ("readOnly", or_nothing(project.read_only())),
            ("films", Is::List(films.collect()).into()),
        ]));
        let same = |c| format!("\\u{:04x}", u32::from(c));
        return Ok(seen(said.trim_end(), same) + "\n");
    }
    let show = |text: &str| seen(text, |c| c.escape_default().collect());
    let (name, format) = (show(name), show(&format));
    let calc = WAYS.map(|way| format!("{} {}", way.name, project.settings.calc.is(way.name)));
    let mut out = format!(
        "name: {name}\nformat: {format}\ncalculated with: {}\n",
        calc.join(", ")
    );
    // Writing to a text cannot fail.
    let older = &project.formats.raised;
    if !older.is_empty() {
        let kinds = older.iter().map(|(path, is)| (kind_at(path), is));
        let kinds = kino_math::set(kinds).into_iter();
        let kinds: Vec<_> = kinds.map(|(kind, is)| format!("{kind}/{is}")).collect();
        let _ = writeln!(
            out,
            "older formats: {} (files: {})",
            kinds.join(", "),
            older.len()
        );
    }
    if let Some(why) = project.read_only() {
        let _ = writeln!(out, "read only: {}", show(&why));
    }
    let _ = write!(
        out,
        "entities: {entities}\nscenes: {scenes}\n\
         placements: {placements} (cameras: {cameras})\nshots: {shots}\n"
    );
    for (_, film, all) in films {
        let (name, frames, length) = (show(&film.name), all.frames, seconds(all.length));
        let (rate, [width, height]) = (rate(film.fps), film.size);
        let _ = writeln!(
            out,
            "film \"{name}\": {frames} frames, {length} s, {rate} fps, {width}x{height}"
        );
    }
    Ok(out)
}

/// The text with something to see for every character that does not show itself but changes how
/// all of it is shown: colors, new lines, the direction of the letters. A name can come from
/// anybody, and a terminal does what is in it.
fn seen(text: &str, instead: impl Fn(char) -> String) -> String {
    let hides = |c: char| {
        let turns = matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        c.is_control() || turns || matches!(c, '\u{2028}' | '\u{2029}')
    };
    let mut to = String::new();
    for c in text.chars() {
        match hides(c) {
            true => to.push_str(&instead(c)),
            false => to.push(c),
        }
    }
    to
}

/// With three digits after the point, and calculated in whole numbers, so that it is the same
/// text everywhere.
#[must_use]
pub fn seconds(time: Time) -> String {
    let second = i128::from(FLICKS_PER_SECOND);
    let thousandths = (i128::from(time.flicks()) * 1000 + second / 2) / second;
    format!("{}.{:03}", thousandths / 1000, thousandths % 1000)
}

/// Frames per second as people write them.
pub fn rate(fps: [u32; 2]) -> String {
    match fps {
        [frames, 1] => frames.to_string(),
        [frames, seconds] => format!("{frames}/{seconds}"),
    }
}

/// An open project does not remember this.
fn format_of(files: &Files) -> Option<String> {
    let text = str::from_utf8(files.get("project.json")?).ok()?;
    let Is::Object(fields) = Json::read(text.trim_start_matches('\u{feff}'), 1).ok()?.is else {
        return None;
    };
    let format = fields.iter().find(|(name, _)| name == "format");
    Some(format?.1.is.text()?.into())
}
