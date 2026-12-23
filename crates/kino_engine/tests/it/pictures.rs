use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use kino_engine::{Engine, FLICKS_PER_SECOND, GpuError, Picture, Time};
use kino_media::{PngWriter, read_png};

/// Cards round differently. One step out of 255 is not a different picture.
const ALLOWED_DIFFERENCE: u8 = 1;

#[test]
fn the_test_card_looks_right() {
    let Some(engine) = engine() else { return };
    let time = Time::from_flicks(3 * FLICKS_PER_SECOND);
    let picture = pollster::block_on(engine.picture(time, 320, 180)).unwrap();
    compare("test-card", &picture, 0);
}

#[test]
fn the_same_time_gives_the_same_picture_in_any_order() {
    let Some(engine) = engine() else { return };
    let at = |seconds: i64| {
        let time = Time::from_flicks(seconds * FLICKS_PER_SECOND);
        pollster::block_on(engine.picture(time, 100, 50)).unwrap()
    };
    let (first, other, again) = (at(2), at(7), at(2));
    assert_eq!(first, again);
    assert_ne!(first, other);
}

#[test]
fn it_knows_its_card() {
    let Some(mut engine) = engine() else { return };
    let side = format!(r#","side":{}}}"#, engine.largest_side());
    let said = engine.ask(r#"{"name":"engine.card"}"#);
    assert!(said.trim_end().ends_with(&side), "{said}");
    assert!(engine.largest_side() > 0);
}

/// `None` on a computer without a usable card, so that the other tests can still run there.
/// CI sets `KINO_GPU=required`, and then a missing card is a failure.
pub fn engine() -> Option<Engine> {
    match pollster::block_on(Engine::without_screen()) {
        Ok(engine) => {
            eprintln!("graphics card: {}", engine.card_name());
            Some(engine)
        }
        Err(GpuError::NoCard(why)) if std::env::var_os("KINO_GPU").is_none() => {
            eprintln!("skipped, no graphics card: {why}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Whether the picture is the one in `tests/images`. Cards cut the edges of things along
/// slightly different points, so `other_points` may differ in a picture that has edges.
pub fn compare(name: &str, picture: &Picture, other_points: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let expected = root.join("tests/images").join(name).with_extension("png");
    if std::env::var_os("KINO_ACCEPT").is_some() {
        return write(&expected, picture);
    }
    let other = read(&expected).map(|expected| different_points(&expected, picture));
    if other.is_none_or(|other| other > other_points) {
        let actual = root
            .join("target/pictures")
            .join(name)
            .with_extension("png");
        write(&actual, picture);
        panic!(
            "the picture changed: {other:?} points, allowed are {other_points}.\n  expected: {}\n  now:      {}\nIf the new one is right: cargo xtask test --accept",
            expected.display(),
            actual.display()
        );
    }
}

/// How many points are not the same.
pub fn different_points(a: &Picture, b: &Picture) -> usize {
    if (a.width, a.height) != (b.width, b.height) {
        return usize::MAX;
    }
    let (a, b) = (a.rgba.as_chunks::<4>().0, b.rgba.as_chunks::<4>().0);
    let same = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= ALLOWED_DIFFERENCE;
    let pairs = a.iter().zip(b);
    pairs.filter(|(a, b)| !a.iter().zip(*b).all(same)).count()
}

fn read(path: &PathBuf) -> Option<Picture> {
    let (width, height, rgba) = read_png(BufReader::new(File::open(path).ok()?)).unwrap();
    Some(Picture {
        width,
        height,
        rgba,
    })
}

fn write(path: &PathBuf, picture: &Picture) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = BufWriter::new(File::create(path).unwrap());
    let mut png = PngWriter::new(file, picture.width, picture.height).unwrap();
    for row in picture.rgba.chunks_exact(4 * picture.width as usize) {
        png.row(row).unwrap();
    }
    png.finish().unwrap().flush().unwrap();
}
