use kino_commands::Set;
use kino_document::{Files, Project, SceneId};

use crate::ask::the_only;

/// Makes a set from a scene of a project. `which` is the id of the scene, its name or its
/// number. Needs no graphics card.
///
/// # Errors
/// When the project cannot be read, not exactly one scene is called that, or something in it
/// points at what is not there.
pub fn set_of(files: &Files, which: &str) -> Result<Set, String> {
    let project = Project::open(files).map_err(|remark| remark.to_string())?.0;
    let all = project.scenes.iter().filter(|(id, scene)| {
        scene.name == which || scene.number == which || id.to_string() == which
    });
    let all: Vec<SceneId> = all.map(|(id, _)| *id).collect();
    kino_commands::set_of(&project, the_only(all, which, "there is no scene called")?)
}
