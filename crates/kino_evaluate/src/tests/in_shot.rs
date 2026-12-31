//! What is different in one shot alone, and nowhere else.

use kino_document::{
    ChangeId, Field, FilmId, Json, Layer, LayerId, Override, Place, PlacementId, Project, Shot,
    ShotId, Target,
};
use kino_math::{Time, length, subtract};

use crate::tests::stack::{layer, many_layers, some_layer, some_world};
use crate::tests::still::{apply, json, looks_at, on, put, some_change};
use crate::tests::{BALL, BOX, CAMERA, Dice, World, at, bits};
use crate::{Kept, SceneMoment, Whereabouts};

const TURNS: &str = r#","facing":{"axes":{"y":{"keys":[{"t":0,"v":20},{"t":705600000,"v":80}]}}}"#;

fn line(n: u64, id: PlacementId, layer: &Layer) -> Override {
    let mut is = layer.clone();
    is.from = "shot".into();
    Override {
        id: ChangeId::new(n, [7; 10]),
        on: Some(Target {
            placement: Some(id),
            ..Target::default()
        }),
        how: "layer".into(),
        value: Some(is.write()),
        ..Override::default()
    }
}

/// The shots of a project that is about nothing else, with one more like the first.
fn three_shots(project: &mut Project) -> [ShotId; 3] {
    let (film, mut more) = project.shots.values().next().unwrap().clone();
    more.id = ShotId::new(9, [9; 10]);
    project.shots.insert(more.id, (film, more));
    let all: Vec<_> = project.shots.keys().copied().collect();
    all.try_into().unwrap()
}

fn shot(project: &mut Project, id: ShotId) -> &mut Shot {
    &mut project.shots.get_mut(&id).unwrap().1
}

/// Puts these lines into a shot as a command would, so that whoever keeps something knows.
fn write(project: &mut Project, id: ShotId, lines: Vec<Override>) {
    let (film, mut is): (FilmId, Shot) = project.shots[&id].clone();
    is.changes = lines;
    let all = put(project, Place::Shot(film, id), Some(is.write()));
    apply(project, all);
}

fn seen(
    kept: &mut Kept,
    project: &Project,
    shot: ShotId,
    camera: PlacementId,
    t: Time,
) -> SceneMoment {
    let scene = project.shots[&shot].1.scene.unwrap();
    kept.evaluate_in_shot(project, Some(shot), (scene, t), Some(camera))
}

fn place(project: &Project, shot: Option<ShotId>, id: PlacementId, t: f64) -> Whereabouts {
    let mut kept = Kept::default();
    let (kept, project) = kept.in_shot(project, shot);
    kept.whereabouts(project, id, at(t)).unwrap()
}

fn is_near(a: [f64; 3], b: [f64; 3]) {
    assert!(length(subtract(a, b)) < 1e-9, "{a:?} {b:?}");
}

#[test]
fn no_other_shot_of_the_same_moment_changes() {
    let (mut dice, mut changed, mut all) = (Dice(320), 0, 0);
    let mut kept = Kept::default();
    for round in 0..60 {
        let mut world = some_world(&mut dice);
        if round % 2 == 0 {
            many_layers(&mut dice, &mut world);
        }
        // One goes after another, and one looks at it.
        world.moves(0, &[], None);
        let target = world.id(BOX);
        let follow = format!(r#"{{"target":{{"placement":"{target}"}}}}"#);
        let floor = (world.scene(), world.id(0));
        let first = &mut world.0.motions.get_mut(&floor).unwrap().takes[0].layers[0];
        first.position.get_or_insert_default().follow = Some(json(&follow));
        let shots = three_shots(&mut world.0);
        let camera = world.id(CAMERA);
        let times: Vec<_> = (0..4).map(|_| at(dice.part() * 4.0)).collect();
        let look = |kept: &mut Kept, project: &Project, shot| {
            let each = times.iter();
            let each = each.map(|t| bits(&seen(kept, project, shot, camera, *t)));
            each.collect::<Vec<_>>()
        };
        let was = shots.map(|shot| look(&mut kept, &world.0, shot));

        let one = shots[dice.below(3) as usize];
        let mut lines = Vec::new();
        for n in 0..20 {
            let number = [BOX, BALL, CAMERA][n as usize % 3];
            let mut layer = some_layer(&mut dice, &world, number);
            layer.id = LayerId::new(n, [8; 10]);
            layer.mode = ["add", "over"][dice.below(2) as usize].into();
            if n % 4 == 0 {
                layer.facing = json(&TURNS[10..]);
            }
            lines.push(line(n, world.id(number), &layer));
        }
        shot(&mut world.0, one).changes = lines.clone();
        // It was not changed by a command, so nobody was told.
        kept = Kept::default();
        for _ in 0..2 {
            for (shot, was) in shots.into_iter().zip(&was) {
                let is = look(&mut kept, &world.0, shot);
                if shot != one {
                    assert!(is == *was, "{round}");
                    continue;
                }
                all += is.len();
                changed += is.iter().zip(was).filter(|(is, was)| is != was).count();
                assert!(is == look(&mut Kept::default(), &world.0, shot), "{round}");
            }
        }
        for line in &mut lines {
            let mut layer: Layer = line.value.clone().unwrap().to().unwrap();
            layer.on = false;
            line.value = Some(layer.write());
        }
        write(&mut world.0, one, lines);
        for (shot, was) in shots.into_iter().zip(&was) {
            assert!(look(&mut kept, &world.0, shot) == *was, "{round}");
        }
    }
    assert!(changed * 100 > all * 95, "{changed} of {all}");
}

#[test]
fn what_hangs_on_it_goes_along_in_that_shot() {
    let mut world = World::new();
    world.0.motions.clear();
    let [first, second, _] = three_shots(&mut world.0);
    let ids = [0, BOX, BALL, CAMERA].map(|n| world.id(n));
    let [floor, box_, ball, camera] = ids;
    world.placement(BOX).at.p = kino_document::Value::Fixed([1.0, 2.0, 3.0]);
    world.placement(BALL).at.p = kino_document::Value::Fixed([0.0, 1.0, 0.0]);
    world.placement(BALL).parent = on(box_);
    let look = layer("over", "1", None, &looks_at(box_));
    crate::tests::stack::layers(&mut world, CAMERA, vec![look]);
    let there = layer("over", "1", Some([5.0, 2.0, 3.0]), "");
    let more = layer("add", "0.5", Some([0.0, 0.0, 2.0]), "");
    let own = layer("over", "1", Some([0.0, 3.0, 0.0]), "");
    shot(&mut world.0, second).changes = vec![
        line(1, box_, &there),
        line(2, box_, &more),
        line(3, ball, &own),
    ];
    let of = |shot, id| place(&world.0, shot, id, 0.5);
    for other in [None, Some(first)] {
        is_near(of(other, box_).p, [1.0, 2.0, 3.0]);
        is_near(of(other, ball).p, [1.0, 3.0, 3.0]);
    }
    is_near(of(Some(second), box_).p, [5.0, 2.0, 4.0]);
    is_near(of(Some(second), ball).p, [5.0, 5.0, 4.0]);
    assert_eq!(of(Some(second), floor).p, of(None, floor).p);
    for (shot, p) in [(first, [1.0, 2.0, 3.0]), (second, [5.0, 2.0, 4.0])] {
        let is = of(Some(shot), camera);
        let to = subtract(p, is.p);
        is_near(is.facing, to.map(|x| x / length(to)));
    }
}

/// Its speed is how far it comes in a short time, also when both layers move it.
#[test]
fn how_fast_it_is_belongs_to_where_it_is() {
    let (mut dice, mut fast) = (Dice(41), 0);
    for round in 0..300 {
        let mut world = some_world(&mut dice);
        let [one, ..] = three_shots(&mut world.0);
        let mut lines = Vec::new();
        for n in 0..3 {
            let mut layer = some_layer(&mut dice, &world, BOX);
            layer.mode = ["add", "over"][dice.below(2) as usize].into();
            layer.id = LayerId::new(n, [8; 10]);
            lines.push(line(n, world.id(BOX), &layer));
        }
        shot(&mut world.0, one).changes = lines;
        // How fast something is says nothing about what it goes along with.
        let alone = world.placement(BALL).parent.is_none();
        for number in [BOX, BALL].into_iter().take(1 + usize::from(alone)) {
            let t = 0.3 + dice.part() * 3.0;
            let of = |t: f64| place(&world.0, Some(one), world.id(number), t);
            let [before, is, after] = [t - 1e-3, t, t + 1e-3].map(of);
            let ways = [subtract(is.p, before.p), subtract(after.p, is.p)];
            let speeds = ways.map(|way| length(way) / 1e-3);
            // Not where it turns off or jumps.
            if (speeds[0] - speeds[1]).abs() < 0.05 && length(subtract(ways[0], ways[1])) < 5e-5 {
                assert!(
                    (is.speed - speeds[0]).abs() < 0.1,
                    "{round}: {} {speeds:?}",
                    is.speed
                );
                fast += usize::from(is.speed > 0.5);
            }
        }
    }
    assert!(fast > 100, "{fast}");
}

/// Whatever somebody does to the scene, the shot or something else, and takes back again.
#[test]
fn nobody_can_tell_what_was_kept_of_a_shot() {
    let (mut dice, mut kept) = (Dice(77), Kept::default());
    let (mut moved, mut said) = (0, 0);
    for _ in 0..20 {
        let World(mut project) = World::new();
        let shots = three_shots(&mut project);
        let scene = *project.scenes.keys().next().unwrap();
        let (mut back, mut forth) = (Vec::new(), Vec::new());
        for step in 0..250 {
            match dice.below(8) {
                0 => {
                    if let Some(all) = back.pop() {
                        forth.push(apply(&mut project, all));
                    }
                }
                1 => {
                    if let Some(all) = forth.pop() {
                        back.push(apply(&mut project, all));
                    }
                }
                2..=4 => {
                    let ids: Vec<_> = project.placements.keys().copied().collect();
                    let id = shots[dice.below(2) as usize];
                    let (film, mut is) = project.shots[&id].clone();
                    let n = dice.below(4) as usize;
                    if n < is.changes.len() && dice.below(3) == 0 {
                        is.changes.remove(n);
                    } else if is.changes.len() > 1 && dice.below(3) == 0 {
                        is.changes.swap(0, 1);
                    } else {
                        let on = ids[dice.below(ids.len() as u64) as usize];
                        let place = dice.place(4.0);
                        let place = (dice.below(3) > 0).then_some(place);
                        let mode = ["over", "add"][dice.below(2) as usize];
                        let weight = ["1", "0.5", "-1", r#"{"f":"t"}"#][dice.below(4) as usize];
                        let other = ids[dice.below(ids.len() as u64) as usize];
                        let follow = format!(
                            r#","position":{{"follow":{{"target":{{"placement":"{other}"}}}}}}"#
                        );
                        let rest = match dice.below(6) {
                            0 | 1 => TURNS.into(),
                            2 => r#","mask":["a"]"#.into(),
                            3 => looks_at(other),
                            4 if place.is_none() => follow,
                            _ => String::new(),
                        };
                        let rest = rest.as_str();
                        let layer = layer(mode, weight, place, rest);
                        is.changes.push(line(1000 + step, on, &layer));
                    }
                    let all = put(&project, Place::Shot(film, id), Some(is.write()));
                    back.push(apply(&mut project, all));
                    forth.clear();
                }
                _ => {
                    let (_, all) = some_change(&project, scene, &mut dice);
                    back.push(apply(&mut project, all));
                    forth.clear();
                }
            }
            if dice.below(3) == 0 {
                project.check();
            }
            let ids: Vec<_> = project.placements.keys().copied().collect();
            let camera = ids[dice.below(ids.len() as u64) as usize];
            let t = at(dice.part() * 2.5);
            for _ in 0..1 + dice.below(2) {
                let shot = shots[dice.below(3) as usize];
                let is = bits(&seen(&mut kept, &project, shot, camera, t));
                let new = bits(&seen(&mut Kept::default(), &project, shot, camera, t));
                assert!(is == new, "{is}\n\n{new}");
                let without = bits(&kept.evaluate_scene(&project, scene, Some(camera), t));
                let new = Kept::default().evaluate_scene(&project, scene, Some(camera), t);
                assert!(without == bits(&new));
                moved += usize::from(is != without);
                said += usize::from(is.contains("in this shot is left out"));
            }
        }
    }
    assert!(moved > 1000 && said > 100, "{moved} {said}");
}

#[test]
fn what_cannot_be_read_says_so_and_changes_nothing() {
    let mut world = World::new();
    let [one, ..] = three_shots(&mut world.0);
    let (box_, camera) = (world.id(BOX), world.id(CAMERA));
    let is = |project: &Project| seen(&mut Kept::default(), project, one, camera, at(1.0));
    let was = is(&world.0);
    let fine = line(1, box_, &layer("over", "1", Some([4.0; 3]), ""));
    let value = |text: &str| Override {
        value: Some(Json::read(text, 1).unwrap()),
        ..fine.clone()
    };
    let id = "ly_00000000000000000000000001";
    let on = |placement| Override {
        on: Some(Target {
            placement,
            ..Target::default()
        }),
        ..fine.clone()
    };
    let point =
        |t: &str| format!(r#"{{"id":"pt_00000000000000000000000001","p":[1,2,3],"t":{t}}}"#);
    let path = format!(
        r#"{{"id":"{id}","position":{{"path":{{"points":[{},{}]}}}}}}"#,
        point("9"),
        point("9")
    );
    let wrong = [
        Override {
            value: None,
            ..fine.clone()
        },
        value("[]"),
        value("7"),
        value("{}"),
        value(&format!(r#"{{"id":"{id}","position":3}}"#)),
        value(&format!(r#"{{"id":"{id}","from":"hand"}}"#)),
        value(&format!(r#"{{"id":"{id}","from":"anything"}}"#)),
        value(&path),
        on(None),
        on(Some(PlacementId::new(5, [5; 10]))),
        Override {
            on: None,
            ..fine.clone()
        },
    ];
    for (n, line) in wrong.into_iter().enumerate() {
        shot(&mut world.0, one).changes = vec![line];
        let now = is(&world.0);
        let place = |is: &SceneMoment| format!("{:?}", is.moment);
        assert!(place(&now) == place(&was), "{n}");
        let new: Vec<_> = now
            .left_out
            .iter()
            .filter(|one| !was.left_out.contains(one))
            .collect();
        assert!(
            new.len() == 1 && new[0].1.contains("in this shot is left out: "),
            "{n}: {new:?}"
        );
    }
    // What does something else than lie on top is not of concern here.
    for how in ["put", "take", "value", "whatever"] {
        let how = how.into();
        shot(&mut world.0, one).changes = vec![Override {
            how,
            ..fine.clone()
        }];
        assert_eq!(bits(&is(&world.0)), bits(&was));
    }
    shot(&mut world.0, one).changes = vec![fine];
    assert_ne!(bits(&is(&world.0)), bits(&was));
}

/// Prints how long one picture takes while somebody moves something.
#[allow(clippy::disallowed_methods)]
#[test]
#[ignore = "it measures time"]
fn many_things_while_one_is_moved() {
    let mut world = World::new();
    let shots = three_shots(&mut world.0);
    let scene = world.scene();
    let usual = world.placement(BALL).clone();
    for n in 0..10_000 {
        let mut one = usual.clone();
        one.id = PlacementId::new(n, [6; 10]);
        one.at.p = kino_document::Value::Fixed([n as f64 * 0.01, 0.0, 0.0]);
        world.0.placements.insert(one.id, (scene, one));
    }
    let (box_, camera) = (world.id(BOX), world.id(CAMERA));
    let there = layer("add", "1", Some([1.0; 3]), "");
    shot(&mut world.0, shots[1]).changes = vec![line(1, box_, &there)];
    let mut dice = Dice(5);
    for (what, shot) in [
        ("nothing", shots[0]),
        ("a layer", shots[1]),
        ("a layer", shots[1]),
    ] {
        let mut kept = Kept::default();
        let begin = std::time::Instant::now();
        seen(&mut kept, &world.0, shot, camera, at(0.0));
        let first = begin.elapsed();
        let begin = std::time::Instant::now();
        for _ in 0..100 {
            let mut is = world.0.placements[&box_].1.clone();
            is.at.p = kino_document::Value::Fixed(dice.place(4.0));
            let all = put(&world.0, Place::Placement(scene, box_), Some(is.write()));
            apply(&mut world.0, all);
            seen(&mut kept, &world.0, shot, camera, at(dice.part()));
        }
        println!(
            "{what}: first {first:?}, then {:?} each",
            begin.elapsed() / 100
        );
    }
}
