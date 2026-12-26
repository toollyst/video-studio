//! What goes along with something else, what is calculated before what, and what is kept.

use std::f64::consts::FRAC_1_SQRT_2;
use std::time::Instant;

use kino_document::{
    Along, Body, Change, Entity, EntityId, Field, Files, Hold, Json, LookAt, Parent, Place,
    Placement, PlacementId, Project, Rule, Scene, SceneId, Step as To, Target, Turn, Value,
};
use kino_math::{Time, length, subtract};

use crate::facing::Axes;
use crate::order::{STEPS, Step};
use crate::tests::{BALL, BOX, CAMERA, Dice, World, at};
use crate::{Kept, above, evaluate_scene, whereabouts};

const TURNED: Turn = Turn::Quat([0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2]);

/// The box at one place, and the ball in it at another.
fn two(p: [f64; 3], q: Turn, s: [f64; 3], inside: [f64; 3]) -> World {
    let mut world = World::new();
    world.0.motions.clear();
    let on = Parent {
        placement: world.id(BOX),
        ..Parent::default()
    };
    let is = &mut world.placement(BOX).at;
    (is.p, is.q, is.s) = (Value::Fixed(p), Value::Fixed(q), Value::Fixed(s));
    let ball = world.placement(BALL);
    (ball.parent, ball.at.p) = (Some(on), Value::Fixed(inside));
    world
}

fn is_at(world: &World, number: usize, p: [f64; 3], axes: Axes) {
    let is = Kept::default().frame_at(&world.0, world.id(number), Time::default());
    let is = is.unwrap();
    let both = is.p.into_iter().chain(is.axes().into_iter().flatten());
    let wanted = p.into_iter().chain(axes.into_iter().flatten());
    let far = both
        .zip(wanted)
        .fold(0.0, |most, (a, b)| f64::max(most, (a - b).abs()));
    assert!(far < 1e-12, "{is:?}, not {p:?} {axes:?}");
    assert_eq!(world.ask(number, 0.0).p, is.p);
}

#[test]
fn six_that_were_multiplied_by_hand() {
    let (still, one) = (Turn::default(), [1.0; 3]);
    // Turned to the left by a right angle: what was ahead is to the right.
    let world = two([1.0, 2.0, 3.0], TURNED, one, [1.0, 0.0, 0.0]);
    let turned = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    is_at(&world, BALL, [1.0, 2.0, 2.0], turned);

    // Stretched, and turned in that.
    let mut world = two([1.0, 2.0, 3.0], still, [2.0, 3.0, 4.0], one);
    world.placement(BALL).at.q = Value::Fixed(TURNED);
    let leant = [[0.0, 0.0, -4.0], [0.0, 3.0, 0.0], [2.0, 0.0, 0.0]];
    is_at(&world, BALL, [3.0, 5.0, 7.0], leant);

    // Its place is stretched, but not its shape.
    let parent = world.placement(BALL).parent.as_mut().unwrap();
    parent.inherit_scale = false;
    is_at(&world, BALL, [3.0, 5.0, 7.0], turned);

    // Leaning along x with y.
    let mut world = two([1.0, 0.0, 0.0], still, [1.0, 2.0, 1.0], [0.0, 1.0, 0.0]);
    world.placement(BOX).at.k = [0.5, 0.0, 0.0];
    let leant = [[1.0, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 0.0, 1.0]];
    is_at(&world, BALL, [2.0, 2.0, 0.0], leant);

    // One in one in one.
    let mut world = two([1.0, 0.0, 0.0], still, [1.0, 1.0, 3.0], [0.0, 0.0, 1.0]);
    let floor = world.id(0);
    world.placement(BOX).parent = Some(Parent {
        placement: floor,
        ..Parent::default()
    });
    let is = &mut world.placement(0).at;
    (is.q, is.s) = (Value::Fixed(TURNED), Value::Fixed([2.0, 1.0, 1.0]));
    let axes = [[0.0, 0.0, -2.0], [0.0, 1.0, 0.0], [3.0, 0.0, 0.0]];
    is_at(&world, BALL, [3.0, 0.0, -2.0], axes);

    // On something that is turned and twice as large it looks at a place in the world.
    let mut world = two([0.0; 3], TURNED, [2.0; 3], [0.0, 0.0, 1.0]);
    world.moves(BALL, &[], None);
    let id = (world.scene(), world.id(BALL));
    let layer = &mut world.0.motions.get_mut(&id).unwrap().takes[0].layers[0];
    let mut look = LookAt::default();
    look.target.p = Some([2.0, 0.0, 5.0]);
    layer.facing.as_mut().unwrap().at = Some(look);
    let axes = [[2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]];
    is_at(&world, BALL, [2.0, 0.0, 0.0], axes);
}

/// So many boxes, each in the one before, and in a shuffled row of ids when somebody wants that.
fn chain(count: usize) -> (Project, SceneId, Vec<PlacementId>) {
    let (mut project, scene) = (Project::default(), SceneId::default());
    project.scenes.insert(scene, Scene::default());
    let mut entity = Entity {
        kind: "shape".into(),
        body: Body::of("shape", Json::read(r#"{"shape":"box"}"#, 1).unwrap()).unwrap(),
        ..Entity::default()
    };
    entity.id = EntityId::new(1, [0; 10]);
    let ids: Vec<_> = (0..count as u64)
        .map(|n| PlacementId::new(n.wrapping_mul(7919) % 10_007, [1; 10]))
        .collect();
    for (n, id) in ids.iter().enumerate() {
        let mut is = Placement {
            id: *id,
            entity: entity.id,
            parent: n.checked_sub(1).map(|n| Parent {
                placement: ids[n],
                ..Parent::default()
            }),
            ..Placement::default()
        };
        is.at.p = Value::Fixed([0.0, 0.5, 0.0]);
        project.placements.insert(*id, (scene, is));
    }
    project.entities.insert(entity.id, entity);
    (project, scene, ids)
}

/// As little room as in a browser.
#[test]
fn ten_thousand_in_each_other_need_no_room() {
    let deep = || {
        let (mut project, scene, ids) = chain(10_000);
        let last = ids[9_999];
        let is = whereabouts(&project, last, Time::default()).unwrap();
        assert_eq!(is.p, [0.0, 5000.0, 0.0]);
        let all = evaluate_scene(&project, scene, None, Time::default());
        assert_eq!(all.moment.still.len(), 10_000);
        // The camera that sees all of it from above goes through it once, and not once for each.
        let mut kept = Kept::default();
        let camera = above(&mut kept, &project, scene, 1.0);
        assert_eq!(
            (camera.place.at, kept.stood),
            ([0.0, 5_055.555_555_555_556, 0.0], 20_000)
        );
        project.check();
        assert!(project.broken().iter().all(|one| one.rule != Rule::Cycle));
        // What is wrong with the first one is said once.
        project.placements.get_mut(&ids[0]).unwrap().1.entity = EntityId::default();
        let all = evaluate_scene(&project, scene, None, Time::default());
        assert_eq!(all.left_out.len(), 10_000);
        let why = "it goes along with something else, its entity is not there";
        let why = all.left_out.iter().filter(|(_, say)| say == why);
        assert_eq!(why.count(), 9_999);
        // And all around at once, which only a file can say.
        let first = &mut project.placements.get_mut(&ids[0]).unwrap().1;
        first.parent = Some(Parent {
            placement: last,
            ..Parent::default()
        });
        let all = evaluate_scene(&project, scene, None, Time::default());
        assert_eq!(all.left_out.len(), 10_000);
    };
    let small = std::thread::Builder::new().stack_size(1 << 20);
    small.spawn(deep).unwrap().join().unwrap();
}

#[test]
fn the_order_of_the_steps_is_written_down_twice() {
    let names = STEPS.map(|step| match step {
        Step::OwnTime => "own time",
        Step::Still => "still",
        Step::Stand => "stand",
        Step::Rig => "rig",
        Step::Act => "act",
        Step::Physics => "physics",
        Step::Along => "along",
        Step::Contact => "contact",
        Step::Look => "look",
        Step::Shake => "shake",
        Step::InShot => "in shot",
        Step::Shape => "shape",
        Step::Camera => "camera",
    });
    let wanted = "own time, still, stand, rig, act, physics, along, contact, look, shake, in shot, \
                  shape, camera";
    assert_eq!(names.join(", "), wanted);
}

/// The two shots, with the ball on the box that moves, a camera on the ball, and the other camera
/// looking at that one.
fn together() -> World {
    let mut world = two([-3.0, 0.7, 1.0], TURNED, [1.0, 2.0, 0.5], [0.3, 1.0, 0.0]);
    let points = [
        ([0.0; 3], Some(0.0)),
        ([4.0, 1.0, 2.0], Some(1.5)),
        ([9.0; 3], Some(3.0)),
    ];
    world.moves(BOX, &points, Some(Along::default()));
    let on = Parent {
        placement: world.id(BALL),
        ..Parent::default()
    };
    world.placement(3).parent = Some(on);
    world.moves(4, &[], None);
    let id = (world.scene(), world.id(4));
    let seen = Some(world.id(3));
    let layer = &mut world.0.motions.get_mut(&id).unwrap().takes[0].layers[0];
    let mut look = LookAt::default();
    look.target.placement = seen;
    layer.facing.as_mut().unwrap().at = Some(look);
    world
}

#[test]
fn it_does_not_matter_in_which_order_the_records_came() {
    let (mut dice, world) = (Dice(6), together());
    let files = world.0.to_files();
    let wanted = [0.0, 1.0, 2.5].map(|t| world.at(Some(4), at(t)));
    let path = files.keys().find(|path| path.ends_with("placements.jsonl"));
    let path = path.unwrap().clone();
    let text = String::from_utf8(files[&path].clone()).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    for _ in 0..1000 {
        for i in (2..lines.len()).rev() {
            lines.swap(i, 1 + dice.below(i as u64) as usize);
        }
        let mut files: Files = files.clone();
        files.insert(path.clone(), (lines.join("\n") + "\n").into());
        let world = World(Project::open(&files).unwrap().0);
        for (t, wanted) in [0.0, 1.0, 2.5].into_iter().zip(&wanted) {
            let is = world.at(Some(4), at(t));
            assert!(is.left_out.is_empty(), "{:?}", is.left_out);
            assert_eq!(format!("{is:?}"), format!("{wanted:?}"));
        }
    }
}

/// A scene in which so many go along paths of so many points, each ten metres from the last.
fn paths(count: u64, points: usize) -> World {
    let mut world = World::new();
    let (scene, is) = world.0.placements.values().nth(BOX).unwrap().clone();
    world.0.placements.clear();
    world.0.motions.clear();
    let mut dice = Dice(7);
    for n in 0..count {
        let id = PlacementId::new(n, [2; 10]);
        world
            .0
            .placements
            .insert(id, (scene, Placement { id, ..is.clone() }));
        let mut p = [0.0; 3];
        let all = (0..points).map(|n| {
            let way = kino_math::unit(dice.place(1.0)).unwrap();
            p = [0, 1, 2].map(|i| p[i] + way[i] * 10.0);
            (p, Some(n as f64 * 0.5))
        });
        let all: Vec<_> = all.collect();
        world.moves(n as usize, &all, Some(Along::default()));
    }
    world
}

#[test]
fn only_what_was_changed_is_made_again() {
    let mut world = paths(100, 8);
    let (mut kept, scene) = (Kept::default(), world.scene());
    let look = |kept: &mut Kept, project: &Project| {
        kept.evaluate_scene(project, scene, None, at(1.3));
        std::mem::take(&mut kept.made)
    };
    assert_eq!(look(&mut kept, &world.0), [100, 1]);
    assert_eq!(look(&mut kept, &world.0), [0, 0]);
    let field = To::Field;
    let path = [
        field("takes"),
        To::At(0),
        field("layers"),
        To::At(0),
        field("position"),
        field("path"),
        field("points"),
        To::At(3),
        field("p"),
    ];
    let there = |world: &World, n: usize| Change::Set {
        at: Place::Motion(scene, world.id(n)),
        path: path.to_vec(),
        to: Some([1.0, 2.0, 3.0].write()),
    };
    let change = there(&world, 5);
    let back = world.0.apply(change).unwrap();
    assert_eq!(look(&mut kept, &world.0), [1, 0]);
    // As a hand does that holds it: there and back again, and somewhere else.
    world.0.apply(back).unwrap();
    let change = there(&world, 5);
    world.0.apply(change).unwrap();
    assert_eq!(look(&mut kept, &world.0), [1, 0]);
    // Moved without its path, which says nothing about what comes first.
    let moved = Change::Set {
        at: Place::Placement(scene, world.id(9)),
        path: ["at", "p"].map(To::Field).into(),
        to: Some([1.0, 2.0, 3.0].write()),
    };
    world.0.apply(moved).unwrap();
    assert_eq!(look(&mut kept, &world.0), [0, 0]);
    let along = Parent {
        placement: world.id(8),
        ..Parent::default()
    };
    let along = Change::Set {
        at: Place::Placement(scene, world.id(9)),
        path: vec![To::Field("parent")],
        to: Some(along.write()),
    };
    world.0.apply(along).unwrap();
    assert_eq!(look(&mut kept, &world.0), [0, 1]);
}

/// `nice -n -20 cargo nextest run -p kino_evaluate --release --run-ignored only --no-capture`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_long_path_takes_no_longer_than_a_short_one() {
    let mut dice = Dice(8);
    let mut middle = |count: u64, points: usize| {
        let (world, mut kept) = (paths(count, points), Kept::default());
        let scene = world.scene();
        let end = points as f64 * 0.5;
        let mut all: Vec<f64> = (0..1100)
            .map(|_| {
                let t = at(dice.part() * end);
                let start = Instant::now();
                kept.evaluate_scene(&world.0, scene, None, t);
                start.elapsed().as_secs_f64() * 1e6
            })
            .skip(100)
            .collect();
        all.sort_by(f64::total_cmp);
        all[500]
    };
    let [short, long] = [middle(1, 10), middle(1, 10_000)];
    let many = middle(100, 800);
    eprintln!("10 points {short:.1} µs, 10,000 points {long:.1} µs; 100 times 800 {many:.0} µs");
    assert!(long - short < 5.0, "{short} {long}");
    assert!(many < 1000.0, "{many}");
}

#[test]
fn something_flat_still_has_a_place_for_what_is_in_it() {
    let mut world = two([1.0, 0.0, 0.0], TURNED, [1.0, 0.0, 1.0], [0.0, 5.0, 2.0]);
    // Pressed flat it still says where everything is.
    let is = world.ask(BALL, 0.0);
    assert!(length(subtract(is.p, [3.0, 0.0, 0.0])) < 1e-12, "{is:?}");
    world.placement(BOX).at.s = Value::Fixed([1.0; 3]);
    let ball = world.placement(BALL).parent.as_mut().unwrap();
    ball.part = Some("lid".into());
    let is = world.at(None, at(0.0));
    let said: Vec<_> = is.left_out.iter().map(|(_, say)| say.as_str()).collect();
    assert_eq!(
        said,
        ["it goes along with the whole of it, and not with the part yet"]
    );
}

/// Cameras on something mirrored that look where their path goes, with the turn they had when
/// their formula was made. A project keeps the number of that, and so its pictures.
#[test]
fn what_an_older_project_has_on_something_mirrored_stays_to_the_last_bit() {
    let was = [
        [0.5537111669392968, 0.2786104132587971, 0.7847166247955278],
        [
            -0.24441885620812734,
            0.9552357026015896,
            -0.16668585784390466,
        ],
        [-0.7960297521679913, -0.09950371902099892, 0.597022314125994],
    ];
    for size in [[-1.0, 1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, -1.0]] {
        let seen = |calc| {
            let mut world = two([1.0, 2.0, 3.0], TURNED, size, [0.0; 3]);
            world.0.settings.calc = world.0.settings.calc.with("facing", calc);
            world.moves(
                CAMERA,
                &[([0.0; 3], Some(0.0)), ([3.0, 0.5, 4.0], Some(2.0))],
                Some(Along::default()),
            );
            let on = Parent {
                placement: world.id(BOX),
                ..Parent::default()
            };
            let camera = world.placement(CAMERA);
            (camera.parent, camera.at.q) =
                (Some(on), Value::Fixed(Turn::Quat([0.1, 0.7, 0.1, 0.7])));
            let is = Kept::default().frame_at(&world.0, world.id(CAMERA), at(0.7));
            is.unwrap().turn
        };
        assert_eq!(seen(3), was, "{size:?}");
        assert!(length(subtract(seen(4)[2], was[2])) > 0.1, "{size:?}");
    }
}

/// A second of its own time that one holds still at, from the second second on.
fn holds(world: &mut World, number: usize) {
    world.placement(number).clock.hold = vec![Hold {
        at: at(2.0),
        len: at(3.0),
        ..Hold::default()
    }];
}

/// Nobody takes over a clock. Where another one is, is asked at the moment of the scene.
#[test]
fn what_goes_along_with_one_that_holds_still_goes_on_by_itself() {
    let points = |x: f64| {
        let path = [([0.0; 3], Some(0.0)), ([x, 1.0, 0.0], Some(8.0))];
        path.map(|(p, t)| (p, t))
    };
    let new = || {
        let mut world = two([0.0; 3], Turn::default(), [1.0; 3], [0.0; 3]);
        world.moves(BOX, &points(8.0), None);
        world.moves(BALL, &points(-40.0), None);
        world
    };
    let (still, times) = (new(), [0.0, 1.5, 2.0, 2.5, 3.5, 4.9, 5.0, 6.0, 8.0]);
    let inside = |world: &World, t: f64| subtract(world.ask(BALL, t).p, world.ask(BOX, t).p);
    let same = |a: [f64; 3], b: [f64; 3]| length(subtract(a, b)) < 1e-12;

    // The one below holds still, and the one on it goes on in it.
    let mut world = new();
    holds(&mut world, BOX);
    for t in times {
        let late = if t < 2.0 { t } else { f64::max(2.0, t - 3.0) };
        assert_eq!(world.ask(BOX, t).p, still.ask(BOX, late).p);
        assert!(same(inside(&world, t), inside(&still, t)), "{t}");
    }
    // The one on it holds still, and goes along.
    let mut world = new();
    holds(&mut world, BALL);
    for t in times {
        let late = if t < 2.0 { t } else { f64::max(2.0, t - 3.0) };
        assert_eq!(world.ask(BOX, t).p, still.ask(BOX, t).p);
        assert!(same(inside(&world, t), inside(&still, late)), "{t}");
    }
    assert!(!same(world.ask(BALL, 2.5).p, world.ask(BALL, 4.5).p));

    // One that looks at another one turns its head while it holds still.
    let mut world = World::new();
    world.moves(
        BOX,
        &[([-9.0, 0.0, 0.0], Some(0.0)), ([9.0, 0.0, 0.0], Some(8.0))],
        None,
    );
    world.moves(
        BALL,
        &[([0.0, 0.0, 9.0], Some(0.0)), ([3.0, 0.0, 9.0], Some(8.0))],
        None,
    );
    let target = world.id(BOX);
    let (scene, ball) = (world.scene(), world.id(BALL));
    let motion = world.0.motions.get_mut(&(scene, ball)).unwrap();
    motion.takes[0].layers[0].facing.get_or_insert_default().at = Some(LookAt {
        target: Target {
            placement: Some(target),
            ..Target::default()
        },
        ..LookAt::default()
    });
    holds(&mut world, BALL);
    let [a, b] = [2.5, 4.5].map(|t| world.ask(BALL, t));
    assert_eq!(a.p, b.p);
    assert!(length(subtract(a.facing, b.facing)) > 0.1, "{a:?} {b:?}");
    for (t, is) in [(2.5, a), (4.5, b)] {
        let way = subtract(world.ask(BOX, t).p, is.p);
        let way = way.map(|x| x / length(way));
        assert!(length(subtract(is.facing, way)) < 1e-9, "{is:?} {way:?}");
    }
}
