//! Lining up, spacing evenly and duplicating.

use std::collections::BTreeMap;

use kino_document::{Files, Is, Json, PlacementId, Project, SeedId};
use kino_evaluate::{Kept, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, length, subtract};

use crate::Code;
use crate::tests::World;
use crate::tests::ground::{Stage, between};
use crate::tests::random::Dice;

const MICRO: f64 = 1.000_001e-6;

fn list(these: &[PlacementId]) -> String {
    let all: Vec<_> = these.iter().map(|id| format!("\"{id}\"")).collect();
    format!("[{}]", all.join(","))
}

/// A direction like any other.
fn turn(dice: &mut Dice) -> [f64; 4] {
    let q = [(); 4].map(|()| between(dice, -1.0, 1.0));
    Quat(q).unit().map_or([0.0, 0.0, 0.0, 1.0], |q| q.0)
}

fn somewhere(dice: &mut Dice, far: f64) -> [f64; 3] {
    [(); 3].map(|()| (between(dice, -far, far) * 1e3).round() / 1e3)
}

/// How far a box of 1 x 2 x 3 meters reaches in the world, from how it stands there.
fn reach(project: &Project, id: PlacementId, axis: usize) -> [f64; 2] {
    let mut kept = Kept::default();
    let p = kept.whereabouts(project, id, Time::default()).unwrap().p[axis];
    let is = &project.placements[&id].1;
    let q = kept.rests_at(project, id, Time::default()).unwrap().q;
    let q = q.map_or_else(|| is.at.q.fixed().unwrap().q(), |q| q.0);
    // What it goes along with only turns it here.
    let above = is.parent.as_ref().map(|parent| parent.placement);
    let above = above.map(|id| project.placements[&id].1.at.q.fixed().unwrap().q());
    let s = *is.at.s.fixed().unwrap();
    let half = [0, 1, 2].map(|i| {
        let mut edge = [0.0; 3];
        edge[i] = [1.0, 2.0, 3.0][i] * s[i] / 2.0;
        let edge = Quat(q).unit().unwrap().turn(edge);
        let edge = above.map_or(edge, |q| Quat(q).unit().unwrap().turn(edge));
        edge[axis].abs()
    });
    let half: f64 = half.iter().sum();
    [p - half, p + half]
}

/// Some boxes that are turned and sized somehow. A few go along with something that is turned too.
fn boxes(stage: &mut Stage, dice: &mut Dice, count: usize) -> Vec<PlacementId> {
    let mut all = Vec::new();
    for _ in 0..count {
        let (q, s) = (turn(dice), somewhere(dice, 2.0).map(|x| x.abs() + 0.1));
        let p = somewhere(dice, 20.0);
        let id = stage.put("Box", p, &format!(r#","q":{q:?},"s":{s:?}"#));
        if dice.below(3) == 0 {
            let more = format!(r#","q":{:?}"#, turn(dice));
            let above = stage.put("Camera", somewhere(dice, 9.0), &more);
            stage.attach(id, above);
        }
        all.push(id);
    }
    all
}

#[test]
fn what_is_lined_up_is_so_to_a_thousandth_of_a_millimeter() {
    let (mut stage, mut dice) = (Stage::new(), Dice(62));
    for round in 0..200 {
        let count = 2 + dice.below(5);
        let these = boxes(&mut stage, &mut dice, count);
        let axis = dice.below(3);
        let (name, to) = (["x", "y", "z"][axis], ["start", "middle", "end"][round % 3]);
        let spot = |[from, to_]: [f64; 2]| match to {
            "start" => from,
            "end" => to_,
            _ => (from + to_) / 2.0,
        };
        let reaches = |stage: &Stage| -> Vec<_> {
            let all = these
                .iter()
                .map(|id| reach(&stage.world.project, *id, axis));
            all.collect()
        };
        let was = reaches(&stage);
        let (rest, wanted) = match dice.below(3) {
            0 => (r#","with":"first""#, spot(was[0])),
            1 => (r#","at":0"#, 0.0),
            _ => {
                let from = was.iter().map(|is| is[0]).fold(f64::INFINITY, f64::min);
                let to = was.iter().map(|is| is[1]).fold(f64::NEG_INFINITY, f64::max);
                ("", spot([from, to]))
            }
        };
        let files = stage.world.project.to_files();
        let args = format!(
            r#"{{"placements":{},"axis":"{name}","to":"{to}"{rest}}}"#,
            list(&these)
        );
        stage.go("placement.align", &args);
        assert!(stage.world.history.take_left().is_empty());
        for (is, was) in reaches(&stage).into_iter().zip(was) {
            assert!(
                (spot(is) - wanted).abs() < MICRO,
                "{round} {args}: {is:?} {wanted}"
            );
            assert!((is[1] - is[0] - (was[1] - was[0])).abs() < MICRO);
        }
        if stage.world.project.to_files() != files {
            stage.go("history.undo", "{}");
        }
        assert_eq!(stage.world.project.to_files(), files);
    }
}

#[test]
fn the_room_between_things_is_the_same_everywhere() {
    let (mut stage, mut dice) = (Stage::new(), Dice(7));
    for round in 0..100 {
        let count = 3 + dice.below(8);
        let mut these = boxes(&mut stage, &mut dice, count);
        let axis = dice.below(3);
        let name = ["x", "y", "z"][axis];
        let project = &stage.world.project;
        let middle = |project: &Project, id: PlacementId| {
            let [from, to] = reach(project, id, axis);
            (from + to) / 2.0
        };
        let (gaps, far) = (round % 2 == 0, (round % 4 > 1).then_some(0.25));
        let rest = match far {
            Some(far) => format!(r#","far":{far}"#),
            None => String::new(),
        };
        let what = if gaps { "gaps" } else { "middles" };
        let args = format!(
            r#"{{"placements":{},"axis":"{name}","what":"{what}"{rest}}}"#,
            list(&these)
        );
        these.sort_by(|a, b| middle(project, *a).total_cmp(&middle(project, *b)));
        let still = match far {
            Some(_) => vec![these[0]],
            None => vec![these[0], these[count - 1]],
        };
        let was: Vec<_> = still
            .iter()
            .map(|id| project.placements[id].clone())
            .collect();
        stage.go("placement.distribute", &args);
        let project = &stage.world.project;
        let is: Vec<_> = still
            .iter()
            .map(|id| project.placements[id].clone())
            .collect();
        assert_eq!(was, is);
        let rooms: Vec<f64> = these
            .windows(2)
            .map(|two| match gaps {
                true => reach(project, two[1], axis)[0] - reach(project, two[0], axis)[1],
                false => middle(project, two[1]) - middle(project, two[0]),
            })
            .collect();
        for room in &rooms {
            let wanted = far.unwrap_or(rooms[0]);
            assert!((room - wanted).abs() < 2.0 * MICRO, "{args}: {rooms:?}");
        }
    }
    let two = boxes(&mut stage, &mut dice, 2);
    let args = format!(r#"{{"placements":{},"axis":"x"}}"#, list(&two));
    let no = stage.world.run("placement.distribute", &args).unwrap_err();
    assert_eq!(no.code, Code::BadValue);
    // Whoever is named twice is there once.
    let twice = [two[0], two[1], two[0]];
    let args = format!(r#"{{"placements":{},"axis":"x"}}"#, list(&twice));
    let no = stage.world.run("placement.distribute", &args).unwrap_err();
    assert_eq!(no.code, Code::BadValue);
}

const BOX: &str = "pl_01kdvdna0ae00800000000000a";

fn copy(world: &mut World, dice: &mut Dice, args: &str) -> Vec<PlacementId> {
    let was: Vec<_> = world.project.placements.keys().copied().collect();
    let args = format!(r#"{{{args},"seed":{}}}"#, dice.id("sd"));
    let done = world.run("placement.duplicate", &args);
    done.unwrap_or_else(|why| panic!("{args}: {why:?}"));
    let all = world.project.placements.keys().copied();
    all.filter(|id| !was.contains(id)).collect()
}

/// The box drives along its path. Everywhere on it the other one is five meters away.
#[test]
fn what_moves_is_as_far_away_in_every_frame() {
    let (mut world, mut dice) = (World::new(), Dice(5));
    let start = world.project.to_files();
    let new = copy(
        &mut world,
        &mut dice,
        &format!(r#""placements":["{BOX}"],"by":[3,0,4]"#),
    );
    assert!(world.history.take_left().is_empty());
    let [new] = new[..] else { panic!("{new:?}") };
    let one = PlacementId::parse(BOX).unwrap();
    for frame in 0..120 {
        let t = Time::from_flicks(frame * FLICKS_PER_SECOND / 24);
        let [was, is] = [one, new].map(|id| whereabouts(&world.project, id, t).unwrap());
        let far = subtract(subtract(is.p, was.p), [3.0, 0.0, 4.0]);
        assert!(length(far) < 2.0 * MICRO, "{frame}: {far:?}");
        assert_eq!(
            is.facing.map(|x| (x * 1e6).round()),
            was.facing.map(|x| (x * 1e6).round())
        );
    }
    // Then they are two: what is done with one does nothing to the other.
    let args = format!(r#"{{"placement":"{new}","p":[9,9,9]}}"#);
    world.run("placement.move", &args).unwrap();
    world.run("history.undo", "{}").unwrap();
    world.run("history.undo", "{}").unwrap();
    assert_eq!(world.project.to_files(), start);
}

/// All ids that are somewhere in this, whether they are its own or of others.
fn ids(json: &Json, found: &mut Vec<String>) {
    match &json.is {
        Is::Text(text) if kino_document::is_id(text) => found.push(text.clone()),
        Is::List(all) => all.iter().for_each(|one| ids(one, found)),
        Is::Object(all) => all.iter().for_each(|(_, one)| ids(one, found)),
        _ => {}
    }
}

/// What looks at each other, or follows, or goes along: among the new ones it is the new one, and
/// the old one stays whose it was.
#[test]
fn what_is_copied_together_belongs_together() {
    let mut dice = Dice(11);
    for round in 0..100 {
        let mut stage = Stage::new();
        let all = boxes(&mut stage, &mut dice, 6);
        for id in &all {
            let other = all[dice.below(all.len())];
            if other == *id {
                continue;
            }
            let ids = [("take", "tk"), ("layer", "ly")];
            let ids = ids.map(|(name, kind)| format!(r#""{name}":{}"#, dice.id(kind)));
            let at = format!(
                r#"{{"placement":"{id}","kind":"at","target":"{other}",{}}}"#,
                ids.join(",")
            );
            stage.go("motion.setFacing", &at);
        }
        let start = stage.world.project.to_files();
        let some: Vec<_> = all.iter().copied().filter(|_| dice.below(2) == 0).collect();
        if some.is_empty() {
            continue;
        }
        let times = 1 + dice.below(3);
        let args = format!(r#""placements":{},"times":{times}"#, list(&some));
        let new = copy(&mut stage.world, &mut dice, &args);
        assert_eq!(new.len() % times, 0, "{round}");
        let is = &stage.world.project;
        let target = |id: PlacementId| {
            let motion = is.motions.get(&(stage.scene, id))?;
            let facing = motion.takes[0].layers[0].facing.as_ref()?;
            facing.at.as_ref()?.target.placement
        };
        let mut looks: BTreeMap<Option<PlacementId>, usize> = BTreeMap::new();
        for id in &new {
            *looks.entry(target(*id)).or_default() += 1;
        }
        // As often as an old one looked at something that is not copied, each of the new ones does.
        for id in all.iter().filter(|id| !some.contains(id)) {
            let old = some.iter().filter(|one| target(**one) == Some(*id)).count();
            let now = looks.get(&Some(*id)).copied().unwrap_or(0);
            assert_eq!(now, old * times);
        }
        // Nothing new looks at an old one that was copied too.
        for id in &some {
            assert_eq!(looks.get(&Some(*id)), None, "{round}");
        }
        let turned = |old: &PlacementId| {
            let at = target(*old).filter(|at| some.contains(at));
            at.is_some()
        };
        let inside = looks
            .iter()
            .filter(|(at, _)| at.is_some_and(|at| new.contains(&at)));
        let inside: usize = inside.map(|(_, count)| count).sum();
        assert_eq!(inside, some.iter().filter(|id| turned(id)).count() * times);
        stage.go("history.undo", "{}");
        assert_eq!(stage.world.project.to_files(), start);
    }
}

#[test]
fn a_hundred_come_and_go_at_once() {
    let (mut world, mut dice) = (World::new(), Dice(3));
    let start = world.project.to_files();
    let steps = world.steps().0;
    let args = format!(r#""placements":["{BOX}"],"by":[0,0,2.5],"times":100"#);
    let new = copy(&mut world, &mut dice, &args);
    assert_eq!((new.len(), world.steps().0), (100, steps + 1));
    let p = |id: &PlacementId| *world.project.placements[id].1.at.p.fixed().unwrap();
    let mut places: Vec<_> = new.iter().map(p).collect();
    places.sort_by(|a, b| a[2].total_cmp(&b[2]));
    let first = *world.project.placements[&PlacementId::parse(BOX).unwrap()]
        .1
        .at
        .p
        .fixed()
        .unwrap();
    for (at, p) in places.iter().enumerate() {
        assert_eq!(*p, [first[0], first[1], first[2] + 2.5 * (at + 1) as f64]);
    }
    // No id is there twice, in whatever file.
    let files = world.project.to_files();
    let (opened, problems) = Project::open(&files).unwrap();
    assert_eq!(opened.to_files(), files);
    assert!(problems.is_empty(), "{problems:?}");
    world.run("history.undo", "{}").unwrap();
    assert_eq!(world.project.to_files(), start);

    for times in [0, -1, 10_001] {
        let args = format!(
            r#"{{"placements":["{BOX}"],"times":{times},"seed":"{}"}}"#,
            SeedId::parse("sd_01kdvdna0fe00800000000000z").unwrap()
        );
        let no = world.run("placement.duplicate", &args).unwrap_err();
        assert_eq!(no.code, Code::OutOfRange);
    }
}

/// Without a way it stands right beside the old one, however that is turned.
#[test]
fn it_stands_right_beside_what_it_is_a_copy_of() {
    let (mut stage, mut dice) = (Stage::new(), Dice(9));
    for _ in 0..50 {
        let these = boxes(&mut stage, &mut dice, 1);
        let args = format!(r#""placements":{}"#, list(&these));
        let new = copy(&mut stage.world, &mut dice, &args);
        let [was, is] = [these[0], new[0]].map(|id| reach(&stage.world.project, id, 0));
        assert!((is[0] - was[1]).abs() < 2.0 * MICRO, "{was:?} {is:?}");
    }
    let camera = stage.put("Camera", [1.0, 2.0, 3.0], "");
    let new = copy(
        &mut stage.world,
        &mut dice,
        &format!(r#""placements":["{camera}"]"#),
    );
    let is = stage.world.project.placements[&new[0]]
        .1
        .at
        .p
        .fixed()
        .copied();
    assert_eq!(is, Some([2.0, 2.0, 3.0]));
}

/// A shot in which the box goes otherwise shows the other one going like that too.
#[test]
fn what_is_different_in_one_shot_is_so_for_both() {
    let world = World::new();
    let mut files: Files = world.project.to_files();
    let layer = format!(
        r#""changes":[{{"id":"ch_{0:026}","on":{{"placement":"{BOX}"}},"how":"layer","value":{{"id":"ly_{0:026}","from":"shot","position":{{"path":{{"points":[{{"id":"pt_{0:026}","p":[0,5,0],"t":0}}]}}}}}}}}],"#,
        1
    );
    let shot = "sh_01kdvdna0pe00800000000000p";
    let mut found = 0;
    for bytes in files.values_mut() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let from = format!(r#""id":"{shot}","#);
        if text.contains(&from) {
            found += 1;
            *bytes = text.replace(&from, &format!("{from}{layer}")).into_bytes();
        }
    }
    assert_eq!(found, 1);
    let mut world = World {
        project: Project::open(&files).unwrap().0,
        history: Default::default(),
    };
    let new = copy(
        &mut world,
        &mut Dice(2),
        &format!(r#""placements":["{BOX}"],"by":[1,2,3],"times":2"#),
    );
    let shot = kino_document::ShotId::parse(shot).unwrap();
    let changes = &world.project.shots[&shot].1.changes;
    assert_eq!(changes.len(), 3);
    for (at, one) in changes.iter().enumerate() {
        let on = one.on.as_ref().unwrap().placement.unwrap();
        assert_eq!(at > 0, new.contains(&on));
        let layer = one.layer().unwrap();
        let points = &layer
            .position
            .as_ref()
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .points;
        let far = at as f64;
        assert_eq!(points[0].p, [far, 5.0 + 2.0 * far, 3.0 * far]);
    }
    let mut all = Vec::new();
    changes
        .iter()
        .for_each(|one| ids(&kino_document::Field::write(one), &mut all));
    let own: std::collections::BTreeSet<_> = all.iter().collect();
    assert_eq!(all.len(), own.len());
}
