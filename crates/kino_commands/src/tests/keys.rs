//! Values that are other ones at other times: making and taking away the keys of one.

use kino_document::{Channel, Own, PlacementId};
use kino_evaluate::{evaluate_scene, said};
use kino_math::Time;

use crate::tests::path::SECOND;
use crate::tests::random::Dice;
use crate::tests::{World, after};

const COLOR: &str = "materials.main.base.base_color";
const RADIUS: &str = "body.params.radius";
const SIZE: &str = "body.params.size";
const NEW: &str =
    r#","take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;
const RED: &str = r#"{"space":"srgb","v":[1,0,0]}"#;

impl World {
    /// Does it with a value `t` flicks after the scene has begun, or gives the code.
    fn key(
        &mut self,
        name: &str,
        of: PlacementId,
        field: &str,
        t: i64,
        more: &str,
    ) -> Result<(), &'static str> {
        let args = format!(r#"{{"of":"{of}","field":"{field}","t":{t}{more}}}"#);
        let did = self.run(&format!("motion.{name}"), &args);
        did.map(|_| ()).map_err(|refusal| refusal.code.as_str())
    }

    fn set(&mut self, of: PlacementId, field: &str, t: i64, v: &str) {
        let more = format!(r#"{NEW},"v":{v}"#);
        let more = if v.is_empty() { NEW } else { &more };
        self.key("setValueKey", of, field, t, more).unwrap();
    }

    fn shape(&mut self, of: PlacementId, field: &str, t: i64, shape: &str) {
        let more = format!(r#","shape":"{shape}""#);
        self.key("setKeyShape", of, field, t, &more).unwrap();
    }

    fn value(&self, of: PlacementId, field: &str, t: i64) -> String {
        let said = said(&self.project, of, field, Time::from_flicks(t), None, true).unwrap();
        let mut out = String::new();
        said.value().1.write_line(&mut out);
        out.trim_end().into()
    }

    fn scene_at(&self, of: PlacementId, t: i64) -> String {
        let scene = self.project.placements[&of].0;
        let is = evaluate_scene(&self.project, scene, None, Time::from_flicks(t));
        let mut shapes: Vec<_> = is.all_shapes().collect();
        // What changes with time comes first.
        shapes.sort_by_key(|(key, _)| key.0);
        format!("{:?} {shapes:?} {:?}", is.moment, is.left_out)
    }

    fn channels(&self, of: PlacementId) -> Vec<Channel> {
        let motion = self
            .project
            .motions
            .get(&(self.project.placements[&of].0, of));
        let layers = motion
            .into_iter()
            .flat_map(|motion| &motion.takes[0].layers);
        layers.flat_map(|layer| layer.channels.clone()).collect()
    }
}

#[test]
fn a_value_begins_to_change_and_stops_again() {
    let mut world = World::new();
    let ball = world.called("Ball");
    let first = world.project.to_files();
    for (field, v) in [(RADIUS, "2.5"), (COLOR, RED), ("at.s", "[3,3,3]")] {
        let was = world.value(ball, field, 0);
        let begin = world.scene_at(ball, SECOND);
        world.set(ball, field, SECOND, "");
        assert_eq!(world.channels(ball)[0].keys.len(), 1);
        assert_eq!(world.scene_at(ball, SECOND), begin);
        for (t, v) in [(3, v), (2, ""), (3, v)] {
            world.set(ball, field, t * SECOND, v);
        }
        assert_eq!(world.channels(ball)[0].keys.len(), 3);
        let range = world.project.motions.values().next_back().unwrap().takes[0].range;
        assert_eq!(range.map(Time::flicks), [SECOND, 3 * SECOND]);
        assert_eq!(world.value(ball, field, 9 * SECOND), v);
        world
            .key("deleteKeys", ball, field, 2 * SECOND, "")
            .unwrap();
        assert_eq!(world.channels(ball)[0].keys.len(), 2);

        let middle = 5 * SECOND / 2;
        let (shown, seen) = (
            world.value(ball, field, middle),
            world.scene_at(ball, middle),
        );
        world
            .key("deleteKeys", ball, field, middle, r#","all":true"#)
            .unwrap();
        assert!(!world.project.motions.keys().any(|(_, id)| *id == ball));
        // What belongs to it alone stays as it was seen.
        let stays = field == "at.s";
        assert_eq!(world.value(ball, field, 0), if stays { shown } else { was });
        assert_eq!(world.scene_at(ball, middle) == seen, stays);
        assert_eq!(world.project.to_files() == first, !stays);
    }
    // The last key takes its own value along, but nothing can stay without any size.
    for (last, stays) in [("[4,4,4]", "[4,4,4]"), ("[0,0,0]", "[4,4,4]")] {
        world.set(ball, "at.s", SECOND, last);
        world.key("deleteKeys", ball, "at.s", SECOND, "").unwrap();
        assert_eq!(world.value(ball, "at.s", 0), stays);
    }
}

#[test]
fn a_key_takes_over_how_the_one_before_goes_on() {
    let mut world = World::new();
    let ball = world.called("Ball");
    world.set(ball, RADIUS, 0, "1");
    world.set(ball, RADIUS, 4 * SECOND, "5");
    world.shape(ball, RADIUS, 0, "line");
    assert_eq!(world.value(ball, RADIUS, SECOND), "2");
    world.set(ball, RADIUS, SECOND, "");
    // It gets handles with which it goes on as before, and the next one does not take them over.
    let number = |world: &World| -> f64 { world.value(ball, RADIUS, 2 * SECOND).parse().unwrap() };
    let before = number(&world);
    world.shape(ball, RADIUS, SECOND, "free");
    assert!(
        world.channels(ball)[0].keys[1].out.is_some() && (number(&world) - before).abs() < 1e-9
    );
    let far = format!(r#","out":{{"t":{SECOND},"v":9}}"#);
    world
        .key("setKeyShape", ball, RADIUS, SECOND, &far)
        .unwrap();
    assert!(number(&world) > 5.0);
    world.set(ball, RADIUS, 2 * SECOND, "3");
    let channel = world.channels(ball).remove(0);
    let shapes: Vec<_> = channel.keys.iter().map(|key| key.shape.as_str()).collect();
    assert_eq!(shapes, ["line", "free", "auto", "auto"]);
}

/// The command, whose value, which one, when in seconds, what else, and the code.
const REFUSED: &str = r#"
setValueKey NOBODY at.s 5 "v":[1,1,1] unknownId
setValueKey BALL at.p 5 "v":[1,1,1] badValue
setValueKey BALL at.q 5 "v":[0,0,0,1] badValue
setValueKey BALL body.params.size 5 "v":[1,1,1] badValue
setValueKey BALL show.mirror 5 "v":true badValue
setValueKey CAMERA show.shadow 5 "v":true badValue
setValueKey CAMERA show.picture 5 "v":true badValue
setValueKey BALL body.params.radius 5 "v":[1] badValue
setValueKey BALL body.params.radius 5 "v":{"keys":[]} badValue
setValueKey BALL body.params.radius 5 "v":1e999 badValue
setValueKey BALL body.params.radius 5 "v":-1 outOfRange
setValueKey BALL body.params.radius 5 "T":0,"v":1 badValue
setValueKey BALL show.picture 5 "v":1 badValue
setValueKey BALL materials.main.base.base_color 5 "v":{"space":"cmyk","v":[0,0,0]} badValue
setValueKey BALL materials.main.base.base_color 5 "v":{"f":"t"} badValue
setValueKey BALL materials.main.base.base_color 5 "v":{"space":"srgb","v":[0,2,0]} outOfRange
setValueKey BALL materials.main.base.specular_roughness 5 "v":1.5 outOfRange
setValueKey CAMERA body.lens 5 "v":0 outOfRange
deleteKeys BALL at.s 0 "all":true unknownId
deleteKeys BALL body.params.radius 5 "all":false unknownId
setKeyShape BALL at.s 0 "shape":"line" unknownId
setKeyShape BALL body.params.radius 0 "shape":"round" badValue
setKeyShape BALL body.params.radius 0 "shape":null badValue
setKeyShape BALL show.picture 0 "shape":"line" badValue
setKeyShape BALL body.params.radius 0 "out":{"t":-1,"v":0} outOfRange
setKeyShape BALL body.params.radius 0 "out":{"t":705600001,"v":0} outOfRange
setKeyShape BALL body.params.radius 0 "out":{"t":1,"v":[0]} badValue
setKeyShape BALL body.params.radius 1 "in":{"t":1,"v":0} outOfRange
setKeyShape BALL body.params.radius 1 "in":{"t":-705600001,"v":0} outOfRange"#;

#[test]
fn what_cannot_be_is_refused_and_changes_nothing() {
    let mut world = World::new();
    let (ball, camera) = (world.called("Ball"), world.called("Camera A"));
    world.set(ball, RADIUS, 0, "1");
    world.set(ball, RADIUS, SECOND, "2");
    world.set(ball, "show.picture", 0, "false");
    let before = world.project.to_files();
    for line in REFUSED.trim().lines() {
        let [name, of, field, t, more, code] = line.split(' ').collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let of = match of {
            "BALL" => ball,
            "CAMERA" => camera,
            _ => PlacementId::new(1, [7; 10]),
        };
        let t = t.parse::<i64>().unwrap() * SECOND;
        let did = world.key(name, of, field, t, &format!(",{more}"));
        assert_eq!(did, Err(code), "{line}");
    }
    let fix = |world: &mut World, more: &str| {
        let args = format!(r#"{{"of":"{ball}","field":"at.p"{more}}}"#);
        world.run("motion.setValueKey", &args).unwrap_err().fix
    };
    let where_ = "motion.setPointAt says where something is at a moment, and place.x, place.y \
                  and place.z are the same for each axis";
    assert_eq!(fix(&mut world, r#","t":0"#).as_deref(), Some(where_));
    assert_eq!(world.project.to_files(), before);

    let pin = format!(r#"{{"of":"{ball}","path":["pinned"],"to":true}}"#);
    world.run("value.set", &pin).unwrap();
    let line = r#","shape":"line""#;
    for (name, t, more) in [
        ("setValueKey", 2, NEW),
        ("deleteKeys", 0, ""),
        ("setKeyShape", 0, line),
    ] {
        assert_eq!(
            world.key(name, ball, RADIUS, t * SECOND, more),
            Err("pinned"),
            "{name}"
        );
    }
    // A formula in the field itself says what it is, and a key could not be seen.
    let mut world = World::new();
    let size = format!(r#"{{"of":"{ball}","path":["at","s"],"to":{{"f":"t"}}}}"#);
    world.run("value.set", &size).unwrap();
    assert_eq!(
        world.key("setValueKey", ball, "at.s", 0, NEW),
        Err("badValue")
    );
}

#[test]
fn nothing_else_makes_a_key() {
    let mut world = World::new();
    let ball = world.called("Ball");
    let entity = world.project.placements[&ball].1.entity;
    // One value has keys, which stay as they are when all of them are said for all time.
    world.set(ball, RADIUS, 0, "1");
    world.set(ball, RADIUS, SECOND, "2");
    let before = (world.channels(ball), world.value(ball, RADIUS, SECOND / 3));
    let mut dice = Dice(5);
    for _ in 0..1000 {
        let x = dice.below(90) as f64 / 100.0 + 0.05;
        let (field, v) = match dice.below(4) {
            0 => ("at.s", format!("[{x},{x},{x}]")),
            1 => ("materials.main.base.specular_roughness", x.to_string()),
            2 => ("show.picture", (x < 0.5).to_string()),
            _ => (RADIUS, x.to_string()),
        };
        let (name, args) = match field {
            "at.s" => (
                "placement.scale",
                format!(r#""placement":"{ball}","s":{v}"#),
            ),
            "show.picture" => (
                "value.set",
                format!(r#""of":"{ball}","path":["show","picture"],"to":{v}"#),
            ),
            RADIUS => {
                let body = format!(r#"{{"params":{{"radius":{v}}}}}"#);
                (
                    "entity.setBody",
                    format!(r#""entity":"{entity}","body":{body}"#),
                )
            }
            _ => {
                let values = format!(r#"{{"specular_roughness":{v}}}"#);
                (
                    "entity.setMaterial",
                    format!(r#""entity":"{entity}","values":{values}"#),
                )
            }
        };
        world.run(name, &format!("{{{args}}}")).unwrap();
        for t in [-SECOND, 0, SECOND / 3, 7 * SECOND] {
            assert!(
                field == RADIUS || world.value(ball, field, t) == v,
                "{name} {args} {t}"
            );
        }
    }
    assert_eq!(
        (world.channels(ball), world.value(ball, RADIUS, SECOND / 3)),
        before
    );
}

#[test]
fn everything_about_keys_can_be_taken_back() {
    let mut world = World::new();
    let all: Vec<_> = world.project.placements.keys().copied().collect();
    let first = world.project.to_files();
    let mut dice = Dice(8);
    let mut done = [0; 3];
    for _ in 0..1000 {
        let of = dice.pick(&all).unwrap();
        let placement = &world.project.placements[&of].1;
        let fields = Own::of(placement, &world.project.entities[&placement.entity]).keyable();
        // Few of them and few moments, so that keys are met again.
        let field = &fields[dice.below(fields.len().min(4))].0;
        let t = dice.below(6) as i64 * SECOND / 2;
        let which = dice.below(3);
        let more = match which {
            0 => {
                let (take, layer) = (dice.id("tk"), dice.id("ly"));
                let v = world.value(of, field, t + SECOND);
                format!(r#","take":{take},"layer":{layer},"v":{v}"#)
            }
            1 => format!(r#","all":{}"#, dice.below(3) == 0),
            _ => format!(
                r#","shape":"{}""#,
                dice.pick(&["auto", "line", "step", "free"]).unwrap()
            ),
        };
        let name = ["setValueKey", "deleteKeys", "setKeyShape"][which];
        done[which] += usize::from(world.key(name, of, field, t, &more).is_ok());
        assert_eq!(world.project.broken().len(), 0, "{name} {field} {more}");
    }
    assert!(done.iter().all(|count| *count > 50), "{done:?}");
    let (last, steps) = (world.project.to_files(), world.steps().0);
    for _ in 0..steps {
        world.run("history.undo", "{}").unwrap();
    }
    assert_eq!(world.project.to_files(), first);
    for _ in 0..steps {
        world.run("history.redo", "{}").unwrap();
    }
    assert_eq!(world.project.to_files(), last);
}

/// The keys are where something stands, and not what it is everywhere.
#[test]
fn the_same_thing_changes_only_in_one_scene() {
    let mut world = World::new();
    let one = world.called("Ball");
    world.project = after(
        r#"other = scene.create {"name":"Other","locationName":"There"}
           placement.drop {"scene":"$other","entity":"$ball","p":[0,1,0]}"#,
    );
    let entity = world.project.placements[&one].1.entity;
    let mut all = world.project.placements.iter();
    let other = all.rfind(|(id, (_, is))| **id != one && is.entity == entity);
    let other = *other.unwrap().0;
    let (own, was) = (world.scene_at(one, SECOND), world.scene_at(other, SECOND));
    world.set(one, COLOR, 0, "");
    world.set(one, COLOR, SECOND, RED);
    assert_ne!(world.scene_at(one, SECOND), own);
    assert_eq!(world.scene_at(other, SECOND), was);
}

/// Its path goes away, and what changes besides that goes on.
#[test]
fn only_a_path_is_cleared() {
    let mut world = World::new();
    let of = world.called("Box");
    let clear = format!(r#"{{"placement":"{of}"}}"#);
    world.set(of, "at.s", 0, "[1,1,1]");
    world.set(of, "at.s", SECOND, "[2,2,2]");
    let keys = world.channels(of);
    world.run("motion.clear", &clear).unwrap();
    assert_eq!(world.channels(of), keys);
    assert_eq!(
        world.scene_at(of, 2 * SECOND),
        world.scene_at(of, 3 * SECOND)
    );
    // What gets its first path now goes along it, as without keys.
    let ids = r#""point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002""#;
    let there = format!(r#"{{"placement":"{of}","t":{SECOND},"p":[5,0,0]{NEW},{ids}}}"#);
    world.run("motion.setPointAt", &there).unwrap();
    let motion = world.project.motions.values().next().unwrap();
    let facing = motion.takes[0].layers[0].facing.as_ref();
    assert!(facing.is_some_and(|facing| facing.along.is_some()));
    assert_eq!(world.channels(of), keys);
    world
        .key("deleteKeys", of, "at.s", 0, r#","all":true"#)
        .unwrap();
    let (at, motion) = world.project.motions.iter().next().unwrap();
    let (at, layer) = (*at, motion.takes[0].layers[0].id);
    let locked = format!(r#"{{"placement":"{of}","layer":"{layer}","locked":true}}"#);
    world.run("layer.set", &locked).unwrap();
    // By its name, and not only by the number of it.
    let said = world.run("motion.clear", &clear).unwrap_err().say;
    assert!(said.contains("of \"Box\" ("), "{said}");
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.motions.contains_key(&at));
    world.run("motion.clear", &clear).unwrap();
    assert_eq!(world.project.motions.len(), 0);
}

/// Only a file that somebody wrote by hand has one.
#[test]
fn a_row_without_keys_hides_no_other() {
    let mut world = World::new();
    let ball = world.called("Ball");
    world.set(ball, RADIUS, 0, "2");
    let empty = Channel {
        field: RADIUS.into(),
        ..Channel::default()
    };
    for motion in world.project.motions.values_mut() {
        motion.takes[0].layers[0].channels.push(empty.clone());
    }
    world.set(ball, RADIUS, SECOND, "4");
    assert_eq!(world.value(ball, RADIUS, 0), "2");
    assert_eq!(world.value(ball, RADIUS, SECOND), "4");
    assert_eq!(world.channels(ball)[0].keys.len(), 2);
}

/// The size of a plane is two numbers and that of a box three. Whatever changes it over time
/// goes on doing that in the other one, and can be written there.
#[test]
fn a_size_over_time_stays_one_in_another_shape() {
    let mut world = World::new();
    let ball = world.called("Ball");
    let entity = world.project.placements[&ball].1.entity;
    let made = |world: &mut World, body: &str| {
        let args = format!(r#"{{"entity":"{entity}","body":{body}}}"#);
        world.run("entity.setBody", &args).unwrap();
    };
    made(&mut world, r#"{"shape":"box"}"#);
    let moments = [0, SECOND / 3, SECOND, 2 * SECOND, 3 * SECOND];
    let sizes = |world: &World| moments.map(|t| world.value(ball, SIZE, t));
    world.set(ball, SIZE, 0, "[1,1,1]");
    world.set(ball, SIZE, 2 * SECOND, "[2,3,0.5]");
    let of_box = (world.project.clone(), sizes(&world));

    made(&mut world, r#"{"shape":"plane"}"#);
    let flat = of_box.1.clone().map(|size| {
        let size: Vec<_> = size.trim_matches(['[', ']']).split(',').collect();
        format!("[{},{}]", size[0], size[2])
    });
    assert_eq!(sizes(&world), flat);
    world.set(ball, SIZE, 2 * SECOND, "[4,0.5]");
    assert_eq!(world.value(ball, SIZE, 2 * SECOND), "[4,0.5]");

    // As high as it is without that.
    made(
        &mut world,
        r#"{"shape":"ramp","params":{"size":[1,1.5,1]}}"#,
    );
    assert_eq!(world.value(ball, SIZE, 2 * SECOND), "[4,1.5,0.5]");
    assert_eq!(world.value(ball, SIZE, 0), "[1,1.5,1]");
    world.set(ball, SIZE, 0, "[1,2,1]");

    // What has no such size leaves it as it is, for one that has.
    let before = sizes(&world);
    made(&mut world, r#"{"shape":"ball"}"#);
    made(&mut world, r#"{"shape":"stairs"}"#);
    assert_eq!(sizes(&world), before);
    for _ in 0..6 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project == of_box.0);
}
