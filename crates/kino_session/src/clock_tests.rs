use kino_document::FilmId;
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::random::Dice;
use crate::{Clock, Play};

const SECOND: f64 = FLICKS_PER_SECOND as f64;

fn seconds(seconds: f64) -> Time {
    Time::from_flicks((seconds * SECOND).round() as i64)
}

/// Up to so many seconds to either side.
fn off(dice: &mut Dice, most: f64) -> f64 {
    (dice.below(20_001) as f64 / 10_000.0 - 1.0) * most
}

/// Plays a film for so many seconds on a screen, and gives the moments of the real clock and the
/// frame that is on the screen then. `device` says what a sound device counts at a moment.
fn play(
    (film, screen, long): (u32, f64, f64),
    dice: &mut Dice,
    trembles: f64,
    mut device: impl FnMut(f64, &mut Dice) -> Option<f64>,
) -> (Play, Vec<(f64, i64)>) {
    let rate = FrameRate::new(film, 1).unwrap();
    let (mut clock, mut play) = (Clock::default(), Play::default());
    let id = FilmId::new(1, [0; 10]);
    play.toggle(id, rate, i64::MAX / FLICKS_PER_SECOND);
    let (mut shown, mut asked) = (Vec::new(), 0.0);
    let pictures = (long * screen) as u32;
    for n in 0..pictures {
        let real = f64::from(n) / screen;
        while asked <= real {
            let said = device(asked, dice);
            clock.heard(said.map(seconds), seconds(100.0 + asked));
            asked += 0.1;
        }
        let now = (real + off(dice, trembles)).max(0.0);
        let time = clock.at(seconds(100.0 + now));
        play.tick(rate, 1_000_000, time);
        shown.push((real, play.frame()));
    }
    (play, shown)
}

/// How often each frame is on the screen, without the first and the last one.
fn times(shown: &[(f64, i64)]) -> Vec<usize> {
    let all: Vec<_> = shown.chunk_by(|a, b| a.1 == b.1).map(<[_]>::len).collect();
    all[1..all.len() - 1].to_vec()
}

#[test]
fn every_frame_is_on_the_screen_as_often_as_the_others() {
    for (film, screen, trembles, often) in [
        (24, 60.0, 0.001, &[2, 3][..]),
        (24, 120.0, 0.001, &[5]),
        (24, 144.0, 0.001, &[6]),
        (30, 60.0, 0.001, &[2]),
        (30, 120.0, 0.001, &[4]),
        (60, 60.0, 0.001, &[1]),
        (60, 120.0, 0.001, &[2]),
        (25, 100.0, 0.001, &[4]),
        (25, 60.0, 0.0, &[2, 3]),
    ] {
        for seed in 0..8 {
            let mut dice = Dice(seed);
            let what = (film, screen, 60.0);
            let (is, shown) = play(what, &mut dice, trembles, |_, _| None);
            // Within the first second it finds out where the screen changes.
            let times = times(&shown[screen as usize..]);
            let what = format!("{film} on {screen}, {seed}: {times:?}");
            assert!(times.iter().all(|n| often.contains(n)), "{what}");
            if film == 24 && often.len() == 2 {
                assert!(times.windows(2).all(|two| two[0] != two[1]), "{what}");
            }
            assert_eq!(is.missed(), 0, "{what}");
        }
    }
}

#[test]
fn the_picture_stays_with_a_sound_device_that_counts_faster_and_trembles() {
    for (film, faster, trembles) in [(24, 0.0005, 0.008), (24, -0.0005, 0.008), (60, 0.0005, 0.0)] {
        let mut dice = Dice(7);
        let device = |at: f64| 3.0 + at * (1.0 + faster);
        let (is, shown) = play((film, 60.0, 600.0), &mut dice, 0.0005, |at, dice| {
            Some(device(at) + off(dice, trembles))
        });
        let mut most: f64 = 0.0;
        for (at, frame) in &shown {
            let heard = (device(*at) - 3.0) * f64::from(film);
            let early = *frame as f64 - heard;
            most = most.max(early).max(-early - 1.0);
        }
        assert!(most <= 0.5, "{film} {faster}: {most} frames");
        assert!(shown.is_sorted_by(|a, b| a.1 <= b.1));
        let slips = 600.0 * 0.0005 * 60.0 + 1.0;
        assert!((is.missed() as f64) <= slips, "{}", is.missed());
    }
}

#[test]
fn it_goes_on_without_a_leap_when_a_device_comes_or_goes() {
    let mut dice = Dice(3);
    let mut clock = Clock::default();
    let mut before = clock.at(seconds(5.0)).flicks();
    let mut had = false;
    for n in 1..60_000_u32 {
        let now = 5.0 + f64::from(n) / 100.0;
        if n % 10 == 0 {
            // Every device begins with a time of its own.
            let has = n / 700 % 2 == 1;
            let own = f64::from(n / 700 * 977 % 1000);
            let said = has.then(|| seconds(own + now + off(&mut dice, 0.008)));
            clock.heard(said, seconds(now));
            assert_eq!(clock.has_device(), has);
            had |= has;
        }
        let time = clock.at(seconds(now)).flicks();
        let step = (time - before) as f64 / SECOND;
        assert!((0.007..0.013).contains(&step), "{now}: {step}");
        before = time;
    }
    assert!(had);
}

#[test]
fn it_waits_for_a_device_that_stood_still_and_follows_one_that_leapt() {
    // It stands still for a fifth of a second, and later leaves half a second out.
    let device = |at: f64| match at {
        at if at < 10.0 => at,
        at if at < 10.2 => 10.0,
        at if at < 20.0 => at - 0.2,
        at => at + 0.3,
    };
    let mut clock = Clock::default();
    let mut before = 0;
    for n in 0..3000_u32 {
        let now = f64::from(n) / 100.0;
        if n % 10 == 0 {
            clock.heard(Some(seconds(device(now))), seconds(now));
        }
        let time = clock.at(seconds(now)).flicks();
        assert!(time >= before);
        before = time;
        let settles = (10.0..11.0).contains(&now) || (20.0..20.5).contains(&now);
        let wrong = time as f64 / SECOND - device(now);
        assert!(settles || wrong.abs() < 0.002, "{now}: {wrong}");
    }
    // One that is off just once is not believed.
    clock.heard(Some(seconds(device(30.0) + 5.0)), seconds(30.0));
    let time = clock.at(seconds(30.0)).flicks() as f64 / SECOND;
    assert!((time - device(30.0)).abs() < 0.002);
}
