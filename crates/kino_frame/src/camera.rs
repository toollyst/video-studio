use kino_math::{atan, cross, dot, subtract, unit};

use crate::Place;

/// Where a picture is taken from and with which lens. The only place that knows how a lens
/// turns directions into points of a picture.
///
/// `aspect` is always the width of the picture divided by its height. The lens fits the
/// width; the height follows. Points go from (0, 0), top left, to (1, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where it stands. Of `turn` only the direction counts, so a size does not bend the lens.
    pub place: Place,
    /// The focal length.
    pub focal_mm: f64,
    /// Width and height of the sensor.
    pub sensor_mm: [f64; 2],
    /// Nothing nearer than this many metres is seen.
    pub near: f64,
    /// How many metres from its sensor all is sharp, when somebody said that.
    pub focus_m: Option<f64>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            place: Place::default(),
            focal_mm: 35.0,
            sensor_mm: [36.0, 20.25],
            near: 0.1,
            focus_m: None,
        }
    }
}

impl Camera {
    /// How wide it sees from left to right, as an angle.
    #[must_use]
    pub fn across(&self) -> f64 {
        2.0 * atan(self.sensor_mm[0] / (2.0 * self.focal_mm))
    }

    /// How far it has to turn until what was in the middle is this part of the width beside it.
    #[must_use]
    pub fn turn_of(&self, part: f64) -> f64 {
        atan(part * self.sensor_mm[0] / self.focal_mm)
    }

    /// What one metre, one metre ahead, takes up of half the picture: sideways and upwards.
    #[must_use]
    pub fn scale(&self, aspect: f64) -> [f64; 2] {
        let sideways = 2.0 * self.focal_mm / self.sensor_mm[0];
        [sideways, sideways * aspect]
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
            && self.place.at.iter().all(|x| x.is_finite());
        if !fine {
            return None;
        }
        let [_, up, back] = self.place.turn.columns();
        let back = unit(back)?;
        let right = unit(cross(up, back))?;
        Some([right, cross(back, right), back])
    }

    /// The direction in which a point of the picture lies, with length 1. `None` when the
    /// camera cannot take a picture.
    #[must_use]
    pub fn ray(&self, point: [f64; 2], aspect: f64) -> Option<[f64; 3]> {
        let [right, up, back] = self.axes()?;
        let [sx, sy] = self.scale(aspect);
        let (x, y) = ((2.0 * point[0] - 1.0) / sx, (1.0 - 2.0 * point[1]) / sy);
        unit([0, 1, 2].map(|i| right[i] * x + up[i] * y - back[i]))
    }

    /// Its right, up and back, with lengths that already know the lens: the direction of a point
    /// (x, y) is right · (2x − 1) + up · (1 − 2y) − back. So nobody else has to know how a lens
    /// works.
    #[must_use]
    pub fn sides(&self, aspect: f64) -> Option<[[f64; 3]; 3]> {
        let [right, up, back] = self.axes()?;
        let [sx, sy] = self.scale(aspect);
        Some([right.map(|x| x / sx), up.map(|x| x / sy), back])
    }

    /// The point of the picture where `at` is seen. It can lie outside the picture. `None`
    /// when `at` is behind the camera or too near.
    #[must_use]
    pub fn point(&self, at: [f64; 3], aspect: f64) -> Option<[f64; 2]> {
        let [right, up, back] = self.axes()?;
        let [sx, sy] = self.scale(aspect);
        let way = subtract(at, self.place.at);
        let ahead = -dot(way, back);
        (ahead >= self.near).then(|| {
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
        let across = Camera::default().across().to_degrees();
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
        assert_eq!(good.point([0.0, 0.0, -0.09], 1.0), None);
        assert_eq!(good.point([0.0, 0.0, 5.0], 1.0), None);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn a_point_and_its_direction_belong_together(
            at in prop::array::uniform3(-1e5_f64..1e5),
            axis in prop::array::uniform3(-1.0_f64..1.0),
            angle in -7.0_f64..7.0,
            focal_mm in 8.0_f64..300.0,
            width in 5.0_f64..60.0,
            point in prop::array::uniform2(0.0_f64..1.0),
            far in 1.0_f64..1000.0,
        ) {
            let turn = Quat::about(axis, angle).and_then(Quat::to_mat3);
            prop_assume!(turn.is_some());
            let place = Place { at, turn: turn.unwrap() };
            let camera = Camera { place, focal_mm, sensor_mm: [width, 20.0], near: 0.01, focus_m: None };
            for aspect in [16.0 / 9.0, 1.0] {
                let way = camera.ray(point, aspect).unwrap().map(|x| x * far);
                let back = camera.point(add(at, way), aspect).unwrap();
                prop_assert!((back[0] - point[0]).abs() < 1e-6, "{back:?} {point:?}");
                prop_assert!((back[1] - point[1]).abs() < 1e-6, "{back:?} {point:?}");
                let ([right, up, behind], ray) =
                    (camera.sides(aspect).unwrap(), camera.ray(point, aspect).unwrap());
                let (x, y) = (2.0 * point[0] - 1.0, 1.0 - 2.0 * point[1]);
                let same = unit([0, 1, 2].map(|i| right[i] * x + up[i] * y - behind[i])).unwrap();
                prop_assert!(kino_math::length(subtract(same, ray)) < 1e-12);
            }
        }
    }
}
