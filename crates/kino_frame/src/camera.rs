use kino_math::{add, atan, cross, dot, sqrt, subtract, tan, unit};

use crate::{Exposure, Place, white_at};

/// Where a picture is taken from and with which lens. The only place that knows how a lens
/// turns directions into points of a picture.
///
/// `aspect` is always the width of the picture divided by its height. The picture is the largest
/// one with that ratio out of the middle of the sensor. Points go from (0, 0), top left, to
/// (1, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where it stands. Of `turn` only the direction counts, so a size does not bend the lens.
    pub place: Place,
    /// The focal length.
    pub focal_mm: f64,
    /// Width and height of the sensor.
    pub sensor_mm: [f64; 2],
    /// Whether all of the width of the sensor is seen, whatever the ratio of the picture is.
    pub all_across: bool,
    /// Nothing nearer than this many metres is seen.
    pub near: f64,
    /// How many metres from its sensor all is sharp, when somebody said that.
    pub focus_m: Option<f64>,
    /// How far beside what is straight ahead the middle of the picture lies, to the right and up,
    /// one metre ahead. It still looks the same way, so what is parallel stays so. That means
    /// nothing in a flat picture.
    pub shift: [f64; 2],
    /// Which part of the circles is made by blurring the picture, from 0 to 1. The rest of them
    /// comes from several pictures through other places of the lens.
    pub blurs: f64,
    /// What it is set to.
    pub exposure: Exposure,
    /// The exposure value of the picture, at ISO 100. See [`Exposure::ev`].
    pub ev: f64,
    /// What is farther away is not smaller then, as in a plan. The lens and `near` mean nothing.
    pub flat: Option<Flat>,
}

/// A picture of which all rays go the same way. `place` is in the middle of it, and it does not
/// matter how far away that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    /// So many metres are seen from left to right.
    pub across: f64,
    /// Only what lies between two planes is seen. Both of them face this way, with length 1, and
    /// it is one toward which the picture looks, more or less.
    pub toward: [f64; 3],
    /// How far along that the plane is where all rays begin.
    pub first: f64,
    /// And the one where they end, which is less.
    pub last: f64,
}

/// A piece of a picture that is drawn alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// How large the whole picture is.
    pub whole: [u32; 2],
    /// Where in it the piece begins, from the left and from the top.
    pub at: [u32; 2],
    /// How large that is.
    pub size: [u32; 2],
}

impl Flat {
    /// Whether something there is not cut off.
    #[must_use]
    pub fn shows(&self, at: [f64; 3]) -> bool {
        dot(self.toward, at) <= self.first
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            place: Place::default(),
            focal_mm: 35.0,
            sensor_mm: [36.0, 20.25],
            all_across: false,
            near: 0.1,
            focus_m: None,
            shift: [0.0; 2],
            blurs: 1.0,
            exposure: Exposure::default(),
            ev: Self::SUNNY,
            flat: None,
        }
    }
}

impl Camera {
    /// The exposure value for a sunny day, at ISO 100.
    pub const SUNNY: f64 = 15.0;

    /// The light in cd/m² that is white in its picture.
    #[must_use]
    pub fn white(&self) -> f64 {
        white_at(self.ev)
    }

    /// The same in a scene that has this exposure value, for so many frames a second.
    #[must_use]
    pub fn exposed(self, scene: f64, fps: f64) -> Self {
        let exposure = self.exposure.some();
        Self {
            exposure: exposure.filtered(scene, fps),
            ev: exposure.ev(scene, fps),
            ..self
        }
    }

    /// How much larger or smaller the lens of the other makes everything, as a part of it.
    #[must_use]
    pub fn zoomed(&self, other: &Self) -> f64 {
        (self.focal_mm / other.focal_mm - 1.0).abs()
    }

    /// How wide and how high the part of the sensor is that a picture is taken with.
    #[must_use]
    pub fn used_mm(&self, aspect: f64) -> [f64; 2] {
        let [wide, high] = self.sensor_mm;
        // So much less is only rounded off, and it stays exactly as wide as it is.
        let cut = !self.all_across && high * aspect < wide * (1.0 - 1e-9);
        let wide = if cut { high * aspect } else { wide };
        [wide, wide / aspect]
    }

    /// What it sees from left to right, from top to bottom, and from corner to corner, as angles.
    #[must_use]
    pub fn angles(&self, aspect: f64) -> [f64; 3] {
        self.sides_mm(aspect)
            .map(|side| 2.0 * atan(side / (2.0 * self.focal_mm)))
    }

    /// How long a lens is that sees `angle` along one of those three.
    #[must_use]
    pub fn lens_for(&self, aspect: f64, along: usize, angle: f64) -> f64 {
        self.sides_mm(aspect)[along] / (2.0 * tan(angle / 2.0))
    }

    fn sides_mm(&self, aspect: f64) -> [f64; 3] {
        let [wide, high] = self.used_mm(aspect);
        [wide, high, sqrt(wide * wide + high * high)]
    }

    /// How far it has to turn until what was in the middle is this part of the width of the
    /// sensor beside it. That is the same whatever is cut out of it.
    #[must_use]
    pub fn turn_of(&self, part: f64) -> f64 {
        atan(part * self.sensor_mm[0] / self.focal_mm)
    }

    /// What one metre, one metre ahead, takes up of half the picture: sideways and upwards. In a
    /// flat one it is as much anywhere.
    #[must_use]
    pub fn scale(&self, aspect: f64) -> [f64; 2] {
        let sideways = match self.flat {
            Some(flat) => 2.0 / flat.across,
            None => 2.0 * self.focal_mm / self.used_mm(aspect)[0],
        };
        [sideways, sideways * aspect]
    }

    /// The camera whose whole picture is only that piece of its own. What is a part of the height
    /// or the width of a picture is another part of that one.
    #[must_use]
    pub fn only(self, part: &Part) -> Self {
        let [wide, high] = part.whole.map(f64::from);
        let [x, y] = part.at.map(f64::from);
        let size = part.size.map(f64::from);
        let aspect = wide / high;
        let used = self.used_mm(aspect);
        let [sx, sy] = self.scale(aspect);
        // How far the middle of the piece is from the middle of all of it.
        let right = (2.0 * x + size[0] - wide) / wide / sx;
        let up = (high - 2.0 * y - size[1]) / high / sy;
        let mut is = Self {
            sensor_mm: [used[0] * size[0] / wide, used[1] * size[1] / high],
            all_across: true,
            shift: [self.shift[0] + right, self.shift[1] + up],
            ..self
        };
        if let (Some(flat), Some([to_right, to_up, _])) = (&mut is.flat, self.axes()) {
            flat.across *= size[0] / wide;
            is.shift = self.shift;
            is.place.at = [0, 1, 2].map(|i| self.place.at[i] + to_right[i] * right + to_up[i] * up);
        }
        is
    }

    /// The same with a lens and a sensor that are at least a thousandth of a millimetre long, so
    /// that they can take a picture.
    #[must_use]
    pub fn with_some_lens(self) -> Self {
        Self {
            focal_mm: Self::some(self.focal_mm),
            sensor_mm: self.sensor_mm.map(Self::some),
            ..self
        }
    }

    /// The nearest length of a lens or a sensor with which there is a picture.
    #[must_use]
    pub fn some(mm: f64) -> f64 {
        mm.max(1e-3)
    }

    /// Its right, up and back, at right angles and with length 1. `None` when it cannot take
    /// a picture: a value is not a number, the lens is not longer than nothing, or it looks
    /// nowhere.
    #[must_use]
    pub fn axes(&self) -> Option<[[f64; 3]; 3]> {
        let lens = [self.focal_mm, self.sensor_mm[0], self.near];
        let fine = lens.iter().all(|x| x.is_finite() && *x > 0.0)
            && self.sensor_mm[1].is_finite()
            && self.place.at.iter().all(|x| x.is_finite())
            && self.flat.is_none_or(|flat| {
                let Flat { first, last, .. } = flat;
                flat.across.is_normal() && flat.across > 0.0 && first > last
            });
        if !fine {
            return None;
        }
        let [_, up, back] = self.place.turn.columns();
        let back = unit(back)?;
        let right = unit(cross(up, back))?;
        Some([right, cross(back, right), back])
    }

    /// How far to the right of the middle of the picture something is, how far up and back, are
    /// its places along these three. They are at right angles only without a shift.
    #[must_use]
    pub fn across(&self, [right, up, back]: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
        let [x, y] = self.shifted();
        let along = |axis: [f64; 3], by: f64| [0, 1, 2].map(|i| axis[i] + back[i] * by);
        [along(right, x), along(up, y), back]
    }

    /// The other way round: what is so far to the right of the middle, up and back is so many
    /// times each of these away from the camera.
    #[must_use]
    pub fn along(&self, [right, up, back]: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
        let [x, y] = self.shifted();
        let back = [0, 1, 2].map(|i| back[i] - right[i] * x - up[i] * y);
        [right, up, back]
    }

    fn shifted(&self) -> [f64; 2] {
        self.flat.map_or(self.shift, |_| [0.0; 2])
    }

    /// How far away a corner of the picture is, one metre ahead: the farthest of the four.
    #[must_use]
    pub fn corner(&self, aspect: f64) -> f64 {
        let ([sx, sy], [x, y]) = (self.scale(aspect), self.shifted());
        let (x, y) = (1.0 / sx + x.abs(), 1.0 / sy + y.abs());
        sqrt(1.0 + x * x + y * y)
    }

    /// From where a point of the picture is seen, and the direction in which that lies, with
    /// length 1. `None` when the camera cannot take a picture.
    #[must_use]
    pub fn ray(&self, point: [f64; 2], aspect: f64) -> Option<([f64; 3], [f64; 3])> {
        let [right, up, back] = self.along(self.axes()?);
        let [sx, sy] = self.scale(aspect);
        let (x, y) = ((2.0 * point[0] - 1.0) / sx, (1.0 - 2.0 * point[1]) / sy);
        let beside = [0, 1, 2].map(|i| right[i] * x + up[i] * y);
        let Some(flat) = self.flat else {
            return Some((self.place.at, unit(subtract(beside, back))?));
        };
        let at = add(self.place.at, beside);
        let far = (flat.first - dot(flat.toward, at)) / dot(flat.toward, back);
        let from = add(at, back.map(|x| x * far));
        from.iter()
            .all(|x| x.is_finite())
            .then(|| (from, back.map(|x| -x)))
    }

    /// How far along such a direction the first is that is seen.
    #[must_use]
    pub fn begins(&self, way: [f64; 3]) -> f64 {
        match (self.flat, self.axes()) {
            (None, Some([.., back])) => self.near / -dot(way, back),
            _ => 0.0,
        }
    }

    /// How far ahead of the camera something is. In a flat picture nothing is nearer than
    /// anything else.
    #[must_use]
    pub fn ahead(&self, at: [f64; 3]) -> Option<f64> {
        let [.., back] = self.axes()?;
        let ahead = -dot(subtract(at, self.place.at), back);
        Some(if self.flat.is_some() { 1.0 } else { ahead })
    }

    /// Its right, up and back, with lengths that already know the lens: the direction of a point
    /// (x, y) is right · (2x − 1) + up · (1 − 2y) − back. So nobody else has to know how a lens
    /// works. In a flat picture the direction is always −back, and the first two are how far it
    /// is from the middle to the edges.
    #[must_use]
    pub fn sides(&self, aspect: f64) -> Option<[[f64; 3]; 3]> {
        let [right, up, back] = self.along(self.axes()?);
        let [sx, sy] = self.scale(aspect);
        Some([right.map(|x| x / sx), up.map(|x| x / sy), back])
    }

    /// The point of the picture where `at` is seen. It can lie outside the picture. `None`
    /// when `at` is behind the camera or too near.
    #[must_use]
    pub fn point(&self, at: [f64; 3], aspect: f64) -> Option<[f64; 2]> {
        let [right, up, back] = self.across(self.axes()?);
        let [sx, sy] = self.scale(aspect);
        let way = subtract(at, self.place.at);
        let ahead = match self.flat {
            Some(_) => 1.0,
            None => -dot(way, back),
        };
        (self.flat.is_some() || ahead >= self.near).then(|| {
            let (x, y) = (sx * dot(way, right) / ahead, sy * dot(way, up) / ahead);
            [(1.0 + x) / 2.0, (1.0 - y) / 2.0]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kino_math::{Mat3, Quat, add};
    use proptest::prelude::*;

    #[test]
    fn a_35_mm_lens_sees_54_degrees() {
        let across = Camera::default().angles(1.8)[0].to_degrees();
        assert!((across - 54.432).abs() < 0.01, "{across}");
    }

    #[test]
    fn a_size_does_not_bend_the_lens() {
        let mut camera = Camera::default();
        let straight = camera.ray([0.2, 0.9], 1.5);
        camera.place.turn = Mat3([[-3.0, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 9.0]]);
        assert_eq!(camera.ray([0.2, 0.9], 1.5), straight);
    }

    #[test]
    fn a_broken_camera_sees_nothing() {
        let good = Camera::default();
        let flat = Mat3([[1.0, 0.0, 0.0], [0.0; 3], [0.0, 0.0, 1.0]]);
        for camera in [
            Camera { near: 0.0, ..good },
            Camera {
                focal_mm: -1.0,
                ..good
            },
            Camera {
                sensor_mm: [0.0, 1.0],
                ..good
            },
            Camera {
                sensor_mm: [36.0, f64::NAN],
                ..good
            },
            Camera {
                place: Place {
                    at: [f64::INFINITY, 0.0, 0.0],
                    ..good.place
                },
                ..good
            },
            Camera {
                place: Place {
                    turn: flat,
                    ..good.place
                },
                ..good
            },
        ] {
            assert_eq!(camera.axes(), None, "{camera:?}");
        }
        let nothing = Flat {
            across: 0.0,
            toward: [0.0, 0.0, 1.0],
            first: 1.0,
            last: 0.0,
        };
        let flat = |flat| {
            Camera {
                flat: Some(flat),
                ..good
            }
            .axes()
        };
        assert_eq!(flat(nothing), None);
        assert_eq!(
            flat(Flat {
                across: 1.0,
                last: 1.0,
                ..nothing
            }),
            None
        );
        assert!(
            flat(Flat {
                across: 1.0,
                ..nothing
            })
            .is_some()
        );
        assert_eq!(good.point([0.0, 0.0, -0.09], 1.0), None);
        assert_eq!(good.point([0.0, 0.0, 5.0], 1.0), None);
    }

    /// What lies somewhere in a piece of a picture is seen there when only that is drawn.
    #[test]
    fn a_piece_shows_what_the_whole_shows_there() {
        let part = Part {
            whole: [1600, 900],
            at: [1216, 64],
            size: [200, 448],
        };
        let flat = Flat {
            across: 7.0,
            toward: [0.0, 0.0, 1.0],
            first: 5.0,
            last: -50.0,
        };
        let usual = Camera {
            shift: [0.1, -0.3],
            ..Camera::default()
        };
        for flat in [None, Some(flat)] {
            let camera = Camera { flat, ..usual };
            let only = camera.only(&part);
            for at in [[0.3, 0.1, -3.0], [-2.0, 4.0, -9.0], [1.0, 1.0, -1.0]] {
                let whole = camera.point(at, 1600.0 / 900.0).unwrap();
                let there = only.point(at, 200.0 / 448.0).unwrap();
                let off = [0, 1].map(|i| {
                    let [all, from, size] =
                        [part.whole[i], part.at[i], part.size[i]].map(f64::from);
                    (there[i] * size + from - whole[i] * all).abs()
                });
                assert!(off[0] < 1e-8 && off[1] < 1e-8, "{off:?}");
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        /// From one centimetre across to 100 kilometres, and from straight down to nearly level.
        #[test]
        fn a_point_of_a_plan_and_its_place_belong_together(
            at in prop::array::uniform3(-1e4_f64..1e4),
            (tilt, turn) in (0.0_f64..89.0, -180.0_f64..180.0),
            zoom in -2.0_f64..5.0,
            point in prop::array::uniform2(0.0_f64..1.0),
            cut in 0.0_f64..30.0,
        ) {
            let about = |axis, angle: f64| Quat::about(axis, angle.to_radians()).unwrap();
            let turn = about([0.0, 1.0, 0.0], turn) * about([1.0, 0.0, 0.0], tilt - 90.0);
            let place = Place { at, turn: turn.to_mat3().unwrap() };
            let across = kino_math::pow(10.0, zoom);
            let [first, last] = [at[1] + cut, at[1] - 1.0];
            let flat = Some(Flat { across, toward: [0.0, 1.0, 0.0], first, last });
            let camera = Camera { place, flat, ..Camera::default() };
            let (from, way) = camera.ray(point, 1.5).unwrap();
            prop_assert!((from[1] - first).abs() < 1e-6);
            // Where that meets the floor, however far away.
            let floor = add(from, way.map(|x| x * (from[1] - at[1]) / -way[1]));
            let back = camera.point(floor, 1.5).unwrap();
            let off = [0, 1].map(|i| (back[i] - point[i]).abs() * 1000.0);
            prop_assert!(off[0] < 0.5 && off[1] < 0.5, "{off:?}");
        }

        #[test]
        fn a_point_and_its_direction_belong_together(
            at in prop::array::uniform3(-1e5_f64..1e5),
            axis in prop::array::uniform3(-1.0_f64..1.0),
            angle in -7.0_f64..7.0,
            focal_mm in 8.0_f64..300.0,
            width in 5.0_f64..60.0,
            point in prop::array::uniform2(0.0_f64..1.0),
            far in 1.0_f64..1000.0,
            shift in prop::array::uniform2(-1.0_f64..1.0),
        ) {
            let turn = Quat::about(axis, angle).and_then(Quat::to_mat3);
            prop_assume!(turn.is_some());
            let place = Place { at, turn: turn.unwrap() };
            let camera = Camera { place, focal_mm, sensor_mm: [width, 20.0], near: 0.01, shift, ..Camera::default() };
            for aspect in [16.0 / 9.0, 1.0] {
                let way = camera.ray(point, aspect).unwrap().1.map(|x| x * far);
                let back = camera.point(add(at, way), aspect).unwrap();
                prop_assert!((back[0] - point[0]).abs() < 1e-6, "{back:?} {point:?}");
                prop_assert!((back[1] - point[1]).abs() < 1e-6, "{back:?} {point:?}");
                let ([right, up, behind], ray) =
                    (camera.sides(aspect).unwrap(), camera.ray(point, aspect).unwrap().1);
                let (x, y) = (2.0 * point[0] - 1.0, 1.0 - 2.0 * point[1]);
                let same = unit([0, 1, 2].map(|i| right[i] * x + up[i] * y - behind[i])).unwrap();
                prop_assert!(kino_math::length(subtract(same, ray)) < 1e-12);
            }
        }
    }
}
