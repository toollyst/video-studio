use kino_document::day_of;
use kino_math::{Mat3, sin};

use super::sun::stands;
use super::*;

/// Where the sun is without the air: how high and how far around from north, in degrees, at 0, 6,
/// 9, 12, 15 and 18 o'clock. Calculated with the algorithm of NREL, which is right to 0.0003.
type Place = ([f64; 2], f64, &'static str, [[f64; 2]; 6]);
#[rustfmt::skip]
const PLACES: [Place; 20] = [
    ([37.5665, 126.978], 9.0, "2026-03-20", [[-51.711, 343.817], [-8.036, 84.142], [26.933, 113.380], [51.145, 164.080], [40.311, 228.946], [7.764, 263.857]]),
    ([37.5665, 126.978], 9.0, "2026-06-21", [[-28.486, 351.199], [7.798, 66.353], [42.499, 91.388], [74.121, 150.455], [55.773, 256.200], [20.462, 284.394]]),
    ([37.5665, 126.978], 9.0, "2026-09-23", [[-51.857, 349.943], [-4.859, 86.189], [29.808, 116.146], [51.959, 169.991], [38.035, 232.812], [4.761, 266.141]]),
    ([37.5665, 126.978], 9.0, "2026-12-21", [[-74.498, 333.647], [-19.690, 104.931], [11.564, 132.033], [28.590, 172.170], [19.542, 216.341], [-8.472, 246.873]]),
    ([51.5074, -0.1278], 0.0, "2026-03-20", [[-38.709, 357.406], [-1.363, 88.520], [25.036, 126.181], [38.418, 177.464], [27.069, 230.016], [1.264, 268.492]]),
    ([51.5074, -0.1278], 0.0, "2026-06-21", [[-15.056, 359.473], [17.795, 74.485], [45.318, 111.271], [61.926, 178.865], [45.991, 247.541], [18.494, 284.665]]),
    ([51.5074, -0.1278], 0.0, "2026-09-23", [[-38.472, 2.216], [1.016, 91.435], [26.838, 129.857], [38.276, 182.267], [25.012, 233.541], [-1.351, 271.229]]),
    ([51.5074, -0.1278], 0.0, "2026-12-21", [[-61.926, 0.815], [-17.907, 105.382], [5.455, 139.648], [15.053, 180.338], [5.166, 220.941], [-18.336, 255.137]]),
    ([-33.8688, 151.2093], 10.0, "2026-03-20", [[-55.718, 181.273], [-0.410, 90.646], [35.627, 61.685], [56.334, 1.227], [36.548, 299.561], [0.609, 270.277]]),
    ([-33.8688, 151.2093], 10.0, "2026-06-21", [[-79.544, 175.927], [-12.191, 69.813], [18.924, 42.562], [32.687, 359.152], [18.040, 316.256], [-13.407, 289.421]]),
    ([-33.8688, 151.2093], 10.0, "2026-09-23", [[-56.176, 174.541], [2.499, 88.240], [38.135, 58.168], [56.038, 354.481], [33.735, 296.503], [-2.506, 268.164]]),
    ([-33.8688, 151.2093], 10.0, "2026-12-21", [[-32.677, 178.031], [14.193, 108.921], [50.951, 86.151], [79.455, 351.220], [48.057, 271.736], [11.468, 249.355]]),
    ([-0.1807, -78.4678], -5.0, "2026-03-20", [[-84.641, 266.350], [-5.332, 90.079], [39.677, 89.866], [84.684, 87.659], [50.300, 270.353], [5.290, 270.153]]),
    ([-0.1807, -78.4678], -5.0, "2026-06-21", [[-66.436, 351.005], [-3.670, 66.524], [36.980, 59.980], [66.074, 8.928], [43.673, 303.568], [3.547, 293.497]]),
    ([-0.1807, -78.4678], -5.0, "2026-09-23", [[-88.392, 260.682], [-1.566, 90.182], [43.445, 90.140], [88.455, 93.472], [46.530, 269.721], [1.519, 269.633]]),
    ([-0.1807, -78.4678], -5.0, "2026-12-21", [[-66.212, 186.717], [-2.663, 113.473], [37.968, 120.137], [66.559, 173.044], [43.104, 237.191], [2.859, 246.541]]),
    ([69.6492, 18.9553], 1.0, "2026-03-20", [[-20.599, 2.197], [0.568, 92.001], [14.645, 135.268], [20.272, 182.231], [13.679, 228.935], [-0.702, 271.993]]),
    ([69.6492, 18.9553], 1.0, "2026-06-21", [[3.119, 3.244], [23.108, 84.662], [37.728, 129.779], [43.740, 184.451], [35.756, 237.859], [20.699, 281.762]]),
    ([69.6492, 18.9553], 1.0, "2026-09-23", [[-20.226, 6.198], [1.950, 95.502], [15.518, 139.059], [20.061, 186.239], [12.459, 232.601], [-2.302, 275.421]]),
    ([69.6492, 18.9553], 1.0, "2026-12-21", [[-43.709, 5.723], [-20.367, 102.658], [-7.496, 143.023], [-3.144, 184.083], [-9.522, 224.964], [-23.423, 265.492]]),
];

#[test]
fn the_sun_is_where_it_is() {
    for (latlong, zone, date, all) in PLACES {
        for (hour, [high, around]) in [0.0, 6.0, 9.0, 12.0, 15.0, 18.0].into_iter().zip(all) {
            for north in [0.0, 30.0] {
                let earth = Earth::new(latlong, north, Some(zone));
                let (sun, _) = stands(&earth, day_of(date).unwrap(), hour * 3600.0);
                let turn = (around + north).to_radians();
                let high = high.to_radians();
                let is = [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)];
                let off = kino_math::length(kino_math::subtract(sun, is)).to_degrees();
                assert!(off < 0.02, "{latlong:?} {date} {hour}: {off} degrees");
            }
        }
    }
}

/// The sky with the sun so many degrees high.
fn high(skies: &mut Skies, degrees: f64, clouds: f64) -> Shines {
    let up = degrees.to_radians();
    let heaven = Heaven {
        sun: [0.0, sin(up), -cos(up)],
        stars: Mat3::default(),
    };
    skies.at(&Hour {
        heaven,
        haze: 1.0,
        clouds,
    })
}

/// As much as is measured outside: on a clear noon about 100,000 lux, and less than 1,000 without
/// the sun at the horizon.
#[test]
fn it_is_as_bright_as_outside() {
    let mut skies = Skies::default();
    let mut all = |degrees| {
        let is = high(&mut skies, degrees, 0.0);
        (is.sun.0 * sin(degrees.to_radians()).max(0.0), is.around.0)
    };
    for (degrees, [least, most]) in [
        (90.0, [90_000.0, 120_000.0]),
        (60.0, [80_000.0, 105_000.0]),
        (30.0, [40_000.0, 60_000.0]),
        (10.0, [10_000.0, 20_000.0]),
        (0.0, [300.0, 1_000.0]),
        // Civil, nautical and astronomical twilight.
        (-6.0, [2.0, 12.0]),
        (-12.0, [0.25, 0.3]),
        (-18.0, [0.249, 0.251]),
        (-90.0, [0.249, 0.251]),
    ] {
        let (sun, sky) = all(degrees);
        assert!(
            (least..=most).contains(&(sun + sky)),
            "{degrees}: {sun} + {sky}"
        );
    }
    // The sun is as yellow as it is low, and the sky is blue at noon.
    let color = |skies: &mut Skies, degrees| high(skies, degrees, 0.0).sun.1;
    let [noon, low] = [60.0, 3.0].map(|degrees| color(&mut skies, degrees));
    assert!(noon[0] / noon[2] < 1.3 && low[0] / low[2] > 3.0);
    let sky = high(&mut skies, 60.0, 0.0).around.1;
    assert!(sky[2] > 1.4 * sky[0], "{sky:?}");
}

/// Whether nothing of one sky is much brighter than in the other, by so much of the brightest.
fn near([now, last]: [&Shines; 2], by: f64) -> bool {
    let near = |a: f64, b: f64, by: f64| (a - b).abs() <= by * a.max(b) + 0.01;
    let [a, b] = [now, last].map(|is| is.sky.table.as_flattened());
    let most = a.iter().chain(b).fold(0.0, |most: f32, x| most.max(*x));
    let light = [now.sun.0, last.sun.0];
    // The sun takes its light with it within a few minutes, down to nothing.
    let sun = near(light[0], light[1], by) || (light[0] - light[1]).abs() < 10_000.0 * by;
    let same = |(a, b): (&f32, &f32)| f64::from((a - b).abs()) <= by * f64::from(most) + 0.01;
    assert!(a.iter().all(|x| x.is_finite() && *x >= 0.0));
    sun && near(now.around.0, last.around.0, by) && a.iter().zip(b).all(same)
}

/// Neither the light nor what is seen jumps while a day begins. It gets light quickly, so there
/// one looks every ten seconds.
#[test]
fn a_day_begins_without_a_jump() {
    let mut skies = Skies::default();
    let mut all = |from: i32, to: i32, step: f64, by: f64| {
        let mut last = high(&mut skies, f64::from(from) * step, 0.0);
        for at in from + 1..=to {
            let now = high(&mut skies, f64::from(at) * step, 0.0);
            assert!(near([&now, &last], by), "{} degrees", f64::from(at) * step);
            last = now;
        }
    };
    all(-76, -8, 0.25, 0.4);
    all(-48, 48, 1.0 / 24.0, 0.08);
    all(8, 360, 0.25, 0.1);
}

/// It does not matter which skies were there before.
#[test]
fn every_way_to_an_hour_gives_the_same_sky() {
    let earth = Earth::new([-33.9, 151.2], 30.0, None);
    let hour = |n: i32| Hour {
        heaven: Heaven::at(&earth, 9668, f64::from(n) * 7000.0),
        haze: f64::from(n % 3),
        clouds: f64::from(n % 4) / 4.0,
    };
    let mut skies = Skies::default();
    let there: Vec<_> = (0..12).map(|n| skies.at(&hour(n))).collect();
    for n in [11, 3, 3, 7, 0, 5, 11, 2] {
        assert_eq!(skies.at(&hour(n)), there[n as usize]);
        assert_eq!(Skies::default().at(&hour(n)), there[n as usize]);
    }
}

/// Clouds take the shadows away and make everything gray and darker.
#[test]
fn clouds_take_the_sun_away() {
    let mut skies = Skies::default();
    let [clear, half, gray] = [0.0, 0.5, 1.0].map(|clouds| high(&mut skies, 50.0, clouds));
    assert!(gray.sun.0 == 0.0 && gray.sky.disc == [0.0; 3] && gray.sky.clear == 0.0);
    assert!((half.sun.0 / clear.sun.0 - 0.5).abs() < 1e-6);
    assert!(
        (8_000.0..25_000.0).contains(&gray.around.0),
        "{}",
        gray.around.0
    );
    let [r, g, b] = gray.around.1;
    assert!((r - g).abs() < 0.02 && (b - g).abs() < 0.02);
}

/// What is known of a sky without making it is as bright as the sky that is made.
#[test]
fn the_light_is_known_without_the_sky() {
    let mut skies = Skies::default();
    for (haze, most) in [(1.0, 0.1), (0.2, 0.15), (5.0, 0.25)] {
        for step in -20..=90 {
            let up = f64::from(step).to_radians();
            for clouds in [0.0, 0.3, 1.0] {
                let sun = [0.0, sin(up), -cos(up)];
                let stars = Mat3::default();
                let heaven = Heaven { sun, stars };
                let hour = Hour {
                    heaven,
                    haze,
                    clouds,
                };
                let is = skies.at(&hour);
                let is = is.sun.0 * sin(up).max(0.0) + is.around.0;
                let off = kino_math::log2(on_floor(&hour, Own::default()) / is).abs();
                assert!(off < most, "{step} {haze} {clouds}: {off} stops");
            }
        }
    }
}

/// A plate that is middle gray is neither black nor white at any minute, and never jumps.
#[test]
fn a_picture_can_be_seen_at_every_minute() {
    for (latlong, date) in [([37.5, 0.0], "2026-06-21"), ([60.0, 10.0], "2026-12-21")] {
        let earth = Earth::new(latlong, 0.0, None);
        for clouds in [0.0, 1.0] {
            let gray = |minute: i32| {
                let heaven = Heaven::at(&earth, day_of(date).unwrap(), f64::from(minute) * 60.0);
                let hour = Hour {
                    heaven,
                    haze: 1.0,
                    clouds,
                };
                let lux = on_floor(&hour, Own::default());
                0.18 * lux / PI / kino_frame::white_at(ev_of(&hour, Own::default()))
            };
            for minute in 0..1440 {
                let [is, next] = [gray(minute), gray(minute + 1)];
                // These are 39 and 150 of 255 on a screen.
                assert!((0.0205..0.305).contains(&is), "{latlong:?} {minute}: {is}");
                let jump = kino_math::log2(next / is).abs();
                assert!(jump < 0.05, "{latlong:?} {minute}: {jump} stops");
            }
        }
    }
}

/// The floor gets much less light from a low sun than all that stands, and the sky is brighter
/// than both. Clouds are as bright on every side.
#[test]
fn an_evening_is_taken_like_an_evening() {
    let ev = |high: f64, clouds, moon| {
        let up = high.to_radians();
        let sun = [0.0, sin(up), -sin(PI / 2.0 - up)];
        let stars = Mat3::default();
        let heaven = Heaven { sun, stars };
        let hour = Hour {
            heaven,
            haze: 1.0,
            clouds,
        };
        let own = Own { sun: None, moon };
        let lux = on_floor(&hour, own);
        (ev_of(&hour, own), ev_for(lux))
    };
    for (high, wanted) in [(60.0, 15.3), (10.0, 13.4), (2.0, 11.6), (-3.0, 7.9)] {
        let (is, _) = ev(high, 0.0, None);
        assert!((is - wanted).abs() < 0.2, "{high}: {is}");
    }
    for high in [60.0, 10.0, 2.0] {
        let (is, floor) = ev(high, 1.0, None);
        assert_eq!(is, floor);
    }
    // By a moon that is much brighter than the sky one sees as well as ever.
    let (is, floor) = ev(-20.0, 0.0, Some(1.0));
    assert_eq!(is, floor);
}
