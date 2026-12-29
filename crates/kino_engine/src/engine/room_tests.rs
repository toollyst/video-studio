//! That pictures are as fine as they have to be, and that all of them have a place on the card.

use std::collections::BTreeMap;
use std::rc::Rc;

use kino_document::{Is, Json, Project};
use kino_evaluate::Through;
use kino_frame::{Moment, PictureKey, PictureKind, PictureShape};
use kino_math::Time;

use super::play::tests::{engine, film};
use super::room::Who;
use super::*;

/// Somebody who has files that nobody made. Each point of a level says which level it is, and
/// whether its row and its column are even.
#[derive(Default)]
struct Files {
    shapes: BTreeMap<String, PictureShape>,
    /// How many bytes went to the card.
    sent: u64,
}

fn shape(size: [u32; 2]) -> PictureShape {
    PictureShape {
        size,
        kind: PictureKind::Flat8,
        space: None,
    }
}

impl Files {
    /// Brings all that the engine asked for. Gives how many that were.
    fn bring(&mut self, engine: &mut Engine) -> usize {
        let Is::List(all) = Json::read(&engine.take_wanted(), 1).unwrap().is else {
            panic!()
        };
        for one in &all {
            let is = |name| match &one.get(name).unwrap().is {
                Is::Text(text) => text.clone(),
                _ => panic!(),
            };
            let key = PictureKey(u64::from_str_radix(&is("key"), 16).unwrap());
            let shape = self.shapes[&is("asset")];
            let guessed = false;
            let line = kino_assets::Found {
                shape,
                guessed,
                sun: None,
            }
            .line();
            let Some([from, to]) = engine.picture_starts(key, &line) else {
                continue;
            };
            for level in (from..to).rev() {
                let [width, height] = shape.level(level);
                let point = |i: u32| {
                    let [x, y] = [i % width % 2, i / width % 2].map(|odd| 120 * odd as u8);
                    [x, y, 15 * level as u8, 255]
                };
                let bytes: Vec<_> = (0..width * height).flat_map(point).collect();
                self.sent += bytes.len() as u64;
                assert!(engine.picture_rows(key, level, 0, &bytes));
            }
            engine.picture_ends(key, Ok(()));
        }
        all.len()
    }
}

fn run(engine: &mut Engine, name: &str, args: &str) {
    let said = engine.run(&format!(
        r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#
    ));
    assert!(said.contains("changed"), "{name} {args}: {said}");
}

const SCENE: &str = "sc_01kdvdna02e008000000000002";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";

/// In a row, 4 m apart.
const ROW: fn(usize) -> [f64; 3] = |n| [4.0 * n as f64, 1.0, -20.0];

/// Boxes that stand there, each with a picture of its own that has this size.
fn boxes(engine: &mut Engine, count: usize, size: [u32; 2], at: fn(usize) -> [f64; 3]) -> Files {
    let mut files = Files::default();
    for n in 0..count {
        let id = |kind| format!("{kind}_{:026}", 9000 + n);
        let (entity, placement, asset) = (id("en"), id("pl"), format!("{n:064x}"));
        let args =
            format!(r#"{{"id":"{entity}","name":"N{n}","kind":"shape","body":{{"shape":"box"}}}}"#);
        run(engine, "entity.create", &args);
        let maps = format!(r#"{{"base_color":{{"asset":"{asset}"}}}}"#);
        let args = format!(r#"{{"entity":"{entity}","maps":{maps}}}"#);
        run(engine, "entity.setMaterial", &args);
        let p = format!("{:?}", at(n));
        let args =
            format!(r#"{{"id":"{placement}","scene":"{SCENE}","entity":"{entity}","p":{p}}}"#);
        run(engine, "placement.drop", &args);
        files.shapes.insert(asset, shape(size));
    }
    files
}

/// The scene from there, as somebody sees it who looks ahead.
fn from(engine: &mut Engine, at: [f64; 3]) -> Moment {
    let (scene, camera) = (SceneId::parse(SCENE).unwrap(), PlacementId::parse(CAMERA));
    let mut all = engine.moment(scene, Through::Camera(camera), Time::from_flicks(0));
    all.moment.camera.place = kino_frame::Place {
        at,
        ..Default::default()
    };
    all.moment
}

/// Fifty large pictures that are seen from far away take hardly any room.
#[test]
fn what_is_small_in_a_picture_takes_little_room() {
    let Some(mut engine) = engine() else { return };
    let mut files = boxes(&mut engine, 50, [4096; 2], ROW);
    let all = 50 * shape([4096; 2]).bytes() as u64;
    let moment = from(&mut engine, [100.0, 1.0, 100.0]);
    while engine
        .pictures_for(&Who::Away, &moment, [1920, 1080])
        .is_none()
    {
        assert!(files.bring(&mut engine) > 0);
    }
    let there = engine.ledger().pictures;
    assert!(there * 10 < all && files.sent == there, "{there} of {all}");
}

/// Whoever walks past a hundred pictures never has more on the card than there is room for, and
/// each of them can always be seen.
#[test]
fn there_is_never_more_than_there_is_room_for() {
    let Some(mut engine) = engine() else { return };
    engine.set_card_limit(30_000_000);
    let mut files = boxes(&mut engine, 100, [2048; 2], ROW);
    let mut coarser = 0;
    for step in 0..120 {
        // There and back, sometimes near and sometimes far away.
        let x = f64::from(if step < 60 { step } else { 120 - step }) * 7.0;
        let moment = from(&mut engine, [x, 1.0, f64::from(step % 7) * 6.0 - 17.0]);
        for turn in 0.. {
            let is_there = engine.pictures_for(&Who::Screen, &moment, [1920, 1080]);
            let is = engine.ledger();
            let all = is.pictures + is.others();
            assert!(all <= is.limit, "{step}: {all}");
            if is_there.is_some() {
                break;
            }
            assert!(files.bring(&mut engine) > 0 && turn < 3, "{step}");
        }
        let album = engine.album.borrow();
        assert_eq!(album.on_card.ready(), 100, "{step}");
        coarser += album.room.coarser(&Who::Screen).len();
    }
    // Otherwise there was room for everything.
    assert!(coarser > 0);
    // What stands still is not brought again and again.
    let sent = files.sent;
    let moment = from(&mut engine, [40.0, 1.0, 0.0]);
    for _ in 0..3 {
        engine.pictures_for(&Who::Screen, &moment, [1920, 1080]);
        files.bring(&mut engine);
    }
    let once = files.sent - sent;
    engine.pictures_for(&Who::Screen, &moment, [1920, 1080]);
    assert_eq!((files.bring(&mut engine), files.sent), (0, sent + once));

    engine.open(&Project::default().to_files()).unwrap();
    assert_eq!(engine.ledger().pictures, 0);
}

/// A frame of a film is the same whatever was on the card before, also where there is not enough
/// room.
#[test]
fn a_frame_does_not_depend_on_what_was_seen_before() {
    let film = |limit: u64, others: &[[f64; 3]]| {
        let mut engine = engine()?;
        engine.set_card_limit(limit);
        // One behind the other, close to the camera of the first shot.
        let mut files = boxes(&mut engine, 6, [1024; 2], |n| {
            [0.0, 2.2, 12.3 - 0.1 * n as f64]
        });
        for at in others {
            let moment = from(&mut engine, *at);
            for _ in 0..3 {
                engine.pictures_for(&Who::Screen, &moment, [1920, 1080]);
                files.bring(&mut engine);
            }
        }
        let export = engine.export(film(), &export::Part::default()).unwrap();
        while !engine.is_ready(&export, 30, [480, 270]) {
            assert!(files.bring(&mut engine) > 0);
        }
        let picture = engine.picture_of_export(&export, 30, 480, 270);
        let picture = pollster::block_on(picture).unwrap().unwrap().0;
        Some((picture, export.not_shown()))
    };
    for limit in [2_000_000_000, 20_000_000] {
        let Some((alone, not_shown)) = film(limit, &[]) else {
            return;
        };
        assert_eq!(not_shown.is_empty(), limit > 100_000_000, "{not_shown:?}");
        let near = [[0.0, 2.2, 13.0], [0.0, 1.0, 40.0]];
        let (after, is) = film(limit, &near).unwrap();
        assert!(after == alone && is == not_shown, "{limit}");
    }
}

/// Two films that need too much together wait for each other, and the screen for both.
#[test]
fn whoever_came_first_keeps_what_it_has() {
    let Some(mut engine) = engine() else { return };
    // Room for one of the two that are near, and not for both.
    engine.set_card_limit(9_500_000);
    let mut files = boxes(&mut engine, 2, [1024; 2], ROW);
    let [one, other] = [0; 2].map(|_| Rc::new(()));
    let [first, second] = [&one, &other].map(|one| Who::Export(Rc::downgrade(one)));
    let [left, right] = [0.0, 4.0].map(|x| from(&mut engine, [x, 1.0, -18.9]));
    let size = [800, 800];
    assert!(engine.pictures_for(&first, &left, size).is_none());
    files.bring(&mut engine);
    assert!(engine.pictures_for(&first, &left, size).is_some());
    for _ in 0..3 {
        assert!(engine.pictures_for(&second, &right, size).is_none());
        engine.pictures_for(&Who::Screen, &right, size);
        files.bring(&mut engine);
        assert!(engine.pictures_for(&first, &left, size).is_some());
    }
    // It is done with its frame.
    drop(one);
    for _ in 0..2 {
        engine.pictures_for(&second, &right, size);
        files.bring(&mut engine);
    }
    assert!(engine.pictures_for(&second, &right, size).is_some());
}

/// Of a shot without a camera nothing is seen, and whoever gets the file is told which one it is.
#[test]
fn a_shot_without_a_camera_is_named_after_it_was_exported() {
    let Some(mut engine) = engine() else { return };
    let export = engine.export(film(), &export::Part::default()).unwrap();
    for n in [0, 239] {
        assert!(engine.is_ready(&export, n, [480, 270]));
    }
    assert_eq!(export.not_shown(), []);
    let shot = "sh_01kdvdna0qe00800000000000q";
    let args = format!(r#"{{"of":"{shot}","path":["camera"],"to":null}}"#);
    let said = engine.run(&format!(
        r#"{{"name":"value.set","args":{args},"by":"pe_me"}}"#
    ));
    assert!(said.contains("changed"), "{said}");
    let export = engine.export(film(), &export::Part::default()).unwrap();
    // The second shot begins with the frame 120.
    for n in [0, 119, 120, 239] {
        assert!(engine.is_ready(&export, n, [480, 270]));
    }
    let said = export.not_shown();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, "shot 001-0020", "{said:?}");
}
