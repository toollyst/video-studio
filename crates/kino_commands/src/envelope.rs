use kino_document::{Field, Is, Json, PlacementId, Problem, SeedId, ShotId};

use crate::args::Args;
use crate::shared::Shared;

/// A command on its way: what to do, and who asks for it.
///
/// ```json
/// {"name":"placement.move", "args":{"placement":"pl_…", "p":[1,0,2]}, "by":"pe_me",
///  "base":0, "group":"", "seenShot":"sh_…", "when":1767225600000}
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    /// One of the commands in `commands/mod.rs`, or `history.undo`, `history.redo`,
    /// `history.goTo` and `history.undoThis`.
    pub name: String,
    /// What the command needs to know, a group.
    pub args: Json,
    /// A person (`pe_…`), `script`, `plugin` or `agent`.
    pub by: String,
    /// The state of the project the command was made for. Only kept so far.
    pub base: Option<i64>,
    /// Commands of one group belong together. Only kept so far.
    pub group: Option<String>,
    /// The shot that was on screen.
    pub seen_shot: Option<ShotId>,
    /// How far it goes when it changes a camera that several shots are taken with. Without it, that
    /// is refused.
    pub scope: Option<Scope>,
    /// All ids of a camera for this shot alone come from this.
    pub seed: Option<SeedId>,
    /// Milliseconds since 1970. Only the caller has a clock.
    pub when: Option<i64>,
}

/// Which shots change with their camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Only the one on screen, which gets a camera of its own for it.
    ThisShot,
    /// All that are taken with it.
    All,
}

impl Scope {
    const NAMES: [(Self, &str); 2] = [(Self::ThisShot, "thisShot"), (Self::All, "all")];

    fn read(name: &str) -> Result<Self, Refusal> {
        let is = Self::NAMES.into_iter().find(|(_, is)| *is == name);
        let why = "\"scope\" is thisShot or all";
        is.map(|(scope, _)| scope).ok_or_else(|| Refusal::bad(why))
    }

    fn name(self) -> String {
        let is = Self::NAMES.into_iter().find(|(is, _)| *is == self);
        is.map_or_else(String::new, |(_, name)| name.into())
    }
}

impl Envelope {
    /// Reads it from JSON.
    ///
    /// # Errors
    /// When something in it is wrong or unknown.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        Self::of(Json::read(text, 1)?)
    }

    /// The same for what was read already.
    ///
    /// # Errors
    /// When something in it is wrong or unknown.
    pub fn of(json: Json) -> Result<Self, Refusal> {
        let mut all = Args::new(json)?;
        let envelope = Self {
            name: all.take("name")?,
            args: all
                .raw("args")
                .unwrap_or_else(|| Is::Object(Vec::new()).into()),
            by: all.take("by")?,
            base: all.maybe("base")?,
            group: all.maybe("group")?,
            seen_shot: all.maybe("seenShot")?,
            scope: all
                .maybe::<String>("scope")?
                .map(|name| Scope::read(&name))
                .transpose()?,
            seed: all.maybe("seed")?,
            when: all.maybe("when")?,
        };
        all.end()?;
        if !envelope.by.starts_with("pe_")
            && !["script", "plugin", "agent"].contains(&&*envelope.by)
        {
            let why = "\"by\" should be script, plugin, agent or an id that begins with \"pe_\"";
            return Err(Refusal::bad(why));
        }
        for (name, number) in [("base", envelope.base), ("when", envelope.when)] {
            if number.is_some_and(|number| number < 0) {
                return Err(Refusal::bad(format!("\"{name}\" should not be below 0")));
            }
        }
        Ok(envelope)
    }

    /// As one line of JSON that [`Envelope::read`] takes.
    #[must_use]
    pub fn write(&self) -> String {
        let mut all = vec![
            ("name".into(), self.name.write()),
            ("args".into(), self.args.clone()),
            ("by".into(), self.by.write()),
        ];
        let scope = self.scope.map(Scope::name);
        let others: [(&str, &dyn Field); 6] = [
            ("base", &self.base),
            ("group", &self.group),
            ("seenShot", &self.seen_shot),
            ("scope", &scope),
            ("seed", &self.seed),
            ("when", &self.when),
        ];
        let others = others.map(|(name, field)| (name.into(), field.write()));
        all.extend(
            others
                .into_iter()
                .filter(|(_, json)| json.is != Is::Nothing),
        );
        let mut line = String::new();
        Json::from(Is::Object(all)).write_line(&mut line);
        line.truncate(line.trim_end().len());
        line
    }
}

/// Why a command was not done. The project is as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// For programs.
    pub code: Code,
    /// For people.
    pub say: String,
    /// What to do instead, when there is something to say.
    pub fix: Option<String>,
    /// What stands in the way, when that is something that is pinned.
    pub at: Option<PlacementId>,
    /// Which shots would change with the one on screen.
    pub shared: Option<Box<Shared>>,
}

/// The kinds of refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// What the command points at is not there.
    UnknownId,
    /// The type or the form is wrong, or there is no such name.
    BadValue,
    /// The type is right, but nothing can have this value.
    OutOfRange,
    /// Something that was done later would be lost or broken.
    LaterChange,
    /// The one does not go on where the other ends.
    NotContinuous,
    /// Somebody else did it.
    NotYours,
    /// Something would need itself.
    Cycle,
    /// It is pinned.
    Pinned,
    /// The moments on a path would not follow each other.
    TimeOrder,
    /// A path would not begin at a moment.
    NoFirstTime,
    /// A direction would not have the length 1, or something the size 0.
    BadNumber,
    /// The light of the sky would not be a sun that stands in the scene.
    NotTheSun,
    /// A shot would have no length, no moment to begin at, or a camera from elsewhere.
    BadShot,
    /// The cut of the film is locked, a layer of a motion, or a track.
    Locked,
    /// Nothing in the project can change here: a newer version wrote a part of it, or it is being
    /// edited elsewhere.
    ReadOnly,
    /// Another shot has this number, or had it.
    NumberTaken,
    /// Something would be attached to itself.
    AnchorCycle,
    /// A release, an edition or a result that is kept would change, or is not there.
    Released,
    /// The edits of an entity would not stand in the order in which they are made.
    WrongSlot,
    /// Other shots are taken with the same camera, and nobody said whether they change too.
    SharedCamera,
    /// Something has to be drawn for the answer, and there is no graphics card right now.
    NoCard,
}

impl Code {
    /// As it is written in an answer.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownId => "unknownId",
            Self::BadValue => "badValue",
            Self::OutOfRange => "outOfRange",
            Self::LaterChange => "laterChange",
            Self::NotContinuous => "notContinuous",
            Self::NotYours => "notYours",
            Self::Cycle => "cycle",
            Self::Pinned => "pinned",
            Self::TimeOrder => "timeOrder",
            Self::NoFirstTime => "noFirstTime",
            Self::BadNumber => "badNumber",
            Self::NotTheSun => "notTheSun",
            Self::BadShot => "badShot",
            Self::Locked => "locked",
            Self::ReadOnly => "readOnly",
            Self::NumberTaken => "numberTaken",
            Self::AnchorCycle => "anchorCycle",
            Self::Released => "released",
            Self::WrongSlot => "wrongSlot",
            Self::SharedCamera => "sharedCamera",
            Self::NoCard => "noCard",
        }
    }
}

impl Refusal {
    /// Of this kind, and says that.
    #[must_use]
    pub fn new(code: Code, say: impl Into<String>) -> Self {
        Self {
            code,
            say: say.into(),
            fix: None,
            at: None,
            shared: None,
        }
    }

    /// What to do about it, for whoever wanted it. A person can let go what is pinned. Anybody else
    /// has to leave it as it is.
    pub(crate) fn told(mut self, by: &str) -> Self {
        if self.code == Code::Pinned && by.starts_with("pe_") {
            self.fix = Some("placement.unpin lets it go".into());
        }
        self
    }
    /// What it is about is not there.
    #[must_use]
    pub fn unknown(say: impl Into<String>) -> Self {
        Self::new(Code::UnknownId, say)
    }
    /// Its type or form is wrong, or there is no such name.
    #[must_use]
    pub fn bad(say: impl Into<String>) -> Self {
        Self::new(Code::BadValue, say)
    }
    /// What is asked for is more or less than there can be.
    #[must_use]
    pub fn range(say: impl Into<String>) -> Self {
        Self::new(Code::OutOfRange, say)
    }
    /// The same, and what to do instead.
    #[must_use]
    pub fn fix(self, fix: impl Into<String>) -> Self {
        let fix = Some(fix.into());
        Self { fix, ..self }
    }
}

impl From<Problem> for Refusal {
    fn from(problem: Problem) -> Self {
        Self::bad(problem.to_string())
    }
}
