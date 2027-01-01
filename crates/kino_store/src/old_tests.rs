//! Projects that an older or a newer version wrote.

use kino_document::Json;

use super::*;
use crate::recover::ASKED;

/// Made by the first version: a project with a box in it.
const OLD: [(&str, &str); 2] = [
    (
        "entities/en_01kdvdna01e008000000000001.json",
        r#"{
  "format": "entity/1",
  "id": "en_01kdvdna01e008000000000001",
  "name": "Box",
  "order": "a0",
  "kind": "shape",
  "category": "prop",
  "body": {"shape":"box"}
}
"#,
    ),
    (
        "project.json",
        "{\n  \"format\": \"project/1\",\n  \"name\": \"Old\"\n}\n",
    ),
];
/// Its journal, with two commands that are in these files and five more that are not.
const OLD_JOURNAL: &str = include_str!("journal.1.txt");
const RENAME: &str = r#"{"name":"Later"}"#;

fn old(journal: &str) -> Files {
    let all = OLD.into_iter().chain([(JOURNAL, journal)]);
    let all = all.map(|(path, text)| (path.to_string(), text.as_bytes().to_vec()));
    all.filter(|(_, bytes)| !bytes.is_empty()).collect()
}

/// The same file with a number that is not there yet.
fn newer(bytes: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    let at = text.find("\"format\"").unwrap();
    let from = at + text[at..].find('/').unwrap() + 1;
    let to = from + text[from..].find('"').unwrap();
    format!("{}99{}", &text[..from], &text[to..]).into_bytes()
}

/// Opens and closes it. It has to be the same afterwards, to the last byte.
fn only_looked_at(files: &Files) -> Life<Memory> {
    let mut life = Life::new(Memory::new(files.clone()));
    let done = life.run("project.rename", RENAME);
    let read_only = life.project.read_only().is_some();
    assert_eq!((done, read_only), (Ok(()), true));
    life.rest();
    life.store.close(&life.project).unwrap();
    assert!(life.store.disk().take_writes().is_empty());
    assert!(life.files() == *files);
    life
}

#[test]
fn nothing_is_written_where_a_newer_version_was() {
    let files = two_shots();
    for (path, bytes) in &files {
        let mut files = files.clone();
        files.insert(path.clone(), newer(bytes));
        let life = only_looked_at(&files);
        let why = life.project.read_only().unwrap();
        assert!(why.contains(path.as_str()) && why.contains("/99"), "{why}");
    }

    let mut life = Life::new(Memory::default());
    life.text(TWO_SHOTS);
    life.rest();
    let mut files = life.files();
    let begin = Is::Object(vec![(
        "format".into(),
        Is::Text("journal/99".into()).into(),
    )]);
    files.insert(JOURNAL.into(), line(&begin.into()));
    let why = only_looked_at(&files).project.read_only().unwrap();
    assert!(why.contains("the last commands may be missing"), "{why}");
}

#[test]
fn not_even_what_the_journal_still_holds_is_written_there() {
    // Any other project with this journal gets its last five commands into the files.
    let mut same = Life::new(Memory::new(old(OLD_JOURNAL)));
    assert!(!same.store.disk().take_writes().is_empty());
    for (path, _) in OLD {
        let mut files = old(OLD_JOURNAL);
        files.insert(path.into(), newer(&files[path]));
        let life = only_looked_at(&files);
        let why = life.project.read_only().unwrap();
        assert!(why.contains(path) && why.contains("/99"), "{why}");
    }
}

#[test]
fn only_the_first_line_of_a_journal_is_asked_about_formats() {
    let asked = [2, 200].map(|commands| {
        let mut life = Life::new(Memory::default());
        for n in 0..commands {
            let name = format!(r#"{{"name":"{n}"}}"#);
            life.run("project.rename", &name).unwrap();
        }
        let files = life.files();
        assert!(files[JOURNAL].split(|byte| *byte == b'\n').count() > commands);
        let before = ASKED.get();
        assert_eq!(
            look(&Memory::new(files)).unwrap().history.last(),
            commands as u64
        );
        ASKED.get() - before
    });
    assert_eq!(asked[0], asked[1]);
}

#[test]
fn a_copy_in_another_place_is_new_from_the_beginning() {
    // Such as one from a folder that a browser can only read.
    let (project, _) = Project::open(&old("")).unwrap();
    let stays = Life::new(Memory::new(old(""))).project;
    for (mut project, says_so) in [(project, true), (stays, false)] {
        let (mut store, _) = Store::open(Memory::default(), &project).unwrap();
        store.begin(&mut project, &mut History::default()).unwrap();
        let files: Files = store.disk().clone().into();
        let text = std::str::from_utf8(&files["project.json"]).unwrap();
        assert!(text.contains("\"project/5\"") && !files.keys().any(|path| path.contains("/old/")));
        // After it had a place already, that is about something that was left.
        let formats = &project.formats;
        assert_eq!((formats.here, !formats.raised.is_empty()), (false, says_so));
    }
}

#[test]
fn a_file_nobody_knows_stays_as_it_is() {
    let mut files = two_shots();
    files.insert("wonders/a.json".into(), b"{\"format\":\"wonder/3\"}".into());
    let mut life = Life::new(Memory::new(files.clone()));
    life.run("project.rename", RENAME).unwrap();
    life.rest();
    let now = life.files();
    assert_eq!(life.project.read_only(), None);
    assert_ne!(now["project.json"], files["project.json"]);
    files.insert("project.json".into(), now["project.json"].clone());
    assert!(records(now) == files);
}

#[test]
fn the_first_change_makes_old_files_new_and_keeps_them() {
    let before = old("");
    let mut life = Life::new(Memory::new(before.clone()));
    life.rest();
    life.store.close(&life.project).unwrap();
    assert!(life.store.disk().take_writes().is_empty());
    assert!(life.project.formats.here && !life.project.formats.raised.is_empty());

    // Not even the one that a command is about has to be the old one.
    let args = r#"{"entity":"en_01kdvdna01e008000000000001","name":"Crate"}"#;
    life.run("entity.rename", args).unwrap();
    life.rest();
    let writes = life.store.disk().take_writes();
    let now = life.files();
    let kept = ".history/old/project-1/project.json";
    assert_eq!(now[kept], before["project.json"]);
    let old = |path: &&String| path.contains("/old/");
    assert_eq!(now.keys().filter(old).count(), before.len());
    let text = String::from_utf8(now["project.json"].clone()).unwrap();
    assert!(text.contains("\"project/5\"") && text.contains("\"calc\""));
    life.again();
    assert!(life.project.formats.raised.is_empty());

    // Wherever the power goes, the old one is there: as it was, or kept.
    let states = [records(before.clone()), records(now)];
    let mut opened = states[0].clone();
    opened.insert("project.json".into(), states[1]["project.json"].clone());
    let (path, text) = OLD[0];
    let text = text.replace("entity/1", "entity/12");
    let text = text.replace("  \"kind\": \"shape\",\n", "").replace(
        r#""body": {"shape":"box"}"#,
        r#""parts": {
    "main": {"kind":"shape","body":{"shape":"box"}}
  }"#,
    );
    opened.insert(path.into(), text.into_bytes());
    let mut dice = Dice(5);
    for point in 0..writes.len() {
        for _ in 0..20 {
            let mut computer = Computer::new(&before);
            writes[..point]
                .iter()
                .for_each(|write| computer.write(write));
            let left = computer.cut(&writes[point], &mut dice);
            let all = [left.get("project.json"), left.get(kept)];
            assert!(all.contains(&Some(&before["project.json"])), "{point}");
            let found = look(&Memory::new(left)).unwrap();
            assert_eq!(found.outside, Vec::<String>::new(), "{point}");
            // What was read of the old one is written as a new one.
            let is_one = [&opened, &states[1]].contains(&&found.project.to_files());
            assert!(is_one, "{point}");
        }
    }
}

#[test]
fn what_an_older_version_did_last_is_still_there() {
    let mut life = Life::new(Memory::new(old(OLD_JOURNAL)));
    let name = |life: &Life<Memory>| life.project.settings.name.clone();
    assert_eq!((name(&life).as_str(), life.history.last()), ("Older", 7));
    assert_eq!(life.project.motions.len(), 1);
    let files = life.files();
    let head = |files: &Files| {
        let text = std::str::from_utf8(&files[JOURNAL]).unwrap();
        text.lines().next().unwrap().to_string()
    };
    assert!(head(&files).contains("\"journal/3\""), "{}", head(&files));
    // The path that it began in there is one of today.
    let motion = files.iter().find(|(path, _)| path.contains("/motion/"));
    let motion = std::str::from_utf8(motion.unwrap().1).unwrap();
    assert!(motion.contains("\"motion/13\""), "{motion}");
    let kept = ".history/old/project-1/project.json";
    assert_eq!(files[kept], OLD[1].1.as_bytes());

    // Everything can be taken back, and done again.
    let whole = life.project.to_files();
    for _ in 0..5 {
        life.run("history.undo", "{}").unwrap();
    }
    assert_eq!(name(&life), "Old");
    assert!(life.project.scenes.is_empty() && life.project.motions.is_empty());
    life.go_to(7);
    assert!(life.project.to_files() == whole);
    life.run("project.rename", RENAME).unwrap();
    life.again();
    assert_eq!((name(&life).as_str(), life.history.last()), ("Later", 8));
    assert_eq!(life.history.done().len(), 8);
    assert!(head(&life.files()).contains("\"journal/3\""));
}

/// Made by the version before data had pieces: five commands that are in no file yet.
const SECOND_JOURNAL: &str = include_str!("journal.2.txt");
const SECOND_PROJECT: &str = r#"{
  "format": "project/2",
  "name": "Two",
  "calc": {"path":1,"progress":1,"facing":1,"layers":1,"evalOrder":1,"expr":1}
}
"#;

#[test]
fn a_journal_from_before_there_were_pieces_goes_on() {
    let files = [("project.json", SECOND_PROJECT), (JOURNAL, SECOND_JOURNAL)];
    let files = files.map(|(path, text)| (path.to_string(), text.as_bytes().to_vec()));
    let mut life = Life::new(Memory::new(files.into()));
    assert_eq!(life.project.settings.name, "Older");
    assert_eq!(
        (life.project.placements.len(), life.history.done().len()),
        (1, 6)
    );
    let whole = life.project.to_files();
    let head = |files: &Files| {
        let text = String::from_utf8(files[JOURNAL].clone()).unwrap();
        let (_, first) = text.lines().next().unwrap().split_once(' ').unwrap();
        first.to_string()
    };
    assert!(head(&life.files()).contains("\"journal/3\""));

    // The same one as the version before leaves it when all is in the files. Only looking at it
    // changes nothing.
    let mut files = life.files();
    let first = head(&files);
    let second = first
        .replace("journal/3", "journal/2")
        .replace("\"data\":1,", "");
    assert_eq!(first.len(), second.len() + "\"data\":1,".len());
    let text = String::from_utf8(files[JOURNAL].clone()).unwrap();
    let (_, rest) = text.split_once('\n').unwrap();
    let journal = [
        line(&Json::read(&second, 1).unwrap()),
        rest.as_bytes().to_vec(),
    ]
    .concat();
    files.insert(JOURNAL.into(), journal);
    let mut life = Life::new(Memory::new(files.clone()));
    life.rest();
    assert!(life.store.disk().take_writes().is_empty() && life.files() == files);
    assert!(life.project.to_files() == whole);

    let parts = r#"[{"hash":"HASH","bytes":13,"full":12}]"#.replace("HASH", &sum(b"a"));
    let data = format!(r#"{{"id":"da_01kdvdna01e008000000000001","name":"A","parts":{parts}}}"#);
    life.run("data.create", &data).unwrap();
    assert!(head(&life.files()).contains("\"journal/3\""));
    life.again();
    assert_eq!((life.project.data.len(), life.history.done().len()), (1, 7));
    for _ in 0..7 {
        life.run("history.undo", "{}").unwrap();
    }
    assert_eq!(life.project.settings.name, "");
    assert!(life.project.scenes.is_empty() && life.project.data.is_empty());
}

/// A photo that was turned by hand last, and nobody had saved it yet.
#[test]
fn a_picture_of_an_older_journal_is_not_turned_again() {
    let photo = r#"{"main":{"maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","name":"a.jpg","turn":-90}}}}"#;
    let said = r#"{\"name\":\"entity.setMaterial\",\"args\":{},\"by\":\"script\"}"#;
    let set = |is| format!(r#"[["set","en_01kdvdna01e008000000000001",["materials"],{is}]]"#);
    let (to, back) = (set(photo), set("{}"));
    let step = format!(r#"{{"n":3,"step":3,"said":"{said}","do":{to},"back":{back}}}"#);
    let mut journal: String = OLD_JOURNAL.split_inclusive('\n').take(3).collect();
    let step = line(&Json::read(&step, 1).unwrap());
    journal += std::str::from_utf8(&step).unwrap();

    let found = look(&Memory::new(old(&journal))).unwrap();
    assert_eq!((found.missed, found.history.done().len()), (0, 3));
    let mut life = Life::new(Memory::new(old(&journal)));
    let map = |life: &Life<Memory>| {
        let entity = life.project.entities.values().next().unwrap();
        let map = entity.materials.get("main")?.maps.get("base_color")?;
        Some((map.way, *map.turn.fixed().unwrap()))
    };
    assert_eq!(map(&life), Some((1, -90.0)));
    let kept = ".history/old/entity-1/entities/en_01kdvdna01e008000000000001.json";
    assert_eq!(life.files()[kept], OLD[0].1.as_bytes());
    life.run("history.undo", "{}").unwrap();
    assert_eq!(map(&life), None);
    life.run("history.redo", "{}").unwrap();
    life.rest();
    life.again();
    assert_eq!(map(&life), Some((1, -90.0)));
}

#[test]
fn steps_that_cannot_be_read_any_more_are_counted_and_kept() {
    // As if a scene had once been written in a way that no step can bring up to now.
    let (begin, rest) = OLD_JOURNAL.split_once('\n').unwrap();
    let (_, json) = begin.split_once(' ').unwrap();
    let other = r#""format":"journal/2","formats":{"scene":0}"#;
    let json = json.replacen(r#""format":"journal/1""#, other, 1);
    let mut journal = line(&Json::read(&json, 1).unwrap());
    journal.extend(rest.bytes());
    let files = old(std::str::from_utf8(&journal).unwrap());

    let found = look(&Memory::new(files.clone())).unwrap();
    assert_eq!((found.missed, found.history.done().len()), (5, 0));
    let mut life = Life::new(Memory::new(files));
    assert_eq!(life.project.settings.name, "Old");
    assert_eq!(life.project.entities.len(), 1);
    life.run("project.rename", RENAME).unwrap();
    life.rest();
    assert_eq!(life.files()[".history/old/journal"], journal);
    life.again();
    assert_eq!(life.history.done().len(), 1);
}

#[test]
fn another_way_of_calculating_is_a_step_like_any_other() {
    let mut life = Life::new(Memory::new(two_shots()));
    let way = |to: u32| format!(r#"{{"name":"progress","to":{to}}}"#);
    life.run("project.rename", r#"{"name":"Before"}"#).unwrap();
    life.run("project.setCalc", &way(2)).unwrap();
    life.run("project.rename", RENAME).unwrap();
    life.again();
    let is = |life: &Life<Memory>| life.project.settings.calc.is("progress");
    assert_eq!((is(&life), life.history.done().len()), (2, 3));
    life.run("history.undo", "{}").unwrap();
    life.run("history.undo", "{}").unwrap();
    life.again();
    assert_eq!((is(&life), life.history.done().len()), (1, 1));
    assert_eq!(life.project.settings.name, "Before");
}

/// Any field could once have any number, and that stands in a journal. What was done after it is
/// not lost.
#[test]
fn a_number_that_nothing_can_have_in_a_journal_stops_nothing() {
    let sun = "en_01kdvdna01e008000000000001";
    let mut life = Life::new(Memory::default());
    let body = r#""body":{"shape":"sun","params":{"power":5}}"#;
    let new = format!(r#"{{"id":"{sun}","name":"Sun","kind":"light",{body}}}"#);
    let power = format!(
        r#"{{"of":"{sun}","path":["parts","main","body"],"to":{{"shape":"sun","params":{{"power":4}}}}}}"#
    );
    for (name, args) in [
        ("entity.create", &*new),
        ("value.set", &power),
        ("project.rename", RENAME),
    ] {
        life.run(name, args).unwrap();
    }
    let mut files = life.files();
    let journal = String::from_utf8(files[JOURNAL].clone()).unwrap();
    let lines = journal.lines().map(|text| {
        let (_, text) = text.split_once(' ').unwrap();
        let text = text.replace(r#"{"power":4}"#, r#"{"power":-1}"#);
        line(&Json::read(&text, 1).unwrap())
    });
    let written = lines.collect::<Vec<_>>().concat();
    assert_ne!(written, journal.into_bytes());
    files.insert(JOURNAL.into(), written);

    let mut life = Life::new(Memory::new(files));
    let broken = |life: &Life<_>| {
        let all = life.project.broken().iter();
        all.map(|one| one.name).collect::<Vec<_>>()
    };
    assert_eq!(life.project.settings.name, "Later");
    assert_eq!((broken(&life), life.history.last()), (vec!["power"], 3));
    for (name, args, wrong) in [
        ("value.set", &*power, false),
        ("history.undo", "{}", true),
        ("history.undo", "{}", true),
        ("history.undo", "{}", false),
        ("history.redo", "{}", true),
    ] {
        life.run(name, args).unwrap();
        assert_eq!(broken(&life).is_empty(), !wrong, "{name}");
    }
    life.again();
    assert_eq!(broken(&life), ["power"]);
}
