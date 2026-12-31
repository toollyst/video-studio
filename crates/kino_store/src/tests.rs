use std::collections::BTreeSet;
use std::path::Path;

use kino_commands::{About, Args, Envelope, History, Shape, about, names, run_text};
use kino_document::{Files, Given, Is, Project};

pub use self::random::Dice;
use self::random::{envelope, some_command};
use crate::cut::Computer;
use crate::disk::{Disk, Listing, Result};
use crate::journal::{JOURNAL, NEW, line};
use crate::*;

// The tests here need only a part of it.
#[path = "lost_tests.rs"]
mod lost_tests;
#[path = "old_tests.rs"]
mod old_tests;
#[path = "../examples/strokes/painter.rs"]
mod painter;
#[path = "parts_tests.rs"]
mod parts_tests;
#[allow(dead_code)]
#[path = "../../kino_commands/src/tests/random.rs"]
mod random;

/// Somebody who works on a project, and all that was written down about it.
struct Life<D: Disk> {
    store: Store<D>,
    project: Project,
    history: History,
    now: u64,
    /// The project after every command that changed it. The first one is from before.
    states: Vec<Files>,
    /// Whether it writes these down. In a large project that takes longer than all the rest.
    remembers: bool,
}

impl<D: Disk> Life<D> {
    fn new(disk: D) -> Self {
        let (store, found) = Store::open(disk, &Project::default()).unwrap();
        Self {
            store,
            project: found.project,
            history: found.history,
            now: 0,
            states: vec![found.files],
            remembers: true,
        }
    }

    /// Runs commands that are all possible.
    fn text(&mut self, text: &str) {
        let files = self.project.to_files();
        let (project, history) = (&mut self.project, &mut self.history);
        let after = |_, project: &Project, history: &mut History| {
            if self.remembers {
                self.states.push(project.to_files());
            }
            self.store.keep(history)?;
            self.store.sync()
        };
        run_text(project, history, &files, text, after).unwrap();
    }

    fn run(&mut self, name: &str, args: &str) -> Result<()> {
        let said = Envelope::read(&envelope(&self.project, name, args)).unwrap();
        let said = Envelope {
            when: Some(7),
            ..said
        };
        let done = self.history.run(&mut self.project, said);
        if done.is_ok_and(|touched| !touched.is_empty()) && self.remembers {
            self.states.push(self.project.to_files());
        }
        self.store.keep(&mut self.history)?;
        self.store.sync()
    }

    fn go_to(&mut self, step: u64) {
        self.run("history.goTo", &format!(r#"{{"step":{step}}}"#))
            .unwrap();
    }

    /// Without a film or a scene there is not much else to do than to rename the project.
    fn something(&mut self, dice: &mut Dice) -> Result<()> {
        let rename = ("project.rename", format!(r#"{{"name":"{}"}}"#, dice.next()));
        let (name, args) = some_command(&self.project, dice).unwrap_or(rename);
        self.run(name, &args)
    }

    fn anything(&mut self, dice: &mut Dice) -> Result<()> {
        let steps = self.history.last();
        match dice.below(12) {
            0 | 1 => self.run("history.undo", "{}"),
            2 => self.run("history.redo", "{}"),
            3 => {
                let step = steps.saturating_sub(dice.below(9) as u64);
                self.run("history.goTo", &format!(r#"{{"step":{step}}}"#))
            }
            4 => self.undo_this(dice),
            _ => self.something(dice),
        }
    }

    fn undo_this(&mut self, dice: &mut Dice) -> Result<()> {
        let ids: Vec<_> = self.project.placements.keys().collect();
        let id = dice.pick(&ids).map(ToString::to_string).unwrap_or_default();
        self.run("history.undoThis", &format!(r#"{{"records":["{id}"]}}"#))
    }

    fn tick(&mut self, later: u64) -> Result<()> {
        self.now += later;
        self.store.tick(&self.project, self.now)
    }

    /// Nothing is done for long enough.
    fn rest(&mut self) {
        self.tick(0).and_then(|()| self.tick(2000)).unwrap();
    }

    fn list(&self) -> String {
        let args = Args::new(Is::Object(Vec::new()).into()).unwrap();
        let mut text = String::new();
        self.history
            .ask(&self.project, "history.list", args)
            .unwrap()
            .write_line(&mut text);
        text
    }
}

impl Life<Memory> {
    fn files(&mut self) -> Files {
        self.store.disk().clone().into()
    }

    /// The program ends without a word, and is there again.
    fn again(&mut self) {
        let last = self.states.pop();
        *self = Self::new(Memory::new(self.files()));
        assert!(self.states.last() == last.as_ref());
    }
}

const TWO_SHOTS: &str = include_str!("../../../tests/commands/two-shots.txt");

fn two_shots() -> Files {
    let mut life = Life::new(Memory::default());
    life.text(TWO_SHOTS);
    life.states.pop().unwrap()
}

/// What people see of a folder.
fn records(mut files: Files) -> Files {
    files.retain(|path, _| !path.starts_with(".history/"));
    files
}

/// All that was ever written, and how much of it there was when each state was saved.
#[derive(Default)]
struct Past {
    writes: Vec<Write>,
    saved: Vec<(usize, usize)>,
    states: Vec<Files>,
}

impl Past {
    /// Everything so far is saved.
    fn add(&mut self, life: &mut Life<Memory>) {
        self.writes.extend(life.store.disk().take_writes());
        let states = self.states.len() + life.states.len();
        self.saved.push((self.writes.len(), states - 1));
    }

    /// Cuts the power at each of these writes and looks at what is left.
    fn survives(&self, mut points: Vec<usize>, dice: &mut Dice) {
        points.sort_unstable();
        let (mut computer, mut done) = (Computer::new(&Files::new()), 0);
        for (count, point) in points.into_iter().enumerate() {
            self.writes[done..point]
                .iter()
                .for_each(|write| computer.write(write));
            done = point;
            let mut left = computer.clone().cut(&self.writes[point], dice);
            if count % 4 == 0 {
                // Once more, while it is being opened again.
                let life = Life::new(Memory::new(left.clone()));
                let writes = { life }.store.disk().take_writes();
                let (mut computer, end) = (Computer::new(&left), dice.below(writes.len() + 1));
                writes[..end].iter().for_each(|write| computer.write(write));
                if let Some(next) = writes.get(end) {
                    left = computer.cut(next, dice);
                }
            }
            let found = look(&Memory::new(left)).unwrap();
            assert_eq!(found.outside, Vec::<String>::new(), "write {point}");
            let saved = self.saved.partition_point(|(writes, _)| *writes <= point);
            let saved = saved.checked_sub(1).map_or(0, |at| self.saved[at].1);
            // Before the first command there may be an empty project.
            let begun = saved == 0 && found.files.len() == 1;
            let is_one = begun || self.states[saved..].contains(&found.files);
            assert!(is_one, "write {point}: not a state after {saved}");
        }
    }
}

/// Whenever the power goes, everything that was saved is there, and nothing twice.
fn cut_anywhere(times: usize) {
    let mut dice = Dice(16);
    let mut life = Life::new(Memory::default());
    let mut past = Past::default();
    life.text(
        TWO_SHOTS
            .lines()
            .take(4)
            .collect::<Vec<_>>()
            .join("\n")
            .as_str(),
    );
    while past.states.len() + life.states.len() < 600 {
        life.anything(&mut dice).unwrap();
        past.add(&mut life);
        life.tick(0).unwrap();
        if dice.below(9) == 0 {
            life.rest();
        }
        past.add(&mut life);
        if dice.below(150) == 0 {
            let last = life.states.len() - 1;
            past.states.extend_from_slice(&life.states[..last]);
            life.again();
        }
    }
    past.states.append(&mut life.states);
    let points = (0..times).map(|_| dice.below(past.writes.len())).collect();
    past.survives(points, &mut dice);
}

/// The same, always between two of many files that belong together.
fn cut_between_files(times: usize) {
    let mut dice = Dice(2);
    let mut life = Life::new(Memory::default());
    let (mut past, mut windows) = (Past::default(), Vec::new());
    life.text(TWO_SHOTS);
    let entity = *life.project.entities.keys().next().unwrap();
    let film = *life.project.films.keys().next().unwrap();
    let id = *life.project.placements.keys().next().unwrap();
    for round in 0..8 {
        // The same id stands in another scene afterwards, with a list that begins anew.
        let point = format!(r#"motion.setPointAt {{"placement":"{id}","p":[1,2,3],"t":"#);
        life.text(&format!(
            r#"seed {round}
            placement.delete {{"placement":"{id}"}}
            scene = scene.create {{"name":"S"}}
            batch {{"name":"All","commands":[{{"name":"entity.rename","args":{{"entity":"{entity}","name":"{round}"}}}},{{"name":"scene.create","args":{{"name":"T"}}}},{{"name":"placement.drop","args":{{"id":"{id}","scene":"$scene","entity":"{entity}"}}}},{{"name":"shot.add","args":{{"film":"{film}","scene":"$scene","length":9}}}}]}}
            {point}1}}
            {point}2}}
            {point}3}}"#
        ));
        past.add(&mut life);
        life.rest();
        let from = past.writes.len();
        past.add(&mut life);
        windows.extend(from..past.writes.len());
    }
    assert!(windows.len() > 8 * 20, "{}", windows.len());
    past.states = life.states;
    let points = (0..times)
        .map(|_| windows[dice.below(windows.len())])
        .collect();
    past.survives(points, &mut dice);
}

#[test]
fn nothing_that_was_saved_is_lost_when_the_power_goes() {
    cut_anywhere(1000);
}

#[test]
fn files_that_belong_together_never_mix() {
    cut_between_files(1000);
}

#[test]
#[ignore = "takes minutes: cargo test --release -p kino_store -- --ignored"]
fn nothing_is_lost_ten_thousand_times() {
    cut_anywhere(10_000);
    cut_between_files(10_000);
}

#[test]
fn a_project_without_a_folder_moves_into_an_empty_one() {
    let mut dice = Dice(5);
    let mut life = Life::new(Memory::new(two_shots()));
    while life.history.last() < 60 {
        match dice.below(9) {
            0 => life.undo_this(&mut dice).unwrap(),
            _ => life.anything(&mut dice).unwrap(),
        }
    }
    life.go_to(50);
    // The last command was meant for the folder it had.
    let rename = r#"{"name":"project.rename","args":{"name":"New"},"by":"pe_me"}"#;
    let rename = Envelope::read(rename).unwrap();
    life.history.run(&mut life.project, rename).unwrap();
    life.go_to(40);
    let whole = life.project.to_files();
    let moved = |files: Files, life: &mut Life<Memory>| {
        let (mut store, found) = Store::open(Memory::new(files), &life.project).unwrap();
        assert_eq!(found.kind, Kind::New);
        store.begin(&mut life.project, &mut life.history).unwrap();
        assert!(life.project.to_files() == whole);
        store.keep(&mut life.history).unwrap();
        store
    };
    let mut store = moved(Files::new(), &mut life);
    let writes = store.disk().take_writes();
    let mut again = Life::new(store.disk().clone());
    assert!(again.states == [whole.clone()] && records(again.files()) == whole);
    assert_eq!(again.list(), life.list());
    for step in [0, 51, 25] {
        life.go_to(step);
        again.go_to(step);
        assert!(again.states.last() == life.states.last(), "{step}");
    }
    life.go_to(40);

    // Until all of it is there, it is no project yet, and one can begin there again.
    let (mut computer, mut nothing) = (Computer::new(&Files::new()), 0);
    for write in &writes {
        for _ in 0..20 {
            let left = computer.clone().cut(write, &mut dice);
            let found = look(&Memory::new(left.clone())).unwrap();
            if found.kind == Kind::Project {
                assert!(found.files == whole && found.outside.is_empty());
                continue;
            }
            nothing += 1;
            let mut other = Life::new(Memory::new(left));
            other.text("film.create {\"name\":\"Other\"}");
            other.rest();
            other.again();
            assert!(records(other.files()) == other.states[0]);
            assert_eq!(other.states[0].len(), 2);
        }
        computer.write(write);
    }
    assert!(nothing > 500, "{nothing}");
}

#[test]
fn what_is_taken_back_leaves_the_files_as_they_were() {
    let begin = two_shots();
    let mut life = Life::new(Memory::new(begin.clone()));
    let entity = *life.project.entities.keys().next().unwrap();
    let mut text = String::from("film.create {\"name\":\"New\"}\n");
    for i in 0..99 {
        text += &format!("entity.rename {{\"entity\":\"{entity}\",\"name\":\"{i}\"}}\n");
    }
    life.text(&text);
    life.rest();
    assert!(records(life.files()) == life.states[100]);
    let mut writes = life.store.disk().take_writes();
    life.again();
    life.go_to(0);
    life.rest();
    assert!(records(life.files()) == begin);
    writes.extend(life.store.disk().take_writes());
    // Only the two files it was about were ever touched.
    let written = writes.into_iter().filter_map(|write| match write {
        Write::Rename { to: path, .. } | Write::Remove { path } => Some(path),
        _ => None,
    });
    let mut written: BTreeSet<String> = written.collect();
    assert!(written.remove(JOURNAL) && written.remove(&format!("entities/{entity}.json")));
    assert!(written.len() == 1 && written.pop_first().unwrap().starts_with("films/"));
}

#[test]
fn what_somebody_else_changed_is_left_alone() {
    let mut life = Life::new(Memory::new(two_shots()));
    let id = *life.project.entities.keys().next().unwrap();
    let entity = format!("entities/{id}.json");
    let rename = |name| format!(r#"entity.rename {{"entity":"{id}","name":"{name}"}}"#);
    life.text(&rename("First"));
    life.rest();
    let first = life.files().remove(&entity);
    life.text(&(rename("Second") + "\nproject.rename {\"name\":\"New\"}"));
    let early = life.files();
    life.rest();
    let state = life.states.last().unwrap();
    let late: Files = life.store.disk().clone().into();
    let other = Some(
        state[&entity]
            .iter()
            .copied()
            .filter(|byte| *byte != b' ')
            .collect(),
    );
    // Before the files were written: one from another computer, and one that is gone. After
    // that: what we had written there earlier, as when an old version is brought back.
    for (mut files, bytes, missed) in [
        (early.clone(), other, 1),
        (early, None, 1),
        (late.clone(), first, 0),
        (late, None, 0),
    ] {
        files.remove(&entity);
        files.extend(bytes.clone().map(|bytes| (entity.clone(), bytes)));
        let mut again = Life::new(Memory::new(files.clone()));
        let found = look(&Memory::new(files)).unwrap();
        assert_eq!(
            (found.outside, found.missed),
            (vec![entity.clone()], missed)
        );
        assert_eq!((found.history.done().len(), found.history.last()), (0, 3));
        assert_eq!(found.files.get(&entity), bytes.as_ref());
        let others = state.iter().filter(|(path, _)| **path != entity);
        assert!(
            others
                .clone()
                .all(|(path, bytes)| found.files.get(path) == Some(bytes))
        );
        // It is said once. After that the file is what it is.
        assert!(records(again.files()) == found.files);
        assert!(look(again.store.disk()).unwrap().outside.is_empty());
    }
}

#[test]
fn a_file_that_is_not_of_the_project_changes_nothing() {
    let mut begin = two_shots();
    begin.insert("notes.json".into(), b"{\"todo\":1}".to_vec());
    let mut life = Life::new(Memory::new(begin));
    let id = *life.project.entities.keys().next().unwrap();
    life.text(&format!(
        r#"entity.rename {{"entity":"{id}","name":"First"}}"#
    ));
    life.rest();
    let files: Files = life.store.disk().clone().into();
    let new = Some(b"not even json".to_vec());
    for (path, bytes) in [
        ("notes.json", new.clone()),
        ("notes.json", None),
        ("more/notes.jsonl", new),
    ] {
        let mut files = files.clone();
        files.remove(path);
        files.extend(bytes.clone().map(|bytes| (path.into(), bytes)));
        let mut again = Life::new(Memory::new(files.clone()));
        let found = look(&Memory::new(files)).unwrap();
        assert_eq!((found.outside, found.missed), (Vec::new(), 0));
        assert_eq!(found.history.done().len(), 1);
        assert_eq!(found.project.to_files().get(path), bytes.as_ref());
        // Going on from there leaves it as it is.
        again.go_to(0);
        again.rest();
        assert_eq!(again.files().get(path), bytes.as_ref());
    }
}

/// Whoever had it before can still write to the end of the journal that it knew, and can hold it
/// so that nobody else can.
#[test]
fn whoever_takes_a_project_over_begins_a_new_journal() {
    let mut before = Life::new(Memory::default());
    before.text(TWO_SHOTS);
    before.rest();
    before
        .run("project.rename", r#"{"name":"Just now"}"#)
        .unwrap();
    let first = |files: &Files, over: bool| {
        let open = if over { Store::take_over } else { Store::open };
        let (mut store, found) = open(Memory::new(files.clone()), &Project::default()).unwrap();
        assert!(Some(&found.files) == before.states.last());
        assert_eq!(found.history.last(), before.history.last());
        let now: Files = store.disk().clone().into();
        assert!(records(now.clone()) == found.files);
        assert!(look(&Memory::new(now)).unwrap().files == found.files);
        // What is done to the journal first.
        let writes = store.disk().take_writes();
        writes.iter().find_map(|write| match write {
            Write::Rename { to, .. } if to == JOURNAL => Some("new"),
            Write::Append { path, .. } if path == JOURNAL => Some("more"),
            _ => None,
        })
    };
    let behind: Files = before.store.disk().clone().into();
    assert_eq!(
        [false, true].map(|over| first(&behind, over)),
        [Some("more"), Some("new")]
    );
    // With nothing done since it began its journal, another one would go on with that.
    let (mut store, _) = Store::open(Memory::new(behind), &Project::default()).unwrap();
    let rested: Files = store.disk().clone().into();
    assert_eq!(
        [false, true].map(|over| first(&rested, over)),
        [None, Some("new")]
    );
}

#[test]
fn what_was_done_can_still_be_taken_back() {
    let mut dice = Dice(7);
    for (steps, back) in [(200, 30), (250, 0), (250, 230)] {
        let mut life = Life::new(Memory::default());
        life.text(TWO_SHOTS);
        while life.history.last() < steps {
            match dice.below(9) {
                0 => life.undo_this(&mut dice).unwrap(),
                _ => life.something(&mut dice).unwrap(),
            }
            life.tick(20).unwrap();
        }
        life.go_to(steps - back);
        let mut again = Life::new(Memory::new(life.files()));
        assert!(again.states.last() == life.states.last());
        let kept = again.history.done().len() + again.history.undone().len();
        // The step where one is stays, however many come after it.
        assert_eq!(
            (kept as u64, again.history.last()),
            (200.max(back + 1), steps)
        );
        if back < 200 {
            assert_eq!(
                again.list(),
                life.list().replace(r#""more":true"#, r#""more":false"#)
            );
        }
        let first = again.history.done().next().map_or(0, |entry| entry.step);
        for step in [first, steps, steps - 100] {
            life.go_to(step);
            again.go_to(step);
            assert!(again.states.last() == life.states.last(), "{step}");
        }
        again.text("film.create {\"name\":\"New\"}");
        assert_eq!(again.history.last(), steps + 1);
        again.again();
    }
}

#[test]
fn how_long_it_rests_and_how_many_steps_come_back_is_said() {
    let work = include_str!("../../../defaults/work.json");
    let work = work.replace(
        r#""after": 2, "commands": 200"#,
        r#""after": 0.5, "commands": 7"#,
    );
    let work = work.replace(r#""reopened": 200"#, r#""reopened": 5"#);
    let usual = Given::default().with_work(&work).unwrap();
    let mut new = Project::default();
    new.usual = usual.clone();
    let (mut store, mut found) = Store::open(Memory::new(two_shots()), &new).unwrap();
    assert_eq!(found.project.usual, usual);
    let go = |store: &mut Store<Memory>, found: &mut Found, name: &str| {
        let said = envelope(
            &found.project,
            "project.rename",
            &format!(r#"{{"name":"{name}"}}"#),
        );
        let said = Envelope::read(&said).unwrap();
        found.history.run(&mut found.project, said).unwrap();
        store.keep(&mut found.history).unwrap();
    };
    let written = |store: &mut Store<Memory>| {
        let writes = store.disk().take_writes().into_iter();
        let mut to = writes.filter(|is| matches!(is, Write::Rename { to, .. } if to != JOURNAL));
        to.next().is_some()
    };
    go(&mut store, &mut found, "0");
    store.tick(&found.project, 0).unwrap();
    store.tick(&found.project, 499).unwrap();
    assert!(!written(&mut store));
    store.tick(&found.project, 500).unwrap();
    assert!(written(&mut store));
    for n in 1..=7 {
        assert!(!written(&mut store), "{n}");
        go(&mut store, &mut found, &n.to_string());
        store.tick(&found.project, 500).unwrap();
    }
    assert!(written(&mut store));
    assert_eq!(found.history.at(), 8);
    let files: Files = store.disk().clone().into();
    let mut found = look_as(&Memory::new(files), &usual).unwrap();
    for _ in 0..9 {
        let said = envelope(&found.project, "history.undo", "{}");
        let said = Envelope::read(&said).unwrap();
        found.history.run(&mut found.project, said).unwrap();
    }
    assert_eq!(found.project.settings.name, "2");
}

#[test]
fn files_are_written_after_a_rest_or_many_commands() {
    let mut life = Life::new(Memory::new(two_shots()));
    life.remembers = false;
    let go = |life: &mut Life<Memory>, i: usize| {
        life.run("project.rename", &format!(r#"{{"name":"{i}"}}"#))
            .unwrap();
        assert_eq!(life.project.settings.name, i.to_string());
        life.tick(0).unwrap();
    };
    // How many times each file was written since the last time.
    let written = |life: &mut Life<Memory>| {
        let writes = life.store.disk().take_writes().into_iter();
        let to = writes.filter_map(|write| match write {
            Write::Rename { to, .. } => Some(to),
            _ => None,
        });
        to.filter(|to| to != JOURNAL).collect::<Vec<_>>()
    };
    go(&mut life, 0);
    life.tick(1999).unwrap();
    assert!(written(&mut life).is_empty());
    life.tick(1).unwrap();
    assert_eq!(written(&mut life), ["project.json"]);
    (1..200).for_each(|i| go(&mut life, i));
    assert!(written(&mut life).is_empty());
    go(&mut life, 200);
    assert_eq!(written(&mut life), ["project.json"]);
    // In a bigger project it is worth it less often.
    let entity = r#"entity.create {"name":"New","kind":"light"}"#;
    life.text(&vec![entity; 1000].join("\n"));
    life.tick(2000).unwrap();
    written(&mut life);
    let many = life.project.records() / 4;
    assert!(many > 240);
    (1..many).for_each(|i| go(&mut life, i));
    assert!(written(&mut life).is_empty());
    go(&mut life, 0);
    assert_eq!(written(&mut life), ["project.json"]);
    // Nothing is written without a reason, also not when it is opened again.
    life.tick(5000).unwrap();
    assert!(life.store.disk().take_writes().is_empty());
    life.states = vec![life.project.to_files()];
    life.again();
    life.again();
    assert!(life.store.disk().take_writes().is_empty());
}

/// A disk that is full after so many writes.
#[derive(Clone)]
struct Full {
    disk: Memory,
    left: usize,
}

impl Full {
    fn take(&mut self) -> Result<&mut Memory> {
        self.left = self.left.checked_sub(1).ok_or("no space left")?;
        Ok(&mut self.disk)
    }
}

impl Disk for Full {
    fn list(&self) -> Result<Listing> {
        self.disk.list()
    }
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.disk.read(path)
    }
    fn append(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.take()?.append(path, bytes)
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.take()?.write(path, bytes)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        self.take()?.rename(from, to)
    }
    fn remove(&mut self, path: &str) -> Result<()> {
        self.take()?.remove(path)
    }
    fn sync(&mut self, path: &str) -> Result<()> {
        self.take()?.sync(path)
    }
}

#[test]
fn a_disk_that_does_not_take_it_is_never_called_saved() {
    for left in 0..150 {
        let mut dice = Dice(9);
        let disk = Memory::new(two_shots());
        let mut life = Life::new(Full { disk, left });
        let (mut saved, mut failed) = (0, None);
        for _ in 0..120 {
            let done = life.anything(&mut dice);
            match &failed {
                None if done.is_ok() => saved = life.states.len() - 1,
                None => failed = done.err(),
                // It stays that way.
                Some(why) => assert_eq!(done.as_ref(), Err(why)),
            }
            let later = if dice.below(9) == 0 { 2000 } else { 0 };
            let ticked = life.tick(0).and_then(|()| life.tick(later));
            failed = failed.or(ticked.err());
        }
        let why = failed.expect("more is written than that");
        assert!(why.ends_with("no space left"), "{why}");
        assert_eq!(
            why.starts_with("this folder cannot be written to: "),
            left == 0
        );
        let found = look(&life.store.disk().disk).unwrap();
        assert!(
            life.states[saved..].contains(&found.files),
            "{left}: {saved}"
        );
    }
}

#[test]
fn a_folder_is_what_is_in_it() {
    let project = ("project.json", r#"{"format":"project/1","name":"A"}"#);
    let newer = Is::Object(vec![(
        "format".into(),
        Is::Text("journal/99".into()).into(),
    )]);
    let newer = String::from_utf8(line(&newer.into())).unwrap();
    let is = |files: &[(&str, &str)]| {
        let files = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.as_bytes().into()));
        let opened = Store::open(Memory::new(files.collect()), &Project::default());
        opened
            .map_err(|why| why.to_string())
            .map(|(mut store, found)| {
                assert!(store.disk().take_writes().is_empty());
                found.kind
            })
    };
    let left = [
        (".git/a.json", "x"),
        ("project.json.crswap", "{"),
        ("a/b.jsonl.12.crswap", ""),
    ];
    assert_eq!(is(&[]), Ok(Kind::New));
    assert_eq!(is(&left), Ok(Kind::New));
    // Nobody knows what was in it, so nothing begins there.
    let why = is(&[("project.json", "")]).unwrap_err();
    assert!(why.contains("this file is empty"), "{why}");
    assert_eq!(is(&[("notes.txt", "x")]), Ok(Kind::NewBesideOthers));
    assert_eq!(is(&[("assets/a.json", "x")]), Ok(Kind::NewBesideOthers));
    // What cannot be read is no journal.
    assert_eq!(
        is(&[project, (JOURNAL, "what?\n"), (NEW, "half")]),
        Ok(Kind::Project)
    );
    // Without its first file a project that was there is none, but nobody may write over it.
    let mut life = Life::new(Memory::default());
    life.text(TWO_SHOTS);
    life.rest();
    let mut files = life.files();
    files.remove("project.json");
    let why = Store::open(Memory::new(files), &Project::default()).unwrap_err();
    assert!(why.to_string().ends_with("so the folder is not a project"));
    let why = is(&[("package.json", "{}")]).unwrap_err();
    assert!(why.ends_with("so the folder is not a project"), "{why}");
    // One that a newer version made is shown, but alone it says that something is lost.
    assert_eq!(is(&[project, (JOURNAL, &newer)]), Ok(Kind::Project));
    let why = is(&[(JOURNAL, &newer)]).unwrap_err();
    assert!(
        why.ends_with("a newer version made this (journal/99)"),
        "{why}"
    );
}

#[test]
fn a_file_that_is_no_record_is_kept_whole_and_only_once() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/assets-here");
    _ = std::fs::remove_dir_all(&root);
    let folder = Folder::new(&root);
    let path = "assets/ab/abcd.png";
    assert_eq!(folder.asset(path), Ok(None));
    folder.put_asset(path, b"first").unwrap();
    let when = || std::fs::metadata(root.join(path)).unwrap().modified();
    let before = when().unwrap();
    folder.put_asset(path, b"first").unwrap();
    assert_eq!(when().unwrap(), before);
    // Its name is made of what is in it, so one with something else in it is spoiled.
    std::fs::write(root.join(path), "fir?t").unwrap();
    folder.put_asset(path, b"first").unwrap();
    assert_eq!(folder.asset(path), Ok(Some(b"first".to_vec())));
    let all = std::fs::read_dir(root.join("assets/ab")).unwrap();
    assert_eq!(all.count(), 1);
    // Another one cannot be put where a file is in the way, and nothing is left of it.
    std::fs::write(root.join("assets/cd"), "").unwrap();
    assert!(folder.put_asset("assets/cd/cdef.png", b"x").is_err());
}

#[test]
fn the_text_of_a_program_is_a_file_like_any_other() {
    let mut life = Life::new(Memory::new(two_shots()));
    let entity = *life.project.entities.keys().next().unwrap();
    let code = "cd_00000000000000000000000001";
    let file = format!("entities/{entity}/{code}.wgsl");
    let set = |life: &mut Life<Memory>, of: &str, path: &str, to: &str| {
        let args = format!(r#"{{"of":"{of}","path":["{path}"],"to":{to}}}"#);
        life.run("value.set", &args).unwrap();
    };
    let entity = entity.to_string();
    set(
        &mut life,
        &entity,
        "code",
        &format!(r#"[{{"id":"{code}"}}]"#),
    );
    set(&mut life, code, "text", "\"fn a() {}\"");
    life.rest();
    assert!(life.files()[&file] == b"fn a() {}");
    // The computer stops before the new text is in its file.
    set(&mut life, code, "text", "\"// 새 글\\r\\n\"");
    assert!(life.files()[&file] == b"fn a() {}");
    life.again();
    life.rest();
    assert!(life.files()[&file] == "// 새 글\r\n".as_bytes());
    // Without its program the file is gone, and it comes back with it.
    set(&mut life, &entity, "code", "[]");
    life.rest();
    assert!(!life.files().contains_key(&file));
    life.run("history.undo", "{}").unwrap();
    life.rest();
    assert!(life.files()[&file] == "// 새 글\r\n".as_bytes());
    // Somebody else emptied it. That can be meant, so the text does not come back by itself.
    let mut files = life.files();
    files.insert(file.clone(), Vec::new());
    let found = look(&Memory::new(files)).unwrap();
    assert!(found.files[&file].is_empty() && found.outside == [file]);
}

#[test]
fn a_damaged_line_ends_the_journal() {
    let mut dice = Dice(11);
    let mut life = Life::new(Memory::new(two_shots()));
    while life.states.len() < 20 {
        life.anything(&mut dice).unwrap();
    }
    let files = life.files();
    let journal = &files[JOURNAL];
    let ends: Vec<_> = (0..journal.len())
        .filter(|at| journal[*at] == b'\n')
        .collect();
    assert_eq!(ends.len(), 20);
    for _ in 0..2000 {
        let at = ends[0] + 1 + dice.below(journal.len() - ends[0] - 1);
        let mut damaged = files.clone();
        let bytes = damaged.get_mut(JOURNAL).unwrap();
        if dice.below(2) == 0 {
            bytes.truncate(at);
        } else {
            bytes[at] ^= 1 << dice.below(8);
        }
        let line = ends.partition_point(|end| *end < at);
        let found = look(&Memory::new(damaged)).unwrap();
        assert!(
            found.files == life.states[line - 1],
            "byte {at} of line {line}"
        );
    }
}

#[test]
#[ignore = "measures this computer: cargo test --release -p kino_store -- --ignored --nocapture"]
#[allow(clippy::disallowed_methods)]
fn how_long_saving_takes() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/how-long");
    _ = std::fs::remove_dir_all(&folder);
    let mut life = Life::new(Folder::new(&folder));
    life.text(TWO_SHOTS);
    let id = *life.project.placements.keys().next().unwrap();
    let mut times = Vec::new();
    for x in 0..5000 {
        let args = format!(r#"{{"placement":"{id}","p":[{x}.5,0,0]}}"#);
        let said = format!(r#"{{"name":"placement.move","args":{args},"by":"pe_me"}}"#);
        life.history
            .run(&mut life.project, Envelope::read(&said).unwrap())
            .unwrap();
        let start = std::time::Instant::now();
        life.store
            .keep(&mut life.history)
            .and_then(|()| life.store.sync())
            .unwrap();
        times.push(start.elapsed());
    }
    times.sort();
    println!(
        "half {:?}, 99 of 100 {:?}, all {:?}",
        times[2500], times[4950], times[4999]
    );
    assert!(times[4950] < std::time::Duration::from_millis(2));
}

#[test]
fn what_is_damaged_is_kept_while_everything_else_is_changed() {
    let mut files = two_shots();
    let find = |part: &str| {
        let path = files.keys().find(|path| path.contains(part));
        path.unwrap().clone()
    };
    let [placed, shots, entity] = ["placements.jsonl", "shots.jsonl", "entities/"].map(find);
    let text = String::from_utf8(files[&placed].clone()).unwrap();
    let again = text.lines().nth(1).unwrap();
    let again = again.replace("\"order\"", "\"label\":\"Twin\",\"order\"");
    let bad = [
        r#"{"id":"pl_00000000000000000000000001","entity":5}"#,
        r#"{"id":"pl_00000000000000000000000002","#,
        r#"{"id":"pl_00000000000000000000000003","order":"a0","at":{"p":[1e999,0,0]}}"#,
        &again,
    ];
    files.insert(placed.clone(), format!("{text}{}\n", bad.join("\n")).into());
    files.get_mut(&shots).unwrap().extend(b"what?\n");
    files.insert(entity.clone(), b"{\"format\":\"entity/1\", half".to_vec());

    let mut life = Life::new(Memory::new(files.clone()));
    let wrong = |life: &Life<Memory>| {
        let (broken, held) = (life.project.broken().iter(), life.project.held.iter());
        let broken = broken.map(|one| one.say.clone());
        let held = held.map(|one| format!("{} {}", one.file, one.say));
        held.chain(broken).collect::<Vec<_>>()
    };
    let before = wrong(&life);
    assert_eq!(life.project.held.len(), 6, "{before:?}");
    let camera = *life.project.placements.keys().last().unwrap();
    let args = format!(r#"{{"placement":"{camera}","p":[1,2,3]}}"#);
    life.run("placement.move", &args).unwrap();
    life.rest();
    let after = records(life.files());
    for (path, bytes) in &files {
        let lines = |bytes: &[u8]| {
            let all = bytes.split(|byte| *byte == b'\n').map(<[u8]>::to_vec);
            all.collect::<BTreeSet<_>>()
        };
        let (was, is) = (lines(bytes), lines(&after[path]));
        let gone = was.difference(&is).count();
        assert_eq!(gone, usize::from(*path == placed), "{path}");
    }
    assert!(after.len() == files.len() && after[&entity] == files[&entity]);
    // Out of the files, and also when only the journal knows of it.
    life.again();
    assert_eq!(wrong(&life), before);
    let args = format!(r#"{{"placement":"{camera}","p":[4,5,6]}}"#);
    life.run("placement.move", &args).unwrap();
    life.again();
    assert_eq!(wrong(&life), before);
    let p = life.project.placements[&camera].1.at.p.fixed();
    assert_eq!(p, Some(&[4.0, 5.0, 6.0]));
}
