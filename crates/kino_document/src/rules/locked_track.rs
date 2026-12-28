//! V-17: the sounds of a track that is locked stay as they are, and none comes to it. It can be
//! let go, or go away with its film.

use std::collections::BTreeSet;

use super::{Broken, Rule, Was, was};
use crate::change::Place;
use crate::field::Field;
use crate::files::Project;
use crate::film_records::Sound;
use crate::id::ShotId;
use crate::json::{Is, Json};
use crate::records::Shot;
use crate::scene_records::{Anchor, Home, Row, RowId};
use kino_math::Time;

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

/// Whether a sound only goes along with the second part of its shot, which this command cut in
/// two, or with the same picture of its shot, which begins earlier or later now. It is heard as
/// before then.
fn is_carried(project: &Project, changed: &[Was], was: &Sound, now: &Sound) -> bool {
    let of = |sound: &Sound| ShotId::parse(sound.anchor.of.as_deref()?);
    let Some((front, back)) = of(was).zip(of(now)) else {
        return false;
    };
    let is_new = |(at, before): &Was| {
        matches!(at, Place::Shot(_, shot) if *shot == back) && before.is_none()
    };
    let shot = project
        .shots
        .get(&back)
        .filter(|_| changed.iter().any(is_new));
    let origin = shot.and_then(|(_, shot)| shot.origin.as_ref());
    let cut = origin
        .filter(|from| from.shot == front)
        .and_then(|from| from.at);
    let later = || {
        let is = |(at, _): &&Was| matches!(at, Place::Shot(_, shot) if *shot == back);
        let (_, before) = changed.iter().find(is).filter(|_| front == back)?;
        let skip = before.clone()?.to::<Shot>().ok()?.skip.flicks();
        let (_, shot) = project.shots.get(&back)?;
        Some(Time::from_flicks(shot.skip.flicks().checked_sub(skip)?))
    };
    let Some(cut) = cut.or_else(later) else {
        return false;
    };
    let by = if was.anchor.to == "shot" {
        cut.flicks()
    } else {
        0
    };
    let offset = now.anchor.offset.flicks().checked_add(by);
    let anchor = Anchor {
        of: was.anchor.of.clone(),
        offset: offset.map_or(now.anchor.offset, Time::from_flicks),
        ..now.anchor.clone()
    };
    let same = Sound {
        anchor,
        ..now.clone()
    };
    same == *was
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
            Some((_, Row::Sound(sound))) => Some(sound),
            _ => None,
        };
        let sound = before.clone().and_then(|before| before.to::<Sound>().ok());
        let both = sound.as_ref().zip(now);
        if both.is_some_and(|(was, now)| is_carried(project, changed, was, now)) {
            continue;
        }
        let now = now.map(|sound| sound.track.to_string());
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
