//! What is written in a project and does nothing yet.

use kino_engine::{Engine, FLICKS_PER_SECOND, Files, Is, Json, PlacementId, SceneId, Time};

use crate::pictures::engine;
use crate::projects::{files_of, two_shots};

const SCENE: &str = "sc_01kdvdna02e008000000000002";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const BOX: &str = "pl_01kdvdna0ae00800000000000a";

/// The fields that do nothing yet: in which file, and where in a record. `*` is every entry of
/// a list, and every name that somebody chose. Of the files at the end it is every record, by
/// this name.
const ASLEEP: &[(&str, &str)] = &[
    (
        "entities/en_01kdvdna20e008000000000020.json",
        "body materials/*/layers materials/*/maps/specular_roughness materials/*/look \
         parts edits releases variants wearing rigMap standin physics locked source/notice \
         source/changed code",
    ),
    ("entities/en_01kdvdna05e008000000000005.json", "releases"),
    ("entities/en_01kdvdna06e008000000000006.json", "releases"),
    ("entities/en_01kdvdna21e008000000000021.json", "body"),
    ("entities/en_01kdvdna22e008000000000022.json", "body"),
    (
        "entities/en_01kdvdna29e008000000000029.json",
        "body/params/shadows",
    ),
    (
        "entities/en_01kdvdna22e008000000000022/placements.jsonl",
        "all in a group",
    ),
    (
        "entities/en_01kdvdna22e008000000000022/motion/",
        "all motion in a group",
    ),
    ("plates.jsonl", "all plate"),
    ("results.jsonl", "all result"),
    ("data/", "space import"),
    ("location.json", "sky north latlong releases"),
    (
        "scene.json",
        "sky/sun sky/moon sky/clouds fog weather wind storyScene changes",
    ),
    (
        "placements.jsonl",
        "release was states show/mirror show/holdout show/catcher overrides",
    ),
    (
        "/motion/",
        "takes/*/performance takes/*/stars takes/*/status takes/*/locked \
         takes/*/layers/*/acts takes/*/layers/*/clips \
         takes/*/layers/*/body takes/*/layers/*/face takes/*/layers/*/channels/*/keys \
         takes/*/layers/*/rig/*/*/set \
         takes/*/layers/*/rig/*/*/at/screen takes/*/layers/*/rig/*/*/at/when \
         takes/*/layers/*/rig/*/*/at/soft takes/*/layers/*/rig/*/*/at/room \
         takes/*/layers/*/position/raw takes/*/layers/*/position/follow/room \
         takes/*/layers/*/position/spans/*/path takes/*/layers/*/position/spans/*/axes \
         takes/*/layers/*/position/spans/*/raw takes/*/layers/*/position/spans/*/follow/room \
         takes/*/layers/*/position/path/points/*/anchor \
         takes/*/layers/*/position/axes/x/keys/*/kind takes/*/layers/*/position/axes/x/keys/*/pose \
         takes/*/layers/*/position/axes/x/keys/*/anchor \
         takes/*/layers/*/position/axes/y/keys/*/kind takes/*/layers/*/position/axes/y/keys/*/pose \
         takes/*/layers/*/position/axes/y/keys/*/anchor \
         takes/*/layers/*/position/axes/z/keys/*/kind takes/*/layers/*/position/axes/z/keys/*/pose \
         takes/*/layers/*/position/axes/z/keys/*/anchor \
         takes/*/layers/*/facing/at/screen takes/*/layers/*/facing/at/when \
         takes/*/layers/*/facing/at/soft takes/*/layers/*/facing/at/room \
         takes/*/layers/*/facing/axes/x/keys/*/kind takes/*/layers/*/facing/axes/x/keys/*/pose \
         takes/*/layers/*/facing/axes/x/keys/*/anchor \
         takes/*/layers/*/facing/axes/y/keys/*/kind takes/*/layers/*/facing/axes/y/keys/*/pose \
         takes/*/layers/*/facing/axes/y/keys/*/anchor \
         takes/*/layers/*/facing/axes/z/keys/*/kind takes/*/layers/*/facing/axes/z/keys/*/pose \
         takes/*/layers/*/facing/axes/z/keys/*/anchor \
         takes/*/layers/*/facing/keys takes/*/layers/*/facing/raw \
         takes/*/layers/*/facing/spans",
    ),
    (
        "film.json",
        "aspect basedOn lock grades sections layers audio/buses/*/channels audio/buses/*/fx",
    ),
    (
        "shots.jsonl",
        "content/text content/entity content/film content/range content/fit cameraClock changes/* \
         pins takes stage status sketch lead tail handles alternates alternate sources source \
         framing grades layers lines storyScenes color parked fingerprint",
    ),
    ("transitions.jsonl", "all transition"),
    ("layers.jsonl", "all clip"),
    ("markers.jsonl", "all marker"),
    ("audio.jsonl", "entity spoken line fx sends"),
    ("story/lines.jsonl", "all line"),
    ("scores/", "all score"),
    ("editions/", "all edition"),
    ("approvals.jsonl", "all approval"),
    ("notes.jsonl", "all note"),
    ("tasks.jsonl", "all task"),
    ("contacts.jsonl", "all contact"),
    ("hits.jsonl", "all hit"),
    ("events.jsonl", "all event"),
    ("beats.jsonl", "all beat"),
    ("crowds.jsonl", "all crowd"),
    ("story/scenes.jsonl", "all storyScene"),
    ("story/continuity.jsonl", "all continuity"),
];

/// Takes what is at the end of `way` out of `json`, and says where that was.
fn take(json: &mut Json, way: &[&str], path: &[String], found: &mut Vec<String>) {
    let mut into = |one: &mut Json, step: String| {
        take(one, &way[1..], &[path, &[step]].concat(), found);
    };
    match &mut json.is {
        // The whole of every entry.
        Is::List(all) if way == ["*"] => {
            let name = path.last().unwrap();
            let gone = all.drain(..).enumerate();
            found.extend(
                gone.map(|(at, _)| format!(r#""path":[{},{at}],"name":{name}"#, path.join(","))),
            );
        }
        Is::List(all) if way[0] == "*" => {
            let each = all.iter_mut().enumerate();
            each.for_each(|(at, one)| into(one, at.to_string()));
        }
        Is::Object(all) if way[0] == "*" => {
            all.iter_mut()
                .for_each(|(name, one)| into(one, format!("\"{name}\"")));
        }
        Is::Object(all) => {
            let name = format!("\"{}\"", way[0]);
            let at = all.iter().position(|(is, _)| is == way[0]);
            match at {
                Some(at) if way.len() == 1 => {
                    let (_, was) = all.remove(at);
                    // Without a body it is no entity.
                    if name == "\"body\"" && path.is_empty() {
                        assert!(was.is != Is::Object(Vec::new()));
                        all.insert(at, ("body".into(), Is::Object(Vec::new()).into()));
                    }
                    let path = [path, std::slice::from_ref(&name)].concat().join(",");
                    found.push(format!(r#""path":[{path}],"name":{name}"#));
                }
                Some(at) => into(&mut all[at].1, name),
                None => {}
            }
        }
        _ => {}
    }
}

/// The files without everything that is asleep, and what the engine says about that.
fn without(files: &Files) -> (Files, Vec<String>) {
    let (mut kept, mut found) = (Files::new(), Vec::new());
    for (path, bytes) in files {
        if let Some(code) = path.strip_suffix(".wgsl") {
            let id = code.split('/').next_back().unwrap();
            found.push(format!(
                r#""of":"{id}","path":[],"name":"code","film":null"#
            ));
            continue;
        }
        let text = str::from_utf8(bytes).unwrap();
        let ways = ASLEEP.iter().find(|(file, _)| path.contains(file));
        let (first, lines) = match (ways, path.ends_with(".jsonl")) {
            (None, _) => (text, ""),
            (_, true) => text.split_at(text.find('\n').unwrap() + 1),
            _ => ("", text),
        };
        let mut out = first.to_string();
        // A file that is no list is one record.
        let lines: Vec<&str> = match path.ends_with(".jsonl") {
            true => lines.lines().collect(),
            false => vec![lines],
        };
        for line in lines.into_iter().filter(|line| !line.is_empty()) {
            let mut json = Json::read(line, 1).unwrap();
            let of = json.get("id").or(json.get("placement")).unwrap();
            let moves = if path.contains("/motion/") {
                "/motion"
            } else {
                ""
            };
            let of = format!(r#""of":"{}{moves}","#, of.is.text().unwrap());
            let mut here = Vec::new();
            match ways.unwrap().1.strip_prefix("all ") {
                Some(name) => here.push(format!(r#""path":[],"name":"{name}""#)),
                None => {
                    for way in ways.unwrap().1.split_whitespace() {
                        let way: Vec<&str> = way.split('/').collect();
                        take(&mut json, &way, &[], &mut here);
                    }
                    json.write_line(&mut out);
                }
            }
            let film = path
                .strip_prefix("films/")
                .and_then(|at| at.split('/').next());
            let film = film.map_or("null".into(), |film| format!("\"{film}\""));
            let film = format!(r#","film":{film}"#);
            found.extend(here.iter().map(|one| format!("{of}{one}{film}")));
        }
        if !out.is_empty() {
            kept.insert(path.clone(), out.into_bytes());
        }
    }
    found.sort();
    (kept, found)
}

fn asleep(engine: &mut Engine) -> Vec<String> {
    let said = engine.ask(r#"{"name":"project.sleeping"}"#);
    let all = said.trim_end().strip_prefix(r#"{"all":["#).unwrap();
    let all = all.strip_suffix("]}").unwrap().split("},{");
    let all = all.map(|one| one.trim_matches(['{', '}']).to_string());
    let mut all: Vec<String> = all.filter(|one| !one.is_empty()).collect();
    all.sort();
    all
}

#[test]
fn what_does_nothing_yet_is_named_and_does_nothing() {
    let Some(mut engine) = engine() else { return };
    let files = files_of("every-field");
    let (plain, wanted) = without(&files);
    assert_eq!(wanted.len(), 180);

    let mut seen = Vec::new();
    for (files, wanted) in [(&files, &wanted), (&plain, &Vec::new())] {
        engine.open(files).unwrap();
        assert_eq!(asleep(&mut engine), *wanted);
        let project = kino_engine::Project::open(files).unwrap().0;
        let placed: Vec<String> = project
            .placements
            .keys()
            .map(|id| format!("\"{id}\""))
            .collect();
        let time = Time::from_flicks(2 * FLICKS_PER_SECOND);
        let places = engine.ask(&format!(
            r#"{{"name":"where","args":{{"placements":[{}],"t":{}}}}}"#,
            placed.join(","),
            time.flicks()
        ));
        let (scene, camera) = (SceneId::parse(SCENE).unwrap(), PlacementId::parse(CAMERA));
        let picture = engine.picture_of_scene(scene, camera, time, 480, 270);
        let picture = pollster::block_on(picture).unwrap();
        let frames = |film| {
            engine.ask(&format!(
                r#"{{"name":"film.frames","args":{{"film":"{film}"}}}}"#
            ))
        };
        let frames: Vec<String> = project.films.keys().map(frames).collect();
        assert!(frames.len() == 2 && frames[0].contains(r#""frames":"#));
        seen.push((places + &frames.concat(), picture));
    }
    assert!(seen[0].0 == seen[1].0, "{} {}", seen[0].0, seen[1].0);
    assert!(seen[0].1 == seen[1].1);

    // Where something is changes along a path, and not with keys, which are known all the same.
    engine.open(&two_shots()).unwrap();
    assert!(asleep(&mut engine).is_empty());
    let keys = r#"{"keys":[{"t":0,"v":[0,0,0]}]}"#;
    engine.run(&format!(
        r#"{{"name":"value.set","by":"pe_me","args":{{"of":"{BOX}","path":["at","p"],"to":{keys}}}}}"#
    ));
    assert_eq!(
        asleep(&mut engine),
        [format!(
            r#""of":"{BOX}","path":["at","p"],"name":"p","film":null"#
        )]
    );
    let said = engine.ask(&format!(
        r#"{{"name":"value.fields","args":{{"of":"{BOX}","path":["at"]}}}}"#
    ));
    let wanted = format!(
        r#"{{"fields":[{{"name":"p","is":{keys},"usual":false,"asleep":true}},{{"name":"q","is":null,"usual":true,"asleep":false}}"#
    );
    assert!(said.starts_with(&wanted), "{said}");
}
