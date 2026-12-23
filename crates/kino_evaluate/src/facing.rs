//! Which way something looks that goes along a path.

use kino_document::Along;
use kino_math::{cross, dot, length, subtract, unit};

use crate::path::{Path, SAME};

/// Three directions, or what a turn does to the three axes.
pub type Axes = [[f64; 3]; 3];

/// Less than this to the side of a way of one metre is straight up or down. What is left of
/// it then is rounding, and would point anywhere.
const STEEP: f64 = 1e-6;

/// How far to look back where a path turns on the spot.
const A_LITTLE: f64 = 1e-3;

/// The direction in which it looks after `s` metres. It depends on the place alone, so whoever
/// stands still keeps it. `None` when there is none.
pub fn way(path: &Path, s: f64, along: &Along) -> Option<[f64; 3]> {
    let half = along.reach / 2.0;
    let mut way = if half > 0.0 {
        subtract(path.place(s + half), path.place(s - half))
    } else {
        path.way(s)
    };
    if length(way) < SAME {
        let back = if half > A_LITTLE { half } else { A_LITTLE };
        way = subtract(path.place(s), path.place(s - back));
    }
    let mut way = unit(way)?;
    if along.backwards {
        way = way.map(|x| -x);
    }
    if along.tilt {
        return Some(way);
    }
    way[1] = 0.0;
    unit(way).filter(|_| length(way) >= STEEP)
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
