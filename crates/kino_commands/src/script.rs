//! Commands as a text, one on every line:
//!
//! ```text
//! # Two shots of one box.
//! seed 1767225600000
//! box = entity.create {"name":"Box","kind":"shape","body":{"shape":"box"}}
//! entity.rename {"entity":"$box","name":"Crate"}
//! ```
//!
//! What begins with `$` is the id of what an earlier line made (`$$` stands for one `$`). Ids of
//! new records may be left out. They come from the seed and from how many there were before, so
//! the same text always makes the same project.
//!
//! A line `with color [0,0,0]` lets whoever runs the text say what `$color` is, and says what it is
//! when they do not.
//!
//! After a line `scope all`, a camera also changes when several shots are taken with it.
//! `camera.forkForShot` gives one of them a camera of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use kino_document::{EntityId, Files, Is, Json, Project, Remark, SeedId};

use crate::commands::find;
use crate::envelope::{Envelope, Refusal, Scope};
use crate::history::History;
use crate::work::Done;

/// What came out of a text of commands.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// The project afterwards.
    pub files: Files,
    /// How many commands ran.
    pub commands: usize,
}

/// Why it could not be done.
#[derive(Clone, Debug, PartialEq)]
pub enum Wrong {
    /// The project cannot be read.
    Project(Remark),
    /// A command was refused.
    Command {
        /// Counted from 1.
        line: u32,
        /// Why.
        refusal: Refusal,
    },
    /// Whoever was told about each command wanted it to end.
    Stopped(String),
}

impl From<Remark> for Wrong {
    fn from(remark: Remark) -> Self {
        Self::Project(remark)
    }
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Project(remark) => remark.fmt(f),
            Self::Stopped(why) => f.write_str(why),
            Self::Command { line, refusal } => {
                write!(f, "line {line}: {}", refusal.say)?;
                let mut fix = refusal.fix.iter();
                fix.try_for_each(|fix| write!(f, "\n  {fix}"))
            }
        }
    }
}

impl std::error::Error for Wrong {}

/// Runs the commands in `text` on the project in `files`, or on an empty one when there are no
/// files.
///
/// # Errors
/// When the project cannot be read, or at the first line that is refused.
pub fn run_file(files: &Files, text: &str) -> Result<Ran, Wrong> {
    let mut project = if files.is_empty() {
        Project::default()
    } else {
        Project::open(files)?.0
    };
    let commands = run_text(
        &mut project,
        &mut History::default(),
        files,
        text,
        |_, _, _| Ok(()),
    )?;
    Ok(Ran {
        files: project.to_files(),
        commands,
    })
}

/// The same on a project that is open, and on what was done to it so far. `files` are those of
/// the project: new ids are none that stand there. `after` is told about every command that
/// ran, with its line, and can end it all. Gives how many commands ran.
///
/// # Errors
/// At the first line that is refused, or when `after` gives a reason to stop. What the lines
/// before it did stays.
pub fn run_text(
    project: &mut Project,
    history: &mut History,
    files: &Files,
    text: &str,
    mut after: impl FnMut(u32, &Project, &mut History) -> Result<(), String>,
) -> Result<usize, Wrong> {
    Script::new(files, text).run(project, history, text, &mut after)
}

/// Who is told about every command that ran.
type After<'a> = dyn FnMut(u32, &Project, &mut History) -> Result<(), String> + 'a;

/// A text while it runs.
pub(crate) struct Script {
    /// Where the ids come from instead, for something that is new in the whole world.
    own: Option<SeedId>,
    /// What somebody says that the text asks for. What is left in the end is nothing it knows.
    with: BTreeMap<String, Json>,
    /// What it asked for.
    values: BTreeMap<String, Json>,
    seed: u64,
    seeded: bool,
    /// How many new ids there were.
    count: u64,
    /// The letters of ids that are taken.
    taken: BTreeSet<String>,
    /// What the lines before have made.
    names: BTreeMap<String, String>,
    commands: usize,
    /// Whether somebody said that all shots change with their camera.
    all: bool,
}

impl Script {
    /// One that takes its ids from this one, and with what somebody says.
    pub fn seeded_by(own: SeedId, with: BTreeMap<String, Json>) -> Self {
        Self {
            own: Some(own),
            with,
            ..Self::new(&Files::default(), "")
        }
    }

    pub fn run(
        &mut self,
        project: &mut Project,
        history: &mut History,
        text: &str,
        after: &mut After<'_>,
    ) -> Result<usize, Wrong> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (text, line) in text.lines().zip(1..) {
            let before = self.commands;
            let done = self.line(project, history, text);
            done.map_err(|refusal| Wrong::Command { line, refusal })?;
            if self.commands > before {
                after(line, project, history).map_err(Wrong::Stopped)?;
            }
        }
        match self.with.keys().next() {
            Some(name) => Err(Wrong::Stopped(format!("nothing here takes a \"{name}\""))),
            None => Ok(self.commands),
        }
    }

    fn new(files: &Files, text: &str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // FNV-1a, not over the ends of the lines, because those differ between systems.
        let bytes = text.lines().flat_map(|line| line.bytes().chain(*b"\n"));
        let hash = bytes.fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let mut taken = BTreeSet::new();
        let paths = files.keys().map(String::as_bytes);
        for bytes in paths.chain(files.values().map(Vec::as_slice)) {
            ids_in(bytes, &mut taken);
        }
        Self {
            own: None,
            with: BTreeMap::new(),
            values: BTreeMap::new(),
            seed: hash & 0xffff_ffff_ffff,
            seeded: false,
            count: 0,
            taken,
            names: BTreeMap::new(),
            commands: 0,
            all: false,
        }
    }

    fn line(&mut self, project: &mut Project, history: &mut History, line: &str) -> Done {
        let line = without_note(line).trim();
        if line.is_empty() {
            return Ok(());
        }
        if let Some(asks) = line.strip_prefix("with ") {
            return self.ask(asks.trim());
        }
        let (head, args) = line.split_at(line.find('{').unwrap_or(line.len()));
        let (label, command) = match head.split_once('=') {
            Some((label, command)) => (Some(label.trim()), command.trim()),
            None => (None, head.trim()),
        };
        if let (None, Some(seed)) = (label, command.strip_prefix("seed ")) {
            return self.seed(seed.trim());
        }
        if (label, command, args) == (None, "scope all", "") {
            self.all = true;
            return Ok(());
        }
        if command.is_empty() || command.contains(|c: char| c.is_whitespace() || c == '"') {
            let why = "this is not a command";
            return Err(Refusal::bad(why).fix("a line looks like: name = command {\"…\":…}"));
        }
        let mut args = match args {
            "" => Is::Object(Vec::new()).into(),
            args => Json::read(args, 1)?,
        };
        self.put_ids(&mut args)?;
        self.add_ids(command, &mut args);
        let id = label.map(|label| self.label(label, command, &args));
        let id = id.transpose()?;
        let envelope = Envelope {
            name: command.into(),
            args,
            by: "script".into(),
            base: None,
            group: None,
            seen_shot: None,
            scope: self.all.then_some(Scope::All),
            seed: None,
            when: None,
        };
        history.run(project, envelope)?;
        self.names.extend(id);
        self.commands += 1;
        Ok(())
    }

    /// Takes what somebody says for this name, or what the text does.
    fn ask(&mut self, asks: &str) -> Done {
        let (name, usual) = asks.split_once(char::is_whitespace).unwrap_or((asks, ""));
        self.is_new(name)?;
        let usual = Json::read(usual.trim(), 1)?;
        let is = self.with.remove(name).unwrap_or(usual);
        self.values.insert(name.into(), is);
        Ok(())
    }

    /// Whether something can be called so.
    fn is_new(&self, name: &str) -> Done {
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            let why = format!("\"{name}\" is not a name");
            return Err(Refusal::bad(why).fix("names are made of letters, digits and _"));
        }
        if self.names.contains_key(name) || self.values.contains_key(name) {
            let why = format!("\"{name}\" is already the name of something");
            return Err(Refusal::bad(why));
        }
        Ok(())
    }

    fn seed(&mut self, seed: &str) -> Done {
        if self.seeded || self.commands > 0 {
            let why = "the seed has to come once, before the first command";
            return Err(Refusal::bad(why));
        }
        let seed = seed.parse().ok().filter(|seed| *seed < 1 << 48);
        let why = "the seed should be a whole number from 0 to 281474976710655";
        self.seed = seed.ok_or_else(|| Refusal::bad(why))?;
        self.seeded = true;
        Ok(())
    }

    /// The name at the beginning of a line, and the id it stands for.
    fn label(&self, label: &str, command: &str, args: &Json) -> Done<(String, String)> {
        self.is_new(label)?;
        let makes_one = |new: &[Option<(&str, _)>]| new.iter().flatten().any(|new| new.0 == "id");
        if command.starts_with("history.") || !makes_one(find(command)?.new) {
            let why = format!("{command} makes nothing that could have a name");
            return Err(Refusal::bad(why));
        }
        let id = match &args.is {
            Is::Object(all) => all.iter().find(|(name, _)| name == "id"),
            _ => None,
        };
        // When this is not an id, the command says so.
        let id = id.and_then(|(_, id)| id.is.text()).unwrap_or_default();
        Ok((label.into(), id.into()))
    }

    /// Puts ids where the text has names.
    fn put_ids(&self, json: &mut Json) -> Done {
        match &mut json.is {
            Is::Text(text) => {
                if let Some(name) = text.strip_prefix('$') {
                    if let Some(value) = self.values.get(name) {
                        json.is = value.is.clone();
                        return Ok(());
                    }
                    *text = match self.names.get(name) {
                        _ if name.starts_with('$') => name.into(),
                        Some(id) => id.clone(),
                        None => {
                            let why = format!("no line before this one makes \"{name}\"");
                            return Err(Refusal::unknown(why));
                        }
                    };
                }
                Ok(())
            }
            Is::List(all) => all.iter_mut().try_for_each(|one| self.put_ids(one)),
            Is::Object(all) => all.iter_mut().try_for_each(|(_, one)| self.put_ids(one)),
            _ => Ok(()),
        }
    }

    /// Adds the ids of new records that were left out. What is wrong here is refused later.
    fn add_ids(&mut self, command: &str, args: &mut Json) {
        let Is::Object(all) = &mut args.is else {
            return;
        };
        let has = |all: &[(String, Json)], name| all.iter().any(|(is, _)| is == name);
        let new = find(command).map(|command| command.new).unwrap_or_default();
        for (field, kind) in new.iter().flatten() {
            let instead = *field == "newLocation" && has(all, "location");
            if !instead && !has(all, field) {
                let id = Is::Text(self.new_id(kind));
                all.push(((*field).into(), id.into()));
            }
        }
        let commands = all.iter_mut().find(|(name, _)| name == "commands");
        let Some((
            _,
            Json {
                is: Is::List(inside),
                ..
            },
        )) = commands.filter(|_| command == "batch")
        else {
            return;
        };
        for one in inside {
            let Is::Object(one) = &mut one.is else {
                continue;
            };
            let name = one.iter().find(|(name, _)| name == "name");
            let name = name.and_then(|(_, name)| name.is.text()).map(String::from);
            if !has(one, "args") {
                one.push(("args".into(), Is::Object(Vec::new()).into()));
            }
            if let (Some(name), Some((_, args))) =
                (name, one.iter_mut().find(|(name, _)| name == "args"))
            {
                self.add_ids(&name, args);
            }
        }
    }

    fn new_id(&mut self, kind: &str) -> String {
        loop {
            self.count += 1;
            if let Some(own) = self.own {
                return own.nth(self.count, kind);
            }
            let mut random = [0; 10];
            random[2..].copy_from_slice(&self.count.to_be_bytes());
            let id = EntityId::new(self.seed + self.count, random).to_string();
            let letters = id[3..].to_string();
            if self.taken.insert(letters.clone()) {
                return format!("{kind}_{letters}");
            }
        }
    }
}

/// The line up to a `#` that is not inside a text.
fn without_note(line: &str) -> &str {
    let (mut text, mut escaped) = (false, false);
    for (at, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if text => escaped = true,
            '"' => text = !text,
            '#' if !text => return &line[..at],
            _ => {}
        }
    }
    line
}

/// Collects what looks like the letters of an id.
fn ids_in(bytes: &[u8], ids: &mut BTreeSet<String>) {
    for part in bytes.split(|byte| *byte == b'_').skip(1) {
        if let Some(Ok(letters)) = part.get(..26).map(str::from_utf8)
            && letters.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            ids.insert(letters.into());
        }
    }
}
