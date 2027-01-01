//! Films that play by a clock made by hand. Nothing is shown on a screen here, but what would
//! be is calculated.

use kino_commands::run_file;
use kino_document::{Files, PlacementId};
use kino_gpu::GpuError;
use kino_math::FLICKS_PER_SECOND;

use super::*;

const TWO_SHOTS: &str = include_str!("../../../../tests/commands/two-shots.txt");
const FILM: &str = "fi_01kdvdna01e008000000000001";
const SCENE: &str = "sc_01kdvdna02e008000000000002";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const BALL: &str = "pl_01kdvdna0be00800000000000b";

/// Two shots of five seconds, in which a box always moves.
fn ten_seconds() -> Files {
    let text = TWO_SHOTS
        .replace(r#""t":2822400000"#, r#""t":7056000000"#)
        .replace(r#""length":1764000000"#, r#""length":3528000000"#)
        .replace(r#""length":1058400000"#, r#""length":3528000000"#);
    run_file(&Files::new(), &text).unwrap().files
}

/// `None` where there is no graphics card. CI does not allow that.
pub fn engine() -> Option<Engine> {
    match pollster::block_on(Engine::start()) {
        Ok(mut engine) => {
            engine.open(&ten_seconds()).unwrap();
            Some(engine)
        }
        Err(GpuError::NoCard(_)) if std::env::var_os("KINO_GPU").is_none() => None,
        Err(e) => panic!("{e}"),
    }
}

pub fn film() -> FilmId {
    FilmId::parse(FILM).unwrap()
}

fn thousandths(of_a_second: i64) -> Time {
    Time::from_flicks(of_a_second * FLICKS_PER_SECOND / 1000)
}

fn play(engine: &mut Engine, name: &str, rest: &str) -> String {
    let args = format!(r#""film":"{FILM}"{rest}"#);
    let said = engine.play(&format!(r#"{{"name":"{name}","args":{{{args}}}}}"#));
    said.trim_end().into()
}

fn run(engine: &mut Engine, name: &str, args: &str) {
    let said = engine.run(&format!(
        r#"{{"name":"{name}","args":{args},"by":"pe_me"}}"#
    ));
    assert!(said.starts_with(r#"{"changed""#), "{said}");
}

fn state(engine: &mut Engine) -> String {
    let said = engine.ask(r#"{"name":"play.state"}"#);
    said.trim_end().into()
}

fn is(at: i64, playing: bool, missed: i64) -> String {
    let rate = i32::from(playing);
    let begin = format!(r#"{{"film":"{FILM}","at":{at},"playing":{playing},"missed":{missed}"#);
    format!(r#"{begin},"rate":{rate},{WHOLE}}}"#)
}

/// All of the film, and once.
const WHOLE: &str = r#""from":null,"to":null,"again":false"#;

#[test]
fn a_film_that_plays_shows_the_same_as_each_frame_alone() {
    let (Some(mut engine), Some(mut other)) = (engine(), engine()) else {
        return;
    };
    assert_eq!(play(&mut engine, "play.toggle", ""), is(0, true, 0));
    // Numbers are written so that no two different ones look the same.
    let text = |moment: &FilmMoment| format!("{:?}", moment.at.moment);
    let mut shown = Vec::new();
    for n in 0..=600 {
        let now = Time::from_flicks(n * FLICKS_PER_SECOND / 60);
        if let Some(Played(Some(moment))) = engine.next_moment(now, 0) {
            shown.push(text(&moment));
        }
    }
    assert_eq!(state(&mut engine), is(239, false, 0));
    assert_eq!(shown.len(), 240);
    for n in (0..240).rev() {
        let alone = other.film_moment(film(), n as i64, None).unwrap();
        assert!(shown[n] == text(&alone), "frame {n}");
        assert!(n == 0 || shown[n] != shown[n - 1], "frame {n}");
    }
}

#[test]
fn a_film_begins_with_what_is_on_the_screen_already() {
    let Some(mut engine) = engine() else { return };
    let mut begins = |shows: &[i64], change: bool| {
        for n in shows {
            engine.show_film(film(), *n, None);
        }
        if change {
            let red = r#"{"kind":"color","color":{"space":"srgb","v":[1,0,0]}}"#;
            let args = format!(r#"{{"scene":"{SCENE}","sky":{red}}}"#);
            run(&mut engine, "scene.setSky", &args);
        }
        play(&mut engine, "play.toggle", "");
        let stands = engine.stands();
        // Only the first frame can be there already, and then the clock begins with it.
        assert!(engine.next_moment(thousandths(0), 0).is_some());
        engine.show_film(film(), 0, None);
        assert!(!engine.stands());
        play(&mut engine, "play.seek", r#","t":0"#);
        play(&mut engine, "play.toggle", "");
        stands
    };
    assert!(begins(&[5, 0], false));
    assert!(!begins(&[0, 5], false));
    assert!(!begins(&[], false));
    assert!(!begins(&[0], true));
}

#[test]
fn a_card_that_cannot_keep_up_gets_no_more_to_do() {
    let Some(mut engine) = engine() else { return };
    play(&mut engine, "play.toggle", "");
    assert!(engine.next_moment(thousandths(0), 1).is_some());
    assert!(engine.next_moment(thousandths(42), 1).is_some());
    for n in 1..=6 {
        assert!(engine.next_moment(thousandths(n * 100), 2).is_none());
        assert_eq!(state(&mut engine), is(1, true, 0));
    }
    let Played(moment) = engine.next_moment(thousandths(700), 0).unwrap();
    assert_eq!(moment.unwrap().k, 16);
    assert_eq!(state(&mut engine), is(16, true, 14));
}

#[test]
fn a_film_begins_when_its_first_pictures_are_drawn() {
    let Some(mut engine) = engine() else { return };
    assert!(engine.rehearsed(thousandths(0)));
    play(&mut engine, "play.toggle", "");
    engine.play_on(thousandths(0)).unwrap();
    // There is no screen here, so nothing is ever on its way to one.
    assert!(!engine.rehearsed(thousandths(900)));
    assert_eq!(state(&mut engine), is(0, true, 0));
    assert!(engine.rehearsed(thousandths(2000)));
    assert_eq!(engine.play_on(thousandths(2010)), None);
    engine.play_on(thousandths(2042)).unwrap();
    assert_eq!(state(&mut engine), is(1, true, 0));
    assert!(engine.rehearsed(thousandths(2050)));
    // The next time it is fast.
    play(&mut engine, "play.seek", r#","t":0"#);
    engine.play_on(thousandths(3000)).unwrap();
    assert!(engine.rehearsed(thousandths(3017)));
}

#[test]
fn what_else_is_to_be_seen_comes_with_the_next_picture_or_soon() {
    let Some(mut engine) = engine() else { return };
    play(&mut engine, "play.toggle", "");
    engine.play_on(thousandths(0)).unwrap();
    assert_eq!(engine.play_on(thousandths(10)), None);
    engine.show_soon();
    engine.show_soon();
    let said = engine.play_on(thousandths(20)).unwrap();
    assert!(
        said.contains(r#""at":0,"#) && said.contains(r#""k":0,"#),
        "{said}"
    );
    assert_eq!(engine.play_on(thousandths(22)), None);
    engine.show_soon();
    engine.play_on(thousandths(42)).unwrap();
    assert_eq!(engine.play_on(thousandths(50)), None);
    assert_eq!(state(&mut engine), is(1, true, 0));
}

#[test]
fn what_is_done_and_what_is_said_are_the_same() {
    let Some(mut engine) = engine() else { return };
    let nothing = format!(r#"{{"film":null,"at":0,"playing":false,"missed":0,"rate":0,{WHOLE}}}"#);
    assert_eq!(state(&mut engine), nothing);
    assert_eq!(engine.play(r#"{"name":"play.stop"}"#).trim_end(), nothing);
    assert_eq!(engine.play_on(thousandths(0)), None);

    // Any moment of a frame is that frame, and those outside are the first and the last one.
    let frame = FLICKS_PER_SECOND / 24;
    for (t, at) in [
        (30 * frame, 30),
        (31 * frame - 1, 30),
        (-1, 0),
        (i64::MAX, 239),
    ] {
        let said = play(&mut engine, "play.seek", &format!(r#","t":{t}"#));
        assert_eq!(
            (said, state(&mut engine)),
            (is(at, false, 0), is(at, false, 0))
        );
    }
    // It is at the last frame, so it begins again.
    assert_eq!(play(&mut engine, "play.toggle", ""), is(0, true, 0));
    let said = engine.play_on(thousandths(0)).unwrap();
    let begin = is(0, true, 0).replace(
        '}',
        r#","look":{"shot":"sh_01kdvdna0pe00800000000000p","k":0,"#,
    );
    assert!(said.starts_with(&begin), "{said}");
    assert_eq!(engine.play_on(thousandths(1)), None);
    engine.play_on(thousandths(42)).unwrap();
    engine.play_on(thousandths(3000)).unwrap();
    assert_eq!(state(&mut engine), is(72, true, 70));
    let second = format!(r#","t":{FLICKS_PER_SECOND}"#);
    assert_eq!(play(&mut engine, "play.seek", &second), is(24, true, 70));
    engine.play_on(thousandths(3100)).unwrap();

    // What is refused changes nothing.
    let none = FilmId::default();
    for (command, expected) in [
        (
            format!(r#"{{"name":"play.toggle","args":{{"film":"{none}"}}}}"#),
            r#"unknownId","say":"there is no film"#,
        ),
        (
            format!(r#"{{"name":"play.seek","args":{{"film":"{FILM}","t":1.5}}}}"#),
            r#"badValue","say":"\"t\" should be"#,
        ),
        (
            format!(r#"{{"name":"play.seek","args":{{"film":"{FILM}"}}}}"#),
            r#"badValue","say":"\"t\" is missing"#,
        ),
        (
            format!(r#"{{"name":"play.toggle","args":{{"film":"{FILM}","t":0}}}}"#),
            r#"badValue","say":"\"t\" is not known"#,
        ),
        (
            r#"{"name":"play.stop","args":{"film":1}}"#.into(),
            r#"badValue","say":"\"film\" is not known"#,
        ),
        (
            r#"{"name":"play.back"}"#.into(),
            r#"badValue","say":"there is no \"play.back\""#,
        ),
        ("play".into(), r#"badValue","say":"expected value"#),
    ] {
        let said = engine.play(&command);
        let begin = r#"{"refused":{"code":""#.to_string() + expected;
        assert!(said.starts_with(&begin), "{said}");
        assert_eq!(state(&mut engine), is(24, true, 70));
    }
    assert_eq!(play(&mut engine, "play.toggle", ""), is(24, false, 70));

    // A film without a shot has nothing to play.
    let text = TWO_SHOTS
        .lines()
        .filter(|line| !line.starts_with("shot.add"));
    let text: String = text.map(|line| format!("{line}\n")).collect();
    engine
        .open(&run_file(&Files::new(), &text).unwrap().files)
        .unwrap();
    let said = play(&mut engine, "play.toggle", "");
    assert_eq!(
        said,
        r#"{"refused":{"code":"badValue","say":"the film has no frame"}}"#
    );
    assert_eq!(state(&mut engine), nothing);
}

/// The clock of the screen trembles, and a hand presses keys at any time between its pictures.
#[test]
fn another_camera_begins_at_the_frame_that_was_on_screen() {
    let (Some(mut engine), Some(mut other)) = (engine(), engine()) else {
        return;
    };
    let (_, camera) = &engine.project.placements[&PlacementId::parse(CAMERA).unwrap()];
    let third = "pl_00000000000000000000000009";
    let third_camera = format!(
        r#"{{"id":"{third}","scene":"{SCENE}","entity":"{}","p":[0,9,9]}}"#,
        camera.entity
    );
    run(&mut engine, "placement.drop", &third_camera);
    let cameras = [CAMERA, "pl_01kdvdna0de00800000000000d", third];
    for engine in [&mut engine, &mut other] {
        play(engine, "play.toggle", "");
    }
    let mut dice = 5_u64;
    let mut below = |end: i64| {
        let next = dice.wrapping_mul(6_364_136_223_846_793_005);
        dice = next.wrapping_add(1);
        (dice >> 33) as i64 % end
    };
    let millionths = |all: i64| Time::from_flicks(all * FLICKS_PER_SECOND / 1_000_000);
    let begin = 2000;
    let (mut pressed, mut cut) = (0, 0);
    for n in 0..=605 {
        let now = begin + n * 1_000_000 / 60 + if n == 0 { 0 } else { below(4001) - 2000 };
        let [is, was] = [&mut engine, &mut other].map(|engine| {
            let shown = engine.next_moment(millionths(now), 0);
            shown.map(|Played(moment)| moment.map(|moment| moment.t))
        });
        assert_eq!(is, was, "{n}");
        assert_eq!(state(&mut engine), state(&mut other));
        if n >= 597 || pressed == 100 || below(5) > 0 {
            continue;
        }
        let (when, at) = (now + below(12_000) - begin, engine.play.frame());
        assert!((when * 24 / 1_000_000).abs_diff(at) <= 1, "{when} {at}");
        let camera = cameras[below(3) as usize];
        let shots = engine.project.shots.len();
        let t = at * FLICKS_PER_SECOND / 24;
        let args = format!(r#"{{"id":"sh_{n:026}","film":"{FILM}","t":{t},"camera":"{camera}"}}"#);
        run(&mut engine, "shot.cutTo", &args);
        let frames = FilmFrames::of(&engine.project, film()).unwrap();
        let (shot, k) = frames.at(at).unwrap();
        let taken = engine.project.shots[&shot.shot].1.camera.unwrap();
        assert_eq!(taken.to_string(), camera);
        let more = engine.project.shots.len() - shots;
        assert!(more == 0 || (more == 1 && k == 0));
        (pressed, cut) = (pressed + 1, cut + more);
    }
    assert!(pressed == 100 && cut > 40, "{pressed} {cut}");
    assert_eq!(state(&mut engine), is(239, false, 0));
}

#[test]
fn a_film_that_is_changed_plays_on() {
    let Some(mut engine) = engine() else { return };
    // Five more seconds, which are taken back later.
    let shot = format!(
        r#"{{"id":"sh_00000000000000000000000009","film":"{FILM}","scene":"{SCENE}","camera":"{CAMERA}","length":3528000000}}"#
    );
    run(&mut engine, "shot.add", &shot);
    play(&mut engine, "play.toggle", "");
    let ball_at = |engine: &mut Engine, now: i64| {
        let Played(moment) = engine.next_moment(thousandths(now), 0).unwrap();
        moment.unwrap().at.moment.all().nth(2).unwrap().place.at
    };
    assert_eq!(ball_at(&mut engine, 0), [3.0, 1.0, -4.0]);
    let there = format!(r#"{{"placement":"{BALL}","p":[5,1,2]}}"#);
    run(&mut engine, "placement.move", &there);
    assert_eq!(ball_at(&mut engine, 50), [5.0, 1.0, 2.0]);
    run(&mut engine, "history.undo", "{}");
    assert_eq!(ball_at(&mut engine, 100), [3.0, 1.0, -4.0]);

    // The end of the film goes away while it is there. Only the two commands are steps.
    ball_at(&mut engine, 12_000);
    assert_eq!(state(&mut engine), is(288, true, 285));
    run(&mut engine, "history.undo", "{}");
    let Played(moment) = engine.next_moment(thousandths(12_100), 0).unwrap();
    assert_eq!(moment.unwrap().k, 119);
    assert_eq!(state(&mut engine), is(239, false, 285));
    let said = engine.ask(r#"{"name":"history.list"}"#);
    assert_eq!(said.matches(r#""step""#).count(), 2, "{said}");

    // Another project begins at its beginning, and nothing plays.
    play(&mut engine, "play.toggle", "");
    engine.open(&ten_seconds()).unwrap();
    let nothing = format!(r#"{{"film":null,"at":0,"playing":false,"missed":0,"rate":0,{WHOLE}}}"#);
    assert_eq!(state(&mut engine), nothing);
}

fn again(engine: &mut Engine, on: bool) {
    engine.play(&format!(r#"{{"name":"play.loop","args":{{"on":{on}}}}}"#));
}

/// The seconds of the sound device and what begins then: the sample, and where the film is over.
fn course(engine: &mut Engine) -> Option<(Option<f64>, [f64; 3])> {
    let said = engine.course(48_000);
    let number = |name: &str| -> Option<f64> {
        let (_, rest) = said.split_once(&format!(r#""{name}":"#))?;
        rest.split([',', '}', ']']).next()?.parse().ok()
    };
    let numbers = [number("from")?, number("speed")?, number("end")?];
    Some((number("device"), numbers))
}

/// A film and its sounds begin at the same moment of a sound device, and nobody has to say
/// anything to them for ten minutes, whatever the two clocks count.
#[test]
fn pictures_stay_with_what_is_heard() {
    let Some(mut engine) = engine() else { return };
    let seconds = |seconds: f64| Time::from_flicks((seconds * FLICKS_PER_SECOND as f64) as i64);
    for wrong in [1.0005, 0.9995] {
        // What is heard at a time of the computer.
        let device = |now: f64| 100.0 + now * wrong;
        assert_eq!(course(&mut engine), None);
        engine.heard(Some(seconds(device(0.0))), seconds(0.0));
        again(&mut engine, true);
        play(&mut engine, "play.toggle", "");
        assert_eq!(course(&mut engine), Some((None, [0.0, 1.0, 480_000.0])));
        // Its first picture is there before any sound is.
        assert!(engine.next_moment(seconds(0.01), 0).is_some());
        assert_eq!(course(&mut engine).unwrap().0, None);
        engine.begin_at(seconds(100.3));
        let (begins, rest) = course(&mut engine).unwrap();
        assert!((begins.unwrap() - 100.3).abs() < 1e-6, "{begins:?}");
        assert_eq!(rest, [0.0, 1.0, 480_000.0]);
        for n in 1..36_000_i64 {
            let now = n as f64 / 60.0;
            if n % 6 == 0 {
                // It trembles by five milliseconds.
                let trembles = ((n * 7919) % 101 - 50) as f64 / 10_000.0;
                engine.heard(Some(seconds(device(now) + trembles)), seconds(now));
            }
            let time = engine.clock.at(seconds(now));
            engine.next_moment(time, 0);
            let (is, _) = course(&mut engine).unwrap();
            let is = is.unwrap();
            assert!((is - 100.3).abs() < 0.012, "{n}: {is}");
            let heard = (device(now) - is).max(0.0) * 24.0;
            let off = (engine.play.frame() as f64 - heard).rem_euclid(240.0);
            let off = if off > 120.0 { off - 240.0 } else { off };
            assert!((-1.5..=0.5).contains(&off), "{n}: {off}");
        }
        play(&mut engine, "play.toggle", "");
        again(&mut engine, false);
        play(&mut engine, "play.seek", r#","t":0"#);
        engine.heard(None, seconds(601.0));
        engine.clock = kino_session::Clock::default();
    }
}

#[test]
fn what_is_heard_goes_the_way_of_the_film() {
    let Some(mut engine) = engine() else { return };
    // Without a device it begins whenever it can, and nobody knows when something is heard.
    play(&mut engine, "play.toggle", "");
    engine.begin_at(thousandths(300));
    for n in 0..3 {
        engine.next_moment(thousandths(n * 42), 0);
    }
    assert_eq!(engine.play.frame(), 2);
    assert_eq!(course(&mut engine).unwrap().0, None);
    play(&mut engine, "play.toggle", "");
    assert_eq!(engine.course(48_000).trim_end(), "null");

    engine.heard(Some(thousandths(5000)), thousandths(84));
    let goes = |engine: &mut Engine, rate: &str| {
        play(engine, "play.seek", r#","t":3528000000"#);
        play(engine, "play.shuttle", &format!(r#","rate":{rate}"#));
        let is = course(engine);
        play(engine, "play.toggle", "");
        is
    };
    assert_eq!(
        goes(&mut engine, "2"),
        Some((None, [240_000.0, 2.0, 480_000.0]))
    );
    // From behind it begins with the end of its frame.
    assert_eq!(
        goes(&mut engine, "-1"),
        Some((None, [242_000.0, -1.0, 480_000.0]))
    );
    // Nobody hears anything of a film that goes as fast as that.
    assert_eq!(goes(&mut engine, "8"), None);

    play(
        &mut engine,
        "play.setRange",
        r#","from":705600000,"to":1381800000"#,
    );
    again(&mut engine, true);
    play(&mut engine, "play.toggle", "");
    let said = engine.course(44_100);
    assert!(said.contains(r#""again":[44100,88200]"#), "{said}");
}

/// Somebody works on it all the time, and the sound device counts a little faster and trembles.
#[test]
fn a_film_goes_on_while_it_is_worked_on() {
    let Some(mut engine) = engine() else { return };
    // A minute.
    for n in 0..5 {
        let shot = format!(
            r#"{{"id":"sh_0000000000000000000000000{n}","film":"{FILM}","scene":"{SCENE}","camera":"{CAMERA}","length":7056000000}}"#
        );
        run(&mut engine, "shot.add", &shot);
    }
    play(&mut engine, "play.toggle", "");
    let mut below = {
        let mut dice = 9_u64;
        move |end: i64| {
            let next = dice.wrapping_mul(6_364_136_223_846_793_005);
            dice = next.wrapping_add(1);
            (dice >> 33) as i64 % end
        }
    };
    let millionths = |all: i64| Time::from_flicks(all * FLICKS_PER_SECOND / 1_000_000);
    let (mut done, mut z) = (0, -4.0);
    for n in 0..=3601 {
        let now = n * 1_000_000 / 60;
        if n % 6 == 0 {
            let device = now + now / 2000 + below(16_001) - 8000;
            engine.heard(Some(millionths(device)), millionths(now));
        }
        let before = engine.play.frame();
        let time = engine.clock.at(millionths(now));
        if let Some(Played(Some(moment))) = engine.next_moment(time, 0) {
            // What was done is in the very next picture.
            let ball = moment.at.moment.all().nth(2).unwrap().place.at;
            assert!((ball[2] - z).abs() < 1e-9, "{n}: {} {z}", ball[2]);
        }
        let at = engine.play.frame();
        assert!((0..=1).contains(&(at - before)), "{n}: {before} {at}");
        // There are 1440 frames, and it stands on the last one.
        let heard = ((now + now / 2000) as f64 * 24.0 / 1e6).min(1440.0);
        assert!(
            (-1.5..=0.5).contains(&(at as f64 - heard)),
            "{n}: {at} {heard}"
        );
        if n % 18 == 7 {
            z = below(1000) as f64 / 100.0;
            let there = format!(r#"{{"placement":"{BALL}","p":[5,1,{z}]}}"#);
            run(&mut engine, "placement.move", &there);
            done += 1;
        }
    }
    assert_eq!(done, 200);
    assert_eq!(engine.play.missed(), 0);
}

#[test]
fn a_film_that_goes_back_or_begins_again_shows_the_same_frames() {
    let Some(mut engine) = engine() else { return };
    let text = |moment: &FilmMoment| format!("{:?}", moment.at.moment);
    let mut shows = |head: i64, commands: &[(&str, &str)], long: i64| {
        let t = format!(r#","t":{}"#, head * FLICKS_PER_SECOND / 24);
        play(&mut engine, "play.seek", &t);
        for (name, rest) in commands {
            play(&mut engine, name, rest);
        }
        let mut shown = Vec::new();
        for n in 0..=long * 60 {
            let now = Time::from_flicks(n * FLICKS_PER_SECOND / 60);
            if let Some(Played(Some(moment))) = engine.next_moment(now, 0) {
                shown.push((engine.play.frame(), text(&moment)));
            }
        }
        (shown, state(&mut engine))
    };
    let (on, _) = shows(0, &[("play.toggle", "")], 11);
    assert_eq!(on.len(), 240);
    let (mut back, is_there) = shows(239, &[("play.shuttle", r#","rate":-1"#)], 11);
    back.reverse();
    assert!(back == on);
    assert_eq!(is_there, is(0, false, 0));

    // Ten frames again and again, over the cut between the two shots.
    let frame = FLICKS_PER_SECOND / 24;
    let (from, to) = (115 * frame, 124 * frame);
    let range = format!(r#","from":{from},"to":{to}"#);
    let part = [("play.setRange", range.as_str()), ("play.toggle", "")];
    let looped = engine.play(r#"{"name":"play.loop","args":{"on":true}}"#);
    assert!(looped.contains(r#""again":true"#), "{looped}");
    let mut other = Vec::new();
    let t = format!(r#","t":{from}"#);
    play(&mut engine, "play.seek", &t);
    for (name, rest) in part {
        play(&mut engine, name, rest);
    }
    for n in 0..=240 {
        let now = Time::from_flicks(n * FLICKS_PER_SECOND / 60);
        if let Some(Played(Some(moment))) = engine.next_moment(now, 0) {
            other.push((engine.play.frame(), text(&moment)));
        }
    }
    assert!((95..=98).contains(&other.len()), "{}", other.len());
    for (n, one) in other.iter().enumerate() {
        assert!(*one == on[115 + n % 10], "{n}");
    }
    let said = state(&mut engine);
    let end = format!(r#""missed":0,"rate":1,"from":{from},"to":{to},"again":true}}"#);
    assert!(said.ends_with(&end), "{said}");

    // Without `on` it is the other way, and without its ends the part is the whole film.
    let said = engine.play(r#"{"name":"play.loop","args":{}}"#);
    assert!(said.contains(r#""again":false"#), "{said}");
    let said = play(&mut engine, "play.setRange", "");
    assert!(said.contains(r#""from":null,"to":null"#), "{said}");
    for (name, rest, why) in [
        (
            "play.shuttle",
            r#","rate":0"#,
            "is 0, which is not from 0.1 to 32",
        ),
        ("play.shuttle", r#","rate":-33"#, "is -33, which"),
        ("play.setRange", r#","from":2,"to":1"#, "later than"),
    ] {
        let said = play(&mut engine, name, rest);
        assert!(
            said.starts_with(r#"{"refused""#) && said.contains(why),
            "{said}"
        );
    }

    let [new, marks, worlds, work] = [
        include_str!("../../../../defaults/new.json"),
        include_str!("../../../../defaults/marks.json"),
        include_str!("../../../../defaults/worlds.json"),
        include_str!("../../../../defaults/work.json"),
    ];
    let from = r#""slowest": 0.1, "fastest": 32"#;
    let own = work.replace(from, r#""slowest": 0.05, "fastest": 100"#);
    engine.set_usual(new, marks, worlds, &own).unwrap();
    let said = play(&mut engine, "play.shuttle", r#","rate":-99"#);
    assert!(said.contains(r#""rate":-99"#), "{said}");
    let said = play(&mut engine, "play.shuttle", r#","rate":101"#);
    assert!(said.contains("not from 0.05 to 100"), "{said}");
}
