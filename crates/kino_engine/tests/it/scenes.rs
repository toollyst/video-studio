//! Scenes of a project, drawn.

use kino_engine::{
    Camera, Engine, EntityId, FLICKS_PER_SECOND, Files, FilmFrames, FilmId, Picture, Place,
    PlacementId, Project, SceneId, Small, Time, frame_of,
};

use kino_commands::run_file;

use crate::pictures::{compare, different_points, engine};
use crate::projects::two_shots;

const SCENE: &str = "sc_01kdvdna02e008000000000002";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const OTHER_CAMERA: &str = "pl_01kdvdna0de00800000000000d";
const FILM: &str = "fi_01kdvdna01e008000000000001";

fn draw(engine: &mut Engine, camera: Option<&str>, halves: i64) -> Picture {
    let scene = SceneId::parse(SCENE).unwrap();
    let camera = camera.map(|id| PlacementId::parse(id).unwrap());
    let time = Time::from_flicks(halves * FLICKS_PER_SECOND / 2);
    let drawn = engine.picture_of_scene(scene, camera, time, 960, 540);
    let (picture, left_out) = pollster::block_on(drawn).unwrap();
    assert_eq!(left_out, []);
    picture
}

#[test]
fn a_scene_is_drawn_as_its_camera_sees_it() {
    let Some(mut engine) = engine() else { return };
    engine.open(&two_shots()).unwrap();
    let picture = draw(&mut engine, Some(CAMERA), 4);
    compare("two-shots", &picture, 100);
    let other = draw(&mut engine, Some(CAMERA), 0);
    assert!(different_points(&picture, &other) > 10_000);

    // Two seconds before, the box was not in the picture yet. So what is different now is the
    // box, and its middle is where the camera says.
    let camera = Camera {
        place: Place {
            at: [0.0, 2.2, 14.0],
            ..Place::default()
        },
        ..Camera::default()
    };
    let [x, y] = camera.point([0.0, 0.7, 2.0], 960.0 / 540.0).unwrap();
    let points = picture.rgba.iter().zip(&other.rgba).enumerate();
    let changed = points.filter(|(_, (a, b))| a != b);
    let at: Vec<_> = changed.map(|(i, _)| [i / 4 % 960, i / 4 / 960]).collect();
    for (side, expected) in [x * 960.0, y * 540.0].into_iter().enumerate() {
        let [first, last] = [
            at.iter().min_by_key(|at| at[side]),
            at.iter().max_by_key(|at| at[side]),
        ]
        .map(|at| at.unwrap()[side] as f64);
        let middle = (first + last) / 2.0;
        assert!((middle - expected).abs() < 10.0, "{middle} {expected}");
    }

    // Nothing throws a shadow in this project, until somebody wants that.
    let on = r#"{"name":"placement.setShow","by":"pe_me","args":{"placements":["pl_01kdvdna0ae00800000000000a"],"shadow":true}}"#;
    let said = engine.run(on);
    assert!(said.contains("\"undo\":true"), "{said}");
    let shaded = draw(&mut engine, Some(CAMERA), 4);
    assert!((1000..50_000).contains(&different_points(&picture, &shaded)));
}

fn frames(files: &Files) -> FilmFrames {
    frames_of(files, FilmId::parse(FILM).unwrap())
}

fn frames_of(files: &Files, film: FilmId) -> FilmFrames {
    let project = Project::open(files).unwrap().0;
    FilmFrames::of(&project, film).unwrap()
}

fn frame(engine: &mut Engine, files: &Files, n: i64) -> (Option<Picture>, String) {
    draw_frame(engine, files, FilmId::parse(FILM).unwrap(), n)
}

/// The frame `n` as a picture, and what is said when it is shown.
pub fn draw_frame(
    engine: &mut Engine,
    files: &Files,
    film: FilmId,
    n: i64,
) -> (Option<Picture>, String) {
    let said = engine.show_film(film, n, None);
    let frames = frames_of(files, film);
    let drawn = engine.picture_of_film(&frames, n, None, 960, 540);
    let drawn = pollster::block_on(drawn).unwrap();
    (drawn.map(|(picture, _)| picture), said)
}

#[test]
fn a_frame_of_a_film_is_its_shot_seen_by_its_camera() {
    let Some(mut engine) = engine() else { return };
    let files = two_shots();
    engine.open(&files).unwrap();
    let (last, said) = frame(&mut engine, &files, 59);
    assert_eq!(
        said.trim_end(),
        r#"{"shot":"sh_01kdvdna0pe00800000000000p","k":59,"t":1734600000,"still":false,"scene":"sc_01kdvdna02e008000000000002","nothing":null,"leftOut":[],"overlays":[],"camera":{"p":[0,2.2,14],"q":[0,0,0,1],"lens":35,"sensor":[36,20.25],"across":null,"brighter":0,"right":[0.5142857142857143,0,0],"up":[0,0.2892857142857143,0],"back":[0,0,1]}}"#
    );
    let (first, said) = frame(&mut engine, &files, 60);
    let begin = r#"{"shot":"sh_01kdvdna0qe00800000000000q","k":0,"t":1764000000,"#;
    assert!(said.starts_with(begin), "{said}");
    assert_eq!(first, Some(draw(&mut engine, Some(OTHER_CAMERA), 5)));
    assert_ne!(first, last);
    for n in [-1, 96] {
        assert_eq!(frame(&mut engine, &files, n), (None, "null\n".into()));
    }
}

#[test]
fn a_shot_without_a_scene_is_one_color() {
    let Some(mut engine) = engine() else { return };
    let grey = [128; 3];
    for (kind, color, nothing) in [
        (
            r#""kind":"blank","content":{"color":{"space":"srgb","v":[0.5,0,0]}}"#,
            [128, 0, 0],
            "null",
        ),
        (r#""kind":"blank""#, [0; 3], "null"),
        (
            r#""kind":"blank","content":{"color":{"space":"?","v":[0.5,0,0]}}"#,
            grey,
            r#""this color cannot be read""#,
        ),
        (r#""kind":"live""#, grey, r#""this shot has no camera""#),
        (
            r#""kind":"panels""#,
            grey,
            r#""shots of the kind \"panels\" cannot be shown yet""#,
        ),
    ] {
        let mut files = two_shots();
        let shots = format!("films/{FILM}/shots.jsonl");
        let shot = r#"{"format":"shots/2"}
{"id":"sh_01kdvdna0pe00800000000000p","order":"a0","number":"1","length":1764000000,"#;
        files.insert(shots, format!("{shot}{kind}}}\n").into_bytes());
        engine.open(&files).unwrap();
        let (picture, said) = frame(&mut engine, &files, 0);
        let expected = format!(
            r#""scene":null,"nothing":{nothing},"leftOut":[],"overlays":[],"camera":null}}"#
        );
        assert!(said.trim_end().ends_with(&expected), "{said}");
        for point in picture.unwrap().rgba.as_chunks::<4>().0 {
            let mut colors = point.iter().zip(color);
            let same = colors.all(|(is, wanted)| is.abs_diff(wanted) <= 1);
            assert!(same, "{kind} {point:?}");
        }
    }
}

#[test]
fn a_frame_can_be_seen_by_another_camera_and_in_another_size() {
    let Some(mut engine) = engine() else { return };
    let mut film = |files: &Files, camera: Option<&str>| {
        engine.open(files).unwrap();
        let (frames, camera) = (frames(files), camera.and_then(PlacementId::parse));
        let drawn = engine.picture_of_film(&frames, 48, camera, 320, 180);
        pollster::block_on(drawn).unwrap().unwrap()
    };
    let files = two_shots();
    let (own, is) = film(&files, None);
    let time = Time::from_flicks(2 * FLICKS_PER_SECOND);
    assert_eq!((is.t, is.nothing), (time, None));
    let (other, is) = film(&files, Some(OTHER_CAMERA));
    assert_eq!((is.k, is.t), (48, time));

    // A shot that has a scene and no camera is grey, and can be seen by one all the same.
    let mut without = files.clone();
    let camera = format!("\"camera\":\"{CAMERA}\",");
    for file in without.values_mut() {
        *file = str::from_utf8(file).unwrap().replace(&camera, "").into();
    }
    let (grey, is) = film(&without, None);
    assert_eq!(is.nothing.as_deref(), Some("this shot has no camera"));
    assert!(grey != own && film(&without, Some(CAMERA)).0 == own);

    for (picture, camera) in [(own, CAMERA), (other, OTHER_CAMERA)] {
        let (scene, camera) = (SceneId::parse(SCENE).unwrap(), PlacementId::parse(camera));
        let drawn = engine.picture_of_scene(scene, camera, time, 320, 180);
        assert!(pollster::block_on(drawn).unwrap().0 == picture);
    }
}

/// Through another camera a frame is what it would be if the shot were taken with that: on screen,
/// for a hand, in small and in a file. The film stays as it is.
#[test]
fn a_preview_is_the_same_moment_seen_by_another_camera() {
    let Some(mut engine) = engine() else { return };
    let mut files = two_shots();
    // In this shot alone the other camera stands somewhere else.
    let layer = format!(
        r#""kind":"live","changes":[{{"id":"ch_{0:026}","on":{{"placement":"{OTHER_CAMERA}"}},"how":"layer","value":{{"id":"ly_{0:026}","from":"shot","mode":"add","position":{{"path":{{"points":[{{"id":"pt_{0:026}","p":[1,2,1],"t":0}}]}}}}}}}}],"#,
        1
    );
    let shots = files.get_mut(&format!("films/{FILM}/shots.jsonl")).unwrap();
    let with = (str::from_utf8(shots).unwrap()).replacen(r#""kind":"live","#, &layer, 1);
    *shots = with.into();
    engine.open(&files).unwrap();
    let (film, other) = (FilmId::parse(FILM), PlacementId::parse(OTHER_CAMERA));
    let (film, shot) = (film.unwrap(), "sh_01kdvdna0pe00800000000000p");
    let (own, seen) = [None, other]
        .map(|camera| engine.show_film(film, 30, camera))
        .into();
    let pick = |engine: &mut Engine, through: &str| {
        engine.ask(&format!(
            r#"{{"name":"view.pick","args":{{"film":"{FILM}","n":30,"point":[0.5,0.6],"aspect":1.6{through}}}}}"#
        ))
    };
    let through = format!(r#","camera":"{OTHER_CAMERA}""#);
    let picked = pick(&mut engine, &through);
    assert!(own != seen && picked != pick(&mut engine, ""));
    let small = |engine: &mut Engine, of: &str| {
        let small = engine.small_picture(Small::read(of).unwrap(), None);
        pollster::block_on(small).unwrap().unwrap()
    };
    let t = 30 * FLICKS_PER_SECOND / 24;
    let of = format!(r#"{{"camera":"{OTHER_CAMERA}","t":{t},"shot":"{shot}"}}"#);
    let little = small(&mut engine, &of);
    let alone = format!(r#"{{"camera":"{OTHER_CAMERA}","t":{t}}}"#);
    assert!(small(&mut engine, &alone) != little);

    // One that is no camera of the scene is as none.
    for no in [
        "pl_01kdvdna0be00800000000000b",
        "pl_00000000000000000000000009",
    ] {
        assert_eq!(engine.show_film(film, 30, PlacementId::parse(no)), own);
    }
    let said = engine.run(&format!(
        r#"{{"name":"shot.setCamera","by":"pe_me","args":{{"shot":"{shot}","camera":"{OTHER_CAMERA}"}}}}"#
    ));
    assert!(said.contains(r#""changed":[{"#), "{said}");
    assert_eq!(engine.show_film(film, 30, None), seen);
    assert_eq!(pick(&mut engine, ""), picked);
    // The middle of the shot is its small picture.
    assert!(small(&mut engine, &format!(r#"{{"shot":"{shot}"}}"#)) == little);
}

#[test]
fn a_moment_belongs_to_the_frame_on_screen_and_the_rest_to_the_last_one() {
    let mut all = frames(&two_shots());
    let at = |all: &FilmFrames, thousandths: i64| {
        let time = Time::from_flicks(thousandths * FLICKS_PER_SECOND / 1000);
        frame_of(all, time)
    };
    let seen = [2499, 2500, 3999].map(|t| at(&all, t));
    assert_eq!(seen, [59, 60, 95].map(Some));
    assert_eq!([-1, 4000].map(|t| at(&all, t)), [None; 2]);
    // 1.01 seconds are 24 frames and a rest.
    (all.length, all.frames) = (Time::from_flicks(FLICKS_PER_SECOND * 101 / 100), 24);
    assert_eq!([1005, 1010].map(|t| at(&all, t)), [Some(23), None]);
    (all.length, all.frames) = (Time::from_flicks(1), 0);
    assert_eq!(at(&all, 0), None);
}

/// Two shots of one scene and one of another. A small picture is drawn when it looks different,
/// and only then.
#[test]
fn a_small_picture_is_only_drawn_when_it_is_another_one() {
    let Some(mut engine) = engine() else { return };
    let two = include_str!("../../../../tests/commands/two-shots.txt");
    let more = r#"
        street = scene.create {"name":"Street"}
        placement.drop {"scene":"$street","entity":"$floor"}
        placement.drop {"scene":"$street","entity":"$ball","id":"pl_00000000000000000000000001","p":[0,1,-9]}
        there = placement.drop {"scene":"$street","entity":"$a","p":[0,2,0]}
        shot.add {"film":"$film","scene":"$street","camera":"$there","length":705600000}
    "#;
    let made = run_file(&Files::new(), &format!("{two}{more}")).unwrap();
    engine.open(&made.files).unwrap();
    let all = frames(&made.files);
    let mut known = [None; 3];
    let mut drawn = |engine: &mut Engine| -> Vec<(usize, Picture)> {
        let shots = all.shots.iter().zip(&mut known).enumerate();
        let drawn = shots.filter_map(|(at, (shot, known))| {
            let picture = pollster::block_on(engine.small_picture(Small::Shot(shot.shot), *known));
            let (print, picture) = picture.unwrap()?;
            *known = Some(print);
            Some((at, picture))
        });
        drawn.collect()
    };
    let first = drawn(&mut engine);
    assert_eq!(first.len(), 3);
    for (at, small) in first {
        let n = all.shots[at].first + [30, 18, 12][at];
        let same = pollster::block_on(engine.picture_of_film(&all, n, None, 160, 90));
        assert!(small == same.unwrap().unwrap().0, "{at}");
    }
    let (a, b) = (all.shots[0].shot, all.shots[1].shot);
    let ball = "pl_00000000000000000000000001";
    for (name, args, expected) in [
        (
            "shot.reorder",
            format!(r#""shot":"{b}","after":null"#),
            &[][..],
        ),
        (
            "shot.setEnabled",
            format!(r#""shot":"{a}","enabled":false"#),
            &[],
        ),
        ("shot.rename", format!(r#""shot":"{a}","name":"Door""#), &[]),
        (
            "placement.move",
            format!(r#""placement":"{ball}","p":[1,1,-9]"#),
            &[2],
        ),
        (
            "film.setFormat",
            format!(r#""film":"{FILM}","size":[9,9]"#),
            &[0, 1, 2],
        ),
        ("history.undo", String::new(), &[0, 1, 2]),
    ] {
        let done = engine.run(&format!(
            r#"{{"name":"{name}","by":"pe_me","args":{{{args}}}}}"#
        ));
        assert!(!done.contains("refused"), "{done}");
        let drawn: Vec<usize> = drawn(&mut engine).iter().map(|(at, _)| *at).collect();
        assert_eq!(drawn, expected, "{name}");
    }
}

#[test]
fn an_entity_has_a_small_picture_that_is_drawn_when_it_is_another_one() {
    let Some(mut engine) = engine() else { return };
    engine.open(&two_shots()).unwrap();
    let id = "en_01kdvdna05e008000000000005";
    let small = Small::read(&format!(r#"{{"entity":"{id}"}}"#)).unwrap();
    let draw = |engine: &mut Engine, known| {
        pollster::block_on(engine.small_picture(small, known)).unwrap()
    };
    let (print, first) = draw(&mut engine, None).unwrap();
    assert_eq!((first.width, first.height), (160, 160));
    let middle = &first.rgba[(80 * 160 + 80) * 4..][..4];
    assert_ne!(
        middle,
        &first.rgba[..4],
        "the box is in the middle of the grey"
    );
    assert!(draw(&mut engine, Some(print)).is_none());
    let color =
        format!(r#"{{"entity":"{id}","values":{{"base_color":{{"space":"srgb","v":[0,0,1]}}}}}}"#);
    let said = engine.run(&format!(
        r#"{{"name":"entity.setMaterial","by":"pe_me","args":{color}}}"#
    ));
    assert!(said.contains("changed"), "{said}");
    let (other, second) = draw(&mut engine, Some(print)).unwrap();
    assert!(other != print && second != first);
    let gone = Small::Entity(EntityId::default());
    assert!(
        pollster::block_on(engine.small_picture(gone, None))
            .unwrap()
            .is_none()
    );
    // Nothing of that was on screen, but the shape is on the card.
    let said = engine.ask(r#"{"name":"engine.views"}"#);
    assert!(
        said.starts_with(r#"{"stamp":0,"evaluated":0,"shapes":{"count":1,"#),
        "{said}"
    );
}

#[test]
fn a_picture_that_is_on_its_way_keeps_nobody_from_drawing_others() {
    let Some(mut engine) = engine() else { return };
    let files = two_shots();
    engine.open(&files).unwrap();
    let frames = frames(&files);
    let shot = Small::Shot(frames.shots[1].shot);
    let size = |width| [width, 720_u32, 1920, 1080];
    let begin = |engine: &mut Engine, [a, b, c, d]: [u32; 4]| {
        let large = engine.picture_of_film(&frames, 30, None, a, b);
        // Another size, so that nothing it is drawn with can stay as it was.
        let other = engine.picture_of_film(&frames, 80, None, c, d);
        (large, other, engine.small_picture(shot, None))
    };
    let too_wide = engine.largest_side() + 2;
    let (large, other, small) = begin(&mut engine, size(1280));
    let (wrong, fine, again) = begin(&mut engine, size(too_wide));
    // What came last is waited for first.
    let [again, small] = [again, small].map(|it| pollster::block_on(it).unwrap().unwrap());
    let [fine, other] = [fine, other].map(|it| pollster::block_on(it).unwrap().unwrap().0);
    assert!(pollster::block_on(wrong).is_err());
    let large = pollster::block_on(large).unwrap().unwrap().0;

    let mut alone = |n, width, height| {
        let drawn = engine.picture_of_film(&frames, n, None, width, height);
        pollster::block_on(drawn).unwrap().unwrap().0
    };
    assert!(large == alone(30, 1280, 720));
    let expected = alone(80, 1920, 1080);
    assert!(other == expected && fine == expected);
    assert!(small == again && small.1 == alone(78, 160, 90));
}
