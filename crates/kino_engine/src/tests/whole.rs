//! What is told about files that are not what they were.

use kino_document::{Broken, Files, Is, Json, Project, Row};

use crate::run_file;
use crate::whole::Looked;

const PLACE: &str = concat!(
    include_str!("../../../../tests/commands/two-shots.txt"),
    include_str!("../../../../tests/commands/sounds.txt"),
    r#"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"aa00000000000000000000000000000000000000000000000000000000000000","name":"bricks.png"}}}
"#
);

/// The two shots with their sounds, a picture on one of them, and data in two pieces.
fn world() -> Project {
    let mut files = run_file(&Files::new(), PLACE).unwrap().files;
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/projects/every-field/data");
    for one in std::fs::read_dir(data).unwrap() {
        let path = one.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        files.insert(format!("data/{name}"), std::fs::read(&path).unwrap());
    }
    Project::open(&files).unwrap().0
}

fn texts(json: &Json) -> Vec<Vec<String>> {
    let Is::List(rows) = &json.is else { panic!() };
    let row = |row: &Json| {
        let Is::List(all) = &row.is else { panic!() };
        let text = |one: &Json| match &one.is {
            Is::Text(text) => text.to_string(),
            _ => panic!(),
        };
        all.iter().map(text).collect()
    };
    rows.iter().map(row).collect()
}

#[test]
fn every_file_is_looked_at_once_and_told_by_its_name() {
    let project = world();
    let mut looked = Looked::default();
    let all = texts(&looked.begin(&project));
    let sounds = project.rows.values();
    let sounds = sounds
        .filter(|(_, row)| matches!(row, Row::Sound(_)))
        .count();
    // Two sounds have the same file, and two pieces are data.
    assert_eq!((sounds, all.len()), (2, 4), "{all:?}");
    assert!(all[0][1].ends_with(".wav") && all[1][1].ends_with(".png"));
    assert!(all[2][1].ends_with(".part") && all[2].len() == 2);
    for [asset, path] in all.iter().map(|row| [&row[0], &row[1]]) {
        assert!(path.starts_with(&format!("assets/{}/{asset}.", &asset[..2])));
    }
    let told = |looked: &Looked| -> Vec<(String, Broken)> { looked.wrong(&project, &[]) };

    // What is as it was says nothing.
    for row in &all {
        assert!(!looked.found(&row[0], Some(&row[1]), Ok(&row[0])));
    }
    assert!(told(&looked).is_empty());

    let other = "0".repeat(64);
    let cases = [
        (Ok(&other[..]), "is not what it was"),
        (Err("the disk is gone"), "cannot be read: the disk is gone"),
    ];
    for (sum, why) in cases {
        for row in &all {
            looked.found(&row[0], Some(&row[1]), sum);
        }
        let says = told(&looked);
        assert_eq!(says.len(), 4);
        for ((file, is), (row, name)) in
            says.iter().zip(
                all.iter()
                    .zip(["\"", "\"bricks.png\"", "\"Points\"", "\"Points\""]),
            )
        {
            assert_eq!(file, &row[1]);
            assert!(is.say.contains(why) && is.say.contains(name), "{}", is.say);
            assert!(is.fix.len() > 9 && !is.stops);
        }
        // Whoever told of a file already is not told once more.
        assert_eq!(looked.wrong(&project, &says[1..2]).len(), 3);
    }
    for row in &all {
        assert!(!looked.found(&row[0], None, Err("")));
    }
    let says = told(&looked);
    assert!(
        says.iter().all(|(_, is)| is.say.contains("missing")),
        "{says:?}"
    );

    // Once its file came nothing is wrong with it, and nothing is known of another project.
    assert!(looked.came(&all[0][0]) && !looked.came(&all[0][0]));
    assert_eq!(told(&looked).len(), 3);
    looked.begin(&project);
    assert!(told(&looked).is_empty());
}
