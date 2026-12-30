use std::path::Path;

use kino_engine::{Engine, Files, Is, Json, Memory, Project, Write, about, look};

use crate::pictures::engine;

/// The files of `tests/projects/two-shots`.
pub fn two_shots() -> Files {
    files_of("two-shots")
}

pub fn files_of(project: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    let root = root.join(project);
    let mut files = Files::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
            files.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
        }
    }
    files
}

/// This as it was written when an entity had one body and no parts: an entity or a set of them.
pub fn without_parts(text: &str) -> String {
    let mut json = Json::read(text, 1).unwrap();
    let Is::Object(fields) = &mut json.is else {
        panic!("{text}");
    };
    match fields.iter_mut().find(|(name, _)| name == "entities") {
        Some((_, all)) => {
            let Is::List(all) = &mut all.is else {
                panic!("{text}");
            };
            all.iter_mut().for_each(one_body);
        }
        None => one_body(&mut json),
    }
    let mut out = String::new();
    json.write_file(&mut out);
    out
}

fn one_body(entity: &mut Json) {
    let main = entity.get("parts").and_then(|parts| parts.get("main"));
    let Some(Is::Object(main)) = main.map(|main| main.is.clone()) else {
        panic!("{entity:?}");
    };
    if let Is::Object(fields) = &mut entity.is {
        fields.retain(|(name, _)| name != "parts" && name != "forward");
        fields.extend(main);
        if !fields.iter().any(|(name, _)| name == "body") {
            fields.push(("body".into(), Is::Object(Vec::new()).into()));
        }
    }
}

#[test]
fn two_shots_is_written_back_the_same() {
    let files = two_shots();
    let (project, remarks) = Project::open(&files).unwrap();
    assert_eq!(remarks, []);
    assert!(project.to_files() == files);
    let count = |kind: &str| {
        project
            .entities
            .values()
            .filter(|e| e.kind() == kind)
            .count()
    };
    assert_eq!((count("shape"), count("camera")), (3, 2));
    assert_eq!((project.motions.len(), project.shots.len()), (1, 2));
}

/// Does to a folder what the engine says.
fn write(folder: &mut Files, engine: &mut Engine) {
    for write in engine.take_writes() {
        match write {
            Write::Append { path, bytes } => folder.get_mut(&path).unwrap().extend(bytes),
            Write::Write { path, bytes } => _ = folder.insert(path, bytes),
            Write::Rename { from, to } => {
                let bytes = folder.remove(&from).unwrap();
                folder.insert(to, bytes);
            }
            Write::Remove { path } => _ = folder.remove(&path),
            Write::Sync { .. } => {}
        }
    }
}

#[test]
fn a_project_moves_only_when_it_is_taken_along() {
    let Some(mut engine) = engine() else { return };
    let names = |files: &Files| {
        let found = look(&Memory::new(files.clone())).unwrap();
        (
            found.project.settings.name,
            found.project.entities.len(),
            found.history.last(),
        )
    };
    let is = |name: &str, entities, steps| (name.to_string(), entities, steps);

    // Nothing is in the project that the page begins with, so nothing is written for it.
    let mut begin = Project::default();
    begin.settings.name = "Untitled".into();
    engine.open(&begin.to_files()).unwrap();
    let mut empty = Files::new();
    assert!(engine.open_to_save(empty.clone(), true, false).unwrap());
    write(&mut empty, &mut engine);
    assert!(empty.is_empty());
    engine.run(r#"{"name":"project.rename","args":{"name":"First"},"by":"pe_me"}"#);
    write(&mut empty, &mut engine);
    assert_eq!(names(&empty), is("First", 0, 1));

    // It is saved in a folder, so in another empty one a new project begins.
    let mut other = Files::new();
    assert!(engine.open_to_save(other.clone(), false, false).unwrap());
    assert!(
        engine
            .ask(r#"{"name":"project.outline"}"#)
            .contains("Untitled")
    );

    // One without a folder moves into an empty one, also when nothing was done to it.
    engine.open(&two_shots()).unwrap();
    assert!(!engine.touched() && engine.open_to_save(other.clone(), true, false).unwrap());
    write(&mut other, &mut engine);
    assert_eq!(names(&other), is("Two shots", 5, 0));

    // One that cannot be saved where it is moves on, and is only left behind on purpose.
    engine.run(r#"{"name":"project.rename","args":{"name":"Moved"},"by":"pe_me"}"#);
    let mut third = Files::new();
    assert!(!engine.open_to_save(empty.clone(), true, false).unwrap());
    assert!(engine.open_to_save(third.clone(), true, false).unwrap());
    write(&mut third, &mut engine);
    assert_eq!(names(&third), is("Moved", 5, 1));
    assert!(engine.open_to_save(empty, true, true).unwrap() && engine.touched());
}

/// Runs what is written like this, and gives whether it was refused because somebody else is at
/// the project.
fn is_refused(engine: &mut Engine, name: &str, args: &str) -> bool {
    let said = engine.run(&format!(
        r#"{{"name":"{name}","args":{args},"by":"pe_me"}}"#
    ));
    said.trim_end() == r#"{"refused":{"code":"readOnly","say":"it is elsewhere","fix":"wait"}}"#
}

#[test]
fn nothing_can_be_done_while_somebody_else_is_at_it() {
    let Some(mut engine) = engine() else { return };
    let mut folder = two_shots();
    engine.open_to_save(folder.clone(), false, true).unwrap();
    let drag = [
        ("drag.begin", r#"{"name":"project.rename"}"#),
        ("drag.update", r#"{"args":{"name":"Held"}}"#),
    ];
    for (name, args) in drag {
        assert!(!is_refused(&mut engine, name, args));
    }
    let seen = |engine: &mut Engine| engine.ask(r#"{"name":"project.outline"}"#);
    assert!(seen(&mut engine).contains("Held"));
    let before = engine.files();
    engine.set_read_only(Some(("it is elsewhere".into(), "wait".into())));
    assert!(!seen(&mut engine).contains("Held"));
    let kinds = ["Command", "Drag", "History"];
    let all = about().filter(|one| kinds.contains(&&*format!("{:?}", one.kind)));
    let mut count = 0;
    for one in all {
        assert!(
            is_refused(&mut engine, one.name, &one.example()),
            "{}",
            one.name
        );
        count += 1;
    }
    assert!(count > 45, "{count}");
    engine.tick(None);
    assert!(engine.take_writes().is_empty() && engine.files() == before);
    assert!(seen(&mut engine).contains(r#""readOnly":null"#));

    // Whoever gets it back begins a new journal, also when nothing was done to it before.
    engine.set_read_only(None);
    let rename = r#"{"name":"project.rename","args":{"name":"Mine"},"by":"pe_me"}"#;
    engine.run(rename);
    write(&mut folder, &mut engine);
    engine.take_over(folder.clone()).unwrap();
    let writes = engine.take_writes();
    let journal =
        |write: &Write| matches!(write, Write::Rename { to, .. } if to == ".history/journal");
    assert!(writes.iter().any(journal), "{writes:?}");
    assert!(seen(&mut engine).contains("Mine"));
}
