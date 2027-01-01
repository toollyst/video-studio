//! A photo is the same in however many parts it is drawn.

use crate::run_file;

use super::choose_tests::engine;
use super::export::Part;
use super::photo::{Photo, Wanted};
use super::*;

/// Boxes near and far on a ground, one of which moves. A lamp and the sun of an evening shine on
/// them, and the camera goes past.
const FILM: &str = r#"seed 1767225600001
film = film.create {"name":"F"}
s = scene.create {"name":"S","newLocation":"lo_01kdvdna00e08881040g208104","locationName":"L"}
g = entity.create {"name":"Ground","kind":"shape","body":{"shape":"box","params":{"size":[60,0.2,60]}}}
placement.drop {"scene":"$s","entity":"$g","p":[0,-0.1,0]}
a = entity.create {"name":"Box","kind":"shape","body":{"shape":"box","params":{"size":[0.6,1,0.6]}}}
entity.setMaterial {"entity":"$a","values":{"base_color":{"space":"srgb","v":[0.9,0.4,0.1]},"specular_roughness":0.3}}
b = placement.drop {"scene":"$s","entity":"$a","p":[-0.6,0.5,-2.2],"q":[0,0.2,0,0.98]}
placement.drop {"scene":"$s","entity":"$a","p":[0.9,0.5,-4]}
placement.drop {"scene":"$s","entity":"$a","p":[1.6,0.5,-4.2],"q":[0,0.3,0,0.95]}
placement.drop {"scene":"$s","entity":"$a","p":[-3,0.5,-9]}
placement.drop {"scene":"$s","entity":"$a","p":[2.5,0.5,-14]}
m = placement.drop {"scene":"$s","entity":"$a","p":[0,2,-6]}
e = entity.create {"name":"Lamp","kind":"light","body":{"shape":"point","params":{"power":3000}}}
placement.drop {"scene":"$s","entity":"$e","p":[0.2,1.6,-3]}
k = entity.create {"name":"C","kind":"camera","body":{"lens":28}}
c = placement.drop {"scene":"$s","entity":"$k","p":[0,1.2,0]}
"#;

const SIZE: [u32; 2] = [600, 400];

fn opened(more: &str) -> Option<(Engine, FilmId)> {
    let mut engine = engine()?;
    let camera = if more.contains(SOFT) { "l" } else { "c" };
    let more = more.replace("\"$c\"", &format!("\"${camera}\""));
    let film = format!(
        "{FILM}{more}shot.add {{\"film\":\"$film\",\"scene\":\"$s\",\"camera\":\"${camera}\",\"length\":705600000,\"t\":0}}\n"
    );
    let files = run_file(&Files::new(), &film).unwrap();
    engine.open(&files.files).unwrap();
    let film = *engine.project.films.keys().next().unwrap();
    Some((engine, film))
}

fn usual(tile: u32) -> Wanted {
    Wanted {
        size: SIZE,
        tile,
        drawn: 16_384,
        around: 4096,
        several: 1,
        is_open: false,
        is_deep: false,
    }
}

/// All of it, and how many parts it has.
fn whole(engine: &mut Engine, film: FilmId, wanted: Wanted) -> (Vec<u8>, Photo) {
    let export = engine.export(film, &Part::default()).unwrap();
    let photo = engine.photo(&export, 12, wanted).unwrap().unwrap();
    let [across, down] = photo.parts();
    let each = if wanted.is_deep { 8 } else { 4 };
    let [wide, high] = wanted.size.map(|side| side as usize);
    let mut all = vec![0; wide * high * each];
    for which in 0..across * down {
        let piece = pollster::block_on(engine.part_of_photo(&export, &photo, which)).unwrap();
        let row = piece.size[0] as usize * each;
        for (n, line) in piece.rgba.chunks_exact(row).enumerate() {
            let at = ((piece.at[1] as usize + n) * wide + piece.at[0] as usize) * each;
            all[at..at + row].copy_from_slice(line);
        }
    }
    (all, photo)
}

/// How many numbers differ by more than that.
fn differs(a: &[u8], b: &[u8], by: u8) -> usize {
    assert_eq!(a.len(), b.len());
    let off = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
    off.filter(|off| *off > by).count()
}

const MOVES: &str = r#"motion.setValueKey {"of":"$m","field":"place.x","t":0,"v":-4,"take":"tk_01kdvdna00e08881040g208105","layer":"ly_01kdvdna00e08881040g208106"}
motion.setValueKey {"of":"$m","field":"place.x","t":705600000,"v":4}
motion.setValueKey {"of":"$c","field":"place.x","t":0,"v":-1,"take":"tk_01kdvdna00e08881040g208107","layer":"ly_01kdvdna00e08881040g208108"}
motion.setValueKey {"of":"$c","field":"place.x","t":705600000,"v":1}
camera.setExposure {"camera":"$c","shutter":180,"motionBlur":1}
"#;
/// A long lens that is sharp on what is far away, and a box right before it.
const SOFT: &str = r#"n = entity.create {"name":"Long","kind":"camera","body":{"lens":100}}
l = placement.drop {"scene":"$s","entity":"$n","p":[0,1.2,0]}
placement.drop {"scene":"$s","entity":"$a","p":[-0.45,0.8,-1.1]}
camera.setExposure {"camera":"$l","aperture":1.4}
camera.setFocus {"camera":"$l","distance":9}
"#;
const FOG: &str = "scene.setFog {\"scene\":\"$s\",\"sight\":30}\n";

const ALL: &str = r#""samples":4,"ways":1,"blur":16,"widest":0.1,"streaks":8,"longest":0.3"#;

fn good(engine: &mut Engine, pictures: u32) {
    let how = format!(r#"{{"files":{{{ALL},"pictures":{pictures}}}}}"#);
    engine.set_quality(&how).unwrap();
}

/// Draws it as a whole and in parts of several sizes, with everything in `film`.
fn nobody_sees_where_its_parts_meet(film: &str, pictures: u32, tiles: &[u32]) {
    let Some((mut engine, id)) = opened(film) else {
        return;
    };
    good(&mut engine, pictures);
    let (one, photo) = whole(&mut engine, id, usual(4096));
    assert_eq!(photo.parts(), [1, 1]);
    for tile in tiles.iter().copied() {
        let (other, photo) = whole(&mut engine, id, usual(tile));
        assert_eq!(
            photo.parts(),
            [600_u32.div_ceil(tile), 400_u32.div_ceil(tile)]
        );
        // At the edge of a thing one of its samples can fall on the other side of it: a card has
        // only so many digits for where a corner is.
        let off = differs(&one, &other, 1);
        assert!(off <= 8, "in parts of {tile}: {off}");
    }
}

#[test]
fn nobody_sees_where_parts_meet() {
    nobody_sees_where_its_parts_meet("", 1, &[128, 200, 333]);
}

#[test]
fn nobody_sees_where_parts_out_of_focus_meet() {
    nobody_sees_where_its_parts_meet(SOFT, 1, &[128, 200, 333]);
}

#[test]
fn nobody_sees_where_parts_that_move_meet() {
    nobody_sees_where_its_parts_meet(MOVES, 1, &[128, 200, 333]);
}

/// Each size by itself, because this takes longest of all on a slow computer.
fn with_everything(tile: u32) {
    nobody_sees_where_its_parts_meet(&format!("{SOFT}{MOVES}{FOG}"), 3, &[tile]);
}

#[test]
fn nobody_sees_where_small_parts_with_everything_meet() {
    with_everything(128);
}

#[test]
fn nobody_sees_where_parts_with_everything_meet() {
    with_everything(200);
}

#[test]
fn nobody_sees_where_large_parts_with_everything_meet() {
    with_everything(333);
}

/// So the tests above see when what is around a part is not enough.
#[test]
fn with_less_around_them_its_parts_differ() {
    let Some((mut engine, id)) = opened(SOFT) else {
        return;
    };
    good(&mut engine, 1);
    let (one, _) = whole(&mut engine, id, usual(4096));
    let little = Wanted {
        around: 64,
        ..usual(128)
    };
    let (other, _) = whole(&mut engine, id, little);
    assert!(differs(&one, &other, 1) > 1000);
}

/// What is spread further than there is room for around a part is as long and as soft as in one
/// piece: the photo is the mean of more pictures then.
#[test]
fn what_reaches_far_is_the_same_in_parts() {
    let fast = MOVES
        .replace("\"t\":0", "\"t\":317520000")
        .replace("\"t\":705600000", "\"t\":388080000");
    assert_ne!(fast, MOVES);
    for film in [fast.as_str(), SOFT] {
        let Some((mut engine, id)) = opened(film) else {
            return;
        };
        let good = |engine: &mut Engine, pictures: u32| {
            let how = ALL.replace("\"ways\":1", "\"ways\":0");
            let how = format!(r#"{{"files":{{{how},"pictures":{pictures}}}}}"#);
            engine.set_quality(&how).unwrap();
        };
        good(&mut engine, 1);
        let little = Wanted {
            around: 88,
            ..usual(200)
        };
        let (parts, photo) = whole(&mut engine, id, little);
        assert!(photo.pictures() > 1);
        good(&mut engine, photo.pictures());
        let (one, _) = whole(&mut engine, id, usual(4096));
        let off = differs(&one, &parts, 1);
        assert!(off <= 8, "{} pictures: {off}", photo.pictures());
    }
}

/// What is laid over a grey is the same as the picture that has this grey behind everything.
#[test]
fn an_open_photo_fits_on_every_color() {
    let grey = r#"scene.setSky {"scene":"$s","sky":{"kind":"color","color":{"space":"srgb","v":[0.5,0.5,0.5]}}}
"#;
    let fog = "scene.setFog {\"scene\":\"$s\",\"sight\":30,\"color\":{\"space\":\"srgb\",\"v\":[0.2,0.5,0.3]}}\n";
    for film in [
        grey.to_owned(),
        format!("{grey}{SOFT}{MOVES}"),
        format!("{grey}{fog}"),
    ] {
        let Some((mut engine, id)) = opened(&film) else {
            return;
        };
        good(&mut engine, 2);
        let (on_grey, _) = whole(&mut engine, id, usual(200));
        let open = Wanted {
            is_open: true,
            ..usual(200)
        };
        let (alone, _) = whole(&mut engine, id, open);
        let seen = alone.as_chunks::<4>().0.iter().flat_map(|[r, g, b, a]| {
            let part = f64::from(*a) / 255.0;
            let over = |x: &u8| (f64::from(*x) * part + 127.5 * (1.0 - part)).round() as u8;
            [over(r), over(g), over(b), 255]
        });
        let seen: Vec<u8> = seen.collect();
        assert_eq!(differs(&seen, &on_grey, 2), 0);
        let parts = alone.iter().skip(3).step_by(4);
        let [none, some] = [0, 255].map(|is| parts.clone().filter(|a| **a == is).count());
        assert!(
            some > 1000 && (none > 1000 || film.contains("setFog")),
            "{none} {some}"
        );
    }
}

/// The sky is not seen and shines as before.
#[test]
fn an_open_photo_has_the_light_of_its_sky() {
    let Some((mut engine, id)) = opened("") else {
        return;
    };
    good(&mut engine, 1);
    let (usually, _) = whole(&mut engine, id, usual(4096));
    let open = Wanted {
        is_open: true,
        ..usual(4096)
    };
    let (alone, _) = whole(&mut engine, id, open);
    let pairs = usually.as_chunks::<4>().0.iter().zip(alone.as_chunks().0);
    let mut counts = [0; 2];
    for (is, [r, g, b, a]) in pairs {
        match a {
            255 => {
                let off = [is[0].abs_diff(*r), is[1].abs_diff(*g), is[2].abs_diff(*b)];
                assert!(off.iter().all(|off| *off <= 1));
                counts[0] += 1;
            }
            0 => {
                assert!([*r, *g, *b] == [0; 3]);
                counts[1] += 1;
            }
            _ => {}
        }
    }
    assert!(counts.iter().all(|count| *count > 10_000), "{counts:?}");
}

/// With 16 bits it is the same picture, only finer.
#[test]
fn a_deep_photo_has_more_than_256_steps() {
    let Some((mut engine, id)) = opened("") else {
        return;
    };
    good(&mut engine, 2);
    let (usually, _) = whole(&mut engine, id, usual(200));
    let deep = Wanted {
        is_deep: true,
        ..usual(200)
    };
    let (fine, _) = whole(&mut engine, id, deep);
    let fine = fine.as_chunks().0.iter().map(|x| u16::from_le_bytes(*x));
    let fine: Vec<u16> = fine.collect();
    let coarse: Vec<u8> = fine
        .iter()
        .map(|x| (f64::from(*x) / 257.0).round() as u8)
        .collect();
    assert_eq!(differs(&usually, &coarse, 1), 0);
    let steps: std::collections::BTreeSet<_> = fine.iter().collect();
    assert!(steps.len() > 2000, "{}", steps.len());
}

#[test]
fn what_cannot_be_a_photo_says_so() {
    let Some((mut engine, id)) = opened("") else {
        return;
    };
    let export = engine.export(id, &Part::default()).unwrap();
    let none = Wanted {
        size: [0, 9],
        ..usual(200)
    };
    assert!(engine.photo(&export, 0, none).is_err());
    assert!(engine.photo(&export, 99, usual(200)).unwrap().is_none());
}
