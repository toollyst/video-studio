//! What stands on the ground, whatever that is.

use std::time::Instant;

use kino_document::{Files, PlacementId, Project, SceneId};
use kino_evaluate::{Axes, SceneMoment, apply, evaluate_scene, side_of, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, add, cross, unit};

use crate::tests::World;
use crate::tests::random::Dice;
use crate::tests::value::world;
use crate::{Code, run_file};

const SECOND: i64 = FLICKS_PER_SECOND;

pub fn between(dice: &mut Dice, from: f64, to: f64) -> f64 {
    from + (to - from) * dice.below(1 << 30) as f64 / f64::from(1 << 30)
}

/// One of each shape, and a scene in which something can stand.
const SHAPES: &str = r#"seed 1767225600000
film = film.create {"name":"Film"}
set = scene.create {"name":"S","locationName":"L"}
box = entity.create {"name":"Box","kind":"shape","body":{"shape":"box","params":{"size":[1,2,3]}}}
round = entity.create {"name":"Round","kind":"shape","body":{"shape":"box","params":{"size":[1,2,3],"round":0.3}}}
ball = entity.create {"name":"Ball","kind":"shape","body":{"shape":"ball","params":{"radius":0.7}}}
plane = entity.create {"name":"Plane","kind":"shape","body":{"shape":"plane","params":{"size":[1,2]}}}
can = entity.create {"name":"Cylinder","kind":"shape","body":{"shape":"cylinder"}}
cone = entity.create {"name":"Cone","kind":"shape","body":{"shape":"cone"}}
pill = entity.create {"name":"Capsule","kind":"shape","body":{"shape":"capsule"}}
stairs = entity.create {"name":"Stairs","kind":"shape","body":{"shape":"stairs","params":{"size":[4,3,6],"steps":9}}}
ramp = entity.create {"name":"Ramp","kind":"shape","body":{"shape":"ramp","params":{"size":[4,3,6]}}}
camera = entity.create {"name":"Camera","kind":"camera"}
"#;

pub struct Stage {
    pub world: World,
    pub scene: SceneId,
    count: usize,
}

impl Stage {
    pub fn new() -> Self {
        let ran = run_file(&Files::new(), SHAPES).unwrap_or_else(|why| panic!("{why:?}"));
        let world = world(&ran.files);
        let scene = *world.project.scenes.keys().next().unwrap();
        Self {
            world,
            scene,
            count: 0,
        }
    }

    pub fn go(&mut self, name: &str, args: &str) {
        let done = self.world.run(name, args);
        done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
    }

    /// Puts one of these there. `more` is how it is turned and how large it is.
    pub fn put(&mut self, name: &str, p: [f64; 3], more: &str) -> PlacementId {
        let mut entities = self.world.project.entities.values();
        let entity = entities.find(|one| one.name == name).unwrap().id;
        self.count += 1;
        let (id, scene) = (format!("pl_{:026}", self.count), self.scene);
        let args = format!(r#""id":"{id}","scene":"{scene}","entity":"{entity}","p":{p:?}{more}"#);
        self.go("placement.drop", &format!("{{{args}}}"));
        PlacementId::parse(&id).unwrap()
    }

    pub fn attach(&mut self, one: PlacementId, to: PlacementId) {
        let args = format!(r#"{{"placement":"{one}","parent":"{to}"}}"#);
        self.go("placement.setParent", &args);
    }

    /// It is there at this second.
    pub fn point(&mut self, dice: &mut Dice, one: PlacementId, second: i64, p: [f64; 3]) {
        let [take, layer, point, start] = ["tk", "ly", "pt", "pt"].map(|kind| dice.id(kind));
        let ids = format!(r#""take":{take},"layer":{layer},"point":{point},"start":{start}"#);
        let t = second * SECOND;
        let args = format!(r#"{{"placement":"{one}","t":{t},"p":{p:?},{ids}}}"#);
        self.go("motion.setPointAt", &args);
    }

    /// Whose place was changed, and why others stayed.
    fn lower(&mut self, these: &[PlacementId], t: i64) -> (usize, Vec<(PlacementId, String)>) {
        let these: Vec<_> = these.iter().map(|id| format!("\"{id}\"")).collect();
        let args = format!(r#"{{"placements":[{}],"t":{t}}}"#, these.join(","));
        let touched = self.world.run("placement.toGround", &args).unwrap();
        let left = self.world.history.take_left().into_iter();
        let left = left.map(|one| {
            assert_eq!(one.what, "ground");
            (one.placement, one.why)
        });
        (touched.len(), left.collect())
    }

    fn at(&self, t: i64) -> SceneMoment {
        evaluate_scene(&self.world.project, self.scene, None, Time::from_flicks(t))
    }

    fn high(&self, id: PlacementId, t: i64) -> f64 {
        let is = whereabouts(&self.world.project, id, Time::from_flicks(t));
        (is.unwrap().p[1] * 1e5).round() / 1e5
    }
}

fn above(project: &Project, id: PlacementId) -> Option<PlacementId> {
    let parent = project.placements[&id].1.parent.as_ref();
    parent.map(|parent| parent.placement)
}

/// Every triangle of one of them in the world, with the way out of it.
fn triangles(is: &SceneMoment, id: PlacementId) -> Vec<([[f64; 3]; 3], [f64; 3])> {
    let mut found = Vec::new();
    for thing in is.moment.all().filter(|thing| thing.seen) {
        if is.numbers[thing.number as usize] != id {
            continue;
        }
        let mesh = is.shape(thing.mesh).unwrap().drawn().mesh;
        let turn: Axes = thing.place.turn.columns();
        let place = |at: u32| {
            let p = mesh.points[at as usize].map(f64::from);
            add(thing.place.at, apply(&turn, p))
        };
        let mirrored = kino_math::dot(turn[0], cross(turn[1], turn[2])) < 0.0;
        for three in &mesh.triangles {
            let [a, b, c] = three.map(place);
            let (ab, ac) = (kino_math::subtract(b, a), kino_math::subtract(c, a));
            let out = cross(ab, ac).map(|x| if mirrored { -x } else { x });
            found.push(([a, b, c], unit(out).unwrap_or_default()));
        }
    }
    found
}

/// How high a triangle is over a place on the map, and nothing when it is not there.
fn height([a, b, c]: [[f64; 3]; 3], [x, z]: [f64; 2]) -> Option<f64> {
    let side = |p: [f64; 3], q: [f64; 3]| (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]);
    let [u, v, w] = [side(b, c), side(c, a), side(a, b)];
    let all = u + v + w;
    let is_in = [u, v, w].iter().all(|x| x * all.signum() >= -1e-9);
    (all.abs() > 1e-12 && is_in).then(|| (a[1] * u + b[1] * v + c[1] * w) / all)
}

/// How high the lowest of these is, the middle of that on the map, and the uppermost.
fn foot(all: &[([[f64; 3]; 3], [f64; 3])]) -> ([f64; 3], f64) {
    let points = || all.iter().flat_map(|(three, _)| three);
    let far = |i: usize| {
        points().fold([f64::INFINITY, f64::NEG_INFINITY], |[least, most], p| {
            [least.min(p[i]), most.max(p[i])]
        })
    };
    let [low, top] = far(1);
    let wide = [0, 1, 2].map(|i| far(i)[1] - far(i)[0]);
    let near = wide.into_iter().fold(0.0, f64::max) * 1e-5;
    let lowest = || points().filter(|p| p[1] <= low + near);
    let middle = |i: usize| {
        let least = lowest().map(|p| p[i]).fold(f64::INFINITY, f64::min);
        (least + lowest().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max)) / 2.0
    };
    ([middle(0), low, middle(2)], top)
}

/// Slopes, stairs and one storey over the other, turned, squashed and mirrored, and over them so
/// many of all shapes.
fn full(dice: &mut Dice, count: usize) -> (Stage, Vec<PlacementId>) {
    let mut stage = Stage::new();
    stage.put("Plane", [0.0; 3], r#","s":[60,1,30]"#);
    for (y, s) in [(3.0, 4.0), (6.0, 2.5)] {
        stage.put("Box", [0.0, y, 0.0], &format!(r#","s":[{s},0.1,{s}]"#));
    }
    for n in 0..24 {
        let name = ["Ramp", "Stairs", "Ball", "Box"][n % 4];
        let p = [
            between(dice, -20.0, 20.0),
            between(dice, -1.0, 1.0),
            between(dice, -20.0, 20.0),
        ];
        let q = [0; 4].map(|_| between(dice, -0.2, 0.2));
        let q = [q[0], q[1] * 5.0, q[2], 1.0];
        let s = [0; 3].map(|_| between(dice, 0.6, 2.0));
        let mirror = if n % 5 == 0 { -1.0 } else { 1.0 };
        let s = [s[0] * mirror, s[1], s[2]];
        stage.put(name, p, &format!(r#","q":{q:?},"s":{s:?}"#));
    }
    let names = "Box Round Ball Plane Cylinder Cone Capsule Stairs Ramp";
    let names: Vec<_> = names.split(' ').collect();
    let mut all = Vec::new();
    for n in 0..count {
        let p = [
            between(dice, -20.0, 20.0),
            between(dice, -0.5, 9.0),
            between(dice, -20.0, 20.0),
        ];
        let q = match n % 3 {
            0 => [0.0, between(dice, -1.0, 1.0), 0.0, 1.0],
            _ => [0; 4].map(|_| between(dice, -1.0, 1.0)),
        };
        let s = [0; 3].map(|_| {
            let size = between(dice, 0.1, 0.8);
            if dice.below(6) == 0 { -size } else { size }
        });
        let one = stage.put(
            names[n % names.len()],
            p,
            &format!(r#","q":{q:?},"s":{s:?}"#),
        );
        // Some go along with the one before, and some of these are chosen too.
        if n % 7 == 6 {
            stage.attach(one, all[n - 1]);
        }
        if n % 5 == 4 {
            let p = [between(dice, -20.0, 20.0), between(dice, 0.0, 9.0), 0.0];
            stage.point(dice, one, 2, p);
        }
        all.push(one);
    }
    (stage, all)
}

#[test]
fn everything_stands_on_what_is_right_under_it() {
    let mut dice = Dice(49);
    let (mut stands, mut inside, mut air) = (0, 0, 0);
    for _ in 0..4 {
        let (mut stage, all) = full(&mut dice, 100);
        let chosen: Vec<_> = all.iter().copied().filter(|_| dice.below(9) > 0).collect();
        let before = stage.world.project.to_files();
        let (_, left) = stage.lower(&chosen, SECOND);
        let project = &stage.world.project;
        let is = stage.at(SECOND);
        let every: Vec<_> = project.placements.keys().copied().collect();
        let mut goes = Vec::new();
        for id in &every {
            let row = std::iter::successors(Some(*id), |id| above(project, *id));
            goes.push((*id, row.filter(|id| chosen.contains(id)).last()));
        }
        let of = |root: Option<PlacementId>| {
            let its = goes.iter().filter(|(_, with)| *with == root);
            its.flat_map(|(id, _)| triangles(&is, *id))
                .collect::<Vec<_>>()
        };
        let ground = of(None);
        for (root, _) in goes.iter().filter(|(id, with)| Some(*id) == *with) {
            let ([x, low, z], top) = foot(&of(Some(*root)));
            let under = ground.iter().filter_map(|(three, out)| {
                // Where two of them meet, both are there.
                Some((height(*three, [x, z])?, out[1]))
            });
            let under: Vec<_> = under.collect();
            let middle = (low + top) / 2.0;
            if left.iter().any(|(id, _)| id == root) {
                assert!(
                    under.iter().all(|(at, _)| *at > middle),
                    "{root} {low} {under:?}"
                );
                air += 1;
                continue;
            }
            let gap = under.iter().map(|(at, _)| (at - low).abs());
            let gap = gap.fold(f64::INFINITY, f64::min);
            assert!(gap < 1e-4, "{root} {gap} {low} {under:?}");
            let clear = under
                .iter()
                .all(|(at, _)| *at <= low + 1e-4 || *at >= middle);
            assert!(clear, "{root} {low} {middle} {under:?}");
            // It is not sunk into something out of which it looks.
            let mut over: Vec<_> = under.iter().filter(|(at, _)| *at > middle).collect();
            over.sort_by(|a, b| a.0.total_cmp(&b.0));
            let first = over.first().is_none_or(|(at, out)| *out < 0.0 || *at > top);
            inside += usize::from(over.first().is_some_and(|(_, out)| *out > 0.0));
            assert!(first, "{root} {low} {top} {under:?}");
            stands += 1;
        }
        // Once more changes nothing, and it goes back to where it was.
        assert_eq!(stage.lower(&chosen, SECOND).0, 0);
        stage.go("history.undo", "{}");
        assert!(stage.world.project.to_files() == before);
    }
    println!("{stands} stand, {inside} of them in something, and {air} hang in the air");
    assert!(
        stands > 250 && inside > 0 && air > 0,
        "{stands} {inside} {air}"
    );
}

#[test]
fn it_comes_out_of_what_it_is_sunk_into_and_stays_in_a_room() {
    let mut stage = Stage::new();
    let mut dice = Dice(1);
    stage.put("Plane", [0.0; 3], r#","s":[60,1,30]"#);
    let table = stage.put("Box", [0.0, 1.0, 0.0], "");
    // High, half in the floor, nearly all in it, in the table, and right on it. The table is from
    // 0 to 2 meters high, and the ball 0.7 to all sides.
    for (p, to) in [
        ([5.0, 4.0, 0.0], 0.7),
        ([5.0, 0.0, 0.0], 0.7),
        ([5.0, -0.6, 0.0], 0.7),
        ([0.0, 9.0, 0.0], 2.7),
        ([0.0, 1.9, 0.0], 2.7),
        ([0.0, 1.31, 0.0], 2.7),
        ([0.0, 2.7, 0.0], 2.7),
        // All of it is in there, and that is its room.
        ([0.0, 1.2, 0.0], 0.7),
        // Right beside it.
        ([0.51, 1.5, 0.0], 0.7),
    ] {
        let ball = stage.put("Ball", p, "");
        let (_, left) = stage.lower(&[ball], 0);
        assert_eq!((stage.high(ball, 0), left), (to, vec![]), "{p:?}");
        stage.go("placement.delete", &format!(r#"{{"placement":"{ball}"}}"#));
    }
    // With nothing under it, and when all of it is under the floor.
    for p in [[400.0, 3.0, 0.0], [5.0, -0.8, 0.0]] {
        let ball = stage.put("Ball", p, "");
        let (touched, left) = stage.lower(&[ball], 0);
        assert_eq!((touched, left.len(), stage.high(ball, 0)), (0, 1, p[1]));
        assert_eq!(left[0], (ball, "there is nothing under it".into()));
    }
    // What has no shape stands on its own point, and what is attached reaches further down.
    let camera = stage.put("Camera", [5.0, 1.6, 3.0], "");
    stage.lower(&[camera], 0);
    assert_eq!(stage.high(camera, 0), 0.0);
    let ball = stage.put("Ball", [9.0, 5.0, 0.0], "");
    let below = stage.put("Ball", [9.0, 3.0, 0.0], "");
    stage.attach(below, ball);
    stage.lower(&[below, ball], 0);
    assert_eq!([ball, below].map(|id| stage.high(id, 0)), [2.7, 0.7]);
    // Alone the lower one goes in what is turned and twice as large there.
    stage.go(
        "placement.rotate",
        &format!(r#"{{"placement":"{ball}","e":[20,30,40]}}"#),
    );
    stage.go(
        "placement.scale",
        &format!(r#"{{"placement":"{ball}","s":[2,2,2]}}"#),
    );
    stage.lower(&[below], 0);
    assert_eq!(stage.high(ball, 0), 2.7);
    // A turned ball stands on one of its corners.
    assert!((1.39..=1.4).contains(&stage.high(below, 0)));
    // A path comes along, and it is at that moment that it stands there.
    let ball = stage.put("Ball", [5.0, 3.0, 0.0], "");
    stage.point(&mut dice, ball, 2, [5.0, 8.0, 0.0]);
    stage.lower(&[ball], 2 * SECOND);
    assert_eq!([0, 2].map(|t| stage.high(ball, t * SECOND)), [-4.3, 0.7]);
    // What follows something is where that says.
    let [take, layer] = ["tk", "ly"].map(|kind| dice.id(kind));
    let ids = format!(r#""take":{take},"layer":{layer}"#);
    let args = format!(r#"{{"placement":"{camera}","target":"{ball}",{ids}}}"#);
    stage.go("camera.follow", &args);
    let (touched, left) = stage.lower(&[camera, table], 0);
    assert_eq!((touched, left.len()), (0, 1));
    assert_eq!(left[0], (camera, "what it follows says where it is".into()));
    // Those of two scenes have nothing to do with each other.
    let location = *stage.world.project.locations.keys().next().unwrap();
    let id = "sc_00000000000000000000000001";
    let args = format!(r#"{{"id":"{id}","name":"T","location":"{location}"}}"#);
    stage.go("scene.create", &args);
    stage.scene = SceneId::parse(id).unwrap();
    let far = stage.put("Ball", [0.0; 3], "");
    let args = format!(r#"{{"placements":["{far}","{ball}"]}}"#);
    let refused = stage.world.run("placement.toGround", &args).unwrap_err();
    assert_eq!(refused.code, Code::BadValue);
}

#[test]
fn the_side_of_something_is_told_by_its_front() {
    let z = [0.0, 0.0, 1.0];
    for (way, side) in [
        (z, "front"),
        ([0.0, 0.0, -1.0], "back"),
        ([0.0, 1.0, 0.1], "top"),
        ([0.0, -1.0, 0.1], "bottom"),
        // Whoever looks along z has x at the left hand.
        ([1.0, 0.1, 0.1], "left"),
        ([-1.0, 0.1, 0.1], "right"),
    ] {
        assert_eq!(side_of(way, z), side);
    }
    let x = [1.0, 0.0, 0.0];
    assert_eq!(
        [x, z, [0.0, 0.0, -1.0]].map(|way| side_of(way, x)),
        ["front", "right", "left"]
    );
}

/// `nice -n -20 cargo nextest run -p kino_commands --release --run-ignored only --no-capture ground`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn ten_thousand_go_to_the_ground_at_once() {
    let (mut stage, all) = full(&mut Dice(5), 10_000);
    let start = Instant::now();
    let (touched, left) = stage.lower(&all, SECOND);
    println!("{touched} in {:?}, {} stay", start.elapsed(), left.len());
    assert!(touched > 8000 && start.elapsed().as_millis() < 1000);
}
