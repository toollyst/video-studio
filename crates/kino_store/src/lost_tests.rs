//! Files that are empty or gone, and it was not this program.

use super::*;

/// The projects in `tests/projects`, as they are when somebody gets them.
fn examples() -> Vec<Files> {
    let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    let folders = std::fs::read_dir(all).unwrap();
    let folders = folders.map(|entry| entry.unwrap().path());
    let folders = folders
        .filter(|path| path.is_dir())
        .map(|path| Folder::new(&path));
    let files = folders.map(|folder| {
        let paths = folder.list().unwrap().records.into_iter();
        let file = |path: String| (folder.read(&path).unwrap()).map(|bytes| (path, bytes));
        paths.filter_map(file).collect::<Files>()
    });
    let all: Vec<_> = files.filter(|files| !files.is_empty()).collect();
    assert_eq!(all.len(), 7);
    all
}

/// The same with nothing in this one.
fn emptied(files: &Files, path: &str) -> Files {
    let mut files = files.clone();
    files.insert(path.into(), Vec::new());
    files
}

/// What is said about a file when the project is opened.
fn said(files: &Files, path: &str) -> String {
    let found = look(&Memory::new(files.clone())).unwrap();
    let all = [found.project.unread(), found.remarks].concat();
    let about = all.iter().filter(|one| one.file == path);
    about.map(|one| one.say.clone() + "\n").collect()
}

fn ours(files: &Files) -> Vec<String> {
    let mut paths: Vec<_> = files.keys().cloned().collect();
    paths.retain(|path| Project::knows(path));
    paths
}

const BACK: &str = "brought back from the history";

#[test]
fn an_empty_file_is_named_and_stays_as_it_is() {
    let mut count = 0;
    for files in examples() {
        for path in ours(&files) {
            count += 1;
            let mut left = emptied(&files, &path);
            if path == "project.json" {
                let why = Store::open(Memory::new(left), &Project::default()).unwrap_err();
                let wanted = "project.json, line 1: this file is empty";
                assert!(why.to_string().starts_with(wanted), "{why}");
                continue;
            }
            assert!(said(&left, &path).contains("is empty"), "{path}");
            let mut life = Life::new(Memory::new(left.clone()));
            life.run("project.rename", r#"{"name":"Later"}"#).unwrap();
            life.rest();
            let now = life.files();
            assert!(said(&now, &path).contains("is empty"), "{path}");
            // What an older version wrote is a new file from then on, like that of the project.
            for (path, is) in &mut left {
                let text = String::from_utf8_lossy(is);
                let kind = kino_document::kind_at(path);
                let new = format!("\"{kind}/{}\"", kino_document::version_of(kind));
                let old = !is.is_empty() && text.contains("\"format\"") && !text.contains(&new);
                if path == "project.json" || old {
                    is.clone_from(&now[path]);
                }
            }
            assert!(records(now) == left, "{path}");
        }
    }
    assert!(count > 80, "{count}");
}

#[test]
fn a_file_that_is_gone_is_named_until_it_is_there_again() {
    let misses = |files: &Files, path: &str| {
        let found = look(&Memory::new(files.clone())).unwrap().project;
        let about = found.broken().iter();
        about
            .map(|one| &one.say)
            .any(|say| say.contains(&format!("{path} is missing")))
    };
    let mut life = Life::new(Memory::new(two_shots()));
    life.run("project.rename", r#"{"name":"New"}"#).unwrap();
    life.rest();
    let files = records(life.files());
    let film = *life.project.films.keys().next().unwrap();
    let mut count = 0;
    for path in files.keys() {
        if !path.ends_with(".jsonl") && !path.contains("/motion/") {
            continue;
        }
        count += 1;
        let mut left = files.clone();
        left.remove(path);
        assert!(misses(&left, path), "{path}");
        // Whatever is done to something else does not hide it.
        let mut life = Life::new(Memory::new(left));
        life.run("project.rename", r#"{"name":"Later"}"#).unwrap();
        let args = format!(r#"{{"of":"{film}","path":["name"],"to":"Later"}}"#);
        life.run("value.set", &args).unwrap();
        assert_eq!(life.project.films[&film].name, "Later");
        life.rest();
        let mut now = records(life.files());
        assert!(misses(&now, path), "{path}");
        now.insert(path.clone(), files[path].clone());
        assert!(!misses(&now, path), "{path}");
    }
    assert_eq!(count, 3);
}

#[test]
fn two_people_can_add_a_shot_each_and_only_the_shots_are_different() {
    let mut life = Life::new(Memory::new(two_shots()));
    life.run("project.rename", r#"{"name":"New"}"#).unwrap();
    life.rest();
    let before = records(life.files());
    let shot = life.project.shots.values().next().unwrap().clone();
    let (film, camera) = (shot.0, shot.1.camera.unwrap());
    let (scene, id) = (shot.1.scene.unwrap(), "sh_00000000000000000000000001");
    let args = format!(
        r#"{{"id":"{id}","film":"{film}","scene":"{scene}","camera":"{camera}","length":29400000}}"#
    );
    life.run("shot.add", &args).unwrap();
    assert_eq!(life.project.shots.len(), 3);
    life.rest();
    let now = records(life.files());
    let different = now
        .iter()
        .filter(|(path, is)| before.get(*path) != Some(*is));
    let different: Vec<_> = different.map(|(path, _)| path.as_str()).collect();
    assert_eq!(different, [format!("films/{film}/shots.jsonl")]);
}

#[test]
fn nothing_is_written_to_an_empty_file() {
    let files = two_shots();
    let mut life = Life::new(Memory::new(files.clone()));
    let scene = *life.project.scenes.keys().next().unwrap();
    let entity = *life.project.entities.keys().next().unwrap();
    let path = format!("scenes/{scene}/placements.jsonl");
    life = Life::new(Memory::new(emptied(&files, &path)));
    let before = life.project.to_files();
    let id = "pl_00000000000000000000000001";
    let drop = format!(r#"{{"id":"{id}","scene":"{scene}","entity":"{entity}"}}"#);
    let drop = Envelope::read(&envelope(&life.project, "placement.drop", &drop)).unwrap();
    let refusal = life.history.run(&mut life.project, drop).unwrap_err();
    let wanted = format!("{path} is empty, and writing to it could hide what is lost");
    assert!(refusal.say.starts_with(&wanted), "{}", refusal.say);
    assert!(life.project.to_files() == before && life.history.last() == 0);
}

/// Empties every file in a folder with a journal, one at a time. Gives those that did not come
/// back. All others have to be there as if nothing had happened.
fn come_back(life: &mut Life<Memory>) -> Vec<String> {
    let (files, whole, list) = (life.files(), life.project.to_files(), life.list());
    let mut lost = Vec::new();
    for path in ours(&files) {
        let left = emptied(&files, &path);
        let found = look(&Memory::new(left.clone())).unwrap();
        if !found.outside.is_empty() {
            assert!(said(&left, &path).contains("this file is empty"), "{path}");
            assert!(!said(&left, &path).contains(BACK), "{path}");
            assert!(Life::new(Memory::new(left)).files()[&path].is_empty());
            lost.push(path);
            continue;
        }
        assert!(found.files == whole, "{path}");
        assert_eq!(said(&left, &path).contains(BACK), whole.contains_key(&path));
        let mut again = Life::new(Memory::new(left));
        assert!(records(again.files()) == whole && again.list() == list);
    }
    lost
}

#[test]
fn an_empty_file_comes_back_from_the_journal() {
    let mut life = Life::new(Memory::default());
    life.text(TWO_SHOTS);
    life.rest();
    assert_eq!(come_back(&mut life), Vec::<String>::new());
    // What was done is from before the journal now.
    life.again();
    assert_eq!(come_back(&mut life), Vec::<String>::new());
    // More was done since the files were written.
    let mut dice = Dice(3);
    for _ in 0..12 {
        for _ in 0..8 {
            life.anything(&mut dice).unwrap();
        }
        assert_eq!(come_back(&mut life), Vec::<String>::new());
        life.rest();
        life.again();
    }

    // Nobody ever wrote down how these were made, and with which formulas. The name is all that a
    // project says. Of what stands in the scene, the journal has only the last one of many.
    for facing in [1, 3] {
        let mut files = two_shots();
        let project = files.get_mut("project.json").unwrap();
        let text = String::from_utf8(project.clone()).unwrap();
        let is = format!(r#""facing":{facing}"#);
        *project = text.replace(r#""facing":5"#, &is).into_bytes();
        let mut lost = ours(&files);
        let mut life = Life::new(Memory::new(files));
        life.run("project.rename", r#"{"name":"Later"}"#).unwrap();
        let (_, (scene, one)) = life.project.placements.iter().next().unwrap();
        let id = "pl_00000000000000000000000001";
        let drop = format!(
            r#"{{"id":"{id}","scene":"{scene}","entity":"{}"}}"#,
            one.entity
        );
        life.run("placement.drop", &drop).unwrap();
        assert_eq!(life.states.len(), 3);
        life.rest();
        lost.retain(|path| path != "project.json");
        assert_eq!(come_back(&mut life), lost);
        life.again();
        assert_eq!(come_back(&mut life), lost);
    }
}

#[test]
fn what_is_gone_is_named_and_stays_pointed_at() {
    let points = |files: &Files| -> Vec<String> {
        let found = look(&Memory::new(files.clone())).unwrap();
        let all = found.remarks.into_iter().map(|one| one.say);
        all.filter(|say| say.starts_with("it points at ")).collect()
    };
    for files in examples() {
        assert_eq!(points(&files), Vec::<String>::new());
    }
    let files = two_shots();
    let mut count = 0;
    for path in ours(&files) {
        // Nothing points at how something moves, or at the shots of a film.
        if path == "project.json" || path.contains("/motion/") || path.ends_with("shots.jsonl") {
            continue;
        }
        let mut left = files.clone();
        left.remove(&path);
        let say = format!("it points at {path}, which is missing");
        let all = points(&left);
        assert!(
            all.len() == 1 && all[0].starts_with(&say),
            "{path}: {all:?}"
        );
        let mut life = Life::new(Memory::new(left.clone()));
        life.run("project.rename", r#"{"name":"Later"}"#).unwrap();
        life.rest();
        left.insert("project.json".into(), life.files()["project.json"].clone());
        assert!(records(life.files()) == left, "{path}");
        count += 1;
    }
    assert_eq!(count, 9);

    // One record of a file that is there.
    let mut life = Life::new(Memory::new(files.clone()));
    let id = *life.project.placements.keys().next_back().unwrap();
    let (scene, _) = life.project.placements.remove(&id).unwrap();
    let path = format!("scenes/{scene}/placements.jsonl");
    let all = points(&life.project.to_files());
    assert_eq!(all, [format!("it points at {id}, which is not in {path}")]);

    // The shot that another one was made from can go.
    life = Life::new(Memory::new(files));
    let shot = *life.project.shots.keys().next().unwrap();
    life.text(&format!(
        "shot.duplicate {{\"shot\":\"{shot}\"}}\nshot.delete {{\"shot\":\"{shot}\"}}"
    ));
    let mut shots = life.project.shots.values();
    assert!(shots.any(|(_, one)| one.origin.as_ref().is_some_and(|is| is.shot == shot)));
    assert_eq!(points(&life.project.to_files()), Vec::<String>::new());
}

/// Looking for every one of them from the start of the file would take minutes here.
#[test]
#[allow(clippy::disallowed_methods)]
fn thousands_that_are_gone_are_a_few_lines() {
    let mut files = two_shots();
    let path = files.keys().find(|path| path.ends_with("placements.jsonl"));
    let path = path.unwrap().clone();
    let mut lines = String::from("{\"format\":\"placements/6\"}\n");
    for n in 0..20_000 {
        lines += &format!("{{\"id\":\"pl_{n:026}\",\"entity\":\"en_{n:026}\",\"order\":\"a0\"}}\n");
        if n < 30 {
            files.insert(format!("entities/en_{n:026}.json"), Vec::new());
        }
    }
    files.insert(path, lines.into());
    let start = std::time::Instant::now();
    let found = look(&Memory::new(files)).unwrap();
    let took = start.elapsed();
    let ends = |with: &str, more: &str| {
        let unread = found.project.unread();
        let all = unread.iter().chain(&found.remarks).map(|one| &one.say);
        let all: Vec<_> = all.filter(|say| say.starts_with(with)).collect();
        assert!(all.len() == 10 && all[9].ends_with(more), "{all:?}");
    };
    ends("this file is empty", ". There are 20 more like this");
    ends("it points at entities/", ". There are 19960 more like this");
    assert!(took.as_secs() < 20, "{took:?}");
}
