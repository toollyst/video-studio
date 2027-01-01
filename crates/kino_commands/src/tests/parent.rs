//! What goes along with something else, and what it says anew when that changes.

use kino_document::{
    Change, EntityId, Field, Key, Keys, Pace, Parent, Place, PlacementId, Point, Project, SceneId,
    Step, Value,
};
use kino_evaluate::{Axes, Frame, Kept, undone};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, length, subtract};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::path::Moving;
use crate::tests::random::Dice;

pub fn between(dice: &mut Dice, from: f64, to: f64) -> f64 {
    from + (to - from) * dice.below(1 << 30) as f64 / f64::from(1 << 30)
}

fn three(dice: &mut Dice, far: f64) -> [f64; 3] {
    [0; 3].map(|_| between(dice, -far, far))
}

pub fn moment(dice: &mut Dice) -> Time {
    Time::from_flicks(dice.below(4 * 48) as i64 * FLICKS_PER_SECOND / 48)
}

fn id(n: usize) -> String {
    format!("pl_{:026}", n + 1)
}

fn frame(project: &Project, id: PlacementId, t: Time) -> Frame {
    let frame = Kept::default().frame_at(project, id, t);
    frame.unwrap_or_else(|why| panic!("{id}: {why}"))
}

fn far(a: [f64; 3], b: [f64; 3]) -> f64 {
    length(subtract(a, b))
}

/// How much two shapes differ, as a part of how large they are.
fn other(a: Frame, b: Frame) -> f64 {
    let [a, b] = [a, b].map(|is| is.axes());
    let large = a
        .as_flattened()
        .iter()
        .fold(0.0, |large, x| x.abs().max(large));
    let both = a.as_flattened().iter().zip(b.as_flattened());
    both.fold(0.0, |most, (a, b)| (a - b).abs().max(most)) / large
}

impl World {
    pub fn go(&mut self, name: &str, args: &str) {
        let done = self.run(name, args);
        done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
    }

    /// Lets one go along with another one, or by itself. `more` is what else is said about that.
    fn attach(&mut self, one: PlacementId, to: Option<PlacementId>, more: &str) {
        let to = to.map_or("null".into(), |to| format!("\"{to}\""));
        let args = format!(r#"{{"placement":"{one}","parent":{to}{more}}}"#);
        self.go("placement.setParent", &args);
    }

    fn take_away(&mut self, one: PlacementId, t: Time) {
        let args = format!(r#"{{"placement":"{one}","t":{}}}"#, t.flicks());
        self.go("placement.delete", &args);
    }

    pub fn all(&self) -> Vec<PlacementId> {
        let all = self.project.placements.keys();
        all.copied()
            .filter(|one| one.to_string() < id(1000))
            .collect()
    }

    fn above(&self, id: PlacementId) -> Option<(PlacementId, bool)> {
        let parent = self.project.placements[&id].1.parent.as_ref()?;
        Some((parent.placement, parent.inherit_scale))
    }

    /// The one itself, what that goes along with, and so on.
    fn chain(&self, id: PlacementId) -> Vec<PlacementId> {
        let next = |id: &PlacementId| self.above(*id).map(|(id, _)| id);
        std::iter::successors(Some(id), next).collect()
    }

    fn is_looking(&self, id: PlacementId) -> bool {
        let motion = self.project.motions.iter().find(|((_, one), _)| *one == id);
        let mut layers = motion.iter().flat_map(|(_, is)| &is.takes[0].layers);
        layers.any(|layer| {
            layer
                .facing
                .as_ref()
                .is_some_and(|facing| facing.at.is_some())
        })
    }

    /// Whether all that goes along with it stays where it is when `with` is said anew.
    fn is_whole(&self, id: PlacementId, with: PlacementId) -> bool {
        id == with
            || self.above(id).is_some_and(|(above, inherits)| {
                inherits && !self.is_looking(id) && self.is_whole(above, with)
            })
    }
}

/// Within a kilometer, and from a tenth to ten times as large in every direction. What is
/// promised is for these.
fn is_usual(is: &Frame) -> bool {
    let sizes = |axes: &Axes| axes.iter().map(|axis| length(*axis)).fold(0.0, f64::max);
    let near = is.p.iter().all(|x| x.abs() <= 1000.0);
    near && sizes(&is.axes()) <= 10.0 && undone(&is.axes()).is_some_and(|m| sizes(&m) <= 10.0)
}

/// Over how much of its path it looks, and the points of that. Both are there.
fn path_of(world: &mut World, id: PlacementId) -> (&mut f64, &mut Vec<Point>) {
    let motions = &mut world.project.motions;
    let of = *motions.keys().find(|(_, one)| *one == id).unwrap();
    let motion = motions.get_mut(&of).unwrap();
    let layer = &mut motion.takes[0].layers[0];
    let along = layer.facing.as_mut().unwrap().along.as_mut().unwrap();
    let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
    (&mut along.reach, &mut path.points)
}

/// So many of the box, some mirrored, and some with a path, looking anywhere. How fast that is
/// passed is said at some points.
pub fn many(dice: &mut Dice, count: usize) -> (World, SceneId) {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let entity = *world.project.entities.keys().nth(1).unwrap();
    for n in 0..count {
        let q = [0; 4].map(|_| between(dice, -1.0, 1.0));
        let s = [0; 3].map(|_| {
            let sign = if dice.below(8) == 0 { -1.0 } else { 1.0 };
            sign * kino_math::pow(10.0, between(dice, -0.3, 0.3))
        });
        let (id, p) = (id(n), three(dice, 200.0));
        world.go(
            "placement.drop",
            &format!(
                r#"{{"id":"{id}","scene":"{scene}","entity":"{entity}","p":{p:?},"q":{q:?},"s":{s:?}}}"#
            ),
        );
    }
    for n in (0..count).filter(|n| n % 3 == 0) {
        let own = id(n);
        for second in 1..4 {
            let (t, p) = (second * FLICKS_PER_SECOND, three(dice, 200.0));
            let args = format!(
                r#"{{"placement":"{own}","t":{t},"p":{p:?},"take":{},"layer":{},"start":{},"point":{}}}"#,
                dice.id("tk"),
                dice.id("ly"),
                dice.id("pt"),
                dice.id("pt")
            );
            world.go("motion.setPointAt", &args);
        }
        let one = world.all()[n];
        for point in path_of(&mut world, one).1 {
            for pace in [&mut point.arrive, &mut point.leave] {
                if dice.below(2) == 0 {
                    *pace = Pace::Speed(between(dice, 0.0, 200.0));
                }
            }
        }
        let how = match n % 9 {
            0 => r#""kind":"stand""#.into(),
            3 => r#""kind":"along""#.into(),
            _ => format!(r#""kind":"at","target":"{}""#, id(n - 1)),
        };
        world.go(
            "motion.setFacing",
            &format!(r#"{{"placement":"{own}",{how}}}"#),
        );
    }
    world.history = crate::History::default();
    (world, scene)
}

#[test]
fn nothing_jumps_when_something_goes_along_with_something_else() {
    let mut dice = Dice(39);
    let mut world = many(&mut dice, 16).0;
    let (all, mut tries) = (world.all(), 0);
    let (mut done, mut refused, mut skewed, mut below) = (0, 0, 0, 0);
    let mut worst = [0.0_f64; 3];
    while done < 10_000 {
        // What leans in something that turns gets thinner every time, so there is a new world
        // before nothing in it has a usual size any more.
        tries += 1;
        if tries % 150 == 0 {
            world = many(&mut dice, 16).0;
        }
        let (one, t) = (dice.pick(&all).unwrap(), moment(&mut dice));
        let (was, to) = (world.above(one), dice.pick(&all).unwrap());
        let parent = match dice.below(6) {
            0 => "null".into(),
            1 => was.map_or("null".into(), |(id, _)| format!("\"{id}\"")),
            _ if world.chain(to).len() > 5 || !is_usual(&frame(&world.project, to, t)) => continue,
            _ => format!("\"{to}\""),
        };
        let inherits = ["", r#","inheritScale":true"#, r#","inheritScale":false"#];
        let inherits = inherits[dice.below(3)];
        let time = t.flicks();
        let args = format!(r#"{{"placement":"{one}","parent":{parent}{inherits},"t":{time}}}"#);

        let along = all
            .iter()
            .copied()
            .filter(|id| world.chain(*id).contains(&one));
        let along: Vec<_> = along.map(|id| (id, frame(&world.project, id, t))).collect();
        let was_in = was.map(|(id, _)| frame(&world.project, id, t));
        if !along.iter().map(|(_, is)| is).chain(&was_in).all(is_usual) {
            continue;
        }
        // Only sometimes, because it takes longer than all the rest.
        let bytes = (done % 50 == 0).then(|| world.project.to_files());
        let steps = world.steps().0;
        if let Err(why) = world.run("placement.setParent", &args) {
            assert_eq!(why.code, Code::Cycle, "{args}: {why:?}");
            refused += 1;
            continue;
        }
        if world.steps().0 == steps {
            continue;
        }
        done += 1;
        // The way along a path in something that leans is another one.
        let turns = |id| id == all[3] || id == all[12];
        let looks = world.is_looking(one);
        for (id, was) in along {
            let is = frame(&world.project, id, t);
            let above = world.above(id).map(|(above, _)| above);
            // What goes along with it stays nevertheless.
            let stays = !turns(id) && !looks;
            let holds = above.is_some_and(|above| stays && world.is_whole(above, one));
            if id == one || holds {
                worst[0] = worst[0].max(far(was.p, is.p));
                below += usize::from(id != one);
            }
            if stays && world.is_whole(id, one) {
                worst[usize::from(id != one) + 1] =
                    worst[usize::from(id != one) + 1].max(other(was, is));
            }
        }
        skewed += usize::from(world.project.placements[&one].1.at.k != [0.0; 3]);
        if let Some(bytes) = bytes {
            let after = world.project.to_files();
            world.go("history.undo", "{}");
            assert!(world.project.to_files() == bytes, "{args}");
            world.go("history.redo", "{}");
            assert!(world.project.to_files() == after, "{args}");
        }
    }
    assert!(
        refused > 100 && skewed > 1000 && below > 1000,
        "{refused} {skewed} {below}"
    );
    assert!(
        worst[0] < 1e-6 && worst[1] < 1e-9 && worst[2] < 1e-9,
        "{worst:?}"
    );
}

#[test]
fn what_has_a_path_looks_and_goes_the_same_way_in_something_larger() {
    let mut dice = Dice(40);
    let (mut worst, mut said) = ([0.0_f64; 3], 0);
    for round in 0..400 {
        // The last one looks along its path, and all the others stand still.
        let (mut world, _) = many(&mut dice, 4);
        let all = world.all();
        let (one, others) = (all[3], [all[1], all[2]]);
        for upright in others {
            let (half, by) = (between(&mut dice, -1.5, 1.5), between(&mut dice, 0.2, 6.0));
            let q = [0.0, kino_math::sin(half), 0.0, kino_math::cos(half)];
            world.go(
                "placement.rotate",
                &format!(r#"{{"placement":"{upright}","q":{q:?}}}"#),
            );
            let args = format!(r#"{{"placement":"{upright}","s":[{by},{by},{by}]}}"#);
            world.go("placement.scale", &args);
        }
        if round % 4 == 0 {
            world.attach(others[0], Some(others[1]), "");
        }
        let first = [2.5, 0.0, between(&mut dice, 1.0, 50.0)][dice.below(3)];
        *path_of(&mut world, one).0 = first;
        let times = [(); 5].map(|()| moment(&mut dice));
        let look = |world: &World| times.map(|t| frame(&world.project, one, t));
        let was = look(&world);
        for _ in 0..4 {
            let (parent, t) = (world.above(one), times[dice.below(5)]);
            let when = format!(r#","t":{}"#, t.flicks());
            match (parent, dice.below(4)) {
                (Some(_), 0) => world.attach(one, None, &when),
                (Some((parent, _)), 1) => world.take_away(parent, t),
                (_, any) => {
                    let more = format!(r#"{when},"inheritScale":{}"#, any == 2);
                    world.attach(one, Some(others[dice.below(2)]), &more);
                }
            }
            // How long a path is, is measured to a micrometer, as seen from where it is. So the
            // direction at another moment is not quite as exact.
            for ((was, is), at) in was.iter().zip(look(&world)).zip(times) {
                let shape = 1 + usize::from(at != t);
                worst[0] = worst[0].max(far(was.p, is.p));
                worst[shape] = worst[shape].max(other(*was, is));
            }
            said += usize::from(*path_of(&mut world, one).0 != first);
            if world.above(one).is_none() {
                break;
            }
        }
    }
    assert!(said > 200, "{said}");
    assert!(
        worst[0] < 1e-6 && worst[1] < 1e-9 && worst[2] < 1e-7,
        "{worst:?}"
    );

    // In what is exactly as large everything keeps its last digit, also when that is mirrored.
    let (mut world, _) = many(&mut dice, 4);
    let [on, one] = [1, 3].map(|n| world.all()[n]);
    let args = format!(r#"{{"placement":"{on}","s":[1,-1,1]}}"#);
    world.go("placement.scale", &args);
    path_of(&mut world, one).1[1].leave = Pace::Speed(0.1);
    world.attach(one, Some(on), "");
    let (reach, points) = path_of(&mut world, one);
    assert_eq!((*reach, &points[1].leave), (2.5, &Pace::Speed(0.1)));
}

#[test]
fn what_goes_its_way_on_something_that_leans_comes_back_as_it_was() {
    let mut dice = Dice(45);
    for round in 0..200 {
        // The last one looks along its path, and leans itself. The other one leans anywhere.
        let (mut world, _) = many(&mut dice, 4);
        assert_eq!(world.project.settings.calc.way("facing"), 5);
        let all = world.all();
        let (on, one) = (all[1], all[3]);
        world.go(
            "placement.scale",
            &format!(r#"{{"placement":"{on}","s":[1,1,1]}}"#),
        );
        let times = [(); 5].map(|()| moment(&mut dice));
        let look = |world: &World| times.map(|t| frame(&world.project, one, t));
        let was = look(&world);
        let when = format!(r#","t":{}"#, times[0].flicks());
        world.attach(one, Some(on), &when);
        let there = look(&world)[0];
        assert!(far(there.p, was[0].p) < 1e-6);
        if round % 2 == 0 {
            world.attach(one, None, &when);
        } else {
            world.take_away(on, times[0]);
        }
        for (was, is) in was.into_iter().zip(look(&world)) {
            let differs = (far(was.p, is.p), other(was, is));
            assert!(differs.0 < 1e-6 && differs.1 < 1e-7, "{round} {differs:?}");
        }
    }
}

/// So many times as large at `t`, in every direction. The last key counts from then on.
fn sized(world: &mut World, dice: &mut Dice, id: PlacementId, second: i64, by: f64) {
    let ids = format!(r#""take":{},"layer":{}"#, dice.id("tk"), dice.id("ly"));
    let t = second * FLICKS_PER_SECOND;
    let args = format!(r#"{{"of":"{id}","field":"at.s","t":{t},"v":[{by},{by},{by}],{ids}}}"#);
    world.go("motion.setValueKey", &args);
}

#[test]
fn what_gets_larger_has_the_size_of_that_moment() {
    let mut dice = Dice(43);
    for round in 0..100 {
        let (mut world, _) = many(&mut dice, 5);
        // One looks along its path, and the other one stands still and gets larger by itself.
        let all = world.all();
        let (on, one, still) = (all[1], all[3], all[2]);
        // What is up for the one that looks along its path is so in there too.
        let half = between(&mut dice, -1.5, 1.5);
        let q = [0.0, kino_math::sin(half), 0.0, kino_math::cos(half)];
        world.go(
            "placement.rotate",
            &format!(r#"{{"placement":"{on}","q":{q:?}}}"#),
        );
        for thing in [on, still] {
            let size = [0, 2, 4].map(|second| (second, between(&mut dice, 0.2, 6.0)));
            for (second, by) in size {
                sized(&mut world, &mut dice, thing, second, by);
            }
        }
        let t = moment(&mut dice);
        let when = format!(r#","t":{}"#, t.flicks());
        let look = |world: &World| [one, still].map(|id| frame(&world.project, id, t));
        let was = look(&world);
        let first = *path_of(&mut world, one).0;
        let is_there = |world: &World, why: &str| {
            // How long a path is, is only measured to a micrometer, as seen from where it is.
            for ((was, is), turn) in was.into_iter().zip(look(world)).zip([1e-7, 1e-9]) {
                let differs = (far(was.p, is.p), other(was, is));
                assert!(
                    differs.0 < 1e-6 && differs.1 < turn,
                    "{round} {why} {differs:?}"
                );
            }
        };
        for id in [one, still] {
            world.attach(id, Some(on), &when);
        }
        is_there(&world, "attached");
        // What is said in meters is as much longer as the other one is smaller then.
        let by = frame(&world.project, on, t).metre();
        let reach = *path_of(&mut world, one).0;
        assert!((reach * by / first - 1.0).abs() < 1e-9, "{reach} {by}");
        if round % 2 == 0 {
            world.take_away(on, t);
        } else {
            for id in [one, still] {
                world.attach(id, None, &when);
            }
        }
        is_there(&world, "by itself again");
    }
}

#[test]
fn whoever_looked_at_what_got_larger_looks_where_it_was_last() {
    let mut dice = Dice(44);
    for in_file in [false, true] {
        let (mut world, scene) = many(&mut dice, 5);
        let all = world.all();
        let (on, gone, camera) = (all[1], all[2], all[4]);
        // It is on nothing with a path, and nothing else moves after the third second.
        world.attach(gone, Some(on), "");
        sized(&mut world, &mut dice, on, 0, 1.0);
        sized(&mut world, &mut dice, on, 9, 5.0);
        if in_file {
            // The same, written where the size stands.
            let motion = world.project.motions.remove(&(scene, on)).unwrap();
            let row = &motion.takes[0].layers[0].channels[0];
            let keys = row.keys.iter().map(|key| Key {
                t: key.t,
                v: key.v.clone().to::<[f64; 3]>().unwrap(),
                shape: key.shape.clone(),
                ..Key::default()
            });
            let keys = Keys {
                keys: keys.collect(),
                ..Keys::default()
            };
            world.project.placements.get_mut(&on).unwrap().1.at.s = Value::Keys(keys);
        }
        let ids = format!(r#""take":{},"layer":{}"#, dice.id("tk"), dice.id("ly"));
        let args = format!(r#"{{"placement":"{camera}","kind":"at","target":"{gone}",{ids}}}"#);
        world.go("motion.setFacing", &args);
        let looks = |world: &World, second: i64| {
            let t = Time::from_flicks(second * FLICKS_PER_SECOND);
            frame(&world.project, camera, t).turn
        };
        let last = looks(&world, 100);
        assert_ne!(last, looks(&world, 3));
        world.take_away(gone, Time::default());
        assert_eq!([0, 3, 100].map(|second| looks(&world, second)), [last; 3]);
    }
}

#[test]
fn whoever_looked_at_what_went_along_looks_where_it_was_last() {
    let mut dice = Dice(41);
    for round in 0..100 {
        // The first one has a path, and so the second, and what is on that, comes to its end
        // when the first one does.
        let (mut world, _) = many(&mut dice, 6);
        let all = world.all();
        let [mover, on, gone, camera] = [all[0], all[1], all[1 + round % 2], all[4]];
        for (one, parent) in [(on, mover), (all[2], on)] {
            world.attach(one, Some(parent), "");
        }
        let ids = format!(r#""take":{},"layer":{}"#, dice.id("tk"), dice.id("ly"));
        let args = format!(r#"{{"placement":"{camera}","kind":"at","target":"{gone}",{ids}}}"#);
        world.go("motion.setFacing", &args);
        let looks = |world: &World, second: i64| {
            let t = Time::from_flicks(second * FLICKS_PER_SECOND);
            frame(&world.project, camera, t).turn
        };
        let (last, begins) = (looks(&world, 100), looks(&world, 1));
        assert_ne!(last, begins);
        world.take_away(gone, moment(&mut dice));
        let is = [0, 1, 2, 100].map(|second| looks(&world, second));
        assert_eq!(is, [last; 4]);
    }
}

#[test]
fn what_is_broken_holds_nothing() {
    let mut dice = Dice(42);
    for how in 0..3 {
        let (mut world, all) = three_on_one(&mut dice);
        let [first, one] = [all[0], all[1]];
        let around = Parent {
            placement: one,
            ..Parent::default()
        };
        let (id, path, to) = match how {
            0 => (first, vec!["entity"], EntityId::default().write()),
            1 => (first, vec!["parent"], around.write()),
            _ => (one, vec!["at", "q"], [0.0; 4].write()),
        };
        let change = Change::Set {
            at: Place::Placement(world.project.placements[&id].0, id),
            path: path.into_iter().map(Step::Field).collect(),
            to: Some(to),
        };
        world.project.apply(change).unwrap();
        world.project.check();
        let bytes = world.project.to_files();
        let was = world.project.placements[&one].1.at.clone();
        // Nobody knows where it is, so it cannot be taken somewhere else, but it can go.
        let args = format!(r#"{{"placement":"{one}","parent":"{}"}}"#, all[2]);
        assert!(world.run("placement.setParent", &args).is_err());
        world.attach(one, None, "");
        let is = &world.project.placements[&one].1.at;
        assert_eq!((world.above(one), is), (None, &was));
        world.go("history.undo", "{}");
        assert!(world.project.to_files() == bytes);
    }
}

/// Three of the box, all on the first, which has a path.
fn three_on_one(dice: &mut Dice) -> (World, Vec<PlacementId>) {
    let (mut world, _) = many(dice, 4);
    let all = world.all();
    for one in &all[1..] {
        world.attach(*one, Some(all[0]), "");
    }
    (world, all)
}

#[test]
fn what_goes_along_with_something_that_is_taken_away_stays_there() {
    let mut dice = Dice(13);
    for film in [false, true] {
        let (mut world, all) = three_on_one(&mut dice);
        // The first shot shows the scene from its beginning on.
        let t = Time::from_flicks(2 * FLICKS_PER_SECOND);
        let was: Vec<_> = all[1..]
            .iter()
            .map(|id| frame(&world.project, *id, t))
            .collect();
        let bytes = world.project.to_files();
        let when = if film { "T" } else { "t" };
        let args = format!(r#"{{"placement":"{}","{when}":{}}}"#, all[0], t.flicks());
        world.go("placement.delete", &args);
        for (id, was) in all[1..].iter().zip(was) {
            assert_eq!(world.above(*id), None);
            let is = frame(&world.project, *id, t);
            // The last one looks along its path, and up is what is up where that is.
            let turns = *id == all[3];
            assert!(far(was.p, is.p) < 1e-6, "{was:?} {is:?}");
            assert!(turns || other(was, is) < 1e-9, "{was:?} {is:?}");
        }
        world.go("history.undo", "{}");
        assert!(world.project.to_files() == bytes);
    }
    // When nobody can say where they are, they are let go all the same.
    let (mut world, all) = three_on_one(&mut dice);
    let numbers = |world: &World| {
        all[1..]
            .iter()
            .map(|id| world.project.placements[id].1.at.clone())
            .collect::<Vec<_>>()
    };
    let first = &mut world.project.placements.get_mut(&all[0]).unwrap().1;
    first.at.q = Value::Formula(Default::default());
    let was = numbers(&world);
    world.take_away(all[0], Time::default());
    assert!(all[1..].iter().all(|id| world.above(*id).is_none()));
    assert_eq!(numbers(&world), was);
}

#[test]
fn something_without_a_size_takes_nothing_and_holds_nothing() {
    let (mut world, all) = three_on_one(&mut Dice(10));
    let [flat, on, free] = [all[0], all[1], all[2]];
    world.attach(free, None, "");
    // As it can be in the middle of a movement.
    let is = &mut world.project.placements.get_mut(&flat).unwrap().1;
    is.at.s = Value::Fixed([2.0, 0.0, 1.0]);
    let t = Time::default();
    let bytes = world.project.to_files();
    let args = format!(r#"{{"placement":"{free}","parent":"{flat}"}}"#);
    let refused = world.run("placement.setParent", &args);
    let refused = refused.unwrap_err();
    assert_eq!(refused.code, Code::OutOfRange);
    assert!(
        refused
            .fix
            .is_some_and(|fix| fix.contains("another moment"))
    );
    assert!(world.project.to_files() == bytes);

    let (was, own) = (
        frame(&world.project, on, t),
        world.project.placements[&on].1.at.clone(),
    );
    world.attach(on, None, "");
    let is = frame(&world.project, on, t);
    assert!(far(was.p, is.p) < 1e-6, "{was:?} {is:?}");
    let at = &world.project.placements[&on].1.at;
    assert_eq!((&at.s, at.k), (&own.s, own.k));
    let mut line = String::new();
    at.write().write_line(&mut line);
    assert!(
        !line.contains("null") && is.axes().as_flattened().iter().all(|x| x.is_finite()),
        "{line}"
    );
}

#[test]
fn a_size_that_changes_is_said_anew_at_every_moment() {
    let mut dice = Dice(5);
    let (mut world, _) = many(&mut dice, 9);
    let all = world.all();
    let fixed = [[1.0, 2.0, 3.0], [-2.0, 0.5, 1.0]];
    let sizes = |world: &World| world.project.placements[&all[1]].1.at.s.clone();
    let mut both = fixed.map(|s| {
        let mut world = World {
            project: world.project.clone(),
            history: crate::History::default(),
        };
        world.project.placements.get_mut(&all[1]).unwrap().1.at.s = Value::Fixed(s);
        world
    });
    let keys = fixed.iter().zip(0..).map(|(v, second)| Key {
        t: Time::from_flicks(second * FLICKS_PER_SECOND),
        v: *v,
        r#in: None,
        out: None,
        kind: "key".into(),
        shape: "auto".into(),
        pose: None,
        anchor: None,
        unknown: Default::default(),
    });
    let keys = Keys {
        keys: keys.collect(),
        unknown: Default::default(),
    };
    world.project.placements.get_mut(&all[1]).unwrap().1.at.s = Value::Keys(keys);
    world.attach(all[1], Some(all[2]), r#","t":1000"#);
    let Value::Keys(is) = sizes(&world) else {
        panic!()
    };
    for (other, key) in both.iter_mut().zip(&is.keys) {
        other.attach(all[1], Some(all[2]), r#","t":1000"#);
        assert_eq!(sizes(other), Value::Fixed(key.v));
    }
    assert_ne!(is.keys[0].v, fixed[0]);
}

#[test]
fn what_cannot_be_attached_says_why() {
    let (mut world, all) = three_on_one(&mut Dice(4));
    let [first, one] = [all[0], all[1]];
    let bytes = world.project.to_files();
    let gone = "pl_00000000000000000000009999";
    let mut wrong = |args: &str| {
        let steps = world.steps();
        let why = world.run("placement.setParent", args).unwrap_err();
        assert!(
            world.project.to_files() == bytes && world.steps() == steps,
            "{args}"
        );
        (why.code, why.say)
    };
    let (code, _) = wrong(&format!(r#"{{"placement":"{gone}","parent":"{one}"}}"#));
    assert_eq!(code, Code::UnknownId);
    let (code, _) = wrong(&format!(r#"{{"placement":"{one}","parent":"{gone}"}}"#));
    assert_eq!(code, Code::UnknownId);
    let (code, _) = wrong(&format!(r#"{{"placement":"{one}","t":0,"T":0}}"#));
    assert_eq!(code, Code::BadValue);
    // The same again is nothing to take back.
    let steps = world.steps();
    for inherits in ["", r#","inheritScale":true"#] {
        world.attach(one, Some(first), &format!(r#"{inherits},"t":9"#));
        world.attach(first, None, "");
    }
    assert!(world.project.to_files() == bytes && world.steps() == steps);
    // Only the part is another one: it goes along with the whole of it all the same.
    let at = world.project.placements[&one].1.at.clone();
    world.attach(one, Some(first), r#","part":"lid""#);
    let is = &world.project.placements[&one].1;
    let part = is
        .parent
        .as_ref()
        .and_then(|parent: &Parent| parent.part.as_deref());
    assert_eq!((part, &is.at), (Some("lid"), &at));
    // What is pinned stays with what it goes along with.
    world.go(
        "value.set",
        &format!(r#"{{"of":"{one}","path":["pinned"],"to":true}}"#),
    );
    let why = world.run(
        "placement.setParent",
        &format!(r#"{{"placement":"{one}"}}"#),
    );
    assert_eq!(why.unwrap_err().code, Code::Pinned);
}

#[test]
fn what_a_camera_sees_stays_when_it_goes_along_with_something_stretched() {
    let mut dice = Dice(43);
    let mut worst = 0.0_f64;
    for _ in 0..200 {
        let (mut world, _) = many(&mut dice, 2);
        let all: Vec<_> = world.project.placements.keys().copied().collect();
        let camera = all.iter().copied().find(|id| {
            let is = &world.project.placements[id].1;
            world.project.entities[&is.entity].kind() == "camera"
        });
        let (camera, on, t) = (camera.unwrap(), world.all()[1], Time::default());
        let was = frame(&world.project, camera, t);
        world.attach(camera, Some(on), "");
        let is = frame(&world.project, camera, t);
        let turned = was.turn.iter().zip(is.turn);
        worst = turned.fold(worst, |most, (was, is)| most.max(far(*was, is)));
    }
    assert!(worst < 1e-9, "{worst}");
}

/// Two uneven sizes make a slant, and what stands in that can be turned in many ways.
#[test]
fn a_camera_looks_where_it_did_when_what_it_stands_on_goes_along_with_something() {
    let mut dice = Dice(60);
    let mut worst = 0.0_f64;
    for round in 0..200 {
        let (mut world, _) = many(&mut dice, 2);
        let all = world.project.placements.values();
        let camera = all.map(|(_, is)| is);
        let mut camera = camera.filter(|is| world.project.entities[&is.entity].kind() == "camera");
        let camera = camera.next().unwrap().id;
        let [on, under] = [1, 0].map(|n| world.all()[n]);
        world.attach(camera, Some(on), "");
        let t = Time::from_flicks((round % 3) * FLICKS_PER_SECOND);
        if round % 2 == 0 {
            for (t, v) in [(0, 10), (2, 50)] {
                let t = t * FLICKS_PER_SECOND;
                let (take, layer) = (dice.id("tk"), dice.id("ly"));
                world.go("motion.setValueKey", &format!(
                    r#"{{"of":"{camera}","field":"turn.y","t":{t},"v":{v},"take":{take},"layer":{layer}}}"#
                ));
            }
        }
        let mut same = |world: &mut World, how: &dyn Fn(&mut World)| {
            let was = frame(&world.project, camera, t);
            how(world);
            let is = frame(&world.project, camera, t);
            let turned = was.turn.iter().zip(is.turn);
            worst = turned.fold(worst, |most, (was, is)| most.max(far(*was, is)));
            worst = worst.max(far(was.p, is.p) / 1000.0);
        };
        let at = format!(r#","t":{}"#, t.flicks());
        same(&mut world, &|world| world.attach(on, Some(under), &at));
        same(&mut world, &|world| world.attach(on, None, &at));
        let args = format!(r#"{{"placement":"{on}","parent":"{under}"{at}}}"#);
        let done = world.run("placement.setParent", &args).unwrap();
        assert!(!format!("{done:?}").contains("slant"), "{done:?}");
    }
    assert!(worst < 1e-5, "{worst}");
}

/// What a camera carries stands in what the camera is said to be, and that can only be turned.
#[test]
fn what_a_camera_carries_stays_when_the_camera_goes_along_with_something() {
    let mut dice = Dice(70);
    let mut worst = 0.0_f64;
    for round in 0..200 {
        let (mut world, _) = many(&mut dice, 3);
        let camera = world.project.placements.values().map(|(_, is)| is);
        let mut camera = camera.filter(|is| world.project.entities[&is.entity].kind() == "camera");
        let camera = camera.next().unwrap().id;
        let [load, base, below] = [0, 1, 2].map(|n| world.all()[n]);
        world.attach(load, Some(camera), "");
        // Whatever stands on that, or between the two, is none the wiser.
        if round % 3 == 0 {
            world.attach(below, Some(load), "");
        } else if round % 3 == 1 {
            world.attach(camera, Some(below), "");
        }
        let on = if round % 3 == 1 { below } else { camera };
        let t = Time::from_flicks((round % 4) * FLICKS_PER_SECOND);
        let at = format!(r#","t":{}"#, t.flicks());
        for to in [Some(base), None] {
            let was = [camera, load, below].map(|id| frame(&world.project, id, t));
            world.attach(on, to, &at);
            let is = [camera, load, below].map(|id| frame(&world.project, id, t));
            for (which, (was, is)) in was.into_iter().zip(is).enumerate() {
                worst = worst.max(far(was.p, is.p));
                // A camera has no size that anybody sees.
                let [a, b] = [was, is].map(|one| if which == 0 { one.turn } else { one.axes() });
                worst = a
                    .iter()
                    .zip(b)
                    .fold(worst, |most, (a, b)| most.max(far(*a, b)));
            }
        }
    }
    assert!(worst < 1e-9, "{worst}");
}

/// What leans turns what looks where its path goes. That is said, and nothing else moves.
#[test]
fn what_goes_along_with_something_that_is_turned_by_its_path_stays_there() {
    let Moving { mut world, id } = Moving::new();
    let all = world.project.placements.keys().copied();
    let others: Vec<_> = all.filter(|one| *one != id).collect();
    let (leans, load) = (others[0], others[1]);
    let lean = Quat::about([1.0, 0.0, 0.4], 0.6).unwrap().0;
    let args = format!(r#"{{"placement":"{leans}","q":{lean:?}}}"#);
    world.run("placement.rotate", &args).unwrap();
    let t = Time::from_flicks(FLICKS_PER_SECOND);
    let at = format!(r#","t":{}"#, t.flicks());
    world.attach(load, Some(id), &at);
    assert!(world.history.take_left().is_empty());
    let was = [id, load].map(|id| frame(&world.project, id, t));
    for to in [Some(leans), None] {
        world.attach(id, to, &at);
        let left = world.history.take_left();
        let is = [id, load].map(|id| frame(&world.project, id, t));
        assert!(far(was[0].p, is[0].p) < 1e-9 && far(was[1].p, is[1].p) < 1e-9);
        assert!(other(was[1], is[1]) < 1e-9);
        // It comes back as it was, and that is another way round than in between.
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].why.starts_with("it looks where its path goes"));
        assert_eq!(other(was[0], is[0]) < 1e-9, to.is_none());
    }
}
