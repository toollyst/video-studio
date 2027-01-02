use kino_document::{
    Field, Film, FilmId, Is, Order, Origin, Place, PlacementId, SceneId, Shot, ShotId, Span, Step,
};
use kino_math::{FrameRate, Time};

use crate::about::define;
use crate::commands::project::known_way;
use crate::commands::set::born_again;
use crate::commands::shot_number::{new_number, small};
use crate::envelope::{Code, Refusal};
use crate::names::Called;
use crate::shape::OrNull;
use crate::work::{Done, Work, between, there};

define! {
    /// Puts a shot into a film: at its end, or right after another one.
    Command "shot.add" => add, Edit, Quick, ["샷 더하기", "Add a shot"] when ["film", "anyScene"],
    Add {
        /// The new shot.
        id: ShotId = new,
        /// The film it belongs to.
        film: FilmId,
        /// The scene it shows.
        scene: SceneId,
        /// The camera of that scene it is taken with.
        camera: Option<PlacementId>,
        /// How long it is. It becomes whole frames.
        length: Time,
        /// The moment of the scene at which it begins. Without it at 0.
        t: Option<Time>,
        /// The shot before it. `null` is the beginning of the film.
        after: Option<OrNull<ShotId>>,
    }

    /// Takes a shot with another camera of its scene, or with none.
    Command "shot.setCamera" => set_camera, Edit, Quick,
        ["샷의 카메라 바꾸기", "Choose the camera of a shot"] when ["filmSeen", "camera"],
    SetCamera {
        /// The shot.
        shot: ShotId,
        /// The camera. `null` takes it away.
        camera: OrNull<PlacementId>,
    }

    /// Makes a second shot like this one, with a number of its own.
    Command "shot.duplicate" => duplicate, Edit, Quick, ["샷 복제", "Duplicate a shot"],
    Duplicate {
        /// The new shot.
        id: ShotId = new,
        /// The one it is like.
        shot: ShotId,
        /// The shot before it, without this the one it is like. `null` is the beginning.
        after: Option<OrNull<ShotId>>,
    }

    /// Puts a shot at another place of its film, or several.
    Command "shot.reorder" => reorder, Edit, Quick, ["샷 순서 바꾸기", "Move a shot in the film"],
    Reorder {
        /// The shot.
        shot: ShotId,
        /// Others that go along. All of them stand in the same order then as now.
        with: Option<Vec<ShotId>>,
        /// The shot before them. `null` is the beginning of the film.
        after: OrNull<ShotId>,
    }

    /// Takes a shot out of its film. Nobody gets its number again.
    Command "shot.delete" => delete, Delete, Quick, ["샷 지우기", "Delete a shot"],
    Remove {
        /// The shot.
        shot: ShotId,
        /// What becomes of the sounds that go along with it: they stay and wait for another
        /// place, they go too, or they go along with the shot before it.
        sounds: Option<String> where ["stay", "delete", "before"],
    }

    /// Gives a shot a name besides its number.
    Command "shot.rename" => rename, Edit, Quick, ["샷 이름 바꾸기", "Rename a shot"],
    Rename {
        /// The shot.
        shot: ShotId,
        /// What it is called from now on.
        name: Called,
    }

    /// Writes down something about a shot.
    Command "shot.setNote" => set_note, Edit, Quick, ["샷에 메모", "Write a note on a shot"],
    SetNote {
        /// The shot.
        shot: ShotId,
        /// The whole note.
        note: String,
    }

    /// Leaves a shot out of the film, or lets it in again. It keeps its place.
    Command "shot.setEnabled" => set_enabled, Edit, Quick,
        ["샷 켜고 끄기", "Turn a shot on or off"],
    SetEnabled {
        /// The shot.
        shot: ShotId,
        /// Whether it is in the film.
        enabled: bool,
    }

    /// Gives a shot a number somebody chose. The one it had is not used again.
    Command "shot.setNumber" => set_number, Edit, Quick,
        ["샷 번호 바꾸기", "Change the number of a shot"],
    SetNumber {
        /// The shot.
        shot: ShotId,
        /// One line, which no other shot of the film has or had.
        number: String,
    }

    /// Calculates the pictures of one shot in another way than those of its project, so that what
    /// is done stays as it is while the rest goes on. `shot.compareCalc` shows what that changes.
    Command "shot.setCalc" => set_calc, Edit, Quick,
        ["샷의 계산법", "Calculate a shot in its own way"],
    SetShotCalc {
        /// The shot.
        shot: ShotId,
        /// What is calculated.
        name: String where ["color", "light", "shadow", "sky"],
        /// The number of the way. Without it the shot has that of its project.
        to: Option<i64> => ["1"],
    }
}

fn add(work: &mut Work, args: Add) -> Done {
    let Add {
        id,
        film,
        scene,
        camera,
        ..
    } = args;
    let length = whole_frames(work.film(film)?, args.length)?;
    let map = Span {
        t: Some(args.t.unwrap_or_default()),
        ..Span::default()
    };
    let after = args.after.map(|after| after.0);
    live(work, id, film, (scene, camera), (map, length), after)?;
    work.fresh.push(id);
    Ok(())
}

/// Puts a new shot into a film that shows a scene, by one of its cameras or by none.
pub(super) fn live(
    work: &mut Work,
    id: ShotId,
    film: FilmId,
    (scene, camera): (SceneId, Option<PlacementId>),
    (map, length): (Span, Time),
    after: Option<Option<ShotId>>,
) -> Done {
    let called = work.scene(scene)?.number.clone();
    if let Some(camera) = camera {
        work.camera(scene, camera)?;
    }
    let row = row(work, film);
    let (at, order) = place(work, film, &row, after)?;
    let shot = Shot {
        id,
        order,
        number: number(work, film, &called, &row, at)?,
        kind: "live".into(),
        scene: Some(scene),
        camera,
        length,
        time: vec![map],
        ..Shot::default()
    };
    work.create(Place::Shot(film, id), &shot)
}

fn set_camera(work: &mut Work, SetCamera { shot: id, camera }: SetCamera) -> Done {
    let at = Place::Shot(work.shot(id)?.0, id);
    let Some(camera) = camera.0 else {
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
    kino_math::sort_by(&mut row, Ord::cmp);
    row
}

/// How many shots of the row stand before the place that is meant, and an order for it. That is
/// the end when nothing is said about `after`, and for `Some(None)` the beginning. Shots can have
/// the same order after one step alone was taken back. Those that are in the way then move on
/// together, and look as they did.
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
    let order = make_room(row, at, |id, to| {
        work.set(Place::Shot(film, id), &[Step::Field("order")], to)
    })?;
    Ok((at, order))
}

/// An order for something that comes to the place `at` of a row. Those that are in the way are
/// moved on with `set`.
pub(super) fn make_room<Id: Copy>(
    row: &[(Order, Id)],
    at: usize,
    mut set: impl FnMut(Id, &Order) -> Done,
) -> Done<Order> {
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
        set(*id, &last)?;
    }
    Ok(order)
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

/// Nobody gets this number again. When another shot has it too, that one keeps it.
pub(super) fn retire(work: &mut Work, film: FilmId, number: String) -> Done {
    let mut others = work.project.shots.values().filter(|(of, _)| *of == film);
    if others.any(|(_, shot)| small(&shot.number) == small(&number)) {
        return Ok(());
    }
    let mut all = work.film(film)?.retired_numbers.clone();
    all.insert(number);
    work.set(Place::Film(film), &[Step::Field("retiredNumbers")], &all)
}

/// The same shot with new ids for all that is born in it. They come from the one of the new shot.
/// That somebody took it out, or looked at its picture, is not about the new one.
pub(super) fn copy_of(shot: &Shot, new: ShotId) -> Done<Shot> {
    let mut json = shot.write();
    if let Is::Object(all) = &mut json.is {
        all.retain(|(name, _)| !["parked", "fingerprint"].contains(&name.as_str()));
    }
    born_again(&mut json, &new.to_string(), &|n, kind| new.nth(n, kind));
    Ok(json.to()?)
}

pub(super) fn duplicate(work: &mut Work, args: Duplicate) -> Done {
    let Duplicate {
        id,
        shot: from,
        after,
    } = args;
    let after = after.map_or(Some(from), |after| after.0);
    let (film, shot) = work.shot(from)?.clone();
    let scene = scene_number(work, &shot);
    let row = row(work, film);
    let (at, order) = place(work, film, &row, Some(after))?;
    let shot = Shot {
        order,
        number: number(work, film, &scene, &row, at)?,
        origin: Some(Origin {
            shot: from,
            ..Origin::default()
        }),
        ..copy_of(&shot, id)?
    };
    work.create(Place::Shot(film, id), &shot)
}

fn reorder(work: &mut Work, args: Reorder) -> Done {
    let film = work.shot(args.shot)?.0;
    let mut go = kino_math::set(args.with.into_iter().flatten());
    go.insert(args.shot);
    for id in &go {
        if work.shot(*id)?.0 != film {
            return Err(Refusal::bad("the shots are in different films"));
        }
    }
    let now = row(work, film);
    let (goes, stay): (Row, Row) = now.iter().cloned().partition(|(_, id)| go.contains(id));
    // Behind one that goes itself is behind the one before that stays.
    let mut after = args.after.0;
    if let Some(at) = now.iter().position(|(_, id)| Some(*id) == after) {
        let before = now[..=at].iter().rfind(|(_, id)| !go.contains(id));
        after = before.map(|(_, id)| *id);
    }
    let at = stay.iter().position(|(_, id)| Some(*id) == after);
    let at = at.map_or(0, |at| at + 1);
    let ids = |row: &[(Order, ShotId)]| row.iter().map(|(_, id)| *id).collect::<Vec<_>>();
    let known = after.is_none() || at > 0;
    if known && ids(&now) == [ids(&stay[..at]), ids(&goes), ids(&stay[at..])].concat() {
        return Ok(());
    }
    place(work, film, &stay, Some(after))?;
    // That can have moved some of the others on, so that there is room.
    let order = |id: &ShotId| work.project.shots[id].1.order.clone();
    let before = at.checked_sub(1).map(|at| order(&stay[at].1));
    let next = stay.get(at).map(|(_, id)| order(id));
    spread(
        &ids(&goes),
        before.as_ref(),
        next.as_ref(),
        &mut |id, to| work.set(Place::Shot(film, id), &[Step::Field("order")], to),
    )
}

/// Orders for all of these between two others. The one in the middle comes first, so that they
/// stay short however many there are.
fn spread(
    all: &[ShotId],
    before: Option<&Order>,
    next: Option<&Order>,
    set: &mut impl FnMut(ShotId, &Order) -> Done,
) -> Done {
    let half = all.len() / 2;
    let Some(id) = all.get(half) else {
        return Ok(());
    };
    let order = between(before, next)?;
    set(*id, &order)?;
    spread(&all[..half], before, Some(&order), set)?;
    spread(&all[half + 1..], Some(&order), next, set)
}

fn delete(work: &mut Work, Remove { shot: id, sounds }: Remove) -> Done {
    if let Some(sounds) = sounds.filter(|sounds| sounds != "stay") {
        let film = work.shot(id)?.0;
        super::audio::leave(work, film, id, sounds == "before")?;
    }
    take_away(work, id)
}

/// Deletes a shot. Nobody gets its number any more.
pub(super) fn take_away(work: &mut Work, id: ShotId) -> Done {
    let (film, number) = (work.shot(id)?.0, work.shot(id)?.1.number.clone());
    work.delete(Place::Shot(film, id))?;
    retire(work, film, number)
}

fn rename(work: &mut Work, Rename { shot, name }: Rename) -> Done {
    set(work, shot, "name", &name.0)
}

fn set_note(work: &mut Work, SetNote { shot, note }: SetNote) -> Done {
    set(work, shot, "note", &note)
}

fn set_enabled(work: &mut Work, SetEnabled { shot, enabled }: SetEnabled) -> Done {
    set(work, shot, "off", &!enabled)
}

fn set_calc(work: &mut Work, SetShotCalc { shot, name, to }: SetShotCalc) -> Done {
    if let Some(to) = to {
        known_way(&name, to)?;
    }
    let (_, now) = work.shot(shot)?;
    let calc = now.calc.with(&name, to).ok_or_else(|| {
        let why = format!("a shot has no \"{name}\" of its own, because it moves things");
        Refusal::bad(why).fix("use project.setCalc, which is for all of the project")
    })?;
    set(work, shot, "calc", &calc)
}

fn set(work: &mut Work, id: ShotId, field: &'static str, to: &dyn Field) -> Done {
    let at = Place::Shot(work.shot(id)?.0, id);
    work.set(at, &[Step::Field(field)], to)
}

fn set_number(work: &mut Work, SetNumber { shot: id, number }: SetNumber) -> Done {
    let number = spoken(&number)?;
    let (film, shot) = work.shot(id)?;
    let (film, old) = (*film, shot.number.clone());
    let other = small(&old) != small(&number);
    if other {
        let same = |other: &String| small(other) == small(&number);
        let row = row(work, film);
        let taken = row
            .iter()
            .position(|(_, id)| same(&work.project.shots[id].1.number));
        if let Some(at) = taken {
            let why = format!("\"{number}\" is the number of shot {} already", at + 1);
            return Err(Refusal::new(Code::NumberTaken, why).fix("take another one"));
        }
        if work.film(film)?.retired_numbers.iter().any(same) {
            let why = format!("\"{number}\" was the number of a shot before");
            return Err(Refusal::new(Code::NumberTaken, why)
                .fix("take another one, so that nobody mixes them up"));
        }
    }
    work.set(Place::Shot(film, id), &[Step::Field("number")], &number)?;
    if other {
        retire(work, film, old)?;
    }
    Ok(())
}

/// A number that can be read out and written into the name of a file.
pub fn spoken(number: &str) -> Done<String> {
    let number = number.trim();
    if number.is_empty() || number.contains(char::is_control) {
        let why = "\"number\" should be a text in one line that is not empty";
        return Err(Refusal::bad(why));
    }
    Ok(number.into())
}
