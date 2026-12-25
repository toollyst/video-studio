//! Looking at something without a path of its own, and what the answers say about that.

use kino_engine::{Engine, FLICKS_PER_SECOND, Files, FilmFrames, Project, set_of};

use crate::pictures::engine;
use crate::projects::two_shots;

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
        r#"{"kind":"stand","along":null,"at":null,"targetGone":false}"#
    );

    let ids = r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;
    let at = format!(r#"{{"placement":"{own}",{ids},"kind":"at","target":"{target}"}}"#);
    let said = run(&mut engine, "motion.setFacing", &at);
    // It goes nowhere, so dragging it gives it no path.
    assert!(said.contains(r#""moves":false"#), "{said}");
    let [a, b] = [2, 20].map(|n| seen(&mut engine, n).0);
    assert!(a != b);
    let is = format!(
        r#"{{"kind":"at","along":null,"at":{{"target":"{target}","part":null}},"targetGone":"#
    );
    assert_eq!(engine.ask(&facing).trim_end(), format!("{is}false}}"));
    assert_eq!(seen(&mut engine, 2).1.at.left_out, []);

    run(&mut engine, "motion.setPointAt", &point(&own, 2, "[1,1,1]"));
    assert_eq!(engine.ask(&facing).trim_end(), format!("{is}false}}"));

    let gone = format!(r#""targetGone":["{own}"]"#);
    let delete = format!(r#"{{"placement":"{target}"}}"#);
    let said = run(&mut engine, "placement.delete", &delete);
    assert!(said.contains(&gone), "{said}");
    assert_eq!(engine.ask(&facing).trim_end(), format!("{is}true}}"));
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
}

#[test]
fn a_set_says_when_it_was_made_with_other_formulas() {
    let Some(mut engine) = engine() else { return };
    let (new, mut old) = (two_shots(), two_shots());
    let project = old.get_mut("project.json").unwrap();
    let text = String::from_utf8(project.clone()).unwrap();
    *project = text.replace(r#""facing":2"#, r#""facing":1"#).into_bytes();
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
        let first = first.replace("set/3", "set/2");
        let olds = (std::ptr::eq(from, &old)).then_some(first);
        for set in [Some(set), olds].into_iter().flatten() {
            engine.open(to).unwrap();
            let args = format!(
                r#"{{"scene":"{scene}","seed":"sd_00000000000000000000000001","set":{set}}}"#
            );
            let args = args.replace('\n', " ");
            let said = run(&mut engine, "scene.applySet", &args);
            assert_eq!(said.contains(r#""calcDiffers":["facing"]"#), says, "{said}");
            let batch =
                format!(r#"{{"name":"A","commands":[{{"name":"scene.applySet","args":{args}}}]}}"#);
            run(&mut engine, "history.undo", "{}");
            let said = run(&mut engine, "batch", &batch);
            assert_eq!(said.contains("calcDiffers"), says, "{said}");
        }
    }
}
