//! The answer to `film.markers`, see `ask.rs`.

use std::collections::BTreeMap;

use kino_commands::Refusal;
use kino_document::{
    Anchor, Field, FilmId, Home, Is, Json, MarkerId, Project, Row, RowId, SceneId,
};
use kino_evaluate::{Anchors, FilmFrames, Found, scene_of};

use crate::outline::{object, or_nothing, text};

/// The marker that something goes along with.
pub fn marker_of(anchor: Option<&Anchor>) -> Json {
    let of = anchor.filter(|is| is.to == "marker" && !is.lost);
    or_nothing(of.and_then(|is| is.of.as_ref()))
}

/// How many points and keys go along with each of these.
fn followers(project: &Project, all: &[(MarkerId, Found)]) -> BTreeMap<String, i64> {
    let scenes = all.iter().filter_map(|(_, found)| Some(found.scene?.0));
    let scenes = kino_math::set(scenes);
    let mut count = BTreeMap::new();
    let motions = project.motions.iter();
    for (_, motion) in motions.filter(|((scene, _), _)| scenes.contains(scene)) {
        for one in motion.bound() {
            if let Some(of) = one.anchor.of.filter(|_| one.anchor.to == "marker") {
                *count.entry(of).or_insert(0) += 1;
            }
        }
    }
    count
}

/// The markers of a film, and those of other films that are at a moment of a scene that this one
/// shows.
pub fn answer_markers(project: &Project, film: FilmId) -> Result<Json, Refusal> {
    let frames = FilmFrames::of(project, film).map_err(Refusal::bad)?;
    let anchors = Anchors::of(project, film, &frames);
    let shows = |scene: SceneId| {
        let mut shots = frames.shots.iter();
        shots.any(|is| {
            let shot = project.shots.get(&is.shot);
            shot.is_some_and(|(_, shot)| scene_of(project, shot) == Some(scene))
        })
    };
    let all = project.rows.iter().filter_map(|(id, (home, row))| {
        let (RowId::Marker(id), Row::Marker(_), Home::Film(own)) = (id, row, home) else {
            return None;
        };
        let elsewhere = || {
            let scene = project.marker_in_scene(*id);
            scene.is_some_and(|(scene, _)| shows(scene))
        };
        let is_seen = *own == film || elsewhere();
        is_seen.then(|| Some((*id, anchors.marker(*id)?)))?
    });
    let mut all: Vec<(MarkerId, Found)> = all.collect();
    // Those that are nowhere come last.
    kino_math::sort_by(&mut all, |(a, x), (b, y)| {
        let key = |id: &MarkerId, found: &Found| {
            let first = found.film.first().copied();
            (first.is_none(), first, *id)
        };
        key(a, x).cmp(&key(b, y))
    });
    let count = followers(project, &all);
    let said = all.iter().filter_map(|(id, found)| {
        let Some((Home::Film(own), Row::Marker(marker))) = project.rows.get(&RowId::Marker(*id))
        else {
            return None;
        };
        let anchor = &marker.anchor;
        Some(object([
            ("marker", text(id)),
            ("film", text(own)),
            ("name", text(&marker.name)),
            (
                "color",
                marker.color.clone().unwrap_or_else(|| Is::Nothing.into()),
            ),
            ("note", text(&marker.note)),
            ("to", text(&anchor.to)),
            ("of", or_nothing(anchor.of.as_ref())),
            ("after", anchor.offset.write()),
            ("scene", or_nothing(found.scene.map(|(scene, _)| scene))),
            ("t", found.scene.map(|(_, t)| t).write()),
            ("shot", or_nothing(found.shot)),
            ("at", found.film.write()),
            ("lost", found.lost.write()),
            ("say", or_nothing(found.say.as_ref())),
            (
                "moves",
                count.get(&id.to_string()).copied().unwrap_or(0).write(),
            ),
        ]))
    });
    Ok(object([("markers", Is::List(said.collect()).into())]))
}
