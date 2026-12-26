//! Turns as three angles in degrees, each around one axis.

use crate::{Quat, atan2, cos, dot, length, sin, sqrt, unit};

/// In which order the three axes turn, the outermost one first. "YXZ" means q = Ry * Rx * Rz: z
/// is applied to the object first, y last. Same as three.js; USD, Maya and Blender call this ZXY.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AxisOrder([usize; 3]);

impl Default for AxisOrder {
    fn default() -> Self {
        Self([1, 0, 2])
    }
}

/// Less than this is only rounding, where two axes lie on each other.
const NOTHING: f64 = 1e-13;

impl AxisOrder {
    /// All six, by their names.
    pub const ALL: [(&str, Self); 6] = [
        ("XYZ", Self([0, 1, 2])),
        ("XZY", Self([0, 2, 1])),
        ("YXZ", Self([1, 0, 2])),
        ("YZX", Self([1, 2, 0])),
        ("ZXY", Self([2, 0, 1])),
        ("ZYX", Self([2, 1, 0])),
    ];

    /// `None` when there is none with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        Some(all.find(|(is, _)| *is == name)?.1)
    }

    /// Its three letters.
    #[must_use]
    pub fn name(self) -> &'static str {
        let mut all = Self::ALL.into_iter();
        all.find(|(_, is)| *is == self).map_or("", |(name, _)| name)
    }

    /// Whether the outermost axis is the one that points up. Then it alone says how far something
    /// is turned to the side.
    #[must_use]
    pub fn turns_aside_last(self) -> bool {
        self.0[0] == 1
    }

    /// The turn by the angles around x, y and z, whatever the order is.
    #[must_use]
    pub fn turn(self, e: [f64; 3]) -> Quat {
        let [i, j, k] = self.0.map(|axis| {
            // Twice around is the same turn, to the last digit.
            let half = (e[axis] % 720.0).to_radians() / 2.0;
            let mut q = [0.0, 0.0, 0.0, cos(half)];
            q[axis] = sin(half);
            Quat(q)
        });
        i * j * k
    }

    /// So much of the turn by these angles, all three as one. It counts how often they go around:
    /// half of 420 degrees around one axis is 210, and not half of the 60 that this looks like.
    #[must_use]
    pub fn part(self, e: [f64; 3], much: f64) -> Quat {
        let whole = self.turn(e);
        if much == 1.0 {
            return whole;
        }
        if e.iter().filter(|angle| **angle != 0.0).count() < 2 {
            return self.turn(e.map(|angle| angle * much));
        }
        let Quat([x, y, z, w]) = whole;
        // From 0 to 360, and that goes on where the angles do.
        let far = 2.0 * atan2(length([x, y, z]), w).to_degrees();
        let own = Some([x, y, z]).filter(|axis| length(*axis) > NOTHING);
        let Some(axis) = own.and_then(unit).or_else(|| unit(e)) else {
            return whole;
        };
        let far = far + 720.0 * ((dot(e, axis) - far) / 720.0).round();
        let half = (far * much % 720.0).to_radians() / 2.0;
        let [x, y, z] = axis.map(|x| x * sin(half));
        Quat([x, y, z, cos(half)])
    }

    /// The angles of a turn: a right angle at most around the middle axis, half a turn around the
    /// others. Where two axes lie on each other, all of it is around the outer one.
    #[must_use]
    pub fn read(self, q: Quat) -> [f64; 3] {
        let [i, _, k] = self.0;
        let mut e = self.angles(q, 0.0);
        for axis in [i, k] {
            e[axis] = nearest(e[axis], 0.0);
        }
        e
    }

    /// The same turn in the angles that are the nearest to `last`, which can go around often.
    #[must_use]
    pub fn near(self, q: Quat, last: [f64; 3]) -> [f64; 3] {
        let [i, j, k] = self.0;
        let one = self.angles(q, last[k]);
        let mut two = one.map(|angle| angle + 180.0);
        two[j] = 180.0 - one[j];
        let [one, two] = [one, two].map(|e| [0, 1, 2].map(|axis| nearest(e[axis], last[axis])));
        let far = |e: [f64; 3]| -> f64 { [i, j, k].iter().map(|a| (e[*a] - last[*a]).abs()).sum() };
        if far(two) < far(one) { two } else { one }
    }

    /// `inner` is the angle around the innermost axis where two axes lie on each other: there only
    /// both together say something.
    fn angles(self, q: Quat, inner: f64) -> [f64; 3] {
        let [i, j, k] = self.0;
        // Whether the three axes come in the order x, y, z, from any of them on.
        let sign = if (i + 1) % 3 == j { 1.0 } else { -1.0 };
        let Quat(q) = q.unit().unwrap_or(Quat([0.0, 0.0, 0.0, 1.0]));
        let (w, x, y, z) = (q[3], q[i], q[j], q[k] * sign);
        // The middle one is half a right angle off, and the others are added and taken away.
        let long = |a: f64, b: f64| sqrt(a * a + b * b);
        let both = [long(w + y, x + z), long(w - y, x - z)];
        let plus = atan2(x + z, w + y).to_degrees();
        let minus = atan2(x - z, w - y).to_degrees();
        let mut e = [0.0; 3];
        e[j] = 2.0 * atan2(both[0], both[1]).to_degrees() - 90.0;
        (e[i], e[k]) = if both[0] <= NOTHING {
            (2.0 * minus + sign * inner, inner)
        } else if both[1] <= NOTHING {
            (2.0 * plus - sign * inner, inner)
        } else {
            (plus + minus, sign * (plus - minus))
        };
        e
    }

    /// How much two of the axes lie on each other with these angles: from 0 when all three are at
    /// right angles to 100 when one of them does nothing new.
    #[must_use]
    pub fn overlap(self, e: [f64; 3]) -> f64 {
        let middle = (e[self.0[1]] % 180.0).abs();
        let up = if middle > 90.0 {
            180.0 - middle
        } else {
            middle
        };
        up / 90.0 * 100.0
    }
}

/// The same angle, half a turn from `to` at most.
fn nearest(angle: f64, to: f64) -> f64 {
    angle - ((angle - to) / 360.0).round() * 360.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{length, subtract};

    /// Random numbers from 0 to 1 that are the same in every run (SplitMix64).
    struct Dice(u64);

    impl Dice {
        fn part(&mut self) -> f64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((x ^ (x >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
        }
        fn within(&mut self, far: f64) -> f64 {
            (self.part() * 2.0 - 1.0) * far
        }
    }

    fn apart(a: Quat, b: Quat) -> f64 {
        let both = |sign: f64| {
            let all = a.0.iter().zip(b.0).map(|(a, b)| (a - b * sign).abs());
            all.fold(0.0, |most, one| if one <= most { most } else { one })
        };
        let [same, other] = [both(1.0), both(-1.0)];
        if same < other { same } else { other }
    }

    #[test]
    fn a_million_turns_come_back() {
        let mut dice = Dice(40);
        let mut worst = [0.0_f64; 6];
        for round in 0..1_000_000 {
            let (_, order) = AxisOrder::ALL[round % 6];
            let q = if round % 4 == 0 {
                // Right where two axes lie on each other, or close to it.
                let mut e = [0; 3].map(|_| dice.within(180.0));
                let off = [0.0, 1e-13, 1e-9, 1e-6, 1e-3][round / 4 % 5];
                e[order.0[1]] = if dice.part() < 0.5 { 90.0 } else { -90.0 } + dice.within(off);
                order.turn(e)
            } else {
                let q = Quat([0; 4].map(|_| dice.within(1.0)));
                q.unit().unwrap()
            };
            let last = [0; 3].map(|_| dice.within(2000.0));
            for e in [order.read(q), order.near(q, last)] {
                assert!(e.iter().all(|x| x.is_finite()), "{q:?} {e:?}");
                let far = apart(order.turn(e), q);
                worst[round % 6] = worst[round % 6].max(far);
            }
        }
        assert!(worst.iter().all(|far| *far < 1e-12), "{worst:?}");
    }

    #[test]
    fn the_outermost_axis_has_the_first_letter() {
        let there = |name: &str, p: [f64; 3], to: [f64; 3]| {
            let q = AxisOrder::named(name).unwrap().turn([90.0, 90.0, 0.0]);
            let far = length(subtract(q.turn(p), to));
            assert!(far < 1e-12, "{name} {p:?} {:?}", q.turn(p));
        };
        // Around x y goes to z, and around y z goes to x.
        there("YXZ", [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
        there("YXZ", [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]);
        // First around y, which leaves y where it is, then around x.
        there("ZXY", [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        there("ZXY", [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        for (name, order) in AxisOrder::ALL {
            assert_eq!((order.name(), AxisOrder::named(name)), (name, Some(order)));
        }
        assert_eq!(AxisOrder::named("xyz"), None);
        assert_eq!(AxisOrder::default().name(), "YXZ");
    }

    #[test]
    fn what_goes_on_is_read_on() {
        let mut dice = Dice(41);
        let mut worst = 0.0_f64;
        for round in 0..1000 {
            let (_, order) = AxisOrder::ALL[round % 6];
            // Slow waves, which stay away from where two axes lie on each other.
            let waves = [0; 3].map(|_| [dice.within(1440.0), dice.within(1.0), dice.within(3.0)]);
            let turns = (dice.within(4.0)).round() * 180.0;
            let at = |t: f64| {
                let mut e = waves.map(|[far, from, fast]| far * sin(from + fast * t));
                let middle = order.0[1];
                let [far, from, fast] = waves[middle];
                e[middle] = turns + 85.0 * far / 1440.0 * sin(from + fast * t);
                e
            };
            let mut last = at(0.0);
            // No axis goes further than 45 degrees in one step.
            for n in 1..=200 {
                let e = at(f64::from(n) / 200.0);
                last = order.near(order.turn(e), last);
                let far = (0..3).map(|i| (e[i] - last[i]).abs());
                worst = far.fold(worst, f64::max);
            }
        }
        assert!(worst < 1e-6, "{worst}");
    }

    #[test]
    fn where_two_axes_lie_on_each_other_the_inner_one_stays() {
        let order = AxisOrder::default();
        let q = order.turn([90.0, 30.0, 20.0]);
        let e = order.near(q, [90.0, 35.0, 20.0]);
        assert!(length(subtract(e, [90.0, 30.0, 20.0])) < 1e-12, "{e:?}");
        let is =
            [0.0, 45.0, 90.0, 135.0, -90.0, 1260.0, 495.0].map(|x| order.overlap([x, 7.0, 9.0]));
        assert_eq!(is, [0.0, 50.0, 100.0, 50.0, 100.0, 0.0, 50.0]);
    }
    #[test]
    fn a_part_of_a_turn_is_as_much_of_it() {
        let mut dice = Dice(42);
        for round in 0..10_000 {
            let (_, order) = AxisOrder::ALL[round % 6];
            let mut e = [0; 3].map(|_| dice.within(1440.0));
            if round % 3 == 0 {
                e = [e[0], 0.0, 0.0];
            }
            let part = |much| order.part(e, much);
            assert_eq!(part(1.0), order.turn(e));
            // The sign is the same, too: it does not go the other way round.
            for (a, b) in [
                (part(0.5) * part(0.5), part(1.0)),
                (part(0.3) * part(0.7), part(1.0)),
            ] {
                let far = a.0.iter().zip(b.0).map(|(a, b)| (a - b).abs());
                assert!(far.fold(0.0, f64::max) < 1e-9, "{e:?}");
            }
            assert!(apart(part(-1.0) * part(1.0), Quat([0.0, 0.0, 0.0, 1.0])) < 1e-9);
        }
        let order = AxisOrder::default();
        let half = order.part([0.0, 0.0, 420.0], 0.5);
        assert!(apart(half, order.turn([0.0, 0.0, 210.0])) < 1e-12);
        // All that is left of a whole time around is the way that the angles go.
        for e in [
            [360.0; 3],
            [720.0, 0.0, 360.0],
            [0.0; 3],
            [1e-15, 1e-15, 0.0],
        ] {
            let half = order.part(e, 0.5);
            assert!(apart(half * half, order.turn(e)) < 1e-9, "{e:?} {half:?}");
        }
    }
}
