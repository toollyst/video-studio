use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use kino_engine::{Engine, FLICKS_PER_SECOND, GpuError, Picture, Time};

/// Cards round differently. One step out of 255 is not a different picture.
const ALLOWED_DIFFERENCE: u8 = 1;

#[test]
fn the_test_card_looks_right() {
    let Some(engine) = engine() else { return };
    let time = Time::from_flicks(3 * FLICKS_PER_SECOND);
    let picture = pollster::block_on(engine.picture(time, 320, 180)).unwrap();
    compare("test-card", &picture);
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

/// `None` on a computer without a usable card, so that the other tests can still run there.
/// CI sets `KINO_GPU=required`, and then a missing card is a failure.
fn engine() -> Option<Engine> {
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

fn compare(name: &str, picture: &Picture) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let expected = root.join("tests/images").join(name).with_extension("png");
    if std::env::var_os("KINO_ACCEPT").is_some() {
        return write(&expected, picture);
    }
    let same = read(&expected).is_some_and(|expected| {
        (expected.width, expected.height) == (picture.width, picture.height)
            && expected
                .rgba
                .iter()
                .zip(&picture.rgba)
                .all(|(a, b)| a.abs_diff(*b) <= ALLOWED_DIFFERENCE)
    });
    if !same {
        let actual = root
            .join("target/pictures")
            .join(name)
            .with_extension("png");
        write(&actual, picture);
        panic!(
            "the picture changed.\n  expected: {}\n  now:      {}\nIf the new one is right: cargo xtask test --accept",
            expected.display(),
            actual.display()
        );
    }
}

fn read(path: &PathBuf) -> Option<Picture> {
    let decoder = png::Decoder::new(std::io::BufReader::new(File::open(path).ok()?));
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgba).unwrap();
    Some(Picture {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn write(path: &PathBuf, picture: &Picture) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = BufWriter::new(File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&picture.rgba).unwrap();
}
