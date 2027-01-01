//! `value.set` on a project in which every field of a scene is written.

use std::collections::BTreeSet;
use std::path::Path;

use kino_document::{
    Change, Field, Files, Is, Json, Place, PlacementId, Project, SceneId, Value, is_id,
};

use crate::tests::World;
use crate::*;

const SCENE: &str = "sc_01kdvdna02e008000000000002";
const BALL: &str = "pl_01kdvdna0be00800000000000b";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const TRUCK: &str = "en_01kdvdna20e008000000000020";
const CODE: &str = "entities/en_01kdvdna20e008000000000020/cd_00000000000000000000000001.wgsl";
const MOVING: &str = "pl_01kdvdna0ae00800000000000a";

pub fn read_all(folder: &Path, begin: &str, files: &mut Files) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = format!("{begin}{}", path.file_name().unwrap().to_str().unwrap());
        if path.is_dir() {
            read_all(&path, &format!("{name}/"), files);
        } else {
            files.insert(name, std::fs::read(path).unwrap());
        }
    }
}

pub fn every_field() -> Files {
    let mut files = Files::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects/every-field");
    read_all(&root, "", &mut files);
    files
}

pub fn world(files: &Files) -> World {
    let (project, _) = Project::open(files).unwrap();
    World {
        project,
        history: History::default(),
    }
}

pub fn line(json: &Json) -> String {
    let mut line = String::new();
    json.write_line(&mut line);
    line.trim_end().into()
}

/// Every id in the files, as often as it is there.
fn ids_in(files: &Files) -> Vec<String> {
    let texts = files.values().map(|bytes| str::from_utf8(bytes).unwrap());
    let words = texts.flat_map(|text| text.split('"'));
    words.filter(|word| is_id(word)).map(Into::into).collect()
}

/// The same sort of value, but another one. `ids` are those of the project.
fn other(json: &Json, ids: &[String]) -> Json {
    match json.is.clone() {
        Is::Nothing => Is::Nothing,
        Is::Bool(yes) => Is::Bool(!yes),
        Is::Number(text) => Is::Number(match text.parse::<i64>() {
            Ok(whole) => (whole + 1).to_string(),
            Err(_) => (text.parse::<f64>().unwrap() + 1.0).to_string(),
        }),
        Is::Text(text) if is_id(&text) => {
            // Better one from the same place: a group is not a scene.
            let other = |same: usize| {
                let mut all = ids.iter();
                all.find(|id| id[..same] == text[..same] && **id != text)
            };
            let other = other(8).or_else(|| other(2));
            Is::Text(other.cloned().unwrap_or(text))
        }
        Is::Text(text) if kino_math::AxisOrder::named(&text).is_some() => Is::Text("XZY".into()),
        Is::Text(text) => Is::Text(text + "x"),
        Is::List(all) if all.iter().all(|one| matches!(one.is, Is::Number(_))) => {
            Is::List(all.iter().map(|one| other(one, ids)).collect())
        }
        Is::List(mut all) => {
            all.pop();
            Is::List(all)
        }
        Is::Object(mut all) => {
            let last = all.iter_mut().rfind(|(name, _)| name != "id");
            if let Some((_, one)) = last {
                *one = other(one, ids);
            }
            Is::Object(all)
        }
    }
    .into()
}

/// Every field with what is written there, what is inside before what it is in.
pub fn every(
    project: &Project,
    at: Place,
    path: &mut Vec<Json>,
    all: &mut Vec<(Vec<Json>, Option<Json>)>,
) {
    for one in project.inside(at, path).unwrap() {
        let step = match one.name.parse::<usize>() {
            Ok(_) => Is::Number(one.name),
            Err(_) => Is::Text(one.name),
        };
        path.push(step.into());
        if let Some(Is::List(_) | Is::Object(_)) = one.is.as_ref().map(|is| &is.is) {
            every(project, at, path, all);
        }
        all.push((path.clone(), one.is));
        path.pop();
    }
}

/// The same for one field of all records and of all entries of a list. Only what an entity is
/// made of is another thing each time.
fn field_of(of: &str, path: &[Json]) -> String {
    let steps = path.iter().map(|step| step.is.text().unwrap_or("*"));
    let steps = steps.collect::<Vec<_>>().join(" ");
    // The first part has nothing that it belongs to.
    let steps = steps.replace("parts name", "parts size");
    let record = if steps.starts_with("parts main body") {
        of
    } else {
        &of[..3]
    };
    let moves = of.split_once('/').map_or("", |(_, motion)| motion);
    format!("{record}{moves} {steps}")
}

/// What is only kept, without a type, is written in the order in which it was read.
#[test]
fn a_name_that_is_taken_out_and_put_back_is_where_it_was() {
    let mut world = world(&every_field());
    let score = "sr_00000000000000000000000001";
    let set = |path: &str, to: &str| {
        let to = if to.is_empty() { "" } else { ",\"to\":" }.to_string() + to;
        format!(r#"{{"of":"{score}","path":["players",{path}]{to}}}"#)
    };
    let player = r#"{"part":"first","plays":{"with":"a bow","on":4,"for":"long"},"late":2}"#;
    world.run("value.set", &set("0", player)).unwrap();
    let was = world.project.to_files();
    let text = String::from_utf8(was[&format!("scores/{score}.json")].clone()).unwrap();
    assert!(text.contains(player), "{text}");
    let outs = [r#"0,"part""#, r#"0,"plays","with""#, r#"0,"plays","on""#];
    let outs = outs.map(|path| set(path, ""));
    let one = |args: &String| format!(r#"{{"name":"value.set","args":{args}}}"#);
    let all = outs.each_ref().map(one).join(",");
    let mut ways = vec![("batch", format!(r#"{{"name":"All","commands":[{all}]}}"#))];
    ways.extend(outs.map(|args| ("value.set", args)));
    let this = format!(r#"{{"records":["{score}"]}}"#);
    for (name, args) in &ways {
        for (back, how) in [("history.undo", "{}"), ("history.undoThis", &this)] {
            world.run(name, args).unwrap();
            assert!(world.project.to_files() != was, "{name} {args}");
            world.run(back, how).unwrap();
            assert!(
                world.project.to_files() == was,
                "{back} after {name} {args}"
            );
        }
    }
}

#[test]
fn every_field_can_be_changed_and_taken_back() {
    change_every(false, 700, 400);
}

#[test]
fn every_field_of_an_entity_can_be_changed_and_taken_back() {
    change_every(true, 250, 120);
}

fn change_every(entities: bool, least_set: usize, least_out: usize) {
    let mut world = world(&every_field());
    let first = world.project.to_files();
    let ids = ids_in(&first);
    let mut records = vec!["project".to_string()];
    records.extend(world.project.locations.keys().map(ToString::to_string));
    records.extend(world.project.pointing().iter().map(|at| match at {
        Place::Motion(_, id) | Place::WithinMotion(_, id) => format!("{id}/motion"),
        _ => at.id(),
    }));
    records.retain(|of| entities == ["en_", "cd_"].contains(&&of[..3]));
    // Without its program a text is gone.
    records.sort_by_key(|of| !of.starts_with("cd_"));
    let mut fields = Vec::new();
    // Everything that a record can say, also what is not written.
    let mut left = BTreeSet::new();
    for of in records {
        let mut all = Vec::new();
        let at = world.project.place(&of).unwrap();
        every(&world.project, at, &mut Vec::new(), &mut all);
        for (path, is) in all {
            left.insert(field_of(&of, &path));
            fields.extend(is.map(|is| (of.clone(), path, is)));
        }
    }

    // As they stand in a journal, the changes are the same.
    let written = |entry: Option<&Entry>| {
        for change in &entry.unwrap().other_way {
            let again = Change::read(Json::read_wrapped(&line(&change.write())).unwrap());
            assert_eq!(again.as_ref(), Some(change));
        }
    };
    let (mut set, mut taken_out) = (0, 0);
    let mut ruled = BTreeSet::new();
    for (of, path, is) in &fields {
        let (first, last) = (path[0].is.text(), path[path.len() - 1].is.text());
        let fixed = [
            ("sh_", "number"),
            ("fi_", "retiredNumbers"),
            ("en_", "kind"),
            ("pl_", "placement"),
            ("project", "calc"),
            ("sh_", "calc"),
            ("project", "has"),
            ("en_", "has"),
            ("fi_", "has"),
            ("sc_", "has"),
            ("pl_", "moves"),
        ];
        let fixed = (path.len() == 1 || first == Some("calc"))
            && fixed.iter().any(|(kind, name)| {
                let moves = of.ends_with("/motion") == (*name == "placement");
                of.starts_with(kind) && moves && first == Some(name)
            });
        let text = path.iter().map(line).collect::<Vec<_>>().join(",");
        let begin = format!(r#"{{"of":"{of}","path":[{text}]"#);
        let to = line(&other(is, &ids));
        let args = format!(r#"{begin},"to":{to}}}"#);
        // What is said in a language is changed as a whole.
        let is_part = of.starts_with("en_") && first == Some("parts");
        let fixed = fixed || is_part && last == Some("kind") && path.len() == 3;
        if fixed || last == Some("id") && first != Some("says") {
            let refusal = world.run("value.set", &args).expect_err(&args);
            assert_eq!(refusal.code, Code::BadValue, "{args}");
            left.remove(&field_of(of, path));
            continue;
        }
        for (args, out) in [(args, false), (format!("{begin}}}"), true)] {
            // An entry of a list cannot be taken out alone.
            if out && last.is_none() {
                continue;
            }
            let file = [world.project.place(of).unwrap().file()].into();
            let look = |world: &World| (world.project.clone(), world.project.files_at(&file));
            let (before, steps) = (look(&world), world.steps().0);
            if let Err(refusal) = world.run("value.set", &args) {
                assert!(look(&world) == before);
                if refusal.code == Code::BadValue {
                    assert!(
                        out && refusal.say.ends_with("is missing"),
                        "{args} {refusal:?}"
                    );
                } else {
                    ruled.insert(format!("{} {}", refusal.code.as_str(), field_of(of, path)));
                }
                continue;
            }
            if world.steps().0 == steps {
                // What is inside was changed before, or there is nothing else to point at.
                if to != line(is) {
                    left.remove(&field_of(of, path));
                }
                let at = world.project.place(of).unwrap();
                let (step, before) = path.split_last().unwrap();
                let step = line(step);
                let all = world.project.inside(at, before).unwrap();
                let mut all = all.iter().filter(|one| one.name == step.trim_matches('"'));
                let is = all.next().and_then(|one| one.is.as_ref()).map(line);
                // An empty list is the usual value, so it is not written. Nor is `false`.
                let to = to
                    .replace(r#","keep":true"#, "")
                    .replace(r#","shadows":true"#, "")
                    .replace(r#""points":[]"#, "")
                    .replace(r#","locked":false"#, "");
                assert_eq!(is, (!out).then_some(to), "{args}");
                continue;
            }
            let after = look(&world);
            written(world.history.done().last());
            world.run("history.undo", "{}").unwrap();
            written(world.history.undone().next());
            assert!(look(&world) == before, "{args}");
            world.run("history.redo", "{}").unwrap();
            assert!(look(&world) == after, "{args}");
            if !out {
                left.remove(&field_of(of, path));
            }
            *(if out { &mut taken_out } else { &mut set }) += 1;
        }
    }
    // What a rule keeps as it is.
    ruled.retain(|one| left.iter().any(|field| one.ends_with(field.as_str())));
    left.retain(|field| !ruled.iter().any(|one| one.ends_with(field.as_str())));
    assert!(left.is_empty(), "never changed: {left:?}");
    let codes = ruled.iter().filter_map(|one| one.split(' ').next());
    let codes = codes.collect::<BTreeSet<_>>().into_iter();
    let wanted = match entities {
        true => "badNumber cycle notTheSun outOfRange released unknownId",
        false => {
            "anchorCycle badNumber cycle locked notTheSun outOfRange pinned released unknownId"
        }
    };
    assert_eq!(codes.collect::<Vec<_>>().join(" "), wanted, "{ruled:#?}");
    assert!(
        set > least_set && taken_out > least_out,
        "{set} {taken_out}"
    );
    let last = world.project.to_files();
    // What stands on a line or in a file of its own, as a whole.
    for at in world.project.pointing() {
        if !matches!(at, Place::Row(..)) {
            continue;
        }
        let back = world.project.apply(Change::Delete { at }).unwrap();
        assert!(world.project.to_files() != last && world.project.place(&at.id()).is_none());
        let again = Change::read(Json::read_wrapped(&line(&back.write())).unwrap());
        assert_eq!(again.as_ref(), Some(&back));
        world.project.apply(back).unwrap();
        assert!(world.project.to_files() == last, "{at:?}");
    }
    for (name, wanted) in [("history.undo", &first), ("history.redo", &last)] {
        for _ in 0..set + taken_out {
            world.run(name, "{}").unwrap();
        }
        assert!(world.project.to_files() == *wanted, "{name}");
    }
}

/// Every way to a field that is written in it.
fn ways(json: &Json, path: &mut Vec<String>, all: &mut Vec<String>) {
    let mut inside = |step: String, json: &Json, field: bool| {
        path.push(step);
        all.extend(field.then(|| path.join(",")));
        ways(json, path, all);
        path.pop();
    };
    match &json.is {
        Is::Object(fields) => {
            let fields = fields.iter();
            fields.for_each(|(name, json)| inside(format!("{name:?}"), json, true));
        }
        Is::List(ones) => {
            let ones = ones.iter().zip(0..);
            ones.for_each(|(json, at)| inside(format!("{at}"), json, false));
        }
        _ => {}
    }
}

/// Also where a group is kept as it came, and the order in it is that of whoever wrote it.
#[test]
fn a_field_that_was_taken_out_comes_back_where_it_was() {
    let mut files = every_field();
    for bytes in files.values_mut() {
        let mut text = String::from_utf8(bytes.clone()).unwrap();
        for group in [
            "solve",
            "ground",
            "light",
            "fx",
            "states",
            "materials",
            "sky",
        ] {
            for between in ["", " "] {
                let begin = format!("\"{group}\":{between}{{");
                let more = format!(r#"{begin}"zq":{{"zy":1,"b":2,"zx":3}},"zr":{{}},"#);
                text = text.replace(&begin, &more);
            }
        }
        *bytes = text.into_bytes();
    }
    let mut world = world(&files);
    let first = world.project.to_files();
    let mut places = world.project.pointing();
    places.push(Place::Project);
    places.extend(
        world
            .project
            .locations
            .keys()
            .map(|id| Place::Location(*id)),
    );
    places.extend(world.project.films.keys().map(|id| Place::Film(*id)));
    let mut count = 0;
    for at in places {
        let of = match at {
            Place::Motion(_, id) | Place::WithinMotion(_, id) => format!("{id}/motion"),
            _ => at.id(),
        };
        let mut all = Vec::new();
        ways(
            &world.project.record(&at).unwrap(),
            &mut Vec::new(),
            &mut all,
        );
        for path in all {
            let args = format!(r#"{{"of":"{of}","path":[{path}],"to":null}}"#);
            let steps = world.steps().0;
            if world.run("value.set", &args).is_err() || world.steps().0 == steps {
                continue;
            }
            world.run("history.undo", "{}").unwrap();
            let file = at.file();
            let now = world.project.files_at(&[file.clone()].into());
            assert!(now[&file].as_ref() == first.get(&file), "{args}");
            count += 1;
        }
    }
    assert!(count > 1000, "{count}");
    assert!(world.project.to_files() == first);
}

/// The arguments, the code, and what is said.
const REFUSED: &str = r#"
{"of":"pl_00000000000000000000000000","path":["pinned"],"to":true} | unknownId | there is no pl_0
{"of":"nobody","path":["name"],"to":"a"} | unknownId | there is no nobody
{"of":"PL","path":["entity"],"to":"en_00000000000000000000000000"} | unknownId | points at en_0
{"of":"SC","path":["location"],"to":"lo_00000000000000000000000000"} | unknownId | points at lo_0
{"of":"cn_00000000000000000000000001","path":["from","storyScene"],"to":"ss_00000000000000000000000000"} | unknownId | points at ss_0
{"of":"PL","path":["wings"],"to":1} | badValue | "wings" is not known here
{"of":"PL","path":["clock","wings"],"to":1} | badValue | "wings" is not known here
{"of":"PL","path":[],"to":{}} | badValue | this change does not fit
{"of":"PL/motion","path":["takes",7,"stars"],"to":1} | badValue | nothing is at 7
{"of":"PL/motion","path":["takes",0]} | badValue | this change does not fit
{"of":"PL","path":["at","p",0],"to":1} | badValue | can only be set as a whole
{"of":"PL","path":["at","p"],"to":[1,2]} | badValue | "p" should be a list of 3
{"of":"PL/motion","path":["takes",0,"stars"],"to":"five"} | badValue | "stars" should be a whole number
{"of":"PL","path":["id"],"to":"pl_00000000000000000000000000"} | badValue | "id" cannot change
{"of":"PL/motion","path":["takes",0,"id"],"to":"tk_00000000000000000000000000"} | badValue | "id" cannot change
{"of":"PL/motion","path":["placement"],"to":"pl_00000000000000000000000000"} | badValue | "placement" cannot change
{"of":"en_01kdvdna05e008000000000005","path":["parts","main","kind"],"to":"camera"} | badValue | "kind" cannot change
{"of":"sh_01kdvdna0pe00800000000000p","path":["number"],"to":"9"} | badValue | "number" cannot change here
{"of":"fi_01kdvdna01e008000000000001","path":["retiredNumbers"]} | badValue | "retiredNumbers" cannot change here
{"of":"TRUCK","path":["wearing",0,"entity"],"to":"en_00000000000000000000000000"} | unknownId | points at en_0
{"of":"TRUCK","path":["edits",0,"slot"],"to":"moment"} | wrongSlot | "hair" md_00000000000000000000000002 has to come before "moment" md_00000000000000000000000001
{"of":"TRUCK","path":["parts","name","wings"],"to":1} | badValue | "wings" is not known here
{"of":"cd_00000000000000000000000001","path":["text"],"to":1} | badValue | "text" should be
"#;

#[test]
fn what_would_break_the_files_is_refused() {
    let mut world = world(&every_field());
    let before = world.project.to_files();
    for row in REFUSED.trim().lines() {
        let row = row
            .replace("PL", MOVING)
            .replace("SC", SCENE)
            .replace("TRUCK", TRUCK);
        let row: Vec<&str> = row.split(" | ").collect();
        let refusal = world.run("value.set", row[0]).unwrap_err();
        assert_eq!(refusal.code.as_str(), row[1], "{}", row[0]);
        assert!(refusal.say.contains(row[2]), "{} {}", row[0], refusal.say);
        let says_how = ["change here", "points at", "has to come"].map(|how| row[2].contains(how));
        assert_eq!(refusal.fix.is_some(), says_how.contains(&true));
        assert!(world.project.to_files() == before);
    }
}

#[test]
fn edits_stay_in_the_order_of_their_slots() {
    let mut world = world(&every_field());
    let edit = |n: usize, slot: &str| format!(r#"{{"id":"md_{n:026}","slot":"{slot}"}}"#);
    let edits = |slots: &[&str]| {
        let all: Vec<_> = slots
            .iter()
            .enumerate()
            .map(|(n, slot)| edit(n, slot))
            .collect();
        format!(
            r#"{{"of":"{TRUCK}","path":["edits"],"to":[{}]}}"#,
            all.join(",")
        )
    };
    let slots = kino_document::SLOTS;
    world.run("value.set", &edits(&slots)).unwrap();
    world
        .run("value.set", &edits(&["shape", "shape", "hair"]))
        .unwrap();
    let before = world.project.to_files();
    let refusal = world
        .run("value.set", &edits(&["hair", "shape"]))
        .unwrap_err();
    assert_eq!(refusal.code, Code::WrongSlot);
    assert!(world.project.to_files() == before);
    // One that is in the wrong order already can still be changed.
    let id = kino_document::EntityId::parse(TRUCK).unwrap();
    world
        .project
        .entities
        .get_mut(&id)
        .unwrap()
        .edits
        .swap(0, 2);
    world.project.check();
    let args = format!(r#"{{"of":"{TRUCK}","path":["edits",0,"weight"],"to":0.5}}"#);
    world.run("value.set", &args).unwrap();
    let edits = &world.project.entities[&id].edits;
    assert_eq!(
        (edits[0].slot.as_str(), &edits[0].weight),
        ("hair", &Value::Fixed(0.5))
    );
}

#[test]
fn a_program_cannot_be_longer_than_can_be_used() {
    let mut world = world(&every_field());
    let first = world.project.to_files();
    let set = |size: usize| {
        let of = "cd_00000000000000000000000001";
        format!(
            r#"{{"of":"{of}","path":["text"],"to":"{}"}}"#,
            "a".repeat(size)
        )
    };
    let refusal = world.run("value.set", &set(262_145)).unwrap_err();
    assert_eq!(refusal.code, Code::OutOfRange);
    assert!(
        refusal
            .say
            .starts_with("line 1 of the code goes past 256 KB")
    );
    assert!(world.project.to_files() == first);
    world.run("value.set", &set(262_144)).unwrap();
    assert_eq!(world.project.to_files()[CODE].len(), 262_144);
}

#[test]
fn another_sky_keeps_what_shines_there() {
    let mut world = world(&every_field());
    let scene = SceneId::parse(SCENE).unwrap();
    let mut wanted = world.project.scenes[&scene].sky.clone();
    assert!(wanted.sun.is_some() && wanted.clouds.is_some());
    let args = format!(r#"{{"scene":"{SCENE}","sky":{{"kind":"day"}}}}"#);
    world.run("scene.setSky", &args).unwrap();
    (wanted.kind, wanted.color) = (Some("day".into()), None);
    assert_eq!(world.project.scenes[&scene].sky, wanted);
}

#[test]
fn a_set_with_every_field_points_only_at_itself() {
    let mut files = every_field();
    // What is in the script and what happens stay behind, so nothing in the set points there.
    for (path, bytes) in files
        .iter_mut()
        .filter(|(path, _)| path.starts_with("scenes/"))
        .filter(|(path, _)| path.contains("/motion/") || path.ends_with("/placements.jsonl"))
    {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let new = text.replace("ev_00000000000000000000000001", BALL);
        let new = new.replace(r#""beat": "bt_00000000000000000000000001","#, "");
        assert!(
            new.contains(&format!(r#""to":"event","of":"{BALL}""#)),
            "{path}"
        );
        // Everything that a camera can have.
        let more = format!(
            r#""parent":{{"placement":"{BALL}"}},"release":3,"was":"en_01kdvdna06e008000000000006","states":{{"wet":1}},"show":{{"mirror":false}},"clock":{{"shift":5}},"overrides":[{{"id":"ch_00000000000000000000000109","field":"at.p"}}]"#
        );
        let new = new.replace(r#""clock":{"shift":5}"#, &more);
        *bytes = new.into_bytes();
    }
    let camera = files.get_mut("entities/en_01kdvdna07e008000000000007.json");
    let text = String::from_utf8(camera.unwrap().clone()).unwrap();
    let text = text.replace(
        r#""order": "a3","#,
        r#""order": "a3", "releases": [{"number":3,"hash":"ab07"}],"#,
    );
    files.insert(
        "entities/en_01kdvdna07e008000000000007.json".into(),
        text.into(),
    );
    let (project, _) = Project::open(&files).unwrap();
    let its_own = PlacementId::parse(CAMERA).unwrap();
    let its_own = project.placements[&its_own].1.clone();
    let set = set_of(&project, SceneId::parse(SCENE).unwrap()).unwrap();
    assert_eq!((set.placed, set.left_out), (6, 7));
    let old = ids_in(&[(String::new(), set.text.clone().into_bytes())].into());

    let begin = "a = scene.create {\"name\":\"A\"}\nb = entity.create {\"name\":\"C\",\"kind\":\"camera\"}\nplacement.drop {\"scene\":\"$a\",\"entity\":\"$b\"}\n";
    let mut world = world(&run_file(&Files::new(), begin).unwrap().files);
    let scene = *world.project.scenes.keys().next().unwrap();
    let camera = *world.project.placements.keys().next().unwrap();
    for (n, camera) in [(1, String::new()), (2, format!(r#","camera":"{camera}""#))] {
        let args = format!(
            r#"{{"scene":"{scene}","seed":"sd_0{n}kdvdna01e008000000000001","set":{}{camera}}}"#,
            set.text
        );
        world.run("scene.applySet", &args).unwrap();
    }
    assert_eq!(world.project.placements.len(), 1 + 6 + 5);
    // It has everything that the one of the set had, and all of it is the new one.
    let now = &world.project.placements[&camera].1;
    let (now, its_own) = (now.write(), its_own.write());
    let kinds = |json: &Json| {
        let line = line(json);
        let words = line.split('"');
        let words = words.map(|word| if is_id(word) { &word[..3] } else { word });
        words.collect::<Vec<_>>().join("\"")
    };
    let fields = "entity parent at release was states show clock overrides";
    for name in fields.split(' ') {
        let (now, its_own) = (now.get(name).map(kinds), its_own.get(name).map(kinds));
        assert!(
            now.is_some() && now == its_own,
            "{name}: {now:?} {its_own:?}"
        );
    }
    assert!(world.project.loose(&world.project.pointing()).is_empty());
    let mut still = ids_in(&world.project.to_files());
    still.retain(|id| old.contains(id));
    assert_eq!(still, [""; 0]);

    // A sun that stays behind.
    let alone = r#"{"format":"set/2","sky":{"sun":"SUN"},"entities":[],"placements":[]}"#;
    let args = format!(
        r#"{{"scene":"{scene}","seed":"sd_00000000000000000000000000","set":{}}}"#,
        alone.replace("SUN", CAMERA)
    );
    let refusal = world.run("scene.applySet", &args).unwrap_err();
    assert_eq!(refusal.code, Code::UnknownId, "{refusal:?}");

    // One that was deleted is not in the set, so that it can still be put somewhere.
    let mut from = self::world(&files);
    let args = r#"{"placement":"pl_01kdvdna13e008000000000013"}"#;
    from.run("placement.delete", args).unwrap();
    let set = set_of(&from.project, SceneId::parse(SCENE).unwrap()).unwrap();
    assert_eq!((set.placed, set.left_out), (5, 7 + 1));
    let args = format!(
        r#"{{"scene":"{scene}","seed":"sd_00000000000000000000000000","set":{}}}"#,
        set.text
    );
    world.run("scene.applySet", &args).unwrap();
    let sky = &world.project.scenes[&scene].sky;
    assert!(sky.sun.is_none() && sky.moon.is_some() && sky.clouds.is_some());
    assert!(world.project.loose(&world.project.pointing()).is_empty());
}
