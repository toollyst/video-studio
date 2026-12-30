use std::collections::BTreeMap;

use kino_document::{Files, Given, Is, Json, Project, SeedId};

use crate::envelope::Refusal;
use crate::history::History;
use crate::script::{Script, Wrong};

/// The files of a project with this name that is made by a text of commands, see
/// [`crate::run_file`].
///
/// All ids come from the `seed`, `sd_…`, so the same text gives the same files. `with` is what the
/// text asks for, such as `{"color":[0.1,0.1,0.12]}`: a line `with color [0,0,0]` in it says what
/// that is when nobody says it. `usual` is what its commands take where they say nothing.
///
/// # Errors
/// When something in it is wrong.
pub fn new_project(
    name: &str,
    seed: &str,
    commands: &str,
    with: &str,
    usual: Given,
) -> Result<Files, Refusal> {
    let seed = SeedId::parse(seed);
    let seed = seed.ok_or_else(|| Refusal::bad("the seed begins with \"sd_\""))?;
    let Is::Object(with) = Json::read(with, 1)?.is else {
        return Err(Refusal::bad("what is said about it is a group in { }"));
    };
    let with: BTreeMap<String, Json> = with.into_iter().collect();

    let mut project = Project::default();
    project.usual = usual;
    project.settings.name = name.into();
    let mut history = History::default();
    let mut script = Script::seeded_by(seed, with);
    let done = script.run(&mut project, &mut history, commands, &mut |_, _, _| Ok(()));
    done.map_err(|wrong| match wrong {
        Wrong::Command { line, mut refusal } => {
            refusal.say = format!("line {line}: {}", refusal.say);
            refusal
        }
        wrong => Refusal::bad(wrong.to_string()),
    })?;
    Ok(project.to_files())
}
