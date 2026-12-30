//! What a sky is made of stands in the scene. Until then every one was that of the earth.

use super::{Raise, put, same};
use kino_math::log2;

use crate::json::{Is, Json, Problem};

/// The sky as it was calculated then. Nothing in here ever changes.
const EARTH: &str = include_str!("earth.json");

/// What the exposure that follows the sky went by, for every so many degrees that the sun is high,
/// from 15 below the horizon to 90 above: how much light a level floor gets under a clear sky and
/// under clouds, in lux, and how many stops darker still than for so much light a picture was then.
/// A picture was darker the lower the sun, and now it goes by how bright the sky itself is.
const LOW: [[f64; 4]; 39] = [
    [0.2503, 0.2501, 0.5, 0.5],
    [0.2591, 0.2516, 0.5, 0.5],
    [0.2703, 0.2536, 0.75, 0.47],
    [0.311, 0.261, 0.86, 0.42],
    [0.3835, 0.274, 0.97, 0.4],
    [0.4837, 0.2921, 1.01, 0.38],
    [0.8762, 0.3627, 1.14, 0.32],
    [1.3, 0.4389, 1.33, 0.37],
    [2.31, 0.6208, 1.2, 0.27],
    [7.204, 1.502, 1.2, 0.22],
    [12.03, 2.369, 1.2, 0.2],
    [19.96, 3.798, 1.2, 0.18],
    [58.94, 10.81, 1.2, 0.14],
    [143.8, 26.09, 1.2, 0.11],
    [316.6, 57.19, 1.2, 0.07],
    [594.0, 107.1, 1.2, 0.04],
    [976.9, 176.0, 1.2, 0.0],
    [1571.0, 283.0, 1.2, 0.0],
    [2404.0, 432.9, 1.2, 0.0],
    [3468.0, 624.4, 1.2, 0.0],
    [4740.0, 853.3, 1.14, 0.0],
    [6169.0, 1111.0, 1.06, -0.02],
    [7740.0, 1393.0, 1.03, 0.0],
    [11_160.0, 2008.0, 0.87, -0.05],
    [14_820.0, 2668.0, 0.8, 0.0],
    [19_610.0, 3530.0, 0.66, -0.03],
    [24_500.0, 4410.0, 0.6, 0.0],
    [29_430.0, 5298.0, 0.48, -0.02],
    [34_370.0, 6187.0, 0.4, 0.0],
    [44_120.0, 7942.0, 0.28, -0.03],
    [53_580.0, 9644.0, 0.24, 0.0],
    [66_100.0, 11_900.0, 0.09, -0.03],
    [79_120.0, 14_240.0, 0.0, 0.0],
    [89_150.0, 16_050.0, -0.02, -0.02],
    [98_840.0, 17_790.0, 0.0, 0.0],
    [105_600.0, 19_010.0, -0.04, -0.04],
    [111_300.0, 20_030.0, -0.06, -0.06],
    [114_300.0, 20_570.0, -0.04, -0.04],
    [115_500.0, 20_790.0, 0.0, 0.0],
];
/// How many stops darker a picture was than one of a day, for so much light.
const DARKER: [[f64; 2]; 4] = [[0.25, 1.3], [8.0, 1.3], [1000.0, 0.7], [16_000.0, 0.0]];
/// By a moon that somebody put there a picture was as bright as that says.
const BY_MOON: f64 = 2.0;

/// The same for any light.
fn darker(lux: f64) -> f64 {
    let next = DARKER.iter().position(|[x, _]| lux < *x);
    match next {
        Some(0) => DARKER[0][1],
        Some(next) => {
            let ([x, from], [end, to]) = (DARKER[next - 1], DARKER[next]);
            from + (to - from) * log2(lux / x) / log2(end / x)
        }
        None => DARKER[DARKER.len() - 1][1],
    }
}

/// The exposure as it was, for a sky at an hour with so many clouds.
fn exposure(clouds: f64, moon: bool) -> String {
    let pairs = LOW.map(|[clear, clouded, by, by_clouds]| {
        let mix = |a: f64, b: f64| a + (b - a) * clouds;
        let lux = mix(clear, clouded);
        [lux, darker(lux) + mix(by, by_clouds)]
    });
    let by_moon = [[0.25, 1.3], [BY_MOON, 1.3]].into_iter().filter(|_| moon);
    let pairs = by_moon.chain(pairs.into_iter().filter(|[lux, _]| !moon || *lux > BY_MOON));
    let pairs = pairs.map(|[lux, by]| format!("[{lux:.4},{by:.3}]"));
    written(&pairs.collect::<Vec<_>>())
}

fn written(pairs: &[String]) -> String {
    format!(r#"{{"sky":0,"darker":[{}]}}"#, pairs.join(","))
}

/// Gives a sky what it was made of, and what the exposure went by.
pub(super) fn on_earth(json: &mut Json) -> Result<(), Problem> {
    let Some(mut sky) = json.get("sky").cloned() else {
        return Ok(());
    };
    let exposure = match sky.get("kind").and_then(|kind| kind.is.text()) {
        Some("hour") => {
            let clouds = sky.get("clouds").and_then(|is| first(is.get("cover")?));
            exposure(
                clouds.unwrap_or(0.0).clamp(0.0, 1.0),
                sky.get("moon").is_some(),
            )
        }
        Some("photo") => written(&DARKER.map(|[lux, by]| format!("[{lux},{by}]"))),
        _ => return Ok(()),
    };
    let mut earth = Json::read(EARTH.trim_end(), json.line)?;
    put(&mut earth, "exposure", Json::read(&exposure, json.line)?)?;
    put(&mut sky, "world", earth)?;
    put(json, "sky", sky)
}

/// A number, or the first one of those that it has over time.
fn first(is: &Json) -> Option<f64> {
    let number = |is: &Json| is.clone().to::<f64>().ok();
    number(is).or_else(|| match &is.get("keys")?.is {
        Is::List(keys) => number(keys.first()?.get("v")?),
        _ => None,
    })
}

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 9,
    first: on_earth,
    each: same,
    fits: true,
};
