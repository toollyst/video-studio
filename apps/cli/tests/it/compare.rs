//! `kino compare`. Of light there is a second way in tests, which nobody gets.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use kino_media::read_png;

use crate::pictures::{answer, has_card, kino, said};
use crate::{fresh, root, run};

const FIRST: &str = "sh_01kdvdna0pe00800000000000p";

fn points(file: &Path) -> Vec<u8> {
    read_png(Cursor::new(fs::read(file).unwrap())).unwrap().2
}

#[test]
fn it_says_which_shots_would_look_different_and_shows_them() {
    let folder = fresh("compare");
    if !has_card(&folder) {
        return;
    }
    let text = answer(&folder, "compare {} --calc light=2 --look draft -o out");
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert_eq!(lines[2], "2 of 2 shots would look different");
    let far = |line: &str| line.split_whitespace().nth(1).unwrap().parse::<f64>();
    let (most, less) = (far(lines[0]).unwrap(), far(lines[1]).unwrap());
    assert!(most >= less && less > 0.01, "{text}");
    // Of each shot the frame that changes most, before and after.
    let mut all: Vec<_> = fs::read_dir(folder.join("out")).unwrap().collect();
    assert_eq!(all.len(), 4);
    all.sort_by_key(|one| one.as_ref().unwrap().file_name());
    for [after, before] in all.as_chunks::<2>().0 {
        let [after, before] = [after, before].map(|one| one.as_ref().unwrap().path());
        let named = |path: &Path, end: &str| path.to_str().unwrap().ends_with(end);
        assert!(named(&after, "-light-2.png") && named(&before, "-now.png"));
        assert_ne!(points(&after), points(&before));
    }

    let one = "compare {} --calc light=2 --shots 001-0020 --look draft";
    let text = answer(&folder, one);
    assert!(text.starts_with("001-0020  "), "{text}");
    assert!(text.ends_with("1 of 1 shots would look different\n"));
    let same = answer(&folder, "compare {} --calc light=1 --look draft");
    assert!(same.ends_with("\n0 of 2 shots would look different\n"));
}

#[test]
fn a_shot_that_keeps_its_own_way_is_told() {
    let folder = fresh("compare-own");
    if !has_card(&folder) {
        return;
    }
    let own = format!("shot.setCalc {{\"shot\":\"{FIRST}\",\"name\":\"light\",\"to\":2}}\n");
    let project = folder.join("project");
    copy(&root().join("tests/projects/two-shots"), &project);
    fs::write(folder.join("own.txt"), own).unwrap();
    let (number, why) = run(&project, &folder.join("own.txt"));
    assert_eq!(number, 0, "{why}");
    let text = answer(&folder, "compare project --calc light=2 --look draft");
    let first = text.lines().find(|line| line.starts_with("001-0010"));
    let first = first.unwrap();
    assert!(first.starts_with("001-0010  0.0000"), "{first}");
    assert!(first.contains("has light 2 for itself"), "{first}");
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for one in fs::read_dir(from).unwrap() {
        let one = one.unwrap();
        let to = to.join(one.file_name());
        if one.path().is_dir() {
            copy(&one.path(), &to);
        } else {
            fs::copy(one.path(), to).unwrap();
        }
    }
}

#[test]
fn what_cannot_be_compared_is_told() {
    let folder = fresh("compare-wrong");
    for (words, part) in [
        ("compare {}", "--calc light=2"),
        ("compare {} --calc light", "--calc light=2"),
        ("compare {} --calc light=x", "--calc light=2"),
        ("compare {} --calc light=2 --shots 7", "7"),
    ] {
        let (number, answer, beside) = said(&mut kino(&folder, words));
        assert_ne!(number, 0, "{words}");
        assert!(answer.is_empty() && beside.contains(part), "{beside}");
    }
    if !has_card(&folder) {
        return;
    }
    for (words, part) in [
        ("compare {} --calc light=9", "1, 2"),
        ("compare {} --calc path=1", "light"),
    ] {
        let (number, _, beside) = said(&mut kino(&folder, words));
        assert_ne!(number, 0, "{words}");
        assert!(beside.contains(part), "{beside}");
    }
}
