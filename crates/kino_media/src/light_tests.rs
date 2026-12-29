//! Pictures of light: `.hdr` in all ways that it was ever written, and `.exr`.

use std::io::Cursor;

use ::exr::prelude::*;

use crate::{NoPicture, PictureFormat, Points, about_picture, read_picture, upright};

const SIZE: [usize; 2] = [40, 9];

/// How bright a point is: far apart, and some of them alike.
fn light(x: usize, y: usize) -> [f32; 3] {
    let bright = [0.0, 0.001, 0.5, 1.0, 40.0, 9000.0][(x / 7 + y) % 6];
    [bright, bright * 0.5, bright * 0.25 * (x % 3) as f32]
}

fn all() -> Vec<[f32; 3]> {
    let [width, height] = SIZE;
    let points = (0..height).flat_map(|y| (0..width).map(move |x| light(x, y)));
    points.collect()
}

fn point(c: [f32; 3]) -> [u8; 4] {
    let most = c[0].max(c[1]).max(c[2]);
    if most <= 0.0 {
        return [0; 4];
    }
    let mut exponent = -20;
    while (2.0_f32).powi(exponent) <= most {
        exponent += 1;
    }
    let by = 256.0 / (2.0_f32).powi(exponent);
    let [r, g, b] = c.map(|x| (x * by) as u8);
    [r, g, b, (exponent + 128) as u8]
}

/// How the points of a line are packed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Plain,
    Old,
    New,
}

fn packed(row: &[[u8; 4]], way: Way) -> Vec<u8> {
    let mut to = Vec::new();
    match way {
        Way::Plain => to.extend(row.as_flattened()),
        Way::Old => {
            let mut at = 0;
            while at < row.len() {
                let same = row[at..].iter().take_while(|one| **one == row[at]).count();
                to.extend(row[at]);
                if same > 1 {
                    to.extend([1, 1, 1, (same - 1) as u8]);
                }
                at += same;
            }
        }
        Way::New => {
            to.extend([2, 2, (row.len() >> 8) as u8, row.len() as u8]);
            for part in 0..4 {
                let row: Vec<u8> = row.iter().map(|one| one[part]).collect();
                let mut at = 0;
                while at < row.len() {
                    let same = row[at..].iter().take_while(|one| **one == row[at]).count();
                    if same > 2 {
                        to.extend([128 + same as u8, row[at]]);
                        at += same;
                    } else {
                        to.extend([1, row[at]]);
                        at += 1;
                    }
                }
            }
        }
    }
    to
}

fn hdr(about: &str, size: &str, points: &[[f32; 3]], width: usize, way: Way) -> Vec<u8> {
    let head = format!("#?RADIANCE\n# made by a test\n{about}\n{size}\n");
    let points: Vec<_> = points.iter().map(|c| point(*c)).collect();
    let rows = points.chunks(width).flat_map(|row| packed(row, way));
    head.into_bytes().into_iter().chain(rows).collect()
}

const RGBE: &str = "FORMAT=32-bit_rle_rgbe\n";

fn read(bytes: &[u8]) -> Vec<[f32; 3]> {
    match read_picture(bytes) {
        Ok(Points::Light(points)) => points,
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn is_near(is: &[[f32; 3]], wanted: &[[f32; 3]], part: f32) {
    assert_eq!(is.len(), wanted.len());
    for (is, wanted) in is.iter().zip(wanted) {
        let most = wanted.iter().fold(0.0_f32, |a, b| a.max(*b));
        for (is, wanted) in is.iter().zip(wanted) {
            assert!((is - wanted).abs() <= most * part, "{is} {wanted}");
        }
    }
}

#[test]
fn light_is_read_however_it_was_packed() {
    let size = format!("-Y {} +X {}", SIZE[1], SIZE[0]);
    for way in [Way::Plain, Way::Old, Way::New] {
        let file = hdr(RGBE, &size, &all(), SIZE[0], way);
        let about = about_picture(&file).unwrap();
        assert_eq!((about.format, about.bits), (PictureFormat::Hdr, 32));
        assert_eq!(about.size, SIZE.map(|x| x as u32));
        is_near(&read(&file), &all(), 1.0 / 128.0);
    }
    // One is exactly that.
    let one = hdr(RGBE, "-Y 1 +X 2", &[[1.0; 3]; 2], 2, Way::Plain);
    assert_eq!(read(&one), [[1.0; 3]; 2]);
    // What it was multiplied with is taken out again, every time.
    let twice = format!("EXPOSURE= 2.0\n{RGBE}EXPOSURE=4\n");
    let one = hdr(&twice, "-Y 1 +X 2", &[[1.0; 3]; 2], 2, Way::Plain);
    assert_eq!(read(&one), [[0.125; 3]; 2]);
    // A name that is written in other letters does no harm, and white is white in XYZ.
    let mut file = b"#?RGBE\nOWNER=\xb1\xe8\nFORMAT=32-bit_rle_xyze\n\n-Y 1 +X 1\n".to_vec();
    file.extend(point([1.0; 3]));
    is_near(&read(&file), &[[1.0; 3]], 0.001);
}

#[test]
fn it_stands_upright_whichever_way_it_was_written() {
    let [width, height] = SIZE;
    let is = all();
    for (order, across) in [
        ("-Y H +X W", true),
        ("-Y H -X W", true),
        ("+Y H -X W", true),
        ("+Y H +X W", true),
        ("+X W -Y H", false),
        ("-X W -Y H", false),
        ("-X W +Y H", false),
        ("+X W +Y H", false),
    ] {
        let signs: Vec<_> = order.split(' ').collect();
        // Which way it goes along x and along y.
        let sign = |axis: &str| signs.iter().any(|one| *one == format!("+{axis}"));
        let x = |at: usize| if sign("X") { at } else { width - 1 - at };
        let y = |at: usize| if sign("Y") { height - 1 - at } else { at };
        let points: Vec<_> = match across {
            true => (0..height)
                .flat_map(|b| (0..width).map(move |a| (a, b)))
                .map(|(a, b)| is[y(b) * width + x(a)])
                .collect(),
            false => (0..width)
                .flat_map(|b| (0..height).map(move |a| (a, b)))
                .map(|(a, b)| is[y(a) * width + x(b)])
                .collect(),
        };
        let size = order.replace('W', &width.to_string());
        let size = size.replace('H', &height.to_string());
        let long = if across { width } else { height };
        let file = hdr(RGBE, &size, &points, long, Way::New);
        let about = about_picture(&file).unwrap();
        assert_eq!(about.upright_size(), SIZE.map(|x| x as u32), "{order}");
        let points = read_picture(&file).unwrap();
        let Points::Light(points) = upright(points, about.size, about.orientation) else {
            panic!("no light");
        };
        is_near(&points, &is, 1.0 / 128.0);
    }
}

/// Red and blue with 16 bits, and green with 32.
fn exr(compression: Compression, blocks: Blocks) -> Vec<u8> {
    let channels = SpecificChannels::rgb(|at: Vec2<usize>| {
        let [r, g, b] = light(at.0, at.1);
        (f16::from_f32(r), g, f16::from_f32(b))
    });
    let mut how = Encoding::FAST_LOSSLESS;
    (how.compression, how.blocks) = (compression, blocks);
    if blocks == Blocks::ScanLines {
        how.line_order = LineOrder::Increasing;
    }
    let name = LayerAttributes::named("sky");
    let image = Image::from_layer(Layer::new((SIZE[0], SIZE[1]), name, how, channels));
    let mut to = Cursor::new(Vec::new());
    image.write().non_parallel().to_buffered(&mut to).unwrap();
    to.into_inner()
}

#[test]
fn every_kind_of_exr_is_read() {
    let tiles = Blocks::Tiles(Vec2(16, 8));
    for (compression, blocks, part) in [
        (Compression::Uncompressed, Blocks::ScanLines, 0.001),
        (Compression::RLE, Blocks::ScanLines, 0.001),
        (Compression::ZIP1, tiles, 0.001),
        (Compression::ZIP16, Blocks::ScanLines, 0.001),
        (Compression::PIZ, Blocks::ScanLines, 0.001),
        (Compression::PIZ, tiles, 0.001),
        (Compression::PXR24, Blocks::ScanLines, 0.001),
    ] {
        let file = exr(compression, blocks);
        let about = about_picture(&file).unwrap();
        assert_eq!((about.format, about.bits), (PictureFormat::Exr, 32));
        assert_eq!(about.size, SIZE.map(|x| x as u32));
        is_near(&read(&file), &all(), part);
    }
}

/// With its own colors, and with how bright it is alone.
#[test]
fn an_exr_says_what_it_is() {
    let grey = SpecificChannels::build().with_channel("Y");
    let grey = grey.with_pixel_fn(|at: Vec2<usize>| (at.0 as f32,));
    let mut image = Image::from_channels((5, 2), grey);
    image.attributes.chromaticities = Some(::exr::meta::attribute::Chromaticities {
        red: Vec2(0.713, 0.293),
        green: Vec2(0.165, 0.83),
        blue: Vec2(0.128, 0.044),
        white: Vec2(0.32168, 0.33767),
    });
    let mut to = Cursor::new(Vec::new());
    image.write().to_buffered(&mut to).unwrap();
    let file = to.into_inner();
    let wanted: Vec<_> = (0..10).map(|n| [(n % 5) as f32; 3]).collect();
    assert_eq!(read(&file), wanted);
    let marks = about_picture(&file).unwrap().marks;
    let colors = [32168, 33767, 71300, 29300, 16500, 83000, 12800, 4400];
    assert_eq!(
        (marks.gamma, marks.primaries),
        (Some(100_000), Some(colors))
    );
}

/// Cut off anywhere, or with any byte in it as another one, it is refused or is a picture.
#[test]
fn damaged_ones_do_no_harm() {
    let size = format!("-Y {} +X {}", SIZE[1], SIZE[0]);
    let one = |way| hdr(RGBE, &size, &all(), SIZE[0], way);
    let files = [
        one(Way::Plain),
        one(Way::Old),
        one(Way::New),
        exr(Compression::Uncompressed, Blocks::ScanLines),
        exr(Compression::RLE, Blocks::ScanLines),
        exr(Compression::ZIP16, Blocks::ScanLines),
        exr(Compression::PIZ, Blocks::Tiles(Vec2(16, 8))),
        exr(Compression::PXR24, Blocks::ScanLines),
        exr(Compression::B44, Blocks::ScanLines),
    ];
    for file in files {
        read(&file);
        let step = (file.len() / 80).max(1);
        for end in (0..file.len() - 1).step_by(step) {
            assert!(
                read_picture(&file[..end]).is_err(),
                "{end} of {}",
                file.len()
            );
        }
        let mut wrong = file.clone();
        for at in (0..file.len()).step_by((file.len() / 400).max(1)) {
            for byte in [0, 1, 0x7f, 0xff] {
                wrong[at] = byte;
                if let Ok(about) = about_picture(&wrong) {
                    let points = read_picture(&wrong);
                    let count = about.size[0] as usize * about.size[1] as usize;
                    let fits = match points {
                        Ok(Points::Light(all)) => all.len() == count,
                        _ => true,
                    };
                    assert!(fits, "{at} {byte}");
                }
            }
            wrong[at] = file[at];
        }
    }
    let large = b"#?RADIANCE\n\n-Y 20000 +X 40000\n";
    let why = about_picture(large).unwrap_err();
    assert!(matches!(why, NoPicture::Large(_)), "{why:?}");
}
