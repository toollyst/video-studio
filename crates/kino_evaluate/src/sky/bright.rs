//! With which exposure a camera would take a picture under a sky, without looking at that picture:
//! the same moment always looks the same, whatever was seen before it.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use kino_frame::{Sky, SkySun};
use kino_math::color::Space;
use kino_math::{atan2, log2, sqrt};

use super::{Hour, bright};

/// The light that a picture with an exposure value of 0 is taken in, in lux. So a sunny day has 15.
const AT_0: f64 = 2.5;

/// Into how many ways around somebody looks.
pub(crate) const VIEWS: usize = 12;
/// What one sees of the sky then: so many degrees up from the horizon, and to both sides. That is
/// the upper half of the picture of a wide lens.
const UP: f64 = 25.0;
const ASIDE: f64 = 30.0;
/// How many ways are looked at for each of those.
const LOOKS: [usize; 2] = [10, 13];
/// How much of the light a thing sends back that is neither bright nor dark.
const GRAY: f64 = 0.18;

/// The lights of a scene that say themselves how bright they are, in lux on a level floor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Own {
    pub sun: Option<f64>,
    pub moon: Option<f64>,
}

/// What stands at `at` between two of these, straight in the middle of each two.
fn between(all: &[[f64; 2]], at: f64) -> f64 {
    let next = all.iter().position(|[x, _]| at < *x);
    match next {
        Some(0) => all[0][1],
        Some(next) => {
            let ([x, from], [end, to]) = (all[next - 1], all[next]);
            from + (to - from) * (at - x) / (end - x)
        }
        None => all.last().map_or(0.0, |[_, to]| *to),
    }
}

/// How bright the sky of all these suns is above the horizon, for every way around.
pub(super) fn views(suns: &[SkySun]) -> [f64; VIEWS] {
    let mut all = [0.0; VIEWS];
    for sun in suns {
        // First how bright each column is, from the horizon as far up as one sees.
        let mut columns = [0.0; Sky::WIDE];
        for n in 0..LOOKS[0] {
            let high = (n as f64 + 0.5) / LOOKS[0] as f64 * UP.to_radians();
            let row = sqrt(high / FRAC_PI_2) * (Sky::ABOVE - 1) as f64;
            let row = row.round() as usize * Sky::WIDE;
            let row = sun.table.iter().skip(row);
            for (sum, is) in columns.iter_mut().zip(row) {
                *sum += bright(Space::Linear.from_acescg(is.map(f64::from))) / LOOKS[0] as f64;
            }
        }
        let [x, _, z] = sun.toward.map(f64::from);
        let its = atan2(x, -z);
        for (way, all) in all.iter_mut().enumerate() {
            for n in 0..LOOKS[1] {
                let aside = (n as f64 / (LOOKS[1] - 1) as f64 * 2.0 - 1.0) * ASIDE.to_radians();
                let turn = way as f64 / VIEWS as f64 * TAU + aside - its;
                let off = (turn - (turn / TAU).round() * TAU).abs();
                let at = (sqrt(off / PI) * (Sky::WIDE - 1) as f64).min((Sky::WIDE - 1) as f64);
                let first = (at as usize).min(Sky::WIDE - 2);
                let part = at - first as f64;
                let is = columns[first] + (columns[first + 1] - columns[first]) * part;
                *all += is / LOOKS[1] as f64;
            }
        }
    }
    all
}

/// How much light a level floor gets, in lux.
pub(crate) fn on_floor(hour: &Hour, own: Own) -> f64 {
    let is = hour.shines();
    let suns = is.suns.iter();
    let suns: f64 = suns
        .map(|sun| sun.lux * f64::from(sun.toward[1]).max(0.0))
        .sum();
    is.around.0 + own.sun.unwrap_or(suns).max(own.moon.unwrap_or_default())
}

/// The exposure value for the light of an hour. Whoever looks around sees what stands on the floor
/// in one half of a picture, and in the other one the sky, or something that stands before a dark
/// one. How many times as bright that is, on average over all ways, counts as much as the world
/// says.
pub(crate) fn ev_of(hour: &Hour, own: Own) -> f64 {
    let floor = on_floor(hour, own).clamp(1e-3, 1e9);
    let gray = floor * GRAY / PI;
    let views = hour.shines().views;
    let times = views.map(|sky| log2((gray + sky.max(gray)) / 2.0 / gray));
    let times = times.iter().sum::<f64>() / VIEWS as f64 * hour.exposure.sky;
    let lux = floor * kino_math::pow(2.0, times);
    ev_for(lux, &hour.exposure.darker)
}

/// The exposure value for so much light. `darker` is how many stops darker a picture is than one
/// of a day: pairs of lux and stops.
pub(crate) fn ev_for(lux: f64, darker: &[[f64; 2]]) -> f64 {
    let lux = lux.clamp(1e-3, 1e9);
    let darker: Vec<_> = darker
        .iter()
        .map(|[x, by]| [log2(x.max(1e-9)), *by])
        .collect();
    log2(lux / AT_0) + between(&darker, log2(lux))
}
