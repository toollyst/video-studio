//! Two shots of one scene, and what happens to it when its records change.

mod adding;
mod facing;
mod film_time;
mod follow;
mod hit;
mod in_shot;
mod opened;
mod parent;
mod path;
mod place;
mod plan;
mod rig;
mod shape;
mod stack;
pub(crate) mod still;
mod trace;
mod waiting;

use std::f64::consts::FRAC_PI_2;

use kino_commands::run_file;
use kino_document::{
    Along, Body, Entity, Files, Is, Json, Keys, Layer, Motion, Order, Parent, Part, Placement,
    PlacementId, Point, Project, SceneId, Take, Turn, Value,
};
use kino_frame::{Camera, Light};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, add, dot, length, subtract, unit};

use crate::{Differs, SceneMoment, Shape, Whereabouts, differs, evaluate_scene, whereabouts};

pub const TWO_SHOTS: &str = include_str!("../../../../tests/commands/two-shots.txt");

/// Numbers that jump around and are the same every time.
pub struct Dice(pub u64);

impl Dice {
    /// From 0 up to but not including `end`.
    pub fn below(&mut self, end: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        (mixed ^ (mixed >> 31)) % end
    }
    /// From 0 to 1.
    pub fn part(&mut self) -> f64 {
        self.below(1 << 40) as f64 / (1_u64 << 40) as f64
    }
    /// No further than `far` from the origin along every axis.
    pub fn place(&mut self, far: f64) -> [f64; 3] {
        [0; 3].map(|_| (self.part() * 2.0 - 1.0) * far)
    }
}

pub fn at(seconds: f64) -> Time {
    Time::from_flicks((seconds * FLICKS_PER_SECOND as f64) as i64)
}

#[test]
fn numbers_that_are_far_too_large_can_still_be_drawn() {
    let json = |text: &str| Json::read(text, 1).unwrap();
    for (large, full) in [("1e308", 1.0), ("-1e308", 0.0)] {
        let color = format!(r#"{{"space":"linear","v":[1e308,0,1e308],"nits":{large}}}"#);
        let [r, g, b] = crate::look::color::shown(Some(&json(&color))).unwrap();
        assert!((r, b) == (full, full) && g <= full, "{r} {g} {b}");
        let mut world = World::new();
        let sun = format!(r#"{{"shape":"sun","params":{{"power":{large}}}}}"#);
        world.part(BOX).body = Body::of("light", json(&sun)).unwrap();
        let map = format!(r#""size":[1e-300,-1e-300],"move":[1e308,{large}],"turn":45"#);
        let maps = format!(r#"{{"main":{{"maps":{{"base_color":{{"asset":"9f",{map}}}}}}}}}"#);
        world.entity(BALL).materials = json(&maps).to().unwrap();
        let is = evaluate_scene(&world.0, world.scene(), None, at(1.0)).moment;
        let Some(Light::Sun { lux, .. }) = is.lights.first() else {
            panic!("{is:?}")
        };
        assert!(lux.is_finite() && lux.abs() > 1e9 && (*lux > 0.0) == (full > 0.0));
        let mut maps = is.all().filter_map(|thing| thing.maps.as_ref());
        let from = maps.next().unwrap().takes[0].from.as_flattened();
        assert!(from.iter().all(|x| x.is_finite()), "{from:?}");
    }
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    length(subtract(a, b)) < 1e-9
}

// The numbers of what stands in the scene.
pub const BOX: usize = 1;
pub const BALL: usize = 2;
pub const CAMERA: usize = 3;
const OTHER_CAMERA: usize = 4;

pub struct World(pub Project);

impl World {
    pub fn new() -> Self {
        let files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        Self(Project::open(&files).unwrap().0)
    }
    /// What another formula for how fast it goes would change.
    fn differs(&self, way: i64) -> Differs {
        let mut other = self.0.clone();
        other.settings.calc = other.settings.calc.with("progress", way);
        differs(&self.0, &other)
    }
    pub fn scene(&self) -> SceneId {
        *self.0.scenes.keys().next().unwrap()
    }
    pub fn id(&self, number: usize) -> PlacementId {
        *self.0.placements.keys().nth(number).unwrap()
    }
    pub fn placement(&mut self, number: usize) -> &mut Placement {
        &mut self.0.placements.values_mut().nth(number).unwrap().1
    }
    pub fn entity(&mut self, number: usize) -> &mut Entity {
        self.0.entities.values_mut().nth(number).unwrap()
    }
    fn part(&mut self, number: usize) -> &mut Part {
        self.entity(number).parts.get_mut(Part::MAIN).unwrap()
    }
    /// Gives it this path in place of any other: places, and seconds where they have a time.
    pub fn moves(
        &mut self,
        number: usize,
        points: &[([f64; 3], Option<f64>)],
        along: Option<Along>,
    ) {
        let mut layer = Layer::default();
        let path = &mut layer.position.get_or_insert_default().path;
        for (p, t) in points {
            let (p, t) = (*p, t.map(at));
            let point = Point {
                p,
                t,
                ..Point::default()
            };
            path.get_or_insert_default().points.push(point);
        }
        layer.facing.get_or_insert_default().along = along;
        let mut motion = Motion {
            placement: self.id(number),
            ..Motion::default()
        };
        motion.takes.push(Take {
            layers: vec![layer],
            ..Take::default()
        });
        self.0
            .motions
            .insert((self.scene(), motion.placement), motion);
    }
    pub fn at(&self, camera: Option<usize>, time: Time) -> SceneMoment {
        evaluate_scene(&self.0, self.scene(), camera.map(|n| self.id(n)), time)
    }
    pub fn ask(&self, number: usize, seconds: f64) -> Whereabouts {
        whereabouts(&self.0, self.id(number), at(seconds)).unwrap()
    }
}

/// Every number of it, with its last bit and its sign: that is how Rust writes them.
pub fn bits(moment: &SceneMoment) -> String {
    format!("{moment:?}")
}

#[test]
fn a_moment_is_the_same_in_whatever_order_it_is_asked_for() {
    let world = World::new();
    let mut dice = Dice(1);
    let mut times: Vec<_> = (0..1000)
        .map(|_| at(dice.part() * 6.0 - 1.0))
        .map(|time| (time, bits(&world.at(Some(CAMERA), time))))
        .collect();
    times.sort_by_key(|(time, _)| *time);
    for (time, is) in times.iter().chain(times.iter().rev()) {
        assert_eq!(bits(&world.at(Some(CAMERA), *time)), *is);
    }
}

#[test]
fn a_later_point_high_above_does_not_send_anything_through_the_floor() {
    let (a, b) = ([-2.37, 0.5, -1.22], [2.37, 0.5, -1.22]);
    let points = [
        ([0.0, 0.5, 0.0], 0),
        (a, 2),
        (b, 4),
        ([2.37, 3.17, -1.22], 5),
    ];
    let mut world = World::new();
    world.moves(BOX, &points.map(|(p, t)| (p, Some(f64::from(t)))), None);
    let ask = |frame: i64| {
        let time = Time::from_flicks(frame * FLICKS_PER_SECOND / 24);
        whereabouts(&world.0, world.id(BOX), time).unwrap()
    };
    for (p, t) in points {
        assert!(near(ask(i64::from(t) * 24).p, p));
    }
    let low = (0..=96).map(|frame| (ask(frame).p[1] - 0.5).abs());
    let low = low.fold(0.0, f64::max);
    assert!(low < 1e-9, "{low}");
    // Played, played backwards, and in any order.
    let played: Vec<_> = (0..=120).map(|i| format!("{:?}", ask(i))).collect();
    for i in (0..=120).rev().chain((0..=120).map(|i| i * 50 % 121)) {
        assert_eq!(format!("{:?}", ask(i)), played[i as usize]);
    }
}

#[test]
fn how_many_pictures_a_film_has_in_a_second_changes_nothing() {
    let worlds = [[24, 1], [30, 1], [30000, 1001]].map(|fps| {
        let mut world = World::new();
        world.0.films.values_mut().next().unwrap().fps = fps;
        world
    });
    for i in 0..240 {
        let time = at(f64::from(i) / 60.0);
        let [a, b, c] = [0, 1, 2].map(|i| {
            let mut is = worlds[i].at(Some(CAMERA), time);
            // Only the filter is another one, which makes up for how long the shutter is open.
            is.moment.camera.exposure.filter = 0.0;
            bits(&is)
        });
        assert!(a == b && b == c);
    }
    let code = [
        include_str!("../way/facing.rs"),
        include_str!("../way/path.rs"),
        include_str!("../way/progress.rs"),
        include_str!("../scene.rs"),
        include_str!("../way.rs"),
    ];
    for word in ["fps", "FrameRate", "std::time", "\nstatic ", "random"] {
        assert!(!code.iter().any(|text| text.contains(word)), "{word}");
    }
}

#[test]
fn a_point_on_screen_and_its_direction_belong_together_while_the_camera_moves() {
    let mut world = World::new();
    let points = [([0.0, 2.0, 14.0], Some(0.0)), ([8.0, 3.0, 9.0], None)];
    let points = [points[0], points[1], ([12.0, 1.0, -7.0], Some(4.0))];
    world.moves(CAMERA, &points, Some(Along::default()));
    for i in 0..240 {
        let camera = world
            .at(Some(CAMERA), at(f64::from(i) / 60.0))
            .moment
            .camera;
        for point in 0..25 {
            let point = [point % 5, point / 5].map(|x| f64::from(x) / 4.0);
            let way = camera.ray(point, 16.0 / 9.0).unwrap().1.map(|x| x * 10.0);
            let back = camera.point(add(camera.place.at, way), 16.0 / 9.0).unwrap();
            assert!((0..2).all(|i| (back[i] - point[i]).abs() < 1e-9));
        }
    }
}

#[test]
fn it_is_where_one_calculates_by_hand() {
    let mut world = World::new();
    let points = [([0.0; 3], Some(0.0)), ([4.0, 0.0, 0.0], Some(2.0))];
    world.moves(BOX, &points, Some(Along::default()));
    for (t, x, speed) in [
        (0.0, 0.0, 0.0),
        (1.0, 2.0, 3.0),
        (2.0, 4.0, 0.0),
        (9.0, 4.0, 0.0),
    ] {
        let is = world.ask(BOX, t);
        assert!(
            near(is.p, [x, 0.0, 0.0]) && (is.speed - speed).abs() < 1e-9,
            "{is:?}"
        );
        assert!(near(is.facing, [1.0, 0.0, 0.0]), "{is:?}");
    }
    // Before it goes anywhere, it already looks there.
    let is = world.ask(BOX, -1.0);
    assert!(
        near(is.p, [0.0; 3]) && near(is.facing, [1.0, 0.0, 0.0]),
        "{is:?}"
    );
}

#[test]
fn it_looks_where_it_goes() {
    let (o, x, up) = ([0.0; 3], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]);
    // Which way it looks at some moments of a path of 10 seconds, and how its up points.
    let looks = |number, points: &[[f64; 3]], along: Along, forward, times: &[f64]| {
        let mut world = World::new();
        world.entity(number).forward = forward;
        // A quarter turn to the left: its front, +z, looks to +x.
        world.placement(number).at.q = Value::Fixed(Turn::Quat([0.0, 1.0, 0.0, 1.0]));
        let last = points.len() - 1;
        let time = |i| (i == 0 || i == last).then_some(10.0 * i as f64 / last.max(1) as f64);
        let points: Vec<_> = (0..=last).map(|i| (points[i], time(i))).collect();
        world.moves(number, &points, Some(along));
        times
            .iter()
            .map(|t| {
                let looks = world.ask(number, *t).facing;
                assert!((length(looks) - 1.0).abs() < 1e-9, "{looks:?}");
                looks
            })
            .collect::<Vec<_>>()
    };
    let z = [0.0, 0.0, 1.0];
    let usual = Along::default;

    // Around a corner of a right angle, nearly a millimetre at a time.
    let corner = [o, x, [10.0, 0.0, 10.0]];
    let times: Vec<f64> = (0..=20_000).map(|i| f64::from(i) / 2000.0).collect();
    let around = looks(BOX, &corner, usual(), z, &times);
    let most = around.windows(2).map(|two| dot(two[0], two[1]));
    let least = most.fold(1.0, |a: f64, b| if b < a { b } else { a });
    assert!(least > kino_math::cos(0.5_f64.to_radians()), "{least}");
    assert!(around[0][0] > 0.99 && around[20_000][2] > 0.99);

    let uphill = [o, [3.0, 4.0, 0.0]];
    let backwards = Along {
        backwards: true,
        ..usual()
    };
    let level = Along {
        tilt: false,
        ..usual()
    };
    let tight = Along {
        reach: 0.0,
        ..usual()
    };
    for (along, expected) in [
        (usual(), [0.6, 0.8, 0.0]),
        (tight.clone(), [0.6, 0.8, 0.0]),
        (level.clone(), [1.0, 0.0, 0.0]),
        (backwards, [-0.6, -0.8, 0.0]),
    ] {
        for number in [BOX, CAMERA] {
            for forward in [z, [1.0, 0.0, 0.0]] {
                let all = looks(number, &uphill, along.clone(), forward, &[0., 5., 99.]);
                assert!(all.iter().all(|is| near(*is, expected)), "{all:?}");
            }
        }
    }
    // One place is no path, and straight up is no way for what has to stay level.
    assert!(near(
        looks(BOX, &[o], usual(), z, &[1.0])[0],
        [1.0, 0.0, 0.0]
    ));
    assert!(near(
        looks(BOX, &[o, up], level, z, &[5.0])[0],
        [1.0, 0.0, 0.0]
    ));
    assert!(near(
        looks(BOX, &[o, up], usual(), z, &[5.0])[0],
        [0.0, 1.0, 0.0]
    ));
    // There and back again: it turns around on the way, or at once when it has no length.
    for (along, middle) in [(usual(), 0.0), (tight, 1.0)] {
        let all = looks(BOX, &[o, x, o], along, z, &[0.0, 4.5, 5.0, 5.5, 10.0]);
        let sides: Vec<_> = all.iter().map(|is| (is[0] * 1e6).round() / 1e6).collect();
        assert_eq!(sides, [1.0, 1.0, middle, -1.0, -1.0], "{all:?}");
    }
}

#[test]
fn the_front_and_the_top_of_a_camera_come_along() {
    let mut world = World::new();
    world.placement(CAMERA).at.p = Value::Fixed([7.0; 3]);
    let points = [([0.0; 3], Some(0.0)), ([5.0, 1.0, 2.0], Some(4.0))];
    world.moves(CAMERA, &points, Some(Along::default()));
    let moment = world.at(Some(CAMERA), at(2.0)).moment;
    let way = unit([5.0, 1.0, 2.0]).unwrap();
    let (_, ahead) = moment.camera.ray([0.5, 0.5], 1.0).unwrap();
    assert!(length(subtract(ahead, way)) < 1e-6);
    let [right, up, _] = moment.camera.axes().unwrap();
    assert!(right[1].abs() < 1e-6 && up[1] > 0.9);
    // The other one has a longer lens.
    let camera = world.at(Some(OTHER_CAMERA), at(2.0)).moment.camera;
    let expected = Camera {
        place: camera.place,
        focal_mm: 50.0,
        exposure: camera.exposure,
        ..Camera::default()
    };
    assert_eq!((camera, camera.place.at), (expected, [12.0, 2.0, 7.0]));
}

#[test]
fn size_and_pivot_are_where_they_should_be() {
    let mut world = World::new();
    world.0.motions.clear();
    let (entity, turn) = (world.entity(BOX), Quat::about([0.0, 1.0, 0.0], FRAC_PI_2));
    (entity.scale, entity.pivot) = (3.0, [1.0, 0.0, 0.0]);
    let at_ = &mut world.placement(BOX).at;
    at_.p = Value::Fixed([4.0, 5.0, 6.0]);
    at_.q = Value::Fixed(Turn::Quat(turn.unwrap().0));
    at_.s = Value::Fixed([2.0, 1.0, 1.0]);
    let all = world.at(None, at(0.0));
    let thing = all.moment.all().nth(1).unwrap();
    let axes = thing.place.turn.columns();
    // Its pivot, one metre along x of its own, is in the place it was put.
    let pivot = add(thing.place.at, axes[0]);
    assert!(length(subtract(pivot, [4.0, 5.0, 6.0])) < 1e-6, "{pivot:?}");
    for (axis, expected) in axes.into_iter().zip([6.0, 3.0, 3.0]) {
        assert!((length(axis) - expected).abs() < 1e-6);
    }
    assert_eq!(all.shape(thing.mesh), Some(&Shape::block([2.0, 1.4, 4.2])));
    assert!(near(world.ask(BOX, 0.0).p, [4.0, 5.0, 6.0]));
}

#[test]
fn what_cannot_be_calculated_is_left_out_and_says_why() {
    type Change<'a> = &'a dyn Fn(&mut World);
    // Changes the two shots, and gives what is left out of them then.
    let after = |change: Change, number: usize| {
        let mut world = World::new();
        change(&mut world);
        let all = world.at(Some(CAMERA), at(1.0));
        assert!(!bits(&all).contains("NaN"));
        let mut things = all.moment.all();
        assert!(things.all(|thing| thing.number as usize != number));
        let is = whereabouts(&world.0, world.id(number), at(1.0));
        assert_eq!(all.left_out, [(world.id(number), is.unwrap_err())]);
        (all.left_out[0].1.clone(), all.moment.camera)
    };
    let keys = |world: &mut World| world.placement(BOX).at.p = Value::Keys(Keys::default());
    let far = [([1.0; 3], Some(0.0)), ([1e308; 3], Some(2.0))];
    let cases: [(Change, &str); 5] = [
        (
            &|world| world.placement(BOX).parent = Some(Parent::default()),
            "goes along",
        ),
        (
            &|world| (keys(world), world.0.motions.clear()).1,
            "its position",
        ),
        (
            &|world| {
                world.part(BOX).body = Body::Other(Json::from(Is::Nothing));
                world.part(BOX).kind = "sound".into();
            },
            "of this sort",
        ),
        (
            &|world| world.placement(BOX).entity = Default::default(),
            "its entity",
        ),
        (&|world| world.moves(BOX, &far, None), "too large"),
    ];
    for (change, expected) in cases {
        let (why, _) = after(change, BOX);
        assert!(why.contains(expected), "{why}");
    }
    for (lens, expected) in [
        (Value::Keys(Keys::default()), "its lens changes"),
        (Value::Fixed(0.0), "its lens or"),
    ] {
        let change = |world: &mut World| {
            if let Body::Camera(body) = &mut world.part(CAMERA).body {
                body.lens = lens.clone();
            }
        };
        let (why, camera) = after(&change, CAMERA);
        assert!(why.contains(expected), "{why}");
        assert_eq!(camera, Camera::default());
    }
    // A layer that cannot be calculated does nothing, and what it moves is there all the same.
    let mut world = World::new();
    let motion = world.0.motions.values_mut().next().unwrap();
    motion.takes[0].layers[0].mode = "later".into();
    let all = world.at(None, at(1.0));
    assert_eq!((all.left_out.len(), all.left_out[0].0), (1, world.id(BOX)));
    assert!(all.left_out[0].1.contains("not known here"));
    assert!(near(world.ask(BOX, 1.0).p, [-10.0, 0.7, 0.0]));
    // One with a color that cannot be read is there all the same.
    let mut world = World::new();
    let paint = r#"{"main":{"base":{"base_color":{"space":"?","v":[1,0,0]}}}}"#;
    world.entity(BOX).materials = Json::read(paint, 1).unwrap().to().unwrap();
    let all = world.at(None, at(1.0));
    assert_eq!(
        all.moment.all().nth(BOX).unwrap().surface,
        kino_frame::Surface::default()
    );
    assert!(all.left_out[0].1.contains("so it is grey"));
    // With a path nobody looks at the position without one.
    let mut world = World::new();
    keys(&mut world);
    assert_eq!(world.at(None, at(1.0)).left_out, []);
    // A camera that is none, and one that stands somewhere else.
    let why = "it is not a camera in this scene";
    let all = world.at(Some(BOX), at(1.0));
    assert_eq!(all.left_out, [(world.id(BOX), why.into())]);
    world.0.placements.values_mut().nth(CAMERA).unwrap().0 = SceneId::default();
    let all = world.at(Some(CAMERA), at(1.0));
    assert_eq!(all.left_out, [(world.id(CAMERA), why.into())]);
    assert_eq!(all.numbers.len(), 4);
}

#[test]
fn a_picture_says_from_where_it_was_taken() {
    let mut world = World::new();
    assert_eq!(world.at(None, at(1.0)).camera, None);
    // Written like this it has another length than 1, and stays as it is.
    world.placement(CAMERA).at.q = Value::Fixed(Turn::Quat([0.0, 0.1, 0.0, 0.3]));
    world.entity(CAMERA).pivot = [0.0, 1.0, 0.0];
    let is = world.at(Some(CAMERA), at(1.0));
    let (view, camera) = (is.camera.unwrap(), is.moment.camera);
    assert_eq!((view.p, view.q), (camera.place.at, [0.0, 0.1, 0.0, 0.3]));
    // One that looks along its path is turned by it.
    let points = [([0.0; 3], Some(0.0)), ([5.0, 1.0, 3.0], Some(2.0))];
    world.moves(CAMERA, &points, Some(Along::default()));
    let is = world.at(Some(CAMERA), at(1.0));
    let (view, camera) = (is.camera.unwrap(), is.moment.camera.place.turn.columns());
    let again = Quat(view.q).to_mat3().unwrap().columns();
    let other = camera.iter().flatten().zip(again.iter().flatten());
    assert!(other.into_iter().all(|(a, b)| (a - b).abs() < 1e-6));
}

#[test]
fn a_moment_that_is_not_later_only_bends_the_path() {
    let mut world = World::new();
    let ([a, b, c], hill) = (
        [[0.0; 3], [4.0, 0.0, 0.0], [8.0, 0.0, 0.0]],
        [2.0, 2.0, 0.0],
    );
    let mut asked = |times: [Option<f64>; 4]| {
        let points: Vec<_> = [a, hill, b, c].into_iter().zip(times).collect();
        world.moves(BOX, &points, None);
        [1.0, 1.7, 2.6, 3.0, 9.0].map(|t| world.ask(BOX, t))
    };
    let wrong = asked([Some(1.0), Some(1.0), Some(3.0), Some(2.0)]);
    assert_eq!(wrong, asked([Some(1.0), None, Some(3.0), None]));
    assert_eq!((wrong[0].p, wrong[4].p), (a, b));
    // Without any moment nothing moves it.
    assert_eq!(asked([None; 4])[4].p, [-10.0, 0.7, 0.0]);
}

#[test]
fn the_numbers_say_which_placement_a_thing_is() {
    let mut world = World::new();
    let numbers = |world: &World| {
        let all = world.at(None, at(2.0));
        let things = all.moment.all();
        let ids = things.map(|thing| (thing.number, all.numbers[thing.number as usize]));
        (ids.collect::<Vec<_>>(), all.numbers.len())
    };
    let expected = [0, 1, 2].map(|number| (number, world.id(number as usize)));
    assert_eq!(numbers(&world), (expected.to_vec(), 5));
    world.placement(BOX).order = Order::parse("zzzzzzzzzzzzzzzzzzzzzzzzzzz").unwrap();
    assert_eq!(numbers(&world), (expected.to_vec(), 5));
    // Two of one entity are one shape, and with another measure it is another one.
    let all = world.at(None, at(2.0));
    let keys = |all: &SceneMoment| [0, 1, 2].map(|i| all.moment.all().nth(i).unwrap().mesh);
    world.placement(BALL).entity = world.placement(BOX).entity;
    let same = world.at(None, at(2.0));
    assert_eq!(
        (keys(&same)[2], same.all_shapes().count()),
        (keys(&all)[1], 2)
    );
    let Body::Box(body) = &mut world.part(BOX).body else {
        panic!()
    };
    body.params.size = Value::Fixed([2.0, 1.4, 4.3]);
    assert!(!keys(&all).contains(&keys(&world.at(None, at(2.0)))[1]));
}

/// Two that go 10 m in 10 seconds, the one straight ahead and the other to the side and along
/// its path, and one that stays.
#[test]
fn it_says_how_much_another_formula_changes() {
    let mut world = World::new();
    let still = world.differs(1);
    assert_eq!((still.far, still.at, still.moved), (0.0, None, 0));
    for (_, placement) in world.0.placements.values_mut() {
        placement.at.p = Value::Fixed([0.0; 3]);
    }
    world.0.motions.clear();
    let ids: Vec<_> = world.0.placements.keys().copied().collect();
    for id in &ids[3..] {
        world.0.placements.remove(id);
    }
    let nothing = world.differs(2);
    assert_eq!((nothing.of, nothing.moved, nothing.at), (0, 0, None));

    let ends = |end| [([0.0; 3], Some(0.0)), (end, Some(10.0))];
    world.moves(1, &ends([10.0, 0.0, 0.0]), None);
    world.moves(2, &ends([0.0, 0.0, 10.0]), Some(Along::default()));
    let before = world.0.to_files();
    let is = world.differs(2);
    assert_eq!((is.moved, is.of, is.turn), (2, 3, 0.0));
    // The most of 3x² - 2x³ - x is at 1/2 - √3/6, and as much at 1/2 + √3/6.
    assert!((is.far - 0.9622).abs() < 0.0005, "{is:?}");
    let at = is.at.unwrap();
    let seconds = at.time.flicks() as f64 / FLICKS_PER_SECOND as f64;
    assert!((seconds - 2.113).abs() < 1.0 / 24.0, "{is:?}");
    assert_eq!((at.placement, at.scene), (ids[1], world.scene()));
    assert!(world.0.to_files() == before);

    // Around a corner it is somewhere else, so it also looks somewhere else.
    let corner = [
        ([0.0; 3], Some(0.0)),
        ([5.0, 0.0, 0.0], None),
        ([5.0, 0.0, 5.0], Some(10.0)),
    ];
    world.moves(2, &corner, Some(Along::default()));
    let is = world.differs(2);
    assert!(is.turn > 1.0 && is.turn < 90.0, "{is:?}");
    assert_eq!(is.turn_at.unwrap().placement, ids[2]);
}
