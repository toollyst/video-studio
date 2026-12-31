//! Which way something looks: along its path, or at something.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use kino_document::{Along, Facing, Layer, LookAt, Turn, TurnAxes};
use kino_math::{AxisOrder, Quat, atan2, cos, cross, dot, length, sin, sqrt, subtract, unit};

use crate::way::path::{Path, SAME};

/// Three directions, or what a turn does to the three axes.
pub type Axes = [[f64; 3]; 3];

/// Less than this to the side of a way of one metre is straight up or down. What is left of
/// it then is rounding, and would point anywhere.
pub const STEEP: f64 = 1e-6;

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
    /// As its three angles say, each at its moments.
    Turned(&'a TurnAxes),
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
            _ => layer.turning().map_or(Self::Still, Self::Turned),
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

/// As it stands when nothing turned it.
const LEVEL: Quat = Quat([0.0, 0.0, 0.0, 1.0]);

/// Half a turn to the side.
const AROUND: Quat = Quat([0.0, 1.0, 0.0, 0.0]);

/// How far something turns to the left or right from `old` to `new`, however it leans in either.
/// And whether what looks where its path goes would turn around by that, because it leans so far
/// that `new` is read in the other way than `old`.
#[must_use]
pub fn turned_aside(old: Quat, new: Quat) -> (Quat, bool) {
    let [from, to] = [old, new].map(|q| heading(q, LEVEL));
    let drawn = to * from.back();
    let up = |q: Quat| q.unit().is_some_and(|q| straight(from_above(q)));
    let turn = match [old, new].map(up) {
        [false, true] => {
            let [from, to] = around(old, new);
            to * from.back()
        }
        [true, false] => {
            let [to, from] = around(new, old);
            to * from.back()
        }
        // There the x axis says how far, and there is nothing to choose.
        [true, true] => drawn,
        _ => {
            let Quat([_, y, _, w]) = drawn;
            let off = nearest(2.0 * atan2(y, w) - aside(old, new));
            if off.abs() > FRAC_PI_2 {
                drawn * AROUND
            } else {
                drawn
            }
        }
    };
    // Half a turn, or nothing. From a direction without a length there is neither.
    let Quat([_, y, _, w]) = drawn * turn.back();
    (turn, w.abs() < 1e-6 * y.abs())
}

/// How far it turns to the left. Both can be read in two ways, and it is the same whichever of
/// them is taken for `old`. For `new` it is the one that changes the three angles less in all:
/// whoever changes one of them by half a turn at most always gets that.
fn aside(old: Quat, new: Quat) -> f64 {
    let ([x, y, z], [to_x, to_y, to_z]) = (angles(old), angles(new));
    let [y, z] = [to_y - y, to_z - z].map(nearest);
    let same = y.abs() + (to_x - x).abs() + z.abs();
    let other = 3.0 * PI - y.abs() - (to_x + x).abs() - z.abs();
    if same <= other { y } else { y + PI }
}

/// How far `q` turns around x, y and z, first around z, then x, then y. Around x it is a right
/// angle at most. Straight up or down all of the rest is around y.
fn angles(q: Quat) -> [f64; 3] {
    let Some([x, y, z]) = q.to_axes() else {
        return [0.0; 3];
    };
    let up = atan2(-z[1], level(z));
    if straight([z[0], z[2]]) {
        return [up, atan2(-x[2], x[0]), 0.0];
    }
    [up, left(z), atan2(x[1], y[1])]
}

/// How far the two are turned to the left or right, where `up` looks straight up or down. There
/// turning around y and around z is the same, and only `q` says how much of it is around z.
fn around(q: Quat, up: Quat) -> [Quat; 2] {
    let left = heading(q, LEVEL);
    let Quat([x, y, z, w]) = left.back() * q;
    // First around z, then x. Upside down, z and w are nothing but rounding.
    let [z, w] = if z * z + w * w > x * x + y * y {
        [z, w]
    } else {
        [-y, x]
    };
    let roll = Quat([0.0, 0.0, z, w]).unit().unwrap_or(LEVEL);
    [left, heading(up * roll.back(), left)]
}

/// The three angles of something that looks where its path goes, before anybody wrote them down.
/// Both ways to read them are the same turn. This one is turned aside like [`heading`], so that it
/// goes on looking there when one of them changes.
#[must_use]
pub fn read_on_path(order: AxisOrder, q: Quat) -> [f64; 3] {
    let e = order.read(q);
    let turn = written_aside(&Turn::Angles(e, order));
    if turn.is_none_or(|turn| !is_half_a_turn(turn, heading(q, LEVEL))) {
        return e;
    }
    let other = |angle: f64| angle - 180.0_f64.copysign(angle);
    [-other(e[0]), other(e[1]), other(e[2])]
}

/// How much of a direction is to the left or right, when that is an angle that somebody wrote
/// down. In the usual order it is, and in the others it is found out.
#[must_use]
pub fn written_aside(is: &Turn) -> Option<Quat> {
    match is {
        Turn::Angles([_, y, _], order) if *order == AxisOrder::default() => {
            Some(order.turn([0.0, *y, 0.0]))
        }
        _ => None,
    }
}

/// Whether what looks where its path goes would look back when `old` is written like `new`,
/// which is the same direction.
#[must_use]
pub fn looks_back(old: &Turn, new: &Turn) -> bool {
    let [old, new] =
        [old, new].map(|is| written_aside(is).unwrap_or_else(|| heading(Quat(is.q()), LEVEL)));
    is_half_a_turn(old, new)
}

/// Whether two turns to the side are nearer to being opposite than to being the same.
fn is_half_a_turn(a: Quat, b: Quat) -> bool {
    let Quat([_, y, _, w]) = a * b.back();
    y.abs() > w.abs()
}

/// Where the z axis of what is turned like `q` points, seen from above.
fn from_above(Quat([x, y, z, w]): Quat) -> [f64; 2] {
    [2.0 * (x * z + w * y), w * w + z * z - x * x - y * y]
}

/// Whether that is straight up or down, to a thousandth of a degree.
fn straight([left, ahead]: [f64; 2]) -> bool {
    sqrt(left * left + ahead * ahead) < 1.75e-5
}

/// Only how far `q` is turned to the left or right: what is left of it without `x` and `z`, when
/// it turns first around z, then x, then y. The rest is how it leans. The same `q` can be read in
/// two ways, half a turn apart, and the one that leans less counts. When both lean as much,
/// because it stands on its head, `near` says which. What does not lean stays as it is, to the
/// last digit.
fn heading(q: Quat, near: Quat) -> Quat {
    let Some(Quat([x, y, z, w])) = q.unit().filter(|_| leans(q)) else {
        return q;
    };
    let mut side = from_above(Quat([x, y, z, w]));
    if straight(side) {
        // There its x axis says it.
        side = [2.0 * (w * y - x * z), 1.0 - 2.0 * (y * y + z * z)];
    }
    let off = |Quat([_, y, _, w])| side[0] * 2.0 * w * y + side[1] * (w * w - y * y);
    let own = off(Quat([x, y, z, w]));
    // Nothing is left of it on its head but rounding. It shrinks with the square of the angle.
    let off = if own.abs() <= 1e-20 { off(near) } else { own };
    let [left, ahead] = side.map(|part| if off < 0.0 { -part } else { part });
    let half = atan2(left, ahead) / 2.0;
    Quat([0.0, sin(half), 0.0, cos(half)])
}

fn leans(Quat([x, _, z, _]): Quat) -> bool {
    x != 0.0 || z != 0.0
}

/// How something stands without its path.
pub struct Still {
    pub q: Quat,
    /// How much of that is to the left or right, when somebody wrote it down. Otherwise it is
    /// found out.
    pub aside: Option<Quat>,
    /// What happens to a way in what it goes along with, when that does nothing to its shape.
    pub bend: Option<Axes>,
}

/// How something is turned after `s` metres that looks where its path goes. It leans on its way
/// like without a path, too, from the third formula on. `None` when the path says nothing.
pub fn on_path(
    calc: i64,
    path: &Path,
    s: f64,
    along: &Along,
    front: [f64; 3],
    Still { q, aside, bend }: Still,
) -> Option<Axes> {
    let lean = (calc >= 3 && leans(q)).then(|| aside.unwrap_or_else(|| heading(q, LEVEL)));
    let still = lean.unwrap_or(q).to_axes()?;
    let way = way(calc, path, s, along, apply(&still, front))?;
    let bent = bend.filter(|_| calc >= 4);
    let bent = bent.and_then(|bend| unit(apply(&bend, way)));
    let way = bent.unwrap_or(way);
    let on = turn(front, way, &still);
    match lean {
        Some(left) => Some((left.back() * q).to_axes()?.map(|axis| apply(&on, axis))),
        None => Some(on),
    }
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
