use kino_math::Time;

use crate::json::Json;
use crate::records::Speed;
use crate::scene_records::{Clock, Hold, Stepped};
use crate::tests::Random;

/// A frame of 24 in a second.
const FRAME: i64 = 29_400_000;

/// `10f+1` and `-3f`, or a number of flicks.
fn flicks(text: &str) -> i64 {
    let (frames, more) = text.split_once('f').unwrap_or(("0", text));
    let more = if more.is_empty() { "0" } else { more };
    frames.parse::<i64>().unwrap() * FRAME + more.parse::<i64>().unwrap()
}

fn clock(text: &str) -> Clock {
    let words = text.split_inclusive([',', ':', '[', ']', '{', '}']);
    let words = words.map(|word| {
        let (is, end) = word.split_at(word.len() - 1);
        match is.strip_suffix('f').map(str::parse::<i64>) {
            Some(Ok(frames)) => format!("{}{end}", frames * FRAME),
            _ => word.into(),
        }
    });
    let text = words.collect::<String>();
    Json::read(&text, 1).unwrap().to().unwrap()
}

/// Calculated by hand: a clock, moments of the scene, and which of its own these are.
const TABLE: &str = r#"
{} | 7f=7f -5=-5
{"shift":3f} | 0=-3f 3f=0 10f=7f
{"rate":[1,2]} | 10f=5f 1=1 -1=0 3=2 -3f=-1f-14700000
{"rate":[2,1]} | 10f=20f -1f=-2f
{"rate":[3,7]} | 7f=3f 14f=6f 1=0 2=1
{"rate":[-1,1]} | 10f=-10f -2f=2f
{"rate":[-1,2]} | 10f=-5f 1=0 3=-1
{"rate":[0,1],"shift":3f} | 10f=0 -9f=0
{"shift":2f,"rate":[1,2]} | 10f=4f 0=-1f
{"hold":[{"at":10f,"len":4f}]} | -2f=-2f 9f=9f 10f=10f 10f+1=10f 13f=10f 14f=10f 14f+1=10f+1 15f=11f
{"hold":[{"at":10f,"len":2f},{"at":10f,"len":3f}]} | 10f=10f 12f=10f 14f=10f 15f=10f 16f=11f
{"hold":[{"at":12f,"len":1f},{"at":10f,"len":4f}]} | 13f=10f 15f=11f 16f=12f 17f=12f 18f=13f
{"hold":[{"at":-5f,"len":2f}]} | -6f=-6f -4f=-5f -3f=-5f 0=-2f
{"shift":5f,"hold":[{"at":10f,"len":4f}]} | 14f=9f 15f=10f 19f=10f 20f=11f
{"rate":[1,2],"hold":[{"at":5f,"len":4f}]} | 8f=4f 10f=5f 14f=5f 16f=6f
{"rate":[2,1],"hold":[{"at":10f,"len":4f}]} | 4f=8f 5f=10f 9f=10f 10f=12f
{"rate":[2,1],"hold":[{"at":5,"len":10}]} | 2=4 3=6 12=6 13=6 14=8
{"rate":[-1,1],"hold":[{"at":-10f,"len":4f}]} | 9f=-9f 10f=-10f 14f=-10f 15f=-11f
{"rate":[-1,1],"hold":[{"at":2f,"len":4f}]} | -3f=3f -2f=2f 2f=2f 3f=1f
{"rate":[0,1],"hold":[{"at":0,"len":4f}]} | -1f=0 2f=0
{"step":[{"every":1}]} | 0=0 1f=1f 1f+5=1f -1f=-1f
{"step":[{"every":2}]} | 0=0 1f=0 2f=2f 2f-1=2f 2f-2=0 3f=2f -1f=-2f -2f=-2f -3f=-4f
{"step":[{"every":3}]} | 5f=3f 6f=6f -1f=-3f
{"step":[{"every":2,"fps":[30000,1001]}]} | 70630560=47087040 -23543520=-47087040
{"step":[{"every":2,"fps":[11,1]}]} | 192436364=128290910 128290909=128290910 128290908=0 256581819=256581819 -64145454=-128290909
{"step":[{"every":3,"fps":[11,1]}]} | 128290910=0 192436364=192436364 -64145454=-192436363
{"step":[{"range":[3f,8f],"every":2}]} | 2f=2f 3f=3f 4f=3f 5f=5f 7f=7f 8f=8f 9f=9f
{"step":[{"every":4},{"range":[5f,7f],"every":1}]} | 3f=0 4f=4f 5f=5f 6f=6f 7f=7f 8f=8f 9f=8f
{"step":[{"range":[0,8f],"every":4},{"range":[2f,6f],"every":2}]} | 1f=0 2f=2f 3f=2f 5f=4f 6f=6f 7f=6f 8f=8f
{"step":[{"every":2}],"hold":[{"at":4f,"len":2f}]} | 4f=4f 5f=4f 6f=4f 7f=4f 8f=6f
{"step":[{"every":2}],"shift":1f} | 0=-1f 1f=-1f 2f=1f 3f=1f
{"step":[{"every":2}],"rate":[-2,1]} | 1f=0 2f=-4f 3f=-4f
{"step":[{"every":0},{"every":-2},{"every":2,"range":[9f,1f]}]} | 5f=5f 3=3
{"hold":[{"at":2f,"len":0},{"at":2f,"len":-9f}]} | 1f=1f 5f=5f
"#;

#[test]
fn a_clock_is_what_somebody_calculated_by_hand() {
    let lines = TABLE.trim().lines();
    assert!(lines.clone().count() >= 30);
    for line in lines {
        let (is, all) = line.split_once(" | ").unwrap();
        let clock = clock(is);
        for one in all.split(' ') {
            let (t, own) = one.split_once('=').unwrap();
            let is = clock.own(Time::from_flicks(flicks(t)));
            assert_eq!(is.flicks(), flicks(own), "{line}: {one}");
        }
    }
}

fn some_clock(random: &mut Random, far: i64) -> Clock {
    let time = |random: &mut Random| {
        Time::from_flicks(((random.next() as i64) % far.saturating_mul(2)).saturating_sub(far / 2))
    };
    let rates = [
        (1, 1),
        (1, 2),
        (2, 1),
        (-1, 1),
        (3, 7),
        (-5, 3),
        (i32::MAX, 1),
        (i32::MIN, 1),
    ];
    let (above, below) = rates[random.below(if far > FRAME * 1000 { 8 } else { 6 })];
    Clock {
        shift: time(random),
        rate: Speed(above, below),
        hold: (0..random.below(4))
            .map(|_| Hold {
                at: time(random),
                len: time(random),
                ..Hold::default()
            })
            .collect(),
        step: (0..random.below(3))
            .map(|_| Stepped {
                range: (random.below(2) == 0).then(|| [time(random), time(random)]),
                every: random.below(4) as i64,
                fps: [[24, 1], [30_000, 1001], [11, 1], [0, 1]][random.below(4)],
                ..Stepped::default()
            })
            .collect(),
        ..Clock::default()
    }
}

/// How far its own time is on the way it goes.
fn on(clock: &Clock, own: Time) -> i128 {
    let own = i128::from(own.flicks());
    if clock.runs_back() { -own } else { own }
}

#[test]
fn a_clock_never_turns_around_and_can_be_asked_the_other_way() {
    let random = &mut Random::new(39);
    let after = |t: Time, by: i64| Time::from_flicks(t.flicks().saturating_add(by));
    for round in 0..10_000 {
        let clock = some_clock(random, FRAME * 100);
        let far = FRAME * 200;
        let mut some = || Time::from_flicks(random.next() as i64 % far);
        let mut times: Vec<Time> = (0..12).map(|_| some()).collect();
        times.sort();
        for two in times.windows(2) {
            let [a, b] = [two[0], two[1]].map(|t| on(&clock, clock.own(t)));
            assert!(a <= b, "{round}: {clock:?} at {two:?}");
        }
        let own = some();
        let t = clock.seen_at(own).unwrap();
        let beyond = |t| on(&clock, clock.own_between(t)) - on(&clock, own);
        let most = clock.times().ceil() as i128;
        assert!(
            (0..most.max(1)).contains(&beyond(t)),
            "{round}: {clock:?} {own:?}"
        );
        assert!(beyond(after(t, -1)) < 0, "{round}: {clock:?} {own:?}");

        let mut range = [some(), some()];
        range.sort();
        let [from, until] = clock.during(range);
        let is_in = |t: i64| (range[0]..range[1]).contains(&clock.own(Time::from_flicks(t)));
        if from < until {
            assert!(
                is_in(from) && is_in(until - 1),
                "{round}: {clock:?} {range:?}"
            );
            assert!(
                !is_in(from - 1) && !is_in(until),
                "{round}: {clock:?} {range:?}"
            );
        }
        for t in &times {
            let is = (from..until).contains(&t.flicks());
            assert_eq!(is, is_in(t.flicks()), "{round}: {clock:?} {range:?} {t:?}");
        }
    }
    // Numbers that are far too large are cut off, and nothing else happens.
    for _ in 0..10_000 {
        let clock = some_clock(random, i64::MAX);
        let mut times = [i64::MIN, random.next() as i64, 0, i64::MAX].map(Time::from_flicks);
        times.sort();
        assert!(
            times.is_sorted_by_key(|t| on(&clock, clock.own(*t))),
            "{clock:?}"
        );
        let _ = (clock.seen_at(times[1]), clock.during([times[1], times[2]]));
        let _ = clock.times_at(times[2]);
    }
}

#[test]
fn what_stands_still_is_never_or_always_there() {
    let still = clock(r#"{"rate":[0,1],"shift":3f}"#);
    let range = |from: i64, end: i64| still.during([from, end].map(Time::from_flicks));
    assert_eq!(still.seen_at(Time::default()), None);
    assert_eq!(range(-5, 5), [i64::MIN, i64::MAX]);
    for [from, end] in [range(1, 9), range(-9, 0)] {
        assert!(from >= end);
    }
    let usual = Clock::default();
    assert!(usual.is_usual() && !still.is_usual());
    assert_eq!(usual.during([3, 1].map(Time::from_flicks)), [3, 1]);
}
