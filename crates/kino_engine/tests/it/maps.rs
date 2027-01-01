//! Pictures on surfaces, from their files to what is seen.

use std::fs;
use std::path::{Path, PathBuf};

use kino_engine::{
    Camera, Engine, Files, Folder, Is, Json, Picture, PictureKey, Project, Small, Through,
    picture_file, run_file, set_of, sum,
};
use kino_math::color::Space;
use kino_media::PngWriter;

use crate::colors::{CHART, at, difference, lab, near};
use crate::pictures::{compare_filtered, different_points, engine};
use crate::projects::without_parts;

/// Every file here, by its name.
pub fn small_pictures() -> Files {
    all_in("pictures/small")
}

/// The files in this folder of `tests`.
pub fn all_in(folder: &str) -> Files {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let folder = tests.join(folder);
    let files = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path());
    let named = |file: PathBuf| {
        (
            file.file_name().unwrap().to_str().unwrap().into(),
            fs::read(&file).unwrap(),
        )
    };
    files.map(named).collect()
}

/// An empty folder for a project.
pub fn folder(name: &str) -> (PathBuf, Folder) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = fs::remove_dir_all(&root);
    (root.clone(), Folder::new(&root))
}

/// Keeps a picture in the folder and says what it is called.
pub fn add(folder: &Folder, bytes: &[u8]) -> String {
    let (path, said) = picture_file("a", bytes).unwrap();
    folder.put_asset(&path, bytes).unwrap();
    let said = Json::read(&said, 1).unwrap();
    let Some(Is::Text(asset)) = said.get("asset").map(|is| &is.is) else {
        panic!()
    };
    asset.clone()
}

fn png(width: u32, height: u32, of: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mut png = PngWriter::new(Vec::new(), width, height).unwrap();
    for y in 0..height {
        let row: Vec<_> = (0..width).map(|x| of(x, y)).collect();
        png.row(row.as_flattened()).unwrap();
    }
    png.finish().unwrap()
}

/// The same with cICP in it: 1 for the primaries of sRGB, 12 for Display P3.
fn said(png: &[u8], primaries: u8) -> Vec<u8> {
    let mut chunk = b"cICP".to_vec();
    chunk.extend([primaries, 13, 0, 1]);
    let crc = chunk.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
        })
    });
    let (head, rest) = png.split_at(33);
    let all = [
        head,
        &4_u32.to_be_bytes(),
        &chunk,
        &(!crc).to_be_bytes(),
        rest,
    ];
    all.concat()
}

/// Something in front of the camera with a material, and nothing else.
struct Shown {
    engine: Engine,
    folder: Folder,
}

const WHITE: &str = r#""base_weight":0,"specular_weight":0,"emission_luminance":39321.6"#;
const BOX: &str = r#""box","params":{"size":[2,2,0.5]}"#;

impl Shown {
    fn new(name: &str) -> Option<Self> {
        let (mut engine, folder) = (engine()?, folder(name).1);
        engine.read_pictures_from(folder.clone());
        Some(Self { engine, folder })
    }

    fn files(shape: &str, values: &str, maps: &str) -> Files {
        let lines = format!(
            r#"
set = scene.create {{"name":"Scene 1"}}
wall = entity.create {{"name":"Wall","kind":"shape","body":{{"shape":{shape}}}}}
placement.drop {{"scene":"$set","entity":"$wall","p":[0,0,0]}}
sun = entity.create {{"name":"Sun","kind":"light","body":{{"shape":"sun","params":{{"power":60000}}}}}}
placement.drop {{"scene":"$set","entity":"$sun","q":[-0.5,0,0,0.866025]}}
film = film.create {{"name":"Film"}}
film.setGrade {{"film":"$film","transform":"plain"}}
entity.setMaterial {{"entity":"$wall","values":{{{values}}},"maps":{{{maps}}}}}
"#
        );
        run_file(&Files::new(), &lines).unwrap().files
    }

    fn open(&mut self, shape: &str, values: &str, maps: &str) -> Project {
        let files = Self::files(shape, values, maps);
        self.engine.open(&files).unwrap();
        Project::open(&files).unwrap().0
    }

    /// Its middle from 4 metres away.
    fn draw(&mut self, shape: &str, values: &str, maps: &str, side: u32) -> Picture {
        self.draw_files(&Self::files(shape, values, maps), side)
    }

    fn draw_files(&mut self, files: &Files, side: u32) -> Picture {
        self.engine.open(files).unwrap();
        let project = Project::open(files).unwrap().0;
        let view = Through::View(kino_engine::view(r#"{"p":[0,0,4]}"#).unwrap());
        let scene = *project.scenes.keys().next().unwrap();
        let picture = self
            .engine
            .picture_of_scene(scene, view, Default::default(), side, side);
        pollster::block_on(picture).unwrap().0
    }

    fn ask(&mut self, project: &Project, what: &str) -> String {
        let wall = project.entities.values().find(|one| one.name == "Wall");
        let id = wall.unwrap().id;
        self.engine.ask(&format!(
            r#"{{"name":"{what}","args":{{"entity":"{id}"}}}}"#
        ))
    }
}

/// The color where a point of the space is seen.
fn seen(picture: &Picture, [x, y, z]: [f64; 3]) -> [u8; 3] {
    let [across, up] = Camera::default().scale(1.0);
    let side = f64::from(picture.width);
    let to = |x: f64| ((1.0 + x / (4.0 - z)) / 2.0 * side) as usize;
    at(picture, to(across * x), to(-up * y))
}

/// The same where a point of a picture on the front of the box is.
fn on_box(picture: &Picture, [u, v]: [f64; 2]) -> [u8; 3] {
    seen(picture, [2.0 * u - 1.0, 1.0 - 2.0 * v, 0.25])
}

/// The middle of the point on screen that shows this place on the front of the box.
fn middle(side: u32, place: [f64; 2]) -> [f64; 2] {
    let (scale, side) = (Camera::default().scale(1.0), f64::from(side));
    [0, 1].map(|i| {
        let far = scale[i] / 3.75;
        let point = ((1.0 + (2.0 * place[i] - 1.0) * far) / 2.0 * side).floor() + 0.5;
        ((point / side * 2.0 - 1.0) / far + 1.0) / 2.0
    })
}

fn map(asset: &str, more: &str) -> String {
    format!(r#"{{"asset":"{asset}"{more}}}"#)
}

fn bytes(color: [f64; 3]) -> [u8; 3] {
    color.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Every color of the chart in a file with these primaries looks as it does on paper.
#[test]
fn a_picture_looks_the_same_whatever_its_color_space_is() {
    let Some(mut shown) = Shown::new("map-colors") else {
        return;
    };
    let both = [(Space::Srgb, 1), (Space::P3, 12)].map(|(space, primaries)| {
        let color = |x: u32, y: u32| {
            let [_, r, g, b] = CHART[(x / 16 + 6 * (y / 16)) as usize].to_be_bytes();
            let light = Space::Srgb.to_acescg([r, g, b].map(|x| f64::from(x) / 255.0));
            let [r, g, b] = bytes(space.from_acescg(light));
            [r, g, b, 255]
        };
        let asset = add(&shown.folder, &said(&png(96, 64, color), primaries));
        let on = format!(r#""emission_color":{}"#, map(&asset, ""));
        let picture = shown.draw(BOX, WHITE, &on, 384);
        let place = |i: usize| {
            [
                (i % 6) as f64 / 6.0 + 1.0 / 12.0,
                (i / 6) as f64 / 4.0 + 0.125,
            ]
        };
        [(); 24].map({
            let mut i = 0;
            move |()| {
                i += 1;
                on_box(&picture, place(i - 1))
            }
        })
    });
    for (i, color) in CHART.into_iter().enumerate() {
        let [_, r, g, b] = color.to_be_bytes();
        let [srgb, p3] = both.map(|all| lab(all[i]));
        for (is, wanted) in [(srgb, lab([r, g, b])), (p3, lab([r, g, b])), (srgb, p3)] {
            assert!(difference(is, wanted) < 0.5, "{color:x} {both:?}");
        }
    }
}

/// What a file says about colors means nothing where a number is wanted, unless somebody says so.
#[test]
fn numbers_are_no_colors() {
    let Some(mut shown) = Shown::new("map-numbers") else {
        return;
    };
    for (i, primaries) in [1, 12, 1, 12, 1, 12, 1, 12, 1, 12].into_iter().enumerate() {
        let file = said(
            &png(2, 2, |x, y| [(x * 40 + y) as u8, i as u8, 3, 255]),
            primaries,
        );
        let asset = add(&shown.folder, &file);
        let maps = |space| format!(r#""specular_roughness":{}"#, map(&asset, space));
        let project = shown.open(BOX, "", &maps(""));
        let said = shown.ask(&project, "material.values");
        assert!(said.contains(r#""uses":"data","guessed":false"#), "{said}");
        if i == 0 {
            let project = shown.open(BOX, "", &maps(r#","space":"srgb""#));
            let said = shown.ask(&project, "material.values");
            assert!(said.contains(r#""uses":"srgb","guessed":false"#), "{said}");
            let normal = format!(r#""geometry_normal":{}"#, map(&asset, ""));
            let project = shown.open(BOX, "", &normal);
            let said = shown.ask(&project, "material.values");
            assert!(said.contains(r#""uses":"data","guessed":false"#), "{said}");
        }
    }
}

/// The upper half of the box is not there, neither in front nor behind. A picture that says it
/// with red is believed as well.
#[test]
fn a_picture_cuts_out() {
    let Some(mut shown) = Shown::new("map-cut") else {
        return;
    };
    let clear = png(64, 64, |_, y| [255, 0, 0, if y < 32 { 0 } else { 255 }]);
    let red = png(64, 64, |_, y| [if y < 32 { 0 } else { 255 }, 9, 9, 255]);
    let [clear, red] = [clear, red].map(|png| add(&shown.folder, &png));
    let maps = [map(&clear, ""), map(&red, r#","channel":"r""#)];
    let mut whole = None;
    for map in maps {
        let maps = format!(r#""geometry_opacity":{map}"#);
        let picture = shown.draw(BOX, WHITE, &maps, 256);
        let whole = whole.get_or_insert_with(|| shown.draw(BOX, WHITE, "", 256));
        let sides = [[0.5, 0.75], [0.5, 0.25]].map(|place| on_box(&picture, place));
        assert!(sides[0][1] > 200 && sides[1][1] < 200, "{sides:?}");
        assert_eq!(on_box(whole, [0.5, 0.25]), sides[0]);
    }
}

#[test]
fn black_and_white_far_away_is_half_the_light() {
    let Some(mut shown) = Shown::new("map-half") else {
        return;
    };
    for (width, height) in [(1024, 1024), (1023, 517)] {
        let square = |x, y| [[0, 0, 0, 255], [255; 4]][((x + y) % 2) as usize];
        let asset = add(&shown.folder, &png(width, height, square));
        for space in ["", r#","space":"data""#] {
            let on = format!(r#""emission_color":{}"#, map(&asset, space));
            let picture = shown.draw(BOX, WHITE, &on, 24);
            // Half the light is 188 on a screen, and 1 more or less there is 1/117 of it.
            assert!(
                near(at(&picture, 12, 12), [188; 3]),
                "{:?}",
                at(&picture, 12, 12)
            );
        }
    }
}

/// What the file says at a place, with each corner of another color.
fn corners([u, v]: [f64; 2]) -> [f64; 4] {
    [u, v, (1.0 - u) * v, 0.5 + 0.5 * u * v]
}

#[test]
fn a_picture_is_put_where_it_was_said() {
    let Some(mut shown) = Shown::new("map-places") else {
        return;
    };
    let side = 128.0;
    let color = |x: u32, y: u32| {
        corners([x, y].map(|x| (f64::from(x) + 0.5) / side)).map(|x| (x * 255.0).round() as u8)
    };
    let asset = add(&shown.folder, &png(128, 128, color));
    let solid = |x, y| [color(x, y)[0], color(x, y)[1], color(x, y)[2], 255];
    let solid = add(&shown.folder, &png(128, 128, solid));
    let ways = [
        ("", [0.0; 2], [1.0; 2], 0.0, "repeat"),
        (
            r#","move":[0.2,-0.1],"size":[0.6,0.5]"#,
            [0.2, -0.1],
            [0.6, 0.5],
            0.0,
            "repeat",
        ),
        (
            r#","size":[0.4,-0.5],"repeat":"mirror""#,
            [0.0; 2],
            [0.4, -0.5],
            0.0,
            "mirror",
        ),
        (
            r#","turn":90,"move":[0.1,0],"size":[0.5,0.7],"repeat":"edge""#,
            [0.1, 0.0],
            [0.5, 0.7],
            90.0,
            "edge",
        ),
    ];
    for (more, [x, y], [w, h], turn, repeat) in ways {
        let on = format!(
            r#""emission_color":{}"#,
            map(&solid, &format!(r#"{more},"space":"linear""#))
        );
        let picture = shown.draw(BOX, WHITE, &on, 384);
        for i in 0..20 {
            let [u, v] = [
                0.07 + 0.045 * f64::from(i),
                0.93 - 0.0437 * f64::from((7 * i) % 20),
            ];
            let [u, v] = middle(384, [u, v]);
            let [p, q] = [u - 0.5 - x, v - 0.5 - y];
            // Turned to the left, where down is positive.
            let (p, q) = if turn == 0.0 { (p, q) } else { (-q, p) };
            let place = [p / w + 0.5, q / h + 0.5].map(|x| match repeat {
                "edge" => x.clamp(0.5 / side, 1.0 - 0.5 / side),
                "mirror" => 1.0 - (x.rem_euclid(2.0) - 1.0).abs(),
                _ => x.rem_euclid(1.0),
            });
            // Where the picture begins again, both ends are mixed.
            if repeat == "repeat" && place.iter().any(|x| (x - 0.5).abs() > 0.48) {
                continue;
            }
            let [r, g, b, _] = corners(place);
            let wanted = Space::Srgb.from_acescg(Space::Linear.to_acescg([r, g, b]));
            let is = on_box(&picture, [u, v]);
            let light = is.map(|x| f64::from(x) / 255.0);
            let light = Space::Linear.from_acescg(Space::Srgb.to_acescg(light));
            // Where it is dark, one step of the picture is up to 13 on a screen.
            let fits = (0..3).all(|i| {
                is[i].abs_diff(bytes(wanted)[i]) <= 2
                    || (light[i] - [r, g, b][i]).abs() <= 1.0 / 255.0
            });
            assert!(fits, "{more} {u} {v}: {is:?}, not {:?}", bytes(wanted));
        }
    }
    for (i, channel) in ["r", "g", "b", "a"].into_iter().enumerate() {
        let on = format!(
            r#""emission_color":{}"#,
            map(&asset, &format!(r#","space":"data","channel":"{channel}""#))
        );
        let picture = shown.draw(BOX, WHITE, &on, 384);
        let grey = bytes(Space::Srgb.from_acescg([corners([0.7, 0.6])[i]; 3]));
        let is = on_box(&picture, [0.7, 0.6]);
        assert!(
            is.iter().zip(grey).all(|(a, b)| a.abs_diff(b) <= 2),
            "{channel} {is:?} {grey:?}"
        );
    }
}

#[test]
fn bumps_have_a_top_and_a_bottom() {
    let Some(mut shown) = Shown::new("map-normals") else {
        return;
    };
    // Up, down and to the right, half as much as forwards.
    let [up, down, right] = [[0, 1], [0, -1], [1, 0]].map(|[x, y]: [i32; 2]| {
        let byte = |x: f64| ((x * 0.5 + 0.5) * 255.0).round() as u8;
        let [x, y] = [x, y].map(|x| byte(0.447 * f64::from(x)));
        add(&shown.folder, &png(8, 8, |_, _| [x, y, byte(0.894), 255]))
    });
    let mut draw = |shape: &str, asset: &str, more: &str| {
        let on = format!(r#""geometry_normal":{}"#, map(asset, more));
        let picture = shown.draw(shape, r#""specular_weight":0"#, &on, 96);
        on_box(&picture, [0.4, 0.6])[1]
    };
    let bright = draw(BOX, &up, "");
    // The sun stands high in front of it.
    assert!(bright > draw(BOX, &down, "") + 20);
    for (asset, more) in [
        (&down, r#","green":"down""#),
        (&right, r#","turn":90"#),
        (&down, r#","size":[1,-1]"#),
        (&up, r#","lay":"sides""#),
        (&right, r#","turn":90,"lay":"sides""#),
        (&down, r#","repeat":"mirror","move":[0,1]"#),
    ] {
        let is = draw(BOX, asset, more);
        assert!(is.abs_diff(bright) <= 1, "{more}: {is}, not {bright}");
    }
}

/// Bumps that are too small to be seen are as rough as they spread.
#[test]
fn bumps_far_away_are_rough() {
    let Some(mut shown) = Shown::new("map-rough") else {
        return;
    };
    // 45° to the left and to the right, in turn.
    let bump = |x, _| [[218, 128, 218, 255], [37, 128, 218, 255]][(x % 2) as usize];
    let asset = add(&shown.folder, &png(256, 256, bump));
    let on = format!(r#""geometry_normal":{}"#, map(&asset, ""));
    let metal = |rough: f64| format!(r#""base_metalness":1,"specular_roughness":{rough}"#);
    for rough in [0.1_f64, 0.5, 0.9] {
        // Two ways of length 1 that are 90° apart have a middle that is so long.
        let long = 0.5_f64.sqrt();
        let spread = 2.0 * (1.0 - long) / long;
        let wanted = (rough.powi(4) + spread).min(1.0).sqrt().sqrt();
        let far = shown.draw(BOX, &metal(rough), &on, 24);
        let same = shown.draw(BOX, &metal(wanted), "", 24);
        let other = shown.draw(BOX, &metal(rough), "", 24);
        let (mut most, mut apart) = (0, 0);
        for (u, v) in (1..10).flat_map(|u| (1..10).map(move |v| (u, v))) {
            let place = [f64::from(u) / 10.0, f64::from(v) / 10.0];
            let [is, same, other] = [&far, &same, &other].map(|one| on_box(one, place));
            for i in 0..3 {
                most = most.max(is[i].abs_diff(same[i]));
                apart = apart.max(is[i].abs_diff(other[i]));
            }
        }
        assert!(most <= 1, "{rough}: {most}");
        assert!(rough > 0.8 || apart > 5, "{rough}: {apart}");
    }
}

#[test]
fn from_three_sides_it_is_measured_in_metres() {
    let Some(mut shown) = Shown::new("map-sides") else {
        return;
    };
    let color = |x: u32, y: u32| [x as u8 * 2, y as u8 * 2, 90, 255];
    let asset = add(&shown.folder, &png(128, 128, color));
    let on = |more: &str| {
        format!(
            r#""emission_color":{}"#,
            map(&asset, &format!(r#","space":"linear"{more}"#))
        )
    };
    let cube = r#""box","params":{"size":[1,1,1]}"#;
    let flat = shown.draw(cube, WHITE, &on(""), 256);
    let sides = shown.draw(cube, WHITE, &on(r#","lay":"sides","move":[0.5,0.5]"#), 256);
    // Only what is in front is large enough to compare.
    for place in [[0.0, 0.0, 0.5], [0.3, 0.2, 0.5], [-0.4, 0.1, 0.5]] {
        let [a, b] = [&flat, &sides].map(|picture| seen(picture, place));
        assert!(
            a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2),
            "{a:?} {b:?}"
        );
    }
    // Halfway between two sides it is half of each.
    let ball = shown.draw(
        r#""ball","params":{"radius":1}"#,
        WHITE,
        &on(r#","lay":"sides""#),
        256,
    );
    let half = 0.5_f64.sqrt();
    let is = seen(&ball, [half, 0.0, half]);
    let light = [half, 1.0 - half].map(|x| x * 127.5 / 127.5);
    let red = f64::midpoint(light[0], light[1]);
    let wanted = Space::Srgb.from_acescg(Space::Linear.to_acescg([red, 0.0, 90.0 / 255.0]));
    assert!(is[0].abs_diff(bytes(wanted)[0]) <= 6, "{is:?} {wanted:?}");
}

#[test]
fn a_picture_that_cannot_be_used_is_squares_and_says_why() {
    let Some(mut shown) = Shown::new("map-wrong") else {
        return;
    };
    // Only its beginning is good.
    let half = &png(4, 4, |x, _| [x as u8 * 60, 9, 9, 255])[..60];
    let broken = sum(half);
    let path = format!("assets/{}/{broken}.png", &broken[..2]);
    shown.folder.put_asset(&path, half).unwrap();
    let nowhere = "0".repeat(64);
    let plain = shown.draw(BOX, r#""specular_roughness":0.6"#, "", 64);
    for asset in [&broken, &nowhere] {
        let on = format!(r#""emission_color":{}"#, map(asset, ""));
        let picture = shown.draw(BOX, WHITE, &on, 64);
        let greys = [0.2, 0.4].map(|x| bytes(Space::Srgb.from_acescg([x; 3])));
        for (x, y) in (20..44).flat_map(|y| (20..44).map(move |x| (x, y))) {
            let is = at(&picture, x, y);
            assert!(greys.iter().any(|grey| near(is, *grey)), "{is:?}");
        }
        let on = format!(r#""specular_roughness":{}"#, map(asset, ""));
        let same = shown.draw(BOX, r#""specular_roughness":0.6"#, &on, 64);
        assert_eq!(different_points(&same, &plain), 0);
        let project = shown.open(BOX, "", &on);
        let said = shown.ask(&project, "material.values");
        assert!(said.contains(r#""state":"wrong","why":""#), "{said}");
        assert!(
            shown
                .ask(&project, "material.notDrawn")
                .contains("badPicture")
        );
        assert_eq!(shown.engine.bad_pictures().len(), 1);
    }
}

#[test]
fn a_file_that_is_not_what_it_was_is_told_and_not_drawn() {
    let Some(mut shown) = Shown::new("map-changed") else {
        return;
    };
    let one = |color| png(4, 4, |_, _| color);
    let (red, blue) = (one([255, 0, 0, 255]), one([0, 0, 255, 255]));
    let asset = add(&shown.folder, &red);
    let path = |ending: &str| format!("assets/{}/{asset}.{ending}", &asset[..2]);
    let mut spoiled = red.clone();
    *spoiled.last_mut().unwrap() ^= 1;
    // Two values say it, in two ways.
    let on = [r#","way":1"#, r#","way":1,"space":"data""#].map(|more| map(&asset, more));
    let on = format!(r#""emission_color":{},"base_color":{}"#, on[0], on[1]);
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("map-changed");
    let put = |path: &str, bytes: &[u8]| {
        _ = fs::remove_dir_all(root.join(".cache"));
        // What an older version made of it is not used.
        let old = format!(".cache/pictures/{asset}-file-1");
        fs::create_dir_all(root.join(".cache/pictures")).unwrap();
        fs::write(
            root.join(old),
            "kino-picture/2 1 1 curved8 srgb said\n\0\0\0\0",
        )
        .unwrap();
        fs::write(root.join(path), bytes).unwrap();
    };
    let question = r#"{"name":"project.problems"}"#;
    let none = "{\"problems\":[]}\n";
    let not_what_it_was = |engine: &Engine| {
        let bad: Vec<_> = engine.bad_pictures().into_iter().collect();
        bad.len() == 1 && bad[0].1.contains("is not what it was")
    };
    for wrong in [&blue, &spoiled] {
        put(&path("png"), wrong);
        let picture = shown.draw(BOX, WHITE, &on, 64);
        assert!(!near(at(&picture, 32, 32), [255, 0, 0]));
        assert!(not_what_it_was(&shown.engine));
        let said = shown.engine.ask(question);
        let way = r#""path":["materials","main","maps","base_color"]"#;
        let begins = said.starts_with(r#"{"problems":[{"rule":"V-09","of":"en_"#);
        assert!(begins && said.contains(way), "{said}");
        let file = path("png");
        let end = format!(r#""with":[],"file":"{file}","line":1,"stops":false}}]}}"#);
        assert!(said.trim_end().ends_with(&end), "{said}");
        // It is about the project that is open.
        shown.open(BOX, "", "");
        assert_eq!(shown.engine.ask(question), none);
    }
    // The right one can lie beside it, or come back.
    for ending in ["jpg", "png"] {
        put(&path(ending), &red);
        let picture = shown.draw(BOX, WHITE, &on, 64);
        assert!(near(at(&picture, 32, 32), [255, 0, 0]));
        assert_eq!(shown.engine.ask(question), none);
        assert_eq!(shown.engine.bad_pictures().len(), 0);
    }
}

/// A photo of a phone, and the same points in a file that does not say how they have to be turned.
fn photo(n: u32) -> [Vec<u8>; 2] {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pictures/turned");
    let photo = fs::read(folder.join(format!("jpeg-{n}.jpg"))).unwrap();
    let at = photo.windows(6).position(|is| is == b"Exif\0\0").unwrap();
    let long = usize::from(u16::from_be_bytes([photo[at - 2], photo[at - 1]]));
    let plain = [&photo[..at - 4], &photo[at - 2 + long..]].concat();
    [photo, plain]
}

/// A film from before photos stood upright by themselves is what it was.
#[test]
fn what_was_turned_by_hand_is_not_turned_again() {
    let Some(mut shown) = Shown::new("map-by-hand") else {
        return;
    };
    for (n, more) in [(6, r#","turn":-90"#), (2, r#","size":[-1,1]"#)] {
        let [photo, plain] = photo(n).map(|file| add(&shown.folder, &file));
        let files = |asset, way| {
            let on = map(asset, &format!(r#"{more},"way":{way}"#));
            Shown::files(BOX, WHITE, &format!(r#""emission_color":{on}"#))
        };
        let before = shown.draw_files(&files(&plain, 1), 256);
        let twice = shown.draw_files(&files(&photo, 2), 256);
        assert!(different_points(&before, &twice) > 1000);

        let mut old = files(&photo, 1);
        for (path, is) in &mut old {
            let mut text = String::from_utf8(std::mem::take(is)).unwrap();
            assert!(!text.contains("\"way\""));
            if path.starts_with("entities/") {
                text = without_parts(&text.replace("\"entity/11\"", "\"entity/1\""));
            }
            *is = text.into_bytes();
        }
        let is = shown.draw_files(&old, 256);
        assert_eq!(different_points(&before, &is), 0, "{n}");
        assert_eq!(shown.engine.bad_pictures(), Default::default());

        // Changed, saved and opened again. The same file is put there once more, as when it was
        // lost.
        let project = Project::open(&old).unwrap().0;
        assert_eq!(project.formats.raised.len(), 2);
        let wall = project.entities.values().find(|one| one.name == "Wall");
        let wall = wall.unwrap().id;
        let same = format!(r#"{{"asset":"{photo}","name":"found.jpg"}}"#);
        let lines = format!(
            r#"
entity.rename {{"entity":"{wall}","name":"Wall 2"}}
entity.setMaterial {{"entity":"{wall}","maps":{{"emission_color":{same}}}}}
"#
        );
        let saved = run_file(&old, &lines).unwrap().files;
        let text = String::from_utf8_lossy(&saved[&format!("entities/{wall}.json")]).into_owned();
        assert!(text.contains("entity/11") && text.contains("found.jpg") && !text.contains("way"));
        let is = shown.draw_files(&saved, 256);
        assert_eq!(different_points(&before, &is), 0, "{n}");
    }
}

/// The format before said with which formulas a set was made, and nothing about its pictures.
#[test]
fn a_photo_in_an_older_set_is_not_turned_again() {
    let Some(mut shown) = Shown::new("map-in-set") else {
        return;
    };
    let photo = add(&shown.folder, &photo(6)[0]);
    let on = map(&photo, r#","turn":-90,"way":1"#);
    let from = Shown::files(BOX, WHITE, &format!(r#""emission_color":{on}"#));
    let before = shown.draw_files(&from, 256);
    let set = set_of(&from, "Scene 1").unwrap().text;
    assert!(set.contains("\"set/31\"") && set.contains("\"calc\"") && !set.contains("\"way\""));
    let set = without_parts(&set.replace("\"set/31\"", "\"set/3\"")).replace('\n', " ");
    let lines = format!(
        r#"
set = scene.create {{"name":"Scene 1"}}
film = film.create {{"name":"Film"}}
film.setGrade {{"film":"$film","transform":"plain"}}
scene.applySet {{"scene":"$set","set":{set}}}
"#
    );
    let to = run_file(&Files::new(), &lines).unwrap().files;
    let is = shown.draw_files(&to, 256);
    assert_eq!(different_points(&before, &is), 0);
    assert_eq!(shown.engine.bad_pictures(), Default::default());
}

#[test]
fn a_new_photo_stands_upright() {
    let Some(mut shown) = Shown::new("map-upright") else {
        return;
    };
    for n in 1..=8 {
        let said = picture_file("a", &photo(n)[0]).unwrap().1;
        assert!(said.contains(r#""width":48,"height":37,"#), "{n}: {said}");
    }
    let photo = add(&shown.folder, &photo(6)[0]);
    let side = 384;
    let [by_itself, by_hand] = ["", r#","way":1,"turn":-90"#].map(|more| {
        let on = format!(r#""emission_color":{}"#, map(&photo, more));
        shown.draw(BOX, WHITE, &on, side as u32)
    });
    let project = shown.open(
        BOX,
        WHITE,
        &format!(r#""emission_color":{}"#, map(&photo, "")),
    );
    let said = shown.ask(&project, "material.values");
    assert!(said.contains(r#""width":48,"height":37"#), "{said}");
    // The box is seen this far to each side of the middle, and what is at its edge is mixed.
    let half = Camera::default()
        .scale(1.0)
        .map(|x| x / 3.75 * f64::from(side) / 2.0);
    let edge = |x: i32, half: f64| {
        ((f64::from(x) + 0.5 - f64::from(side) / 2.0).abs() - half).abs() <= 2.0
    };
    let mut most = 0;
    for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
        if !edge(x, half[0]) && !edge(y, half[1]) {
            let [a, b] = [&by_itself, &by_hand].map(|picture| at(picture, x as usize, y as usize));
            most = most.max((0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap());
        }
    }
    assert!(most <= 3, "{most}");
    // The scene has red at its top left and blue at its bottom left.
    let [top, below] = [[0.04, 0.04], [0.04, 0.96]].map(|place| on_box(&by_itself, place));
    assert!(top[0] > 200 && below[2] > 200, "{top:?} {below:?}");
}

/// The project is the same before and after its file comes, and the small pictures are not.
#[test]
fn a_small_picture_is_drawn_again_when_its_file_comes() {
    let Some(mut shown) = Shown::new("map-small") else {
        return;
    };
    let red = png(4, 4, |_, _| [255, 0, 0, 255]);
    let asset = sum(&red);
    let on = format!(r#""emission_color":{}"#, map(&asset, ""));
    let project = shown.open(BOX, WHITE, &on);
    let wall = project.entities.values().find(|one| one.name == "Wall");
    let small = Small::Entity(wall.unwrap().id);
    let draw = |shown: &mut Shown, known| {
        pollster::block_on(shown.engine.small_picture(small, known)).unwrap()
    };
    let (squares, first) = draw(&mut shown, None).unwrap();
    assert!(draw(&mut shown, Some(squares)).is_none());
    add(&shown.folder, &red);
    shown.engine.picture_came(&asset);
    let (print, now) = draw(&mut shown, Some(squares)).unwrap();
    let [before, after] = [&first, &now].map(|small| at(small, 80, 80));
    assert!(
        before[0] == before[1] && after[0] > 200 && after[1] < 60,
        "{before:?} {after:?}"
    );
    assert!(draw(&mut shown, Some(print)).is_none());
}

/// Whoever brings files looks for one and finds nothing, and says so only after the file came.
#[test]
fn a_file_that_comes_while_it_is_looked_for_is_asked_for_again() {
    let Some(engine) = engine() else { return };
    let folder = folder("map-late").1;
    let mut shown = Shown { engine, folder };
    let asset = "a".repeat(64);
    let on = format!(r#""emission_color":{}"#, map(&asset, ""));
    let mut asked = |came: bool| {
        shown.draw(BOX, "", &on, 8);
        let wanted = shown.engine.take_wanted();
        let key = wanted
            .split(r#""key":""#)
            .nth(1)
            .and_then(|key| u64::from_str_radix(key.split('"').next()?, 16).ok());
        let key = PictureKey(key.unwrap_or_else(|| panic!("nothing is wanted: {wanted}")));
        if came {
            shown.engine.picture_came(&asset);
        }
        let missing = Err("its file is missing".to_owned());
        shown.engine.picture_ends(key, missing);
        shown.engine.bad_pictures().len()
    };
    assert_eq!(asked(true), 0);
    assert_eq!(asked(false), 1);
}

#[test]
fn one_file_is_asked_for_once_and_nine_are_too_many() {
    let Some(engine) = engine() else { return };
    let folder = folder("map-many").1;
    // Nobody reads any, so it says which ones it needs.
    let mut shown = Shown { engine, folder };
    let one = "a".repeat(64);
    let names = [
        "base_diffuse_roughness",
        "specular_roughness",
        "base_metalness",
    ];
    let maps: Vec<_> = names
        .iter()
        .zip(["r", "g", "b"])
        .map(|(name, channel)| {
            format!(
                r#""{name}":{}"#,
                map(&one, &format!(r#","channel":"{channel}""#))
            )
        })
        .collect();
    shown.draw(BOX, "", &maps.join(","), 8);
    assert_eq!(shown.engine.take_wanted().matches("\"key\"").count(), 1);
    assert_eq!(shown.engine.take_wanted(), "[]\n");

    let drawn = kino_engine::OPENPBR
        .iter()
        .filter(|one| one.takes_picture());
    let names: Vec<_> = drawn.map(|one| one.name).collect();
    assert_eq!(names.len(), 15);
    let maps = (0..9).map(|i| format!(r#""{}":{}"#, names[i], map(&format!("{i}").repeat(64), "")));
    let project = shown.open(BOX, "", &maps.collect::<Vec<_>>().join(","));
    let said = shown.ask(&project, "material.notDrawn");
    let ninth = format!(r#""name":"maps.{}","why":"tooMany"}}"#, names[8]);
    assert!(
        said.contains(&ninth) && said.matches("maps.").count() == 1,
        "{said}"
    );
    // Whoever looks for what is wrong finds it too.
    let said = shown.engine.ask(r#"{"name":"project.problems"}"#);
    let says = format!("of {}: it is not used, because", names[8]);
    let way = format!(r#""path":["materials","main","maps","{}"]"#, names[8]);
    assert!(said.contains(&says) && said.contains(&way), "{said}");
    assert_eq!(said.matches("\"rule\"").count(), 1, "{said}");
}

#[test]
fn wood_and_bricks_look_right() {
    let Some(mut engine) = engine() else { return };
    let (_, folder) = folder("map-patterns");
    let patterns = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pictures");
    for file in fs::read_dir(patterns).unwrap() {
        let path = file.unwrap().path();
        if path.is_file() {
            add(&folder, &fs::read(path).unwrap());
        }
    }
    engine.read_pictures_from(folder);
    let text = include_str!("../../../../tests/commands/pictures.txt");
    let files = run_file(&Files::new(), text).unwrap().files;
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let frames = kino_engine::FilmFrames::of(&project, *project.films.keys().next().unwrap());
    let picture = engine.picture_of_film(&frames.unwrap(), 0, None, 960, 540);
    let picture = pollster::block_on(picture).unwrap().unwrap().0;
    assert_eq!(engine.bad_pictures(), Default::default());
    compare_filtered("pictures", &picture, 100, &engine.card_name());
}
