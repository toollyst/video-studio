//! Every command there is. One more is a line here and a function in one of the files.

mod camera;
mod cut;
mod entity;
mod film;
mod motion;
mod placement;
mod scene;
pub(crate) mod set;
mod shot;
mod shot_number;

use kino_document::{Is, Json};

use crate::args::{Args, missing};
use crate::envelope::Refusal;
use crate::work::{Done, Work};

pub struct Command {
    pub name: &'static str,
    /// The arguments that are ids of new records, and the letters these begin with.
    pub new: &'static [(&'static str, &'static str)],
    run: fn(&mut Work, &mut Args) -> Done,
}

type Run = fn(&mut Work, &mut Args) -> Done;

const fn command(
    name: &'static str,
    new: &'static [(&'static str, &'static str)],
    run: Run,
) -> Command {
    Command { name, new, run }
}

const POINT: &[(&str, &str)] = &[
    ("take", "tk"),
    ("layer", "ly"),
    ("point", "pt"),
    ("start", "pt"),
];

pub const ALL: [Command; 33] = [
    command("project.rename", &[], film::rename_project),
    command("project.setShotNumbers", &[], film::set_shot_numbers),
    command("film.create", &[("id", "fi")], film::create),
    command("film.setFormat", &[], film::set_format),
    command("entity.create", &[("id", "en")], entity::create),
    command("entity.rename", &[], entity::rename),
    command("entity.setBody", &[], entity::set_body),
    command("entity.setMaterial", &[], entity::set_material),
    command(
        "camera.createFromView",
        &[("id", "pl"), ("newEntity", "en")],
        camera::create_from_view,
    ),
    command(
        "scene.create",
        &[("id", "sc"), ("newLocation", "lo")],
        scene::create,
    ),
    command("scene.setNumber", &[], scene::set_number),
    command("scene.setSky", &[], scene::set_sky),
    command("scene.applySet", &[("seed", "sd")], set::apply),
    command("placement.drop", &[("id", "pl")], placement::drop),
    command("placement.move", &[], placement::go_to),
    command("placement.rotate", &[], placement::rotate),
    command("placement.scale", &[], placement::scale),
    command("placement.delete", &[], placement::delete),
    command("motion.setPointAt", POINT, motion::set_point_at),
    command("motion.clear", &[], motion::clear),
    command("shot.add", &[("id", "sh")], shot::add),
    command("shot.setCamera", &[], shot::set_camera),
    command("shot.duplicate", &[("id", "sh")], shot::duplicate),
    command("shot.reorder", &[], shot::reorder),
    command("shot.split", &[("id", "sh")], cut::split),
    command("shot.cutTo", &[("id", "sh")], cut::cut_to),
    command("shot.join", &[], cut::join),
    command("shot.delete", &[], shot::delete),
    command("shot.rename", &[], shot::rename),
    command("shot.setNote", &[], shot::set_note),
    command("shot.setEnabled", &[], shot::set_enabled),
    command("shot.setNumber", &[], shot::set_number),
    command("batch", &[], batch),
];

/// The names of all commands that can be run on a project.
pub fn names() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|command| command.name)
}

pub fn find(name: &str) -> Done<&'static Command> {
    ALL.iter()
        .find(|command| command.name == name)
        .ok_or_else(|| {
            let names: Vec<_> = names().collect();
            Refusal::bad(format!("there is no command \"{name}\""))
                .fix(format!("the commands are {}", names.join(", ")))
        })
}

pub fn run(work: &mut Work, name: &str, args: Json) -> Done {
    let command = find(name)?;
    let mut args = Args::new(args)?;
    (command.run)(work, &mut args)?;
    args.end()
}

/// Several commands as one step. Each sees what those before it did.
fn batch(work: &mut Work, args: &mut Args) -> Done {
    // Whoever looks at the steps reads it there.
    let _: String = args.take("name")?;
    let Is::List(all) = args.raw("commands").ok_or_else(|| missing("commands"))?.is else {
        return Err(Refusal::bad("\"commands\" should be a list in [ ]"));
    };
    for (one, number) in all.into_iter().zip(1..) {
        let done = || {
            let mut one = Args::new(one)?;
            let name: String = one.take("name")?;
            let args = one.raw("args");
            one.end()?;
            if name.starts_with("history.") {
                return Err(Refusal::bad(format!("{name} cannot be part of a batch")));
            }
            run(
                work,
                &name,
                args.unwrap_or_else(|| Is::Object(Vec::new()).into()),
            )
        };
        done().map_err(|refusal| Refusal {
            say: format!("command {number}: {}", refusal.say),
            ..refusal
        })?;
    }
    Ok(())
}
