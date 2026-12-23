use kino_document::{
    Field, Film, FilmId, Order, Origin, Place, PlacementId, SceneId, Shot, ShotId, Span, Step,
};
use kino_math::{FrameRate, Time};

use crate::args::{Args, missing};
use crate::commands::shot_number::{new_number, small};
use crate::envelope::Refusal;
use crate::work::{Done, Work, between, there};

pub fn add(work: &mut Work, args: &mut Args) -> Done {
    let id: ShotId = args.take("id")?;
    let (film, scene): (FilmId, SceneId) = (args.take("film")?, args.take("scene")?);
    let camera: Option<PlacementId> = args.maybe("camera")?;
    let length = whole_frames(work.film(film)?, args.take("length")?)?;
    let t: Time = args.maybe("t")?.unwrap_or_default();
    let called = work.scene(scene)?.number.clone();
    if let Some(camera) = camera {
        work.camera(scene, camera)?;
    }
    let row = row(work, film);
    let (at, order) = place(work, film, &row, after(args)?)?;
    let shot = Shot {
        id,
        order,
        number: number(work, film, &called, &row, at)?,
        kind: "live".into(),
        scene: Some(scene),
        camera,
        length,
        time: vec![Span {
            t: Some(t),
            ..Span::default()
        }],
        ..Shot::default()
    };
    work.create(Place::Shot(film, id), &shot)
}

pub fn set_camera(work: &mut Work, args: &mut Args) -> Done {
    let id = args.take("shot")?;
    if !args.has("camera") {
        return Err(missing("camera").fix("null takes the camera away"));
    }
    let camera: Option<PlacementId> = args.maybe("camera")?;
    let at = Place::Shot(work.shot(id)?.0, id);
    let Some(camera) = camera else {
        return work.clear(at, "camera");
    };
    can_take(work, id, camera)?;
    work.set(at, &[Step::Field("camera")], &camera)
}

/// Whether the shot can be taken with this camera.
pub(super) fn can_take(work: &Work, shot: ShotId, camera: PlacementId) -> Done {
    let scene = work.shot(shot)?.1.scene;
    let scene = scene.ok_or_else(|| Refusal::bad("this shot has no scene"))?;
    work.camera(scene, camera)
}

/// The nearest length that is made of whole frames, and at least one.
fn whole_frames(film: &Film, length: Time) -> Done<Time> {
    if length.flicks() <= 0 {
        return Err(Refusal::range("\"length\" has to be more than 0"));
    }
    let [frames, seconds] = film.fps;
    let rate = FrameRate::new(frames, seconds).ok_or_else(|| Refusal::range("no frame rate"))?;
    let frame = rate.frame_at(length);
    let (before, after) = (rate.start_of(frame), rate.start_of(frame + 1));
    let away = |time: Time| time.flicks().abs_diff(length.flicks());
    Ok(if frame == 0 || away(after) <= away(before) {
        after
    } else {
        before
    })
}

/// The shots of a film from the first to the last.
pub(super) type Row = Vec<(Order, ShotId)>;

pub(super) fn row(work: &Work, film: FilmId) -> Row {
    let all = work.project.shots.iter();
    let all = all.filter(|(_, (belongs_to, _))| *belongs_to == film);
    let mut row: Row = all
        .map(|(id, (_, shot))| (shot.order.clone(), *id))
        .collect();
    row.sort_unstable();
    row
}

/// Which shot a new or moved one goes after: `None` when nothing is said, and `Some(None)`,
/// which is `null`, for the beginning of the film.
fn after(args: &mut Args) -> Done<Option<Option<ShotId>>> {
    let said = args.has("after");
    let after = args.maybe("after")?;
    Ok(said.then_some(after))
}

/// How many shots of the row stand before the place that is meant, and an order for it. Shots
/// can have the same order after one step alone was taken back. Those that are in the way then
/// move on together, and look as they did.
pub(super) fn place(
    work: &mut Work,
    film: FilmId,
    row: &Row,
    after: Option<Option<ShotId>>,
) -> Done<(usize, Order)> {
    let at = match after {
        None => row.len(),
        Some(None) => 0,
        Some(Some(after)) => {
            there(work.project.shots.get(&after), "shot", after)?;
            let at = row.iter().position(|(_, id)| *id == after);
            at.ok_or_else(|| Refusal::bad(format!("{after} is in another film")))? + 1
        }
    };
    let before = at.checked_sub(1).map(|at| &row[at].0);
    let same = row[at..]
        .iter()
        .take_while(|(order, _)| Some(order) == before);
    let same = at + same.count();
    let end = row.get(same).map(|(order, _)| order);
    let order = between(before, end)?;
    let mut last = order.clone();
    for (_, id) in &row[at..same] {
        last = between(Some(&last), end)?;
        work.set(Place::Shot(film, *id), &[Step::Field("order")], &last)?;
    }
    Ok((at, order))
}

/// What a new shot is called that has `at` shots of the row before it.
pub(super) fn number(work: &Work, film: FilmId, scene: &str, row: &Row, at: usize) -> Done<String> {
    let shots = &work.project.shots;
    let numbers = row.iter().filter_map(|(_, id)| shots.get(id));
    let numbers: Vec<&str> = numbers.map(|(_, shot)| shot.number.as_str()).collect();
    let gone = &work.film(film)?.retired_numbers;
    let style = &work.project.settings.shot_numbers;
    Ok(new_number(style, scene, &numbers, at, gone))
}

/// The number of the scene in the number of the next shot beside this one.
pub(super) fn scene_number(work: &Work, shot: &Shot) -> String {
    let scene = shot.scene.and_then(|scene| work.project.scenes.get(&scene));
    match (scene, shot.number.split_once('-')) {
        (Some(scene), _) => scene.number.clone(),
        (None, Some((scene, _))) => scene.into(),
        (None, None) => "000".into(),
    }
}

/// Nobody gets this number again.
pub(super) fn retire(work: &mut Work, film: FilmId, number: String) -> Done {
    let mut all = work.film(film)?.retired_numbers.clone();
    all.insert(number);
    work.set(Place::Film(film), &[Step::Field("retiredNumbers")], &all)
}

/// A second one like it, with a number of its own.
pub fn duplicate(work: &mut Work, args: &mut Args) -> Done {
    let (id, from): (ShotId, ShotId) = (args.take("id")?, args.take("shot")?);
    let after = after(args)?.unwrap_or(Some(from));
    let (film, shot) = work.shot(from)?.clone();
    let scene = scene_number(work, &shot);
    let row = row(work, film);
    let (at, order) = place(work, film, &row, Some(after))?;
    let shot = Shot {
        id,
        order,
        number: number(work, film, &scene, &row, at)?,
        origin: Some(Origin {
            shot: from,
            ..Origin::default()
        }),
        ..shot
    };
    work.create(Place::Shot(film, id), &shot)
}

pub fn reorder(work: &mut Work, args: &mut Args) -> Done {
    let id: ShotId = args.take("shot")?;
    let after = after(args)?.ok_or_else(|| missing("after").fix("null is the beginning"))?;
    let film = work.shot(id)?.0;
    let mut row = row(work, film);
    let is = row.iter().position(|(_, one)| *one == id).unwrap_or(0);
    let before = is.checked_sub(1).map(|at| row[at].1);
    if after == Some(id) || after == before {
        return Ok(());
    }
    row.remove(is);
    let (_, order) = place(work, film, &row, Some(after))?;
    work.set(Place::Shot(film, id), &[Step::Field("order")], &order)
}

pub fn delete(work: &mut Work, args: &mut Args) -> Done {
    let id: ShotId = args.take("shot")?;
    let (film, shot) = work.shot(id)?.clone();
    work.delete(Place::Shot(film, id))?;
    retire(work, film, shot.number)
}

pub fn rename(work: &mut Work, args: &mut Args) -> Done {
    let name: String = args.take("name")?;
    set(work, args, "name", &name)
}

pub fn set_note(work: &mut Work, args: &mut Args) -> Done {
    let note: String = args.take("note")?;
    set(work, args, "note", &note)
}

pub fn set_enabled(work: &mut Work, args: &mut Args) -> Done {
    let enabled: bool = args.take("enabled")?;
    set(work, args, "off", &!enabled)
}

fn set(work: &mut Work, args: &mut Args, field: &'static str, to: &dyn Field) -> Done {
    let id: ShotId = args.take("shot")?;
    let at = Place::Shot(work.shot(id)?.0, id);
    work.set(at, &[Step::Field(field)], to)
}

/// A number somebody chose. The one it had is not used again.
pub fn set_number(work: &mut Work, args: &mut Args) -> Done {
    let id: ShotId = args.take("shot")?;
    let number = spoken(args)?;
    let (film, shot) = work.shot(id)?;
    let (film, old) = (*film, shot.number.clone());
    if small(&old) != small(&number) {
        let same = |other: &String| small(other) == small(&number);
        let row = row(work, film);
        let taken = row
            .iter()
            .position(|(_, id)| same(&work.project.shots[id].1.number));
        if let Some(at) = taken {
            let why = format!("\"{number}\" is the number of shot {} already", at + 1);
            return Err(Refusal::bad(why));
        }
        if work.film(film)?.retired_numbers.iter().any(same) {
            let why = format!("\"{number}\" was the number of a shot before");
            return Err(Refusal::bad(why).fix("take another one, so that nobody mixes them up"));
        }
        retire(work, film, old)?;
    }
    work.set(Place::Shot(film, id), &[Step::Field("number")], &number)
}

/// A number that can be read out and written into the name of a file.
pub fn spoken(args: &mut Args) -> Done<String> {
    let number: String = args.take("number")?;
    let number = number.trim();
    if number.is_empty() || number.contains(char::is_control) {
        let why = "\"number\" should be a text in one line that is not empty";
        return Err(Refusal::bad(why));
    }
    Ok(number.into())
}
