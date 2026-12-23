use kino_document::{Is, Json, Problem, ShotId};

use crate::args::Args;

/// A command on its way: what to do, and who asks for it.
///
/// ```json
/// {"name":"placement.move", "args":{"placement":"pl_…", "p":[1,0,2]}, "by":"pe_me",
///  "base":0, "group":"", "seenShot":"sh_…"}
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    /// One of the commands in `commands/mod.rs`, `history.undo` or `history.redo`.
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
}

impl Envelope {
    /// Reads it from JSON.
    ///
    /// # Errors
    /// When something in it is wrong or unknown.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let mut all = Args::new(Json::read(text, 1)?)?;
        let envelope = Self {
            name: all.take("name")?,
            args: all
                .raw("args")
                .unwrap_or_else(|| Is::Object(Vec::new()).into()),
            by: all.take("by")?,
            base: all.maybe("base")?,
            group: all.maybe("group")?,
            seen_shot: all.maybe("seenShot")?,
        };
        all.end()?;
        if !envelope.by.starts_with("pe_")
            && !["script", "plugin", "agent"].contains(&&*envelope.by)
        {
            let why = "\"by\" should be script, plugin, agent or an id that begins with \"pe_\"";
            return Err(Refusal::bad(why));
        }
        if envelope.base.is_some_and(|base| base < 0) {
            return Err(Refusal::bad("\"base\" should not be below 0"));
        }
        Ok(envelope)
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
}

impl Code {
    /// As it is written in an answer.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownId => "unknownId",
            Self::BadValue => "badValue",
            Self::OutOfRange => "outOfRange",
        }
    }
}

impl Refusal {
    fn new(code: Code, say: impl Into<String>) -> Self {
        let (say, fix) = (say.into(), None);
        Self { code, say, fix }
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
    pub(crate) fn range(say: impl Into<String>) -> Self {
        Self::new(Code::OutOfRange, say)
    }
    pub(crate) fn fix(self, fix: impl Into<String>) -> Self {
        let fix = Some(fix.into());
        Self { fix, ..self }
    }
}

impl From<Problem> for Refusal {
    fn from(problem: Problem) -> Self {
        Self::bad(problem.to_string())
    }
}
