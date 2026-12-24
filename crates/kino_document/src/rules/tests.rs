use std::path::Path;

use super::*;
use crate::change::Change;
use crate::tests::{Random, some_change};

#[path = "../../../../tests/broken.rs"]
mod broken;
use broken::{TABLE, changed, changes, path_of, place};

fn files_in(folder: &Path, of: &Path, all: &mut Files) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_in(&path, of, all);
        } else {
            let name = path.strip_prefix(of).unwrap().to_str().unwrap();
            all.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
        }
    }
}

/// One of the projects in `tests/projects`.
fn files_of(name: &str) -> Files {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    let (folder, mut all) = (folder.join(name), Files::new());
    files_in(&folder, &folder, &mut all);
    all
}

fn every_field() -> Project {
    Project::open(&files_of("every-field")).unwrap().0
}

/// Does all of it and says what each was before.
fn apply(
    project: &mut Project,
    changes: impl IntoIterator<Item = Change>,
) -> (Vec<Was>, Vec<Change>) {
    let (mut was, mut back) = (Vec::<Was>::new(), Vec::new());
    for change in changes {
        let at = change.at();
        let before = project.record(&at);
        let Ok(undo) = project.apply(change) else {
            continue;
        };
        if was.iter().all(|(is, _)| *is != at) {
            was.push((at, before));
        }
        back.insert(0, undo);
    }
    (was, back)
}

/// The rule of a line of the table, and where that is broken.
fn found(project: &Project, line: &str) -> (&'static str, Place, Vec<Step>) {
    let row: Vec<&str> = line.split(" | ").collect();
    let (of, path) = match row
        .get(3)
        .map(|found| found.split_once(' ').unwrap_or((row[1], found)))
    {
        Some(found) => found,
        None => (row[1], row[2].split(' ').next().unwrap()),
    };
    let rule = TABLE.lines().find(|line| line.starts_with(row[0])).unwrap();
    (&rule[..4], place(project, of), path_of(path))
}

fn said(all: &[Broken]) -> Vec<String> {
    all.iter()
        .map(|one| {
            format!(
                "{} {:?} {:?}: {}",
                one.rule.as_str(),
                one.at,
                one.path,
                one.say
            )
        })
        .collect()
}

#[test]
fn what_is_wrong_is_found_where_it_is_and_nothing_else() {
    let fine = every_field();
    let mut wrong = Vec::new();
    for line in TABLE.lines() {
        let (changes, (rule, at, path)) = (changes(&fine, &changed(line)), found(&fine, line));
        let mut project = fine.clone();
        let many = changes.len();
        assert_eq!(apply(&mut project, changes).1.len(), many, "{line}");
        project.check();
        let all = &project.broken;
        let here = all.iter().any(|one| (one.at, &one.path) == (at, &path));
        if !here
            || all
                .iter()
                .any(|one| one.rule.as_str() != rule || one.fix.is_empty())
        {
            wrong.push((line, said(all)));
        }
        // The same when it comes out of a file, and nothing of the text is lost.
        let files = project.to_files();
        let again = Project::open(&files).unwrap().0;
        assert_eq!(said(&again.broken), said(all), "{line}");
        assert!(again.held.is_empty() && again.to_files() == files, "{line}");
        assert!(again.lines(&files).iter().all(|n| *n > 0), "{line}");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    for rule in 1..15 {
        let rule = format!("V-{rule:02}");
        let count = TABLE.lines().filter(|line| line.starts_with(&rule)).count();
        // These need a before and an after, or an asset.
        assert!(
            count >= 5 || ["V-03", "V-09", "V-10"].contains(&rule.as_str()),
            "{rule}"
        );
    }
}

#[test]
fn an_asset_is_what_its_name_says() {
    let sum = "ab".to_string() + &"0".repeat(62);
    let other = "cd".to_string() + &"0".repeat(62);
    let rule = |path: String| wrong_asset(&path, &sum).map(|one| (one.rule, one.fix.is_empty()));
    for fine in [
        "assets/ab/SUM.png",
        "assets/ab/SUM",
        "assets/ab/notes.txt",
        "notes/SUM",
        "assets/SUM",
    ] {
        assert_eq!(rule(fine.replace("SUM", &sum)), None, "{fine}");
    }
    let wrong = [
        format!("assets/cd/{sum}.png"),
        format!("assets/cd/{other}.png"),
        format!("assets/ab/{other}.png"),
        format!("assets/x/{sum}"),
        format!("assets/cd/{other}.tar.gz"),
    ];
    assert!(
        wrong
            .into_iter()
            .all(|path| rule(path) == Some((Rule::Asset, false)))
    );
}

/// What only a before and an after can show: what is changed first, then what, and the rule.
const NEVER: &str = r#"
 | pl_01kdvdna09e008000000000009 at.s [1,1,1] | V-03
 | pl_01kdvdna09e008000000000009 entity "en_01kdvdna05e008000000000005" | V-03
 | pl_01kdvdna09e008000000000009 pinned false & pl_01kdvdna09e008000000000009 at.p [0,1,0] | V-03
 | pl_01kdvdna09e008000000000009 order "b00" | V-03
pl_01kdvdna0ae00800000000000a pinned true | pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.path.points.0.p [0,0,0] | V-03
 | pl_01kdvdna09e008000000000009 pinned false | -
 | pl_01kdvdna09e008000000000009 label "Lawn" | -
 | sh_01kdvdna0pe00800000000000p order "b00" | V-10
 | sh_01kdvdna0pe00800000000000p off true | V-10
 | sh_01kdvdna0pe00800000000000p length 5 | -
fi_01kdvdna01e008000000000001 lock.what - | sh_01kdvdna0pe00800000000000p length 5 | V-10
fi_01kdvdna01e008000000000001 lock.what ["moment"] | sh_01kdvdna0pe00800000000000p skip 5 | V-10
fi_01kdvdna01e008000000000001 lock.what ["speeds"] | sh_01kdvdna0qe00800000000000q time.0.rate [1,3] | V-10
fi_01kdvdna01e008000000000001 lock.what ["camera"] | sh_01kdvdna0pe00800000000000p camera "pl_01kdvdna0de00800000000000d" | V-10
fi_01kdvdna01e008000000000001 lock - | sh_01kdvdna0pe00800000000000p order "b00" | -
 | fi_01kdvdna01e008000000000001 retiredNumbers [] | V-11
 | en_01kdvdna20e008000000000020 releases.0.hash "ff" | V-13
 | en_01kdvdna20e008000000000020 releases [] | V-13
 | en_01kdvdna20e008000000000020 releases.0.note "new" | -
en_01kdvdna20e008000000000020 releases [{"number":1,"hash":"a"},{"number":1,"hash":"b"},{"number":0,"hash":"c"}] | en_01kdvdna20e008000000000020 releases [{"number":2,"hash":"b"}] | -
en_01kdvdna20e008000000000020 releases [{"number":1,"hash":"a"},{"number":0,"hash":"c"}] | en_01kdvdna20e008000000000020 releases.1.number 1 | V-13
 | ed_00000000000000000000000001 name "Other" | V-13
 | re_00000000000000000000000001 seed 8 | V-13
 | re_00000000000000000000000001 stars 1 | -
 | re_00000000000000000000000001 keep false | -
"#;

#[test]
fn what_must_stay_is_compared_with_before() {
    let fine = every_field();
    for line in NEVER.trim_matches('\n').lines() {
        let [first, then, rule] = line.split('|').map(str::trim).collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let mut project = fine.clone();
        if !first.is_empty() {
            apply(&mut project, changes(&fine, first));
        }
        project.check();
        let (was, back) = apply(&mut project, changes(&fine, then));
        let never = project.check_changed(&was);
        let rules: BTreeSet<&str> = never.iter().map(|one| one.rule.as_str()).collect();
        let wanted = kino_math::set(Some(rule).filter(|rule| *rule != "-"));
        assert_eq!(rules, wanted, "{line}: {:?}", said(&never));
        assert!(!back.is_empty());
        // Also without the record.
        if rule == "V-03" && first.is_empty() || line.contains("order \"b00\" | V-10") {
            let mut project = every_field();
            let at = was[0].0;
            let (was, _) = apply(&mut project, [Change::Delete { at }]);
            assert!(!project.check_changed(&was).is_empty(), "{line}");
        }
    }
}

/// Whatever happens, looking only at what changed finds the same as looking at everything.
#[test]
fn only_what_changed_has_to_be_looked_at() {
    let random = &mut Random::new(7);
    let fine = every_field();
    let lines: Vec<&str> = TABLE.lines().collect();
    let mut project = fine.clone();
    let (mut broke, mut rules, mut undo) = (0, BTreeSet::new(), Vec::<Vec<Change>>::new());
    for round in 0..10_000 {
        let mut all = Vec::new();
        for _ in 0..=random.below(3) {
            match random.below(5) {
                0 | 1 => all.extend(changes(&fine, &changed(lines[random.below(lines.len())]))),
                2 | 3 => all.extend(undo.pop().unwrap_or_default()),
                _ => all.push(some_change(&project, random)),
            }
        }
        all.retain(|one| project.has(one.at()) || !matches!(one, Change::Set { .. }));
        let (was, back) = apply(&mut project, all);
        project.check_changed(&was);
        undo.push(back);
        let kept = std::mem::take(&mut project.broken);
        project.check();
        assert_eq!(said(&project.broken), said(&kept), "{round}: {:?}", was);
        assert!(project.broken == kept, "{round}");
        broke += usize::from(!kept.is_empty());
        rules.extend(kept.iter().map(|one| one.rule));
        if undo.len() > 40 {
            (project, undo) = (fine.clone(), Vec::new());
        }
    }
    assert!(broke > 1_000 && rules.len() == 11, "{broke} {rules:?}");
}

fn opened(files: &Files) -> Project {
    let (project, _) = Project::open(files).unwrap();
    assert!(project.held.is_empty(), "{:?}", project.held);
    project
}

/// What is no mistake, or is one that people have to be able to make.
#[test]
fn what_only_looks_wrong_is_left_alone() {
    for line in [
        r#"cp_00000000000000000000000001 anchor {"to":"shot","of":"sh_00000000000000000000000009"}"#,
        r#"nt_00000000000000000000000002 anchor {"to":"shot","of":"sh_00000000000000000000000009","lost":true}"#,
        r#"pl_01kdvdna0be00800000000000b at.p [0,900,0]"#,
        r#"pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.path.points.1.t 705600"#,
        r#"sh_01kdvdna0pe00800000000000p camera -"#,
        r#"sh_01kdvdna0pe00800000000000p time [{"u":0,"t":0,"rate":[-2,1]}]"#,
        r#"sh_01kdvdna0pe00800000000000p time [{"u":0,"t":0,"rate":[0,1]}]"#,
        r#"pl_01kdvdna0ae00800000000000a entity "en_01kdvdna12e008000000000012""#,
        r#"sc_01kdvdna02e008000000000002 sky.sun "pl_00000000000000000000000009""#,
        r#"pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.follow.target {"placement":"pl_01kdvdna0be00800000000000b","part":"nose"}"#,
        r#"pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.follow.target {"placement":"pl_00000000000000000000000009"}"#,
        r#"pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.path.points []"#,
        r#"tn_00000000000000000000000001 before "sh_00000000000000000000000009""#,
        r#"ss_00000000000000000000000002 number "2B""#,
        r#"en_01kdvdna20e008000000000020 edits.0.slot "later""#,
        r#"sh_01kdvdna0re00800000000000r scene -"#,
        r#"pl_01kdvdna0be00800000000000b at.q [0,0,0.6,0.8000001]"#,
        r#"sh_01kdvdna0pe00800000000000p kind "later""#,
    ] {
        let mut project = every_field();
        let one = changes(&project, line);
        let (was, back) = apply(&mut project, one);
        assert_eq!(back.len(), 1, "{line}");
        // The box has a release that a sun does not have.
        let all: Vec<Broken> = project.check_changed(&was);
        let left = project
            .broken
            .iter()
            .filter(|one| one.rule != Rule::Released);
        assert!(
            all.is_empty() && left.count() == 0,
            "{line}: {:?}",
            said(&project.broken)
        );
    }
}

/// A damaged line is written back as it was, whatever is done to the others.
#[test]
fn what_cannot_be_read_stays_in_its_file() {
    let fine = Project::open(&every_field().to_files())
        .unwrap()
        .0
        .to_files();
    let find = |end: &str| {
        fine.keys()
            .find(|path| path.ends_with(end))
            .unwrap()
            .clone()
    };
    let (shots, boxes) = (
        find("01/shots.jsonl"),
        find("sc_01kdvdna02e008000000000002/placements.jsonl"),
    );
    let entity = find("en_01kdvdna04e008000000000004.json");
    for (path, from, to) in [
        (&shots, "\"001-0010\"", "10"),
        (&shots, "\"001-0010\",", "\"001-0010\""),
        (&boxes, "[3,1,-4]", "[3,1e999,-4]"),
        (
            &boxes,
            "pl_01kdvdna0be00800000000000b\",\"entity",
            "pl_01kdvdna0ae00800000000000a\",\"entity",
        ),
        (
            &boxes,
            "{\"id\":\"pl_01kdvdna0b",
            "  {\"id\":\"pl_01kdvdna0b",
        ),
        (&entity, "\"kind\"", "\"kid\""),
        (&entity, "{", "[{"),
    ] {
        let mut files = fine.clone();
        let text = String::from_utf8(files[path].clone())
            .unwrap()
            .replacen(from, to, 1);
        assert_ne!(text.as_bytes(), files[path], "{from}");
        files.insert(path.clone(), text.into());
        let (mut project, _) = Project::open(&files).unwrap();
        let spaces = to.starts_with(' ');
        assert_eq!(project.held.len(), usize::from(!spaces), "{to}");
        let one = changes(&project, "pl_01kdvdna0ce00800000000000c label \"Other\"");
        assert_eq!(apply(&mut project, one).1.len(), 1);
        let after = project.to_files();
        assert!(project.held.iter().all(|held| {
            after[path]
                .windows(held.bytes.len())
                .any(|part| part == held.bytes)
        }));
        // Of all lines only the one that was changed is another one.
        let lines = |files: &Files| -> BTreeSet<Vec<u8>> {
            let all = files
                .values()
                .flat_map(|bytes| bytes.split(|byte| *byte == b'\n'));
            kino_math::set(all.map(|line| line.trim_ascii().to_vec()))
        };
        assert_eq!(lines(&files).difference(&lines(&after)).count(), 1, "{to}");
        project.check();
        let again = Project::open(&after).unwrap().0;
        assert_eq!(
            (&again.held, said(&again.broken)),
            (&project.held, said(&project.broken)),
            "{to}"
        );
        assert!(again.to_files() == after, "{to}");
        // Nothing is written over it.
        let held: Vec<Held> = project
            .held
            .iter()
            .filter(|held| !held.twin)
            .cloned()
            .collect();
        if let Some(id) = held
            .first()
            .and_then(|held| held.id.as_ref())
            .filter(|_| path != &shots)
        {
            let is = every_field();
            let at = is.place(id).unwrap();
            let is = is.record(&at).unwrap();
            assert!(project.apply(Change::Create { at, is }).is_err(), "{to}");
        }
    }
}

#[test]
fn nothing_is_wrong_with_what_people_made() {
    for name in [
        "by-hand",
        "colors",
        "eight-placed",
        "every-field",
        "two-shots",
    ] {
        let project = opened(&files_of(name));
        assert!(
            project.broken.is_empty(),
            "{name}: {:?}",
            said(&project.broken)
        );
    }
}
