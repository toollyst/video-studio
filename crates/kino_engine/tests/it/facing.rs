//! Looking at something without a path of its own, and what the answers say about that.

use kino_engine::{Engine, FLICKS_PER_SECOND, Files, FilmFrames, Project, set_of};

use crate::pictures::engine;
use crate::projects::{two_shots, without_parts};

/// The placement of what is called so.
fn placed(files: &Files, name: &str) -> String {
    let project = Project::open(files).unwrap().0;
    let mut all = project.placements.iter();
    let found = all.find(|(_, (_, one))| project.entities[&one.entity].name == name);
    found.unwrap().0.to_string()
}

fn run(engine: &mut Engine, name: &str, args: &str) -> String {
    let command = format!(r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#);
    let said = engine.run(&command);
    assert!(said.starts_with(r#"{"changed":"#), "{name} {args}: {said}");
    said
}

/// The camera is what it looks at, because nobody sees that go by.
#[test]
fn what_only_looks_at_something_turns_in_the_film() {
    let Some(mut engine) = engine() else { return };
    let files = two_shots();
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let frames = FilmFrames::of(&project, *project.films.keys().next().unwrap()).unwrap();
    let [own, target] = ["Box", "Camera B"].map(|name| placed(&files, name));
    let point = |of: &str, n: i64, p: &str| {
        let ids = ["take", "layer", "point", "start"]
            .into_iter()
            .zip(["tk", "ly", "pt", "pt"]);
        let ids = ids
            .zip(1..)
            .map(|((name, kind), i)| format!(r#","{name}":"{kind}_{:026}""#, n * 10 + i));
        let ids: String = ids.collect();
        let t = n * FLICKS_PER_SECOND;
        format!(r#"{{"placement":"{of}","t":{t},"p":{p}{ids}}}"#)
    };
    let of_own = format!(r#"{{"placement":"{own}"}}"#);
    run(&mut engine, "motion.clear", &of_own);
    let into_view = format!(r#"{{"placement":"{own}","p":[0,0.7,2]}}"#);
    run(&mut engine, "placement.move", &into_view);
    run(
        &mut engine,
        "motion.setPointAt",
        &point(&target, 1, "[-12,1,9]"),
    );
    let seen = |engine: &mut Engine, n| {
        let is = engine.picture_of_film(&frames, n, None, 160, 90);
        pollster::block_on(is).unwrap().unwrap()
    };
    let [a, b] = [2, 20].map(|n| seen(&mut engine, n).0);
    assert!(a == b);
    let facing = format!(r#"{{"name":"motion.facing","args":{of_own}}}"#);
    assert_eq!(
        engine.ask(&facing).trim_end(),
        r#"{"kind":"stand","along":null,"at":null,"targetGone":false,"decides":null,"coveredBy":null}"#
    );

    let ids = r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;
    let at = format!(r#"{{"placement":"{own}",{ids},"kind":"at","target":"{target}"}}"#);
    let said = run(&mut engine, "motion.setFacing", &at);
    // It goes nowhere, so dragging it gives it no path.
    assert!(said.contains(r#""moves":false"#), "{said}");
    let [a, b] = [2, 20].map(|n| seen(&mut engine, n).0);
    assert!(a != b);
    let is = |gone: bool| {
        let at = format!(r#""at":{{"target":"{target}","part":null}}"#);
        let layers = r#""decides":null,"coveredBy":null"#;
        format!(r#"{{"kind":"at","along":null,{at},"targetGone":{gone},{layers}}}"#)
    };
    assert_eq!(engine.ask(&facing).trim_end(), is(false));
    assert_eq!(seen(&mut engine, 2).1.at.left_out, []);

    run(&mut engine, "motion.setPointAt", &point(&own, 2, "[1,1,1]"));
    assert_eq!(engine.ask(&facing).trim_end(), is(false));

    let gone = format!(r#""targetGone":["{own}"]"#);
    let delete = format!(r#"{{"placement":"{target}"}}"#);
    let said = run(&mut engine, "placement.delete", &delete);
    assert!(said.contains(&gone), "{said}");
    assert_eq!(engine.ask(&facing).trim_end(), is(true));
    assert!(
        seen(&mut engine, 2).1.at.left_out[0]
            .1
            .contains("what it looks at is gone")
    );
    // The same inside of a batch, but not when both go.
    for (more, says) in [("", true), (own.as_str(), false)] {
        run(&mut engine, "history.undo", "{}");
        let all = [target.as_str(), more]
            .into_iter()
            .filter(|id| !id.is_empty());
        let all =
            all.map(|id| format!(r#"{{"name":"placement.delete","args":{{"placement":"{id}"}}}}"#));
        let all = all.collect::<Vec<_>>().join(",");
        let said = run(
            &mut engine,
            "batch",
            &format!(r#"{{"name":"A","commands":[{all}]}}"#),
        );
        assert_eq!(said.contains("targetGone"), says, "{said}");
    }
    // Or when its entity goes, wherever that stands.
    run(&mut engine, "history.undo", "{}");
    let all = project.entities.values();
    let entity = all.clone().find(|one| one.name == "Camera B").unwrap().id;
    let delete = format!(r#"{{"entity":"{entity}"}}"#);
    let said = run(&mut engine, "entity.delete", &delete);
    assert!(said.contains(&gone), "{said}");
}

#[test]
fn a_set_says_when_it_was_made_with_other_formulas() {
    let Some(mut engine) = engine() else { return };
    let (new, mut old) = (two_shots(), two_shots());
    let project = old.get_mut("project.json").unwrap();
    let text = String::from_utf8(project.clone()).unwrap();
    let text = text.replace(r#""facing":5"#, r#""facing":1"#);
    *project = text.replace(r#""lens":2"#, r#""lens":1"#).into_bytes();
    let scene = Project::open(&old)
        .unwrap()
        .0
        .scenes
        .keys()
        .next()
        .unwrap()
        .to_string();
    for (from, to, says) in [
        (&old, &new, true),
        (&new, &old, true),
        (&new, &new, false),
        (&old, &old, false),
    ] {
        let set = set_of(from, "Scene 1").unwrap().text;
        assert!(set.contains(r#""calc": {"#), "{set}");
        // One of the format before said nothing about it, and there was only the first one.
        let first = set.split_once("  \"calc\"").unwrap();
        let first = format!("{}{}", first.0, first.1.split_once('\n').unwrap().1);
        let first = without_parts(&first.replace("set/31", "set/2"));
        let olds = (std::ptr::eq(from, &old)).then_some(first);
        for set in [Some(set), olds].into_iter().flatten() {
            engine.open(to).unwrap();
            let args = format!(
                r#"{{"scene":"{scene}","seed":"sd_00000000000000000000000001","set":{set}}}"#
            );
            let args = args.replace('\n', " ");
            let said = run(&mut engine, "scene.applySet", &args);
            let differs = r#""calcDiffers":["facing","lens"]"#;
            assert_eq!(said.contains(differs), says, "{said}");
            let batch =
                format!(r#"{{"name":"A","commands":[{{"name":"scene.applySet","args":{args}}}]}}"#);
            run(&mut engine, "history.undo", "{}");
            let said = run(&mut engine, "batch", &batch);
            assert_eq!(said.contains("calcDiffers"), says, "{said}");
        }
    }
}

#[test]
fn leaning_first_or_giving_it_a_path_first_is_the_same_picture() {
    let Some(mut engine) = engine() else { return };
    let files = two_shots();
    let project = Project::open(&files).unwrap().0;
    let frames = FilmFrames::of(&project, *project.films.keys().next().unwrap()).unwrap();
    let of = format!(r#"{{"placement":"{}""#, placed(&files, "Box"));
    let ids = r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001","point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002""#;
    let path = format!(r#"{of},"t":1411200000,"p":[0,0.7,2],{ids}}}"#);
    // As the page has it with "turn x" 30 and "turn z" 20.
    let lean = format!(r#"{of},"q":[0.254887,-0.0449435,0.1677313,0.9512513]}}"#);
    let [leans, goes] = [("placement.rotate", &lean), ("motion.setPointAt", &path)];
    let pictures = [vec![leans, goes], vec![goes, leans], vec![goes]].map(|steps| {
        engine.open(&files).unwrap();
        run(&mut engine, "motion.clear", &format!("{of}}}"));
        for (name, args) in steps {
            run(&mut engine, name, args);
        }
        let is = engine.picture_of_film(&frames, 30, None, 160, 90);
        pollster::block_on(is).unwrap().unwrap().0
    });
    // It is turned the same but for the last digits, and with them the edge of a shadow can take
    // or leave a point.
    let differ = |other: usize| {
        let both = pictures[0]
            .rgba
            .chunks(4)
            .zip(pictures[other].rgba.chunks(4));
        both.filter(|(a, b)| a != b).count()
    };
    assert!(differ(1) <= 10, "{}", differ(1));
    assert!(differ(2) > 100, "{}", differ(2));
}
