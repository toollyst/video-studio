//! How long a shot has to be until all of its scene has moved.

use kino_document::{Motion, Project, SceneId, Shot, Value};
use kino_math::{FrameRate, Time};

use crate::differs::{moments, moments_of};
use crate::film::time_map::{scene_time, spans, speed};

/// Nothing is made longer than this by itself: a day.
pub(crate) const MOST: i64 = 24 * 3600 * kino_math::FLICKS_PER_SECOND;

/// The last moment of a scene that somebody gave to something that changes in it, or `None` when
/// nothing does.
#[must_use]
pub fn moves_until(project: &Project, scene: SceneId) -> Option<Time> {
    let last = |motion: &Motion| {
        let layers = motion.layers().iter().filter(|layer| layer.on);
        let each = layers.flat_map(|layer| {
            let keys = layer
                .channels
                .iter()
                .filter_map(|is| Some(is.keys.last()?.t));
            let weight = match &layer.weight {
                Value::Keys(is) => is.keys.last().map(|key| key.t),
                _ => None,
            };
            keys.chain(weight)
        });
        each.max().into_iter()
    };
    let sky = project.scenes.get(&scene).map(|scene| &scene.sky);
    let of_sky = sky.filter(|sky| sky.kind.as_deref() == Some("hour"));
    let of_sky = of_sky.into_iter().flat_map(|sky| {
        let cover = sky.clouds.as_ref().map(|clouds| &clouds.cover);
        let all = [Some(&sky.time), Some(&sky.haze), cover];
        all.into_iter().filter_map(|is| match is {
            Some(Value::Keys(is)) => is.keys.last().map(|key| key.t),
            _ => None,
        })
    });
    moments(project, scene)
        .chain(moments_of(project, scene, last))
        .chain(of_sky)
        .max()
}

/// How much longer a shot has to be, in whole frames, until its scene has come to `until`. `None`
/// when it is there already, or never comes there because it stands still or runs back then.
#[must_use]
pub fn longer(shot: &Shot, rate: FrameRate, until: Time) -> Option<Time> {
    if scene_time(shot, shot.length) >= until {
        return None;
    }
    // What changes up to the end of the shot is over there, also when that is later.
    let mut shot = shot.clone();
    shot.time = spans(&shot);
    let room = MOST.saturating_sub(shot.length.flicks().max(0));
    let at = |by: Time| Time::from_flicks(shot.length.flicks().saturating_add(by.flicks()));
    let is_there = |frames: i64| scene_time(&shot, at(rate.start_of(frames))) >= until;
    if room <= 0 || speed(&shot, at(Time::from_flicks(room))).is_none_or(|last| last.0 <= 0) {
        return None;
    }
    let mut over = rate.frame_at(Time::from_flicks(room));
    if !is_there(over) {
        return None;
    }
    let mut under = 0;
    while over - under > 1 {
        let half = under + (over - under) / 2;
        if is_there(half) {
            over = half;
        } else {
            under = half;
        }
    }
    Some(rate.start_of(over))
}
