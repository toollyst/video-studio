//! Whether projects of every format still open, and everything in them is where it was.

use std::collections::BTreeMap;
use std::path::Path;

use kino_document::{Is, Json, Project, SceneId, WAYS, version_of};
use kino_evaluate::{camera_at, end_of, evaluate_scene, whereabouts};
use kino_frame::Camera;
use kino_math::Time;

use crate::engine::answer_tests::files;
use crate::outline::{outline, raised};
use crate::same_everywhere::Sum;

const KNOWN: &str = "../../tests/projects/moments.txt";

/// Where everything in a scene is at a moment: a number that every system has to find. Only what
/// stands there, how it is turned, how large it is and the lens of a camera count.
fn sum(project: &Project, scene: SceneId, time: Time) -> String {
    let mut sum = Sum::default();
    let seen = evaluate_scene(project, scene, None, time);
    let things = seen.moment.all();
    let things: BTreeMap<_, _> = things
        .map(|thing| (seen.numbers[thing.number as usize], thing.place))
        .collect();
    for id in &*seen.numbers {
        sum.add(id.to_string().as_bytes());
        if let Ok(is) = whereabouts(project, *id, time) {
            sum.numbers(is.p.into_iter().chain(is.facing));
        }
        let mut place = things.get(id).copied();
        if let Ok(camera) = camera_at(project, scene, *id, time) {
            let Camera {
                focal_mm: lens,
                sensor_mm: size,
                ..
            } = camera;
            sum.numbers([lens].into_iter().chain(size));
            place = place.or(Some(camera.place));
        }
        if let Some(place) = place {
            sum.numbers(place.at);
            sum.numbers(place.turn.columns().into_iter().flatten());
        }
    }
    sum.to_string()
}

/// One line for each of five moments of every scene.
fn lines(name: &str, project: &Project) -> Vec<(String, String)> {
    let scenes = project.scenes.keys().flat_map(|scene| {
        let end = end_of(project, *scene).flicks();
        let mut times: Vec<i64> = (0..5).map(|part| end * part / 4).collect();
        times.dedup();
        times.into_iter().map(move |time| {
            let sum = sum(project, *scene, Time::from_flicks(time));
            (format!("{name} {scene} {time}"), sum)
        })
    });
    scenes.collect()
}

/// The names of the projects that are kept to be opened.
fn names() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    let all = std::fs::read_dir(root).unwrap().map(|entry| entry.unwrap());
    let all = all.filter(|entry| entry.path().is_dir());
    let mut names: Vec<_> = all
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort_unstable();
    names
}

/// The lines in `moments.txt` are from the release that made them. One that is there is never
/// written again.
#[test]
fn every_project_opens_and_everything_is_where_it_was() {
    let known = std::fs::read_to_string(KNOWN).unwrap();
    let known: BTreeMap<_, _> = known
        .lines()
        .map(|line| line.rsplit_once(' ').unwrap())
        .collect();
    let (mut seen, mut new) = (Vec::new(), String::new());
    for name in names().iter().filter(|name| *name != "format-99") {
        let files = files(name);
        let (project, _) = Project::open(&files).unwrap();
        assert_eq!((project.read_only(), project.held.len()), (None, 0));
        let saved = project.to_files();
        let (again, _) = Project::open(&saved).unwrap();
        assert!(again.to_files() == saved && again == project, "{name}");
        let is_old = name.starts_with("format-");
        assert_eq!(!project.formats.raised.is_empty(), is_old, "{name}");
        assert!(again.formats.raised.is_empty(), "{name}");
        let different = saved
            .iter()
            .filter(|(path, is)| files.get(*path) != Some(is));
        let different: Vec<_> = different.map(|(path, _)| path.as_str()).collect();
        if name == "format-1" {
            let count = |part| different.iter().filter(|path| path.contains(part)).count();
            let all = [
                "entities/",
                "film.json",
                "location.json",
                "/motion/",
                "placements.jsonl",
                "project.json",
                "scene.json",
                "shots.jsonl",
            ];
            assert_eq!(
                (all.map(count), different.len()),
                ([5, 1, 1, 1, 1, 1, 1, 1], 12)
            );
            assert!(
                WAYS.iter()
                    .all(|way| project.settings.calc.is(way.name) == 1)
            );
        } else if !is_old {
            assert_eq!(different, [""; 0], "{name}");
        }
        for (what, is) in lines(name, &project) {
            match known.get(what.as_str()) {
                Some(was) => assert_eq!(is, *was, "{what}: something is somewhere else"),
                None => new += &format!("{what} {is}\n"),
            }
            seen.push(what);
        }
    }
    let gone = known.keys().find(|what| !seen.iter().any(|is| is == *what));
    assert_eq!(gone, None, "in {KNOWN}, but nobody has it");
    if !new.is_empty() {
        let accept = std::env::var_os("KINO_ACCEPT").is_some();
        assert!(accept, "run cargo xtask test --accept for:\n{new}");
        let all = std::fs::read_to_string(KNOWN).unwrap() + &new;
        std::fs::write(KNOWN, all).unwrap();
    }
}

/// An entity once was one thing. Now that is the first of its parts.
fn with_its_only_part(text: &str) -> String {
    let mut entity = Json::read(text, 1).unwrap();
    let Is::Object(fields) = &mut entity.is else {
        panic!("{text}");
    };
    let mut take = |name| {
        let at = fields.iter().position(|(is, _)| is == name).unwrap();
        fields.remove(at)
    };
    let (kind, body) = (take("kind"), take("body"));
    if kind.1.is.text() == Some("camera") {
        let ahead = Json::read("[0,0,-1]", 1).unwrap();
        fields.push(("forward".into(), ahead));
    }
    let said = body.1.is != Is::Object(Vec::new());
    let main = [Some(kind), said.then_some(body)];
    let main = Is::Object(main.into_iter().flatten().collect()).into();
    let parts = Is::Object(vec![("main".into(), main)]).into();
    fields.push(("parts".into(), parts));
    let mut out = String::new();
    entity.write_file(&mut out);
    out
}

#[test]
fn what_a_newer_version_wrote_is_shown() {
    let (project, _) = Project::open(&files("format-99")).unwrap();
    let said = outline(&project, &[]);
    let why = said.get("readOnly").unwrap().is.text().unwrap();
    let scene = *project.scenes.keys().next().unwrap();
    let begins = format!("a newer version wrote scenes/{scene}/scene.json (scene/99, this one");
    assert!(why.starts_with(&begins), "{why}");
    let seen = evaluate_scene(&project, scene, None, Time::default());
    assert!(seen.moment.all().count() > 1);
    assert!(project.to_files()[&format!("scenes/{scene}/scene.json")].ends_with(b"}\n"));
    // It is all there, and what was older is as it would be written now.
    let mut now = files("format-99");
    for (path, is) in &mut now {
        let mut text = String::from_utf8_lossy(is).into_owned();
        if path.starts_with("entities/") {
            text = with_its_only_part(&text);
        }
        for (kind, is) in [
            ("motion", 13),
            ("entity", 12),
            ("film", 3),
            ("location", 5),
            ("placements", 6),
            ("shots", 3),
        ] {
            text = text.replace(&format!("\"{kind}/1\""), &format!("\"{kind}/{is}\""));
        }
        // One of then saw all of the width of a sensor, and says so.
        text = text.replace("project/2", "project/5");
        text = text.replace(
            r#""expr":1}"#,
            r#""expr":1,"lens":1,"color":1,"light":1,"shadow":1,"sky":1}"#,
        );
        *is = text.into_bytes();
    }
    // Now each says which files belong to it as well. Nobody did then.
    let mut same = project.clone();
    let has = same.films.values_mut().map(|film| &mut film.has);
    let has = has.chain(same.scenes.values_mut().map(|scene| &mut scene.has));
    has.for_each(|has| has.clear());
    let placements = same.placements.values_mut();
    placements.for_each(|(_, placement)| placement.moves = false);
    for (path, is) in same.to_files() {
        let text = |is: &[u8]| String::from_utf8_lossy(is).into_owned();
        assert_eq!(text(&is), text(&now[&path]), "{path}");
    }
    assert_eq!(same.to_files().len(), now.len());

    let (project, _) = Project::open(&files("format-1")).unwrap();
    let mut said = String::new();
    raised(&project).write_line(&mut said);
    let wanted = r#"[{"from":"entity/1","to":"entity/12","files":5},{"from":"film/1","to":"film/3","files":1},{"from":"location/1","to":"location/5","files":1},{"from":"motion/1","to":"motion/13","files":1},{"from":"placements/1","to":"placements/6","files":1},{"from":"project/1","to":"project/5","files":1},{"from":"scene/1","to":"scene/12","files":1},{"from":"shots/1","to":"shots/3","files":1}]"#;
    assert_eq!(said.trim(), wanted);
}

/// Before `placements/4` a clock was kept and not calculated, and always had a `range`.
#[test]
fn an_old_clock_is_what_was_written() {
    let files = files("every-field");
    let path = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
    let now = String::from_utf8(files[path].clone()).unwrap();
    for was in ["placements/2", "placements/3"] {
        let old = now
            .replace("placements/6", was)
            .replace(r#"{"every":3},"#, "")
            .replace(r#","fps":[25,1]"#, "");
        let mut files = files.clone();
        files.insert(path.into(), old.clone().into_bytes());
        let (project, _) = Project::open(&files).unwrap();
        assert!(project.held.is_empty() && !project.formats.raised.is_empty());
        let mut clocks = project.placements.values().map(|(_, one)| &one.clock);
        let clock = clocks.find(|clock| !clock.step.is_empty()).unwrap();
        assert_eq!((clock.step[0].every, clock.step[0].fps), (2, [24, 1]));
        let saved = String::from_utf8(project.to_files()[path].clone()).unwrap();
        assert_eq!(saved, old.replace(was, "placements/6"));
    }
}

/// Before `motion/4` what a camera stands on was kept and not calculated, and every part of it
/// had a beginning and an end.
#[test]
fn an_old_rig_is_still_there_and_moves_nothing() {
    let mut old = files("two-shots");
    let camera = "pl_01kdvdna0ce00800000000000c";
    let scene = old.keys().find_map(|path| path.strip_suffix("/scene.json"));
    let path = format!("{}/motion/{camera}.json", scene.unwrap());
    let parts = [
        r#"{"range":[0,705600000],"kind":"arm","blend":7,"set":{"length":2}}"#,
        r#"{"range":[705600000,1411200000],"kind":"snake"}"#,
    ];
    let motion = |rig: &str| {
        let layer = format!(r#"{{"id":"ly_00000000000000000000000001"{rig}}}"#);
        let take =
            format!(r#"{{"id":"tk_00000000000000000000000001","range":[0,9],"layers":[{layer}]}}"#);
        format!(r#"{{"format":"motion/3","placement":"{camera}","takes":[{take}]}}"#).into_bytes()
    };
    old.insert(path.clone(), motion(""));
    let (without, _) = Project::open(&old).unwrap();
    old.insert(
        path.clone(),
        motion(&format!(r#","rig":{{"arm":[{}]}}"#, parts.join(","))),
    );
    let (project, remarks) = Project::open(&old).unwrap();
    assert!(
        remarks.is_empty() && project.read_only().is_none(),
        "{remarks:?}"
    );
    assert_eq!(lines("old", &project), lines("old", &without));
    let saved = project.to_files();
    let text = String::from_utf8_lossy(&saved[&path]).replace([' ', '\n'], "");
    assert!(text.contains(&format!("motion/{}", version_of("motion"))));
    assert!(parts.iter().all(|part| text.contains(part)), "{text}");
}

#[test]
fn what_the_version_before_wrote_is_the_same() {
    let all = ["two-shots", "every-field"]
        .map(|name| ["motion", "placements", "shots"].map(|kind| (name, kind)));
    for (name, kind) in all.into_iter().flatten() {
        let now = files(name);
        let is = version_of(kind);
        let [was, is] = [is - 1, is].map(|number| format!("\"{kind}/{number}\""));
        let mut before = now.clone();
        for file in before.values_mut() {
            let text = String::from_utf8_lossy(file).replace(&is, &was);
            *file = text.into_bytes();
        }
        assert!(before != now, "{name}");
        let [(old, _), (new, _)] = [&before, &now].map(|files| Project::open(files).unwrap());
        assert!(!old.formats.raised.is_empty(), "{name}");
        assert_eq!(lines(name, &old), lines(name, &new));
        assert!(old.to_files() == new.to_files(), "{name}");
    }
}

/// A layer that adds could have angles before anybody calculated them. They still do nothing.
#[test]
fn angles_that_were_never_added_still_are_not() {
    let (first, _) = Project::open(&files("two-shots")).unwrap();
    let id = *first.motions.keys().next().unwrap();
    let with = |by: &str, format: &str| {
        let mut project = first.clone();
        let layer = format!(
            r#"{{"id":"ly_00000000000000000000000009","mode":"add"{by},"facing":{{"axes":{{"x":{{"keys":[{{"t":0,"v":40}}]}}}}}}}}"#
        );
        let layer = Json::read(&layer, 1).unwrap().to().unwrap();
        let motion = project.motions.get_mut(&id).unwrap();
        motion.takes[0].layers.push(layer);
        let mut files = project.to_files();
        let motion = files.iter_mut().find(|(path, _)| path.contains("/motion/"));
        let is = motion.unwrap().1;
        let text = String::from_utf8(is.clone()).unwrap();
        *is = text.replace("motion/13", format).into_bytes();
        Project::open(&files).unwrap().0
    };
    let why = |project: &Project| {
        let all = kino_evaluate::layers_now(project, id.1, Time::default());
        all.last().unwrap().why.clone().unwrap_or_default()
    };
    let old = with("", "motion/6");
    let later = with(r#","addBy":"later""#, "motion/13");
    for (project, says) in [
        (&old, "nobody said how its turns add"),
        (&later, "\"later\""),
    ] {
        assert_eq!(lines("", project), lines("", &first));
        assert!(why(project).contains(says), "{}", why(project));
    }
    let saved = later.to_files().into_values();
    let mut saved = saved.map(|is| String::from_utf8(is).unwrap());
    assert!(saved.any(|text| text.contains(r#""addBy": "later""#)));
    let now = with(r#","addBy":"layer""#, "motion/13");
    assert!(lines("", &now) != lines("", &first) && why(&now).is_empty());
}
