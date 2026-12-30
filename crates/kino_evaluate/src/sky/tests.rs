use kino_document::{Given, SunWay, Value, World, day_of};
use kino_math::{Time, sin};

use super::bright::on_floor;
use super::hour::under;
use super::way::{When, stands};
use super::*;

/// One of those that the app gives.
fn world(name: &str) -> World {
    Given::default().world_called(name).unwrap().clone()
}

/// The calendar of the sun of the earth, without what the air does.
fn plain_way() -> SunWay {
    let mut way = world("earth").suns.get("sun").unwrap().way.clone();
    way.calendar.as_mut().unwrap().bends = None;
    way
}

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
    let (way, spin) = (plain_way(), world("earth").spin);
    for (latlong, zone, date, all) in PLACES {
        for (hour, [high, around]) in [0.0, 6.0, 9.0, 12.0, 15.0, 18.0].into_iter().zip(all) {
            for north in [0.0, 30.0] {
                let spot = Spot::new(latlong, north, Some(zone));
                let when = When {
                    day: day_of(date).unwrap(),
                    seconds: hour * 3600.0,
                };
                let (sun, _) = stands(&way, spin, &spot, when, Time::default());
                let turn = (around + north).to_radians();
                let high = high.to_radians();
                let is = [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)];
                let off = kino_math::length(kino_math::subtract(sun, is)).to_degrees();
                assert!(off < 0.02, "{latlong:?} {date} {hour}: {off} degrees");
            }
        }
    }
}

/// How this sky is with all its suns so many degrees high.
fn at_height(world: &World, degrees: f64, clouds: f64) -> Hour {
    let mut world = world.clone();
    for sun in world.suns.values_mut() {
        sun.way = SunWay {
            high: Value::Fixed(degrees),
            ..SunWay::default()
        };
    }
    hour_in(&world, 0.0, clouds)
}

/// So many seconds after midnight, with the clocks of Greenwich.
fn hour_in(world: &World, seconds: f64, clouds: f64) -> Hour {
    let spot = Spot::new(world.latlong, 0.0, None);
    let day = day_of("2026-06-21").unwrap();
    under(
        world,
        &spot,
        When { day, seconds },
        (1.0, clouds),
        Time::default(),
    )
}

fn high(degrees: f64, clouds: f64) -> Shines {
    at_height(&world("earth"), degrees, clouds).shines()
}

/// All that its suns bring onto what faces them.
fn suns(is: &Shines) -> f64 {
    is.suns.iter().map(|sun| sun.lux).sum()
}

/// As much as is measured outside: on a clear noon about 100,000 lux, and less than 1,000 without
/// the sun at the horizon.
#[test]
fn it_is_as_bright_as_outside() {
    let all = |degrees: f64| {
        let is = high(degrees, 0.0);
        (suns(&is) * sin(degrees.to_radians()).max(0.0), is.around.0)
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
    let [noon, low] = [60.0, 3.0].map(|degrees| high(degrees, 0.0).suns[0].color);
    assert!(noon[0] / noon[2] < 1.3 && low[0] / low[2] > 3.0);
    let sky = high(60.0, 0.0).around.1;
    assert!(sky[2] > 1.4 * sky[0], "{sky:?}");
}

/// Whether nothing of one sky is much brighter than in the other, by so much of the brightest.
fn near([now, last]: [&Shines; 2], by: f64) -> bool {
    let near = |a: f64, b: f64, by: f64| (a - b).abs() <= by * a.max(b) + 0.01;
    let [a, b] = [now, last].map(|is| is.sky.suns[0].table.as_flattened());
    let most = a.iter().chain(b).fold(0.0, |most: f32, x| most.max(*x));
    let light = [suns(now), suns(last)];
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
    let all = |from: i32, to: i32, step: f64, by: f64| {
        let mut last = high(f64::from(from) * step, 0.0);
        for at in from + 1..=to {
            let now = high(f64::from(at) * step, 0.0);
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
    let worlds = ["earth", "mars", "two"].map(world);
    let hour = |n: i32| hour_in(&worlds[n as usize % 3], f64::from(n) * 7000.0, 0.25);
    let there: Vec<_> = (0..12).map(|n| hour(n).shines()).collect();
    for n in [11, 3, 3, 7, 0, 5, 11, 2] {
        assert_eq!(hour(n).shines(), there[n as usize]);
    }
}

/// Clouds take the shadows away and make everything gray and darker.
#[test]
fn clouds_take_the_sun_away() {
    let [clear, half, gray] = [0.0, 0.5, 1.0].map(|clouds| high(50.0, clouds));
    assert!(gray.suns.is_empty() && gray.sky.suns[0].disc == [0.0; 3] && gray.sky.clear == 0.0);
    assert!((suns(&half) / suns(&clear) - 0.5).abs() < 1e-6);
    assert!(
        (8_000.0..25_000.0).contains(&gray.around.0),
        "{}",
        gray.around.0
    );
    let [r, g, b] = gray.around.1;
    assert!((r - g).abs() < 0.02 && (b - g).abs() < 0.02);
}

/// How bright a gray floor is in a picture, and the sky for every way around, where 1 is white.
fn seen(hour: &Hour) -> (f64, [f64; bright::VIEWS]) {
    let white = kino_frame::white_at(ev_of(hour, Own::default()));
    let floor = 0.18 * on_floor(hour, Own::default()) / PI / white;
    (floor, hour.shines().views.map(|sky| sky / white))
}

/// Something gray is neither black nor white at any minute, and never jumps, wherever that is.
#[test]
fn a_picture_can_be_seen_at_every_minute() {
    // While the sun goes down every minute counts, and else one of many.
    let evening = (1140..1260).collect::<Vec<i32>>();
    let day = (0..=1440).step_by(80).collect::<Vec<_>>();
    for (name, clouds, minutes) in [
        ("earth", 0.0, &evening),
        ("earth", 0.0, &day),
        ("earth", 1.0, &day),
        ("mars", 0.0, &day),
        ("far", 0.0, &day),
        ("two", 0.0, &day),
        ("long", 0.0, &day),
    ] {
        let world = world(name);
        let gray = |minute: i32| seen(&hour_in(&world, f64::from(minute) * 60.0, clouds)).0;
        let mut is = gray(minutes[0]);
        for two in minutes.windows(2) {
            let next = gray(two[1]);
            assert!((0.009..0.305).contains(&next), "{name} {two:?}: {next}");
            let jump = kino_math::log2(next / is).abs();
            assert!(two[1] - two[0] > 1 || jump < 0.08, "{two:?}: {jump} stops");
            is = next;
        }
    }
}

/// While it gets dark a picture gets darker, wherever one looks. Only the sky over a sun that went
/// down gets a little brighter in it first, because it really is so much brighter than all else.
#[test]
fn an_evening_gets_darker_all_around() {
    for name in ["earth", "mars"] {
        let world = world(name);
        let (floor, _) = seen(&at_height(&world, 60.0, 0.0));
        let night = seen(&at_height(&world, -20.0, 0.0)).0;
        assert!(
            (3.0..16.0).contains(&(floor / night)),
            "{name}: {floor} {night}"
        );
        let mut least = [f64::MAX; bright::VIEWS + 1];
        for step in 0..=80 {
            let (floor, views) = seen(&at_height(&world, 60.0 - f64::from(step), 0.0));
            // A picture has as much of both.
            let all = views.map(|sky| f64::midpoint(sky, floor));
            let all = std::iter::once(floor).chain(all);
            for (way, (is, least)) in all.zip(&mut least).enumerate() {
                let high = 60.0 - f64::from(step);
                let more = kino_math::log2(is / *least);
                // Until it is down one sees the light of the sun in the sky.
                if high <= 0.0 {
                    assert!(more < 0.7, "{name} {way} at {high}: {more} stops");
                }
                *least = if high > 0.0 { is } else { least.min(is) };
            }
        }
    }
}

/// Clouds are as bright on every side, and by a moon that is much brighter than the sky one sees
/// more.
#[test]
fn what_shines_besides_counts() {
    let earth = world("earth");
    let gray = at_height(&earth, 10.0, 1.0).shines().views;
    assert!(
        gray.iter().all(|is| (is / gray[0] - 1.0).abs() < 1e-3),
        "{gray:?}"
    );
    let night = at_height(&earth, -20.0, 0.0);
    let moon = Own {
        moon: Some(5.0),
        ..Own::default()
    };
    let [without, with] = [Own::default(), moon].map(|own| ev_of(&night, own));
    assert!(with > without + 1.5, "{without} {with}");
}

/// Light only adds up: a sky with several suns is all of their skies on top of each other.
#[test]
fn many_suns_are_as_bright_as_all_of_them() {
    let mut all = world("two");
    all.night.lux = 0.0;
    let mut third = all.suns.get("sun").unwrap().clone();
    third.way = SunWay {
        high: Value::Fixed(20.0),
        around: Value::Fixed(-70.0),
        ..SunWay::default()
    };
    all.suns.insert("third".into(), third);
    let alone = |name: &str| {
        let mut one = all.clone();
        one.suns.retain(|is, _| is == name);
        assert_eq!(one.suns.len(), 1);
        hour_in(&one, 50_000.0, 0.0).shines()
    };
    let is = hour_in(&all, 50_000.0, 0.0).shines();
    let ones = ["sun", "sun2", "third"].map(alone);
    assert_eq!((is.suns.len(), is.sky.suns.len()), (3, 3));
    let sum: f64 = ones.iter().map(|one| one.around.0).sum();
    assert!(
        (is.around.0 / sum - 1.0).abs() < 0.01,
        "{} {sum}",
        is.around.0
    );
    for (n, one) in ones.iter().enumerate() {
        assert_eq!(is.suns[n], one.suns[0]);
        assert_eq!(is.sky.suns[n], one.sky.suns[0]);
        let more: f64 = ones.iter().map(|one| one.views[n]).sum();
        assert!((is.views[n] / more - 1.0).abs() < 1e-9);
    }
}

/// A day can be 40 hours long, and the sun not as strong each time.
#[test]
fn a_day_is_as_long_as_somebody_says() {
    let long = world("long");
    let up = |hours: f64| hour_in(&long, hours * 3600.0, 0.0).suns[0];
    for day in 0..4 {
        let noon = f64::from(day) * 40.0 + 20.0;
        let is = up(noon);
        let high = kino_math::atan2(is.toward[1], is.toward[2].abs()).to_degrees();
        assert!((high - 55.0).abs() < 1e-6, "{high}");
        let strong = [1.0, 0.35, 0.7, 1.0][day as usize];
        assert!((is.light[1] / 122_000.0 - strong).abs() < 1e-9, "{day}");
        assert!(up(noon + 20.0).toward[1] < -0.2 && up(noon + 13.0).toward[1] < 0.0);
        assert!((up(noon + 3.0).toward[1] - up(noon - 3.0).toward[1]).abs() < 1e-9);
    }
}

/// Where nothing scatters the light the sky is black by day, and the sun as strong as it is.
#[test]
fn without_air_the_sky_is_black() {
    let mut moon = world("moon");
    moon.night.lux = 0.0;
    let is = at_height(&moon, 40.0, 0.0).shines();
    assert!((suns(&is) / 128_000.0 - 1.0).abs() < 1e-6, "{}", suns(&is));
    let above = &is.sky.suns[0].table[..Sky::ABOVE * Sky::WIDE];
    assert!(above.iter().all(|light| *light == [0.0; 3]));
    assert_eq!(is.around.0, 0.0);
    // And below there is the ground.
    assert!(is.sky.suns[0].table.last().unwrap()[0] > 1000.0);
}

/// On Mars the dust sends blue light forward: it is blue around a low sun, and brown elsewhere.
#[test]
fn an_evening_on_mars_is_blue_around_the_sun() {
    let is = at_height(&world("mars"), 5.0, 0.0).shines();
    let table = &is.sky.suns[0].table;
    let row = Sky::WIDE * 18;
    let [near, far] = [table[row + 4], table[row + Sky::WIDE - 1]];
    let blue = |[r, _, b]: [f32; 3]| b / r;
    assert!(blue(near) > 1.5 * blue(far), "{near:?} {far:?}");
}
