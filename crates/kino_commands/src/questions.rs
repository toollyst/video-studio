use std::collections::BTreeMap;

use kino_document::{Field, Hash, Is, Json, Place, Project};

use crate::args::Args;
use crate::envelope::Refusal;
use crate::history::{Entry, History};
use crate::others::HistoryList;

/// So many records of a step are named.
const NAMED: usize = 8;

impl History {
    /// Answers a question about what was done.
    ///
    /// ```json
    /// {"name":"history.list", "args":{"last":200}}
    /// {"at":12, "more":false, "steps":[{"step":12, "name":"placement.move", "by":"pe_me",
    ///  "when":1767225600000, "done":true, "records":["pl_…"], "takes":9,
    ///  "turned":{"name":"history.undo", "by":"pe_me", "when":1767225609000}}]}
    ///
    /// {"name":"history.size"}
    /// {"bytes":48210, "limit":67108864, "steps":137, "parts":1310720}
    /// ```
    ///
    /// `at` is the last step that is done, or 0. `more` says whether there are older ones.
    /// `parts` are the bytes of the files that only these steps still need and not the project.
    ///
    /// # Errors
    /// When there is no such question.
    pub fn ask(&self, project: &Project, name: &str, args: Args) -> Result<Json, Refusal> {
        let last = match name {
            "history.list" => HistoryList::read(args)?.last,
            "history.size" => {
                args.end()?;
                None
            }
            _ => return Err(Refusal::bad(format!("there is no question \"{name}\""))),
        };
        if name == "history.size" {
            return Ok(object([
                ("bytes", number(self.bytes)),
                ("limit", project.usual.work().undo.bytes.write()),
                ("steps", number(self.entries.len())),
                ("parts", number(self.parts(project))),
            ]));
        }
        let older = self
            .entries
            .len()
            .saturating_sub(last.unwrap_or(200) as usize);
        let steps = self.entries.iter().enumerate().skip(older);
        let steps = steps.map(|(at, entry)| step(entry, at < self.done));
        Ok(object([
            (
                "at",
                number(self.done().last().map_or(0, |entry| entry.step)),
            ),
            ("more", (older > 0).write()),
            ("steps", Is::List(steps.collect()).into()),
        ]))
    }

    fn parts(&self, project: &Project) -> u64 {
        let mut files: BTreeMap<Hash, u32> = BTreeMap::new();
        for change in self.entries.iter().flat_map(|entry| &entry.other_way) {
            change.pieces(&mut |piece| _ = files.insert(piece.hash, piece.bytes));
        }
        if !files.is_empty() {
            let there = project.data.values().flat_map(|data| &data.parts);
            there.for_each(|piece| _ = files.remove(&piece.hash));
        }
        files.into_values().map(u64::from).sum()
    }
}

fn step(entry: &Entry, done: bool) -> Json {
    let mut records: Vec<String> = Vec::new();
    for at in kino_math::set::<Place>(entry.touched.iter().copied()) {
        let id = at.id();
        if !records.contains(&id) && records.len() < NAMED {
            records.push(id);
        }
    }
    let turned = entry.turned.as_ref().map_or(Is::Nothing.into(), |turned| {
        object([
            ("name", turned.name.to_string().write()),
            ("by", turned.by.to_string().write()),
            ("when", turned.when.write()),
        ])
    });
    object([
        ("step", number(entry.step)),
        ("name", entry.name.to_string().write()),
        ("by", entry.by.to_string().write()),
        ("when", entry.when.write()),
        ("done", done.write()),
        ("records", records.write()),
        ("takes", entry.takes.map_or(Is::Nothing.into(), number)),
        ("turned", turned),
    ])
}

fn number(number: impl ToString) -> Json {
    Is::Number(number.to_string()).into()
}

/// What is nothing is left out.
pub(crate) fn object<const N: usize>(all: [(&str, Json); N]) -> Json {
    let there = all.into_iter().filter(|(_, json)| json.is != Is::Nothing);
    Is::Object(there.map(|(name, json)| (name.into(), json)).collect()).into()
}
