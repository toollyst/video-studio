//! What is made by hand: cameras from views, suns, colors, and shapes that cannot be seen.

use std::f64::consts::PI;

use kino_engine::{
    Engine, Files, Light, Picture, PlacementId, Project, Quat, SceneId, Skipped, Through, Time,
    View, run_file,
};
use kino_evaluate::evaluate_scene;
use kino_math::{color::Space, cos, sin};

use crate::pictures::engine;
use crate::projects::two_shots;

/// Numbers that jump around and are the same every time.
struct Dice(u64);

impl Dice {
    /// From `low` to `high`.
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        low + (mixed >> 11) as f64 / (1_u64 << 53) as f64 * (high - low)
    }
}

fn scene_of(files: &Files) -> SceneId {
    let project = Project::open(files).unwrap().0;
    *project.scenes.keys().next().unwrap()
}

type Drawn = (Picture, Vec<(PlacementId, String)>);

fn draw(engine: &mut Engine, scene: SceneId, through: Through) -> Drawn {
    let drawn = engine.picture_of_scene(scene, through, Time::default(), 160, 90);
    pollster::block_on(drawn).unwrap()
}

/// How a moment is split into what stands still and what moves is not to be seen.
#[test]
fn what_stands_still_is_drawn_like_everything_else() {
    let Some(mut engine) = engine() else { return };
    let files = two_shots();
    engine.open(&files).unwrap();
    let (project, scene) = (Project::open(&files).unwrap().0, scene_of(&files));
    let through = Through::Camera(project.placements.keys().nth(3).copied());
    for t in [0, 1_411_200_000, 2_000_000_000].map(Time::from_flicks) {
        // This gets the shapes onto the card.
        let drawn = engine.picture_of_scene(scene, through.clone(), t, 160, 90);
        let (_, left_out) = pollster::block_on(drawn).unwrap();
        assert!(left_out.is_empty());
        let mut split = evaluate_scene(&project, scene, through.clone(), t).moment;
        split.lights.push(Light::Around {
            lux: 100_000.0,
            color: [1.0; 3],
        });
        assert_eq!((split.things.len(), split.still.len()), (1, 2));
        let mut one = split.clone();
        (one.things, one.still) = (split.all().cloned().collect(), Default::default());
        let [split, one] = [split, one]
            .map(|moment| pollster::block_on(engine.picture_of(&moment, 160, 90)).unwrap());
        assert!(split == one && split.1 == Skipped::default());
    }
}

#[test]
fn a_camera_from_a_view_sees_exactly_the_same() {
    let Some(mut engine) = engine() else { return };
    let (files, mut dice) = (two_shots(), Dice(1));
    let scene = scene_of(&files);
    engine.open(&files).unwrap();
    for _ in 0..200 {
        let p = [(); 3].map(|()| (dice.between(-12.0, 12.0) * 1e6).round() / 1e6);
        let q = Quat([(); 4].map(|()| dice.between(-1.0, 1.0)));
        let (q, lens) = (q.unit().unwrap().0, dice.between(10.0, 90.0));
        let view = kino_engine::view(&format!(r#"{{"p":{p:?},"q":{q:?},"lens":{lens}}}"#));
        let (before, _) = draw(&mut engine, scene, Through::View(view.unwrap()));
        let id = "pl_00000000000000000000000007";
        let said = engine.run(&format!(
            r#"{{"name":"camera.createFromView","by":"pe_me","args":{{"id":"{id}","newEntity":"en_00000000000000000000000007","scene":"{scene}","name":"A","view":{{"p":{p:?},"q":{q:?},"lens":{lens}}}}}}}"#
        ));
        assert!(said.starts_with(r#"{"changed":[{"#), "{said}");
        let (after, left_out) = draw(&mut engine, scene, PlacementId::parse(id).into());
        assert!(before == after && left_out.is_empty(), "{p:?} {q:?}");
        let undone = engine.run(r#"{"name":"history.undo","by":"pe_me"}"#);
        assert!(undone.contains(r#""undo":false"#), "{undone}");
    }
    // One that cannot be used is no error.
    for wrong in [r#""q":[0,0,0,0]"#, r#""q":[0,0,0,1],"lens":0"#] {
        let view = kino_engine::view(&format!(r#"{{"p":[0,1,5],{wrong}}}"#));
        let (_, left_out) = draw(&mut engine, scene, Through::View(view.unwrap()));
        assert!(left_out[0].1.contains("this view"), "{left_out:?}");
    }
}

const RED_BOX: &str = r#"
set = scene.create {"name":"Scene 1"}
box = entity.create {"name":"Box","kind":"shape","body":{"shape":"box","params":{"size":[2,1,2]}}}
entity.setMaterial {"entity":"$box","values":{"specular_weight":0,"base_color":{"space":"srgb","v":[0.8,0.2,0.1]}}}
placement.drop {"scene":"$set","entity":"$box","p":[0,0.5,0]}
film = film.create {"name":"Film"}
film.setGrade {"film":"$film","transform":"plain"}
sun = entity.create {"name":"Sun","kind":"light","body":{"shape":"sun","params":{"power":60000}}}
"#;

#[test]
fn the_sun_and_the_color_are_what_the_numbers_say() {
    let Some(mut engine) = engine() else { return };
    // How far the sun is turned around x: from above, and from below.
    let half = f64::to_radians(22.5);
    let above = View {
        p: [0.0, 6.0, 0.0],
        q: [-(0.5_f64.sqrt()), 0.0, 0.0, 0.5_f64.sqrt()],
        ..View::default()
    };
    let mut top = |lines: &str| {
        let files = run_file(&Files::new(), &format!("{RED_BOX}{lines}"));
        let files = files.unwrap().files;
        engine.open(&files).unwrap();
        let (picture, left_out) = draw(&mut engine, scene_of(&files), above.clone().into());
        let at = 4 * (45 * 160 + 80);
        ([0, 1, 2].map(|i| picture.rgba[at + i]), left_out)
    };
    let sun = |x: f64| {
        let q = [sin(x), 0.0, 0.0, cos(x)];
        format!("placement.drop {{\"scene\":\"$set\",\"entity\":\"$sun\",\"q\":{q:?}}}\n")
    };
    for (turned, faces) in [(-half, 0.5_f64.sqrt()), (half, 0.0)] {
        let (is, left_out) = top(&sun(turned));
        assert_eq!(left_out, []);
        let around = Space::Linear.to_acescg([0.8, 0.9, 1.0]);
        let back = Space::Srgb.to_acescg([0.8, 0.2, 0.1]);
        let light = [0, 1, 2]
            .map(|i| back[i] * (60_000.0 * faces + 15_000.0 * around[i]) / PI / (1.2 * 32768.0));
        for (is, shown) in is.into_iter().zip(Space::Srgb.from_acescg(light)) {
            assert!((f64::from(is) - 255.0 * shown).abs() <= 1.0, "{is} {shown}");
        }
    }
    // Both of two shine, and one that shines from below does nothing.
    let (one, two) = (top(&sun(-half)), top(&(sun(-half) + &sun(half))));
    assert_eq!(one, two);
    let (two, none) = (top(&sun(-half).repeat(2)), vec![]);
    assert!(two.0[0] > one.0[0] + 30 && two.1 == none, "{two:?} {one:?}");
}

#[test]
fn what_nobody_knows_is_a_grey_box_in_its_place() {
    let Some(mut engine) = engine() else { return };
    let files = run_file(&Files::new(), "scene.create {\"name\":\"a\"}").unwrap();
    let scene = scene_of(&files.files);
    let mut files = files.files;
    let mut lines = String::from("{\"format\":\"placements/6\"}\n");
    let at = |n: usize| {
        [
            (n % 10) as f64 * 2.0 - 9.0,
            (n / 10) as f64 * 2.0 - 9.0,
            -0.25,
        ]
    };
    for n in 0..100 {
        let entity = format!(
            "{{\n  \"format\": \"entity/10\",\n  \"id\": \"en_{n:026}\",\n  \"name\": \"a\",\n  \"order\": \"a0\",\n  \"category\": \"prop\",\n  \"parts\": {{\n    \"main\": {{\n      \"kind\": \"새것\",\n      \"body\": {{\"n{n}\":[1.0]}}\n    }}\n  }}\n}}\n"
        );
        files.insert(format!("entities/en_{n:026}.json"), entity.into_bytes());
        lines += &format!(
            "{{\"id\":\"pl_{n:026}\",\"entity\":\"en_{n:026}\",\"order\":\"a0\",\"at\":{{\"p\":{}}}}}\n",
            format!("{:?}", at(n)).replace(' ', "").replace(".0", "")
        );
    }
    let name = format!("scenes/{scene}/placements.jsonl");
    files.insert(name, lines.into_bytes());
    let project = Project::open(&files).unwrap().0;
    assert!(project.to_files() == files);
    engine.open(&files).unwrap();

    let view = kino_engine::view(r#"{"p":[0,0,40]}"#).unwrap();
    let is = evaluate_scene(
        &project,
        scene,
        Through::View(view.clone()),
        Time::default(),
    );
    assert_eq!((is.left_out.len(), is.boxes.len()), (100, 100));
    for (n, thing) in is.moment.all().enumerate() {
        let id = is.numbers[thing.number as usize];
        let middle = is.boxes[&id];
        let number: usize = id.to_string()[3..].parse().unwrap();
        for i in 0..3 {
            assert!((middle[i] - at(number)[i]).abs() < 1e-6 && middle[i] == thing.place.at[i]);
        }
        assert_eq!(
            is.left_out[n].1,
            "\"새것\" is not known here, so it is a grey box"
        );
    }
    let (picture, left_out) = draw(&mut engine, scene, Through::View(view.clone()));
    assert_eq!(left_out, is.left_out);
    // One that is seen from the front stands out against what is behind it.
    let camera = &is.moment.camera;
    let color = |p: [f64; 3]| {
        let [x, y] = camera.point(p, 160.0 / 90.0).unwrap();
        let at = ((y * 90.0) as usize * 160 + (x * 160.0) as usize) * 4;
        &picture.rgba[at..at + 3]
    };
    let empty = color([12.0, 12.0, 0.0]);
    assert!((0..100).all(|n| color(at(n)) != empty));
    let shown = engine.show_scene(scene, Through::View(view), Time::default());
    assert_eq!(shown.matches(r#""box":["#).count(), 100, "{shown}");
}

#[test]
fn whatever_cannot_be_drawn_is_named_before() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(3);
    let files = run_file(&Files::new(), "scene.create {\"name\":\"a\"}").unwrap();
    let scene = scene_of(&files.files);
    let mut odd = |usual: [f64; 2]| match dice.between(0.0, 24.0) as u32 {
        0 => 0.0,
        1 => 1e-60,
        2 => 1e300,
        3 => 1e38,
        4 => -2e38,
        5 => -1.0,
        _ => dice.between(usual[0], usual[1]),
    };
    let mut files = files.files;
    let mut lines = String::from("{\"format\":\"placements/6\"}\n");
    for n in 0..1000 {
        let [a, b, c] = [(); 3].map(|()| odd([0.1, 3.0]));
        let (shape, params) = match n % 3 {
            0 => ("box", format!(r#""size":[{a:?},{b:?},{c:?}]"#)),
            1 => ("ball", format!(r#""radius":{a:?}"#)),
            _ => ("plane", format!(r#""size":[{a:?},{b:?}]"#)),
        };
        let entity = format!(
            r#"{{"format":"entity/8","id":"en_{n:026}","name":"a","order":"a0","kind":"shape","category":"prop","body":{{"shape":"{shape}","params":{{{params}}}}}}}"#
        );
        files.insert(format!("entities/en_{n:026}.json"), entity.into_bytes());
        let [p, s] = [[-9.0, 9.0], [-2.0, 2.0]].map(|usual| [(); 3].map(|()| odd(usual)));
        lines += &format!(
            "{{\"id\":\"pl_{n:026}\",\"entity\":\"en_{n:026}\",\"order\":\"a0\",\"at\":{{\"p\":{p:?},\"s\":{s:?}}}}}\n"
        );
    }
    files.insert(
        format!("scenes/{scene}/placements.jsonl"),
        lines.into_bytes(),
    );
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let (_, left_out) = draw(&mut engine, scene, None.into());
    let is = evaluate_scene(&project, scene, None, Time::default());
    assert_eq!(is.left_out, left_out);
    assert_eq!(is.moment.all().count() + left_out.len(), 1000);
    for why in ["no size", "too large to be drawn", "larger than anything"] {
        let named = left_out.iter().filter(|(_, say)| say.contains(why));
        assert!(named.count() > 20, "{why}");
    }
    let drawn = pollster::block_on(engine.picture_of(&is.moment, 160, 90));
    let skipped = drawn.unwrap().1;
    assert_eq!((skipped.no_size, skipped.not_a_number), (0, 0));
    assert_eq!(skipped.no_mesh, 0);
}
