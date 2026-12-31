//! The way through some points, walked by metres. It is a centripetal Catmull-Rom curve, and
//! goes as somebody said through the points that are a corner or have handles of their own.
//! Unless they say so, it is never higher or lower between two points than both of them.

use kino_document::Point;
use kino_math::{Bezier, add, length, on_curve, sqrt, subtract, unit};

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

/// With handles made by hand a curve can turn as sharply as it likes, and more sharply than
/// others where its climb is held back. There a piece is measured in halves as long as that makes
/// a difference of so many metres, but not deeper than this.
const FINE: f64 = 1e-6;
const DEEP: u32 = 12;

/// The places of some points without repetitions, and how the way goes through each.
pub struct Corners {
    places: Vec<[f64; 3]>,
    /// Which of them each point is.
    pub which: Vec<usize>,
    /// How far from there the handles are, on the way in and out, and whether the curve can turn
    /// sharply because of them.
    pub handles: Vec<[([f64; 3], bool); 2]>,
}

pub struct Path {
    /// How far along the path each of the points is that it was made of.
    pub stops: Vec<f64>,
    /// Those points without repetitions, each with how far along it is.
    corners: Vec<([f64; 3], f64)>,
    /// What lies between them.
    bends: Vec<Bend>,
    /// Which of those do not go straight up or down.
    level: Vec<usize>,
}

/// The curve from one corner to the next, over `u` from 0 to 1.
struct Bend {
    points: Bezier,
    /// Whether it can turn sharply.
    free: bool,
    /// How long it is up to the beginning of each piece, and as a whole.
    lengths: [f64; PIECES + 1],
}

impl Corners {
    /// Those of at least one point. Where several are at one place, the way comes in as the first
    /// one says and goes out as the last one does.
    pub fn of(points: &[Point]) -> Self {
        let mut places: Vec<[f64; 3]> = Vec::new();
        let mut which = Vec::new();
        let mut ends: Vec<[&Point; 2]> = Vec::new();
        for point in points {
            let same = |last: &[f64; 3]| length(subtract(point.p, *last)) < SAME;
            if places.last().is_some_and(same) {
                ends[places.len() - 1][1] = point;
            } else {
                places.push(point.p);
                ends.push([point; 2]);
            }
            which.push(places.len() - 1);
        }
        let ways = places.windows(2).map(|two| subtract(two[1], two[0]));
        // Square roots of the distances: with these the curve never makes a loop of its own.
        let steps: Vec<([f64; 3], f64)> = ways.map(|way| (way, sqrt(length(way)))).collect();
        // Which way and how fast it goes through a corner, and whether its climb was held back.
        // At an end it goes straight to the neighbour, as if a mirrored one stood on the other
        // side.
        let through = |corner: usize| match (corner.checked_sub(1), steps.get(corner)) {
            (Some(before), Some((b, next))) => {
                let (a, last) = steps[before];
                let mut way =
                    [0, 1, 2].map(|i| a[i] / last - (a[i] + b[i]) / (last + next) + b[i] / next);
                let like = way[1];
                way[1] = climb(like, [a[1] / last, b[1] / next]);
                (way, way[1] != like)
            }
            (Some(only), None) => (steps[only].0.map(|x| x / steps[only].1), false),
            (None, Some((way, step))) => (way.map(|x| x / step), false),
            (None, None) => ([0.0; 3], false),
        };
        let handle = |corner: usize, out: bool| {
            let [first, last] = ends[corner];
            // Backwards on the way in.
            let (point, by_hand, next, sign) = if out {
                (last, last.out, Some(corner), 1.0)
            } else {
                (first, first.r#in, corner.checked_sub(1), -1.0)
            };
            let by_hand = by_hand.filter(|_| point.shape == "free");
            if let Some(by_hand) = by_hand {
                return (by_hand, true);
            }
            match next.and_then(|step| steps.get(step)) {
                Some((way, _)) if ["corner", "free"].contains(&&*point.shape) => {
                    (way.map(|x| sign * (x / 3.0)), false)
                }
                Some((_, step)) => {
                    let (way, held) = through(corner);
                    (way.map(|x| sign * (x * step / 3.0)), held)
                }
                None => ([0.0; 3], false),
            }
        };
        let both = (0..places.len()).map(|corner| [false, true].map(|out| handle(corner, out)));
        let handles = both.collect();
        Self {
            places,
            which,
            handles,
        }
    }
}

/// How fast it climbs through a corner, when it would like to climb by `like` and the lines
/// before and after it do by these. It is level on top of a hill and at the bottom of a valley,
/// and elsewhere so slow that both handles end between the heights of their two points: then so
/// does the whole curve.
fn climb(like: f64, [a, b]: [f64; 2]) -> f64 {
    // What is not a number is level as well.
    if !((a > 0.0 && b > 0.0) || (a < 0.0 && b < 0.0)) {
        return 0.0;
    }
    let most = 3.0 * if a.abs() < b.abs() { a.abs() } else { b.abs() };
    if like.abs() > most {
        most.copysign(a)
    } else {
        like
    }
}

impl Path {
    /// The path through at least one point.
    pub fn through(points: &[Point]) -> Self {
        let corners = Corners::of(points);
        let places = &corners.places;
        let mut path = Self {
            stops: Vec::new(),
            corners: vec![(places[0], 0.0)],
            bends: Vec::new(),
            level: Vec::new(),
        };
        let mut far = 0.0;
        for i in 1..places.len() {
            let [start, end] = [places[i - 1], places[i]];
            let ((out, a), (into, b)) = (corners.handles[i - 1][1], corners.handles[i][0]);
            let bend = Bend::new([start, add(start, out), add(end, into), end], a || b);
            far += bend.lengths[PIECES];
            if bend
                .points
                .iter()
                .any(|p| [p[0], p[2]] != [start[0], start[2]])
            {
                path.level.push(path.bends.len());
            }
            path.bends.push(bend);
            path.corners.push((end, far));
        }
        path.stops = corners.which.iter().map(|i| path.corners[*i].1).collect();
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
            Some(bend) => on_curve(&bend.points, bend.after(s - far)),
            None => {
                let way = unit(self.way(s)).unwrap_or_default();
                add(corner, way.map(|x| x * (s - far)))
            }
        }
    }

    /// Where on the curve that begins at this one of those points it is after `s` metres, from 0
    /// to 1.
    pub fn part(&self, point: usize, s: f64) -> f64 {
        let far = self.stops[point];
        let after = self.corners.partition_point(|(_, corner)| *corner <= far);
        // Points that are endlessly far apart make a length that is not a number.
        let bend = after.checked_sub(1).and_then(|at| self.bends.get(at));
        bend.map_or(0.0, |bend| bend.after(s - far))
    }

    /// Its short pieces from the bend on in which `from` is until `to`: after how many metres each
    /// begins, and which way it goes. It goes straight on before its beginning and after its end.
    pub fn pieces(&self, from: f64, to: f64) -> Vec<(f64, [f64; 3])> {
        let mut all = Vec::new();
        let bend = self.corners.partition_point(|(_, far)| *far <= from);
        if bend == 0 {
            all.push((from, self.way(0.0)));
        }
        for at in bend.saturating_sub(1)..self.bends.len() {
            let (bend, far) = (&self.bends[at], self.corners[at].1);
            if far >= to {
                return all;
            }
            for (i, way) in bend.ways().into_iter().enumerate() {
                all.push((far + bend.lengths[i * PIECES / 8], way));
            }
        }
        all.push((self.length(), self.way(self.length())));
        all
    }

    /// How far the last piece before the bend of `s` is turned, of which `side` can say that, or
    /// else the first one from there on.
    pub fn turned(&self, s: f64, side: impl Fn(&[f64; 3]) -> Option<f64>) -> Option<f64> {
        let bend = self.corners.partition_point(|(_, far)| *far <= s);
        let before = self.level.partition_point(|at| at + 1 < bend);
        for at in self.level[..before].iter().rev() {
            if let Some(is) = self.bends[*at].ways().iter().rev().find_map(&side) {
                return Some(is);
            }
        }
        let mut after = self.level[before..].iter();
        after.find_map(|at| self.bends[*at].ways().iter().find_map(&side))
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

/// Whether measuring the two halves of a piece is not the same as measuring the whole of it.
fn differs(whole: f64, [a, b]: [f64; 2]) -> bool {
    // Very long ones are never as exact as that. Nor is what is not a number.
    (a + b - whole).abs() > FINE + whole * 1e-12
}

impl Bend {
    fn new(points: Bezier, free: bool) -> Self {
        let mut bend = Self {
            points,
            free,
            lengths: [0.0; PIECES + 1],
        };
        for piece in (0..PIECES).step_by(2) {
            let [from, middle, to] = [0, 1, 2].map(|i| (piece + i) as f64 / PIECES as f64);
            let mut two = [bend.looked(from, middle), bend.looked(middle, to)];
            if free && differs(bend.looked(from, to), two) {
                two = [
                    bend.finely(from, middle, two[0], DEEP),
                    bend.finely(middle, to, two[1], DEEP),
                ];
            }
            bend.lengths[piece + 1] = bend.lengths[piece] + two[0];
            bend.lengths[piece + 2] = bend.lengths[piece + 1] + two[1];
        }
        bend
    }

    /// Which way it goes in the middle of each of eight pieces.
    fn ways(&self) -> [[f64; 3]; 8] {
        std::array::from_fn(|piece| self.way((piece as f64 + 0.5) / 8.0))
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
        let whole = self.looked(from, to);
        if self.free {
            self.finely(from, to, whole, DEEP)
        } else {
            whole
        }
    }

    /// The same, when `whole` is what it looks like.
    fn finely(&self, from: f64, to: f64, whole: f64, deep: u32) -> f64 {
        let middle = (from + to) / 2.0;
        let (a, b) = (self.looked(from, middle), self.looked(middle, to));
        if deep == 0 || !differs(whole, [a, b]) {
            return a + b;
        }
        self.finely(from, middle, a, deep - 1) + self.finely(middle, to, b, deep - 1)
    }

    fn looked(&self, from: f64, to: f64) -> f64 {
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

    fn all(places: &[[f64; 3]]) -> Vec<Point> {
        let point = |p: &[f64; 3]| Point {
            p: *p,
            ..Point::default()
        };
        places.iter().map(point).collect()
    }

    /// The longest way between a place on the path and where it is when the path is measured
    /// in 4096 pieces instead of 32.
    fn worst(points: &[[f64; 3]]) -> f64 {
        const FINE: usize = 4096;
        let path = Path::through(&all(points));
        let (mut worst, mut far) = (0.0, 0.0);
        for bend in &path.bends {
            for i in 0..FINE {
                let [from, to] = [i, i + 1].map(|i| i as f64 / FINE as f64);
                far += bend.length(from, to);
                // Around the corners nearly all, elsewhere some of them.
                if i % 37 == 0 || !(8..FINE - 8).contains(&i) {
                    let off = length(subtract(path.place(far), on_curve(&bend.points, to)));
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
            let path = Path::through(&all(&points));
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
        let path = Path::through(&all(&[a, a, b, b]));
        assert_eq!((path.stops.len(), path.bends.len()), (4, 1));
        assert_eq!((path.stops[1], path.stops[2]), (0.0, path.length()));
        assert!((path.length() - 5.0).abs() < 1e-12);
        for (s, expected) in [(1.25, [1.75, 3.0, 3.0]), (-5.0, [-2.0, -2.0, 3.0])] {
            assert!(length(subtract(path.place(s), expected)) < 1e-9);
        }
        let point = Path::through(&all(&[a, a]));
        assert_eq!((point.length(), point.place(7.0)), (0.0, a));
    }
}
