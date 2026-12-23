use std::path::Path;

use kino_engine::{Files, Project};

/// The files of `tests/projects/two-shots`.
pub fn two_shots() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects/two-shots");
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
