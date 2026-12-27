use std::f64::consts::TAU;

use crate::Rate;

fn sine(hertz: f64, rate: u32, at: i64) -> f64 {
    kino_math::sin(hertz * at as f64 / f64::from(rate) * TAU)
}

/// A sine with another number of samples: the most that it is off from what it should be, and the
/// most that there is of it.
fn changed(rate: &Rate, hertz: f64, first: i64) -> [f64; 2] {
    let (from, many) = rate.needs(first, 3000);
    let line: Vec<f32> = (from..from + many as i64)
        .map(|at| sine(hertz, rate.from, at) as f32)
        .collect();
    let mut to = vec![0.0; 3000];
    rate.change(first, &line, &mut to, 1);
    let mut most = [0.0_f64; 2];
    for (at, x) in (first..).zip(to) {
        let off = f64::from(x) - sine(hertz, rate.to, at);
        most = [most[0].max(off.abs()), most[1].max(f64::from(x.abs()))];
    }
    most
}

/// Whatever both can have is the same sine at the same time, and what the other one cannot have is
/// gone: 120 dB less.
#[test]
fn a_sine_stays_what_it_is() {
    const LEAST: f64 = 1e-6;
    let rates = [
        (44_100, 48_000),
        (48_000, 44_100),
        (48_000, 96_000),
        (96_000, 48_000),
        (192_000, 48_000),
        (22_050, 48_000),
        (8000, 48_000),
        (44_100, 96_000),
        // One that divides into more places than are kept.
        (11_127, 48_000),
        (47_999, 48_000),
    ];
    for (from, to) in rates {
        let rate = Rate::new(from, to);
        let half = f64::from(from.min(to)) / 2.0;
        for part in [0.005, 0.1, 0.33, 0.6, 0.8, 0.906] {
            for first in [0, 1, 777_777_777] {
                let [off, _] = changed(&rate, half * part, first);
                assert!(off < LEAST, "{from} to {to}, {part} at {first}: {off:e}");
            }
        }
        // Nothing else comes of it either.
        for part in [1.094, 1.3, 1.9] {
            let hertz = half * part;
            if from > to && hertz < f64::from(from) / 2.0 {
                let [_, most] = changed(&rate, hertz, 5);
                assert!(most < LEAST, "{from} to {to}, {part}: {most:e}");
            }
        }
    }
}

/// What never changes stays the same number, and there are as many samples as there have to be.
#[test]
fn it_is_as_loud_and_as_long_as_before() {
    let rate = Rate::new(44_100, 48_000);
    let (_, many) = rate.needs(12_345, 500);
    let mut to = vec![0.0; 1000];
    rate.change(12_345, &vec![0.5; many], &mut to[1..], 2);
    let worst = to[1..].iter().step_by(2).map(|x| (x - 0.5).abs());
    assert!(worst.fold(0.0, f32::max) < 2e-7);
    assert!(to.iter().step_by(2).all(|x| *x == 0.0));
    let counts = [0, 1, 147, 148, 44_100, i64::MAX].map(|frames| rate.count(frames));
    assert_eq!(counts, [0, 2, 160, 162, 48_000, i64::MAX]);
    assert_eq!(Rate::new(96_000, 48_000).count(5), 3);
}
