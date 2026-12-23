//! Which frame of a film is which picture, for those who ask from outside.

use std::fmt::Write;

use kino_commands::{Args, Refusal};
use kino_document::{Field, Files, Film, FilmId, Is, Json, Project};
use kino_evaluate::{FilmFrames, FilmMoment, scene_of, scene_time, time_in_shot};

use crate::answer::line;
use crate::ask::{left_out_rows, the_only};
use crate::outline::{object, or_nothing, text};

/// The answer to `film.frames`, see `ask.rs`.
pub fn answer_frames(project: &Project, args: &mut Args) -> Result<Json, Refusal> {
    let id = args.take("film")?;
    args.end()?;
    let film = project.films.get(&id);
    let film = film.ok_or_else(|| Refusal::unknown(format!("there is no film {id}")))?;
    let all = FilmFrames::of(project, id).map_err(Refusal::bad)?;
    let shots = all.shots.iter().map(|shot| {
        object([
            ("shot", text(shot.shot)),
            ("start", shot.start.write()),
            ("first", shot.first.write()),
            ("frames", shot.frames.write()),
        ])
    });
    Ok(object([
        ("fps", film.fps.write()),
        ("length", all.length.write()),
        ("frames", all.frames.write()),
        ("shots", Is::List(shots.collect()).into()),
    ]))
}

/// What is on screen. `t` is the moment of the scene, `scene` is `null` when there is only a
/// colour, and `nothing` says why there is only grey. Outside of the film all of it is `null`.
///
/// ```json
/// {"shot":"sh_…", "k":0, "t":1764000000, "scene":"sc_…", "nothing":null, "leftOut":[]}
/// ```
pub fn shown(is: Option<&FilmMoment>) -> String {
    let Some(is) = is else {
        return line(&Is::Nothing.into());
    };
    line(&object([
        ("shot", text(is.shot)),
        ("k", is.k.write()),
        ("t", is.t.write()),
        ("scene", or_nothing(is.scene)),
        ("nothing", or_nothing(is.nothing.as_ref())),
        ("leftOut", left_out_rows(&is.at.left_out)),
    ]))
}

/// Every frame of a film as a table with tabs in between: its number, the number of its shot,
/// which picture of the shot it is, and the moment of the scene in flicks and in seconds, or
/// `-` when there is no scene. `which` is the id or the name of the film, and `None` stands for
/// the first one. After the table comes a line about the shots that have no frame, when there
/// are any. Needs no graphics card.
///
/// # Errors
/// When the project cannot be read, or not exactly one film is called that.
pub fn film_table(files: &Files, which: Option<&str>) -> Result<(String, Option<String>), String> {
    let project = Project::open(files).map_err(|remark| remark.to_string())?.0;
    let id = find(&project, which)?;
    let all = FilmFrames::of(&project, id)?;
    let mut table = String::from("frame\tshot\tk\tflicks\tseconds\n");
    for (n, id, k) in all.each() {
        let shot = &project.shots[&id].1;
        let t = scene_time(shot, time_in_shot(all.rate, k, 0.0));
        let (flicks, seconds) = match scene_of(&project, shot) {
            Some(_) => (t.flicks().to_string(), format!("{:.6}", t.seconds())),
            None => ("-".into(), "-".into()),
        };
        // Writing to a text cannot fail.
        let _ = writeln!(table, "{n}\t{}\t{k}\t{flicks}\t{seconds}", shot.number);
    }
    let unseen = all.unseen().map(|id| project.shots[&id].1.number.as_str());
    let unseen: Vec<&str> = unseen.collect();
    let rate = match project.films[&id].fps {
        [frames, 1] => frames.to_string(),
        [frames, seconds] => format!("{frames}/{seconds}"),
    };
    let note = format!(
        "not seen at {rate} frames per second: {}",
        unseen.join(", ")
    );
    Ok((table, (!unseen.is_empty()).then_some(note)))
}

fn find(project: &Project, which: Option<&str>) -> Result<FilmId, String> {
    let films = project.films.iter();
    let Some(which) = which else {
        let first = films.min_by_key(|(_, film)| &film.order);
        return first
            .map(|(id, _)| *id)
            .ok_or_else(|| "there is no film in it".into());
    };
    let is = |id: &FilmId, film: &Film| film.name == which || id.to_string() == which;
    let all = films.filter(|(id, film)| is(id, film)).map(|(id, _)| *id);
    the_only(all.collect(), which, "there is no film called")
}
