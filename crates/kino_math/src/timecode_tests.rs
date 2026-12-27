//! The table of what frames are called is also gone through in packages/editor/tests/time.test.ts.

use crate::{FrameRate, Sign, Time, Timecode, Typed};

const TABLE: &str = include_str!("../../../tests/values/timecodes.txt");

fn rate(text: &str) -> FrameRate {
    let (frames, seconds) = text.split_once('/').unwrap();
    FrameRate::new(frames.parse().unwrap(), seconds.parse().unwrap()).unwrap()
}

fn film(fps: &str, start: &str) -> Timecode {
    Timecode::new(start, rate(fps)).unwrap()
}

/// As `time.read` answers: the frame, or what is said. From frame 100 on.
fn read(film: Timecode, text: &str) -> Result<Typed, String> {
    let now = rate("24/1").start_of(100);
    film.read(text, now).map_err(|why| why.say)
}

#[test]
fn frames_are_called_as_in_the_table() {
    std::thread::scope(|all| {
        let mut days = 0;
        for line in TABLE.lines().filter(|line| !line.starts_with('#')) {
            let row: Vec<&str> = line.split(' ').collect();
            let [fps, start, n, name] = row[row.len() - 4..] else {
                panic!("{line}")
            };
            let n: i64 = n.parse().unwrap();
            let film = Timecode::new(start, rate(fps));
            let film = film.unwrap_or(Timecode::midnight(rate(fps)));
            if row[0] == "day" {
                days += 1;
                all.spawn(move || a_day(film, n, name));
                continue;
            }
            assert_eq!(film.write(n), name, "{line}");
            assert_eq!(film.read(name, Time::default()).unwrap().frame, n, "{line}");
        }
        assert_eq!(days, 6);
    });
}

/// Writes and reads all names of a day.
fn a_day(film: Timecode, frames: i64, sum: &str) {
    let mut hash = 0x811c_9dc5_u32;
    for frame in 0..frames {
        let name = film.write(frame);
        for byte in name.bytes().chain(*b"\n") {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
        let read = film.read(&name, Time::default()).unwrap();
        assert_eq!((read.frame, read.fixed), (frame, false), "{name}");
    }
    assert_eq!(format!("{hash:08x}"), sum, "{film:?}");
    assert!(film.write(frames).starts_with("24:00:00"));
}

#[test]
fn drop_frame_leaves_out_the_first_names_of_nine_minutes_in_ten() {
    for (fps, out, a_day) in [("30000/1001", 2, 2592), ("60000/1001", 4, 5184)] {
        let film = film(fps, "00:00:00;00");
        let mut left_out = 0;
        for minute in 0..24 * 60 {
            for f in 0..6 {
                let name = format!("{:02}:{:02}:00;{f:02}", minute / 60, minute % 60);
                let read = film.read(&name, Time::default()).unwrap();
                let is_out = minute % 10 != 0 && f < out;
                assert_eq!(read.fixed, is_out, "{name}");
                assert_eq!(film.write(read.frame) != name, is_out, "{name}");
                left_out += i32::from(is_out);
            }
        }
        assert_eq!(left_out, a_day);
    }
}

/// 24 frames a second from 0 on, at frame 100.
const TYPED: &str = "
    705 = 173 | 10705 = 1613 | 7:05 = 173 | 1:07:05 = 1613 | 00:00:07:05 = 173 | +12 = 112
    -12 = 88 | +1:00 = 124 | -1:00 = 76 | 7.2초 = 173 | 173장 = 173 | 48f = 48 | 2s = 48
    3.2+0.5 = 89 | +48 = 148 | 90 = 90 | 5 = 5 | 100 = 24 | 9000 = 2160 | 0 = 0 | 7.5 = 180
    .5 = 12 | 90:00 = 2160 | 1:00:00:00 = 86400 | 25:00:00:00 = 2160000
    100:00:00:00 = 8640000 | -00:00:01:00 = -24 | +00:00:01:00 = 124 |  7:05  = 173 | 2 S = 48
    2sec = 48 | 1분 = 1440 | 1.5min = 2160 | 4.5초 = 108 | 12프레임 = 12 | 12 frames = 12
    1초+12장 = 36 | 2s-12f = 36 | 48f*2 = 96 | 4.5s/3 = 36 | 705+12 = 185 | +2s = 148
    -0.5 = 88 | +1s+12f = 136 | ７０５ = 173 | −12 = 88 | 00:00:07;05 = 173 | 2*3.5s = 168
    7;05 = 173 | - 1:00 = 76 | 12 fr = 12 | 1 frame = 1 | 705-705 = 0 | 10-1s = -14
    48f*2/3 = 32 | 2*48f/3 = 32 | 5f/2*2 = 5 | 1s/3*3 = 24 | 705*2 = 346 | -48f*2 = 4
    １：００＋２ｓ = 72 | +1분 = 1540 | 00000705 = 173 | 1s-1s+7f = 7 | 0.5*2s = 24";

#[test]
fn what_editors_type_is_read() {
    let normal = film("24/1", "00:00:00:00");
    let mut count = 0;
    for row in TYPED
        .lines()
        .skip(1)
        .flat_map(|line| line.trim().split(" | "))
    {
        let (text, frame) = row.rsplit_once(" = ").unwrap();
        let frame = frame.parse().unwrap();
        let t = rate("24/1").start_of(frame);
        let fixed = false;
        assert_eq!(read(normal, text), Ok(Typed { frame, t, fixed }), "{text}");
        count += 1;
    }
    assert!(count >= 60, "{count}");

    for (fps, start, text, frame, fixed) in [
        ("30000/1001", "00:00:00;00", "00:01:00;00", 1800, true),
        ("30000/1001", "00:00:00;00", "00:01:00;01", 1800, true),
        ("30000/1001", "00:00:00;00", "00:01:00;02", 1800, false),
        ("30000/1001", "00:00:00;00", "00:01:00:02", 1800, false),
        ("30000/1001", "00:00:00;00", "10000", 1800, true),
        ("30000/1001", "00:00:00;00", "00:00:59;29", 1799, false),
        ("30000/1001", "00:00:00;00", "00:10:00;00", 17982, false),
        ("30000/1001", "00:00:00;00", "-00:01:00;02", -1800, false),
        ("60000/1001", "00:00:00;00", "00:01:00;03", 3600, true),
        // The hours that nobody typed are those of the start, and lengths have none.
        ("24/1", "01:00:00:00", "705", 173, false),
        ("24/1", "01:00:00:00", "01:00:07:05", 173, false),
        ("24/1", "01:00:00:00", "7:05", 173, false),
        ("24/1", "01:00:00:00", "0:7:05", 173, false),
        ("24/1", "01:00:00:00", "0:00:07:05", 173 - 86400, false),
        ("24/1", "01:00:00:00", "7.2초", 173, false),
        ("24/1", "01:00:00:00", "173f", 173, false),
        ("24/1", "01:00:00:00", "705+1:00", 197, false),
        ("120/1", "00:00:00:00", "1005", 125, false),
    ] {
        let is = read(film(fps, start), text).unwrap();
        assert_eq!((is.frame, is.fixed), (frame, fixed), "{fps} {start} {text}");
    }
}

/// What is not one of the film does not go to the nearest frame, and begins at 0.
#[test]
fn a_moment_of_a_scene_is_exactly_what_was_typed() {
    const SECOND: i64 = 705_600_000;
    let frame = SECOND / 24;
    let is = |film: Timecode, text: &str, signs: Sign| {
        let read = film.from_zero().read_exactly(text, signs).unwrap();
        (read.t.flicks(), read.frame)
    };
    let hour = film("24/1", "01:00:00:00");
    // A quarter of a frame after frame 10.
    let now = Sign::From(Time::from_flicks(10 * frame + frame / 4));
    for (text, t, n) in [
        ("7.2s", SECOND / 5 * 36, 173),
        ("7:05", 173 * frame, 173),
        ("705", 173 * frame, 173),
        ("0.01s", SECOND / 100, 0),
        ("2.5f", frame / 2 * 5, 3),
        ("+12", 22 * frame + frame / 4, 22),
        ("-0:04", 6 * frame + frame / 4, 6),
        ("+0.5s", 22 * frame + frame / 4, 22),
        ("-1:00", -14 * frame + frame / 4, -14),
        ("+0", 10 * frame + frame / 4, 10),
        ("-00:00:01:00", -24 * frame, -24),
    ] {
        assert_eq!(is(hour, text, now), (t, n), "{text}");
    }
    // Without a word of time what is in brackets is a time or a number, like 705 is.
    for (text, t) in [
        ("2s*(1+2)", 6 * SECOND),
        ("(1s+5f)*2", 58 * frame),
        ("(1+2)*2s", 6 * SECOND),
        ("(1+2)", 3 * frame),
        ("(1+2)*2", 6 * frame),
        ("(7:05+1s)/2", 197 * frame / 2),
        ("(7:05+1s)-3f", 194 * frame),
        ("((7:05))", 173 * frame),
        ("+(1s+5f)*2", 68 * frame + frame / 4),
        ("-(1s-(1f+1f))", -12 * frame + frame / 4),
        ("(0.5+1)", 13 * frame),
        ("2s*(1.5/(1+2))", SECOND),
        ("（1초＋５장）＊２", 58 * frame),
        ("7:05+(1s)", 197 * frame),
        ("( -1s + 3s ) * 1", 2 * SECOND),
    ] {
        assert_eq!(is(hour, text, now).0, t, "{text}");
    }
    // In a film that begins at one o'clock it is still the name of a frame.
    let seen = hour.read("(01:00:07:05)+1f", Time::default()).unwrap();
    assert_eq!(seen.frame, 174);
    let deep = |n: usize| format!("{}1s{}*2", "(".repeat(n), ")".repeat(n));
    assert_eq!(is(hour, &deep(32), now).0, 2 * SECOND);
    // What says how much later something comes is below 0 with a minus.
    for (text, t) in [
        ("-0.5", -12 * frame),
        ("+12", 12 * frame),
        ("-1:00", -24 * frame),
        ("6", 6 * frame),
        ("-0.25s", -6 * frame),
        ("0.25s", 6 * frame),
        ("-12f+1f", -11 * frame),
        ("+0.5s-1f", 11 * frame),
        ("-0.01s", -SECOND / 100),
    ] {
        let its = |now| is(hour, text, Sign::Its(Time::from_flicks(now))).0;
        assert_eq!(its(0), t, "{text}");
        // With a plus it is so much more, as everywhere else.
        for now in [-SECOND, 30 * frame, 5] {
            let from = if text.starts_with('+') { now } else { 0 };
            assert_eq!(its(now), from + t, "{text} {now}");
        }
    }
    // A length has the names of drop frame, too, and frames begin where the engine says.
    let drop = film("30000/1001", "01:00:00;00");
    let nothing = Sign::From(Time::default());
    let of = rate("30000/1001");
    assert_eq!(is(drop, "10:00:00", nothing).1, 17982);
    assert_eq!(is(drop, "+10:00:00", nothing).1, 17982);
    let at = Sign::From(of.start_of(1001));
    let later = (of.start_of(1002).flicks(), 1002);
    assert_eq!(is(drop, "+1", at), later);
    let why = hour.read_exactly("9e9e9s", now).unwrap_err();
    assert!(!why.too_far, "{why:?}");
    let far = Sign::From(Time::from_flicks(i64::MAX - 5));
    assert!(hour.read_exactly("+1s", far).unwrap_err().too_far);
}

#[test]
fn what_says_no_moment_is_refused_with_a_reason() {
    let normal = film("24/1", "00:00:00:00");
    let brackets = "(".repeat(10_000);
    for (text, say) in [
        ("", "\"\" is no time"),
        ("abc", "\"abc\" is no time"),
        ("7:61:05", "seconds go to 59"),
        ("1:60:00:00", "minutes go to 59"),
        ("7:05:24", "there is no frame 24 at 24 frames per second"),
        ("3..2", "\"3..2\" is no time"),
        ("2,5", "\"2,5\" is no time"),
        ("7:", "\"7:\" is no time"),
        ("1;00:00", "\"1;00:00\" is no time"),
        ("1:2:3:4:5", "\"1:2:3:4:5\" is no time"),
        (
            "2s*3s",
            "a time cannot be multiplied or divided by another one",
        ),
        ("5/2s", "nothing can be divided by a time"),
        ("5s/0", "nothing can be divided by 0"),
        ("1e9", "\"e\" is not known here"),
        ("NaN", "\"nan\" is no time"),
        ("inf", "\"inf\" is no time"),
        ("1초 12장", "\"1초 12장\" is no time"),
        ("50km/h", "\"km\" is not known here"),
        ("7:05s", "\"7:05s\" is no time"),
        ("+", "\"\" is no time"),
        ("2s*", "\"\" is no time"),
        (".", "\".\" is no time"),
        ("(1s", "a bracket is not closed"),
        ("1s)", "\"1s)\" is no time"),
        ("()", "\"\" is no time"),
        ("(1s 2s)*2", "\"2s)*2\" is no time"),
        (
            "2s*(1s)",
            "a time cannot be multiplied or divided by another one",
        ),
        ("2s/(1-1)", "nothing can be divided by 0"),
        ("2(3)", "\"2(3)\" is no time"),
        (&brackets, "there are too many brackets in each other"),
    ] {
        let why = normal.read(text, Time::default()).unwrap_err();
        assert_eq!((why.say.as_str(), why.too_far), (say, false), "{text}");
        assert!(!why.fix.is_empty(), "{text}");
    }
    let nines = "9".repeat(400);
    let far = [
        "999999999999999999999",
        "99999999999999999999s",
        "9999999999:00:00:00",
        "1s*99999999999999999999",
        &nines,
        &format!("{nines}s"),
        &format!("{}s*{0}*{0}*{0}", "9".repeat(100)),
    ];
    for text in far {
        let why = normal.read(text, Time::default()).unwrap_err();
        assert!(why.too_far, "{text} {why:?}");
    }
}

#[test]
fn a_start_is_one_timecode_that_there_is() {
    let from_0 = film("30000/1001", "00:00:00:00");
    for (text, is, fixed) in [
        ("01:00:00;00", "01:00:00;00", false),
        ("1000000", "01:00:00:00", false),
        ("00:01:00;00", "00:01:00;02", true),
        (" 1:00 ", "00:00:01:00", false),
        ("90;00", "00:01:30;00", false),
    ] {
        assert_eq!(from_0.read_start(text), Ok((is.into(), fixed)), "{text}");
    }
    let drop = film("30000/1001", "00:00:00;00");
    let read = drop.read_start("10000").unwrap();
    assert_eq!(read, ("00:01:00;02".into(), true));
    for text in [
        "+12",
        "2s",
        "1:00+1:00",
        "3.2",
        "",
        "x",
        "-00:00:01:00",
        "100:00:00:00",
    ] {
        from_0.read_start(text).unwrap_err();
    }
    let why = film("24/1", "00:00:00:00").read_start("1;00").unwrap_err();
    assert_eq!(why.say, "drop frame is only for 29.97 and 59.94");
}

#[test]
fn a_start_goes_along_to_another_rate() {
    for (start, from, to, is) in [
        ("01:00:00;28", "30000/1001", "24/1", Some("01:00:00:22")),
        ("01:00:00;28", "30000/1001", "60000/1001", None),
        (
            "00:01:00;02",
            "30000/1001",
            "60000/1001",
            Some("00:01:00;04"),
        ),
        ("01:00:00:20", "24/1", "30/1", None),
        ("01:00:00:59", "60/1", "24000/1001", Some("01:00:00:23")),
        ("01:00:00:110", "120/1", "60/1", Some("01:00:00:55")),
        // What was wrong before stays.
        ("25:61:61:99", "24/1", "30/1", None),
        ("00:00:00:24", "24/1", "12/1", None),
    ] {
        let moved = Timecode::moved(start, rate(from), rate(to));
        assert_eq!(moved.as_deref(), is, "{start} {from} {to}");
    }
}

#[test]
fn a_million_moments_come_back() {
    const RATES: [&str; 13] = [
        "24/1",
        "25/1",
        "30/1",
        "48/1",
        "50/1",
        "60/1",
        "120/1",
        "24000/1001",
        "30000/1001",
        "60000/1001",
        "120000/1001",
        "30000/1001 ;",
        "60000/1001 ;",
    ];
    let films: Vec<Timecode> = RATES
        .iter()
        .flat_map(|one| ["00", "01", "10"].map(|hour| (one, hour)))
        .map(|(one, hour)| {
            let (fps, last) = one.split_once(' ').unwrap_or((one, ":"));
            film(fps, &format!("{hour}:00:00{last}00"))
        })
        .collect();
    let mut seed = 45_u64;
    for n in 0..1_000_000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let frame = (seed >> 33) as i64 % 20_000_001 - 10_000_000;
        let film = films[n % films.len()];
        let name = film.write(frame);
        let is = film.read(&name, Time::default()).unwrap();
        assert_eq!((is.frame, is.fixed), (frame, false), "{name} {film:?}");
    }
}

#[test]
fn no_text_and_no_rate_breaks_it() {
    const LETTERS: &str = "0123456789+-*/:;. sfm초장분−９ａ,e\u{0}é𝟙";
    let letters: Vec<char> = LETTERS.chars().collect();
    let mut seed = 19_u64;
    let mut dice = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % below
    };
    let mut read = [0; 2];
    for n in 0..10_000 {
        // Any letter there is, or those of a time, or only digits.
        let mut text = || -> String {
            let one = |_| match n % 3 {
                0 => char::from_u32(dice(0x11_0000) as u32).unwrap_or(' '),
                1 => letters[dice(letters.len())],
                _ => letters[dice(10)],
            };
            (0..n % 23).map(one).collect()
        };
        let (text, start) = (text(), text());
        let start = [
            start,
            format!("0{}:00:{}:{:02}", n % 9, 10 + n % 50, n % 99),
        ];
        let start = &start[n % 2];
        let rates = [
            (24, 1),
            (30_000, 1001),
            (60_000, 1001),
            (u32::MAX, 1),
            (1, u32::MAX),
        ];
        let any = (1 + dice(500) as u32, 1 + dice(20) as u32);
        let [rate, to] = [dice(6), dice(6)].map(|at| {
            let (frames, seconds) = *rates.get(at).unwrap_or(&any);
            FrameRate::new(frames, seconds).unwrap()
        });
        let film = Timecode::new(start, rate).unwrap_or(Timecode::midnight(rate));
        for frame in [i64::MIN, i64::MAX] {
            assert!(film.write(frame).is_ascii());
        }
        if let Some(moved) = Timecode::moved(start, rate, to) {
            assert!(Timecode::new(&moved, to).is_ok(), "{start} {moved}");
        }
        for now in [Time::default(), Time::from_flicks(i64::MAX)] {
            if let Ok(is) = film.read(&text, now) {
                assert_eq!(rate.start_of(is.frame), is.t, "{text}");
                read[0] += 1;
            }
        }
        if let Ok((is, _)) = film.read_start(&text) {
            assert!(Timecode::new(&is, rate).is_ok(), "{text} {is}");
            read[1] += 1;
        }
    }
    assert!(read[0] > 1000 && read[1] > 100, "{read:?}");
}
