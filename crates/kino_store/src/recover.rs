//! Reads a folder. The files may be older than the journal, each by another amount.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use kino_commands::{Entry, History};
use kino_document::{Calc, Change, Files, Given, Project, Remark, fits, formats};

use crate::disk::Disk;
use crate::journal::{Hashes, JOURNAL, Line, Step, asked, hash};

/// What a file needs beside it to be read alone.
const ALONE: &[u8] = br#"{"format":"project/1","name":""}"#;

/// A project as it was when the last command was saved.
#[derive(Debug, Default)]
pub struct Found {
    /// What the folder is.
    pub kind: Kind,
    /// The project, empty when there is none yet.
    pub project: Project,
    /// What in it cannot be used yet, and which empty files the journal still knew.
    pub remarks: Vec<Remark>,
    /// What was done to it and can still be taken back.
    pub history: History,
    /// The files of the project. Those on the disk may still be older.
    pub files: Files,
    /// The files of the project that somebody else changed. They are left as they are, and then
    /// nothing can be taken back.
    pub outside: Vec<String>,
    /// How many commands had changed these files and are not in them.
    pub missed: usize,
}

/// What a folder is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Empty, or not there.
    #[default]
    New,
    /// Without a project, but with other files.
    NewBesideOthers,
    /// A project.
    Project,
}

/// Why a project cannot be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Something in the folder is damaged, too new, or no project.
    Wrong(Remark),
    /// The disk did not do it.
    Disk(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wrong(remark) => remark.fmt(f),
            Self::Disk(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Trouble {}

impl From<String> for Trouble {
    fn from(why: String) -> Self {
        Self::Disk(why)
    }
}

impl From<Remark> for Trouble {
    fn from(remark: Remark) -> Self {
        Self::Wrong(remark)
    }
}

/// Finds the project in a folder and writes nothing.
///
/// # Errors
/// When the folder cannot be read, or what is in it is no project.
pub fn look(disk: &impl Disk) -> Result<Found, Trouble> {
    look_as(disk, &Given::default())
}

/// The same with as many steps as `usual` says, and with that at hand.
///
/// # Errors
/// When the folder cannot be read, or what is in it is no project.
pub fn look_as(disk: &impl Disk, usual: &Given) -> Result<Found, Trouble> {
    Ok(read(disk, usual)?.0)
}

/// What is on the disk, for whoever goes on writing there.
#[derive(Default)]
pub struct Behind {
    /// The lines that are whole, when there are others after them.
    pub whole: Option<Vec<u8>>,
    pub journal: bool,
    /// Whether there is more in it than a new one would have.
    pub grown: bool,
    pub n: u64,
    pub steps: Vec<Step>,
    /// Every file that is there.
    pub on_disk: Hashes,
    /// The files that are older than the journal.
    pub stale: BTreeSet<String>,
    /// The files on the disk that have an older format, each with its number.
    pub raised: BTreeMap<String, u32>,
    /// Whether the journal was begun with other formats, so that nothing may be added to it.
    pub other: bool,
    /// All of a journal whose steps cannot be read any more.
    pub unread: Option<Vec<u8>>,
}

pub fn read(disk: &impl Disk, usual: &Given) -> Result<(Found, Behind), Trouble> {
    let listing = disk.list()?;
    let mut files = Files::new();
    for path in listing.records {
        if let Some(bytes) = disk.read(&path)? {
            files.insert(path, bytes);
        }
    }
    let bytes = disk.read(JOURNAL)?.unwrap_or_default();
    // What cannot be read is not written over either: `Project::read_only`.
    let (journal, newer) = match Journal::read(&bytes) {
        Ok(journal) => (journal, None),
        Err(format) => (Journal::default(), Some(format)),
    };
    let (mut journal, unread) = journal.without_unread();
    if let Some(format) = newer
        .as_ref()
        .filter(|_| !files.contains_key("project.json"))
    {
        let (file, line) = (JOURNAL.into(), 1);
        let say = format!("a newer version made this ({format})");
        return Err(Remark { file, line, say }.into());
    }

    let by_file = journal.by_file();

    // A browser makes an empty file first and puts everything into it later. The journal knew
    // about it before that. When it does not, something else made it empty.
    let nothing = Some(hash(b""));
    let not_yet = |path: &str| match journal.table.all.get(path) {
        Some(known) => {
            let is = |what: &Option<String>| known.iter().any(|(hash, _)| hash == what);
            is(&None) && !is(&nothing)
        }
        None => by_file.contains_key(path),
    };
    let (empty, lost): (BTreeSet<String>, BTreeSet<String>) = files
        .iter()
        .filter(|(_, bytes)| bytes.is_empty())
        .map(|(path, _)| path.clone())
        .partition(|path| not_yet(path));
    files.retain(|path, _| !empty.contains(path));

    if !files.contains_key("project.json") {
        // When the power went while the first files were written, they are ours and no project.
        let table = &journal.table;
        let ours = |path: &str, bytes: &[u8]| {
            let is = Some(hash(bytes));
            table.of(path).iter().any(|(hash, _)| *hash == is)
        };
        let begun = journal.is_there()
            && table.may_be_missing("project.json")
            && files.iter().all(|(path, bytes)| ours(path, bytes));
        if !begun && !files.is_empty() {
            Project::open(&files)?;
        }
        let kind = if listing.others {
            Kind::NewBesideOthers
        } else {
            Kind::New
        };
        let found = Found {
            kind,
            ..Found::default()
        };
        let left = files.iter().map(|(path, bytes)| (path, hash(bytes)));
        let of_ours = |path: &&String| *path != "project.json" && table.all.contains_key(*path);
        let left = left.chain(empty.iter().filter(of_ours).map(|path| (path, hash(b""))));
        let on_disk = left.map(|(path, hash)| (path.clone(), Some(hash)));
        let behind = Behind {
            on_disk: kino_math::map(on_disk),
            ..Behind::default()
        };
        return Ok((found, behind));
    }

    let mut behind = Behind {
        whole: (journal.whole < bytes.len()).then(|| bytes[..journal.whole].into()),
        journal: journal.whole > 0,
        grown: journal.grown,
        n: journal.n,
        other: journal.formats != now(),
        unread: unread.map(|_| bytes.clone()),
        ..Behind::default()
    };
    for (path, bytes) in &files {
        behind.on_disk.insert(path.clone(), Some(hash(bytes)));
    }
    for path in empty
        .iter()
        .filter(|path| journal.table.all.contains_key(*path))
    {
        behind.on_disk.insert(path.clone(), Some(hash(b"")));
        behind.stale.insert(path.clone());
    }
    let mut restored = Vec::new();
    for path in lost {
        // An empty text of a program is one.
        if !Project::knows(&path) || path.ends_with(".wgsl") {
            continue;
        }
        let changes = by_file.get(&path).map_or(&[][..], Vec::as_slice);
        if let Some(bytes) = journal.again(&path, changes) {
            behind.stale.insert(path.clone());
            files.insert(path.clone(), bytes);
            restored.push(path);
        }
    }

    let (mut outside, mut missed) = (Vec::new(), BTreeSet::new());
    let paths = files.keys().chain(journal.table.all.keys());
    for path in kino_math::set(paths.chain(by_file.keys()).cloned()) {
        let bytes = files.get(&path);
        let changes = by_file.get(&path).map_or(&[][..], Vec::as_slice);
        let known = journal.table.of(&path);
        let is = bytes.map(|bytes| hash(bytes));
        let since = known
            .iter()
            .filter(|(hash, _)| *hash == is)
            .map(|(_, n)| *n)
            .max();
        let since = since.or((!journal.is_there()).then_some(0));
        let later = |n: u64| changes.iter().filter(move |(of, _)| *of > n);
        let now = since.and_then(|since| {
            let mut changes = later(since).map(|(_, change)| *change).peekable();
            if changes.peek().is_none() {
                return Some(bytes.cloned());
            }
            let (now, was) = redo(&path, bytes, changes)?;
            behind.raised.extend(was.map(|was| (path.clone(), was)));
            Some(now)
        });
        let Some(now) = now else {
            // What the project only keeps can be anything. No step was ever about it.
            if !Project::knows(&path) {
                continue;
            }
            let held = known.iter().map(|(_, n)| *n).max().unwrap_or_default();
            missed.extend(later(since.unwrap_or(held)).map(|(n, _)| *n));
            outside.push(path);
            continue;
        };
        if now.as_ref() == bytes {
            continue;
        }
        behind.stale.insert(path.clone());
        match now {
            Some(bytes) => _ = files.insert(path, bytes),
            None => _ = files.remove(&path),
        }
    }

    let (mut project, mut remarks) = Project::open(&files)?;
    (project.formats.journal, project.formats.here) = (newer, true);
    behind.raised.extend(project.formats.raised.clone());
    // What was made again here can come from commands of an older version. The other files that
    // it wrote are written again with the first command.
    let old = behind.raised.keys().chain(&behind.stale).cloned();
    let mut said = project.say_in(&kino_math::set(old));
    said.retain(|path| behind.stale.contains(path));
    for (path, bytes) in project.files_at(&said) {
        files.extend(bytes.map(|bytes| (path, bytes)));
    }
    remarks.extend(project.missing(&files));
    for file in restored.into_iter().filter(|path| files.contains_key(path)) {
        let say = "was empty, and was brought back from the history".into();
        remarks.push(Remark { file, line: 1, say });
    }
    if !outside.is_empty() {
        // Nobody knows whether the way back still fits.
        journal.order.clear();
    }
    let last = journal.last;
    let kept = usize::try_from(usual.work().undo.reopened).unwrap_or(usize::MAX);
    let (steps, done) = journal.kept(kept);
    let entries = steps.iter().zip(0..).map(|(step, i)| {
        let other_way = if i < done {
            step.back.clone()
        } else {
            step.forth.iter().rev().cloned().collect()
        };
        Entry::restore(step.step, &step.said, step.takes, step.turned(), other_way)
    });
    let history = match entries.collect::<Result<Vec<_>, _>>() {
        Ok(entries) => History::restore(entries, done, last),
        Err(_) => History::restore(Vec::new(), 0, last),
    };
    behind.steps = steps;
    let found = Found {
        kind: Kind::Project,
        project,
        remarks,
        history,
        files,
        outside,
        missed: missed.len() + unread.unwrap_or_default(),
    };
    Ok((found, behind))
}

/// The bytes of one file after some changes to its records. It is read alone, because a file
/// that is older than another one can hold the same record. Also the number of its format, when
/// that is older. `None` when it does not work.
fn redo<'a>(
    path: &str,
    bytes: Option<&Vec<u8>>,
    mut changes: impl Iterator<Item = &'a Change>,
) -> Option<(Option<Vec<u8>>, Option<u32>)> {
    let mut files = Files::from([("project.json".into(), ALONE.into())]);
    files.extend(bytes.map(|bytes| (path.into(), bytes.clone())));
    let mut alone = Project::open_as_is(&files).ok()?.0;
    changes
        .try_for_each(|change| alone.apply(change.clone()).map(|_| ()))
        .ok()?;
    let was = bytes.and_then(|_| alone.formats.raised.get(path).copied());
    let now = alone.files_at(&[path.into()].into()).remove(path)?;
    Some((now, was))
}

/// Which contents of a file hold everything up to which number.
#[derive(Default)]
struct Table {
    begin: u64,
    all: BTreeMap<String, Vec<(Option<String>, u64)>>,
    /// The files that may still be what they were before.
    moving: Vec<String>,
}

impl Table {
    /// A file nobody wrote about was not there when the journal began.
    fn of(&self, path: &str) -> Vec<(Option<String>, u64)> {
        let known = self.all.get(path).cloned();
        known.unwrap_or_else(|| vec![(None, self.begin)])
    }

    fn may_be_missing(&self, path: &str) -> bool {
        self.of(path).iter().any(|(hash, _)| hash.is_none())
    }

    fn add(&mut self, files: Hashes, n: u64) {
        for (path, hash) in files {
            let mut known = self.of(&path);
            known.push((hash, n));
            self.moving.push(path.clone());
            self.all.insert(path, known);
        }
    }

    fn settle(&mut self) {
        for path in self.moving.drain(..) {
            if let Some(known) = self.all.get_mut(&path) {
                known.drain(..known.len() - 1);
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How often somebody asked for [`now`].
    pub static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The number of every format that this program writes.
pub fn now() -> BTreeMap<String, u32> {
    #[cfg(test)]
    ASKED.set(ASKED.get() + 1);
    kino_math::map(formats().map(|(kind, is)| (kind.into(), is)))
}

#[derive(Default)]
struct Journal {
    table: Table,
    formats: BTreeMap<String, u32>,
    /// Whether what is written in it for these formats cannot be read any more.
    foreign: bool,
    /// Up to which number everything is in the files for sure.
    settled: u64,
    n: u64,
    last: u64,
    steps: BTreeMap<u64, Step>,
    /// The steps in the list, by number.
    order: Vec<u64>,
    /// Those up to this number are done, and those that were when the journal began.
    at: u64,
    began: u64,
    /// What happened under which number: the steps that were gone through, and whether forth.
    went: Vec<(u64, Vec<(u64, bool)>)>,
    /// How many bytes are whole lines.
    whole: usize,
    grown: bool,
}

impl Journal {
    /// Reads up to the first line that is not whole or does not follow. The error is a format
    /// that is newer.
    fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut all = Self::default();
        for line in bytes.split_inclusive(|byte| *byte == b'\n') {
            let read = Line::read(line, !all.foreign)?;
            if read.and_then(|line| all.add(line)).is_none() {
                break;
            }
            // Only the first line says which formats there are, and there can be very many others.
            if all.whole == 0 {
                all.formats_known()?;
            }
            all.whole += line.len();
        }
        Ok(all)
    }

    /// The error is a format that is newer.
    fn formats_known(&self) -> Result<(), String> {
        let now = now();
        let newer = |(kind, is): &(&String, &u32)| now.get(*kind).is_none_or(|now| *is > now);
        let newer = self.formats.iter().find(newer);
        newer.map_or(Ok(()), |(kind, is)| Err(format!("{kind}/{is}")))
    }

    /// The same without the steps that cannot be read any more. Then also how many commands may
    /// not be in the files.
    fn without_unread(mut self) -> (Self, Option<usize>) {
        if !self.foreign {
            return (self, None);
        }
        (self.steps, self.order, self.went) = Default::default();
        let lost = self.n - self.settled;
        (self, Some(lost as usize))
    }

    fn is_there(&self) -> bool {
        self.whole > 0
    }

    fn add(&mut self, line: Line) -> Option<()> {
        if matches!(line, Line::Head { .. }) == self.is_there() {
            return None;
        }
        self.grown |= !matches!(line, Line::Head { .. } | Line::Old(_));
        let follows = |n| n == self.n + 1;
        let mut line = line;
        if let Line::Old(step) | Line::New { step, .. } = &mut line {
            let mut changes = step.forth.iter_mut().chain(&mut step.back);
            changes
                .try_for_each(|change| change.raise(&self.formats))
                .ok()?;
        }
        match line {
            Line::Head {
                n,
                last,
                at,
                formats,
                files,
            } => {
                let was = |kind| formats.get(kind).copied().unwrap_or(1);
                self.foreign = now().keys().any(|kind| !fits(kind, was(kind)));
                (self.formats, self.settled) = (formats, n);
                self.table.begin = n;
                self.table.add(files, n);
                self.table.settle();
                (self.n, self.last, self.at, self.began) = (n, last, at, at);
            }
            Line::Old(step) => {
                self.order.push(step.step);
                self.steps.insert(step.step, step);
            }
            Line::New { n, step } if follows(n) => {
                self.order.truncate(self.done());
                self.order.push(step.step);
                self.went.push((n, vec![(step.step, true)]));
                (self.n, self.last, self.at) = (n, step.step, step.step);
                self.steps.insert(step.step, step);
            }
            Line::At { n, at, said } if follows(n) => {
                let turned = asked(&said)?;
                let from = self.done();
                (self.n, self.at) = (n, at);
                let to = self.done();
                let went: Vec<(u64, bool)> = if to < from {
                    let back = self.order[to..from].iter().rev();
                    back.map(|step| (*step, false)).collect()
                } else {
                    let forth = self.order[from..to].iter();
                    forth.map(|step| (*step, true)).collect()
                };
                for (step, _) in &went {
                    self.steps.get_mut(step)?.turned = Some(turned.clone());
                }
                self.went.push((n, went));
            }
            Line::Files { n, files } if n == self.n => self.table.add(files, n),
            Line::Settled(n) if n == self.n => {
                self.table.settle();
                self.settled = n;
            }
            _ => return None,
        }
        Some(())
    }

    fn done(&self) -> usize {
        self.order.partition_point(|step| *step <= self.at)
    }

    /// Every change there was to the records of a file, in the order it was made.
    fn by_file(&self) -> BTreeMap<String, Vec<(u64, &Change)>> {
        let mut files: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (n, went) in &self.went {
            for (step, forth) in went {
                let Some(step) = self.steps.get(step) else {
                    continue;
                };
                let changes: Vec<&Change> = if *forth {
                    step.forth.iter().collect()
                } else {
                    step.back.iter().rev().collect()
                };
                for change in changes {
                    files
                        .entry(change.at().file())
                        .or_default()
                        .push((*n, change));
                }
            }
        }
        files
    }

    /// What a file held at some time, made again from nothing. Only when the journal has all that
    /// was ever done to it, and the result is what it says was there.
    fn again(&self, path: &str, changes: &[(u64, &Change)]) -> Option<Vec<u8>> {
        let old = self.steps.range(..=self.began);
        let old = old.flat_map(|(_, step)| &step.forth);
        let old: Vec<&Change> = old.filter(|change| change.at().file() == path).collect();
        // The journal does not say with which formulas a project began.
        let begun = |calc| {
            let mut project = Project::default();
            project.settings.calc = calc;
            project.to_files().remove(path)
        };
        let begun: Vec<_> = match path {
            "project.json" => Calc::every().into_iter().map(begun).collect(),
            _ => vec![None],
        };
        self.table.all.get(path)?.iter().rev().find_map(|(is, n)| {
            let is = is.as_ref()?;
            begun.iter().find_map(|begun| {
                let since = changes.iter().filter(|(of, _)| of <= n);
                let all = old.iter().copied().chain(since.map(|(_, change)| *change));
                let made = redo(path, begun.as_ref(), all)?.0;
                made.filter(|bytes| hash(bytes) == *is)
            })
        })
    }

    /// The steps that stay, and how many of them are done.
    fn kept(mut self, most: usize) -> (Vec<Step>, usize) {
        let done = self.done();
        let older = self.order.len().saturating_sub(most);
        // The step where one is now always stays.
        let older = older.min(done.saturating_sub(1));
        let kept = self.order.drain(older..);
        let steps = kept.filter_map(|step| self.steps.remove(&step));
        (steps.collect(), done - older)
    }
}
