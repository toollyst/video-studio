//! From the numbers of a color to those of a picture.

use kino_engine::{
    Behind, Engine, Files, FilmFrames, FilmId, Finish, Light, MeshKey, Moment, PaintKey, Picture,
    Place, Project, Thing, Transform, ball, new_project, run_file,
};
use kino_math::color::{REC709, Space, through, to_xyz};
use kino_math::{atan2, cos, dot, pow, sin, unit};

use crate::pictures::engine;
use crate::projects::two_shots;
use crate::scenes::draw_frame;

const FILM: &str = "films/fi_01kdvdna01e008000000000001/film.json";

pub fn at(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
    let i = 4 * (y * picture.width as usize + x);
    [picture.rgba[i], picture.rgba[i + 1], picture.rgba[i + 2]]
}

pub fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)
}

/// How different two colors in Lab look, by the formula CIEDE2000 (CIE 142-2001).
pub fn difference([l1, a1, b1]: [f64; 3], [l2, a2, b2]: [f64; 3]) -> f64 {
    let seventh = |c: f64| (pow(c, 7.0) / (pow(c, 7.0) + pow(25.0, 7.0))).sqrt();
    let mean = f64::midpoint(a1.hypot(b1), a2.hypot(b2));
    let more = 1.0 + 0.5 * (1.0 - seventh(mean));
    let polar = |a: f64, b: f64| {
        let hue = atan2(b, a * more).to_degrees();
        ((a * more).hypot(b), hue.rem_euclid(360.0))
    };
    let ((c1, h1), (c2, h2)) = (polar(a1, b1), polar(a2, b2));
    let grey = c1 * c2 == 0.0;
    let turn = match h2 - h1 {
        _ if grey => 0.0,
        turn if turn > 180.0 => turn - 360.0,
        turn if turn < -180.0 => turn + 360.0,
        turn => turn,
    };
    let hue = match h1 + h2 {
        both if grey => both,
        both if (h1 - h2).abs() <= 180.0 => both / 2.0,
        both if both < 360.0 => (both + 360.0) / 2.0,
        both => (both - 360.0) / 2.0,
    };
    let (l, c) = (f64::midpoint(l1, l2), f64::midpoint(c1, c2));
    let (cosd, sind) = (|x: f64| cos(x.to_radians()), |x: f64| sin(x.to_radians()));
    let t = 1.0 - 0.17 * cosd(hue - 30.0) + 0.24 * cosd(2.0 * hue) + 0.32 * cosd(3.0 * hue + 6.0)
        - 0.20 * cosd(4.0 * hue - 63.0);
    let middle = (l - 50.0) * (l - 50.0);
    let light = (l2 - l1) / (1.0 + 0.015 * middle / (20.0 + middle).sqrt());
    let chroma = (c2 - c1) / (1.0 + 0.045 * c);
    let hues = 2.0 * (c1 * c2).sqrt() * sind(turn / 2.0) / (1.0 + 0.015 * c * t);
    let bent = 30.0 * pow(std::f64::consts::E, -pow((hue - 275.0) / 25.0, 2.0));
    let blue = -2.0 * seventh(c) * sind(2.0 * bent);
    (light * light + chroma * chroma + hues * hues + blue * chroma * hues).sqrt()
}

pub fn lab(color: [u8; 3]) -> [f64; 3] {
    let light = Space::Srgb.to_acescg(color.map(|x| f64::from(x) / 255.0));
    let to = to_xyz(REC709);
    let (is, white) = (
        through(&to, Space::Linear.from_acescg(light)),
        through(&to, [1.0; 3]),
    );
    let [x, y, z] = [0, 1, 2].map(|i| match is[i] / white[i] {
        t if t > 216.0 / 24389.0 => pow(t, 1.0 / 3.0),
        t => (24389.0 / 27.0 * t + 16.0) / 116.0,
    });
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// The 24 colors of a common test chart, as its maker gives them for sRGB.
pub const CHART: [u32; 24] = [
    0x735244, 0xc29682, 0x627a9d, 0x576c43, 0x8580b1, 0x67bdaa, 0xd67e2c, 0x505ba6, 0xc15a63,
    0x5e3c6c, 0x9dbc40, 0xe0a32e, 0x383d96, 0x469449, 0xaf363c, 0xe7c71f, 0xbb5695, 0x0885a1,
    0xf3f3f3, 0xc8c8c8, 0xa0a0a0, 0x7a7a7a, 0x555555, 0x343434,
];

#[test]
fn colors_come_back_as_they_were() {
    let table = include_str!("../../../../tests/colors/ciede2000.txt").lines();
    let table: Vec<Vec<f64>> = table
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split(' ').map(|x| x.parse().unwrap()).collect())
        .collect();
    assert_eq!(table.len(), 34);
    for row in table {
        let is = difference([row[0], row[1], row[2]], [row[3], row[4], row[5]]);
        assert!((is - row[6]).abs() <= 1e-4, "{is} {row:?}");
    }
    let Some(mut engine) = engine() else { return };
    for color in CHART {
        let [_, r, g, b] = color.to_be_bytes();
        let light = Space::Srgb.to_acescg([r, g, b].map(|x| f64::from(x) / 255.0));
        let moment = Moment {
            background: Behind::Light(light.map(|x| x as f32)),
            ..Moment::default()
        };
        let drawn = pollster::block_on(engine.picture_of(&moment, 1, 1));
        let is = at(&drawn.unwrap().0, 0, 0);
        assert!(
            difference(lab(is), lab([r, g, b])) <= 0.5,
            "{is:?} {color:x}"
        );
    }
}

#[test]
fn a_ball_in_blue_light_has_no_black_holes() {
    let Some(mut engine) = engine() else { return };
    engine.put_mesh(MeshKey(1), &ball(1.0, 128, 64));
    let toward = [0.3, 0.5, 0.8];
    let blue = Space::Srgb.to_acescg([0.0, 0.0, 1.0]);
    let mut moment = Moment {
        things: vec![Thing {
            number: 0,
            mesh: MeshKey(1),
            place: Place {
                at: [0.0, 0.0, -5.0],
                ..Place::default()
            },
            surface: crate::frames::matte([1.0; 3]),
            maps: None,
            paint: PaintKey::default(),
            seen: true,
            shadow: true,
        }],
        lights: vec![Light::Sun {
            toward: toward.map(|x| x as f32),
            // White sends 1 back of this much.
            lux: (std::f64::consts::PI * 1.2 * 32768.0) as f32,
            color: blue.map(|x| 50.0 * x as f32),
            shadows: true,
        }],
        ..Moment::default()
    };
    for transform in [Transform::Plain, Transform::Aces2, Transform::Agx] {
        for compress in [false, true] {
            moment.finish = Finish {
                transform,
                compress,
                ..Finish::default()
            };
            let drawn = pollster::block_on(engine.picture_of(&moment, 160, 90)).unwrap();
            let mut lit = 0;
            for (x, y) in (0..90).flat_map(|y| (0..160).map(move |x| (x, y))) {
                let middle = [(x as f64 + 0.5) / 160.0, (y as f64 + 0.5) / 90.0];
                let ray = moment.camera.ray(middle, 16.0 / 9.0).unwrap().1;
                // Where it meets the ball, which is 5 away.
                let (b, c) = (-5.0 * ray[2], 24.0);
                let inside = b * b - c;
                if inside < 0.01 {
                    continue;
                }
                let far = b - inside.sqrt();
                let normal = [ray[0] * far, ray[1] * far, ray[2] * far + 5.0];
                if dot(normal, unit(toward).unwrap()) > 0.1 {
                    lit += 1;
                    let is = at(&drawn.0, x, y);
                    assert!(is[2] > 2, "{transform:?} {compress} {x} {y} {is:?}");
                }
            }
            assert!(lit > 1000, "{lit}");
        }
    }
}

const SKY: &str = r#""sky":{"kind":"color","color":{"space":"srgb","v":[0.5,0.25,0.75]}}"#;

/// The two shots with something more in one of their files.
fn with(path: &str, more: &str) -> Files {
    let mut files = two_shots();
    let file = files.get_mut(path).unwrap();
    let text = String::from_utf8(file.clone()).unwrap();
    *file = text.replacen('{', &format!("{{{more},"), 1).into_bytes();
    // As this version writes it.
    Project::open(&files).unwrap().0.to_files()
}

fn frame(engine: &mut Engine, files: &Files, n: i64) -> Picture {
    engine.open(files).unwrap();
    let film = FilmId::parse(&FILM[6..35]).unwrap();
    draw_frame(engine, files, film, n).0.unwrap()
}

#[test]
fn a_film_without_a_transform_looks_as_it_always_did() {
    let Some(mut engine) = engine() else { return };
    let scene = "scenes/sc_01kdvdna02e008000000000002/scene.json";
    let points = [
        (10, 10),
        (900, 40),
        (100, 400),
        (480, 500),
        (400, 400),
        (600, 380),
        (640, 300),
        (600, 310),
    ];
    // Points of the pictures that were made before there were transforms, and before anything had
    // reflections.
    let matte = [4, 5, 6].map(|n| {
        format!(
            r#"entity.setMaterial {{"entity":"en_01kdvdna0{n}e00800000000000{n}","values":{{"specular_weight":0}}}}
"#
        )
    });
    let grey = [
        [157, 158, 160],
        [157, 158, 160],
        [145, 146, 147],
        [145, 146, 147],
        [168, 170, 171],
        [109, 111, 113],
    ];
    for (files, sky) in [
        (two_shots(), [137, 170, 203]),
        (with(scene, SKY), [128, 64, 191]),
    ] {
        let files = run_file(&files, &matte.concat()).unwrap().files;
        let picture = frame(&mut engine, &files, 48);
        for ((x, y), was) in points.into_iter().zip([sky, sky].into_iter().chain(grey)) {
            let is = at(&picture, x, y);
            assert!(near(is, was), "{x} {y}: {is:?}, was {was:?}");
        }
    }
}

#[test]
fn a_transform_nobody_knows_is_kept_and_does_nothing() {
    let files = with(FILM, r#""output":{"transform":"x","version":2}"#);
    let (project, remarks) = Project::open(&files).unwrap();
    assert!(project.to_files() == files);
    assert_eq!(
        remarks[0].to_string(),
        format!(
            "{FILM}, line 6: the color transform \"x\" 2 is not known here, colors are shown as they are"
        )
    );
    let Some(mut engine) = engine() else { return };
    assert!(frame(&mut engine, &files, 48) == frame(&mut engine, &two_shots(), 48));

    let film = |kind: &str| {
        let seed = "sd_01kdvdna01e008000000000001";
        let files = new_project(&format!(
            r#"{{"name":"a","kind":"{kind}","seed":"{seed}"}}"#
        ));
        let film = files
            .unwrap()
            .into_iter()
            .find(|(path, _)| path.ends_with("film.json"));
        String::from_utf8(film.unwrap().1)
            .unwrap()
            .replace([' ', '\n'], "")
    };
    assert!(film("3d").contains(r#""output":{"transform":"aces2","version":1}"#));
    assert!(!film("flat").contains("output"));
}

#[test]
fn every_film_has_its_own_colors() {
    let Some(mut engine) = engine() else { return };
    let lines = r#"second = film.create {"name":"Second"}
film.setGrade {"film":"$second","transform":"agx","bright":1}
shot.add {"film":"$second","scene":"sc_01kdvdna02e008000000000002","camera":"CAMERA","length":705600000}"#;
    let project = Project::open(&two_shots()).unwrap().0;
    let own = project.shots.values().next().unwrap().1.camera.unwrap();
    let mut others = project.placements.keys().filter(|id| **id != own);
    let lines = lines.replace("CAMERA", &own.to_string());
    let files = run_file(&two_shots(), &lines).unwrap().files;
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let first = FilmId::parse(&FILM[6..35]).unwrap();
    let other = others.next_back().copied();
    for film in project.films.keys() {
        let frames = FilmFrames::of(&project, *film).unwrap();
        // The same through another camera than that of the shot.
        for camera in [None, other] {
            let drawn = engine.picture_of_film(&frames, 0, camera, 32, 18);
            let (_, is) = pollster::block_on(drawn).unwrap().unwrap();
            let expected = if *film == first {
                (Transform::Plain, 0.0)
            } else {
                (Transform::Agx, 1.0)
            };
            let finish = is.at.moment.finish;
            assert_eq!((finish.transform, finish.bright), expected, "{camera:?}");
        }
    }
    assert_eq!(project.films.len(), 2);
}

#[test]
fn a_color_of_the_screen_never_changes() {
    let Some(mut engine) = engine() else { return };
    let color = &SKY[SKY.find(r#""color":{"#).unwrap()..SKY.len() - 1];
    for transform in ["plain", "aces2", "agx"] {
        let lines = format!(
            r#"scene.setSky {{"scene":"sc_01kdvdna02e008000000000002",{SKY}}}
film.setGrade {{"film":"{}","transform":"{transform}","bright":3,"contrast":2}}"#,
            &FILM[6..35]
        );
        let mut files = run_file(&two_shots(), &lines).unwrap().files;
        assert!(
            near(at(&frame(&mut engine, &files, 48), 10, 10), [128, 64, 191]),
            "{transform}"
        );
        let shots = files
            .get_mut("films/fi_01kdvdna01e008000000000001/shots.jsonl")
            .unwrap();
        let text = String::from_utf8(shots.clone()).unwrap();
        let blank = format!(r#""kind":"blank","content":{{{color}}}"#);
        *shots = text.replace(r#""kind":"live""#, &blank).into_bytes();
        let picture = frame(&mut engine, &files, 48);
        let all = picture.rgba.as_chunks::<4>().0.iter();
        assert!(
            all.into_iter()
                .all(|[r, g, b, _]| near([*r, *g, *b], [128, 64, 191]))
        );
    }
}

#[test]
fn a_color_stays_as_it_was_written() {
    let colors = [
        r#"{"space":"p3","v":[0.123456789,1,0]}"#,
        r#"{"space":"acescg","v":[0.10,1e0,0]}"#,
        r#"{"space":"linear","v":[0.5,0.25,1.0]}"#,
    ];
    for color in colors {
        let nits = color.replace(r#","v""#, r#","nits":250.0,"v""#);
        let lines = format!(
            r#"entity.setMaterial {{"entity":"en_01kdvdna05e008000000000005","values":{{"base_color":{color}}}}}
scene.setSky {{"scene":"sc_01kdvdna02e008000000000002","sky":{{"kind":"color","color":{nits}}}}}"#
        );
        let files = run_file(&two_shots(), &lines).unwrap().files;
        assert!(Project::open(&files).unwrap().0.to_files() == files);
        let all = files.values().map(|bytes| String::from_utf8_lossy(bytes));
        let all: String = all.collect::<String>().replace([' ', '\n'], "");
        assert!(all.contains(color) && all.contains(&nits), "{color}");
    }
}
