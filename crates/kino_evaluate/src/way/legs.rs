//! What somebody would say about a way: how far, how long and how fast.

use kino_document::{Calc, Point};
use kino_math::Time;

use crate::way::progress::{reaches, speeds};
use crate::way::{parts, stops, timed};

/// All that follows from the points of a path.
#[derive(Clone, Debug, Default)]
pub struct Legs {
    /// One for each point.
    pub points: Vec<Passed>,
    /// From each point with a moment to the next.
    pub legs: Vec<Leg>,
}

/// How something comes to a point and goes on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Passed {
    /// When it comes to one that only bends the path. `None` when it never does.
    pub at: Option<Time>,
    /// How fast it comes and goes then, in meters per second.
    pub speeds: [f64; 2],
}

/// The way between two points, which are named by their places in the list.
#[derive(Clone, Copy, Debug)]
#[allow(missing_docs)]
pub struct Leg {
    pub from: usize,
    pub to: usize,
    pub meters: f64,
    /// From when it leaves the one until it comes to the other.
    pub time: Time,
}

impl Leg {
    /// How fast it is on average, in meters per second.
    #[must_use]
    pub fn speed(&self) -> f64 {
        self.meters / self.time.seconds()
    }
}

/// How something moves along these points. Each part of the path is measured only once.
#[must_use]
pub fn legs_of(calc: &Calc, points: &[Point]) -> Legs {
    if points.is_empty() {
        return Legs::default();
    }
    let (timed, way) = (timed(points), calc.way("progress"));
    let (mut all, mut legs) = (vec![Passed::default(); points.len()], Vec::new());
    for part in parts(points, &timed) {
        let (path, stops) = stops(points, &timed, &part);
        let inside = timed.iter().map(|(index, _)| *index);
        let inside: Vec<usize> = inside.filter(|index| part.contains(index)).collect();
        for (at, two) in inside.windows(2).enumerate() {
            let ([from, to], [a, b]) = ([two[0], two[1]], [&stops[at], &stops[at + 1]]);
            [all[from].speeds[1], all[to].speeds[0]] = speeds(&stops, at + 1);
            for bend in from + 1..to {
                let far = path.stops[bend - part.start];
                let (time, speed) = reaches(way, &stops, far, [a.leaves, b.at]);
                (all[bend].at, all[bend].speeds) = (Some(time), [speed; 2]);
            }
            let time = Time::from_flicks(b.at.flicks().saturating_sub(a.leaves.flicks()));
            let meters = b.far - a.far;
            legs.push(Leg {
                from,
                to,
                meters,
                time,
            });
        }
    }
    Legs { points: all, legs }
}
