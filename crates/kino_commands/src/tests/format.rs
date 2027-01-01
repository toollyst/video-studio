//! What another version made, and calculating in another way.

use kino_document::Project;
use kino_evaluate::evaluate_scene;
use kino_math::Time;

use super::World;
use crate::*;

/// Where everything is in the first scene while the box moves, to the last bit.
fn moment(project: &Project) -> Vec<[u64; 3]> {
    let scene = *project.scenes.keys().next().unwrap();
    let seen = evaluate_scene(project, scene, None, Time::from_flicks(300_000_000));
    let things = seen.moment.all();
    things
        .map(|thing| thing.place.at.map(f64::to_bits))
        .collect()
}

#[test]
fn nothing_can_be_done_where_a_newer_version_was() {
    let mut world = World::new();
    let mut files = world.project.to_files();
    let path = "project.json";
    let text = String::from_utf8(files[path].clone()).unwrap();
    let text = text.replacen("project/", "project/9", 1);
    files.insert(path.into(), text.into_bytes());
    world.project = Project::open(&files).unwrap().0;
    let before = world.project.clone();
    let mut count = 0;
    for one in about().filter(|one| one.kind == Kind::Command) {
        let refused = world.run(one.name, &one.example()).unwrap_err();
        assert_eq!(refused.code, Code::ReadOnly, "{}", one.name);
        assert!(refused.say.contains(path), "{}", refused.say);
        count += 1;
    }
    for name in ["history.undo", "history.redo"] {
        let refused = world.run(name, "{}").unwrap_err();
        assert_eq!(refused.code, Code::ReadOnly, "{name}");
    }
    assert!(count > 40, "{count}");
    assert!(world.project == before && world.steps() == (0, 0));
}

#[test]
fn only_its_own_command_changes_a_way_of_calculating() {
    let mut world = World::new();
    let is = |world: &World| world.project.settings.calc.is("progress");
    let (before, there) = (world.project.to_files(), moment(&world.project));
    // The second one is only there for tests.
    let to_2 = r#"{"name":"progress","to":2}"#;
    world.run("project.setCalc", to_2).unwrap();
    assert_eq!(is(&world), 2);
    let (after, elsewhere) = (world.project.to_files(), moment(&world.project));
    assert_ne!(there, elsewhere);
    for (name, to, files, moved) in [
        ("history.undo", 1, &before, &there),
        ("history.redo", 2, &after, &elsewhere),
        ("history.undo", 1, &before, &there),
    ] {
        world.run(name, "{}").unwrap();
        assert_eq!(is(&world), to, "{name}");
        assert!(world.project.to_files() == *files, "{name}");
        assert_eq!(moment(&world.project), *moved, "{name}");
    }

    // The same as before is no step.
    let steps = world.steps();
    let same = r#"{"name":"progress","to":1}"#;
    assert_eq!(world.run("project.setCalc", same), Ok(Vec::new()));
    assert_eq!(world.steps(), steps);
    for (name, args, fix) in [
        ("project.setCalc", r#"{"name":"path","to":2}"#, "known is 1"),
        ("project.setCalc", r#"{"name":"walk","to":1}"#, "progress"),
        (
            "value.set",
            r#"{"of":"sh_01kdvdna0pe00800000000000p","path":["calc","light"],"to":9}"#,
            "shot.setCalc",
        ),
        (
            "value.set",
            r#"{"of":"project","path":["calc"],"to":{"path":1}}"#,
            "project.setCalc",
        ),
        (
            "value.set",
            r#"{"of":"project","path":["calc","path"],"to":1}"#,
            "",
        ),
    ] {
        let refused = world.run(name, args).unwrap_err();
        let fix_is = refused.fix.clone().unwrap_or_default();
        assert!(fix_is.contains(fix), "{args}: {refused:?}");
        assert_eq!(world.steps(), steps);
    }
}

#[test]
fn a_shot_keeps_its_own_way_in_a_file_and_when_it_is_cut_or_copied() {
    let mut world = World::new();
    let id = "sh_01kdvdna0pe00800000000000p";
    let before = world.project.to_files();
    let own = |to: &str| format!(r#"{{"shot":"{id}","name":"light"{to}}}"#);
    world.run("shot.setCalc", &own(r#","to":2"#)).unwrap();
    let after = world.project.to_files();
    let text = after.values().map(|is| String::from_utf8_lossy(is));
    let with = text.filter(|text| text.contains(r#""calc":{"light":2}"#));
    assert_eq!(with.count(), 1);
    assert!(Project::open(&after).unwrap().0 == world.project);
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);
    world.run("history.redo", "{}").unwrap();
    // The same once more is no step.
    let steps = world.steps();
    world.run("shot.setCalc", &own(r#","to":2"#)).unwrap();
    assert_eq!(world.steps(), steps);

    let film = "fi_01kdvdna01e008000000000001";
    let new = r#""id":"sh_01kdvdna0xe00800000000000x""#;
    for (name, args) in [
        ("shot.duplicate", format!(r#"{{{new},"shot":"{id}"}}"#)),
        (
            "shot.split",
            format!(r#"{{{new},"film":"{film}","t":705600000}}"#),
        ),
    ] {
        world.run(name, &args).unwrap();
        let all = world.project.shots.values();
        let own = all.filter(|(_, shot)| shot.calc.light == Some(2));
        assert_eq!(own.count(), 2, "{name}");
        world.run("history.undo", "{}").unwrap();
    }

    world.run("shot.setCalc", &own("")).unwrap();
    assert!(world.project.to_files() == before);
}
