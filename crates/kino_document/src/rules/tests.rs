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
    let (was, back, _) = apply_all(project, changes);
    (was, back)
}

/// The same, and says in which of them only values of parts are different.
fn apply_all(
    project: &mut Project,
    changes: impl IntoIterator<Item = Change>,
) -> (Vec<Was>, Vec<Change>, BTreeSet<Place>) {
    let (mut was, mut back) = (Vec::<Was>::new(), Vec::new());
    let (mut in_parts, mut others) = (BTreeSet::new(), BTreeSet::new());
    for change in changes {
        let at = change.at();
        let before = project.was(&at);
        let is_in_a_part = change.is_in_a_part();
        let Ok(undo) = project.apply(change) else {
            continue;
        };
        let of = if is_in_a_part {
            &mut in_parts
        } else {
            &mut others
        };
        of.insert(at);
        if was.iter().all(|(is, _)| *is != at) {
            was.push((at, before));
        }
        back.insert(0, undo);
    }
    (was, back, &in_parts - &others)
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
        assert!(
            lines_of(&again.broken, &files).iter().all(|n| *n > 0),
            "{line}"
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    for rule in 1..16 {
        let rule = format!("V-{rule:02}");
        let count = TABLE.lines().filter(|line| line.starts_with(&rule)).count();
        // These need a before and an after, or an asset, and the last one has its own table.
        assert!(
            count >= 5 || ["V-03", "V-09", "V-10", "V-15"].contains(&rule.as_str()),
            "{rule}"
        );
    }
}

/// Every key of a layer that covers is looked at, and what comes out between them is not.
#[test]
fn a_key_says_only_what_there_can_be() {
    let camera = "pl_01kdvdna0ce00800000000000c";
    let boxes = "pl_01kdvdna0ae00800000000000a";
    for (id, field, v, mode, is_wrong) in [
        (camera, "body.lens", "0", "over", true),
        (camera, "body.lens", "-10", "add", false),
        (camera, "body.sensor", "[36,0]", "over", true),
        (boxes, "body.params.size", "[1,-1,1]", "over", true),
        (boxes, "body.params.size", "[1,0,1]", "over", false),
        (
            boxes,
            "materials.main.base.specular_roughness",
            "2",
            "over",
            true,
        ),
        (
            boxes,
            "materials.main.base.specular_roughness",
            "1",
            "over",
            false,
        ),
        // It does not have this at all, so nothing uses it.
        (boxes, "body.lens", "0", "over", false),
    ] {
        let mut files = files_of("two-shots");
        let motion = format!(
            r#"{{"format":"motion/11","placement":"{id}","takes":[{{"id":"tk_00000000000000000000000001","range":[0,9],"layers":[{{"id":"ly_00000000000000000000000001","mode":"{mode}","channels":[{{"field":"{field}","keys":[{{"t":0,"v":0.5}},{{"t":705600000,"v":{v}}}]}}]}}]}}]}}"#
        );
        let place = files.keys().find(|path| path.contains("/motion/")).unwrap();
        let place = format!("{}/{id}.json", place.rsplit_once('/').unwrap().0);
        files.insert(place, motion.into_bytes());
        let project = Project::open(&files).unwrap().0;
        let all = &project.broken;
        let path = path_of("takes.0.layers.0.channels.0.keys.1.v");
        let there = all.iter().filter(|one| one.path.starts_with(&path));
        let there = there.filter(|one| one.rule == Rule::Range);
        assert_eq!(
            (there.count(), all.len()),
            (usize::from(is_wrong), usize::from(is_wrong)),
            "{:?}",
            said(all)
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
 | pl_01kdvdna0ae00800000000000a/motion takes.0.layers.1.name "Other" | V-16
 | pl_01kdvdna0ae00800000000000a/motion takes.0.layers.1.locked - & pl_01kdvdna0ae00800000000000a/motion takes.0.layers.1.on false | V-16
 | pl_01kdvdna0ae00800000000000a/motion takes.0.layers [] | V-16
 | pl_01kdvdna0ae00800000000000a/motion takes.0.layers.1.locked - | -
 | pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.path.points.0.p [0,0,0] | -
 | pl_01kdvdna0ae00800000000000a/motion takes.0.name "Fast" | -
 | au_00000000000000000000000002 gain 1 | V-17
 | au_00000000000000000000000001 track "tr_00000000000000000000000001" | V-17
 | fi_01kdvdna01e008000000000001 audio.tracks.0.locked - & au_00000000000000000000000002 gain 1 | V-17
fi_01kdvdna01e008000000000001 audio.tracks.0.locked - | au_00000000000000000000000002 gain 1 | -
 | au_00000000000000000000000001 gain 1 | -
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
        let never = project.check_changed(&was, &BTreeSet::new());
        let rules: BTreeSet<&str> = never.iter().map(|one| one.rule.as_str()).collect();
        let wanted = kino_math::set(Some(rule).filter(|rule| *rule != "-"));
        assert_eq!(rules, wanted, "{line}: {:?}", said(&never));
        assert!(!back.is_empty());
        // Also without the record.
        if rule == "V-03" && first.is_empty()
            || line.contains("order \"b00\" | V-10")
            || line.contains("layers [] | V-16")
        {
            let mut project = every_field();
            let at = was[0].0;
            let (was, _) = apply(&mut project, [Change::Delete { at }]);
            assert!(
                !project.check_changed(&was, &BTreeSet::new()).is_empty(),
                "{line}"
            );
        }
    }
}

/// The last two are about what goes along with what.
const PARTS: [&str; 5] = [
    "en_01kdvdna20e008000000000020 parts.name.size [1,2,3]",
    "en_01kdvdna20e008000000000020 parts.size.kind \"part\"",
    "en_01kdvdna20e008000000000020 parts.new.size [1,1,1]",
    "en_01kdvdna20e008000000000020 parts.name.parent \"size\"",
    "en_01kdvdna20e008000000000020 parts.size {\"parent\":\"new\"}",
];

/// Whatever happens, looking only at what changed finds the same as looking at everything.
#[test]
fn only_what_changed_has_to_be_looked_at() {
    let random = &mut Random::new(7);
    let fine = every_field();
    let lines: Vec<&str> = TABLE.lines().collect();
    let mut project = fine.clone();
    let (mut broke, mut rules, mut undo) = (0, BTreeSet::new(), Vec::<Vec<Change>>::new());
    let mut only_parts = 0;
    for round in 0..2_500 {
        let mut all = Vec::new();
        for _ in 0..=random.below(3) {
            match random.below(6) {
                0 | 1 => all.extend(changes(&fine, &changed(lines[random.below(lines.len())]))),
                2 | 3 => all.extend(undo.pop().unwrap_or_default()),
                4 => all.push(some_change(&project, random)),
                _ => all.extend(changes(&fine, PARTS[random.below(PARTS.len())])),
            }
        }
        all.retain(|one| project.has(one.at()) || !matches!(one, Change::Set { .. }));
        let (was, back, in_parts) = apply_all(&mut project, all);
        only_parts += usize::from(!in_parts.is_empty());
        project.check_changed(&was, &in_parts);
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
    assert!(broke > 250 && rules.len() == 12, "{broke} {rules:?}");
    assert!(only_parts > 20, "{only_parts}");
}

/// The same for each record that goes away and comes back, whatever is wrong with others then.
#[test]
fn what_waited_for_a_record_is_looked_at_when_it_comes_back() {
    let fine = every_field();
    let about_others = |line: &&str| {
        ["V-07", "V-08", "V-13"]
            .iter()
            .any(|is| line.starts_with(is))
    };
    let mut waited = 0;
    for line in TABLE.lines().filter(about_others) {
        let mut project = fine.clone();
        apply(&mut project, changes(&fine, &changed(line)));
        project.check();
        let locations = fine.locations.keys().map(|id| Place::Location(*id));
        for at in fine.pointing().into_iter().chain(locations) {
            let (was, back) = apply(&mut project, [Change::Delete { at }]);
            project.check_changed(&was, &BTreeSet::new());
            waited += usize::from(project.broken.iter().any(|one| one.rule == Rule::There));
            let (was, _) = apply(&mut project, back);
            project.check_changed(&was, &BTreeSet::new());
            let kept = std::mem::take(&mut project.broken);
            project.check();
            assert_eq!(said(&project.broken), said(&kept), "{line}: {at:?}");
        }
    }
    assert!(waited > 100, "{waited}");

    // Nobody says that a pin waits, and it finds what it waited for without its release.
    for (pin, id) in [
        ("0.of {\"entity\":\"ID\"}", "en_00000000000000000000000009"),
        (
            "0.of {\"placement\":\"ID\"}",
            "pl_00000000000000000000000009",
        ),
        ("1.location \"ID\"", "lo_00000000000000000000000009"),
    ] {
        let mut project = fine.clone();
        let shot = "sh_01kdvdna0qe00800000000000q";
        let text = format!(
            "{shot} pins.{} & {shot} pins.{}.release 77",
            pin.replace("ID", id),
            &pin[..1]
        );
        apply(&mut project, changes(&fine, &text));
        project.check();
        assert!(project.broken.is_empty(), "{:?}", said(&project.broken));
        let mut all = fine
            .pointing()
            .into_iter()
            .chain(fine.locations.keys().map(|id| Place::Location(*id)));
        let like = all.find(|at| at.id().starts_with(&id[..3])).unwrap();
        let mut text = String::new();
        fine.record(&like).unwrap().write_line(&mut text);
        let is = read(&text.replace(&like.id(), id), 1).unwrap();
        let at = match like {
            Place::Entity(_) => Place::Entity(EntityId::parse(id).unwrap()),
            Place::Location(_) => Place::Location(LocationId::parse(id).unwrap()),
            Place::Placement(scene, _) => Place::Placement(scene, PlacementId::parse(id).unwrap()),
            _ => panic!("{like:?}"),
        };
        let (was, _) = apply(&mut project, [Change::Create { at, is }]);
        project.check_changed(&was, &BTreeSet::new());
        let found: Vec<Rule> = project.broken.iter().map(|one| one.rule).collect();
        assert_eq!(found, [Rule::Released], "{id}");
    }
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
        // What is off or about some parts does not wait for itself.
        r#"pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.on false & pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.follow.target.placement "pl_01kdvdna0ae00800000000000a""#,
        r#"pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.mask ["armL"] & pl_01kdvdna0ae00800000000000a/motion takes.0.layers.0.position.follow.target.placement "pl_01kdvdna0ae00800000000000a""#,
    ] {
        let mut project = every_field();
        let one = changes(&project, line);
        let (was, back) = apply(&mut project, one);
        assert_eq!(back.len(), line.split(" & ").count(), "{line}");
        // The box has a release that a sun does not have.
        let all: Vec<Broken> = project.check_changed(&was, &BTreeSet::new());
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

/// Two look at what goes along with the other one, one after the other in their own time. Whether
/// they do in the scene is for their clocks to say: these make them wait for each other, and those
/// let them.
#[test]
fn a_clock_says_when_two_wait_for_each_other() {
    const FRAME: i64 = 29_400_000;
    let ids = [
        "pl_000000000000000000000000a1",
        "pl_000000000000000000000000b1",
    ];
    let files = |ranges: [[i64; 2]; 2], clocks: [&str; 2]| {
        let mut all = files_of("two-shots");
        let scene = all.keys().find_map(|path| path.strip_suffix("/scene.json"));
        let scene = scene.unwrap().to_string();
        let mut lines = String::new();
        for (at, id) in ids.into_iter().enumerate() {
            let (other, clock) = (ids[1 - at].replace("1", "2"), clocks[at]);
            let with = id.replace("1", "2");
            for (id, order, rest) in [
                (id, at, format!(r#""label":"{at}!","clock":{clock}"#)),
                (
                    &*with,
                    at + 2,
                    format!(r#""parent":{{"placement":"{id}"}}"#),
                ),
            ] {
                lines += &format!(
                    r#"{{"id":"{id}","entity":"en_01kdvdna05e008000000000005","order":"a{order}7",{rest}}}"#
                );
                lines.push('\n');
            }
            let range = ranges[at].map(|frame| frame * FRAME);
            let motion = format!(
                r#"{{"format":"motion/11","placement":"{id}","takes":[{{"id":"tk_00000000000000000000000001","range":[0,9],"layers":[{{"id":"ly_00000000000000000000000001","facing":{{"spans":[{{"range":{range:?},"at":{{"target":{{"placement":"{other}"}}}}}}]}}}}]}}]}}"#
            );
            all.insert(format!("{scene}/motion/{id}.json"), motion.into_bytes());
        }
        let placements = all.get_mut(&format!("{scene}/placements.jsonl")).unwrap();
        placements.extend(lines.bytes());
        all
    };
    let (shift, hold) = (
        format!(r#"{{"shift":{}}}"#, 5 * FRAME),
        format!(r#"{{"hold":[{{"at":{},"len":{}}}]}}"#, 3 * FRAME, 4 * FRAME),
    );
    let early = format!(r#"{{"shift":{}}}"#, -5 * FRAME);
    let (half, twice) = (r#"{"rate":[1,2]}"#, r#"{"rate":[2,1]}"#);
    let twos = r#"{"step":[{"every":2}]}"#;
    let threes = r#"{"step":[{"every":3}]}"#;
    let (apart, over) = ([[0, 10], [10, 20]], [[0, 10], [5, 15]]);
    for (ranges, clocks, waits) in [
        (apart, ["{}", "{}"], false),
        (apart, [&*shift, "{}"], true),
        (apart, [&*hold, "{}"], true),
        (apart, [half, "{}"], true),
        // In the ninth frame it is still where it was in the eighth.
        ([[0, 9], [9, 20]], ["{}", "{}"], false),
        ([[0, 9], [9, 20]], [twos, "{}"], true),
        (over, ["{}", "{}"], true),
        (over, [&*early, "{}"], false),
        (
            over,
            [
                "{}",
                &*hold.replace(&(4 * FRAME).to_string(), &(6 * FRAME).to_string()),
            ],
            false,
        ),
        (over, [twice, "{}"], false),
        ([[0, 11], [10, 20]], ["{}", "{}"], true),
        ([[0, 11], [10, 20]], ["{}", threes], false),
        // Its own time never comes there.
        (over, ["{}", r#"{"rate":[0,1]}"#], false),
        (over, [r#"{"rate":[0,1]}"#, "{}"], true),
    ] {
        let project = Project::open(&files(ranges, clocks)).unwrap().0;
        let all = said(&project.broken);
        let names = project.broken.iter().any(|one| {
            one.rule == Rule::Cycle && ["0!", "1!"].iter().all(|name| one.say.contains(name))
        });
        assert_eq!(
            (names, all.len()),
            (waits, waits.into()),
            "{ranges:?} {clocks:?}: {all:?}"
        );
        // The same when only the clocks have changed.
        let mut before = Project::open(&files(ranges, ["{}", "{}"])).unwrap().0;
        let sets = ids.into_iter().zip(clocks).map(|(id, clock)| {
            let to = Some(Json::read(clock, 1).unwrap());
            Change::Set {
                at: place(&before, id),
                path: vec![field("clock")],
                to,
            }
        });
        let sets: Vec<_> = sets.collect();
        let (was, _, in_parts) = apply_all(&mut before, sets);
        before.check_changed(&was, &in_parts);
        assert_eq!(said(&before.broken), all, "{ranges:?} {clocks:?}");
    }
}
