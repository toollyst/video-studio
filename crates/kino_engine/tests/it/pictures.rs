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
    let side = format!(r#","side":{},"software":"#, engine.largest_side());
    let said = engine.ask(r#"{"name":"engine.card"}"#);
    assert!(said.contains(&side), "{said}");
    assert!(engine.largest_side() > 0);
}

/// `None` on a computer without a usable card, so that the other tests can still run there.
/// CI sets `KINO_GPU=required`, and then a missing card is a failure.
pub fn engine() -> Option<Engine> {
    match pollster::block_on(Engine::start()) {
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
/// slightly different points, so `other_points` may differ in a picture that has edges. Of round
/// things that throw shadows onto themselves Macs have more of them.
pub fn compare(name: &str, picture: &Picture, other_points: usize) {
    let other_points = other_points * if cfg!(target_os = "macos") { 4 } else { 1 };
    compare_by(name, picture, |expected| {
        let other = different_points(expected, picture);
        (other > other_points)
            .then(|| format!("{other} points are different, allowed are {other_points}"))
    });
}

/// Like `compare`, for things with pictures on them that are seen from the side. How those are
/// read is up to the card, and every maker does it differently. So on another card than the
/// one that made the expected picture, squares of points are compared, not single ones.
pub fn compare_filtered(name: &str, picture: &Picture, other_points: usize, card: &str) {
    if card.contains("llvmpipe") {
        return compare(name, picture, other_points);
    }
    compare_by(name, picture, |expected| {
        let (other, all) = different_squares(expected, picture);
        (other * 100 > all).then(|| format!("{other} of {all} squares are different"))
    });
}

/// The folder of the repository.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn compare_by(name: &str, picture: &Picture, wrong: impl Fn(&Picture) -> Option<String>) {
    let root = root();
    let expected = root.join("tests/images").join(name).with_extension("png");
    if std::env::var_os("KINO_ACCEPT").is_some() {
        return write(&expected, picture);
    }
    let why = match read(&expected) {
        Some(expected) => wrong(&expected),
        None => Some("there is none to compare it with".to_owned()),
    };
    if let Some(why) = why {
        let actual = root
            .join("target/pictures")
            .join(name)
            .with_extension("png");
        write(&actual, picture);
        panic!(
            "the picture changed: {why}.\n  expected: {}\n  now:      {}\nIf the new one is right: cargo xtask test --accept",
            expected.display(),
            actual.display()
        );
    }
}

/// Why that is not the picture in a file. The card that made the file has to hit every point, and
/// with any other one the squares have to be alike.
pub fn compared(file: &PathBuf, picture: &Picture, card: &str) -> Option<String> {
    let Some(expected) = read(file) else {
        return Some("there is none to compare it with".to_owned());
    };
    if card.contains("llvmpipe") {
        // One step is not a different picture at one point, but it is at many. Processors do not
        // round alike either, which is seen at some few.
        let other = different_points(&expected, picture);
        let any = points_off_by_more(0, &expected, picture);
        let few = picture.rgba.len() / 4 / 100;
        return (other > 0 || any > few).then(|| format!("{any} points are different"));
    }
    let (other, all) = different_squares(&expected, picture);
    (other * 100 > all).then(|| format!("{other} of {all} squares are different"))
}

/// How many squares of ten by ten points differ by more than two steps out of 255 on average,
/// and how many squares there are.
fn different_squares(a: &Picture, b: &Picture) -> (usize, usize) {
    const SIDE: u32 = 10;
    if (a.width, a.height) != (b.width, b.height) {
        return (usize::MAX / 100, 1);
    }
    let sum = |of: &Picture, x: u32, y: u32, channel: u32| -> i32 {
        let rows = (y..y + SIDE).map(|y| (4 * (y * of.width + x) + channel) as usize);
        let points = rows.flat_map(|at| of.rgba[at..].iter().step_by(4).take(SIDE as usize));
        points.map(|&value| i32::from(value)).sum()
    };
    let (mut other, mut all) = (0, 0);
    for y in (0..a.height / SIDE).map(|y| y * SIDE) {
        for x in (0..a.width / SIDE).map(|x| x * SIDE) {
            let far = |channel| sum(a, x, y, channel).abs_diff(sum(b, x, y, channel));
            all += 1;
            other += usize::from((0..3).any(|channel| far(channel) > 2 * SIDE * SIDE));
        }
    }
    (other, all)
}

#[test]
fn another_filter_is_forgiven_and_a_mistake_is_not() {
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/images/pictures.png");
    let expected = read(&expected).unwrap();
    let wrong = |change: &dyn Fn(&mut Picture)| {
        let mut picture = expected.clone();
        change(&mut picture);
        let (other, all) = different_squares(&expected, &picture);
        other * 100 > all
    };
    assert!(!wrong(&|_| ()));
    // One point further to the side, and 4 % brighter.
    assert!(wrong(&|picture| picture.rgba.rotate_right(4)));
    assert!(wrong(&|picture| for value in &mut picture.rgba {
        *value = (f64::from(*value) * 1.04).round().min(255.0) as u8;
    }));
}

/// How many points are not the same.
pub fn different_points(a: &Picture, b: &Picture) -> usize {
    points_off_by_more(ALLOWED_DIFFERENCE, a, b)
}

fn points_off_by_more(allowed: u8, a: &Picture, b: &Picture) -> usize {
    if (a.width, a.height) != (b.width, b.height) {
        return usize::MAX;
    }
    let (a, b) = (a.rgba.as_chunks::<4>().0, b.rgba.as_chunks::<4>().0);
    let same = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= allowed;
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

pub fn write(path: &PathBuf, picture: &Picture) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = BufWriter::new(File::create(path).unwrap());
    let mut png = PngWriter::new(file, picture.width, picture.height).unwrap();
    for row in picture.rgba.chunks_exact(4 * picture.width as usize) {
        png.row(row).unwrap();
    }
    png.finish().unwrap().flush().unwrap();
}
