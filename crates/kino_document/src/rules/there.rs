//! V-01: what has to be there is there. What only loses its meaning may be gone.

use super::cycle::nested;
use super::{Broken, Rule, field, motion, way};
use crate::change::{Place, Step};
use crate::files::Project;
use crate::links::Need;
use crate::scene_records::{Home, Row};

const FIX: &str = "put it back, or point at something that is there";

pub fn look(project: &Project, at: Place, parts: bool, out: &mut Vec<Broken>) {
    let lost = match &at {
        Place::Row(_, id) => project.rows.get(id).is_some_and(|(_, row)| lost(row)),
        _ => false,
    };
    if lost {
        return;
    }
    // Everything else can still be calculated without it.
    let stops = matches!(
        at,
        Place::Placement(..)
            | Place::Within(..)
            | Place::Motion(..)
            | Place::WithinMotion(..)
            | Place::Shot(..)
    );
    let mut say = |path: Vec<Step>, to: String| {
        let how = if path.is_empty() {
            "stands in"
        } else {
            "points at"
        };
        let say = format!("{} {how} {to}, which is not there", project.call(at));
        out.push(Broken::new(Rule::There, at, path, say, FIX).stops(stops));
    };
    project.links(at, &mut |need, path, to| {
        if need != Need::Must || project.has(to) {
            return;
        }
        // Looks at all that stands in those scenes, so only for what is not in its own.
        let elsewhere = match (at, to) {
            (Place::Motion(_, own), Place::Placement(_, id)) if own == id => false,
            (_, Place::Placement(scene, id)) => project.stands_within(scene, id),
            _ => false,
        };
        if !elsewhere {
            say(path.to_vec(), to.id());
        }
    });
    inside(project, at, parts, &mut say);
    for (name, path) in project.lost(at) {
        let (field, what) = match name {
            Some(name) => ("has", format!("\"{name}\"")),
            None => ("moves", "the motion".into()),
        };
        let say = format!(
            "{what} of {} is not there: {path} is missing",
            project.call(at)
        );
        let fix = "put an older copy of that file there, and open the project again";
        out.push(Broken::new(
            Rule::There,
            at,
            vec![Step::Field(field)],
            say,
            fix,
        ));
    }
}

/// Whether it waits for that to which it is attached.
fn lost(row: &Row) -> bool {
    match row {
        Row::Title(row) => row.anchor.lost,
        Row::Marker(row) => row.anchor.lost,
        Row::Sound(row) => row.anchor.lost,
        Row::Score(row) => row.anchor.lost,
        Row::Note(row) => row.anchor.lost,
        _ => false,
    }
}

/// What a record points at in itself, or in the film it belongs to.
fn inside(project: &Project, at: Place, parts: bool, say: &mut dyn FnMut(Vec<Step>, String)) {
    nested(project, at, parts, &mut |all, path| {
        let ids = kino_math::set(all.iter().map(|(id, _)| id));
        for (i, (_, to)) in all.iter().enumerate() {
            if let Some(to) = to.as_ref().filter(|to| !ids.contains(to)) {
                say(path(i), to.clone());
            }
        }
    });
    match at {
        Place::Motion(..) | Place::WithinMotion(..) if let Some(is) = motion(project, at) => {
            let none = |id: &_| is.takes.iter().all(|take| take.id != *id);
            if let Some(id) = is.active.filter(none) {
                say(vec![field("active")], id.to_string());
            }
        }
        Place::Entity(id) if let Some(entity) = project.entities.get(&id) => {
            for (slot, material) in entity.materials.iter() {
                let to = [field("materials"), Step::Name(slot.as_str().into())];
                for (i, layer) in material.layers.iter().enumerate() {
                    let none = |id: &_| entity.code.iter().all(|code| code.id != *id);
                    if let Some(id) = layer.code.filter(none) {
                        say(way(&to, "layers.#.code", &[i]), id.to_string());
                    }
                }
            }
        }
        Place::Film(id) if let Some(film) = project.films.get(&id) => {
            let buses = &film.audio.buses;
            let none = |id| buses.iter().all(|bus| bus.id != id);
            for (i, track) in film.audio.tracks.iter().enumerate() {
                if let Some(bus) = track.bus.filter(|bus| none(*bus)) {
                    say(way(&[], "audio.tracks.#.bus", &[i]), bus.to_string());
                }
            }
        }
        Place::Shot(_, id) if let Some((_, shot)) = project.shots.get(&id) => {
            let none = |id| shot.layers.iter().all(|layer| layer.id != id);
            for (i, layer) in shot.layers.iter().enumerate() {
                let mask = layer.mask.as_ref().and_then(|mask| mask.layer);
                if let Some(id) = mask.filter(|id| none(*id)) {
                    say(way(&[], "layers.#.mask.layer", &[i]), id.to_string());
                }
            }
            let source = |id: &_| shot.sources.iter().all(|source| source.id != *id);
            if let Some(id) = shot.source.filter(source) {
                say(vec![field("source")], id.to_string());
            }
        }
        Place::Row(home, id) => match (project.rows.get(&id).map(|(_, row)| row), home) {
            (Some(Row::Title(row)), Home::Film(film)) => {
                let film = project.films.get(&film);
                if film.is_some_and(|film| film.layers.iter().all(|it| it.id != row.layer)) {
                    say(vec![field("layer")], row.layer.to_string());
                }
            }
            (Some(Row::Sound(row)), Home::Film(film)) => {
                let film = project.films.get(&film);
                let none = |film: &crate::records::Film| {
                    let mut all = film.audio.tracks.iter();
                    all.all(|track| track.id != row.track)
                };
                if film.is_some_and(none) {
                    say(vec![field("track")], row.track.to_string());
                }
            }
            (Some(Row::Line(row)), _) => {
                for (language, spoken) in &row.says.0 {
                    let none = |id: &_| spoken.takes.iter().all(|take| take.id != *id);
                    if let Some(id) = spoken.r#use.filter(none) {
                        let language = Step::Name(language.as_str().into());
                        say(vec![field("says"), language, field("use")], id.to_string());
                    }
                }
            }
            _ => {}
        },
        _ => {}
    }
}
