use std::collections::{BTreeMap, BTreeSet};

use kino_commands::{History, Logged};
use kino_document::{Files, Place, Project, kind_at};

use crate::disk::{Disk, Result};
use crate::journal::{Hashes, JOURNAL, Line, NEW, OLD, Step, hash, steps_of};
use crate::recover::{Found, Kind, Trouble, now, read};

/// The place where an open project is kept.
#[derive(Debug)]
pub struct Store<D> {
    disk: D,
    /// The number of the newest line.
    n: u64,
    /// What to do before the first command is written.
    begin: Option<Begin>,
    /// What the files hold.
    on_disk: Hashes,
    /// The files that are older than the journal.
    stale: BTreeSet<String>,
    /// The files on the disk that have an older format, each with its number. The first command
    /// makes all of them new.
    raised: BTreeMap<String, u32>,
    /// A journal that is kept when a new one is begun.
    unread: Option<Vec<u8>>,
    /// How many commands these do not hold.
    commands: usize,
    /// Whether there was one since somebody last told the time, and when that was.
    news: bool,
    since: u64,
    synced: bool,
    written: BTreeSet<String>,
    /// Whether the disk ever took something.
    works: bool,
    failed: Option<String>,
    /// Why nothing may ever be written there.
    read_only: Option<String>,
}

/// How a journal begins: with these steps, and with these files when there is no project.
#[derive(Debug, Default)]
struct Begin {
    files: Option<Files>,
    last: u64,
    at: u64,
    steps: Vec<Step>,
}

impl<D: Disk> Store<D> {
    /// Opens the project in a folder to go on with it. Where there is none, `new` begins with
    /// the first command. Until then nothing is written there, and nothing ever when it can only
    /// be read: [`Project::read_only`].
    ///
    /// # Errors
    /// When the folder cannot be read or written, or what is in it is no project.
    pub fn open(disk: D, new: &Project) -> std::result::Result<(Self, Found), Trouble> {
        Self::open_as(disk, new, false)
    }

    /// The same for a project that somebody else had until now, who can wake up and still add to
    /// the journal that is there, or never lets go of it. So a new one begins right away, and
    /// nothing is added to that one.
    ///
    /// # Errors
    /// When the folder cannot be read or written, or what is in it is no project.
    pub fn take_over(disk: D, new: &Project) -> std::result::Result<(Self, Found), Trouble> {
        Self::open_as(disk, new, true)
    }

    fn open_as(disk: D, new: &Project, over: bool) -> std::result::Result<(Self, Found), Trouble> {
        let (mut found, behind) = read(&disk, &new.usual)?;
        found.project.usual = new.usual.clone();
        let mut store = Self {
            disk,
            n: behind.n,
            begin: None,
            on_disk: behind.on_disk,
            stale: behind.stale,
            raised: behind.raised,
            unread: behind.unread,
            commands: 0,
            news: false,
            since: 0,
            synced: true,
            written: BTreeSet::new(),
            works: false,
            failed: None,
            read_only: found.project.read_only(),
        };
        if found.kind != Kind::Project {
            let files = new.to_files();
            (found.project, _) = Project::open(&files)?;
            found.project.usual = new.usual.clone();
            store.begin = Some(Begin {
                files: Some(files),
                ..Begin::default()
            });
        } else if store.read_only.is_some() {
            return Ok((store, found));
        } else if !behind.journal {
            store.begin = Some(Begin::default());
        } else if over
            || behind.whole.is_some()
            || behind.grown
            || !store.stale.is_empty()
            || !found.outside.is_empty()
        {
            let whole = match behind.whole {
                None if over && !store.stale.is_empty() => store.disk.read(JOURNAL)?,
                whole => whole,
            };
            let done = store.catch_up(&found, whole, behind.steps);
            store.did(done)?;
        } else if behind.other {
            store.begin = Some(Begin {
                files: None,
                last: found.history.last(),
                at: found.history.at(),
                steps: behind.steps,
            });
        }
        Ok((store, found))
    }

    /// Brings the files up to the journal, and then begins a new one. In another order
    /// something could be lost on the way. `whole` takes the place of the journal before that.
    fn catch_up(&mut self, found: &Found, whole: Option<Vec<u8>>, steps: Vec<Step>) -> Result<()> {
        if let Some(whole) = whole {
            self.put_journal(&whole)?;
        }
        if !self.stale.is_empty() {
            let stale = std::mem::take(&mut self.stale).into_iter();
            let files = stale.map(|path| (path.clone(), found.files.get(&path).cloned()));
            self.put_files(kino_math::map(files))?;
        }
        self.put_head(found.history.last(), found.history.at(), steps)
    }

    /// Writes the new project down right now, with everything that was done to it before it had
    /// a folder. When this comes back, all of it is saved.
    ///
    /// # Errors
    /// When the disk does not take it.
    pub fn begin(&mut self, project: &mut Project, history: &mut History) -> Result<()> {
        self.works()?;
        // This is among the steps.
        history.take_logged();
        let steps = steps_of(project, history);
        // All of it is written new, and what is somewhere else is no longer about this place.
        if std::mem::take(&mut project.formats.here) {
            project.formats.raised.clear();
        }
        let done = self.start();
        let done = done.and_then(|()| self.put_head(history.last(), history.at(), steps));
        self.did(done)
    }

    /// Writes down what the last command did. It is only saved after [`Store::sync`].
    ///
    /// # Errors
    /// When the disk does not take it. Then nothing more is written: what was saved is found
    /// when the project is opened again.
    pub fn keep(&mut self, history: &mut History) -> Result<()> {
        self.works()?;
        let Some(logged) = history.take_logged() else {
            return Ok(());
        };
        let done = self.log(history, logged);
        self.did(done)
    }

    fn log(&mut self, history: &History, logged: Logged) -> Result<()> {
        self.start()?;
        let n = self.n + 1;
        let line = match (logged.forth, history.done().last()) {
            (Some(forth), Some(entry)) => Line::New {
                n,
                step: Step {
                    step: entry.step,
                    said: logged.said.into(),
                    takes: entry.takes,
                    turned: None,
                    forth,
                    back: entry.other_way().into(),
                },
            },
            _ => Line::At {
                n,
                at: history.at(),
                said: logged.said.into(),
            },
        };
        self.disk.append(JOURNAL, &line.write())?;
        self.n = n;
        self.stale.extend(logged.touched.iter().map(Place::file));
        self.stale.extend(self.raised.keys().cloned());
        self.commands += 1;
        (self.news, self.synced, self.works) = (true, false, true);
        Ok(())
    }

    /// Comes back when all commands so far are saved.
    ///
    /// # Errors
    /// When the disk does not say so, or did not take one of them.
    pub fn sync(&mut self) -> Result<()> {
        self.works()?;
        if !self.synced {
            let done = self.disk.sync(JOURNAL);
            self.did(done)?;
            self.synced = true;
        }
        Ok(())
    }

    /// Tells the time, in milliseconds from any beginning. Writes the files when it is time to.
    /// To be called after every command, and once more when nothing was done for as long as
    /// `defaults/work.json` says.
    ///
    /// # Errors
    /// When the disk does not take them.
    pub fn tick(&mut self, project: &Project, now: u64) -> Result<()> {
        self.works()?;
        if std::mem::take(&mut self.news) {
            self.since = now;
        }
        // To write them takes as long as they are, so in a big project it is worth it less often.
        let save = &project.usual.work().save;
        let many = usize::try_from(save.commands).unwrap_or(usize::MAX);
        let many = many.max(project.records() / 4);
        let rest = (save.after * 1000.0) as u64;
        if self.commands >= many || now.saturating_sub(self.since) >= rest {
            return self.close(project);
        }
        Ok(())
    }

    /// Writes the files right now, for when the project is left. It can still go on.
    ///
    /// # Errors
    /// When the disk does not take them.
    pub fn close(&mut self, project: &Project) -> Result<()> {
        self.works()?;
        if self.commands == 0 {
            return Ok(());
        }
        let files = project.files_at(&std::mem::take(&mut self.stale));
        let done = self.put_files(files);
        self.did(done)?;
        self.commands = 0;
        self.synced = true;
        Ok(())
    }

    /// Whether something was done that is not in the files yet.
    pub fn waits(&self) -> bool {
        self.commands > 0
    }

    /// How many files were written or removed so far.
    pub fn written(&self) -> usize {
        self.written.len()
    }

    /// The disk itself, for whoever does the same to another one.
    pub fn disk(&mut self) -> &mut D {
        &mut self.disk
    }

    fn start(&mut self) -> Result<()> {
        let Some(begin) = self.begin.take() else {
            return Ok(());
        };
        self.put_head(begin.last, begin.at, begin.steps)?;
        let Some(new) = begin.files else {
            return Ok(());
        };
        // Some can be left of a project that never got as far as this.
        let left = self.on_disk.keys().map(|path| (path.clone(), None));
        let mut files: BTreeMap<_, _> = kino_math::map(left);
        files.extend(new.into_iter().map(|(path, bytes)| (path, Some(bytes))));
        // It is a project from here on, so all others have to be there for sure.
        let last = files.remove_entry(&Place::Project.file());
        if !files.is_empty() {
            self.put_files(files)?;
        }
        self.put_files(kino_math::map(last))
    }

    /// Replaces files. First the journal knows both what they were and what they will be.
    fn put_files(&mut self, mut files: BTreeMap<String, Option<Vec<u8>>>) -> Result<()> {
        let hashes = files.iter();
        let hashes = hashes.map(|(path, is)| (path.clone(), is.as_deref().map(hash)));
        let (n, hashes) = (self.n, kino_math::map::<_, Option<String>>(hashes));
        files.retain(|path, _| self.on_disk.get(path).cloned().flatten() != hashes[path]);
        // Before the first of them is another one, all of them are kept as they were.
        let mut old = Vec::new();
        for path in files.keys() {
            if let Some(number) = self.raised.get(path) {
                let to = format!("{OLD}/{}-{number}/{path}", kind_at(path));
                old.push((to, Some(self.disk.read(path)?.unwrap_or_default())));
            }
        }
        self.replace(&old)?;
        let after = hashes.clone();
        let line = Line::Files { n, files: hashes };
        self.disk.append(JOURNAL, &line.write())?;
        self.disk.sync(JOURNAL)?;
        let files: Vec<_> = files.into_iter().collect();
        self.replace(&files)?;
        self.on_disk.extend(after);
        self.on_disk.retain(|_, hash| hash.is_some());
        for (path, _) in files {
            self.raised.remove(&path);
            self.written.insert(path);
        }
        self.disk.append(JOURNAL, &Line::Settled(n).write())?;
        self.disk.sync(JOURNAL)
    }

    /// Writes files, and removes those without bytes. When it comes back, the disk has them.
    fn replace(&mut self, files: &[(String, Option<Vec<u8>>)]) -> Result<()> {
        for (path, bytes) in files {
            match bytes {
                Some(bytes) => self.put(path, bytes)?,
                None => self.disk.remove(path)?,
            }
        }
        self.put_names(files.iter().map(|(path, _)| path))
    }

    /// Writes one, which is only there for sure after [`Store::put_names`].
    pub(crate) fn put(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.disk.write(NEW, bytes)?;
        self.disk.sync(NEW)?;
        self.disk.rename(NEW, path)
    }

    /// Before the disk has the names of new files, the old ones can still come back.
    pub(crate) fn put_names<'a>(&mut self, paths: impl Iterator<Item = &'a String>) -> Result<()> {
        let mut folders = BTreeSet::new();
        for path in paths {
            folders.insert("");
            folders.extend(path.match_indices('/').map(|(at, _)| &path[..at]));
        }
        folders.iter().try_for_each(|folder| self.disk.sync(folder))
    }

    /// Begins a new journal, which knows the files as they are now.
    fn put_head(&mut self, last: u64, at: u64, steps: Vec<Step>) -> Result<()> {
        let (n, files) = (self.n, self.on_disk.clone());
        let formats = now();
        let head = Line::Head {
            n,
            last,
            at,
            formats,
            files,
        };
        let mut journal = head.write();
        for step in steps {
            journal.extend(Line::Old(step).write());
        }
        self.put_journal(&journal)
    }

    fn put_journal(&mut self, bytes: &[u8]) -> Result<()> {
        if let Some(unread) = self.unread.take() {
            self.replace(&[(format!("{OLD}/journal"), Some(unread))])?;
        }
        self.disk.write(NEW, bytes)?;
        self.works = true;
        self.disk.sync(NEW)?;
        self.disk.rename(NEW, JOURNAL)?;
        self.disk.sync(".history")?;
        self.disk.sync("")
    }

    pub(crate) fn may_write(&self) -> Result<()> {
        self.read_only.clone().map_or(Ok(()), Err)?;
        self.works()
    }

    fn works(&self) -> Result<()> {
        self.failed.clone().map_or(Ok(()), Err)
    }

    /// A disk that failed once is not asked again: nobody knows what it did.
    fn did(&mut self, done: Result<()>) -> Result<()> {
        done.map_err(|why| {
            let why = if self.works {
                why
            } else {
                format!("this folder cannot be written to: {why}")
            };
            self.failed = Some(why.clone());
            why
        })
    }
}
