//! What a camera does from a moment on: it goes on until something else comes, and a stand is
//! where the camera is then.

use std::path::Path;

use kino_document::{Field, Files, PlacementId, Project, RigPart};
use kino_evaluate::Kept;
use kino_math::{FLICKS_PER_SECOND, Time, atan2, cross, dot, length, subtract, unit};

use crate::envelope::Envelope;
use crate::rig_tests::{near, world};
use crate::tests::World;
use crate::value_tests::{line, read_all, world as open};

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;
const HALF: i64 = SECOND / 2;

impl World {
    /// Where something is at a frame.
    fn place(&self, id: PlacementId, frame: i64) -> [f64; 3] {
        let time = Time::from_flicks(frame * FRAME);
        let is = Kept::default().whereabouts(&self.project, id, time);
        is.unwrap().p
    }

    /// Whether the camera looks right at it.
    fn sees(&self, target: PlacementId, frame: i64) -> bool {
        let [eye, facing] = self.eye(frame * FRAME);
        let way = unit(subtract(self.place(target, frame), eye)).unwrap();
        length(subtract(way, facing)) < 1e-9
    }

    /// From this frame on the head looks at it.
    fn look(&mut self, frame: i64, target: PlacementId, more: &str) {
        let t = frame * FRAME;
        let args = format!(r#""level":"head","t":{t},"target":"{target}"{more}"#);
        self.film("camera.addSpan", &args);
    }

    fn path(&mut self, id: PlacementId, n: usize, t: i64, p: [f64; 3]) {
        let new = ["take", "layer", "point", "start"]
            .into_iter()
            .zip(["tk", "ly", "pt", "pt"])
            .zip(1..)
            .map(|((name, kind), i)| format!(r#","{name}":"{kind}_{:026}""#, n * 10 + i));
        let new: String = new.collect();
        let args = format!(r#"{{"placement":"{id}","t":{t},"p":{p:?}{new}}}"#);
        self.run("motion.setPointAt", &args).unwrap();
    }
}

/// From when until when each is so, and how long it comes in, as a file says it.
fn ranges(parts: &[RigPart]) -> Vec<String> {
    let all = parts.iter();
    let all = all.map(|part| {
        format!(
            "{} {}",
            line(&part.range.write()),
            line(&part.blend.write())
        )
    });
    all.collect()
}

fn from_on(t: i64, blend: i64) -> String {
    format!("[{t},null] {blend}")
}

/// The project that the page opens with, and its first camera, which goes from the left to the
/// right for seven seconds. Its first shot begins after one of them.
fn example() -> (World, PlacementId) {
    let mut files = Files::new();
    let root = "../../packages/editor/src/example/project";
    read_all(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(root),
        "",
        &mut files,
    );
    let world = open(&files);
    let shot = world.project.shots.values().next().unwrap();
    let camera = shot.1.camera.unwrap();
    (world, camera)
}

#[test]
fn what_begins_here_goes_on_however_long_the_scene_gets() {
    let mut world = World::new();
    let [moving, ball] = [1, 2].map(|n| world.number(n));
    world.look(24, moving, &format!(r#","blend":{HALF}"#));
    for frame in 36..240 {
        assert!(world.sees(moving, frame), "{frame}");
    }
    assert_eq!(ranges(&world.rig().head), [from_on(SECOND, HALF)]);
    // What moves goes on for longer, and so does the shot.
    world.path(moving, 7, 6 * SECOND, [-4.0, 0.7, 8.0]);
    let shot = *world.project.shots.keys().next().unwrap();
    let longer = format!(
        r#"{{"of":"{shot}","path":["length"],"to":{}}}"#,
        60 * SECOND
    );
    world.run("value.set", &longer).unwrap();
    for frame in 36..60 * 24 {
        assert!(world.sees(moving, frame), "{frame}");
    }

    // The next one goes on in its place.
    world.look(120, ball, &format!(r#","blend":{HALF}"#));
    let both = [from_on(SECOND, HALF), from_on(5 * SECOND, HALF)];
    assert_eq!(ranges(&world.rig().head), both);
    assert!((36..=120).all(|frame| world.sees(moving, frame)));
    assert!((132..1440).all(|frame| world.sees(ball, frame)));
    world.run("history.undo", "{}").unwrap();
    // Or the first is there again when that is over.
    world.look(
        120,
        ball,
        &format!(r#","len":{},"blend":{HALF}"#, 2 * SECOND),
    );
    assert!((132..=168).all(|frame| world.sees(ball, frame)));
    assert!((180..1440).all(|frame| world.sees(moving, frame)));
    // It turns from one to the other without a jump.
    let ways: Vec<_> = (0..240).map(|n| world.eye(n * FRAME)[1]).collect();
    let turns = ways.windows(2).map(|two| {
        let (across, along) = (cross(two[0], two[1]), dot(two[0], two[1]));
        atan2(length(across), along).to_degrees()
    });
    let turns: Vec<f64> = turns.collect();
    for (n, three) in turns.windows(3).enumerate() {
        let beside = f64::max(three[0], three[2]);
        assert!(three[1] < 2.0 * beside + 0.1, "{n}: {three:?}");
    }
}

#[test]
fn a_camera_that_stays_stays_where_it_is_then() {
    let (mut world, camera) = example();
    let begin = world.project.to_files();
    let frame = 72;
    let there = world.place(camera, frame);
    let new = r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;
    let args = format!(
        r#"{{"placement":"{camera}","level":"base","kind":"stay","t":{},"blend":{HALF},{new}}}"#,
        frame * FRAME
    );
    world.run("camera.addSpan", &args).unwrap();
    let motion = world.project.motions.values();
    let mut parts = motion.filter_map(|motion| motion.layers()[0].rig.as_ref());
    let p = parts.next().unwrap().base[0].p.unwrap();
    near(p, [-3.43, 2.6, 16.0], 0.005);
    near(p, there, 1e-6);
    for frame in frame + 12..300 {
        near(world.place(camera, frame), p, 1e-6);
    }
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == begin);

    // One that is always so stays where the shot on screen shows it at a moment of the film.
    let shot = *world.project.shots.keys().next().unwrap();
    let (first, now) = (frame - 24, (frame - 24) * FRAME);
    assert!(length(subtract(world.place(camera, first), there)) > 0.1);
    let text = format!(
        r#"{{"name":"camera.setRig","args":{{"placement":"{camera}","level":"base","kind":"stay","nowT":{now},{new}}},"by":"pe_me","seenShot":"{shot}"}}"#
    );
    let said = Envelope::read(&text).unwrap();
    world.history.run(&mut world.project, said).unwrap();
    for frame in [0, frame, 300] {
        near(world.place(camera, frame), there, 1e-6);
    }
}

/// The camera on a path of seven seconds, two of which are over at frame 48.
fn goes(lines: &str) -> World {
    let path = r#"
motion.setPointAt {"placement":"$wide","t":0,"p":[-5,2.6,16]}
motion.setPointAt {"placement":"$wide","t":4939200000,"p":[-1,2.6,14]}
"#;
    world(&[path, lines].concat())
}

impl World {
    /// Lets it stay, says that the moment on screen is this one, and gives where it was and is.
    fn stays(&mut self, frame: i64) -> [[f64; 3]; 2] {
        let was = self.eye(frame * FRAME)[0];
        let now = frame * FRAME;
        self.film(
            "camera.setRig",
            &format!(r#""level":"base","kind":"stay","now":{now}"#),
        );
        [was, self.eye(frame * FRAME)[0]]
    }

    fn base(&self) -> RigPart {
        self.rig().base[0].clone()
    }
}

#[test]
fn letting_a_camera_stay_does_not_move_it() {
    let arm =
        r#"camera.setRig {"placement":"$wide","level":"arm","values":{"length":3,"raise":40}}"#;
    let into = r#"
placement.rotate {"placement":"$side","q":[0.1,0.5,0,0.8]}
car = placement.drop {"scene":"$set","entity":"$box","p":[2,0.7,16],"s":[2,2,2],"q":[0.1,0.6,0,0.8]}
placement.setParent {"placement":"$wide","parent":"$car"}
"#;
    let half = r#"
layer.add {"placement":"$wide"}
motion.setPointAt {"placement":"$wide","t":0,"p":[3,1,9]}
motion.setPointAt {"placement":"$wide","t":2822400000,"p":[-2,4,8]}
"#;
    for lines in ["", arm, into] {
        let mut world = goes(lines);
        let [was, is] = world.stays(48);
        near(was, is, 1e-5);
        assert_eq!(ranges(&world.rig().base), ["null 0"]);
        near(world.eye(4 * SECOND)[0], is, 1e-9);
    }
    // Half of what a layer says counts, and it says that it stays.
    let mut world = goes(half);
    let layers =
        world.project.motions[&(world.project.placements[&world.wide()].0, world.wide())].layers();
    let top = layers.last().unwrap().id;
    world.film("layer.set", &format!(r#""layer":"{top}","weight":0.5"#));
    let was = world.eye(48 * FRAME)[0];
    let now = 48 * FRAME;
    let stay = format!(r#""level":"base","kind":"stay","into":"{top}","now":{now}"#);
    world.film("camera.setRig", &stay);
    near(world.eye(48 * FRAME)[0], was, 1e-5);
    // Also when the same layer already lets it stand somewhere else.
    let there = |t: i64, more: &str| {
        format!(r#""level":"base","kind":"stay","into":"{top}","t":{t},"blend":0{more}"#)
    };
    world.film("camera.deleteSpan", r#""level":"base","span":0"#);
    world.film("camera.addSpan", &there(SECOND, r#","p":[1,1,1]"#));
    let was = world.eye(now)[0];
    world.film("camera.addSpan", &there(now, ""));
    near(world.eye(now)[0], was, 1e-5);
    // One without a path stays where it stands.
    let mut world = World::new();
    world.stays(48);
    assert_eq!(world.base().p, Some([0.0, 2.2, 14.0]));

    // From its own moment on, when it has one, and not from the one on screen.
    let mut world = goes("");
    world.film("camera.addSpan", &format!(r#""level":"base","t":{SECOND}"#));
    let there = world.eye(SECOND)[0];
    world.stays(48);
    near(world.eye(48 * FRAME)[0], there, 1e-5);
    // What it says is kept, until it does something else in between.
    let p = world.base().p;
    world.stays(96);
    world.film(
        "camera.setRig",
        &format!(r#""level":"base","t":{}"#, 2 * SECOND),
    );
    assert_eq!(world.base().p, p);
    world.film(
        "camera.setRig",
        r#""level":"base","kind":"path","always":true"#,
    );
    let [was, is] = world.stays(96);
    near(was, is, 1e-5);
    assert!(world.base().p != p);
    world.film(
        "camera.setRig",
        r#""level":"base","kind":"stay","p":[1,2,3]"#,
    );
    assert_eq!(world.base().p, Some([1.0, 2.0, 3.0]));
}

#[test]
fn a_part_gets_an_end_and_loses_it() {
    let mut world = World::new();
    let begin = world.project.to_files();
    let set = |world: &mut World, args: String| {
        world.film("camera.setRig", &format!(r#""level":"arm",{args}"#));
        ranges(&world.rig().arm)[0].clone()
    };
    let ends = |from: i64, end: i64| format!("[{from},{end}] 0");
    assert_eq!(
        set(&mut world, format!(r#""t":{SECOND}"#)),
        from_on(SECOND, 0)
    );
    let longer = set(&mut world, format!(r#""t":{HALF}"#));
    assert_eq!(longer, from_on(HALF, 0));
    let ended = set(&mut world, format!(r#""len":{SECOND}"#));
    assert_eq!(ended, ends(HALF, HALF + SECOND));
    let moved = set(&mut world, format!(r#""t":{SECOND}"#));
    assert_eq!(moved, ends(SECOND, 2 * SECOND));
    let open = set(&mut world, format!(r#""t":{SECOND},"always":true"#));
    assert_eq!(open, from_on(SECOND, 0));
    assert_eq!(set(&mut world, r#""always":true"#.into()), "null 0");

    // How long it takes to change over when nobody says it.
    let add = |world: &mut World, t: i64, more: &str| {
        world.film(
            "camera.addSpan",
            &format!(r#""level":"head","t":{t}{more}"#),
        );
        ranges(&world.rig().head)
    };
    add(&mut world, 0, "");
    let all = add(&mut world, SECOND, "");
    assert_eq!(all, [from_on(0, 0), from_on(SECOND, HALF)]);
    let all = add(&mut world, 3 * SECOND, &format!(r#","len":{SECOND}"#));
    assert_eq!(all[2], format!("[{},{}] {HALF}", 3 * SECOND, 4 * SECOND));

    // It is still there after it was written and read, and all of it can be taken back.
    let files = world.project.to_files();
    let (again, remarks) = Project::open(&files).unwrap();
    assert!(remarks.is_empty() && again == world.project && again.to_files() == files);
    world.undo_all();
    assert!(world.project.to_files() == begin);
}

/// What a camera did before anything could go on without an end: a part that is always so, and
/// others that are over at some time. As a file has it.
fn takes([moving, ball]: [String; 2]) -> String {
    format!(
        r#"[{{"id":"tk_00000000000000000000000001","range":[0,2822400000],"layers":[{{"id":"ly_00000000000000000000000001","position":{{"path":{{"points":[{{"id":"pt_00000000000000000000000001","p":[0,2.2,14],"t":0}},{{"id":"pt_00000000000000000000000002","p":[3,2.5,9],"t":2822400000}}]}}}},"rig":{{"base":[{{"range":[1411200000,2116800000],"kind":"stay","blend":352800000,"p":[1,3,10]}}],"arm":[{{"kind":"arm","values":{{"length":2,"raise":30}}}}],"head":[{{"range":[0,1411200000],"kind":"look","at":{{"target":{{"placement":"{moving}"}}}}}},{{"range":[1058400000,2469600000],"kind":"look","blend":352800000,"at":{{"target":{{"placement":"{ball}"}}}}}}],"hand":[{{"kind":"shake","values":{{"size":0.01}},"seed":3}}]}}}}]}}]"#
    )
}

/// Every bit of where a camera is and looks for five seconds.
fn bits(world: &World, camera: PlacementId) -> u64 {
    let mut kept = Kept::default();
    let all = (0..=240).flat_map(|n| {
        let is = kept.whereabouts(&world.project, camera, Time::from_flicks(n * FRAME / 2));
        let is = is.unwrap();
        is.p.into_iter().chain(is.facing)
    });
    all.fold(0, |sum: u64, x| {
        (sum ^ x.to_bits())
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(29)
    })
}

/// The numbers are from the version before.
#[test]
fn what_has_an_end_keeps_it_in_older_projects() {
    let world = World::new();
    let camera = world.wide();
    let takes = |of: &World| takes([1, 2].map(|n| of.number(n).to_string()));
    let (scene, _) = world.project.placements[&camera];
    for number in 3..=5 {
        let mut files = world.project.to_files();
        let path = format!("scenes/{scene}/motion/{camera}.json");
        let text = format!(
            r#"{{"format":"motion/{number}","placement":"{camera}","active":"tk_00000000000000000000000001","takes":{}}}"#,
            takes(&world)
        );
        files.insert(path, text.into_bytes());
        let old = open(&files);
        assert_eq!(
            bits(&old, camera),
            2_115_836_116_276_520_974,
            "motion/{number}"
        );
        let saved = old.project.to_files();
        assert!(bits(&open(&saved), camera) == bits(&old, camera));
        assert_eq!(
            ranges(&old.rig().base),
            ["[1411200000,2116800000] 352800000"]
        );
        assert_eq!(ranges(&old.rig().arm), ["null 0"]);
    }

    let entity = |n: usize, kind: &str, body: &str| {
        format!(
            r#"{{"id":"en_{n:026}","name":"New {n}","order":"a{n}","kind":"{kind}","category":"background","body":{body}}}"#
        )
    };
    let ball = r#"{"shape":"ball","params":{"radius":1}}"#;
    let entities = [
        entity(1, "camera", r#"{"lens":35}"#),
        entity(2, "shape", ball),
    ];
    let placed = |n: usize, of: usize, p: &str| {
        format!(r#"{{"id":"pl_{n:026}","entity":"en_{of:026}","order":"a{n}","at":{{"p":{p}}}}}"#)
    };
    let placed = [
        placed(1, 1, "[0,2.2,14]"),
        placed(2, 2, "[-4,0.7,1]"),
        placed(3, 2, "[3,1,-4]"),
    ];
    let targets = [2, 3].map(|n| format!("pl_{n:026}"));
    let set = format!(
        r#"{{"format":"set/8","name":"Ride","entities":[{}],"placements":[{}],"motions":[{{"placement":"pl_{:026}","takes":{}}}]}}"#,
        entities.join(","),
        placed.join(","),
        1,
        self::takes(targets)
    );
    let mut world = World::new();
    let args =
        format!(r#"{{"scene":"{scene}","set":{set},"seed":"sd_01kdvdna01e008000000000001"}}"#);
    world.run("scene.applySet", &args).unwrap();
    let mut all = world.project.placements.values().map(|(_, one)| one);
    let new = all.find(|one| world.project.entities[&one.entity].name == "New 1");
    assert_eq!(
        bits(&world, new.unwrap().id),
        11_445_501_507_974_202_741,
        "set/8"
    );
}
