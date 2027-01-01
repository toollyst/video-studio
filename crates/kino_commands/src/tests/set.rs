use std::collections::BTreeSet;
use std::fmt::Write;

use kino_document::{
    Field, Files, FilmId, Given, Is, Json, Place, PlacementId, Project, SceneId, SeedId, Value,
    version_of,
};
use kino_evaluate::by_hand;
use kino_math::Time;

use crate::tests::World;
use crate::tests::random::{Dice, some_command};
use crate::*;

const SEED: &str = "sd_01kdvdna01e008000000000001";
const OTHER_SEED: &str = "sd_01kdvdna02e008000000000001";

fn film_of(world: &World) -> FilmId {
    *world.project.films.keys().next().unwrap()
}

fn format(world: &mut World, film: FilmId, what: &str) -> Result<Vec<Place>, Refusal> {
    world.run("film.setFormat", &format!(r#"{{"film":"{film}",{what}}}"#))
}

#[test]
fn another_frame_rate_and_back_changes_no_byte_and_no_moment() {
    let mut dice = Dice(21);
    let mut with_shots = 0;
    for _ in 0..1000 {
        let mut world = World::new();
        for _ in 0..12 {
            let some = some_command(&world.project, &mut dice);
            let _ = some.map(|(name, args)| world.run(name, &args));
        }
        let films: Vec<FilmId> = world.project.films.keys().copied().collect();
        for film in &films {
            format(&mut world, *film, r#""size":[1920,1080],"fps":[24,1]"#).unwrap();
        }
        let before = world.project.to_files();
        with_shots += usize::from(!world.project.shots.is_empty());
        for (film, there) in films
            .iter()
            .flat_map(|film| [(film, "30,1"), (film, "30000,1001")])
        {
            for fps in [there, "24,1"] {
                format(&mut world, *film, &format!(r#""fps":[{fps}]"#)).unwrap();
            }
            assert!(world.project.to_files() == before);
        }
        // Moments and lengths stand in other files, and these stay as they are.
        for what in [
            r#""fps":[25,1]"#,
            r#""size":[640,480]"#,
            r#""aspect":[239,100]"#,
        ] {
            format(&mut world, films[0], what).unwrap();
            let after = world.project.to_files();
            let changed = after
                .iter()
                .filter(|(path, bytes)| before.get(*path) != Some(*bytes));
            let changed: Vec<&String> = changed.map(|(path, _)| path).collect();
            assert_eq!(
                changed,
                [&format!("films/{}/film.json", films[0])],
                "{what}"
            );
            world.run("history.undo", "{}").unwrap();
        }
        assert!(world.project.to_files() == before);
    }
    assert!(with_shots > 900, "{with_shots}");
}

#[test]
fn a_ratio_gives_the_same_size_wherever_one_comes_from() {
    let table = [
        ("143,100", [1544, 1080]),
        ("16,9", [1920, 1080]),
        ("22000,10000", [1920, 872]),
        ("37,20", [1920, 1038]),
        ("239,100", [1920, 804]),
        ("4,3", [1440, 1080]),
        ("1,1", [1080, 1080]),
        ("9,16", [1080, 1920]),
    ];
    let mut world = World::new();
    let film = film_of(&world);
    for (from, _) in table {
        for (to, size) in table {
            for ratio in [from, to] {
                format(&mut world, film, &format!(r#""aspect":[{ratio}]"#)).unwrap();
            }
            assert_eq!(world.project.films[&film].size, size, "{from} {to}");
        }
    }
    // Back again it is the project that it was, and every side is even.
    for wide in [1280, 1920, 3840] {
        let usual = format!(r#""size":[{wide},{}],"aspect":[16,9]"#, wide * 9 / 16);
        format(&mut world, film, &usual).unwrap();
        let before = world.project.to_files();
        for (ratio, _) in table {
            format(&mut world, film, &format!(r#""aspect":[{ratio}]"#)).unwrap();
            let [w, h] = world.project.films[&film].size;
            let (a, b) = ratio.split_once(',').unwrap();
            let [a, b] = [a, b].map(|x| x.parse::<f64>().unwrap());
            assert!(w % 2 == 0 && h % 2 == 0, "{wide} {ratio}");
            // The nearest even number to where the other side would end.
            let off = [
                f64::from(w) * b / a - f64::from(h),
                f64::from(h) * a / b - f64::from(w),
            ];
            assert!(
                off[0].abs() <= 1.0 || off[1].abs() <= 1.0,
                "{wide} {ratio}: {w} {h}"
            );
            assert!(
                w.max(h) == wide || w.min(h) == wide * 9 / 16,
                "{wide} {ratio}: {w} {h}"
            );
            format(&mut world, film, r#""aspect":[16,9]"#).unwrap();
            assert!(world.project.to_files() == before, "{wide} {ratio}");
        }
    }
    for (what, size) in [
        (r#""size":[3840,2160],"aspect":[239,100]"#, [3840, 1606]),
        (r#""size":[101,57]"#, [101, 57]),
        (r#""size":[1,1],"aspect":[4294967295,1]"#, [2, 2]),
    ] {
        format(&mut world, film, what).unwrap();
        assert_eq!(world.project.films[&film].size, size);
    }
    let before = world.project.to_files();
    for (what, code) in [
        (r#""aspect":[0,1]"#, Code::BadValue),
        (r#""size":[0,1]"#, Code::BadValue),
        (r#""fps":[24,0]"#, Code::BadValue),
        (r#""size":[1,4294967295],"aspect":[16,9]"#, Code::OutOfRange),
        (r#""size":[9,9],"fps":[1.5,1]"#, Code::BadValue),
    ] {
        let refused = format(&mut world, film, what).unwrap_err();
        assert_eq!(refused.code, code, "{what}");
        assert!(world.project.to_files() == before, "{what}");
    }
}

fn entity(n: usize) -> String {
    format!("en_{n:026}")
}
fn placement(n: usize) -> String {
    format!("pl_{n:026}")
}

/// 300 boxes of 40 kinds: 20 move, 10 go along with another one, and two say something about
/// others that only a newer version understands.
fn many() -> String {
    let (mut entities, mut placements, mut motions) = (String::new(), String::new(), String::new());
    for n in 0..40 {
        let id = entity(n);
        let _ = write!(
            entities,
            r#"{{"id":"{id}","name":"Box {n}","order":"a{n:03}V","kind":"shape","category":"prop","body":{{"shape":"box","newer":1.0}}}},"#
        );
    }
    for n in 0..300 {
        let (id, of) = (placement(n), entity(n % 40));
        let more = match n {
            0..10 => format!(r#","parent":{{"placement":"{}"}}"#, placement(n + 50)),
            10 => format!(r#","near":"{}""#, placement(77)),
            11 => format!(r#","near":[{{"id":"{}"}}]"#, placement(78)),
            _ => String::new(),
        };
        let _ = write!(
            placements,
            r#"{{"id":"{id}","entity":"{of}","order":"a{n:03}V","at":{{"p":[{n},0,0]}}{more}}},"#
        );
    }
    for n in 0..20 {
        let ids = |kind: &str, i: usize| format!("{kind}_{:026}", n * 100 + i);
        let point = |i| {
            format!(
                r#"{{"id":"{}","p":[{i},0,0],"t":{}}}"#,
                ids("pt", i),
                i * 1_000_000
            )
        };
        let points: Vec<String> = (0..10).map(point).collect();
        let (of, take, layer) = (placement(n + 100), ids("tk", 0), ids("ly", 0));
        let _ = write!(
            motions,
            r#"{{"placement":"{of}","active":"{take}","takes":[{{"id":"{take}","range":[0,9000],"layers":[{{"id":"{layer}","position":{{"path":{{"points":[{}]}}}}}}]}}]}},"#,
            points.join(",")
        );
    }
    format!(
        r#"{{"format":"set/2","name":"Many","entities":[{}],"placements":[{}],"motions":[{}]}}"#,
        entities.trim_end_matches(','),
        placements.trim_end_matches(','),
        motions.trim_end_matches(',')
    )
}

fn put(world: &mut World, scene: SceneId, set: &str, more: &str) -> Result<Vec<Place>, Refusal> {
    let args = format!(r#"{{"scene":"{scene}","set":{set}{more}}}"#);
    world.run("scene.applySet", &args)
}

fn with(seed: &str) -> String {
    format!(r#","seed":"{seed}""#)
}

/// Everything in the project that a record calls its own id.
fn own_ids(project: &Project) -> Vec<String> {
    let mut all: Vec<String> = project.entities.keys().map(ToString::to_string).collect();
    all.extend(project.placements.keys().map(ToString::to_string));
    for take in project.motions.values().flat_map(|motion| &motion.takes) {
        all.push(take.id.to_string());
        for layer in &take.layers {
            all.push(layer.id.to_string());
            let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
            all.extend(
                path.unwrap()
                    .points
                    .iter()
                    .map(|point| point.id.to_string()),
            );
        }
    }
    all
}

#[test]
fn a_set_can_come_twice_and_is_taken_back_at_once() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let set = many();
    let count = |world: &World| (world.project.placements.len(), world.project.entities.len());
    let (placed, entities) = count(&world);
    let mut states = vec![world.project.to_files()];
    for seed in [SEED, OTHER_SEED] {
        put(&mut world, scene, &set, &with(seed)).unwrap();
        states.push(world.project.to_files());
    }
    assert_eq!(count(&world), (placed + 600, entities + 80));
    let ids = own_ids(&world.project);
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
    assert_eq!(world.project.loose(&world.project.pointing()), []);

    // Nobody points at an old id any more, not even in what this version does not know.
    let all: String = states[2]
        .values()
        .map(|bytes| str::from_utf8(bytes).unwrap())
        .collect();
    assert!(!all.contains("_0000000000"), "an old id is left");
    let near = world.project.placements.values().filter_map(|(_, one)| {
        let near = one.unknown.get("near")?;
        let (text, inside) = match &near.is {
            Is::List(all) => (all[0].get("id").unwrap(), 78.0),
            _ => (near, 77.0),
        };
        let to = PlacementId::parse(text.is.text().unwrap()).unwrap();
        let p = *world.project.placements[&to].1.at.p.fixed().unwrap();
        assert_eq!(p, [inside, 0.0, 0.0]);
        Some(to)
    });
    assert_eq!(near.collect::<BTreeSet<_>>().len(), 4);
    // In the order of the set, after what was there.
    let mut row: Vec<_> = world
        .project
        .placements
        .values()
        .map(|(_, one)| one)
        .collect();
    row.sort_by_key(|one| (&one.order, one.id));
    let xs = row[placed..]
        .iter()
        .map(|one| one.at.p.fixed().unwrap()[0] as usize);
    assert!(xs.eq((0..300).chain(0..300)));

    let said = put(&mut world, scene, &set, &with(SEED)).unwrap_err();
    assert!(said.say.ends_with("is already used"), "{}", said.say);
    for back in [&states[1], &states[0]] {
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == *back);
    }
    for forth in [&states[1], &states[2]] {
        world.run("history.redo", "{}").unwrap();
        assert!(world.project.to_files() == *forth);
    }
}

#[test]
fn what_somebody_wears_and_its_programs_come_along() {
    let begin = "a = scene.create {\"name\":\"A\"}\nb = entity.create {\"name\":\"Man\",\"kind\":\"shape\",\"body\":{\"shape\":\"box\"}}\nc = entity.create {\"name\":\"Hat\",\"kind\":\"shape\",\"body\":{\"shape\":\"ball\"}}\nplacement.drop {\"scene\":\"$a\",\"entity\":\"$b\"}\n";
    let world_of = |text: &str| World {
        project: Project::open(&run_file(&Files::new(), text).unwrap().files)
            .unwrap()
            .0,
        history: History::default(),
    };
    let mut from = world_of(begin);
    let named = |world: &World, name: &str| {
        let mut all = world.project.entities.values();
        all.find(|one| one.name == name).unwrap().id
    };
    let (man, hat) = (named(&from, "Man"), named(&from, "Hat"));
    let code = "cd_00000000000000000000000001";
    for (of, path, to) in [
        (
            man.to_string(),
            "wearing",
            format!(r#"[{{"slot":"head","entity":"{hat}"}}]"#),
        ),
        (
            man.to_string(),
            "code",
            format!(r#"[{{"id":"{code}","slot":"main"}}]"#),
        ),
        (code.into(), "text", "\"// 색\\r\\nfn a() {}\"".into()),
        (
            man.to_string(),
            "source",
            r#"{"by":"Me","from":"Lib#en_1","made":"human"}"#.into(),
        ),
    ] {
        let args = format!(r#"{{"of":"{of}","path":["{path}"],"to":{to}}}"#);
        from.run("value.set", &args).unwrap();
    }
    let scene = *from.project.scenes.keys().next().unwrap();
    let set = set_of(&from.project, scene).unwrap();
    let mut world = world_of("scene.create {\"name\":\"A\"}\n");
    let scene = *world.project.scenes.keys().next().unwrap();
    for seed in [SEED, OTHER_SEED] {
        put(&mut world, scene, &set.text, &with(seed)).unwrap();
    }
    assert_eq!(
        (world.project.entities.len(), world.project.codes.len()),
        (4, 2)
    );
    assert_eq!(world.project.loose(&world.project.pointing()), []);
    let men = world
        .project
        .entities
        .values()
        .filter(|one| one.name == "Man");
    for one in men {
        let hat = &world.project.entities[&one.wearing[0].entity];
        assert_eq!(hat.name, "Hat");
        let text = &world.project.codes[&(one.id, one.code[0].id)];
        assert!(text == "// 색\r\nfn a() {}" && one.code[0].id.to_string() != code);
        assert_eq!(one.source.from, "Lib#en_1");
    }
    let after = world.project.to_files();
    assert!(Project::open(&after).unwrap().1.is_empty());
}

/// A camera that goes along with a ball, and a color behind it.
const SMALL: &str = r#"{"format":"set/1","name":"Small","sky":{"kind":"color","color":{"space":"srgb","v":[1,0,0]}},"camera":"pl_00000000000000000000000002","entities":[{"id":"en_00000000000000000000000001","name":"Ball","order":"a0","kind":"shape","category":"prop","body":{"shape":"ball"}},{"id":"en_00000000000000000000000002","name":"Eye","order":"a1","kind":"camera","category":"camera","body":{"lens":85}}],"placements":[{"id":"pl_00000000000000000000000001","entity":"en_00000000000000000000000001","order":"a0"},{"id":"pl_00000000000000000000000002","entity":"en_00000000000000000000000002","order":"a1","at":{"p":[1,2,3]}}],"motions":[{"placement":"pl_00000000000000000000000001","takes":[]}]}"#;

#[test]
fn the_camera_that_is_there_goes_to_where_the_set_has_its_own() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let ids: Vec<PlacementId> = world.project.placements.keys().copied().collect();
    let camera = ids[3];
    // What only the one that is there had is gone with its place.
    world.project.placements.get_mut(&camera).unwrap().1.release = Some(1);
    // The same camera in a second scene.
    let there = Dice(3).id("pl");
    let entity = world.project.placements[&camera].1.entity;
    let (other, place) = (Dice(1).id("sc"), Dice(2).id("lo"));
    let args = format!(r#"{{"id":{other},"name":"Other","newLocation":{place}}}"#);
    world.run("scene.create", &args).unwrap();
    let args = format!(r#"{{"id":{there},"scene":{other},"entity":"{entity}"}}"#);
    world.run("placement.drop", &args).unwrap();
    let there = PlacementId::parse(there.trim_matches('"')).unwrap();
    let before = world.project.to_files();
    let cameras = |project: &Project| {
        let here = project.placements.values().filter(|(at, _)| *at == scene);
        here.filter(|(_, one)| project.entities[&one.entity].kind() == "camera")
            .count()
    };
    let lens = |project: &Project, id| match project.entities[&project.placements[&id].1.entity]
        .camera()
    {
        Some((_, body)) => *body.lens.fixed().unwrap(),
        None => 0.0,
    };
    let given = |id: PlacementId| format!(r#"{},"camera":"{id}""#, with(SEED));

    let evening = SMALL.replace(r#""kind":"color""#, r#""kind":"evening""#);
    assert!(evening != SMALL);
    let why = put(&mut world, scene, &evening, &given(camera)).unwrap_err();
    assert_eq!(why.say, r#"there is no sky of the "kind" "evening""#);
    assert!(world.project.to_files() == before);

    put(&mut world, scene, SMALL, &given(camera)).unwrap();
    let now = &world.project;
    assert_eq!(
        (cameras(now), lens(now, camera), lens(now, there)),
        (2, 85.0, 35.0)
    );
    let p = Value::Fixed([1.0, 2.0, 3.0]);
    assert_eq!(now.placements[&camera].1.at.p, p);
    assert_eq!(now.placements[&camera].1.release, None);
    assert_eq!(now.shots.values().next().unwrap().1.camera, Some(camera));
    assert_eq!(now.scenes[&scene].sky.kind.as_deref(), Some("color"));
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);

    put(&mut world, scene, SMALL, &with(SEED)).unwrap();
    assert_eq!(
        (cameras(&world.project), lens(&world.project, camera)),
        (3, 35.0)
    );
    world.run("history.undo", "{}").unwrap();

    // A set without a camera leaves the one that is there alone, even when it is pinned.
    let none = SMALL.replace(r#""camera":"pl_00000000000000000000000002","#, "");
    world.project.placements.get_mut(&camera).unwrap().1.pinned = true;
    let old = world.project.placements[&camera].clone();
    put(&mut world, scene, &none, &given(camera)).unwrap();
    assert_eq!(world.project.placements[&camera], old);
    world.run("history.undo", "{}").unwrap();

    let moving = r#","t":705600000,"p":[0,0,0],"take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001","point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002""#;
    let args = format!(r#"{{"placement":"{}"{moving}}}"#, ids[4]);
    world.run("motion.setPointAt", &args).unwrap();
    let before = world.project.to_files();
    for (id, why) in [
        (camera, "is pinned or moves"),
        (ids[4], "is pinned or moves"),
        (there, "stands in another scene"),
        (ids[1], "is not a camera"),
        (PlacementId::default(), "there is no placement"),
    ] {
        let said = put(&mut world, scene, SMALL, &given(id)).unwrap_err().say;
        assert!(said.contains(why), "{said}");
        assert!(world.project.to_files() == before);
    }
}

/// Only its lens changes with time, and it goes nowhere.
#[test]
fn a_camera_with_another_lens_later_goes_into_a_set_and_keeps_its_keys() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let camera = *world.project.placements.keys().nth(3).unwrap();
    let new = r#","take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#;
    let args = format!(r#"{{"of":"{camera}","field":"body.lens","t":9,"v":50{new}}}"#);
    world.run("motion.setValueKey", &args).unwrap();
    let before = world.project.to_files();
    let hand = |world: &World| {
        let motion = &world.project.motions[&(scene, camera)];
        let (layer, points) = by_hand(motion).unwrap();
        let fields: Vec<_> = layer.channels.iter().map(|one| one.field.clone()).collect();
        (
            motion.takes[0].range,
            points.len(),
            fields,
            layer.channels[0].clone(),
        )
    };
    let (_, _, _, lens) = hand(&world);
    // One of the set that stands still, and one with a path and keys of its own.
    let row = |field: &str, v: &str| format!(r#"{{"field":"{field}","keys":[{{"t":0,"v":{v}}}]}}"#);
    let (own, sensor) = (row("body.lens", "20"), row("body.sensor", "[36,24]"));
    let path = r#""position":{"path":{"points":[{"id":"pt_00000000000000000000000001","p":[1,2,3],"t":705600000},{"id":"pt_00000000000000000000000002","p":[4,2,3],"t":1411200000}]}}"#;
    let moves = format!(
        r#""motions":[{{"placement":"pl_00000000000000000000000002","takes":[{{"id":"tk_00000000000000000000000001","range":[705600000,1411200000],"layers":[{{"id":"ly_00000000000000000000000001",{path},"channels":[{own},{sensor}]}}]}}]}},"#
    );
    let moving = SMALL.replace(r#""motions":["#, &moves);
    let time = Time::from_flicks;
    for (set, range, points, fields) in [
        (SMALL, [time(9); 2], 0, vec!["body.lens"]),
        (
            &moving,
            [time(0), time(1_411_200_000)],
            2,
            vec!["body.lens", "body.sensor"],
        ),
    ] {
        let given = format!(r#"{},"camera":"{camera}""#, with(SEED));
        put(&mut world, scene, set, &given).unwrap();
        let at = world.project.placements[&camera].1.at.p.clone();
        assert_eq!(at, Value::Fixed([1.0, 2.0, 3.0]));
        let fields = fields.into_iter().map(String::from).collect();
        assert_eq!(hand(&world), (range, points, fields, lens.clone()));
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == before);
    }
}

/// The set shows its second one of three.
#[test]
fn all_takes_of_a_set_come_to_a_camera_that_already_changes() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let camera = *world.project.placements.keys().nth(3).unwrap();
    let new = r#","take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#;
    let args = format!(r#"{{"of":"{camera}","field":"body.lens","t":9,"v":50{new}}}"#);
    world.run("motion.setValueKey", &args).unwrap();
    let own = world.project.motions[&(scene, camera)].clone();
    let take = |n: usize| {
        let id = format!("00000000000000000000000{n:03}");
        let path = format!(r#"[{{"id":"pt_{id}","p":[{n},2,3],"t":0}}]"#);
        let layer = format!(r#"{{"id":"ly_{id}","position":{{"path":{{"points":{path}}}}}}}"#);
        format!(r#"{{"id":"tk_{id}","name":"{n}","range":[0,9],"layers":[{layer}]}}"#)
    };
    let takes = [1, 2, 3].map(take).join(",");
    let moves = format!(
        r#""motions":[{{"placement":"pl_00000000000000000000000002","active":"tk_00000000000000000000000002","takes":[{takes}]}},"#
    );
    let set = SMALL.replace(r#""motions":["#, &moves);
    let given = format!(r#"{},"camera":"{camera}""#, with(SEED));
    put(&mut world, scene, &set, &given).unwrap();
    let new = &world.project.motions[&(scene, camera)];
    let all = new.takes.iter().map(|take| {
        let path = take.layers[0].position.as_ref().unwrap().path.as_ref();
        (take.name.clone(), path.unwrap().points[0].p[0])
    });
    let all: Vec<_> = all.collect();
    // What it had goes on in its own one, together with what the set shows.
    let name = own.takes[0].name.clone();
    assert_eq!(all, [(name, 2.0), ("1".into(), 1.0), ("3".into(), 3.0)]);
    assert_eq!((new.active, new.takes[0].id), (own.active, own.takes[0].id));
    let ids: BTreeSet<_> = new.takes.iter().map(|take| take.id).collect();
    assert_eq!((ids.len(), world.project.broken().len()), (3, 0));
}

#[test]
fn a_set_of_a_version_before_is_the_same_one() {
    let is = version_of("set");
    let all = [is - 2, is - 1, is].map(|number| {
        let mut world = World::new();
        let scene = *world.project.scenes.keys().next().unwrap();
        let mut set = SMALL.replace("set/1", &format!("set/{number}"));
        if number >= 25 {
            // An entity is empty by itself today, and what it was is a part of it.
            for (kind, category, body, more) in [
                ("shape", "prop", r#"{"shape":"ball"}"#, ""),
                (
                    "camera",
                    "camera",
                    r#"{"lens":85}"#,
                    r#""forward":[0,0,-1],"#,
                ),
            ] {
                let was = format!(r#""kind":"{kind}","category":"{category}","body":{body}"#);
                let parts = format!(r#""parts":{{"main":{{"kind":"{kind}","body":{body}}}}}"#);
                assert!(set.contains(&was));
                set = set.replace(&was, &format!(r#""category":"{category}",{more}{parts}"#));
            }
        }
        put(&mut world, scene, &set, &with(SEED)).unwrap();
        world.project.to_files()
    });
    assert!(all[0] == all[2] && all[1] == all[2]);
}

#[test]
fn a_set_that_is_wrong_leaves_nothing_behind() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let before = world.project.to_files();
    // What it says when the first is the second instead.
    let wrong = r#"
set/1 | set/99 | a newer version made this set
set/1 | project/1 | this is not a set
pl_#2 | pl_#1 | pl_#1 is in the set twice
"entity":"en_#1" | "entity":"en_#9" | in the set, pl_#1 needs en_#9
"placement":"pl_#1" | "placement":"pl_#9" | the set moves pl_#9, which is not in it
"camera":"pl_#2" | "camera":"pl_#9" | the camera pl_#9 is not in the set
"lens":85 | "lens":"long" | "lens" should be a number
[1,2,3] | [1,2] | "p" should be a list of 3
"sky":{ | "sky":5,"was":{ | "sky" should be a group
"placements":[ | "placed":[ | "placements" is missing"#
        .replace('#', &"0".repeat(25));
    for line in wrong.trim().lines() {
        let [from, to, why] = line.split(" | ").collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let set = SMALL.replace(from, to);
        assert_ne!(set, SMALL);
        let said = put(&mut world, scene, &set, &with(SEED)).unwrap_err().say;
        assert!(said.contains(why), "{said}, not {why}");
        assert!(world.project.to_files() == before, "{why}");
    }
    let none = put(&mut world, SceneId::default(), SMALL, &with(SEED)).unwrap_err();
    assert_eq!(none.code, Code::UnknownId);
}

#[test]
fn a_scene_becomes_the_same_set_every_time() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    put(&mut world, scene, &many(), &with(SEED)).unwrap();
    let set = set_of(&world.project, scene).unwrap();
    assert_eq!((set.placed, set.entities, set.left_out), (305, 45, 0));
    assert_eq!(set_of(&world.project, scene).unwrap(), set);
    let json = Json::read(&set.text, 1).unwrap();
    assert_eq!(json.get("format").unwrap().is.text(), Some("set/31"));
    assert!(json.get("sky").is_none());
    let first = world.project.shots.values().next().unwrap().1.camera;
    let camera = json.get("camera").unwrap().is.text();
    assert_eq!(camera.map(String::from), first.map(|id| id.to_string()));

    // What it points at has to be there.
    let id = *world.project.placements.keys().nth(1).unwrap();
    let entity = world.project.placements[&id].1.entity;
    world.project.entities.remove(&entity);
    let said = set_of(&world.project, scene).unwrap_err();
    assert_eq!(said, format!("{id} needs {entity}, which is not there"));
}

const SPACE: &str = include_str!("../../../../defaults/projects/3d.txt");
const FLAT: &str = include_str!("../../../../defaults/projects/flat.txt");

fn new(commands: &str, with: &str) -> Result<Files, Refusal> {
    new_project(
        "\"새\" 1",
        SEED,
        commands,
        &format!("{{{with}}}"),
        Given::default(),
    )
}

#[test]
fn a_new_project_can_be_filmed_at_once() {
    let color = |v: &str| format!(r#"{{"kind":"color","color":{{"space":"srgb","v":[{v}]}}}}"#);
    let blue = r#""color":[0.2,0.4,1]"#;
    let day = r#"{"kind":"day"}"#.to_string();
    for (what, kinds, sky) in [
        ((SPACE, ""), "shape light camera", day),
        ((FLAT, blue), "camera", color("0.2,0.4,1")),
        ((FLAT, ""), "camera", color("0,0,0")),
    ] {
        let files = new(what.0, what.1).unwrap();
        assert!(new(what.0, what.1).unwrap() == files);
        let (project, notices) = Project::open(&files).unwrap();
        assert!(notices.is_empty() && project.loose(&project.pointing()).is_empty());
        assert_eq!(project.settings.name, "\"새\" 1");
        let mut entities: Vec<_> = project.entities.values().collect();
        entities.sort_by_key(|entity| &entity.order);
        let is: Vec<&str> = entities.iter().map(|entity| entity.kind()).collect();
        assert_eq!(
            (is.join(" "), is.len()),
            (kinds.into(), project.placements.len())
        );
        let scene = project.scenes.values().next().unwrap();
        assert_eq!(scene.sky.write(), Json::read(&sky, 1).unwrap());
        let film = project.films.values().next().unwrap();
        assert_eq!((film.size, film.fps), ([1920, 1080], [24, 1]));
        let (_, shot) = project.shots.values().next().unwrap();
        assert_eq!(
            (shot.number.as_str(), shot.length.flicks()),
            ("001-0010", 7_056_000_000)
        );
        let camera = &project.placements[&shot.camera.unwrap()].1;
        assert_eq!(project.entities[&camera.entity].name, "Camera A");
        assert_eq!((project.shots.len(), shot.scene), (1, Some(scene.id)));
    }
    for (commands, more, code) in [
        ("film.creat {}", "", Code::BadValue),
        (SPACE, r#""color":[0,0,0]"#, Code::BadValue),
        (FLAT, r#""color":[0,0]"#, Code::BadValue),
        (FLAT, r#""color":[0,0,1.5]"#, Code::OutOfRange),
        (FLAT, r#""colour":[0,0,1]"#, Code::BadValue),
    ] {
        assert_eq!(new(commands, more).unwrap_err().code, code, "{more}");
    }
    let said = new("with a 1\nwith a 2", "").unwrap_err().say;
    assert_eq!(said, "line 2: \"a\" is already the name of something");
    assert_eq!(SeedId::parse(SEED).unwrap().nth(0, "sd"), SEED);
}

#[test]
fn a_project_needs_no_film_a_film_no_shot_and_a_shot_no_camera() {
    let lines = [
        r#"set = scene.create {"name":"S","sky":{"kind":"day"}}"#,
        r#"film = film.create {"name":"F"}"#,
        r#"film.setFormat {"film":"$film","fps":[60,1],"aspect":[1,1]}"#,
        r#"shot.add {"film":"$film","scene":"$set","length":705600000}"#,
    ];
    for count in 0..=lines.len() {
        let files = run_file(&Files::new(), &lines[..count].join("\n"))
            .unwrap()
            .files;
        let (project, notices) = Project::open(&files).unwrap();
        assert!(notices.is_empty() && project.loose(&project.pointing()).is_empty());
        assert!(project.to_files() == files);
    }
}
