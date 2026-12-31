//! What nobody says is in files, and everybody can have their own.

use std::fs;
use std::path::Path;

use crate::{fresh, kino};

const APP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../defaults");

#[test]
fn a_command_takes_the_numbers_of_whoever_gives_their_own() {
    let folder = fresh("defaults");
    let [own, project, lines] = ["own", "p", "a.txt"].map(|name| folder.join(name));
    fs::create_dir_all(&own).unwrap();
    let app = Path::new(APP);
    let with = |args: &[&Path]| kino(&[&[Path::new("--defaults"), &own], args].concat());
    // What the app makes a new project of is what this program runs.
    assert_eq!(
        kino(&[Path::new("run"), &project, &app.join("projects/3d.txt")]).0,
        0
    );
    fs::write(&lines, "scene.setFog {\"scene\":\"Scene 1\"}\n").unwrap();
    let scene = |project: &Path| {
        let scene = fs::read_dir(project.join("scenes"))
            .unwrap()
            .next()
            .unwrap();
        fs::read_to_string(scene.unwrap().path().join("scene.json")).unwrap()
    };
    let id = scene(&project);
    let (_, id) = id.split_once("\"sc_").unwrap();
    let id = format!("sc_{}", id.split('"').next().unwrap());
    fs::write(&lines, format!("scene.setFog {{\"scene\":\"{id}\"}}\n")).unwrap();

    // An empty folder changes nothing.
    let run = [Path::new("run"), &project, &lines];
    assert_eq!(with(&run).0, 0);
    assert!(scene(&project).contains("0.01"), "{}", scene(&project));
    fs::write(
        &lines,
        format!("scene.deleteFog {{\"scene\":\"{id}\"}}\nscene.setFog {{\"scene\":\"{id}\"}}\n"),
    )
    .unwrap();
    let new = fs::read_to_string(app.join("new.json")).unwrap();
    fs::write(
        own.join("new.json"),
        new.replace("0.01, \"falloff\"", "0.375, \"falloff\""),
    )
    .unwrap();
    assert_eq!(with(&run).0, 0);
    assert!(scene(&project).contains("0.375"), "{}", scene(&project));

    // One that is not whole is not used at all, and it is said which one it is.
    fs::write(own.join("new.json"), new.replace("\"eyes\"", "\"ears\"")).unwrap();
    let before = scene(&project);
    let (number, said) = with(&run);
    assert_eq!(number, 2, "{said}");
    assert!(said.contains("new.json") && said.contains("ears"), "{said}");
    assert!(scene(&project) == before);
    // One from a time when there was less is as the app has it there.
    fs::write(own.join("new.json"), "{\"fog\":{\"density\":0.25}}").unwrap();
    assert_eq!(with(&run).0, 0);
    let now = scene(&project);
    assert!(now.contains("0.25") && now != before, "{now}");

    // Another name for the size of a file.
    let files = fs::read_to_string(app.join("files.json")).unwrap();
    fs::write(
        own.join("files.json"),
        files.replace("\"small\"", "\"tiny\""),
    )
    .unwrap();
    let video = |size: &'static str| {
        let to = folder.join("a.avi");
        with(&[
            Path::new("video"),
            &project,
            Path::new("--quality"),
            Path::new(size),
            Path::new("-o"),
            &to,
        ])
        .1
    };
    assert!(
        video("small").contains("a file can be tiny, normal, large"),
        "{}",
        video("small")
    );
    assert!(!video("tiny").contains("--quality"), "{}", video("tiny"));
    // The one quality without a name that files had once.
    fs::write(own.join("quality.json"), "{\"files\":{\"pictures\":0}}").unwrap();
    let picture = folder.join("a.png");
    let [at, first, to] = ["--frame", "0", "-o"].map(Path::new);
    let said = with(&[Path::new("picture"), &project, at, first, to, &picture]).1;
    assert!(
        said.contains("quality.json") && said.contains("1024"),
        "{said}"
    );
}
