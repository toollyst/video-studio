use kino_document::FilmId;
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::random::Dice;
use crate::{Play, Range, Tick};

const FILM_24: (u32, u32) = (24, 1);

fn id(n: u64) -> FilmId {
    FilmId::new(n, [0; 10])
}

fn rate((frames, seconds): (u32, u32)) -> FrameRate {
    FrameRate::new(frames, seconds).unwrap()
}

fn seconds(seconds: f64) -> Time {
    Time::from_flicks((seconds * FLICKS_PER_SECOND as f64).round() as i64)
}

/// A film that plays, and the frames it shows.
struct Shown {
    play: Play,
    frames: i64,
    shown: Vec<i64>,
}

impl Shown {
    fn new(film: (u32, u32), frames: i64) -> Self {
        let mut play = Play::default();
        play.toggle(id(1), rate(film), frames);
        Self {
            play,
            frames,
            shown: Vec::new(),
        }
    }

    fn tick(&mut self, film: (u32, u32), now: Time) -> Option<Tick> {
        let tick = self.play.tick(rate(film), self.frames, now);
        self.shown.extend(tick.and_then(|tick| tick.show));
        tick
    }

    /// Looks at the clock until it stops, and says how often.
    fn until_it_ends(&mut self, film: (u32, u32), clock: impl Fn(u32) -> Time) -> u32 {
        for n in 0.. {
            self.tick(film, clock(n));
            if !self.play.playing() {
                return n;
            }
        }
        unreachable!()
    }
}

#[test]
fn every_frame_of_a_film_comes_once() {
    let mut film = Shown::new(FILM_24, 240);
    let last = film.until_it_ends(FILM_24, |n| seconds(f64::from(n) / 60.0));
    assert_eq!(film.shown, (0..240).collect::<Vec<_>>());
    assert_eq!((last, film.play.missed()), (600, 0));
    assert_eq!(film.play.frame(), 239);
    assert_eq!(film.tick(FILM_24, seconds(11.0)), None);
}

#[test]
fn a_clock_that_trembles_makes_no_frame_missing() {
    let screen = (60, 1);
    let tv = (60_000, 1001);
    for (film, screen, missed) in [
        (FILM_24, screen, 0),
        ((25, 1), screen, 0),
        ((30_000, 1001), screen, 0),
        ((50, 1), screen, 0),
        (tv, screen, 0),
        ((60, 1), screen, 0),
        ((60, 1), tv, 7),
    ] {
        let all = rate(film).frame_at(seconds(120.0));
        let mut dice = Dice(1);
        let trembling: Vec<Time> = (0..8000)
            .map(|n| {
                let off = dice.below(4001) as f64 / 1e6 - 0.002;
                let begins = rate(screen).start_of(n).flicks();
                Time::from_flicks(begins + seconds(off).flicks())
            })
            .collect();
        let mut is = Shown::new(film, all);
        is.until_it_ends(film, |n| trembling[n as usize]);
        assert_eq!(is.play.missed(), missed, "{film:?} on {screen:?}");
        assert!(is.shown.is_sorted_by(|a, b| a < b), "{film:?}");
        assert_eq!(is.shown.len() as i64 + missed, all, "{film:?}");
    }
}

#[test]
fn whoever_is_slow_leaves_frames_out_and_stays_on_time() {
    let mut film = Shown::new(FILM_24, 240);
    for n in 0..=100 {
        let passed = f64::from(n) / 10.0;
        film.tick(FILM_24, seconds(5.0 + passed));
        if film.play.playing() {
            let off = film.play.frame() as f64 - passed * 24.0;
            assert!(off.abs() <= 1.0, "{passed} s: {off}");
        }
    }
    assert!(!film.play.playing());
    assert_eq!((film.shown.len(), film.play.missed()), (101, 139));
    assert_eq!(film.shown.last(), Some(&239));
}

/// Nobody saw the seconds in which the first pictures were made.
#[test]
fn a_film_begins_when_it_can() {
    for early in [0, 100] {
        let mut film = Shown::new(FILM_24, 240);
        film.play.seek(id(1), early);
        film.tick(FILM_24, seconds(5.0));
        for n in 0..50 {
            film.tick(FILM_24, seconds(7.8 + f64::from(n) / 60.0));
        }
        let all: Vec<_> = (early..early + 21).collect();
        assert_eq!((&film.shown, film.play.missed()), (&all, 0));
        // Later on it stays on time.
        film.tick(FILM_24, seconds(9.8));
        assert_eq!(film.play.frame() - early, 49);
    }
}

#[test]
fn it_stops_and_goes_on_where_it_is() {
    let is = |play: &Play| (play.film(), play.frame(), play.missed(), play.playing());
    let mut play = Play::default();
    assert_eq!(is(&play), (None, 0, 0, false));
    play.stop();
    assert_eq!(play.tick(rate(FILM_24), 96, seconds(1.0)), None);

    // It begins where somebody went to, and with the first look at the clock.
    play.seek(id(1), 30);
    assert_eq!(is(&play), (Some(id(1)), 30, 0, false));
    play.toggle(id(1), rate(FILM_24), 96);
    let at = |play: &mut Play, now: f64| play.tick(rate(FILM_24), 96, seconds(now));
    let show = |frame| Some(Tick { show: Some(frame) });
    assert_eq!(at(&mut play, 100.0), show(30));
    assert_eq!(at(&mut play, 100.0), None);
    assert_eq!(at(&mut play, 100.0 + 1.0 / 24.0), show(31));
    assert_eq!(at(&mut play, 100.5), show(42));
    assert_eq!(is(&play), (Some(id(1)), 42, 10, true));

    // From there somebody goes back, which leaves nothing out.
    play.seek(id(1), 24);
    assert_eq!(is(&play), (Some(id(1)), 24, 10, true));
    assert_eq!(at(&mut play, 103.0), show(24));
    assert_eq!(at(&mut play, 103.0 + 1.0 / 24.0), show(25));

    // At another rate it goes on at the same moment, where nothing was missed.
    let tick = play.tick(rate((48, 1)), 192, seconds(103.1));
    assert_eq!((tick, play.missed()), (show(50), 10));
    let tick = play.tick(rate((48, 1)), 192, seconds(103.1 + 1.0 / 48.0));
    assert_eq!((tick, play.missed()), (show(51), 10));

    // What was missed is there until it begins again.
    play.toggle(id(1), rate(FILM_24), 96);
    play.stop();
    assert_eq!(is(&play), (Some(id(1)), 51, 10, false));
    play.toggle(id(1), rate(FILM_24), 96);
    assert_eq!(is(&play), (Some(id(1)), 51, 0, true));

    // Another film begins at its beginning, also when this one plays.
    play.toggle(id(2), rate(FILM_24), 96);
    assert_eq!(is(&play), (Some(id(2)), 0, 0, true));
    play.seek(id(1), 7);
    assert_eq!(is(&play), (Some(id(1)), 7, 0, false));

    // At the end, and behind it when the film got shorter, it begins again.
    for head in [95, 200] {
        play.seek(id(1), head);
        play.toggle(id(1), rate(FILM_24), 96);
        assert_eq!(is(&play), (Some(id(1)), 0, 0, true));
        play.stop();
    }
}

#[test]
fn a_film_that_got_shorter_ends_with_the_last_frame_it_has() {
    let mut film = Shown::new(FILM_24, 96);
    for now in [0.0, 0.05, 1.0, 3.0] {
        film.tick(FILM_24, seconds(now));
    }
    assert_eq!((film.play.frame(), film.play.missed()), (72, 69));
    film.frames = 60;
    let tick = film.tick(FILM_24, seconds(3.1));
    assert_eq!(tick, Some(Tick { show: Some(59) }));
    assert_eq!((film.play.missed(), film.play.playing()), (69, false));

    // When the last frame was there already, it only stops.
    let mut film = Shown::new(FILM_24, 1);
    let ticks = [0.0, 0.02, 0.05].map(|now| film.tick(FILM_24, seconds(now)));
    let first = Some(Tick { show: Some(0) });
    assert_eq!(ticks, [first, None, Some(Tick { show: None })]);
}

/// The frames that are shown from `head` on, on a screen that trembles a little, in so many
/// seconds.
fn shuttles(play: &mut Play, head: i64, speed: f64, long: f64) -> Vec<i64> {
    let mut dice = Dice(4);
    play.seek(id(1), head);
    play.shuttle(id(1), rate(FILM_24), 240, speed);
    let mut shown = Vec::new();
    for n in 0..(long * 60.0) as u32 {
        let off = dice.below(2001) as f64 / 1e6;
        let tick = play.tick(rate(FILM_24), 240, seconds(7.0 + f64::from(n) / 60.0 + off));
        shown.extend(tick.and_then(|tick| tick.show));
    }
    shown
}

fn range(from: i64, to: i64) -> Range {
    let at = |frame| Some(rate(FILM_24).start_of(frame));
    Range {
        from: at(from),
        to: at(to),
    }
}

#[test]
fn it_goes_backwards_and_faster_and_slower() {
    let mut play = Play::default();
    let back: Vec<i64> = (0..=50).rev().collect();
    assert_eq!(shuttles(&mut play, 50, -1.0, 4.0), back);
    assert!(!play.playing());
    assert_eq!((play.frame(), play.missed()), (0, 0));

    // Half as fast shows each of them, only longer.
    assert_eq!(
        shuttles(&mut play, 200, 0.5, 3.0),
        (200..=236).collect::<Vec<_>>()
    );
    assert_eq!(play.speed(), 0.5);
    assert_eq!(
        shuttles(&mut play, 200, -0.5, 1.0),
        (188..=200).rev().collect::<Vec<_>>()
    );

    // Eight times as fast it is at its end after a second and a quarter.
    let fast = shuttles(&mut play, 0, 8.0, 1.2);
    assert!(play.playing() && fast.is_sorted_by(|a, b| a < b));
    assert!((225..=235).contains(&play.frame()), "{}", play.frame());
    shuttles(&mut play, 0, 8.0, 1.4);
    assert_eq!(
        (play.frame(), play.missed(), play.playing()),
        (239, 0, false)
    );

    // Where it is stays the same when it goes another way.
    play.seek(id(1), 100);
    for (n, speed) in [1.0, 2.0, 4.0, -1.0, -2.0, 1.0].into_iter().enumerate() {
        let before = play.frame();
        play.shuttle(id(1), rate(FILM_24), 240, speed);
        assert_eq!((play.frame(), play.speed()), (before, speed));
        let now = |more: f64| seconds(n as f64 * 10.0 + more);
        let first = play.tick(rate(FILM_24), 240, now(0.0));
        assert_eq!(first, Some(Tick { show: Some(before) }));
        for more in [0.2, 0.5] {
            play.tick(rate(FILM_24), 240, now(more));
        }
        assert_eq!(play.frame() - before, (12.0 * speed) as i64);
    }
}

#[test]
fn a_part_comes_again_and_again_without_a_gap() {
    for (speed, first) in [(1.0, 100), (-1.0, 109)] {
        let mut play = Play::default();
        play.set_range(id(1), range(100, 109));
        play.set_again(true);
        // A hundred times ten frames, and a little more.
        let shown = shuttles(&mut play, first, speed, 1000.0 / 24.0 + 0.1);
        for (n, frame) in shown.iter().enumerate() {
            let n = n as i64 % 10;
            assert_eq!(*frame, if speed > 0.0 { 100 + n } else { 109 - n });
        }
        assert!(shown.len() > 1000 && play.playing());
        assert_eq!(play.missed(), 0);
    }
}

#[test]
fn it_comes_into_the_part_from_wherever_it_begins() {
    let mut play = Play::default();
    play.set_range(id(1), range(100, 109));
    play.set_again(true);
    let to = |all: &[(i64, i64)]| -> Vec<i64> {
        let one = |(a, b): &(i64, i64)| {
            let step = if a <= b { 1 } else { -1 };
            (0..=(b - a).abs())
                .map(|n| a + n * step)
                .collect::<Vec<_>>()
        };
        all.iter().flat_map(one).collect()
    };
    for (head, speed, way) in [
        (95, 1.0, to(&[(95, 109), (100, 109), (100, 109)])),
        (235, 1.0, to(&[(235, 239), (100, 109), (100, 109)])),
        (115, -1.0, to(&[(115, 100), (109, 100), (109, 100)])),
        (3, -1.0, to(&[(3, 0), (109, 100), (109, 100)])),
    ] {
        let shown = shuttles(&mut play, head, speed, 1.0);
        assert!(shown.len() > 20 && way.starts_with(&shown), "{shown:?}");
    }

    // The film got so short that nothing of the part is left. Then it is all of it again.
    play.set_range(id(1), range(300, 320));
    assert_eq!(shuttles(&mut play, 238, 1.0, 0.2), [238, 239, 0, 1, 2]);
    play.set_range(id(1), range(230, 320));
    assert_eq!(shuttles(&mut play, 239, 1.0, 0.1), [239, 230, 231]);

    // Without a part it is all of the film, and with only one end the rest of it.
    play.set_range(id(1), Range::default());
    assert_eq!(shuttles(&mut play, 238, 1.0, 0.2), [238, 239, 0, 1, 2]);
    let from = range(230, 0).from;
    play.set_range(id(1), Range { from, to: None });
    assert_eq!(
        shuttles(&mut play, 238, 1.0, 0.2),
        [238, 239, 230, 231, 232]
    );
    // One that is of another film counts for nothing here.
    play.set_range(id(2), range(100, 109));
    assert_eq!(play.range(Some(id(1))), Range::default());
    assert_eq!(shuttles(&mut play, 238, 1.0, 0.2), [238, 239, 0, 1, 2]);
}

#[test]
fn a_part_can_change_while_it_plays() {
    let mut play = Play::default();
    play.set_again(true);
    play.seek(id(1), 100);
    play.toggle(id(1), rate(FILM_24), 240);
    let mut frames = 240;
    let mut shown = Vec::new();
    for n in 0..=560 {
        match n {
            60 => play.set_range(id(1), range(100, 129)),
            150 => play.set_range(id(1), range(90, 129)),
            // The film becomes shorter than where the part ends, and than where it begins. Then
            // all of it comes again and again.
            240 => frames = 120,
            360 => frames = 50,
            420 => play.set_again(false),
            _ => {}
        }
        let now = seconds(f64::from(n) / 60.0);
        let tick = play.tick(rate(FILM_24), frames, now);
        shown.extend(tick.and_then(|tick| tick.show).map(|frame| (n, frame)));
        assert!(play.frame() < frames);
    }
    // One after the other wherever nothing was cut off.
    for two in shown.windows(2) {
        let ((_, a), (n, b)) = (two[0], two[1]);
        let goes_on = b == a + 1 || (a == 129 && (b == 100 || b == 90)) || (a == 119 && b == 90);
        assert!(
            goes_on || (238..=242).contains(&n) || n >= 358,
            "{n}: {a} {b}"
        );
    }
    assert!(!play.playing());
    assert_eq!((play.frame(), play.missed()), (49, 0));
}

#[test]
fn a_film_begins_when_its_sounds_do() {
    let (film, rate) = (FILM_24, rate(FILM_24));
    let mut shown = Shown::new(film, 240);
    let course = |play: &Play| play.course(rate, 240).unwrap();
    assert_eq!(course(&shown.play).since, None);
    // Its first picture is there long before.
    shown.tick(film, seconds(1.0));
    shown.play.begin_at(seconds(3.0));
    let begun = course(&shown.play);
    assert_eq!((begun.since, begun.from), (Some(seconds(3.0)), 0));
    // Now it waits for nobody any more.
    for now in [2.0, 3.0, 4.02] {
        shown.tick(film, seconds(now));
    }
    assert_eq!(shown.shown, [0, 24]);
    assert_eq!(course(&shown.play), begun);
    // Once it goes on, nobody can put that off.
    shown.play.begin_at(seconds(9.0));
    assert_eq!(course(&shown.play), begun);
    // But the clock by which it began can turn out to be another one.
    shown.play.later(seconds(0.5));
    assert_eq!(course(&shown.play).since, Some(seconds(3.5)));

    // Wherever somebody goes, it has to begin again.
    shown.play.seek(id(1), 100);
    let there = course(&shown.play);
    assert_eq!((there.since, there.from), (None, 100));
    shown.play.stop();
    assert_eq!(shown.play.course(rate, 240), None);
    shown.play.begin_at(seconds(5.0));
    shown.play.later(seconds(5.0));
    assert_eq!(shown.play.course(rate, 240), None);
}

#[test]
fn what_comes_again_is_known_before_it_begins() {
    let rate = rate(FILM_24);
    let mut play = Play::default();
    play.set_range(id(1), range(24, 48));
    play.set_again(true);
    play.toggle(id(1), rate, 240);
    let course = play.course(rate, 240).unwrap();
    play.tick(rate, 240, seconds(1.0));
    assert_eq!(course.again, play.course(rate, 240).unwrap().again);
    assert!(course.again.is_some());
}

#[test]
fn the_picture_after_the_first_is_drawn_before_the_film_begins() {
    let (mut play, rate) = (Play::default(), rate((24, 1)));
    play.shuttle(id(1), rate, 48, 1.0);
    // Nothing is on screen yet.
    assert!(!play.rehearses());
    assert_eq!(play.tick(rate, 48, seconds(1.0)).unwrap().show, Some(0));
    assert!(play.rehearses());
    assert_eq!(play.rehearse(rate, 48, seconds(2.0)), Some(1));
    assert!(play.rehearses());
    assert_eq!(play.rehearse(rate, 48, seconds(3.0)), None);
    // However long that took, nothing of the film is left out.
    play.rehearsed(seconds(3.0));
    assert!(!play.rehearses());
    assert_eq!(play.tick(rate, 48, seconds(3.01)), None);
    assert_eq!(play.tick(rate, 48, seconds(3.05)).unwrap().show, Some(1));
    assert_eq!(play.missed(), 0);

    // Who goes faster meanwhile does not wait again, and who goes elsewhere does.
    play.shuttle(id(1), rate, 48, 2.0);
    play.tick(rate, 48, seconds(3.1)).unwrap();
    assert!(!play.rehearses());
    play.seek(id(1), 10);
    play.tick(rate, 48, seconds(3.2)).unwrap();
    assert!(play.rehearses());

    // After the last frame there is none, unless it comes again. Backwards it is the one before.
    for (at, speed, again, next) in [
        (0, -1.0, false, None),
        (0, -1.0, true, Some(47)),
        (20, -1.0, false, Some(19)),
        (46, 1.0, false, Some(47)),
        (47, -0.5, false, Some(46)),
    ] {
        let mut play = Play::default();
        play.seek(id(1), at);
        play.set_again(again);
        play.shuttle(id(1), rate, 48, speed);
        play.tick(rate, 48, seconds(0.0)).unwrap();
        assert_eq!(
            play.rehearse(rate, 48, seconds(1.0)),
            next,
            "{at} {speed} {again}"
        );
    }

    // Who is fast enough begins at once.
    let mut play = Play::default();
    play.shuttle(id(1), rate, 48, 1.0);
    play.tick(rate, 48, seconds(1.0)).unwrap();
    assert_eq!(play.rehearse(rate, 48, seconds(1.05)), None);
}
