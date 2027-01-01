use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use kino_frame::PictureKind;
use kino_math::color::{Space, light, on_screen};

use super::*;

const JPEG: &[u8] = include_bytes!("../../../tests/pictures/small/progressive-444.jpg");
const JPEG_P3: &[u8] = include_bytes!("../../../tests/pictures/small/base-420-p3.jpg");
const WEBP_P3: &[u8] = include_bytes!("../../../tests/pictures/small/lossy-p3.webp");
const WEBP: &[u8] = include_bytes!("../../../tests/pictures/small/lossless.webp");

fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let whole = [name, data].concat();
    let crc = whole.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
        })
    });
    [
        &(data.len() as u32).to_be_bytes()[..],
        &whole,
        &(!crc).to_be_bytes(),
    ]
    .concat()
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(bytes).unwrap();
    packed.finish().unwrap()
}

/// A PNG with these chunks in front of its points, which are red, green, blue and opacity.
fn png(marks: &[Vec<u8>], width: u32, points: &[[u8; 4]]) -> Vec<u8> {
    let rows = points.chunks(width as usize);
    let rows: Vec<u8> = rows
        .flat_map(|row| [&[0][..], row.as_flattened()].concat())
        .collect();
    let size = [width, points.len() as u32 / width]
        .map(u32::to_be_bytes)
        .concat();
    let head = chunk(b"IHDR", &[&size[..], &[8, 6, 0, 0, 0]].concat());
    let end = [chunk(b"IDAT", &packed(&rows)), chunk(b"IEND", &[])].concat();
    [b"\x89PNG\r\n\x1a\n".to_vec(), head, marks.concat(), end].concat()
}

const SRGB: [[f64; 3]; 3] = [
    [0.43607, 0.22249, 0.01392],
    [0.38515, 0.71687, 0.09708],
    [0.14307, 0.06061, 0.71410],
];
const P3: [[f64; 3]; 3] = [
    [0.51512, 0.24120, -0.00105],
    [0.29198, 0.69225, 0.04189],
    [0.15710, 0.06657, 0.78407],
];
const ADOBE: [[f64; 3]; 3] = [
    [0.60974, 0.31111, 0.01947],
    [0.20528, 0.62567, 0.06087],
    [0.14919, 0.06322, 0.74457],
];

fn fixed(x: f64) -> [u8; 4] {
    ((x * 65536.0).round() as i32).to_be_bytes()
}

/// How a profile writes a curve: an exponent, the formula of sRGB, or a table of what it is.
fn exponent(g: f64) -> Vec<u8> {
    let g = ((g * 256.0).round() as u16).to_be_bytes();
    [&b"curv\0\0\0\0\0\0\0\x01"[..], &g].concat()
}
fn formula() -> Vec<u8> {
    let numbers = [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045].map(fixed);
    [&b"para\0\0\0\0\0\x03\0\0"[..], numbers.as_flattened()].concat()
}
fn table() -> Vec<u8> {
    let numbers = (0..1024).map(|x| (light(f64::from(x) / 1023.0) * 65535.0).round() as u16);
    let numbers: Vec<u8> = numbers.flat_map(u16::to_be_bytes).collect();
    [&b"curv\0\0\0\0\0\0\x04\0"[..], &numbers].concat()
}

fn icc(kind: &[u8; 4], tags: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let (mut list, mut data) = ((tags.len() as u32).to_be_bytes().to_vec(), Vec::new());
    for (name, tag) in tags {
        let at = 132 + 12 * tags.len() + data.len();
        list.extend(
            [
                &name[..],
                &(at as u32).to_be_bytes(),
                &(tag.len() as u32).to_be_bytes(),
            ]
            .concat(),
        );
        data.extend(tag);
    }
    let mut head = vec![0; 128];
    head[16..20].copy_from_slice(kind);
    [head, list, data].concat()
}

fn rgb(colors: [[f64; 3]; 3], curve: &[u8]) -> Vec<u8> {
    let [r, g, b] = colors.map(|is| [&b"XYZ \0\0\0\0"[..], is.map(fixed).as_flattened()].concat());
    let curve = || curve.to_vec();
    let all = [(b"rXYZ", r), (b"gXYZ", g), (b"bXYZ", b)];
    let curves = [(b"rTRC", curve()), (b"gTRC", curve()), (b"bTRC", curve())];
    icc(b"RGB ", &all.into_iter().chain(curves).collect::<Vec<_>>())
}

/// With a profile in pieces of this size, as in a JPEG.
fn jpeg(icc: &[u8], piece: usize) -> Vec<u8> {
    let count = icc.len().div_ceil(piece) as u8;
    let pieces = (1..).zip(icc.chunks(piece)).flat_map(|(i, piece)| {
        let long = (piece.len() as u16 + 16).to_be_bytes();
        [
            &[0xff, 0xe2],
            &long[..],
            b"ICC_PROFILE\0",
            &[i, count],
            piece,
        ]
        .concat()
    });
    [&JPEG[..2], &pieces.collect::<Vec<_>>(), &JPEG[2..]].concat()
}

#[test]
fn a_color_space_is_what_the_file_says() {
    let one = [[1, 2, 3, 255]];
    let cicp = |is: [u8; 4]| chunk(b"cICP", &is);
    let iccp = |icc: Vec<u8>| chunk(b"iCCP", &[&b"x\0\0"[..], &packed(&icc)].concat());
    let gama = |x: u32| chunk(b"gAMA", &x.to_be_bytes());
    let chrm = |all: [u32; 8]| chunk(b"cHRM", all.map(u32::to_be_bytes).as_flattened());
    let srgb = || chunk(b"sRGB", &[0]);
    let (usual, wide) = (
        [31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000],
        [31270, 32900, 68000, 32000, 26500, 69000, 15000, 6000],
    );
    let grey = |curve| icc(b"GRAY", &[(b"kTRC", curve)]);
    let adobe = || rgb(ADOBE, &exponent(2.199_22));
    let [pq, tv, rec709] = [[9, 16, 0, 1], [1, 13, 0, 0], [1, 1, 0, 1]];
    use Space::{Linear, P3 as Wide, Srgb};
    let known = [
        (vec![cicp([1, 13, 0, 1])], Srgb),
        (vec![cicp([12, 13, 0, 1])], Wide),
        (vec![cicp([1, 8, 0, 1])], Linear),
        (vec![cicp([12, 13, 0, 1]), srgb()], Wide),
        (
            vec![cicp([12, 13, 0, 1]), iccp(rgb(SRGB, &formula()))],
            Wide,
        ),
        (vec![cicp(pq), iccp(rgb(P3, &formula()))], Wide),
        (vec![cicp(tv), srgb()], Srgb),
        (vec![cicp(rec709), gama(100_000)], Linear),
        (vec![iccp(rgb(SRGB, &formula()))], Srgb),
        (vec![iccp(rgb(SRGB, &table()))], Srgb),
        (vec![iccp(rgb(P3, &formula()))], Wide),
        (vec![iccp(rgb(P3, &table()))], Wide),
        (vec![iccp(rgb(SRGB, &exponent(1.0)))], Linear),
        (vec![iccp(rgb(SRGB, b"curv\0\0\0\0\0\0\0\0"))], Linear),
        (vec![iccp(rgb(P3, &formula())), gama(100_000)], Wide),
        (vec![iccp(grey(formula()))], Srgb),
        (vec![iccp(grey(exponent(1.0)))], Linear),
        (vec![srgb()], Srgb),
        (vec![srgb(), gama(45_455)], Srgb),
        (vec![gama(100_000)], Linear),
        (vec![gama(45_455)], Srgb),
        (vec![gama(100_000), chrm(usual)], Linear),
        (vec![gama(45_455), chrm(usual)], Srgb),
    ];
    let mut count = 0;
    let mut is = |file: &[u8], space, guessed| {
        count += 1;
        assert_eq!(Asset::of(file).unwrap().space, (space, guessed), "{count}");
    };
    for (marks, space) in known {
        is(&png(&marks, 1, &one), space, false);
    }
    for (profile, piece, space) in [
        (rgb(P3, &formula()), 60_000, Wide),
        (rgb(P3, &table()), 500, Wide),
        (rgb(SRGB, &table()), 700, Srgb),
        (rgb(SRGB, &exponent(1.0)), 100, Linear),
        (grey(formula()), 40, Srgb),
    ] {
        is(&jpeg(&profile, piece), space, false);
    }
    is(JPEG_P3, Wide, false);
    is(WEBP_P3, Wide, false);

    // What says nothing, and then what says something else.
    is(JPEG, Srgb, true);
    is(WEBP, Srgb, true);
    let nothing = [
        vec![],
        vec![gama(50_000)],
        vec![gama(45_455), chrm(wide)],
        vec![gama(100_000), chrm(wide)],
        vec![chrm(usual)],
        vec![cicp(tv)],
        vec![chunk(b"tEXt", b"Comment\0sRGB")],
        vec![iccp(vec![0; 200])],
    ];
    let other = [
        vec![iccp(adobe())],
        vec![iccp(rgb(SRGB, &exponent(2.2)))],
        vec![cicp(pq)],
        vec![cicp(rec709)],
    ];
    // Those who cannot read a profile look at the others, but this one says it is none of them.
    let hidden = [vec![iccp(adobe()), gama(100_000)]];
    for marks in nothing.into_iter().chain(other).chain(hidden) {
        is(&png(&marks, 1, &one), Srgb, true);
    }
    assert_eq!(count, 30 + 10 + 4 + 1);
}

/// Every level of a picture that is as wide and high, with what its points are.
fn levels(file: &[u8], wanted: &str) -> (Found, Vec<Vec<u8>>) {
    let (found, levels) = prepare(file, wanted).unwrap();
    let levels: Vec<_> = levels.collect();
    assert_eq!(levels.len(), found.shape.levels() as usize);
    let line = found.line().into_bytes();
    let size = (line.len() + levels.concat().len()) as u64;
    assert_eq!(cached(&line, size), Some((found, line.len() as u64)));
    assert_eq!(cached(&line, size - 1), None);
    (found, levels)
}

#[test]
fn light_stays_as_much_as_it_was() {
    for (width, height) in [(1024, 1024), (1023, 517)] {
        let square = |i: u32| [[0, 0, 0, 255], [255; 4]][((i % width + i / width) % 2) as usize];
        let points: Vec<_> = (0..width * height).map(square).collect();
        let file = png(&[], width, &points);
        for (wanted, curved) in [("srgb", true), ("data", false), ("linear", false)] {
            let (found, all) = levels(&file, wanted);
            assert_eq!(found.shape.kind == PictureKind::Curved8, curved);
            // From the third on nobody sees single points any more, wherever they were cut.
            for level in &all[3..] {
                for x in level {
                    let is = f64::from(*x) / 255.0;
                    let is = if curved && *x != 255 { light(is) } else { is };
                    assert!(
                        (is - 0.5).abs() <= 1.0 / 255.0 || *x == 255,
                        "{width} {wanted} {is}"
                    );
                }
            }
            let half = if curved { on_screen(0.5) } else { 0.5 };
            let last = f64::from(all[all.len() - 1][0]) / 255.0;
            assert!((last - half).abs() <= 1.0 / 255.0, "{last}");
        }
    }
}

#[test]
fn what_nobody_sees_does_not_come_out() {
    let point = |i: u32| [[255, 0, 0, 255], [0, 255, 0, 0]][usize::from(i % 32 > 12)];
    let points: Vec<_> = (0..32 * 32).map(point).collect();
    let file = png(&[], 32, &points);
    for wanted in ["srgb", "linear"] {
        let (_, all) = levels(&file, wanted);
        for point in all.iter().flat_map(|level| level.as_chunks::<4>().0) {
            assert!(point[1] <= 1 && point[2] <= 1, "{point:?}");
        }
        let [r, .., a] = all[5].as_chunks::<4>().0[0];
        assert!(a.abs_diff((255 * 13 / 32) as u8) <= 1 && r > 0, "{r} {a}");
    }
    // Numbers have nothing to do with each other.
    let (_, all) = levels(&file, "data");
    assert_eq!(all[0], points.as_flattened());
}

#[test]
fn bumps_become_shorter_and_not_flatter() {
    let half = 127.5 * (1.0 + 0.5_f64.sqrt());
    let [low, high] = [255.0 - half, half].map(|x| x.round() as u8);
    let flat = png(&[], 16, &[[128, 128, 255, 255]; 256]);
    let ways = [[low, 128, high, 255], [high, 128, high, 255]];
    let points: Vec<_> = (0..256).map(|i| ways[(i % 16 + i / 16) % 2]).collect();
    let bumpy = png(&[], 16, &points);
    let read = |point: &[u8]| {
        let way = [0, 1, 2].map(|i| f64::from(point[i]) / 127.5 - 1.0);
        let apart = f64::from(point[3]) / 255.0;
        (
            way,
            way.iter().map(|x| x * x).sum::<f64>().sqrt(),
            1.0 - apart * apart,
        )
    };
    for level in levels(&flat, "normal").1 {
        for point in level.chunks(4) {
            let (way, _, long) = read(point);
            assert!(way[2] > 0.999 && long > 0.9999, "{point:?}");
        }
    }
    let (_, all) = levels(&bumpy, "normal");
    let (way, one, long) = read(&all[4]);
    assert!((one - 1.0).abs() <= 1.0 / 127.0 && way[2] > 0.99, "{way:?}");
    assert!(
        (long - std::f64::consts::FRAC_1_SQRT_2).abs() <= 0.01,
        "{long}"
    );
    // At first they are as long as they can be written.
    assert!(all[0].chunks(4).all(|point| point[3] == 0));
}

#[test]
fn sixteen_bits_stay_more_than_eight() {
    let deep = include_bytes!("../../../tests/pictures/small/deep.png");
    let (found, all) = levels(deep, "file");
    let shape = found.shape;
    assert_eq!(
        (shape.kind, shape.space, found.guessed),
        (PictureKind::Light16f, Some(Space::P3), false)
    );
    let different: std::collections::BTreeSet<_> =
        all[0].as_chunks::<8>().0.iter().map(|x| &x[..2]).collect();
    assert!(different.len() > 256, "{}", different.len());
}

fn turned(name: &str) -> Vec<u8> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/pictures/turned/");
    std::fs::read(folder.to_string() + name).unwrap()
}

/// The same scene, written in each of the eight ways.
#[test]
fn eight_photos_of_one_scene_all_stand_upright() {
    let all = [1, 2, 3, 4, 5, 6, 7, 8].map(|n| turned(&format!("jpeg-{n}.jpg")));
    let (first, wanted) = levels(&all[0], "srgb-upright");
    let mut stored = std::collections::BTreeSet::new();
    for (n, file) in (1..).zip(&all) {
        let about = Asset::of(file).unwrap().about;
        assert_eq!((about.orientation, about.upright_size()), (n, [48, 37]));
        let (found, is) = levels(file, "srgb-upright");
        assert_eq!((found, found.shape.size), (first, [48, 37]));
        let apart = is[0].iter().zip(&wanted[0]).map(|(a, b)| a.abs_diff(*b));
        let (most, sum) = apart.fold((0, 0), |(most, sum), x| (most.max(x), sum + usize::from(x)));
        assert!(most < 24 && sum < 2 * is[0].len(), "{n}: {most} {sum}");

        let (found, is) = levels(file, "srgb");
        let size = if n < 5 { [48, 37] } else { [37, 48] };
        assert_eq!(found.shape.size, size);
        assert!(stored.insert(is.concat()), "{n}");
    }
}

/// Not one number of it is another one, and the ways of a normal are those of the upright picture.
#[test]
fn an_upright_png_and_webp_are_what_they_show() {
    let (upright, png, webp) = (
        turned("upright.png"),
        turned("png-6.png"),
        turned("webp-6.webp"),
    );
    let find = |file: &[u8], name: &[u8]| file.windows(4).position(|is| is == name).unwrap();
    // The same with it behind the points.
    let (from, end) = (find(&png, b"eXIf") - 4, find(&png, b"IEND") - 4);
    let to = from + 12 + u32::from_be_bytes(*png[from..].first_chunk().unwrap()) as usize;
    let late = [&png[..from], &png[to..end], &png[from..to], &png[end..]].concat();
    assert!(find(&late, b"eXIf") > find(&late, b"IDAT") && late.len() == png.len());
    // The same as some programs write it.
    let at = find(&webp, b"EXIF");
    let mut long = webp.clone();
    long.splice(at + 8..at + 8, *b"Exif\0\0");
    for at in [4, at + 4] {
        let was = u32::from_le_bytes(*long[at..].first_chunk().unwrap());
        long[at..at + 4].copy_from_slice(&(was + 6).to_le_bytes());
    }
    for wanted in ["file", "srgb", "data", "normal", "normal-curved"] {
        let is = levels(&upright, wanted);
        for file in [&png, &late, &webp, &long] {
            assert_eq!(levels(file, wanted).0.shape.size, [37, 48]);
            assert!(levels(file, &format!("{wanted}-upright")) == is, "{wanted}");
        }
    }
    assert!(prepare(&png, "upright").is_err() && prepare(&png, "file-upright-upright").is_err());
}

/// The browser reads the same files and is held to the same text, see `packages/editor/tests`.
#[test]
fn the_browser_makes_the_same_of_a_picture() {
    let deep = include_bytes!("../../../tests/pictures/small/deep.png");
    let files = [
        ("base-420-p3.jpg", JPEG_P3),
        ("deep.png", deep),
        ("lossless.webp", WEBP),
        ("lossy-p3.webp", WEBP_P3),
        ("progressive-444.jpg", JPEG),
    ];
    let mut text = String::new();
    for (name, file) in files {
        for wanted in ["file", "data", "linear", "normal-curved"] {
            let (found, levels) = levels(file, wanted);
            // They say nothing of how they stand.
            let upright = self::levels(file, &format!("{wanted}-upright"));
            assert!(upright == (found, levels.clone()), "{name} {wanted}");
            let mut sum = Sha256::new_with_prefix(found.line());
            levels.iter().for_each(|level| sum.update(level));
            let hex: String = sum.finalize().iter().map(|x| format!("{x:02x}")).collect();
            text += &format!("{name} {wanted} {hex}\n");
        }
    }
    let expected = include_str!("../../../tests/values/prepared-pictures.txt");
    assert_eq!(text, expected, "\n{text}");
}
