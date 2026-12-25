//! Which way something looks: along its path, or at something.

use std::f64::consts::{PI, TAU};

use kino_document::{Along, Facing, Layer, LookAt};
use kino_math::{atan2, cos, cross, dot, length, sin, sqrt, subtract, unit};

use crate::path::{Path, SAME};

/// Three directions, or what a turn does to the three axes.
pub type Axes = [[f64; 3]; 3];

/// Less than this to the side of a way of one metre is straight up or down. What is left of
/// it then is rounding, and would point anywhere.
const STEEP: f64 = 1e-6;

/// How far to look back where a path turns on the spot.
const A_LITTLE: f64 = 1e-3;

/// What decides which way something looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Looks<'a> {
    /// As it was turned by hand.
    Still,
    /// Where its path goes.
    Along(&'a Along),
    /// At something.
    At(&'a LookAt),
}

impl<'a> Looks<'a> {
    /// What the layer says.
    #[must_use]
    pub fn of(layer: &'a Layer) -> Self {
        match &layer.facing {
            Some(Facing { at: Some(at), .. }) => Self::At(at),
            Some(Facing {
                along: Some(along), ..
            }) => Self::Along(along),
            _ => Self::Still,
        }
    }
}

/// The direction in which it looks after `s` metres. It depends on the place alone, so whoever
/// stands still keeps it. `None` when there is none. `calc` is the number of the formula, and
/// `front` is where it looks without a path, for one that only goes up and down.
pub fn way(calc: i64, path: &Path, s: f64, along: &Along, front: [f64; 3]) -> Option<[f64; 3]> {
    let around = match calc {
        1 => None,
        _ => turning_back(path, s, along.reach, front),
    };
    let mut way = match around {
        Some(way) => way,
        None => ahead(path, s, along)?,
    };
    if along.backwards {
        way = way.map(|x| -x);
    }
    if along.tilt {
        return Some(way);
    }
    way[1] = 0.0;
    unit(way).filter(|_| length(way) >= STEEP)
}

/// From the place half of `reach` behind it to the one as far ahead.
fn ahead(path: &Path, s: f64, along: &Along) -> Option<[f64; 3]> {
    let half = along.reach / 2.0;
    let mut way = if half > 0.0 {
        chord(path, s, half)
    } else {
        path.way(s)
    };
    if length(way) < SAME {
        let back = if half > A_LITTLE { half } else { A_LITTLE };
        way = subtract(path.place(s), path.place(s - back));
    }
    unit(way)
}

fn chord(path: &Path, s: f64, half: f64) -> [f64; 3] {
    subtract(path.place(s + half), path.place(s - half))
}

/// From so much of the reach on, measured on the level, the chord says well where to look. A
/// right angle has 0.7. With less than that the path has come back on itself, and it looks the
/// way the path goes there on average, which turns over the whole reach where the chord would
/// turn at once.
const STRAIGHT: f64 = 0.35;
/// Which of the two it is, is decided so often within the reach, at places that are counted from
/// where the path begins. It goes from the one to the other between two of them. On that way the
/// chord never has less than 0.1.
const STEPS: f64 = 8.0;

/// Where the ends of the reach come close to each other. It takes no more of the path than the
/// reach, however long that is. `None` when the chord is all that is needed.
fn turning_back(path: &Path, s: f64, reach: f64, front: [f64; 3]) -> Option<[f64; 3]> {
    let half = reach / 2.0;
    if s - half >= s + half {
        // So far along that numbers do not tell the ends of the reach apart.
        return None;
    }
    let own = chord(path, s, half);
    // With so much of it, both places around it have enough.
    if !(half > SAME && level(own) < (STRAIGHT + 2.0 / STEPS) * reach) {
        return None;
    }
    let step = reach / STEPS;
    let before = (s / step).floor() * step;
    let chords = [before, before + step].map(|s| chord(path, s, half));
    let straight = chords.map(|chord| level(chord) >= STRAIGHT * reach);
    if straight == [true; 2] {
        return None;
    }
    let [(from, _), (side, up)] = averages(path, [before, s], half, front);
    if straight == [false; 2] {
        return Some(toward(side, up));
    }
    // How far the chord is turned from the average: there the nearer way around, and from there
    // on without a jump.
    let first = left(chords[0]);
    let off = from + nearest(first - from) + nearest(left(own) - first) - side;
    let much = (s - before) / step;
    let much = much * much * (3.0 - 2.0 * much);
    let much = if straight[0] { 1.0 - much } else { much };
    let climbs = atan2(own[1], level(own));
    Some(toward(side + much * off, up + much * (climbs - up)))
}

/// How long it is without its climb.
fn level(way: [f64; 3]) -> f64 {
    sqrt(way[0] * way[0] + way[2] * way[2])
}

/// How far it is turned to the left of +z.
fn left(way: [f64; 3]) -> f64 {
    atan2(way[0], way[2])
}

/// The direction so far to the left of +z and so far up.
fn toward(side: f64, up: f64) -> [f64; 3] {
    [sin(side) * cos(up), sin(up), cos(side) * cos(up)]
}

/// The same angle, at most half a turn to either side. Exactly behind is to the left.
fn nearest(angle: f64) -> f64 {
    let is = angle - (angle / TAU).round() * TAU;
    if is <= 1e-9 - PI { is + TAU } else { is }
}

/// How far to the left and up the path goes on average, from `half` before each of two places to
/// as far behind it. The first place is not the later one, and both count the turns from the same
/// one on. What goes straight up or down is turned like what comes before it.
fn averages(path: &Path, places: [f64; 2], half: f64, front: [f64; 3]) -> [(f64, f64); 2] {
    let side = |way: &[f64; 3]| Some(left(unit(*way).filter(|way| level(*way) >= STEEP)?));
    let pieces = path.pieces(places[0] - half, places[1] + half);
    let first = side(&pieces[0].1).or_else(|| path.turned(places[0] - half, side));
    let mut turned = first.unwrap_or_else(|| left(front));
    let (mut sums, mut up) = ([(0.0, 0.0); 2], 0.0);
    for (at, (from, way)) in pieces.iter().enumerate() {
        if length(*way) > 0.0 {
            turned += side(way).map_or(0.0, |is| nearest(is - turned));
            up = atan2(way[1], level(*way));
        }
        for (sum, place) in sums.iter_mut().zip(places) {
            let [begin, end] = [place - half, place + half];
            let from = if *from > begin { *from } else { begin };
            let to = match pieces.get(at + 1) {
                Some((next, _)) if *next < end => *next,
                _ => end,
            };
            if to > from {
                let part = (to - from) / (2.0 * half);
                *sum = (sum.0 + turned * part, sum.1 + up * part);
            }
        }
    }
    sums
}

/// The turn that makes what looks towards `front` look towards `way`, with its top as far up
/// as it can be. `still` is how it is turned without a path. That decides when `way` goes
/// straight up or down.
pub fn turn(front: [f64; 3], way: [f64; 3], still: &Axes) -> Axes {
    let own = upright(front, [1.0, 0.0, 0.0]);
    let new = upright(way, apply(still, own[0]));
    // Back from its own three directions to the axes, and from there to the new ones.
    [0, 1, 2].map(|axis| apply(&new, own.map(|direction| direction[axis])))
}

/// Right, up and front, at right angles. When `front` is straight up or down, `right` says
/// where right is.
fn upright(front: [f64; 3], right: [f64; 3]) -> Axes {
    let level = cross([0.0, 1.0, 0.0], front);
    let right = if length(level) >= STEEP {
        level
    } else {
        let over = dot(right, front);
        [0, 1, 2].map(|i| right[i] - front[i] * over)
    };
    let right = unit(right).unwrap_or([1.0, 0.0, 0.0]);
    [right, cross(front, right), front]
}

/// Where `v` is after the turn.
pub fn apply(turn: &Axes, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| turn[0][i] * v[0] + turn[1][i] * v[1] + turn[2][i] * v[2])
}
