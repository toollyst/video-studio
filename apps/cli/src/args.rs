//! What stands behind a command: a project folder, and options in any order.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use kino_engine::{FLICKS_PER_SECOND, Time};

use crate::{Stop, defaults};

pub struct Args {
    pub project: PathBuf,
    given: BTreeMap<&'static str, OsString>,
}

/// How somebody wants pictures to be drawn: what that is called, and some numbers of their own.
#[derive(Clone)]
pub struct Look {
    name: Option<String>,
    own: [(&'static str, Option<u32>); 3],
}

impl Look {
    /// As the engine wants to hear it.
    pub fn with(&self, has_card: bool) -> Result<String, Stop> {
        let mut all = defaults::draws(self.name.as_deref(), || has_card)?;
        for (name, asked) in self.own {
            if let Some(asked) = asked {
                all.retain(|(is, _)| is != name);
                all.push((name.into(), f64::from(asked)));
            }
        }
        let all: Vec<_> = (all.iter())
            .map(|(name, is)| format!("{name:?}:{is}"))
            .collect();
        Ok(format!(r#"{{"files":{{{}}}}}"#, all.join(",")))
    }
}

impl Args {
    /// Something stands behind the options in `with` and nothing behind those in `without`.
    pub fn read(
        args: &[OsString],
        with: &[&'static str],
        without: &[&'static str],
    ) -> Result<Self, Stop> {
        let (mut project, mut given) = (None, BTreeMap::new());
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            if !text.starts_with('-') {
                if project.replace(arg).is_some() {
                    let what = format!("there is something too much: \"{text}\"");
                    let why = "only one project folder can be given, the rest are options";
                    let fix = "put a name that has a space in it into quotes";
                    return Err(Stop::unable(what, why, fix));
                }
                continue;
            }
            let known = [with, without].concat();
            let Some(name) = known.iter().find(|name| **name == text) else {
                let why = format!("this command knows {}", known.join(", "));
                let what = format!("there is no option \"{text}\"");
                return Err(Stop::unable(what, why, "kino --help says what they mean"));
            };
            let nothing = OsString::new();
            let value = if with.contains(name) {
                args.next()
            } else {
                Some(&nothing)
            };
            let value = value.ok_or_else(|| {
                let what = format!("nothing stands behind {name}");
                Stop::unable(what, "it needs a value", "kino --help says which")
            })?;
            if given.insert(*name, value.clone()).is_some() {
                let what = format!("{name} is given twice");
                let why = "only one of them can count";
                return Err(Stop::unable(what, why, "leave one of them out"));
            }
        }
        // An empty one is usually a variable in a shell that was never set.
        let project = project.filter(|project| !project.is_empty());
        let project = project.ok_or_else(|| {
            let what = "no project folder is given";
            let fix = "kino <command> <project folder> ...";
            Stop::unable(what, "it is missing or its name is empty", fix)
        });
        Ok(Self {
            project: project?.into(),
            given,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.given.contains_key(name)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        Some(self.given.get(name)?.to_string_lossy().into_owned())
    }

    /// Where it goes.
    pub fn to(&self, example: &str) -> Result<PathBuf, Stop> {
        let to = self.given.get("-o").filter(|to| !to.is_empty());
        to.map(PathBuf::from).ok_or_else(|| {
            let why = "it says where to put what is made";
            Stop::unable("-o is missing", why, format!("add -o {example}"))
        })
    }

    /// The one file it goes into, which ends with `end`.
    pub fn file(&self, end: &str) -> Result<PathBuf, Stop> {
        self.one_file(&[end]).map(|(to, _)| to)
    }

    /// The same when it can be one of several kinds, with the end that it has.
    pub fn one_file<'a>(&self, ends: &[&'a str]) -> Result<(PathBuf, &'a str), Stop> {
        let to = self.to(&format!("a{}", ends[0]))?;
        let name = to.to_string_lossy().to_lowercase();
        if let Some(end) = ends.iter().find(|end| name.ends_with(**end)) {
            return Ok((to, end));
        }
        let ends = ends.join(" or ");
        let what = format!("the file cannot be called \"{}\"", to.display());
        let why = format!("it becomes a {ends} file, whatever its name is");
        let fix = format!("give it a name that ends with {ends}");
        Err(Stop::unable(what, why, fix))
    }

    /// The first and the last frame that are wanted.
    pub fn range(&self) -> Result<[Option<i64>; 2], Stop> {
        let (from, to) = (self.frame("--from")?, self.frame("--to")?);
        if let (Some(from), Some(to)) = (from, to)
            && from > to
        {
            let what = format!("--from {from} comes after --to {to}");
            let why = "the pictures go from the first number to the second";
            return Err(Stop::unable(what, why, "give the smaller number to --from"));
        }
        Ok([from, to])
    }

    /// The number of a frame.
    pub fn frame(&self, name: &str) -> Result<Option<i64>, Stop> {
        let read = |text: &str| text.parse().ok().filter(|n| *n >= 0);
        let why = "frames are whole numbers, and the first one is 0";
        self.value(name, read, why, "60")
    }

    /// Points from left to right and from top to bottom.
    pub fn size(&self, name: &str) -> Result<Option<[u32; 2]>, Stop> {
        let read = |text: &str| {
            let (width, height) = text.split_once('x')?;
            let size = [width.parse().ok()?, height.parse().ok()?];
            (!size.contains(&0)).then_some(size)
        };
        let why = "a size is the width and the height in points with an x in between";
        self.value(name, read, why, "960x540")
    }

    /// How much is done for every picture.
    pub fn look(&self) -> Result<Look, Stop> {
        let name = self.text("--look");
        // Somebody wants to hear of a wrong name before anything else begins.
        defaults::draws(name.as_deref(), || true)?;
        let why = "every graphics card looks at the edges in a point once or 4 times";
        let samples = self.one_of("--samples", &[(1, 1_u32), (4, 4)], why)?;
        let read = |text: &str| text.parse::<u32>().ok().filter(|n| *n <= 16);
        let why = "it goes from 0, for no dark corners, to 16";
        let ways = self.value("--ways", read, why, "2")?;
        let read = |text: &str| text.parse::<u32>().ok().filter(|n| (1..=1024).contains(n));
        let why = "it goes from 1 to 1024";
        let stack = self.value("--stack", read, why, "16")?;
        let own = [("samples", samples), ("ways", ways), ("pictures", stack)];
        Ok(Look { name, own })
    }

    /// One of a few numbers, and what it stands for.
    pub fn one_of<T: Copy>(
        &self,
        name: &str,
        all: &[(u32, T)],
        why: &str,
    ) -> Result<Option<T>, Stop> {
        let read = |text: &str| {
            let number: u32 = text.parse().ok()?;
            all.iter().find(|(is, _)| *is == number).map(|(_, is)| *is)
        };
        self.value(name, read, why, &all[0].0.to_string())
    }

    /// A word that `read` knows.
    pub fn word<T>(
        &self,
        name: &str,
        read: impl Fn(&str) -> Option<T>,
        why: &str,
        example: &str,
    ) -> Result<Option<T>, Stop> {
        self.value(name, read, why, example)
    }

    pub fn value<T>(
        &self,
        name: &str,
        read: impl Fn(&str) -> Option<T>,
        why: &str,
        example: &str,
    ) -> Result<Option<T>, Stop> {
        let Some(text) = self.text(name) else {
            return Ok(None);
        };
        let value = read(&text)
            .ok_or_else(|| cannot_be(name, &text, why, &format!("try {name} {example}")));
        value.map(Some)
    }
}

pub fn cannot_be(name: &str, text: &str, why: &str, fix: &str) -> Stop {
    Stop::unable(format!("{name} cannot be \"{text}\""), why, fix)
}

/// Seconds with an `s` at the end, or flicks.
pub fn time(text: &str) -> Option<Time> {
    let Some(seconds) = text.strip_suffix('s') else {
        return text.parse().ok().map(Time::from_flicks);
    };
    let flicks = seconds.parse::<f64>().ok()? * FLICKS_PER_SECOND as f64;
    // Further away there are no flicks to count.
    (flicks.abs() < i64::MAX as f64).then(|| Time::from_flicks(flicks.round() as i64))
}
