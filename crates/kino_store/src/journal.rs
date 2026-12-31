//! The journal: one line for everything that happened, each `sum json`. The sum says whether
//! the line is whole. The lines are explained in [`Line`].

use std::collections::BTreeMap;

use kino_commands::{Args, Entry, Envelope, History, Turned};
use kino_document::{Change, Is, Json, Project, number_of};
use sha2::{Digest, Sha256};

pub const JOURNAL: &str = ".history/journal";
/// What is not read any more, but was there before a newer version wrote over it.
pub const OLD: &str = ".history/old";
/// Everything that takes the place of a file is written here first.
pub const NEW: &str = ".history/new";

// The second one also says which formats the changes in it are written for. In the first one all
// of them had the number 1. The third one can swap pieces of data.
const VERSION: u32 = 3;

/// What was in files, or `None` where there was none.
pub type Hashes = BTreeMap<String, Option<String>>;

pub enum Line {
    /// The first line. Every file that is there, and it holds everything up to number `n`.
    /// `last` is the newest step there ever was. Up to step `at` all are done.
    Head {
        n: u64,
        last: u64,
        at: u64,
        /// The number of every format when it began.
        formats: BTreeMap<String, u32>,
        files: Hashes,
    },
    /// A step from before the first line, which can still be taken back or done again.
    Old(Step),
    /// A new step. What could be done again before is gone.
    New { n: u64, step: Step },
    /// Up to step `at` all are done now, and those after it are taken back.
    At { n: u64, at: u64, said: String },
    /// The files are about to be these, which hold everything up to number `n`.
    Files { n: u64, files: Hashes },
    /// They are these now, and not what they were before.
    Settled(u64),
}

/// One step of the history, with the way in both directions.
#[derive(Clone, Debug, Default)]
pub struct Step {
    pub step: u64,
    pub said: String,
    pub takes: Option<u64>,
    pub turned: Option<(String, String, Option<i64>)>,
    /// To be made from the first to the last.
    pub forth: Vec<Change>,
    /// To be made from the last to the first.
    pub back: Vec<Change>,
}

/// The steps of a history that was kept in no journal. There each has only the way to its other
/// side, and going there gives the way back. Afterwards the project is as it was.
pub fn steps_of(project: &mut Project, history: &History) -> Vec<Step> {
    // From the last change to the first, and what comes back is for the same direction.
    let mut go = |changes: &[Change]| -> Vec<Change> {
        let turned = changes.iter().rev().filter_map(|change| {
            let turned = project.apply(change.clone());
            debug_assert!(turned.is_ok(), "{turned:?}");
            turned.ok()
        });
        turned.collect()
    };
    let (done, undone) = (history.done(), history.undone());
    let forth: Vec<_> = done.rev().map(|entry| go(entry.other_way())).collect();
    forth.iter().rev().for_each(|way| _ = go(way));
    let back: Vec<_> = undone.map(|entry| go(entry.other_way())).collect();
    back.iter().rev().for_each(|way| _ = go(way));

    let step = |entry: &Entry, mut forth: Vec<Change>, back| {
        forth.reverse();
        let turned = entry.turned.as_ref();
        Step {
            step: entry.step,
            said: entry.said.to_string(),
            takes: entry.takes,
            turned: turned.map(|is| (is.name.to_string(), is.by.to_string(), is.when)),
            forth,
            back,
        }
    };
    let done = history.done().zip(forth.into_iter().rev());
    let done = done.map(|(entry, forth)| step(entry, forth, entry.other_way().into()));
    let undone = history.undone().zip(back);
    let undone = undone.map(|(entry, back)| step(entry, entry.other_way().into(), back));
    done.chain(undone).collect()
}

/// What a file holds, as short as is safe.
pub fn hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes)[..16])
}

/// All of it, as the name of an asset has it.
#[must_use]
pub fn sum(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The same of something that comes in pieces.
#[derive(Default)]
pub struct Sum(Sha256);

impl Sum {
    /// This comes next.
    pub fn add(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// That was all of it.
    #[must_use]
    pub fn finish(self) -> String {
        hex(&self.0.finalize())
    }
}

fn hex(bytes: &[u8]) -> String {
    let digit = |four: u8| char::from(b"0123456789abcdef"[usize::from(four)]);
    let digits = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    digits.map(digit).collect()
}

pub fn line(json: &Json) -> Vec<u8> {
    let mut text = String::new();
    json.write_line(&mut text);
    let sum = hex(&Sha256::digest(text.trim_end())[..8]);
    format!("{sum} {text}").into_bytes()
}

impl Line {
    pub fn write(self) -> Vec<u8> {
        let mut all = Vec::new();
        let mut add = |name: &str, is: Is| all.push((name.into(), Json::from(is)));
        match self {
            Self::Head {
                n,
                last,
                at,
                formats,
                files,
            } => {
                add("format", Is::Text(format!("journal/{VERSION}")));
                let formats = formats.into_iter();
                let formats = formats.map(|(kind, is)| (kind, number(is.into()).into()));
                add("formats", Is::Object(formats.collect()));
                add("n", number(n));
                add("last", number(last));
                add("at", number(at));
                add("files", hashes(files));
            }
            Self::Old(step) => step.write(&mut add),
            Self::New { n, step } => {
                add("n", number(n));
                step.write(&mut add);
            }
            Self::At { n, at, said } => {
                add("n", number(n));
                add("said", Is::Text(said));
                add("at", number(at));
            }
            Self::Files { n, files } => {
                add("n", number(n));
                add("files", hashes(files));
            }
            Self::Settled(n) => add("settled", number(n)),
        }
        line(&Is::Object(all).into())
    }

    /// `None` when it is damaged. The error is the format of a newer version. Without `changes`
    /// nobody could read those, and all steps are empty.
    pub fn read(line: &[u8], changes: bool) -> Result<Option<Self>, String> {
        let json = || {
            let (sum, json) = line.strip_suffix(b"\n")?.split_at_checked(17)?;
            let right = hex(&Sha256::digest(json)[..8]) + " ";
            let json = str::from_utf8(json)
                .ok()
                .filter(|_| sum == right.as_bytes())?;
            Args::new(Json::read_wrapped(json).ok()?).ok()
        };
        let Some(mut all) = json() else {
            return Ok(None);
        };
        match all.maybe::<String>("format") {
            Ok(Some(format)) if number_of("journal", &format).is_none_or(|is| is > VERSION) => {
                Err(format)
            }
            Ok(format) => Ok(Self::of(all, format.is_some(), changes)),
            Err(_) => Ok(None),
        }
    }

    fn of(mut all: Args, first: bool, changes: bool) -> Option<Self> {
        let count = |all: &mut Args, name| -> Option<Option<u64>> {
            let number: Option<i64> = all.maybe(name).ok()?;
            number.map_or(Some(None), |n| u64::try_from(n).ok().map(Some))
        };
        if let Some(n) = count(&mut all, "settled")? {
            return Some(Self::Settled(n));
        }
        let n = count(&mut all, "n")?;
        let at = count(&mut all, "at")?;
        let files = all.raw("files").map(read_hashes);
        if first {
            let last = count(&mut all, "last")??;
            let (n, at, files) = (n?, at?, files??);
            let formats: Option<BTreeMap<String, i64>> = all.maybe("formats").ok()?;
            let formats = formats.unwrap_or_default().into_iter();
            let formats = formats.map(|(kind, is)| Some((kind, u32::try_from(is).ok()?)));
            let formats = kino_math::map(formats.collect::<Option<Vec<_>>>()?);
            return Some(Self::Head {
                n,
                last,
                at,
                formats,
                files,
            });
        }
        if let Some(files) = files {
            let (n, files) = (n?, files?);
            return Some(Self::Files { n, files });
        }
        let said: String = all.take("said").ok()?;
        if let Some(at) = at {
            return Some(Self::At { n: n?, at, said });
        }
        let mut turned = None;
        if let Some(json) = all.raw("turned") {
            let mut all = Args::new(json).ok()?;
            let (name, by) = (all.take("name").ok()?, all.take("by").ok()?);
            turned = Some((name, by, all.maybe("when").ok()?));
        }
        let step = Step {
            step: count(&mut all, "step")??,
            said,
            takes: count(&mut all, "takes")?,
            turned,
            forth: read_changes(all.raw("do").filter(|_| changes))?,
            back: read_changes(all.raw("back").filter(|_| changes))?,
        };
        Some(match n {
            Some(n) => Self::New { n, step },
            None => Self::Old(step),
        })
    }
}

impl Step {
    fn write(self, add: &mut dyn FnMut(&str, Is)) {
        add("step", number(self.step));
        add("said", Is::Text(self.said));
        if let Some(step) = self.takes {
            add("takes", number(step));
        }
        if let Some((name, by, when)) = self.turned {
            let mut all = vec![
                ("name".into(), Is::Text(name).into()),
                ("by".into(), Is::Text(by).into()),
            ];
            all.extend(when.map(|when| ("when".into(), Is::Number(when.to_string()).into())));
            add("turned", Is::Object(all));
        }
        for (name, changes) in [("do", self.forth), ("back", self.back)] {
            add(name, Is::List(changes.iter().map(Change::write).collect()));
        }
    }

    pub fn turned(&self) -> Option<Turned> {
        self.turned.as_ref().map(|(name, by, when)| Turned {
            name: name.as_str().into(),
            by: by.as_str().into(),
            when: *when,
        })
    }
}

/// Who asked for it, as it is remembered on the steps it was about.
pub fn asked(said: &str) -> Option<(String, String, Option<i64>)> {
    let envelope = Envelope::of(Json::read_wrapped(said).ok()?).ok()?;
    Some((envelope.name, envelope.by, envelope.when))
}

fn number(n: u64) -> Is {
    Is::Number(n.to_string())
}

fn hashes(files: Hashes) -> Is {
    let hash = |hash: Option<String>| hash.map_or(Is::Nothing, Is::Text).into();
    Is::Object(
        files
            .into_iter()
            .map(|(path, is)| (path, hash(is)))
            .collect(),
    )
}

fn read_hashes(json: Json) -> Option<Hashes> {
    let Is::Object(all) = json.is else {
        return None;
    };
    let hash = |json: Json| match json.is {
        Is::Nothing => Some(None),
        Is::Text(hash) => Some(Some(hash)),
        _ => None,
    };
    let mut hashes = Hashes::new();
    for (path, is) in all {
        hashes.insert(path, hash(is)?);
    }
    Some(hashes)
}

fn read_changes(json: Option<Json>) -> Option<Vec<Change>> {
    let Some(json) = json else {
        return Some(Vec::new());
    };
    let Is::List(all) = json.is else { return None };
    all.into_iter().map(Change::read).collect()
}
