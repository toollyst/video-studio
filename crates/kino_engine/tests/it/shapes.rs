//! Shapes that are only numbers, and points that are in no picture.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kino_engine::{
    Camera, Engine, Files, Json, Picture, Project, SceneId, Small, Surface, Through, Time, run_file,
};
use kino_evaluate::{SceneMoment, apply, evaluate_scene};
use kino_math::{add, cos, sin};

use crate::pictures::{compare, different_points, engine};

const SHAPES: &str = include_str!("../../../../tests/commands/shapes.txt");
const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn shapes() -> Files {
    run_file(&Files::new(), SHAPES).unwrap().files
}

fn draw(engine: &mut Engine, project: &Project) -> Picture {
    let (scene, camera) = camera_of(project);
    let drawn = engine.picture_of_scene(scene, Some(camera), Time::default(), WIDTH, HEIGHT);
    let (picture, left_out) = pollster::block_on(drawn).unwrap();
    assert_eq!(left_out, []);
    picture
}

fn camera_of(project: &Project) -> (SceneId, kino_engine::PlacementId) {
    let mut all = project.placements.iter();
    let camera = all.find(|(_, (_, is))| project.entities[&is.entity].kind() == "camera");
    let (id, (scene, _)) = camera.unwrap();
    (*scene, *id)
}

fn moment(project: &Project) -> SceneMoment {
    let (scene, camera) = camera_of(project);
    evaluate_scene(project, scene, Some(camera), Time::default())
}

fn command(engine: &mut Engine, name: &str, args: &str) {
    let said = engine.run(&format!(
        r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#
    ));
    assert!(!said.contains("refused"), "{name} {args}: {said}");
}

#[test]
fn all_shapes_look_right() {
    let Some(mut engine) = engine() else { return };
    let files = shapes();
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    compare("shapes", &draw(&mut engine, &project), 100);
    let fine = r#"{"files":{"samples":4,"ways":2}}"#;
    engine.set_quality(fine).unwrap();
    compare("shapes-fine", &draw(&mut engine, &project), 100);
    // Nor is any of them cut off on its small picture, and none is beside its middle.
    for entity in project.entities.values().filter(|is| is.kind() == "shape") {
        let small = Small::Entity(entity.id);
        let drawn = pollster::block_on(engine.small_picture(small, None));
        let (_, picture) = drawn.unwrap().unwrap();
        let at = |x: usize, y: usize| &picture.rgba[(y * 160 + x) * 4..][..4];
        let edge = (0..160).flat_map(|n| [at(n, 0), at(n, 159), at(0, n), at(159, n)]);
        let is_cut = edge.into_iter().any(|point| point != at(0, 0));
        assert!(!is_cut && at(80, 80) != at(0, 0), "{}", entity.name);
    }
}

#[test]
fn a_hand_finds_what_stands_on_the_floor_where_it_is() {
    let Some(mut engine) = engine() else { return };
    let files = shapes();
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let all = moment(&project);
    let camera: &Camera = &all.moment.camera;
    let scene = camera_of(&project).0;
    let mut found = 0;
    for (n, (id, (_, placement))) in project.placements.iter().enumerate() {
        let Some(thing) = all.moment.all().find(|thing| thing.number == n as u32) else {
            continue;
        };
        let name = &project.entities[&placement.entity].name;
        let shape = all.shape(thing.mesh).unwrap();
        let mut hit = |up: f64| {
            let p = shape.middle().map(|x| x + 1e-3);
            let p = [p[0], p[1] + shape.size[1] * up, p[2]];
            let p = add(thing.place.at, apply(&thing.place.turn.columns(), p));
            let [x, y] = camera.point(p, 16.0 / 9.0).unwrap();
            let said = engine.ask(&format!(
                r#"{{"name":"view.pick","args":{{"scene":"{scene}","t":0,"camera":"{}","point":[{x},{y}],"aspect":1.7777777777777777}}}}"#,
                camera_of(&project).1
            ));
            assert!(said.contains("\"hits\""), "{said}");
            said.contains(&id.to_string())
        };
        assert!(hit(0.0), "{name}");
        // It would be there if its middle was at the floor, or its floor at the middle.
        assert!(shape.size[1] == 0.0 || !hit(1.6) && !hit(-1.6), "{name}");
        found += 1;
    }
    assert_eq!(found, 9);
}

/// Every thing gets a colour of its own, and then each point of the picture says which it is.
#[test]
fn what_is_picked_is_what_the_picture_shows_there() {
    let Some(mut engine) = engine() else { return };
    let mut text = SHAPES.split("placement.drop").next().unwrap().to_string();
    let mut seed = 7_u64;
    let mut roll = |from: f64, to: f64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    let names = [
        "box", "ball", "pillar", "roof", "sheet", "post", "steps", "slope",
    ];
    text += "placement.drop {\"scene\":\"$set\",\"entity\":\"$floor\"}\n";
    for n in 0..56 {
        let p = [roll(-6.0, 6.0), roll(-0.3, 5.0), roll(-6.0, 6.0)];
        let q = [0; 4].map(|_| roll(-1.0, 1.0));
        let s = [0; 3].map(|_| roll(0.4, 1.5));
        // Mirrored, and as flat as a photo.
        let s = [s[0] * if n % 3 == 0 { -1.0 } else { 1.0 }, s[1], s[2]];
        let s = if n % 11 == 0 { [s[0], s[1], 1e-9] } else { s };
        let (name, scene) = (names[n % 8], "$set");
        text += &format!(
            "placement.drop {{\"scene\":\"{scene}\",\"entity\":\"${name}\",\"p\":{p:?},\"q\":{q:?},\"s\":{s:?}}}\n"
        );
    }
    let files = run_file(&Files::new(), &text).unwrap().files;
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let scene = *project.scenes.keys().next().unwrap();
    let (width, height) = (WIDTH as usize, HEIGHT as usize);
    let (mut same, mut seen) = (0, [false; 64]);
    for view in 0..4 {
        let half = f64::from(view) * 0.75;
        let [x, z] = [sin(half * 2.0), cos(half * 2.0)].map(|x| x * 12.0);
        let view = format!(
            r#"{{"p":[{x},2,{z}],"q":[0,{},0,{}]}}"#,
            sin(half),
            cos(half)
        );
        let through = Through::View(Json::read(&view, 1).unwrap().to().unwrap());
        let mut is = evaluate_scene(&project, scene, through, Time::default());
        let mut things: Vec<_> = is.moment.all().cloned().collect();
        for thing in &mut things {
            // Four levels of each color, so near that none is more than a screen can show.
            let level = |n: u32| 5000.0 + 1200.0 * (n % 4) as f32;
            let shines = [thing.number, thing.number / 4, thing.number / 16].map(level);
            thing.surface = Surface {
                base_color: [0.0; 3],
                specular_weight: 0.0,
                emission: shines,
                ..Surface::default()
            };
        }
        (is.moment.things, is.moment.still) = (things, Arc::default());
        // The card has all the shapes after that.
        let first = engine.picture_of_scene(scene, None, Time::default(), WIDTH, HEIGHT);
        pollster::block_on(first).unwrap();
        let drawn = engine.picture_of(&is.moment, WIDTH, HEIGHT);
        let (picture, _) = pollster::block_on(drawn).unwrap();
        let color = |x: usize, y: usize| &picture.rgba[(y * width + x) * 4..][..4];
        let mut colors: BTreeMap<String, [u8; 4]> = BTreeMap::new();
        let spots = (0..4000).map(|_| [roll(1.0, 958.0) as usize, roll(1.0, 538.0) as usize]);
        for [x, y] in spots.collect::<Vec<_>>() {
            let is = color(x, y);
            let around = (0..9).all(|n| color(x + n % 3 - 1, y + n / 3 - 1) == is);
            if !around {
                continue;
            }
            let point = [(x, width), (y, height)].map(|(x, all)| (x as f64 + 0.5) / all as f64);
            let said = engine.ask(&format!(
                r#"{{"name":"view.pick","args":{{"scene":"{scene}","t":0,"view":{view},"point":{point:?},"aspect":{}}}}}"#,
                width as f64 / height as f64
            ));
            let first = said
                .split("\"placement\":\"")
                .nth(1)
                .map_or("", |rest| &rest[..29]);
            let known = colors
                .entry(first.into())
                .or_insert_with(|| is.try_into().unwrap());
            assert_eq!(known, is, "{first} at {x} {y}: {said}");
            same += 1;
            if let Some(at) = project
                .placements
                .keys()
                .position(|id| id.to_string() == first)
            {
                seen[at] = true;
            }
        }
        // And no two of them have the same.
        let all: BTreeSet<_> = colors.values().collect();
        assert_eq!(all.len(), colors.len());
    }
    let seen = seen.into_iter().filter(|is| *is).count();
    assert!(same > 10_000 && seen > 45, "{same} {seen}");
}

/// From the side it is as high, as deep and where it was, and it stands on the same line.
#[test]
fn stairs_stay_where_they_are_with_any_number_of_steps() {
    let Some(mut engine) = engine() else { return };
    let begin = SHAPES.split("placement.drop").next().unwrap();
    let text = format!(
        "{begin}placement.drop {{\"scene\":\"$set\",\"entity\":\"$steps\"}}\n\
         placement.drop {{\"scene\":\"$set\",\"entity\":\"$a\",\"p\":[9,0.5,0],\
         \"q\":[0,0.7071067811865476,0,0.7071067811865476]}}\n"
    );
    let files = run_file(&Files::new(), &text).unwrap().files;
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let steps = project.entities.values().find(|is| is.name == "Stairs");
    let id = steps.unwrap().id;
    let first = draw(&mut engine, &project);
    let is_there = |picture: &Picture, x: usize, y: usize| {
        let at = |x: usize, y: usize| &picture.rgba[(y * WIDTH as usize + x) * 4..][..4];
        at(x, y) != at(0, 0)
    };
    // The outermost points of it: left, right, top and bottom, and how many are at the bottom.
    let outline = |picture: &Picture| {
        let all = (0..HEIGHT as usize).flat_map(|y| (0..WIDTH as usize).map(move |x| [x, y]));
        let all: Vec<_> = all.filter(|[x, y]| is_there(picture, *x, *y)).collect();
        let side = |axis: usize| {
            let along = all.iter().map(|at| at[axis]);
            [along.clone().min().unwrap(), along.max().unwrap()]
        };
        let [across, down] = [side(0), side(1)];
        let below = all.iter().filter(|at| at[1] == down[1]).count();
        (across, down, below)
    };
    let body = r#""shape":"stairs","origin":"floor","params":{"size":[1.6,1.4,2.2],"steps":12}"#;
    let args = format!(r#"{{"entity":"{id}","body":{{{body}}}}}"#);
    command(&mut engine, "entity.setBody", &args);
    let more = draw(&mut engine, &project);
    assert!(different_points(&first, &more) > 500);
    assert_eq!(outline(&first), outline(&more));
    command(&mut engine, "history.undo", "{}");
    assert!(draw(&mut engine, &project) == first);
}
