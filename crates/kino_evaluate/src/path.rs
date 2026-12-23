//! The way through some points: a centripetal Catmull-Rom curve, walked by metres.

use kino_math::{add, length, sqrt, subtract, unit};

/// What is nearer than this many metres is the same place.
pub const SAME: f64 = 1e-9;

/// In how many pieces each bend is measured.
const PIECES: usize = 32;

/// Where in a piece to look, from its middle at 0 to its ends at -1 and 1, and how much each
/// look counts. These five add up a curve as well as five looks can (Gauss-Legendre).
const LOOKS: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

pub struct Path {
    /// How far along the path each of the points is that it was made of.
    pub stops: Vec<f64>,
    /// Those points without repetitions, each with how far along it is.
    corners: Vec<([f64; 3], f64)>,
    /// What lies between them.
    bends: Vec<Bend>,
}

/// A cubic Bézier curve from one corner to the next, over `u` from 0 to 1.
struct Bend {
    points: [[f64; 3]; 4],
    /// How long it is up to the beginning of each piece, and as a whole.
    lengths: [f64; PIECES + 1],
}

impl Path {
    /// The path through at least one point.
    pub fn through(points: &[[f64; 3]]) -> Self {
        let mut places: Vec<[f64; 3]> = Vec::new();
        let mut which = Vec::new();
        for point in points {
            let same = |last: &[f64; 3]| length(subtract(*point, *last)) < SAME;
            if !places.last().is_some_and(same) {
                places.push(*point);
            }
            which.push(places.len() - 1);
        }
        let ways = places.windows(2).map(|two| subtract(two[1], two[0]));
        // Square roots of the distances: with these the curve never makes a loop of its own.
        let steps: Vec<([f64; 3], f64)> = ways.map(|way| (way, sqrt(length(way)))).collect();
        // Which way and how fast it goes through a corner. At an end it goes straight to the
        // neighbour, as if a mirrored one stood on the other side.
        let through = |corner: usize| match (corner.checked_sub(1), steps.get(corner)) {
            (Some(before), Some((b, next))) => {
                let (a, last) = steps[before];
                [0, 1, 2].map(|i| a[i] / last - (a[i] + b[i]) / (last + next) + b[i] / next)
            }
            (Some(only), None) => steps[only].0.map(|x| x / steps[only].1),
            (None, Some((way, step))) => way.map(|x| x / step),
            (None, None) => [0.0; 3],
        };
        let mut path = Self {
            stops: Vec::new(),
            corners: vec![(places[0], 0.0)],
            bends: Vec::new(),
        };
        let mut far = 0.0;
        for (i, (_, step)) in steps.iter().enumerate() {
            let [from, to] = [i, i + 1].map(|i| through(i).map(|x| x * step / 3.0));
            let [start, end] = [places[i], places[i + 1]];
            let bend = Bend::new([start, add(start, from), subtract(end, to), end]);
            far += bend.lengths[PIECES];
            path.bends.push(bend);
            path.corners.push((end, far));
        }
        path.stops = which.into_iter().map(|i| path.corners[i].1).collect();
        path
    }

    /// How long it is.
    pub fn length(&self) -> f64 {
        self.corners.last().map_or(0.0, |(_, far)| *far)
    }

    /// The place after `s` metres. Before its beginning and after its end the path goes
    /// straight on.
    pub fn place(&self, s: f64) -> [f64; 3] {
        let after = self.corners.partition_point(|(_, far)| *far <= s);
        let (corner, far) = self.corners[after.saturating_sub(1)];
        if s == far {
            return corner;
        }
        match after.checked_sub(1).and_then(|at| self.bends.get(at)) {
            Some(bend) => bend.place(bend.after(s - far)),
            None => {
                let way = unit(self.way(s)).unwrap_or_default();
                add(corner, way.map(|x| x * (s - far)))
            }
        }
    }

    /// Puts the way from the first corner on to the end of `line`, 16 pieces for every bend.
    pub fn draw(&self, line: &mut Vec<[f64; 3]>) {
        for bend in &self.bends {
            line.extend((1..=16).map(|i| bend.place(f64::from(i) / 16.0)));
        }
    }

    /// Which way the path goes after `s` metres. Its length means nothing, and it has none
    /// where the path turns back on the spot.
    pub fn way(&self, s: f64) -> [f64; 3] {
        let after = self.corners.partition_point(|(_, far)| *far <= s);
        let at = after.saturating_sub(1);
        match (self.bends.get(at), self.bends.last()) {
            (Some(bend), _) if after == 0 => bend.way(0.0),
            (Some(bend), _) => bend.way(bend.after(s - self.corners[at].1)),
            (None, Some(last)) => last.way(1.0),
            (None, None) => [0.0; 3],
        }
    }
}

impl Bend {
    fn new(points: [[f64; 3]; 4]) -> Self {
        let mut bend = Self {
            points,
            lengths: [0.0; PIECES + 1],
        };
        for piece in 0..PIECES {
            let [from, to] = [piece, piece + 1].map(|i| i as f64 / PIECES as f64);
            bend.lengths[piece + 1] = bend.lengths[piece] + bend.length(from, to);
        }
        bend
    }

    fn place(&self, u: f64) -> [f64; 3] {
        let ([a, b, c, d], v) = (self.points, 1.0 - u);
        [0, 1, 2].map(|i| {
            v * v * v * a[i] + 3.0 * v * v * u * b[i] + 3.0 * v * u * u * c[i] + u * u * u * d[i]
        })
    }

    /// How the place changes with `u`.
    fn way(&self, u: f64) -> [f64; 3] {
        let ([a, b, c, d], v) = (self.points, 1.0 - u);
        [0, 1, 2].map(|i| {
            3.0 * (v * v * (b[i] - a[i]) + 2.0 * v * u * (c[i] - b[i]) + u * u * (d[i] - c[i]))
        })
    }

    /// How long it is between two values of `u` that are at most a piece apart.
    fn length(&self, from: f64, to: f64) -> f64 {
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
        let looks = LOOKS.map(|(at, counts)| counts * length(self.way(middle + half * at)));
        half * looks.iter().sum::<f64>()
    }

    /// The `u` after this many metres of the bend.
    fn after(&self, metres: f64) -> f64 {
        let piece = self.lengths[..PIECES].partition_point(|length| *length <= metres);
        let piece = piece.saturating_sub(1);
        let [start, end] = [piece, piece + 1].map(|i| i as f64 / PIECES as f64);
        let (left, whole) = (
            metres - self.lengths[piece],
            self.lengths[piece + 1] - self.lengths[piece],
        );
        // Written this way around, this also ends here when something is not a number.
        if !(whole > 0.0 && left > 0.0) {
            return start;
        }
        if left >= whole {
            return end;
        }
        // Newton's method, and halving where that would leave the piece.
        let (mut low, mut high) = (start, end);
        let mut u = start + (end - start) * (left / whole);
        for _ in 0..32 {
            let off = self.length(start, u) - left;
            if off.abs() < SAME {
                break;
            }
            if off > 0.0 {
                high = u;
            } else {
                low = u;
            }
            let next = u - off / length(self.way(u));
            u = if next >= low && next <= high {
                next
            } else {
                (low + high) / 2.0
            };
        }
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Dice;

    /// The longest way between a place on the path and where it is when the path is measured
    /// in 4096 pieces instead of 32.
    fn worst(points: &[[f64; 3]]) -> f64 {
        const FINE: usize = 4096;
        let path = Path::through(points);
        let (mut worst, mut far) = (0.0, 0.0);
        for bend in &path.bends {
            for i in 0..FINE {
                let [from, to] = [i, i + 1].map(|i| i as f64 / FINE as f64);
                far += bend.length(from, to);
                // Around the corners nearly all, elsewhere some of them.
                if i % 37 == 0 || !(8..FINE - 8).contains(&i) {
                    let off = length(subtract(path.place(far), bend.place(to)));
                    worst = if off > worst { off } else { worst };
                }
            }
        }
        worst
    }

    #[test]
    fn a_place_is_where_its_metres_say() {
        let mut dice = Dice(4);
        for path in 0..120 {
            let points: Vec<_> = (0..2 + path % 7).map(|_| dice.place(20.0)).collect();
            let off = worst(&points);
            assert!(off < 1e-4, "{off} {points:?}");
            let path = Path::through(&points);
            for (point, stop) in points.iter().zip(&path.stops) {
                assert_eq!(path.place(*stop), *point);
            }
        }
        let (a, b) = ([0.0; 3], [40.0, 0.0, 0.0]);
        for points in [
            vec![a, b, a],
            vec![a, b, [0.0, 0.0, 0.01]],
            vec![a, a, b, b, [1.0, 2.0, 3.0]],
        ] {
            let off = worst(&points);
            assert!(off < 1e-4, "{off} {points:?}");
        }
    }

    #[test]
    fn points_at_one_place_are_one_corner_and_two_make_a_straight_line() {
        let (a, b) = ([1.0, 2.0, 3.0], [4.0, 6.0, 3.0]);
        let path = Path::through(&[a, a, b, b]);
        assert_eq!((path.stops.len(), path.bends.len()), (4, 1));
        assert_eq!((path.stops[1], path.stops[2]), (0.0, path.length()));
        assert!((path.length() - 5.0).abs() < 1e-12);
        for (s, expected) in [(1.25, [1.75, 3.0, 3.0]), (-5.0, [-2.0, -2.0, 3.0])] {
            assert!(length(subtract(path.place(s), expected)) < 1e-9);
        }
        let point = Path::through(&[a, a]);
        assert_eq!((point.length(), point.place(7.0)), (0.0, a));
    }
}
