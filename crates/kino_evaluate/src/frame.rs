//! How things look from inside something that is turned, stretched and leans.

use kino_math::{add, cross, dot, length, pow, subtract};

use crate::way::facing::{Axes, apply};

/// What everything stands in that goes along with something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Where its middle is in the world, in metres.
    pub p: [f64; 3],
    /// Where its axes point, each with length 1.
    pub turn: Axes,
    /// What the sizes of all that it is in do to a direction of the world. `None` is nothing.
    pub stretch: Option<Axes>,
}

impl Frame {
    /// Its three axes in the world, each as long as a metre in it is there.
    #[must_use]
    pub fn axes(&self) -> Axes {
        let stretched = |by: Axes| times(&by, &self.turn);
        self.stretch.map_or(self.turn, stretched)
    }

    /// How long a metre in it is in the world, on average over all directions. What is flat has
    /// none, and counts as 1.
    #[must_use]
    pub fn metre(&self) -> f64 {
        let axes = self.axes();
        undone(&axes).map_or(1.0, |_| pow(volume(axes).abs(), 1.0 / 3.0))
    }

    /// Where a place in it is in the world.
    #[must_use]
    pub fn place(&self, inside: [f64; 3]) -> [f64; 3] {
        add(self.p, apply(&self.axes(), inside))
    }

    /// Where a place of the world is in it. `None` when it is flat.
    #[must_use]
    pub fn inside(&self, at: [f64; 3]) -> Option<[f64; 3]> {
        Some(apply(&undone(&self.axes())?, subtract(at, self.p)))
    }
}

/// Does `b` first, and then `a`.
#[must_use]
pub fn times(a: &Axes, b: &Axes) -> Axes {
    b.map(|axis| apply(a, axis))
}

/// Rows and columns swapped. For a turn that is the turn back.
#[must_use]
pub fn swapped(m: &Axes) -> Axes {
    [0, 1, 2].map(|row| m.map(|axis| axis[row]))
}

/// Something is flat when it is thinner than this in one direction, as a part of its largest
/// size. Less than that is only what was rounded off.
const FLAT: f64 = 1e-12;

fn largest(m: &Axes) -> f64 {
    m.iter().map(|axis| length(*axis)).fold(0.0, f64::max)
}

/// How much room there is in it, below 0 when it is mirrored.
#[must_use]
pub fn volume([x, y, z]: Axes) -> f64 {
    dot(x, cross(y, z))
}

/// What undoes it. `None` when something is flat in it, or a number is too large.
#[must_use]
pub fn undone(m: &Axes) -> Option<Axes> {
    let [x, y, z] = *m;
    let room = volume(*m);
    let rows = [cross(y, z), cross(z, x), cross(x, y)].map(|row| row.map(|x| x / room));
    // How far an axis is from the plane of the two others is 1 / the length of its row.
    let thin = largest(&rows) * largest(m) * FLAT;
    (thin < 1.0).then(|| swapped(&rows))
}

/// What the lean `[xy, xz, yz]` does.
#[must_use]
pub fn leaning([xy, xz, yz]: [f64; 3]) -> Axes {
    [[1.0, 0.0, 0.0], [xy, 1.0, 0.0], [xz, yz, 1.0]]
}

/// How something stands that does its size first, then leans, then turns, and is then stretched
/// by what it is in. What does nothing is left out, so that not even the last digit changes.
pub fn shaped(turn: &Axes, k: [f64; 3], size: [f64; 3], stretch: Option<&Axes>) -> Axes {
    let leant = if k == [0.0; 3] {
        *turn
    } else {
        times(turn, &leaning(k))
    };
    let own = [0, 1, 2].map(|i| leant[i].map(|x| x * size[i]));
    stretch.map_or(own, |stretch| times(stretch, &own))
}

/// A turn, a lean and a size that make this together, by Gram and Schmidt. What is mirrored gets
/// a size below 0 in one direction: the one that has the least to do with its `front`, which so
/// goes on being that. `None` when it is flat.
#[must_use]
pub fn apart(m: &Axes, front: [f64; 3]) -> Option<(Axes, [f64; 3], [f64; 3])> {
    let largest = largest(m);
    // How long what is left of one is, and the direction of that.
    let left = |axis: [f64; 3]| {
        let long = length(axis);
        let is_some = long > largest * FLAT && long.is_finite();
        is_some.then(|| (long, axis.map(|x| x / long)))
    };
    let without = |axis: [f64; 3], other: [f64; 3]| {
        let much = dot(axis, other);
        (much, subtract(axis, other.map(|x| x * much)))
    };
    let (a, x) = left(m[0])?;
    let (xy, rest) = without(m[1], x);
    let (b, y) = left(rest)?;
    let (xz, rest) = without(m[2], x);
    let (yz, rest) = without(rest, y);
    let (c, z) = left(rest)?;
    let (mut turn, mut size) = ([x, y, z], [a, b, c]);
    let mut lean = [xy / b, xz / c, yz / c];
    if volume(turn) < 0.0 {
        // Of two that have as little, the one that leaves it upright. On its head it would not be
        // clear how far it is turned to the side.
        let order = if turn[1][1] < 0.0 {
            [1, 0, 2]
        } else {
            [0, 2, 1]
        };
        let less = |best: usize, i: usize| {
            if front[i].abs() < front[best].abs() {
                i
            } else {
                best
            }
        };
        let side = order.into_iter().fold(order[0], less);
        turn[side] = turn[side].map(|x| -x);
        size[side] = -size[side];
        // The two leans that this direction is a part of.
        for i in (0..3).filter(|i| i + side != 2) {
            lean[i] = -lean[i];
        }
    }
    Some((turn, lean, size))
}
