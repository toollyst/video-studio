//! How much light becomes white, from what a real camera is set to.

use kino_math::{log2, pow};

/// What a camera is set to. The picture gets darker with a longer `filter`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// The length of the lens divided by how wide it is open.
    pub aperture: f64,
    /// How long light comes in, in degrees of a turn that takes as long as a frame.
    pub shutter: f64,
    /// How little light the sensor needs.
    pub iso: f64,
    /// How many times a filter in front halves the light. Less than nothing cannot be had.
    pub filter: f64,
    /// So many times twice as bright as all of that says.
    pub brighter: f64,
    /// Over how much of its way what moves in that time is spread: 1 is all of it.
    pub motion_blur: f64,
    /// When the shutter opens, in parts of the time that it is open, before the moment of the
    /// picture.
    pub opens: f64,
    /// Whether it is as bright as the scene says. Then the filter follows from the others.
    pub keep: bool,
}

impl Default for Exposure {
    fn default() -> Self {
        Self {
            aperture: 2.8,
            shutter: 180.0,
            iso: 800.0,
            filter: 0.0,
            brighter: 0.0,
            motion_blur: 0.0,
            opens: -0.5,
            keep: true,
        }
    }
}

impl Exposure {
    /// No more is to be seen of a way than so many times of it.
    const MOST_BLUR: f64 = 10.0;

    /// From when to when what moves is spread, in frames before and after the moment of the
    /// picture. `None` when it is not.
    #[must_use]
    pub fn spread(&self) -> Option<[f64; 2]> {
        let is = self.some();
        let long = is.shutter / 360.0 * is.motion_blur;
        (long > 0.0).then_some([is.opens * long, (is.opens + 1.0) * long])
    }

    /// The exposure value at ISO 100, without a filter, for a film with so many frames a second.
    #[must_use]
    pub fn ev100(&self, fps: f64) -> f64 {
        let seconds = self.shutter / 360.0 / fps;
        log2(self.aperture * self.aperture / seconds * 100.0 / self.iso)
    }

    /// The same with the filter that makes it as bright as `scene` says, if that is to be kept.
    #[must_use]
    pub fn filtered(self, scene: f64, fps: f64) -> Self {
        let filter = match self.keep {
            true => scene - self.ev100(fps),
            false => self.filter,
        };
        Self { filter, ..self }
    }

    /// Which exposure value a picture has in the end. What is brighter has less.
    #[must_use]
    pub fn ev(&self, scene: f64, fps: f64) -> f64 {
        // Not by way of the filter, which would round it.
        let ev = match self.keep {
            true => scene,
            false => self.ev100(fps) + self.filter,
        };
        possible(ev - self.brighter)
    }

    /// The nearest values with which there is a picture.
    #[must_use]
    pub fn some(self) -> Self {
        Self {
            aperture: Self::above_0(self.aperture),
            shutter: Self::open(self.shutter),
            iso: Self::above_0(self.iso),
            motion_blur: Self::blurs(self.motion_blur),
            opens: Self::moment(self.opens),
            ..self
        }
    }

    /// The nearest aperture or speed.
    #[must_use]
    pub fn above_0(x: f64) -> f64 {
        x.clamp(1e-3, 1e6)
    }

    /// The nearest part of a way.
    #[must_use]
    pub fn blurs(x: f64) -> f64 {
        x.clamp(0.0, Self::MOST_BLUR)
    }

    /// The nearest moment at which a shutter opens for a picture of this moment.
    #[must_use]
    pub fn moment(x: f64) -> f64 {
        x.clamp(-1.0, 0.0)
    }

    /// The nearest angle of a shutter.
    #[must_use]
    pub fn open(degrees: f64) -> f64 {
        degrees.clamp(1e-3, 360.0)
    }
}

/// The nearest exposure value with which there is a picture. Nobody needs one that is out of this,
/// but it can be written.
#[must_use]
pub fn possible(ev: f64) -> f64 {
    ev.clamp(-60.0, 60.0)
}

/// The light in cd/m² that is white at this exposure value: 78 / (100 × 0.65) of what the value
/// says, of which the last is the usual allowance for what a lens keeps for itself.
#[must_use]
pub fn white_at(ev: f64) -> f64 {
    1.2 * pow(2.0, ev)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(aperture: f64, shutter: f64, iso: f64) -> Exposure {
        Exposure {
            aperture,
            shutter,
            iso,
            keep: false,
            ..Exposure::default()
        }
    }

    /// What photographers have in their tables, and worked out by hand.
    #[test]
    fn exposure_values_are_those_of_the_tables() {
        for (aperture, shutter, fps, iso, ev) in [
            (16.0, 180.0, 24.0, 100.0, 13.585),
            (16.0, 180.0, 24.0, 200.0, 12.585),
            (11.313_708, 180.0, 24.0, 100.0, 12.585),
            (8.0, 180.0, 24.0, 100.0, 11.585),
            (5.656_854, 180.0, 24.0, 100.0, 10.585),
            (4.0, 180.0, 24.0, 100.0, 9.585),
            (2.828_427, 180.0, 24.0, 100.0, 8.585),
            (2.0, 180.0, 24.0, 100.0, 7.585),
            (std::f64::consts::SQRT_2, 180.0, 24.0, 100.0, 6.585),
            (1.0, 180.0, 24.0, 100.0, 5.585),
            (16.0, 360.0, 24.0, 100.0, 12.585),
            (16.0, 90.0, 24.0, 100.0, 14.585),
            (16.0, 45.0, 24.0, 100.0, 15.585),
            (16.0, 180.0, 25.0, 100.0, 13.644),
            (16.0, 180.0, 30.0, 100.0, 13.907),
            (16.0, 180.0, 50.0, 100.0, 14.644),
            (16.0, 180.0, 60.0, 100.0, 14.907),
            (2.8, 180.0, 24.0, 800.0, 5.556),
            (1.0, 360.0, 1.0, 100.0, 0.0),
            (1.2, 180.0, 24.0, 3200.0, 1.111),
            (22.0, 180.0, 24.0, 100.0, 14.504),
        ] {
            let is = at(aperture, shutter, iso).ev100(fps);
            assert!(
                (is - ev).abs() < 0.001,
                "f/{aperture} {shutter}° {fps} {iso}: {is}, not {ev}"
            );
        }
    }

    #[test]
    fn one_stop_is_twice_the_light() {
        let light = |is: Exposure| 1.0 / white_at(is.ev(15.0, 24.0));
        let stops = [1.0, 1.4, 2.0, 2.8, 4.0, 5.6, 8.0, 11.0, 16.0, 22.0];
        let exact = |n: usize| pow(2.0, n as f64 / 2.0);
        for (n, stop) in stops.iter().enumerate().skip(1) {
            let is = light(at(exact(n - 1), 180.0, 100.0)) / light(at(exact(n), 180.0, 100.0));
            assert!((is - 2.0).abs() < 1e-9, "f/{stop}: {is}");
            assert!((exact(n) / stop - 1.0).abs() < 0.03);
        }
        let usual = light(at(4.0, 90.0, 400.0));
        assert!((light(at(4.0, 180.0, 400.0)) / usual - 2.0).abs() < 1e-9);
        assert!((light(at(4.0, 90.0, 800.0)) / usual - 2.0).abs() < 1e-9);
        let more = |filter, brighter| Exposure {
            filter,
            brighter,
            ..at(4.0, 90.0, 400.0)
        };
        assert!((light(more(3.0, 0.0)) / usual - 0.125).abs() < 1e-9);
        assert!((light(more(3.0, 3.0)) / usual - 1.0).abs() < 1e-9);
    }

    #[test]
    fn what_is_kept_is_as_bright_with_any_of_them_and_with_that_filter() {
        for aperture in [1.2, 2.8, 22.0] {
            for shutter in [45.0, 180.0, 360.0] {
                for iso in [100.0, 800.0, 6400.0] {
                    let is = Exposure {
                        aperture,
                        shutter,
                        iso,
                        brighter: 0.5,
                        ..Exposure::default()
                    };
                    assert!(is.ev(12.0, 24.0) == 11.5);
                    // Nobody sees when it stays so without being kept.
                    let left = Exposure {
                        keep: false,
                        ..is.filtered(12.0, 24.0)
                    };
                    assert!((left.ev(3.0, 24.0) - 11.5).abs() < 1e-12);
                }
            }
        }
        // What it was before anybody could say it.
        assert!(white_at(15.0) == 39_321.6);
    }
}
