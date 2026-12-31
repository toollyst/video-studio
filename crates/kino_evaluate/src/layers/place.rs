//! Where something is along each axis on its own: what the keys say at a moment, and others that
//! say the same from somewhere else.

use kino_document::{Axes, Calc, Handle, Key, Layer, Point};
use kino_math::{Time, length, subtract};

use crate::layers::bake::{path_in, slope};
use crate::layers::fit::{
    CLOSE, LOOK, Part, Piece, between_ends, fine_between, keys_of, often, parts_of, split,
};
use crate::layers::keys::number_at;
use crate::way::Track;

/// Where the keys have it at `time`. An axis without any is where `still` is. `sorted` is as for
/// the keys of any value.
#[must_use]
pub fn places_at(axes: &Axes, still: [f64; 3], time: Time, sorted: bool) -> [f64; 3] {
    let mut p = still;
    for (p, axis) in p.iter_mut().zip(axes.all()) {
        *p = number_at(&axis.keys, time, sorted).unwrap_or(*p);
    }
    p
}

/// Where one layer has something, whatever the others say and however much of it counts.
pub struct Goes<'a> {
    points: &'a [Point],
    track: Track,
    axes: Option<&'a Axes>,
    still: [f64; 3],
    calc: &'a Calc,
}

impl<'a> Goes<'a> {
    /// `still` is where it is along an axis without keys. `None` when the layer does not say that
    /// with a path or with keys.
    #[must_use]
    pub fn of(layer: &'a Layer, still: [f64; 3], calc: &'a Calc) -> Option<Self> {
        let (points, axes) = (path_in(layer), layer.going());
        (axes.is_some() || !points.is_empty()).then(|| Self {
            points,
            track: Track::of(points),
            axes,
            still,
            calc,
        })
    }

    /// At a moment of its own time.
    #[must_use]
    pub fn at(&self, t: i64) -> [f64; 3] {
        let time = Time::from_flicks(t);
        if let Some(axes) = self.axes {
            return places_at(axes, self.still, time, false);
        }
        let is = self.track.walk(self.points, self.calc, time);
        is.map_or(self.still, |(_, path, (s, _))| path.place(s))
    }
}

/// What to do with the keys of each axis: how many times as much it is, and how much more.
type Row = (usize, f64, f64);

/// How every axis comes from one alone. `None` when one of them comes from more than one.
fn rows(to: &dyn Fn([f64; 3]) -> [f64; 3]) -> Option<[Row; 3]> {
    let none = to([0.0; 3]);
    let one = |j: usize| subtract(to([0, 1, 2].map(|i| f64::from(u8::from(i == j)))), none);
    let all = [one(0), one(1), one(2)];
    let largest = none.iter().fold(1.0, |most: f64, x| most.max(x.abs()));
    let least = 1e-12 * largest;
    let mut rows = [(0, 0.0, 0.0); 3];
    for (i, row) in rows.iter_mut().enumerate() {
        let some: Vec<usize> = (0..3).filter(|j| all[*j][i].abs() > least).collect();
        let j = match some[..] {
            [] => i,
            [j] => j,
            _ => return None,
        };
        let much = all[j][i];
        // Less is only rounding.
        let much = if (much - 1.0).abs() <= least {
            1.0
        } else {
            much
        };
        *row = (j, if some.is_empty() { 0.0 } else { much }, none[i]);
    }
    Some(rows)
}

/// How the same place is said from somewhere else.
pub struct Elsewhere<'a> {
    /// Leads there. It takes what is straight to what is straight.
    pub to: &'a dyn Fn([f64; 3]) -> [f64; 3],
    /// Where an axis without keys is before that, and where one is afterwards.
    pub still: [[f64; 3]; 2],
    /// How many meters it can be off in between, when an axis comes from more than one.
    pub off: f64,
    /// How numbers are written that only are more or less than before.
    pub round: fn([f64; 3]) -> [f64; 3],
}

/// The same way as seen from somewhere else. When each axis comes from one alone, its keys stay
/// what they are, only that they say so many times as much, and so much more.
#[must_use]
pub fn axes_elsewhere(axes: &Axes, by: &Elsewhere) -> Axes {
    let Some(first) = axes.moments().min() else {
        return axes.clone();
    };
    let Some(rows) = rows(by.to) else {
        return anew(axes, by);
    };
    let round = |x: f64| (by.round)([x; 3])[0];
    let mut new = axes.clone();
    for (i, axis) in new.all_mut().into_iter().enumerate() {
        let (from, much, more) = rows[i];
        let was = &axes.all()[from].keys;
        let v = |v: f64| {
            if (much, more) == (1.0, 0.0) {
                v
            } else {
                round(much * v + more)
            }
        };
        let handle = |is: &Option<Handle<f64>>| {
            is.as_ref().map(|is| Handle {
                v: if much == 1.0 {
                    is.v
                } else {
                    round(much * is.v)
                },
                ..is.clone()
            })
        };
        axis.keys = was
            .iter()
            .map(|key| Key {
                v: v(key.v),
                r#in: handle(&key.r#in),
                out: handle(&key.out),
                ..key.clone()
            })
            .collect();
        let stands = much * by.still[0][from] + more;
        if was.is_empty() && (stands - by.still[1][i]).abs() > 1e-9 {
            axis.keys = vec![Key {
                t: first,
                v: stands,
                ..Key::default()
            }];
        }
    }
    new
}

/// The same when an axis comes from more than one of them, so that their keys are not enough.
fn anew(axes: &Axes, by: &Elsewhere) -> Axes {
    let at = |t: i64| (by.to)(places_at(axes, by.still[0], Time::from_flicks(t), false));
    let mut times: Vec<i64> = axes.moments().map(Time::flicks).collect();
    kino_math::sort_by(&mut times, |a, b| a.cmp(b));
    times.dedup_by(|a, b| *a - *b < CLOSE);
    let look = match times[..] {
        [first, .., last] => often(first, last, 500_000),
        _ => LOOK,
    };
    let piece = |[a, b]: [i64; 2]| Piece {
        t: [a, b],
        v: [at(a), at(b)],
        slopes: [slope(&at, a, b), slope(&at, b, a)],
        shape: "free",
    };
    let mut all: Vec<Piece<3>> = Vec::new();
    for part in parts_of(&times, by.off, &at) {
        match part {
            Part::Jumps(ends) => all.push(Piece {
                shape: "jump",
                ..Piece::waits(ends, ends.map(at))
            }),
            Part::Waits(ends) => all.push(Piece::waits(ends, ends.map(at))),
            Part::Goes(ends) => {
                let ends = split(vec![(ends, false)], &mut |(ends, _)| {
                    let is = piece(ends);
                    let mut worst = (by.off, None);
                    for t in between_ends(ends, look) {
                        let off = length(subtract(is.at(t), at(t)));
                        if off > worst.0 {
                            worst = (off, Some(t));
                        }
                    }
                    let t = fine_between(ends, worst.1?)?;
                    Some(vec![([ends[0], t], false), ([t, ends[1]], false)])
                });
                all.extend(ends.into_iter().map(|(ends, _)| piece(ends)));
            }
        }
    }
    let first = (times[0], at(times[0]));
    let stays = by.still[1];
    let mut new = axes.clone();
    for (i, axis) in new.all_mut().into_iter().enumerate() {
        axis.keys = one_of(first, &all, i, stays[i]);
    }
    if !new.say_something() {
        // One that says nothing at all would let another layer say it.
        new.x.keys = keys_of(first, &[], &|v| v[0]);
    }
    new
}

/// The keys of one axis, or none when it never leaves `stays`. One that only waits has one.
pub(crate) fn one_of(
    first: (i64, [f64; 3]),
    all: &[Piece<3>],
    i: usize,
    stays: f64,
) -> Vec<Key<f64>> {
    let (from, largest) = (first.1[i], first.1[i].abs().max(1.0));
    let same = |x: f64| (x - from).abs() <= 1e-9 * largest;
    let level = |piece: &Piece<3>| {
        let long = (piece.t[1] - piece.t[0]) as f64;
        // One that waits has none.
        let steep = piece.slopes.iter().any(|by| (by[i] * long).abs() > 1e-9);
        !steep && piece.v.iter().all(|v| same(v[i]))
    };
    if !all.iter().all(level) {
        return keys_of(first, all, &|v| v[i]);
    }
    if same(stays) {
        return Vec::new();
    }
    keys_of(first, &[], &|v| v[i])
}
