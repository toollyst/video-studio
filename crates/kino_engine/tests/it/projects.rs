use std::path::Path;

use kino_engine::{Engine, Files, Memory, Project, Write, look};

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

#[test]
fn two_shots_is_written_back_the_same() {
    let files = two_shots();
    let (project, remarks) = Project::open(&files).unwrap();
    assert_eq!(remarks, []);
    assert!(project.to_files() == files);
    let count = |kind: &str| project.entities.values().filter(|e| e.kind == kind).count();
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
    let begin = br#"{"format":"project/1","name":"Untitled"}"#;
    engine
        .open(&[("project.json".into(), begin.into())].into())
        .unwrap();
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
