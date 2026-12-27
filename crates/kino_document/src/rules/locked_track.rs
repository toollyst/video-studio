//! V-17: the sounds of a track that is locked stay as they are, and none comes to it. It can be
//! let go, or go away with its film.

use std::collections::BTreeSet;

use super::{Broken, Rule, Was, was};
use crate::change::Place;
use crate::field::Field;
use crate::files::Project;
use crate::json::{Is, Json};
use crate::scene_records::{Home, Row, RowId};

/// The ids of the locked tracks in what a film says about its sounds.
fn locked(audio: &Json) -> impl Iterator<Item = &str> {
    let tracks = audio.get("tracks").and_then(|all| all.is.list());
    let locked = |track: &&Json| {
        track
            .get("locked")
            .is_some_and(|is| is.is == Is::Bool(true))
    };
    let tracks = tracks.unwrap_or_default().iter().filter(locked);
    tracks.filter_map(|track| track.get("id")?.is.text())
}

pub fn look(project: &Project, changed: &[Was], out: &mut Vec<Broken>) {
    let sounds = changed.iter().filter(|(at, _)| {
        matches!(at, Place::Row(Home::Film(film), RowId::Sound(_)) if project.films.contains_key(film))
    });
    let sounds: Vec<_> = sounds.collect();
    if sounds.is_empty() {
        return;
    }
    // What was locked before the same command changed that.
    let mut all = BTreeSet::new();
    for (id, film) in &project.films {
        let before = changed.iter().find(|(at, _)| *at == Place::Film(*id));
        let audio = match before {
            Some((_, before)) => was(before.as_ref(), "audio").cloned(),
            None => Some(film.audio.write()),
        };
        all.extend(audio.iter().flat_map(locked).map(String::from));
    }
    for (at, before) in sounds {
        let Place::Row(_, id) = *at else { continue };
        let now = match project.rows.get(&id) {
            Some((_, Row::Sound(sound))) => Some(sound.track.to_string()),
            _ => None,
        };
        let before = was(before.as_ref(), "track").and_then(|track| track.is.text());
        let mut tracks = before.into_iter().chain(now.as_deref());
        if let Some(track) = tracks.find(|track| all.contains(*track)) {
            let say = format!(
                "{} is on the track {track}, which is locked",
                project.call(*at)
            );
            let fix = "take its lock away first, by audio.setTrack with \"locked\": false";
            out.push(Broken::new(Rule::LockedTrack, *at, Vec::new(), say, fix));
        }
    }
}
