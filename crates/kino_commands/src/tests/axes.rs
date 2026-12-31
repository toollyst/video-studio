//! Where something is along each axis alone. A path and its keys for each axis stand for the same
//! motion, so whatever is done with one has to come out as with the other.

use kino_document::{Json, PlacementId, Project, SceneId, Value};
use kino_evaluate::{Kept, end_of};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::tests::World;
use crate::tests::merge::{
    ADDS, COVERS, WHY, apart, is_late, layer_id, layers, part, path, read, some_world, these, world,
};
use crate::tests::random::Dice;
use crate::{Code, Refusal};

const SECOND: i64 = FLICKS_PER_SECOND;

/// Whether the layer says it for each axis alone.
fn per_axis(project: &Project, id: PlacementId, n: usize) -> bool {
    layers(project, id)[n].going().is_some()
}

fn place(project: &Project, id: PlacementId, t: i64) -> [f64; 3] {
    let frame = Kept::default().frame_at(project, id, Time::from_flicks(t));
    frame.unwrap().p
}

/// Where it is at every frame of a film with 24 in a second.
fn places(project: &Project, scene: SceneId, id: PlacementId) -> Vec<[f64; 3]> {
    let end = end_of(project, scene).flicks();
    let every = SECOND / 24;
    (0..=end / every)
        .map(|n| place(project, id, n * every))
        .collect()
}

/// Whether taking it back and doing it again leads to the same bytes.
fn goes_back(world: &mut World, before: &Project) {
    let now = world.project.to_files();
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before.to_files());
    world.run("history.redo", "{}").unwrap();
    assert!(world.project.to_files() == now);
}

fn try_as(world: &World, id: PlacementId, n: usize, to: &str) -> Result<Json, Refusal> {
    let layer = layer_id(n).to_string();
    let text = format!(r#"{{"placement":"{id}","as":"{to}","into":"{layer}"}}"#);
    let args = Json::read(&text, 1).unwrap();
    let args = crate::others::TryAs::read(crate::Args::new(args)?)?;
    crate::try_as(&world.project, args)
}

/// Random motions become keys for each axis, and a path again. Everything is seen as before, or
/// somebody hears why not and nothing has changed.
fn some_changes(seed: u64, many: usize) {
    let mut dice = Dice(seed);
    let (mut done, mut late, mut rounds) = (0, Vec::new(), 0);
    while done < many {
        rounds += 1;
        assert!(rounds < many * 4, "{done} of {rounds}: {late:#?}");
        let count = 1 + dice.below(2);
        let (mut world, scene, id) = some_world(&mut dice, count);
        let n = dice.below(count);
        let first = world.project.clone();
        let layer = &layers(&first, id)[n];
        let has_path = layer.position.as_ref().is_some_and(|is| is.path.is_some());
        if !has_path && !per_axis(&first, id, n) {
            continue;
        }
        let ways = match has_path {
            true => [("motion.toAxes", "axes"), ("motion.toPath", "path")],
            false => [("motion.toPath", "path"), ("motion.toAxes", "axes")],
        };
        let mut all = true;
        for (name, to) in ways {
            let was = world.project.clone();
            let tried = try_as(&world, id, n, to);
            assert!(world.project == was);
            let said = match into(&mut world, name, id, n) {
                Ok(said) => said,
                Err(why) => {
                    assert!(world.project.to_files() == was.to_files());
                    assert_eq!(why.code, Code::BadValue, "{rounds}: {why:?}");
                    assert!(WHY.iter().any(|one| why.say.contains(one)), "{why:?}");
                    assert_eq!(tried.unwrap_err().say, why.say);
                    if is_late(&why) {
                        late.push(format!("{rounds} {name}: {}", why.say));
                    }
                    all = false;
                    break;
                }
            };
            assert_eq!(tried.unwrap(), said);
            assert_eq!(per_axis(&world.project, id, n), to == "axes");
            let off = apart(&was, &world.project, scene, id);
            assert!(off.is_near(), "{rounds} {name}: {off:?} {said:?}");
            goes_back(&mut world, &was);
        }
        if all {
            done += 1;
            let off = apart(&first, &world.project, scene, id);
            assert!(off.far < 1e-3 && off.turn < 0.2, "{rounds}: {off:?}");
        }
    }
    println!("{done} of {rounds}, {}: {late:#?}", late.len());
    assert!(late.len() * 20 <= many, "{done} {}", late.len());
}

fn into(world: &mut World, name: &str, id: PlacementId, n: usize) -> Result<Json, Refusal> {
    let layer = layer_id(n);
    world.run(name, &format!(r#"{{"placement":"{id}","into":"{layer}"}}"#))?;
    Ok(world.history.take_baked().pop().unwrap_or_default())
}

#[test]
fn a_path_becomes_keys_for_each_axis_and_a_path_again() {
    some_changes(1, 40);
}

#[test]
#[ignore = "takes minutes: cargo test --release -p kino_commands many_ -- --ignored"]
fn many_paths_become_keys_for_each_axis_and_a_path_again() {
    (2..12).for_each(|seed| some_changes(seed, 100));
}

/// A ball that is thrown: from point to point, a second each.
const THROWN: [(f64, [f64; 3]); 4] = [
    (0.0, [-3.0, 1.0, 0.5]),
    (1.0, [-1.0, 4.0, 0.0]),
    (2.0, [1.5, 1.0, -1.0]),
    (3.0, [4.0, 2.5, 2.0]),
];

#[test]
fn only_what_is_changed_along_one_axis_moves() {
    let (mut world, scene, id) = world(these(&[&format!("{COVERS},{}", path(&THROWN))]), false, "");
    into(&mut world, "motion.toAxes", id, 0).unwrap();
    // What asks for a path says what it is about by its name, and what makes one.
    let args = format!(r#"{{"placement":"{id}"}}"#);
    let no = world.run("motion.evenSpeed", &args).unwrap_err();
    let who = world
        .project
        .call(kino_document::Place::Placement(scene, id));
    assert_eq!(no.say, format!("{who} has no path"));
    assert!(no.fix.unwrap().contains("motion.toPath"));
    let was = world.project.clone();
    let one = &layers(&was, id)[0].going().unwrap().y.keys;
    let before = |t: i64| place(&was, id, t);
    let (t, v) = (one[one.len() / 2].t.flicks(), 9.25);
    let args = format!(r#"{{"of":"{id}","field":"place.y","t":{t},"v":{v}}}"#);
    world.run("motion.setValueKey", &args).unwrap();
    let mut moved = 0;
    for n in 0..=end_of(&was, scene).flicks() * 120 / SECOND {
        let t = n * SECOND / 120;
        let old = before(t);
        let new = place(&world.project, id, t);
        for i in [0, 2] {
            assert_eq!(old[i].to_bits(), new[i].to_bits(), "{n}");
        }
        moved += usize::from(old[1] != new[1]);
    }
    assert!(moved > 20, "{moved}");
    goes_back(&mut world, &was);
}

const LEANS: &str = r#"{"e":[20,40,10],"order":"YXZ"}"#;

#[test]
fn it_stays_where_it_is_in_whatever_leans_or_is_stretched() {
    let mut dice = Dice(5);
    let mut most = 0.0_f64;
    for round in 0..30 {
        let (mut twins, scene, id) = twins(&mut dice, round % 2 == 0);
        let world = &mut twins[1];
        // All of it by axis: how fast a path goes comes from how long it is.
        if round % 2 == 0 {
            into(world, "motion.toAxes", id, 0).unwrap();
        }
        let ids: Vec<_> = world.project.placements.keys().copied().collect();
        let parent = &mut world.project.placements.get_mut(&ids[3]).unwrap().1;
        let size = [0; 3].map(|_| 0.3 + part(&mut dice) * 3.0);
        (parent.at.q, parent.at.s) = (Value::Fixed(read(LEANS)), Value::Fixed(size));
        let was = world.project.clone();
        let mut stays = |world: &mut World, args: String| {
            let before = world.project.clone();
            world.run("placement.setParent", &args).unwrap();
            goes_back(world, &before);
            let [a, b] = [&was, &world.project].map(|is| places(is, scene, id));
            let off = a.iter().zip(&b).map(|(a, b)| length(subtract(*a, *b)));
            most = off.fold(most, f64::max);
            assert!(per_axis(&world.project, id, 0));
        };
        let parent = ids[3];
        stays(
            world,
            format!(r#"{{"placement":"{id}","parent":"{parent}","t":{SECOND}}}"#),
        );
        stays(
            world,
            format!(r#"{{"placement":"{id}","parent":null,"t":{SECOND}}}"#),
        );
    }
    println!("{most}");
    assert!(most < 5e-5, "{most}");
}

/// Two worlds that show the same: the one with a path, and the one with keys for each axis.
fn twins(dice: &mut Dice, adds: bool) -> ([World; 2], SceneId, PlacementId) {
    let mut p = || [0; 3].map(|_| part(dice) * 8.0 - 4.0);
    let points: Vec<_> = (0..4).map(|n| (f64::from(n) * 0.9 + 0.2, p())).collect();
    let layer = match adds {
        true => format!("{ADDS},{}", path(&points)),
        false => format!("{COVERS},{}", path(&points)),
    };
    let base = format!("{COVERS},{}", path(&[(0.0, p()), (3.0, p())]));
    let all = [&base[..], &layer[..]];
    let all = if adds { &all[..] } else { &all[1..] };
    let make = || world(these(all), true, "");
    let (one, scene, id) = make();
    let mut other = make().0;
    into(&mut other, "motion.toAxes", id, all.len() - 1).unwrap();
    assert!(per_axis(&other.project, id, all.len() - 1));
    ([one, other], scene, id)
}

/// Whether both still show the same, and how far they went from where they were.
fn same(worlds: &[World; 2], was: &Project, scene: SceneId, id: PlacementId, what: &str) -> f64 {
    let [one, other] = [0, 1].map(|n| places(&worlds[n].project, scene, id));
    assert_eq!(one.len(), other.len(), "{what}");
    for (n, (a, b)) in one.iter().zip(&other).enumerate() {
        let off = length(subtract(*a, *b));
        assert!(off < 3e-4, "{what}: {off} at frame {n}");
    }
    let was = places(was, scene, id);
    let far = one.iter().zip(&was).map(|(a, b)| length(subtract(*a, *b)));
    far.fold(0.0, f64::max)
}

#[test]
fn whatever_is_done_with_a_path_is_done_with_keys_for_each_axis_too() {
    let mut dice = Dice(7);
    for round in 0..12 {
        let adds = round % 3 == 0;
        let ids: Vec<_> = World::new().project.placements.keys().copied().collect();
        let parent = ids[3];
        for (name, args, goes) in [
            ("placement.move", r#""p":[3,1,-2]"#.to_string(), !adds),
            ("placement.rotate", r#""e":[0,65,0]"#.into(), !adds),
            (
                "placement.setParent",
                format!(r#""parent":"{parent}","t":{SECOND}"#),
                false,
            ),
            (
                "placement.setParent",
                format!(r#""parent":null,"t":{SECOND}"#),
                false,
            ),
            ("motion.reverse", String::new(), true),
            ("motion.mirror", String::new(), true),
            ("motion.stretch", r#""rate":0.5"#.into(), true),
            ("motion.shift", format!(r#""by":{}"#, SECOND / 3), true),
        ] {
            let (mut worlds, scene, id) = twins(&mut dice, adds);
            for world in &mut worlds {
                let is = &mut world.project.placements.get_mut(&parent).unwrap().1;
                is.at.q = Value::Fixed(read(LEANS));
                is.at.s = Value::Fixed([1.4; 3]);
            }
            let was = worlds[0].project.clone();
            let start = same(&worlds, &was, scene, id, "before");
            assert!(start < 1e-9);
            let args = match args.is_empty() {
                true => format!(r#"{{"placement":"{id}"}}"#),
                false => format!(r#"{{"placement":"{id}",{args}}}"#),
            };
            let said = worlds.each_mut().map(|world| {
                let before = world.project.clone();
                let said = world.run(name, &args).map_err(|why| (why.code, why.say));
                if said.is_ok() {
                    goes_back(world, &before);
                }
                said.map(|_| ())
            });
            assert_eq!(said[0], said[1], "{name}");
            let what = format!("{round} {name} {args}");
            let went = same(&worlds, &was, scene, id, &what);
            assert!(!goes || went > 1e-3, "{what}: {went} {said:?}");
        }
    }
}

#[test]
fn others_get_it_as_it_is() {
    let mut dice = Dice(9);
    for round in 0..8 {
        let (mut worlds, scene, id) = twins(&mut dice, round % 4 == 3);
        let floor = *worlds[0].project.placements.keys().next().unwrap();
        for place in ["start", "keep"] {
            let seed = dice.id("sd").replace('"', "");
            let args =
                format!(r#"{{"from":"{id}","to":["{floor}"],"place":"{place}","seed":"{seed}"}}"#);
            for world in &mut worlds {
                // Along an axis without keys it stands where it stands.
                let is = &mut world.project.placements.get_mut(&floor).unwrap().1;
                is.at.p = Value::Fixed([0.5, -2.0, 7.0]);
                world.run("motion.paste", &args).unwrap();
            }
            let was = worlds[0].project.clone();
            same(&worlds, &was, scene, floor, &format!("{round} {place}"));
        }
    }
}

#[test]
fn an_axis_without_keys_is_where_it_stands() {
    let keys = |t: f64, v: f64| {
        let t = (t * SECOND as f64) as i64;
        format!(r#"{{"t":{t},"v":{v:?}}}"#)
    };
    let hops = format!(
        r#""position":{{"axes":{{"y":{{"keys":[{},{},{}]}}}}}}"#,
        keys(0.0, 0.5),
        keys(1.0, 3.0),
        keys(2.0, 0.5)
    );
    let (mut world, scene, id) = world(these(&[&format!("{COVERS},{hops}")]), false, "");
    let at = |world: &World, t: f64| place(&world.project, id, (t * SECOND as f64) as i64);
    let [x, _, z] = *world.project.placements[&id].1.at.p.fixed().unwrap();
    assert_eq!(at(&world, 0.0), [x, 0.5, z]);
    assert_eq!(at(&world, 1.0), [x, 3.0, z]);

    // Moving it takes the other axes along, and all that it does along this one.
    let to = format!(r#"{{"placement":"{id}","p":[{},{},{}]}}"#, x + 2.0, 4.0, z);
    let was = world.project.clone();
    let y = was.placements[&id].1.at.p.fixed().unwrap()[1];
    world.run("placement.move", &to).unwrap();
    assert_eq!(at(&world, 1.0), [x + 2.0, 3.0 + 4.0 - y, z]);
    goes_back(&mut world, &was);
    world.run("history.undo", "{}").unwrap();

    // Being somewhere at a moment writes the axis that is not so yet, and only that.
    let there = |p: [f64; 3], t: i64| format!(r#"{{"placement":"{id}","t":{t},"p":{p:?}}}"#);
    let half = place(&was, id, SECOND / 2);
    let args = there([half[0], 2.75, half[2]], SECOND / 2);
    world.run("motion.setPointAt", &args).unwrap();
    let count = |world: &World| {
        let axes = layers(&world.project, id)[0].going().unwrap().clone();
        axes.all().map(|axis| axis.keys.len())
    };
    assert_eq!(count(&world), [0, 4, 0]);
    assert_eq!(at(&world, 0.5), [x, 2.75, z]);
    // What is there already gets a key all the same, so that it stays.
    let is = place(&world.project, id, SECOND * 3 / 2);
    world
        .run("motion.setPointAt", &there(is, SECOND * 3 / 2))
        .unwrap();
    assert_eq!(count(&world), [0, 5, 0]);
    let args = there([1.5, 1.0, z], SECOND);
    world.run("motion.setPointAt", &args).unwrap();
    assert_eq!(count(&world), [3, 5, 0]);
    assert_eq!(at(&world, 1.0), [1.5, 1.0, z]);

    // Without its last key it stands where that had it.
    for t in [0, 1, 2, 3, 4] {
        let t = t * SECOND / 2;
        let args = format!(r#"{{"of":"{id}","field":"place.y","t":{t}}}"#);
        world.run("motion.deleteKeys", &args).unwrap();
    }
    assert_eq!(count(&world), [3, 0, 0]);
    assert_eq!(at(&world, 1.0), [1.5, 0.5, z]);
    for t in [1, 3, 2] {
        let t = t * SECOND / 2;
        let args = format!(r#"{{"of":"{id}","field":"place.x","t":{t}}}"#);
        world.run("motion.deleteKeys", &args).unwrap();
    }
    assert!(layers(&world.project, id)[0].position.is_none());
    assert_eq!(at(&world, 1.0), [1.5, 0.5, z]);

    // What nothing moved before is moved by its first key, and by nothing without its last one.
    let floor = *world.project.placements.keys().next().unwrap();
    let was = world.project.clone();
    let args = format!(r#"{{"of":"{floor}","field":"place.y","t":{SECOND}"#);
    let key = format!(
        r#"{args},"v":1.5,"layer":"{}","take":"tk_01kdvdna01e008000000000009"}}"#,
        layer_id(9)
    );
    world.run("motion.setValueKey", &key).unwrap();
    let [x, _, z] = *was.placements[&floor].1.at.p.fixed().unwrap();
    assert_eq!(place(&world.project, floor, 0), [x, 1.5, z]);
    let args = format!("{args}}}");
    world.run("motion.deleteKeys", &args).unwrap();
    assert!(!world.project.motions.contains_key(&(scene, floor)));
    let is = world.project.placements[&floor].1.at.p.fixed();
    assert_eq!(is, Some(&[x, 1.5, z]));
}

#[test]
fn a_path_says_it_before_any_axis_does() {
    let (mut world, _, id) = world(these(&[&format!("{COVERS},{}", path(&THROWN))]), false, "");
    let was = world.project.to_files();
    let key = format!(r#"{{"of":"{id}","field":"place.y","t":0,"v":2}}"#);
    let why = world.run("motion.setValueKey", &key).unwrap_err();
    assert_eq!(why.code, Code::BadValue);
    assert!(why.fix.unwrap().contains("motion.toAxes"));
    let args = format!(r#"{{"placement":"{id}"}}"#);
    let why = world.run("motion.toAxes", &args.replace(&id.to_string(), "pl_what"));
    assert!(why.is_err());
    assert!(world.project.to_files() == was);
    // It is a path already, so there is nothing to do.
    world.run("motion.toPath", &args).unwrap();
    assert!(world.project.to_files() == was);
    world.run("motion.toAxes", &args).unwrap();
    let now = world.project.to_files();
    world.run("motion.toAxes", &args).unwrap();
    assert!(world.project.to_files() == now);
    world.run("motion.setValueKey", &key).unwrap();
}

/// It looks where its path goes, and its time runs so that it is seen days after that path.
#[test]
fn what_is_seen_long_after_its_path_does_not_take_as_long() {
    let along = r#""facing":{"along":{}}"#;
    let layer = format!("{COVERS},{},{along}", path(&THROWN));
    let (mut world, scene, id) = world(these(&[&layer]), false, "");
    let far = 9_007_199_254_740_993_i64;
    let clock = format!(r#"{{"placement":"{id}","shift":{far},"rate":[-1,1]}}"#);
    world.run("clock.set", &clock).unwrap();
    let was = world.project.clone();
    let args = format!(r#"{{"placement":"{id}"}}"#);
    world.run("motion.toAxes", &args).unwrap();
    for t in [0, SECOND, 2 * SECOND] {
        let of = |project| Kept::default().frame_at(project, id, Time::from_flicks(t));
        let [is, before] = [&world.project, &was].map(|project| of(project).unwrap());
        assert!(length(subtract(is.p, before.p)) < 1e-6);
        for (a, b) in is.turn.into_iter().zip(before.turn) {
            assert!(length(subtract(a, b)) < 1e-4, "{is:?} {before:?}");
        }
    }

    // It goes on for days itself, and says so at once.
    world.run("history.undo", "{}").unwrap();
    let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
    let path = motion.takes[0].layers[0].position.as_mut().unwrap();
    let points = &mut path.path.as_mut().unwrap().points;
    points.last_mut().unwrap().t = Some(Time::from_flicks(far));
    let why = world.run("motion.toAxes", &args).unwrap_err();
    assert!(why.say.contains("too long"), "{why:?}");
}

/// Something that has keys for its height alone goes to a place from where it was, as it would on
/// a path, and is back again when more is said of it later.
#[test]
fn an_axis_without_keys_stays_where_it_was_before() {
    let key = |t: f64, v: f64| format!(r#"{{"t":{},"v":{v:?}}}"#, (t * SECOND as f64) as i64);
    let hops = [key(1.0, 0.5), key(2.0, 3.0), key(3.0, 0.5)].join(",");
    let hops = format!(r#""position":{{"axes":{{"y":{{"keys":[{hops}]}}}}}}"#);
    for (to, moments) in [
        // After all of them, between two, and before.
        (4.0, vec![3.0, 4.0]),
        (2.5, vec![2.0, 2.5, 3.0]),
        (0.5, vec![0.0, 0.5, 1.0]),
        // Where the scene begins there is nothing before.
        (0.0, vec![0.0, 1.0]),
        // A key is there already.
        (2.0, vec![1.0, 2.0, 3.0]),
    ] {
        let (mut world, _, id) = world(these(&[&format!("{COVERS},{hops}")]), false, "");
        let was = world.project.clone();
        let t = (to * SECOND as f64) as i64;
        let [x, y, z] = place(&was, id, t);
        let args = format!(
            r#"{{"placement":"{id}","t":{t},"p":[{},{y},{z}]}}"#,
            x + 3.0
        );
        world.run("motion.setPointAt", &args).unwrap();
        let axes = layers(&world.project, id)[0].going().unwrap().clone();
        let seconds = axes
            .x
            .keys
            .iter()
            .map(|key| key.t.flicks() as f64 / SECOND as f64);
        assert_eq!(seconds.collect::<Vec<_>>(), moments);
        assert_eq!([axes.y.keys.len(), axes.z.keys.len()], [3, 0]);
        let [from, until] = [moments[0], moments[moments.len() - 1]];
        for n in 0..=60 {
            let t = f64::from(n) / 10.0;
            let at = |project| place(project, id, (t * SECOND as f64) as i64);
            let (before, now) = (at(&was), at(&world.project));
            assert_eq!(now[1..], before[1..]);
            assert!(
                now[0] >= x - 1e-9 && now[0] <= x + 3.0 + 1e-9,
                "{t} {now:?}"
            );
            if (t <= from && from < to) || (t >= until && until > to) {
                assert_eq!(now[0], x, "{t}, when it is there at {to}");
            }
        }
        assert_eq!(place(&world.project, id, t), [x + 3.0, y, z]);
        goes_back(&mut world, &was);
    }
}
