//! What an entity can say besides its shape, and the files beside its own.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::*;

const ENTITY: &str = "en_00000000000000000000000001";
const CODE: &str = "entities/en_00000000000000000000000001/cd_00000000000000000000000001.wgsl";
const JSON: &str = "entities/en_00000000000000000000000001.json";
const WITHIN: &str = "entities/en_00000000000000000000000001/placements.jsonl";
const PROGRAM: &str = "\"code\":[\n{\"id\":\"cd_00000000000000000000000001\"}]";

/// One entity on its own, with these fields besides those that have to be there.
fn with(more: &str) -> Files {
    let entity = format!(
        r#"{{"format":"entity/1","id":"{ENTITY}","name":"A","order":"a0","kind":"group","category":"prop","body":{{}},{more}}}"#
    );
    let project = r#"{"format":"project/1","name":"n"}"#;
    [
        ("project.json".into(), project.into()),
        (JSON.into(), entity.into()),
    ]
    .into()
}

fn open(files: &Files) -> (Project, Vec<String>) {
    let (project, remarks) = Project::open(files).unwrap();
    (project, remarks.iter().map(ToString::to_string).collect())
}

#[test]
fn a_material_keeps_everything_that_is_written() {
    let all = include_str!("../../../tests/values/every-material-value.json").trim();
    let all = all.replacen('{', r#"{"newer_weight":[1,{"a":1.50}],"#, 1);
    let files = with(&format!(r#""materials":{{"main":{{"base":{all}}}}}"#));
    let (project, _) = open(&files);
    let base = &project
        .entities
        .values()
        .next()
        .unwrap()
        .materials
        .get("main")
        .unwrap()
        .base;
    assert_eq!(base.len(), 42);
    assert!(OPENPBR.iter().all(|one| base.contains_key(one.name)));
    let written = project.to_files();
    let (again, _) = open(&written);
    assert!(again.entities == project.entities && again.to_files() == written);
    assert!(str::from_utf8(&written[JSON]).unwrap().contains("1.50"));
}

fn path(text: &str) -> Vec<Json> {
    Json::read(text, 1).unwrap().is.list().unwrap().to_vec()
}

#[test]
fn ten_thousand_parts_are_one_entity() {
    let mut parts = r#""parts":{"#.to_string();
    for n in 0..10_108 {
        let begin = if n > 0 { ",\n" } else { "" };
        write!(
            parts,
            r#"{begin}"p{n:05}":{{"name":"Bolt {n}","parent":"p{:05}","size":[0.1,0.2,{n}]}}"#,
            n / 8
        )
        .unwrap();
    }
    let files = with(&(parts + "}"));
    let (mut project, said) = open(&files);
    assert_eq!((project.entities.len(), said.len()), (1, 0));
    let written = project.to_files();
    let text = str::from_utf8(&written[JSON]).unwrap();
    let lines = text.lines().filter(|line| line.contains("\"Bolt "));
    assert!(lines.clone().count() == 10_108);
    assert!(lines.clone().all(|line| line.contains("parent")));

    let at = Place::Entity(EntityId::parse(ENTITY).unwrap());
    let to = Json::read("[1,2,3]", 1).unwrap();
    let change = project.change_of(at, &path(r#"["parts","p00007","size"]"#), Some(to));
    let back = project.apply(change.unwrap()).unwrap();
    assert!(size_of::<Change>() + back.heap() < 1024, "{back:?}");
    assert!(
        project
            .entities
            .values()
            .next()
            .unwrap()
            .parts
            .get("p00007")
            .unwrap()
            .size
            == Some([1.0, 2.0, 3.0])
    );
    project.apply(back).unwrap();
    assert!(project.to_files() == written);
}

#[test]
fn edits_that_stand_the_wrong_way_round_are_kept_and_said() {
    let edit = |n: usize, slot: &str| format!("\n{{\"id\":\"md_{n:026}\",\"slot\":\"{slot}\"}}");
    let edits = |slots: &[&str]| {
        let all: Vec<String> = slots
            .iter()
            .enumerate()
            .map(|(n, slot)| edit(n, slot))
            .collect();
        with(&format!("\"edits\":[{}]", all.join(",")))
    };
    let (_, said) = open(&edits(&SLOTS));
    assert_eq!(said, [""; 0]);
    let (_, said) = open(&edits(&["hair", "later", "hair", "moment", "new"]));
    assert_eq!(said, [""; 0]);
    let files = edits(&["shape", "hair", "new", "shape", "skin"]);
    let (project, said) = open(&files);
    assert_eq!(said, [""; 0]);
    let [broken] = &project.broken[..] else {
        panic!("{:?}", project.broken)
    };
    assert!(
        broken.rule == crate::Rule::Slots && broken.say.contains("\"hair\""),
        "{broken:?}"
    );
    assert_eq!(project.entities.values().next().unwrap().edits.len(), 5);
}

#[test]
fn the_text_of_a_program_stays_as_it_is() {
    let mut files = with(PROGRAM);
    let missing = format!("{JSON}, line 2: the text of this code is missing");
    assert_eq!(open(&files).1, [missing]);
    let long = "\n\n".to_string() + &"// 한글\n".repeat(30_000);
    let (just, more) = (&long[..LONGEST_CODE], &long[..=LONGEST_CODE]);
    let over = 1 + just.matches('\n').count();
    let too_long =
        format!("{CODE}, line {over}: the code goes on past 256 KB here, more than can be used");
    let unread = format!("{CODE}, line 2: this is not readable text");
    let empty = format!("{CODE}, line 1: this code is empty");
    for (bytes, wanted) in [
        ("\u{feff}// 녹\r\nfn a() {}\r\n\n// no end".as_bytes(), None),
        (b"", Some(empty)),
        (just.as_bytes(), None),
        (more.as_bytes(), Some(too_long)),
        (b"fn a() {\n\xff\xfe}", Some(unread)),
    ] {
        files.insert(CODE.into(), bytes.into());
        let (project, said) = open(&files);
        assert_eq!(said, wanted.into_iter().collect::<Vec<_>>());
        let again = project.to_files();
        assert!(again[CODE] == bytes);
        assert!(!str::from_utf8(&again[JSON]).unwrap().contains("text"));
    }
    // One that belongs to nobody.
    let mut files = with(r#""locked":true"#);
    files.insert(CODE.into(), "a".into());
    let (project, said) = open(&files);
    let wanted = "line 1: no entity has this code any more, so it is only kept";
    assert_eq!(said, [format!("{CODE}, {wanted}")]);
    assert!(project.to_files().contains_key(CODE));
}

#[test]
fn what_stands_in_a_group_stays_there() {
    let mut files = with(r#""releases":[]"#);
    let mut lines = "{\"format\":\"placements/6\"}\n".to_string();
    for n in 1..6 {
        let color = format!(
            r#"{{"id":"ch_{n:026}","field":"color","value":{{"space":"srgb","v":[0.{n},0,1]}}}}"#
        );
        writeln!(lines, r#"{{"id":"pl_{n:026}","entity":"{ENTITY}","order":"a{n}","at":{{"p":[{n},0,0]}},"overrides":[{color}]}}"#).unwrap();
    }
    files.insert(WITHIN.into(), lines.clone().into());
    for n in 1..3 {
        let motion = format!(
            r#"{{"format":"motion/13","placement":"pl_{n:026}","takes":[{{"id":"tk_{n:026}","range":[0,9],"layers":[{{"id":"ly_{n:026}","position":{{"path":{{"points":[{{"id":"pt_{n:026}","p":[1,2,3],"t":0}}]}}}}}}]}}]}}"#
        );
        let path = format!("entities/{ENTITY}/motion/pl_{n:026}.json");
        files.insert(path, motion.into());
    }
    let first = open(&files).0.to_files();
    assert_eq!(first[WITHIN], files[WITHIN]);
    let mut now = first.clone();
    for _ in 0..1_000 {
        now = open(&now).0.to_files();
    }
    assert!(now == first && now.len() == 5);

    // Nothing stands in two places.
    let (mut project, _) = open(&first);
    let id = PlacementId::parse("pl_00000000000000000000000003").unwrap();
    let group = EntityId::parse(ENTITY).unwrap();
    assert_eq!(
        project.place(&id.to_string()),
        Some(Place::Within(group, id))
    );
    let is = project.record(&Place::Within(group, id)).unwrap();
    let at = Place::Placement(SceneId::default(), id);
    let said = project.apply(Change::Create { at, is }).unwrap_err();
    assert!(said.to_string().ends_with("is already used"));
    assert!(project.to_files() == first);
    let mut twice = first;
    let scene = "scenes/sc_00000000000000000000000001/placements.jsonl";
    twice.insert(scene.into(), lines.into());
    let held = open(&twice).0.held;
    assert!(held.len() == 5 && held.iter().all(|one| one.twin && one.file == scene));
    let wanted = (2, "pl_00000000000000000000000001 is already used");
    assert_eq!((held[0].line, held[0].say.as_str()), wanted);
}

#[test]
fn what_an_edit_was_about_can_be_gone() {
    let nobody = "00000000000000000000000009";
    let files = with(&format!(
        r#""edits":[{{"id":"md_00000000000000000000000001","slot":"shape","target":{{"lost":true}},"scope":{{"scene":"sc_{nobody}","placement":"pl_{nobody}"}}}}],"wearing":[{{"slot":"head","entity":"en_{nobody}"}}]"#
    ));
    let (project, said) = open(&files);
    assert_eq!(said, [""; 0]);
    let text = String::from_utf8(project.to_files()[JSON].clone()).unwrap();
    assert!(text.contains("\"lost\":true") && text.contains(&format!("\"scene\":\"sc_{nobody}\"")));
    // What it wears has to be there.
    let loose = project.loose(&project.pointing());
    let loose: Vec<String> = loose.iter().map(|(_, to)| to.id()).collect();
    assert_eq!(loose, [format!("en_{nobody}")]);
}

/// A film that was finished without shadows looks the same when it is made once more.
#[test]
fn a_light_from_before_shines_through_everything() {
    let shadows = |version: u32, body: &str| {
        let mut files = with("\"locked\":false");
        let text = str::from_utf8(&files[JSON]).unwrap();
        let text = text.replace("entity/1", &format!("entity/{version}"));
        let text = text.replace("\"group\"", "\"light\"");
        let text = text.replace("\"body\":{}", &format!("\"body\":{body}"));
        files.insert(JSON.into(), text.into());
        let (project, _) = open(&files);
        let entity = project.entities.values().next().unwrap();
        match &entity.main().unwrap().body {
            Body::Sun(is) => is.params.shadows,
            Body::Bulb(is) => is.params.shadows,
            Body::Spot(is) => is.params.shadows,
            other => panic!("{other:?}"),
        }
    };
    for body in [
        r#"{"shape":"sun"}"#,
        r#"{"shape":"sun","params":{"power":5}}"#,
        r#"{"shape":"point","params":{"power":5}}"#,
        r#"{"shape":"spot","params":{"cone":30}}"#,
    ] {
        let all = [1, 5, 6, 7].map(|version| shadows(version, body));
        assert_eq!(all, [false, false, false, true], "{body}");
    }
}

/// The same for the sun that a scene has of its own.
#[test]
fn the_sun_of_a_scene_from_before_shines_through_everything() {
    let files = Project::open(&with("\"locked\":false")).unwrap().0;
    let mut files = files.to_files();
    let scene = "{\"format\":\"scene/N\",\"id\":\"sc_00000000000000000000000001\",\"name\":\"\",\
        \"number\":\"1\",\"order\":\"a0\",\"location\":\"lo_00000000000000000000000001\"}";
    let mut shadows = |version: u32| {
        let text = scene.replace("/N", &format!("/{version}"));
        let path = "scenes/sc_00000000000000000000000001/scene.json";
        files.insert(path.into(), text.into());
        let project = Project::open(&files).unwrap().0;
        let again = Project::open(&project.to_files()).unwrap().0;
        let is = |of: &Project| of.scenes.values().next().unwrap().sun_shadows;
        assert_eq!(is(&project), is(&again));
        is(&project)
    };
    assert_eq!([1, 2, 3, 4].map(&mut shadows), [false, false, true, true]);
}

/// A film from before there were dark corners has none, and one that says so has its own.
#[test]
fn no_corner_of_a_scene_from_before_gets_dark() {
    let files = Project::open(&with("\"locked\":false")).unwrap().0;
    let mut files = files.to_files();
    let mut amount = |rest: &str| {
        let text = format!(
            "{{\"format\":\"scene/{rest},\"id\":\"sc_00000000000000000000000001\",\"name\":\"\",\
             \"number\":\"1\",\"order\":\"a0\",\"location\":\"lo_00000000000000000000000001\"}}"
        );
        let path = "scenes/sc_00000000000000000000000001/scene.json";
        files.insert(path.into(), text.into());
        let project = Project::open(&files).unwrap().0;
        let again = Project::open(&project.to_files()).unwrap().0;
        let is = |of: &Project| of.scenes.values().next().unwrap().corners.amount.clone();
        assert_eq!(is(&project), is(&again));
        is(&project)
    };
    for old in 1..=8 {
        assert_eq!(amount(&format!("{old}\"")), Value::Fixed(0.0), "{old}");
    }
    assert_eq!(amount("9\""), Value::Fixed(1.0));
    assert_eq!(amount("9\",\"corners\":{\"amount\":3}"), Value::Fixed(3.0));
}

/// The exposure of an older film goes by the light on its floor alone, as it did then.
#[test]
fn a_sky_of_before_keeps_its_exposure() {
    let mut files = Project::open(&with("\"locked\":false"))
        .unwrap()
        .0
        .to_files();
    let mut exposure = |sky: &str| {
        let text = format!(
            "{{\"format\":\"scene/9\",\"id\":\"sc_00000000000000000000000001\",\"name\":\"\",\
             \"number\":\"1\",\"order\":\"a0\",\"location\":\"lo_00000000000000000000000001\",\
             \"sky\":{{{sky}}}}}"
        );
        let path = "scenes/sc_00000000000000000000000001/scene.json";
        files.insert(path.into(), text.into());
        let project = Project::open(&files).unwrap().0;
        assert_eq!(Project::open(&project.to_files()).unwrap().0, project);
        let world = project.scenes.values().next().unwrap().sky.world.clone();
        assert!(world.iter().all(|world| world.wrong().is_empty()), "{sky}");
        world.map(|world| (world.exposure.sky, world.exposure.darker))
    };
    // How many stops darker than for so much light it was with the sun a little below the horizon.
    let near = |(sky, darker): (f64, Vec<[f64; 2]>), lux: f64| {
        assert_eq!(sky, 0.0);
        let far = |pair: &&[f64; 2]| kino_math::log2(pair[0] / lux).abs();
        darker
            .iter()
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap()[1]
    };
    let hour = r#""kind":"hour""#;
    let clear = exposure(hour).unwrap();
    assert!((near(clear.clone(), 594.0) - 1.965).abs() < 0.01);
    let clouds = format!(r#"{hour},"clouds":{{"cover":1}}"#);
    let clouded = exposure(&clouds).unwrap();
    assert!((near(clouded.clone(), 107.1) - 1.014).abs() < 0.01);
    let some =
        format!(r#"{hour},"clouds":{{"cover":{{"keys":[{{"t":0,"v":0.5}},{{"t":9,"v":1}}]}}}}"#);
    let some = exposure(&some).unwrap();
    assert!(some != clear && some != clouded);
    // By a moon it is as bright as that says.
    let moon = format!(r#"{hour},"moon":"pl_00000000000000000000000009""#);
    assert_eq!(near(exposure(&moon).unwrap(), 1.25), 1.3);
    let photo = r#""kind":"photo","photo":{"asset":"a","name":"","lux":300}"#;
    assert_eq!(exposure(photo).unwrap().1.len(), 4);
    // What does not go by the sky needs none.
    assert_eq!(exposure(r#""kind":"day""#), None);
}

#[test]
fn every_value_of_a_material_has_one_name() {
    let names: BTreeSet<&str> = OPENPBR.iter().map(|one| one.name).collect();
    assert_eq!(names.len(), 41);
    assert_eq!(OPENPBR.iter().filter(|one| one.drawn).count(), 14);
    for one in &OPENPBR {
        let count = match one.sort {
            Sort::Number | Sort::Switch => 1,
            Sort::Color | Sort::Factor => 3,
            Sort::Direction => 0,
        };
        assert_eq!(one.usual.len(), count, "{}", one.name);
        assert!(one.usual.iter().all(|x| *x == one.within(*x)));
    }
}

/// Lights got through a fog of an older film as if it was not there.
#[test]
fn a_fog_of_before_only_hides() {
    let mut files = Project::open(&with("\"locked\":false"))
        .unwrap()
        .0
        .to_files();
    let mut dims = |format: u32, fog: &str| {
        let text = format!(
            "{{\"format\":\"scene/{format}\",\"id\":\"sc_00000000000000000000000001\",\"name\":\"\",\
             \"number\":\"1\",\"order\":\"a0\",\"location\":\"lo_00000000000000000000000001\"{fog}}}"
        );
        let path = "scenes/sc_00000000000000000000000001/scene.json";
        files.insert(path.into(), text.into());
        let project = Project::open(&files).unwrap().0;
        assert_eq!(Project::open(&project.to_files()).unwrap().0, project);
        let fog = project.scenes.values().next().unwrap().fog.clone();
        fog.map(|fog| fog.dims)
    };
    for fog in [r#","fog":{"density":0.1}"#, r#","fog":{}"#] {
        assert_eq!(dims(8, fog), Some(Value::Fixed(0.0)));
        assert_eq!(dims(10, fog), Some(Value::Fixed(0.0)));
        assert_eq!(dims(11, fog), Some(Value::Fixed(1.0)));
    }
    assert_eq!(dims(10, ""), None);
}
