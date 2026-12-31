//! What is sharp in a picture, and how much the rest is blurred, for a thin lens.

use crate::Camera;

/// How far away it is sharp, in metres from the camera along the way it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharp {
    /// Where a point is a point.
    pub at: f64,
    /// From where on nobody sees that it is none.
    pub near: f64,
    /// Until where. Endless when it is all sharp behind.
    pub far: f64,
}

impl Camera {
    /// How far away it is sharp when somebody said that. No lens gets as near as it is long, so
    /// it stops a little before.
    #[must_use]
    pub fn sharp_at(&self) -> Option<f64> {
        let at = self.focus_m.filter(|at| !at.is_nan())?;
        Some(at.max(self.focal_mm / 1000.0 * 1.01))
    }

    /// How wide the circle is on the sensor, in mm, that a point endlessly far away becomes. One
    /// at the distance `z` becomes a circle that is (1 − at / z) of that wide, and below 0 it is
    /// before the place where it is sharp.
    #[must_use]
    pub fn widest_mm(&self) -> f64 {
        let Some(at) = self.sharp_at().filter(|at| at.is_finite()) else {
            return 0.0;
        };
        let f = self.focal_mm;
        f * f / (self.exposure.some().aperture * (at * 1000.0 - f))
    }

    /// How wide the circle of a point is, as a part of the width of the picture: the first of these
    /// for one that is endlessly far away, and the second / `z` more for one that is `z` metres
    /// away. Below 0 it is before the place where it is sharp. `None` when all is sharp.
    #[must_use]
    pub fn circles(&self, aspect: f64) -> Option<[f64; 2]> {
        let at = self.sharp_at().filter(|_| self.flat.is_none())?;
        let used = self.used_mm(aspect)[0];
        if !at.is_finite() {
            let f = self.focal_mm;
            let all = f * f / self.exposure.some().aperture / 1000.0;
            return Some([0.0, -all / used]);
        }
        let widest = self.widest_mm() / used;
        Some([widest, -widest * at])
    }

    /// The same through one place of its lens, of which the middle is (0, 0) and the edge 1 away
    /// from that. What lies where it is sharp stays where it is in the picture, and `blurs` is
    /// what is left for each picture to blur. `None` when all is sharp.
    #[must_use]
    pub fn through(&self, at: [f64; 2], blurs: f64) -> Option<Self> {
        let sharp = self.sharp_at().filter(|_| self.flat.is_none())?;
        let [right, up, _] = self.axes()?;
        // Half of the widest circle, one metre behind the lens, and how wide a lens makes it.
        let (wide, shift) = if sharp.is_finite() {
            let shift = self.widest_mm() / (2.0 * self.focal_mm);
            (shift * sharp, shift)
        } else {
            let wide = self.focal_mm / (2.0 * self.exposure.some().aperture);
            (wide / 1000.0, 0.0)
        };
        let mut is = *self;
        is.blurs = blurs;
        for i in 0..3 {
            is.place.at[i] += (right[i] * at[0] + up[i] * at[1]) * wide;
        }
        for (to, at) in is.shift.iter_mut().zip(at) {
            *to -= at * shift;
        }
        Some(is)
    }

    /// From where to where nobody sees that it is not sharp, when a circle that is `limit_mm` wide
    /// on the sensor still looks like a point.
    #[must_use]
    pub fn sharp(&self, limit_mm: f64) -> Option<Sharp> {
        let at = self.sharp_at()?;
        // How many times as wide as that the widest circle is.
        let much = self.widest_mm() / limit_mm;
        if !at.is_finite() {
            let f = self.focal_mm;
            let near = f * f / (self.exposure.some().aperture * limit_mm) / 1000.0;
            return Some(Sharp { at, near, far: at });
        }
        let far = if much > 1.0 {
            at / (1.0 - 1.0 / much)
        } else {
            f64::INFINITY
        };
        Some(Sharp {
            at,
            near: at / (1.0 + 1.0 / much),
            far,
        })
    }

    /// How wide a circle still looks like a point, when a picture is so many points wide.
    #[must_use]
    pub fn limit_mm(&self, points: f64) -> f64 {
        self.sensor_mm[0] / points
    }

    /// Where it has to be sharp, and with which aperture, so that just all between these two
    /// distances is. `None` when the first is no farther away than the lens is long, or there is
    /// nothing between them.
    #[must_use]
    pub fn sharp_between(&self, near: f64, far: f64, limit_mm: f64) -> Option<[f64; 2]> {
        if !(near * 1000.0 > self.focal_mm && near < far && far.is_finite()) {
            return None;
        }
        let (one, two) = (1.0 / near, 1.0 / far);
        let at = 2.0 / (one + two);
        let f = self.focal_mm;
        // A circle at both ends is as wide as the limit.
        let widest = limit_mm / (1.0 - at * two);
        Some([at, f * f / (widest * (at * 1000.0 - f))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(focal_mm: f64, aperture: f64, at: f64) -> Camera {
        let mut camera = Camera {
            focal_mm,
            focus_m: Some(at),
            ..Camera::default()
        };
        camera.exposure.aperture = aperture;
        camera
    }

    /// The well-known formulas with the distance from which on all is sharp.
    fn known(f: f64, aperture: f64, at: f64, limit: f64) -> [f64; 2] {
        let all = f * f / (aperture * limit) + f;
        let s = at * 1000.0;
        let far = s * (all - f) / (all - s);
        let near = s * (all - f) / (all + s - 2.0 * f);
        [
            near / 1000.0,
            if s < all { far / 1000.0 } else { f64::INFINITY },
        ]
    }

    #[test]
    fn what_is_sharp_is_as_in_the_tables() {
        let is = camera(85.0, 2.0, 3.0).sharp(0.025).unwrap();
        assert!((is.near / 2.94 - 1.0).abs() < 0.01, "{is:?}");
        assert!((is.far / 3.06 - 1.0).abs() < 0.01, "{is:?}");
        for f in [14.0, 24.0, 35.0, 50.0, 85.0, 200.0] {
            for aperture in [1.4, 2.8, 5.6, 11.0, 22.0] {
                for at in [0.5, 3.0, 40.0] {
                    let is = camera(f, aperture, at).sharp(0.025).unwrap();
                    let [near, far] = known(f, aperture, at, 0.025);
                    assert!((is.near / near - 1.0).abs() < 1e-9, "{f} {aperture} {at}");
                    let same = is.far == far || (is.far / far - 1.0).abs() < 1e-9;
                    assert!(same, "{f} {aperture} {at}: {is:?} {far}");
                }
            }
        }
    }

    #[test]
    fn it_can_be_sharp_endlessly_far_away_and_never_nearer_than_the_lens_is_long() {
        let is = camera(50.0, 8.0, f64::INFINITY).sharp(0.025).unwrap();
        assert!((is.near - 12.5).abs() < 1e-9 && is.far.is_infinite());
        for at in [0.0, -4.0, 0.01] {
            let is = camera(50.0, 8.0, at).sharp(0.025).unwrap();
            assert!(
                is.near > 0.0 && is.near <= is.at && is.far >= is.at,
                "{is:?}"
            );
        }
        assert_eq!(camera(50.0, 8.0, f64::NAN).sharp(0.025), None);
        assert_eq!(Camera::default().sharp(0.025), None);
        assert_eq!(Camera::default().widest_mm(), 0.0);
    }

    #[test]
    fn two_can_be_sharp_at_once() {
        let mut camera = camera(50.0, 2.0, 3.0);
        let [at, aperture] = camera.sharp_between(2.0, 6.0, 0.025).unwrap();
        (camera.focus_m, camera.exposure.aperture) = (Some(at), aperture);
        let is = camera.sharp(0.025).unwrap();
        assert!(
            (is.near - 2.0).abs() < 1e-9 && (is.far - 6.0).abs() < 1e-9,
            "{is:?}"
        );
    }

    /// What a point becomes in the picture when it is seen from the edge of the lens is as far away
    /// from where it is seen from the middle as its circle reaches.
    #[test]
    fn through_its_edge_a_point_is_where_its_circle_ends() {
        for at in [0.7, 3.0, 40.0, f64::INFINITY] {
            let mut camera = camera(50.0, 1.4, at);
            camera.shift = [0.1, -0.2];
            for far in [0.5, 1.0, 3.0, 25.0, 9000.0] {
                let place = [0.03 * far, 0.08 * far, -far];
                let [all, one] = camera.circles(1.5).unwrap();
                let seen = |camera: Camera| camera.point(place, 1.5).unwrap();
                let middle = seen(camera);
                for [x, y] in [[1.0, 0.0], [0.0, 1.0], [-0.6, 0.8]] {
                    let is = seen(camera.through([x, y], 0.25).unwrap());
                    let half = (all + one / far) / 2.0;
                    let wanted = [middle[0] + half * x, middle[1] - half * y * 1.5];
                    let off = [0, 1].map(|i| (is[i] - wanted[i]).abs());
                    assert!(off[0] < 1e-9 && off[1] < 1e-9, "{at} {far}: {off:?} {half}");
                }
            }
        }
        assert_eq!(Camera::default().through([1.0, 0.0], 0.25), None);
    }
}
