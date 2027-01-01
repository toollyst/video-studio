//! From when on something looks along a path that has not begun yet.

use kino_document::{Calc, Early, Layer, Path, Point, PointId};
use kino_evaluate::whereabouts;
use kino_math::Time;

use crate::tests::path::{Moving, SECOND, Three};
use crate::tests::random::Dice;
use crate::{Code, early_of};

const A: Three = [0.0, 0.7, 0.0];
const B: Three = [4.0, 0.7, -3.0];
const AHEAD: Three = [0.8, 0.0, -0.6];
const PLACED: Three = [0.0, 0.0, 1.0];

/// A box that is at these places after so many frames.
fn goes(points: &[(i64, Three)]) -> Moving {
    let mut moving = Moving::new();
    let points = points.iter().enumerate().map(|(n, (frame, p))| Point {
        id: PointId::new(n as u64 + 1, [3; 10]),
        t: Some(Time::from_flicks(frame * SECOND / 24)),
        p: *p,
        ..Point::default()
    });
    moving.put(&points.collect::<Vec<_>>());
    moving
}

impl Moving {
    fn layer(&mut self) -> &mut Layer {
        let motion = self.world.project.motions.values_mut().next().unwrap();
        &mut motion.takes[0].layers[0]
    }

    fn path(&mut self) -> &mut Path {
        let position = self.layer().position.as_mut().unwrap();
        position.path.as_mut().unwrap()
    }

    fn early(&mut self) -> Option<Early> {
        self.path().early.clone()
    }

    fn faces(&self, frame: i64) -> Three {
        let t = Time::from_flicks(frame * SECOND / 24);
        let is = whereabouts(&self.world.project, self.id, t).unwrap();
        is.facing
    }

    /// With every digit.
    fn all(&self, frames: std::ops::Range<i64>) -> Vec<[Three; 2]> {
        let at = |n: i64| [self.faces(n), self.p(n * SECOND / 24)];
        frames.map(at).collect()
    }

    /// It is turned as it stands before this frame, and from then on where it will go.
    fn turns_at(&self, frame: i64) {
        for n in frame - 40..frame + 40 {
            let wanted = if n < frame { PLACED } else { AHEAD };
            let is = self.faces(n);
            let off = kino_math::length(kino_math::subtract(is, wanted));
            assert!(off < 1e-9, "at {n} and not {frame}: {is:?}");
        }
    }
}

const fn at(frame: i64) -> Option<Early> {
    Some(Early::At(Time::from_flicks(frame * (SECOND / 24))))
}

#[test]
fn what_begins_later_looks_there_since_it_did_before() {
    let mut moving = goes(&[(96, A), (144, B)]);
    let before = moving.all(-10..200);
    moving.turns_at(96);
    moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
    let after = moving.all(-10..224);
    assert_eq!(after[..106], before[..106]);
    moving.turns_at(96);
    assert!(after[106..130].iter().all(|is| *is == before[106]));
    assert_eq!(after[130..], before[106..]);
    // It comes later again, and then back.
    moving.did(&format!(r#"clock.set "shift":{}"#, 2 * SECOND));
    moving.turns_at(96);
    moving.did(r#"clock.set "shift":0"#);
    assert_eq!((moving.early(), moving.all(-10..200)), (None, before));
}

#[test]
fn what_was_later_before_it_had_a_path_changes_nothing_before_that() {
    let mut moving = goes(&[(96, A), (144, B)]);
    let points = moving.points();
    moving.put(&[]);
    moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
    assert_eq!(moving.early(), None);
    let points: Vec<_> = points
        .into_iter()
        .map(|point| Point {
            t: point.t.map(|t| Time::from_flicks(t.flicks() - SECOND)),
            ..point
        })
        .collect();
    moving.put(&points);
    moving.turns_at(96);
}

/// Whichever way it is told to wait, it does so as it will go.
#[test]
fn what_begins_at_once_waits_as_it_will_go() {
    let first = PointId::new(1, [3; 10]);
    for how in [
        format!(r#"shift "by":{SECOND}"#),
        format!(r#"setPointTime "point":"{first}","t":{SECOND}"#),
    ] {
        let mut moving = goes(&[(0, A), (48, B)]);
        let files = moving.world.project.to_files();
        let begins = moving.faces(0);
        moving.did(&how);
        assert_eq!(moving.early(), Some(Early::Word("always".into())), "{how}");
        moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
        for n in -30..=48 {
            assert_eq!(moving.faces(n), begins, "{how} {n}");
        }
        moving.did(r#"clock.set "shift":0"#);
        // Back again, and nothing is left of it.
        let back = match how.starts_with("shift") {
            true => format!(r#"shift "by":-{SECOND}"#),
            false => format!(r#"setPointTime "point":"{first}","t":0"#),
        };
        moving.did(&back);
        assert!(moving.world.project.to_files() == files, "{how}");
    }
}

#[test]
fn what_goes_slower_or_takes_longer_looks_there_as_early() {
    for how in [
        r#"clock.set "rate":[1,2]"#,
        r#"clock.set "rate":[1,3]"#,
        r#"stretch "rate":2"#,
    ] {
        let mut moving = goes(&[(24, A), (72, B)]);
        // A path is stretched from its first point.
        if how.starts_with("stretch") {
            moving.did(&format!(r#"clock.set "shift":{}"#, -SECOND / 2));
        }
        let begins = if how.starts_with("stretch") { 12 } else { 24 };
        moving.turns_at(begins);
        let before = moving.all(-10..begins + 1);
        moving.did(how);
        assert_eq!(moving.all(-10..begins + 1), before, "{how}");
        moving.turns_at(begins);
    }
    let mut moving = goes(&[(24, A), (72, B)]);
    let files = moving.world.project.to_files();
    // Where it comes earlier it turns as it begins, and later it still knows when that was.
    moving.did(r#"clock.set "rate":[2,1]"#);
    assert_eq!(moving.early(), at(48));
    moving.turns_at(12);
    moving.did(r#"clock.set "rate":[1,1]"#);
    assert!(moving.world.project.to_files() == files);
}

/// Before 5 a path at 0 was looked along from there on.
#[test]
fn an_older_project_does_so_too() {
    let mut moving = goes(&[(0, A), (48, B)]);
    moving.world.project.settings.calc = Calc::default().with("facing", 4);
    moving.turns_at(0);
    moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
    assert_eq!(moving.early(), at(-24));
    moving.turns_at(0);
}

#[test]
fn a_path_from_exactly_its_own_beginning_changes_nothing_before_that() {
    let mut moving = goes(&[(24, A), (72, B)]);
    moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
    moving.turns_at(24);
    // As if it had been made there.
    moving.path().early = None;
    moving.turns_at(48);
    moving.did(&format!(r#"shift "by":-{SECOND}"#));
    assert_eq!(moving.early(), at(24));
    moving.turns_at(24);
}

#[test]
fn it_stands_where_it_begins() {
    let points = [(0, A), (24, A), (48, B)];
    let mut moving = goes(&points);
    moving.turns_at(24);
    for (early, from) in [
        (Some(Early::Word("start".into())), 24),
        (at(12), 12),
        (at(30), 24),
        (Some(Early::Word("later".into())), 24),
    ] {
        moving.path().early = early;
        moving.turns_at(from);
    }
    moving.path().early = Some(Early::Word("always".into()));
    for n in -40..25 {
        assert_eq!(moving.faces(n), moving.faces(24), "{n}");
    }
    let mut moving = goes(&points);
    moving.did(&format!(r#"shift "by":{SECOND}"#));
    moving.turns_at(24);
}

#[test]
fn it_is_left_as_it_was() {
    let later = format!(r#"clock.set "shift":{SECOND}"#);
    for (what, to) in [
        ("back", r#"clock.set "rate":[-1,1]"#),
        ("still", r#"clock.set "rate":[0,1]"#),
        ("locked", later.as_str()),
        ("placed", later.as_str()),
        ("told", later.as_str()),
    ] {
        let mut moving = goes(&[(24, A), (72, B)]);
        let mut wanted = None;
        match what {
            "locked" => moving.layer().locked = true,
            "placed" => moving.did(r#"setFacing "kind":"stand""#),
            "told" => {
                moving.did(r#"setFacing "kind":"along","early":"start""#);
                wanted = Some(Early::Word("start".into()));
            }
            _ => {}
        }
        moving.did(to);
        assert_eq!(moving.early(), wanted, "{what}");
    }
}

#[test]
fn somebody_says_from_when_on() {
    let mut moving = goes(&[(48, A), (96, B)]);
    moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
    let is = |moving: &Moving| early_of(&moving.world.project, moving.id, None);
    let t = |frame: i64| Some(Time::from_flicks(frame * SECOND / 24));
    assert_eq!(is(&moving), Some(("here", t(48))));
    let files = moving.world.project.to_files();
    for (args, early, now, from) in [
        (
            r#""early":"start""#.into(),
            Some(Early::Word("start".into())),
            ("start", None),
            72,
        ),
        (
            format!(r#""early":"here","t":{}"#, 2 * SECOND + SECOND / 2),
            at(36),
            ("here", t(60)),
            60,
        ),
        (r#""early":"usual""#.into(), None, ("start", None), 72),
    ] {
        moving.did(&format!(r#"setFacing "kind":"along",{args}"#));
        assert_eq!((moving.early(), is(&moving)), (early, Some(now)), "{args}");
        moving.turns_at(from);
    }
    moving.did(r#"setFacing "kind":"along","early":"always""#);
    assert_eq!(is(&moving), Some(("always", None)));
    assert_eq!(moving.faces(-100), moving.faces(72));
    for _ in 0..4 {
        moving.world.run("history.undo", "{}").unwrap();
    }
    assert!(moving.world.project.to_files() == files);
    for args in [
        r#""kind":"stand","early":"always""#,
        r#""kind":"along","early":"soon""#,
        r#""kind":"along","early":"always","t":0"#,
        r#""kind":"along","t":0"#,
        r#""kind":"along","early":"here""#,
    ] {
        let refused = moving.does(&format!("setFacing {args}")).unwrap_err();
        assert_eq!(refused.code, Code::BadValue, "{args} {refused:?}");
    }
    // It goes by then, so nothing would be another way.
    let late = format!(
        r#"setFacing "kind":"along","early":"here","t":{}"#,
        4 * SECOND
    );
    let refused = moving.does(&late).unwrap_err();
    assert!(
        refused.say.contains("looks where that goes already"),
        "{refused:?}"
    );
    moving.put(&[]);
    let refused = moving.does(r#"setFacing "kind":"along","early":"always""#);
    assert!(refused.unwrap_err().say.contains("no path"));
    assert!(moving.world.project.to_files() != files);
}

/// What it says goes along when its layer is written anew.
#[test]
fn a_layer_over_it_changes_nothing_when_it_goes_in() {
    let mut moving = goes(&[(48, A), (96, B)]);
    moving.did(&format!(r#"clock.set "shift":{SECOND}"#));
    moving.did(r#"layer.add "layer":"ly_0000000000000000000000000a","mode":"add""#);
    let layer = |moving: &mut Moving| {
        let motion = moving.world.project.motions.values().next().unwrap();
        motion.takes[0].layers.last().unwrap().id
    };
    let above = layer(&mut moving);
    moving.did(&format!(
        r#"setPointAt "point":"pt_0000000000000000000000000a","start":"pt_0000000000000000000000000b","t":{},"p":[1,2,0],"layer":"{above}""#,
        4 * SECOND
    ));
    let before = moving.all(0..140);
    moving.did(&format!(r#"layer.mergeDown "layer":"{above}""#));
    for (n, (was, is)) in before.iter().zip(moving.all(0..140)).enumerate() {
        for (was, is) in was.iter().zip(is) {
            let off = kino_math::length(kino_math::subtract(*was, is));
            assert!(off < 2e-3, "at {n}: {was:?} {is:?}");
        }
    }
}

/// Whatever is done to when it begins: until then it looks there from the same moment on as at
/// first, and before that it is turned as it stands.
#[test]
fn it_never_turns_at_another_moment_than_at_first() {
    let mut dice = Dice(43);
    for round in 0..100 {
        let first = dice.below(5) as i64 * 12 - 12;
        let stands = dice.below(2);
        let mut all = vec![(first + 12, A), (first + 36, B)];
        all.splice(0..0, (stands > 0).then_some((first, A)));
        let mut moving = goes(&all);
        let id = moving.points()[0].id;
        let always = all[0].0 == 0 && stands == 0;
        let since = if always { i64::MIN } else { first + 12 };
        for step in 0..6 {
            let some = (dice.below(9) as i64 - 4) * SECOND / 4;
            let [a, b] = [0; 2].map(|_| 1 + dice.below(3));
            let does = match dice.below(if step > 0 { 5 } else { 1 }) {
                0 => format!(r#"clock.set "shift":{some}"#),
                1 => format!(r#"clock.set "rate":[{a},{b}]"#),
                2 => format!(r#"shift "by":{some}"#),
                3 => format!(r#"stretch "rate":{}"#, [0.5, 1.5, 2.0][dice.below(3)]),
                _ => {
                    let t = moving.points()[0].t.unwrap().flicks() - SECOND / 8;
                    format!(r#"setPointTime "point":"{id}","t":{t}"#)
                }
            };
            moving.did(&does);
            let leaves = moving.points()[stands].t.unwrap();
            let clock = &moving.world.project.placements[&moving.id].1.clock;
            let leaves = clock.seen_at(leaves).unwrap();
            for n in -80..240 {
                let goes = Time::from_flicks(n * SECOND / 24) >= leaves;
                let wanted = [PLACED, AHEAD][usize::from(goes || n >= since)];
                let is = moving.faces(n);
                let off = kino_math::length(kino_math::subtract(is, wanted));
                assert!(off < 1e-9, "{round}: {all:?} {step} {does} at {n}: {is:?}");
            }
        }
    }
}
