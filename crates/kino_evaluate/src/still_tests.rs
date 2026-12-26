//! What stands still is calculated once, and nothing that comes out says so.

use std::sync::Arc;
use std::time::Instant;

use kino_document::{
    Body, Change, Entity, EntityId, Field, Json, Layer, Motion, Parent, Place, Placement,
    PlacementId, Project, Scene, SceneId, Step, Take, Value,
};
use kino_math::Time;

use crate::stack_tests::{layer, layers};
use crate::tests::{BALL, BOX, CAMERA, Dice, World, at, bits};
use crate::{Kept, SceneMoment, StillNeeds};

const RED: &str = r#"{"main":{"base":{"base_color":{"space":"srgb","v":[1,0,0]}}}}"#;
const PATH: &str = r#","position":{"path":{"points":[{"id":"pt_00000000000000000000000001","p":[1,2,3],"t":0},{"id":"pt_00000000000000000000000002","p":[4,1,0],"t":1411200000}]}}"#;
const BENDS: &str = r#","position":{"path":{"points":[{"id":"pt_00000000000000000000000001","p":[1,2,3]},{"id":"pt_00000000000000000000000002","p":[4,1,0]}]}}"#;

/// What only a camera stands on: a hand that shakes.
const SHAKES: &str = r#","rig":{"hand":[{"kind":"shake","values":{"size":1,"roll":5}}]}"#;

pub fn json<T: Field + Default + 'static>(text: &str) -> T {
    Json::read(text, 1).unwrap().to().unwrap()
}

pub fn looks_at(id: PlacementId) -> String {
    format!(r#","facing":{{"at":{{"target":{{"placement":"{id}"}}}}}}"#)
}

fn keys(field: &str, all: [&str; 2]) -> String {
    let [a, b] = all;
    let keys = format!(r#"[{{"t":0,"v":{a}}},{{"t":1411200000,"v":{b}}}]"#);
    format!(r#","channels":[{{"field":"{field}","keys":{keys}}}]"#)
}

fn entity(id: EntityId, kind: &str, body: &str, materials: &str) -> Entity {
    Entity {
        id,
        kind: kind.into(),
        body: Body::of(kind, Json::read(body, 1).unwrap()).unwrap(),
        materials: json(materials),
        ..Entity::default()
    }
}

pub fn on(placement: PlacementId) -> Option<Parent> {
    Some(Parent {
        placement,
        ..Parent::default()
    })
}

fn motion(placement: PlacementId, layer: Layer) -> Motion {
    let (mut take, usual) = (Take::default(), Motion::default());
    take.layers.push(layer);
    Motion {
        placement,
        takes: vec![take],
        ..usual
    }
}

/// Everything counts as moving, as if nobody had ever asked what stands still.
fn all_moving() -> Kept {
    let mut kept = Kept::default();
    kept.all_move = true;
    kept
}

/// What is kept says the same as nothing, and as one for whom nothing stands still.
fn check(
    kept: &mut Kept,
    (project, scene): (&Project, SceneId),
    camera: Option<PlacementId>,
    t: Time,
    why: &str,
) -> SceneMoment {
    let see = |kept: &mut Kept| kept.evaluate_scene(project, scene, camera, t);
    let is = see(kept);
    let [new, moving] = [Kept::default(), all_moving()].map(|mut kept| see(&mut kept));
    assert!(moving.moment.still.is_empty() && *moving.still == StillNeeds::default());
    assert_eq!(bits(&is), bits(&new), "{why}");
    assert_eq!(bits(&is), bits(&moving), "{why}");
    let split = |is: &SceneMoment| (is.moment.things.len(), is.moment.still.len());
    assert_eq!(split(&is), split(&new), "{why}");
    let pictures = kino_math::set(is.all_pictures().map(crate::Picture::key));
    assert_eq!(pictures.len(), is.all_pictures().count(), "{why}");
    is
}

/// Writes another record in the place of one, or takes it away.
pub fn put(project: &Project, at: Place, is: Option<Json>) -> Vec<Change> {
    let there = project.record(&at).map(|_| Change::Delete { at });
    let new = is.map(|is| Change::Create { at, is });
    there.into_iter().chain(new).collect()
}

/// Makes all of them, and gives those that undo it.
pub fn apply(project: &mut Project, all: Vec<Change>) -> Vec<Change> {
    let back = all.into_iter().map(|one| project.apply(one).unwrap());
    let mut back: Vec<_> = back.collect();
    back.reverse();
    back
}

fn some_layer(dice: &mut Dice, other: PlacementId) -> Layer {
    let mut rest = [PATH, BENDS, "", ""][dice.below(4) as usize].to_string();
    rest += &match dice.below(5) {
        0 | 1 => looks_at(other),
        2 => r#","facing":{"along":{}}"#.into(),
        _ => String::new(),
    };
    rest += &match dice.below(8) {
        0 => keys("at.s", ["[1,1,1]", "[3,1,0.5]"]),
        1 => keys("show.picture", ["true", "false"]),
        2 => keys("materials.main.base.base_metalness", ["0", "1"]),
        _ => String::new(),
    };
    rest += ["", "", "", SHAKES][dice.below(4) as usize];
    rest += ["", "", "", "", r#","on":false"#, r#","solo":true"#][dice.below(6) as usize];
    rest += ["", "", "", r#","mask":["a"]"#, r#","from":"rule""#][dice.below(5) as usize];
    let fades = r#"{"keys":[{"t":0,"v":0},{"t":1411200000,"v":1}]}"#;
    let weight = ["1", "1", "0.5", "0", fades, r#"{"f":"t"}"#][dice.below(6) as usize];
    let mode = ["over", "over", "add", "later"][dice.below(4) as usize];
    layer(mode, weight, None, &rest)
}

/// One of all that somebody can do to a scene, also what no command would.
pub fn some_change(project: &Project, scene: SceneId, dice: &mut Dice) -> (usize, Vec<Change>) {
    let ids: Vec<PlacementId> = project.placements.keys().copied().collect();
    let entities: Vec<EntityId> = project.entities.keys().copied().collect();
    let [id, other] = [(); 2].map(|()| ids[dice.below(ids.len() as u64) as usize]);
    let kind = entities[dice.below(entities.len() as u64) as usize];
    let mut is = project.placements[&id].1.clone();
    let mut made = project.entities[&kind].clone();
    let what = dice.below(16) as usize;
    let (here, moves) = (Place::Placement(scene, id), Place::Motion(scene, id));
    let mut all = Vec::new();
    match what {
        0 => is.at.p = Value::Fixed(dice.place(5.0)),
        1 | 2 => is.parent = on(other).filter(|_| dice.below(4) > 0),
        3 => is.show.picture = !is.show.picture,
        4 => is.entity = kind,
        5 if ids.len() > 8 => return (what, put(project, here, None)),
        5 | 6 => {
            is.id = PlacementId::new(dice.below(1 << 40), [3; 10]);
            let at = Place::Placement(scene, is.id);
            return (what, put(project, at, Some(is.write())));
        }
        7 => {
            let materials = [
                RED,
                "{}",
                r#"{"main":{"maps":{"base_color":{"asset":"9f"}}}}"#,
                r#"{"main":{"base":{"coat_weight":{"keys":[{"t":0,"v":0},{"t":1411200000,"v":1}]}}}}"#,
            ];
            made.materials = json(materials[dice.below(4) as usize]);
            return (what, put(project, Place::Entity(kind), Some(made.write())));
        }
        8 => {
            let size = [
                r#"[1,2,3]"#,
                r#"{"keys":[{"t":0,"v":[1,1,1]},{"t":705600000,"v":[2,1,1]}]}"#,
            ];
            let size = size[dice.below(2) as usize];
            let body = format!(r#"{{"shape":"box","params":{{"size":{size}}}}}"#);
            (made.kind, made.body) = ("shape".into(), Body::of("shape", json(&body)).unwrap());
            return (what, put(project, Place::Entity(kind), Some(made.write())));
        }
        9 => {
            let mut settings = project.settings.clone();
            let way = ["facing", "progress"][dice.below(2) as usize];
            settings.calc = settings.calc.with(way, 1 + dice.below(2) as i64);
            let (at, path) = (Place::Project, vec![Step::Field("calc")]);
            let to = Some(settings.calc.write());
            return (what, vec![Change::Set { at, path, to }]);
        }
        10 => {
            let mut is = project.scenes[&scene].clone();
            is.sky = json(["{}", r#"{"kind":"color"}"#][dice.below(2) as usize]);
            return (what, put(project, Place::Scene(scene), Some(is.write())));
        }
        11 => {
            let Some(mut motion) = project.motions.get(&(scene, id)).cloned() else {
                return (what, all);
            };
            // Another take, or a layer that is off now or is not any more.
            if dice.below(2) == 0 {
                let mut takes = motion.takes.iter().map(|take| take.id);
                let not = takes.rfind(|id| Some(*id) != motion.active);
                motion.active = not;
            } else if let Some(layer) = motion.takes.iter_mut().flat_map(|is| &mut is.layers).last()
            {
                layer.on = !layer.on;
            }
            return (what, put(project, moves, Some(motion.write())));
        }
        12 => return (what, put(project, moves, None)),
        _ => {
            let mut motion = motion(id, some_layer(dice, other));
            for n in 1..1 + dice.below(3) {
                let mut take = motion.takes[0].clone();
                take.id = kino_document::TakeId::new(n, [0; 10]);
                take.layers.push(some_layer(dice, other));
                motion.takes.push(take);
            }
            return (what, put(project, moves, Some(motion.write())));
        }
    }
    all.extend(put(project, here, Some(is.write())));
    (what, all)
}

#[test]
fn nobody_can_tell_what_was_kept_after_any_change() {
    let (mut dice, mut kept) = (Dice(39), Kept::default());
    let (mut still, mut moving, mut around, mut same) = (0, 0, 0, 0);
    let mut done = [0; 19];
    for _ in 0..20 {
        let World(mut project) = World::new();
        let scene = *project.scenes.keys().next().unwrap();
        let (mut back, mut forth) = (Vec::new(), Vec::new());
        for _ in 0..170 {
            // What somebody looks at is not always what came last.
            for _ in 0..1 + dice.below(3) / 2 {
                let (from, to, n) = match dice.below(8) {
                    0 => (&mut back, &mut forth, 16),
                    1 => (&mut forth, &mut back, 17),
                    _ => {
                        let (what, all) = some_change(&project, scene, &mut dice);
                        done[what] += usize::from(!all.is_empty());
                        back.push(apply(&mut project, all));
                        forth.clear();
                        continue;
                    }
                };
                if let Some(all) = from.pop() {
                    to.push(apply(&mut project, all));
                    done[n] += 1;
                }
            }
            if dice.below(3) == 0 {
                project.check();
                done[18] += 1;
            }
            let ids: Vec<_> = project.placements.keys().copied().collect();
            let camera = ids[dice.below(ids.len() as u64) as usize];
            let was = kept.stills_made;
            let t = at(dice.part() * 2.5);
            let is = check(&mut kept, (&project, scene), Some(camera), t, "");
            still += is.moment.still.len();
            moving += is.moment.things.len();
            same += usize::from(kept.stills_made < was + is.moment.still.len());
            around += usize::from(is.left_out.iter().any(|(_, why)| why.contains("wait for")));
        }
    }
    assert!(done.iter().all(|count| *count > 50), "{done:?}");
    let counts = [still, moving, around, same];
    assert!(counts[..2].iter().all(|count| *count > 5000), "{counts:?}");
    assert!(counts[2..].iter().all(|count| *count > 500), "{counts:?}");
}

/// What is between two rings counts as being on one, until the second one is none any more. It
/// needs nothing of that one, and whoever looks at it says why it has no place.
#[test]
fn a_ring_that_ends_changes_what_it_waited_for() {
    let mut world = World::new();
    world.0.motions.clear();
    let scene = world.scene();
    let [a, b, c, d] = [0, BOX, BALL, CAMERA].map(|n| world.id(n));
    (world.placement(0).parent, world.placement(BOX).parent) = (on(a), on(a));
    world.placement(BALL).parent = on(c);
    world.placement(CAMERA).entity = world.placement(BOX).entity;
    for n in [BALL, CAMERA] {
        layers(&mut world, n, vec![layer("over", "1", None, &looks_at(b))]);
    }
    let mut kept = Kept::default();
    let mut see = |project: &Project| {
        let is = check(&mut kept, (project, scene), None, at(0.0), "ring");
        let mut said = is.left_out.into_iter();
        said.find(|(id, _)| *id == d).unwrap().1
    };
    let first = see(&world.0);
    let mut free = world.placement(BALL).clone();
    free.parent = None;
    let ends = put(&world.0, Place::Placement(scene, c), Some(free.write()));
    let back = apply(&mut world.0, ends);
    let along = first.replace("place, it", "place, it goes along with something else, it");
    assert!(first != along && see(&world.0) == along, "{first}");
    apply(&mut world.0, back);
    assert_eq!(see(&world.0), first);
}

#[test]
fn what_can_be_another_one_at_another_moment_moves() {
    let see = |change: &dyn Fn(&mut World)| {
        let mut world = World::new();
        world.0.motions.clear();
        change(&mut world);
        let (mut kept, scene) = (Kept::default(), world.scene());
        let is = check(&mut kept, (&world.0, scene), None, at(0.5), "");
        let things = is.moment.things.iter().map(|thing| thing.number as usize);
        (things.collect::<Vec<_>>(), is.moment.still.len())
    };
    let put = |world: &mut World, n: usize, weight: &str, rest: &str| {
        layers(world, n, vec![layer("over", weight, None, rest)]);
    };
    type Case<'a> = &'a dyn Fn(&mut World);
    let still: [Case; 5] = [
        &|_| (),
        &|world| put(world, BOX, "1", BENDS),
        &|world| put(world, BOX, "1", &looks_at(world.id(BALL))),
        // Two that look at each other.
        &|world| {
            put(world, BOX, "1", &looks_at(world.id(BALL)));
            put(world, BALL, "1", &looks_at(world.id(BOX)));
        },
        &|world| put(world, BOX, "1", &format!(r#"{PATH},"on":false"#)),
    ];
    for (n, change) in still.into_iter().enumerate() {
        assert_eq!(see(change), (vec![], 3), "{n}");
    }
    let wears = |world: &mut World, body: &str, materials: &str| {
        let id = world.0.placements[&world.id(BOX)].1.entity;
        let is = entity(id, "shape", body, materials);
        world.0.entities.insert(id, is);
    };
    let half = r#"{"keys":[{"t":0,"v":0},{"t":1411200000,"v":1}]}"#;
    let (cube, grows) = (r#"{"shape":"box"}"#, keys("at.s", ["[1,1,1]", "[2,2,2]"]));
    let shiny = keys("materials.main.base.base_metalness", ["0", "1"]);
    let size = r#"{"shape":"box","params":{"size":{"keys":[{"t":0,"v":[1,1,1]}]}}}"#;
    let shines = r#"{"main":{"base":{"emission_luminance":{"keys":[{"t":0,"v":1}]}}}}"#;
    let moves: [(Case, &[usize]); 10] = [
        (&|world| put(world, BOX, "1", PATH), &[BOX]),
        (&|world| put(world, BOX, "1", &grows), &[BOX]),
        (&|world| put(world, BOX, "1", &shiny), &[BOX]),
        (
            &|world| put(world, BOX, half, &looks_at(world.id(BALL))),
            &[BOX],
        ),
        (&|world| wears(world, size, "{}"), &[BOX]),
        (&|world| wears(world, cube, shines), &[BOX]),
        (
            &|world| {
                put(world, BOX, "1", PATH);
                world.placement(BALL).parent = on(world.id(BOX));
            },
            &[BOX, BALL],
        ),
        (
            &|world| {
                put(world, BOX, "1", PATH);
                world.placement(BALL).parent = on(world.id(BOX));
                world.placement(0).parent = on(world.id(BALL));
            },
            &[0, BOX, BALL],
        ),
        (
            &|world| {
                put(world, BOX, "1", PATH);
                put(world, BALL, "1", &looks_at(world.id(BOX)));
            },
            &[BOX, BALL],
        ),
        (
            &|world| {
                put(world, CAMERA, "1", SHAKES);
                world.placement(BALL).parent = on(world.id(CAMERA));
                put(world, BOX, "1", &looks_at(world.id(BALL)));
            },
            &[BOX, BALL],
        ),
    ];
    for (n, (change, wanted)) in moves.into_iter().enumerate() {
        assert_eq!(see(change), (wanted.to_vec(), 3 - wanted.len()), "{n}");
    }
}

/// So many shapes of other sizes that stand still, and some that move. When there are more than
/// a few, one in four goes along with one before it, and one in four looks at one.
pub fn crowd(still: u64, moving: u64) -> (Project, SceneId, Vec<PlacementId>) {
    let mut project = Project::default();
    let scene = SceneId::new(0, [0; 10]);
    project.scenes.insert(scene, Scene::default());
    let mut ids = Vec::new();
    for n in 0..still + moving {
        let (id, own) = (PlacementId::new(n, [1; 10]), EntityId::new(n, [1; 10]));
        let size = 0.5 + n as f64 / 1e4;
        let body = match n % 3 {
            0 => format!(r#"{{"shape":"box","params":{{"size":[{size},1,1]}}}}"#),
            1 => format!(r#"{{"shape":"ball","params":{{"radius":{size}}}}}"#),
            _ => format!(r#"{{"shape":"plane","params":{{"size":[{size},1]}}}}"#),
        };
        let is = entity(own, "shape", &body, RED);
        project.entities.insert(own, is);
        let mut is = Placement {
            id,
            entity: own,
            ..Placement::default()
        };
        is.at.p = Value::Fixed([n as f64, 0.5, 2.0]);
        let says = match n % 4 {
            _ if n >= still => PATH.to_string(),
            2 => {
                is.parent = on(ids[n as usize - 1]);
                String::new()
            }
            3 => looks_at(ids[n as usize - 3]),
            _ => String::new(),
        };
        if !says.is_empty() {
            let motion = motion(is.id, layer("over", "1", None, &says));
            project.motions.insert((scene, is.id), motion);
        }
        project.placements.insert(id, (scene, is));
        ids.push(id);
    }
    (project, scene, ids)
}

fn moved(project: &Project, scene: SceneId, id: PlacementId, x: f64) -> Vec<Change> {
    let mut is = project.placements[&id].1.clone();
    is.at.p = Value::Fixed([x, 1.0, 1.0]);
    put(project, Place::Placement(scene, id), Some(is.write()))
}

#[test]
fn only_what_changed_and_what_needs_it_is_calculated_again() {
    let (mut project, scene, ids) = crowd(10_000, 3);
    // 8 and 9 go along with 5. What would look at them or go along with them goes nowhere.
    for n in [8, 9] {
        project.placements.get_mut(&ids[n]).unwrap().1.parent = on(ids[5]);
    }
    let mut kept = Kept::default();
    let mut made = |project: &Project, t: f64| {
        let is = kept.evaluate_scene(project, scene, None, at(t));
        let new = Kept::default().evaluate_scene(project, scene, None, at(t));
        assert!(is == new && is.moment.things.len() == 3);
        std::mem::take(&mut kept.stills_made)
    };
    for n in [10, 11] {
        project.motions.remove(&(scene, ids[n]));
        project.placements.get_mut(&ids[n]).unwrap().1.parent = None;
    }
    assert_eq!(made(&project, 0.0), 10_000);
    assert_eq!(made(&project, 0.7), 0);
    for (n, wanted) in [(12, 2), (6, 1), (5, 4)] {
        let there = moved(&project, scene, ids[n], 3.0);
        let back = apply(&mut project, there);
        assert_eq!(made(&project, 0.7), wanted, "{n}");
        assert_eq!(made(&project, 1.2), 0);
        apply(&mut project, back);
        assert_eq!(made(&project, 1.2), wanted, "{n}");
    }
    // One that moves is calculated all the time anyway.
    let there = moved(&project, scene, ids[10_001], 3.0);
    apply(&mut project, there);
    assert_eq!(made(&project, 0.7), 0);
    // Held where it cannot be, and taken back before anybody looks.
    project.check();
    made(&project, 0.7);
    let mut own = project.placements[&ids[6]].1.clone();
    own.parent = on(ids[6]);
    let ring = put(&project, Place::Placement(scene, ids[6]), Some(own.write()));
    let back = apply(&mut project, ring);
    project.check();
    assert!(project.broken().iter().next().is_some());
    apply(&mut project, back);
    project.check();
    assert_eq!(made(&project, 0.7), 1);
    // A color, and one that is deleted with one that comes at once.
    let kind = Place::Entity(project.placements[&ids[6]].1.entity);
    let Place::Entity(id) = kind else { panic!() };
    let blue = entity(id, "shape", r#"{"shape":"ball"}"#, "{}");
    let blue = put(&project, kind, Some(blue.write()));
    apply(&mut project, blue);
    assert_eq!(made(&project, 0.7), 1);
    let mut new = project.placements[&ids[6]].1.clone();
    new.id = PlacementId::new(5, [9; 10]);
    let mut both = put(&project, Place::Placement(scene, ids[6]), None);
    let there = Place::Placement(scene, new.id);
    both.extend(put(&project, there, Some(new.write())));
    apply(&mut project, both);
    assert_eq!(made(&project, 0.7), 1);
}

#[test]
fn as_long_as_nothing_changes_it_is_the_same_that_is_given() {
    let (mut project, scene, ids) = crowd(100, 3);
    let mut kept = Kept::default();
    let mut see = |project: &Project, t: f64| kept.evaluate_scene(project, scene, None, at(t));
    let same = |a: &SceneMoment, b: &SceneMoment| {
        let needs = Arc::ptr_eq(&a.still, &b.still);
        let numbers = Arc::ptr_eq(&a.numbers, &b.numbers);
        [
            Arc::ptr_eq(&a.moment.still, &b.moment.still),
            needs,
            numbers,
        ]
    };
    let [a, b] = [0.3, 1.1].map(|t| see(&project, t));
    assert_eq!(same(&a, &b), [true; 3]);
    assert!(a.moment.things.len() == 3 && a.moment.things != b.moment.things);
    assert!(a.moment.things.iter().all(|thing| thing.number >= 100));
    let there = moved(&project, scene, ids[4], 3.0);
    apply(&mut project, there);
    assert_eq!(same(&b, &see(&project, 1.1)), [false, false, true]);
}

/// The suns, what is too far away, the grey boxes and one picture on two of them: each once
/// standing still before what moves, and once after it.
#[test]
fn it_is_put_together_in_the_order_of_the_ids() {
    let map = r#"{"main":{"maps":{"base_color":{"asset":"9f"}}}}"#;
    for first_moves in [false, true] {
        let World(mut project) = World::new();
        let scene = *project.scenes.keys().next().unwrap();
        for n in 0..8 {
            let own = EntityId::new(n, [7; 10]);
            let is = match n / 2 {
                0 => entity(own, "light", r#"{"shape":"sun"}"#, "{}"),
                1 => entity(own, "text", "{}", "{}"),
                _ => entity(own, "shape", r#"{"shape":"box"}"#, map),
            };
            project.entities.insert(own, is);
            let mut is = Placement {
                id: PlacementId::new(n, [7; 10]),
                entity: own,
                ..Placement::default()
            };
            let far = if n / 2 == 3 { 2e38 } else { 1.0 };
            is.at.p = Value::Fixed([far, 0.0, n as f64]);
            if (n % 2 == 0) == first_moves {
                let turns = keys("at.s", ["[1,1,1]", "[2,2,2]"]);
                let motion = motion(is.id, layer("over", "1", None, &turns));
                project.motions.insert((scene, is.id), motion);
            }
            project.placements.insert(is.id, (scene, is));
        }
        let camera = *project.placements.keys().nth(CAMERA).unwrap();
        for camera in [None, Some(camera), Some(PlacementId::new(1, [7; 10]))] {
            let is = check(&mut Kept::default(), (&project, scene), camera, at(0.5), "");
            let said = is.left_out.iter().map(|(_, why)| why);
            let says = |text: &str| said.clone().filter(|why| why.contains(text)).count();
            let counts = ["one sun", "a grey box", "too far"].map(says);
            assert_eq!((counts, is.moment.lights.len()), ([1, 2, 2], 1));
            assert_eq!((is.all_pictures().count(), is.boxes.len()), (1, 2));
        }
    }
}

/// `nice -n -20 cargo nextest run -p kino_evaluate --release --run-ignored only --no-capture stand_still_cost`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn ten_thousand_that_stand_still_cost_nothing() {
    let middle = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    };
    let [few, mut many] = [0, 10_000].map(|still| crowd(still, 20));
    let one = |kept: &mut Kept, (project, scene, ids): &(Project, SceneId, Vec<_>), t: Time| {
        let start = Instant::now();
        drop(kept.evaluate_scene(project, *scene, ids.last().copied(), t));
        start.elapsed().as_secs_f64() * 1000.0
    };
    for _ in 0..3 {
        let mut kept = [Kept::default(), Kept::default(), all_moving()];
        let first = [&few, &many, &many];
        let first = [0, 1, 2].map(|i| one(&mut kept[i], first[i], at(0.0)));
        // Taking turns, so that a computer that is busy for a while is so for all.
        let mut all = [const { Vec::new() }; 5];
        for n in 1..=300 {
            let t = at(f64::from(n) / 150.0);
            for (i, world) in [&few, &many, &many].into_iter().enumerate() {
                if i < 2 || n % 10 == 0 {
                    all[i].push(one(&mut kept[i], world, t));
                }
            }
            if n % 10 == 0 {
                let there = moved(&many.0, many.1, many.2[5], f64::from(n));
                apply(&mut many.0, there);
                for i in [1, 2] {
                    all[i + 2].push(one(&mut kept[i], &many, t));
                }
            }
        }
        let [few, many, moving, changed, changed_moving] = all.map(middle);
        println!("ms, middle: nothing {few:.4}, 10,000 {many:.4}, all as if moving {moving:.2}");
        println!(
            "  the first time {first:.2?}, after a change {changed:.2} and {changed_moving:.2}"
        );
        assert!(many - few <= 0.1, "{few} {many}");
    }
}
