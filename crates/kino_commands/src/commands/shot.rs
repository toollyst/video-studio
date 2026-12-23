use kino_document::{Film, FilmId, Order, Place, PlacementId, SceneId, Shot, ShotId, Span, Step};
use kino_math::{FrameRate, Time};

use crate::args::{Args, missing};
use crate::envelope::Refusal;
use crate::work::{Done, Work, between, there};

pub fn add(work: &mut Work, args: &mut Args) -> Done {
    let id: ShotId = args.take("id")?;
    let (film, scene): (FilmId, SceneId) = (args.take("film")?, args.take("scene")?);
    let camera: Option<PlacementId> = args.maybe("camera")?;
    let length = whole_frames(work.film(film)?, args.take("length")?)?;
    let t: Time = args.maybe("t")?.unwrap_or_default();
    work.scene(scene)?;
    if let Some(camera) = camera {
        work.camera(scene, camera)?;
    }
    let shot = Shot {
        id,
        order: place(work, film, args.maybe("after")?)?,
        number: next_number(work, film, scene)?,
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
    let (film, shot) = work.shot(id)?;
    let (at, scene) = (Place::Shot(*film, id), shot.scene);
    let Some(camera) = camera else {
        return work.clear(at, "camera");
    };
    let scene = scene.ok_or_else(|| Refusal::bad("this shot has no scene"))?;
    work.camera(scene, camera)?;
    work.set(at, &[Step::Field("camera")], &camera)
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

/// Right after another shot of the film, or at its end.
fn place(work: &Work, film: FilmId, after: Option<ShotId>) -> Done<Order> {
    let all = work.project.shots.iter();
    let all = all.filter(|(_, (belongs_to, _))| *belongs_to == film);
    let mut row: Vec<(&Order, &ShotId)> = all.map(|(id, (_, shot))| (&shot.order, id)).collect();
    row.sort_unstable();
    let Some(after) = after else {
        return between(row.last().map(|(order, _)| *order), None);
    };
    there(work.project.shots.get(&after), "shot", after)?;
    let at = row.iter().position(|(_, id)| **id == after);
    let at = at.ok_or_else(|| Refusal::bad(format!("{after} is in another film")))?;
    between(Some(row[at].0), row.get(at + 1).map(|(order, _)| *order))
}

/// Ten after the highest one of the scene in this film. Numbers of shots that were taken out
/// are not used again.
fn next_number(work: &Work, film: FilmId, scene: SceneId) -> Done<String> {
    let start = format!("{}-", work.scene(scene)?.number);
    let all = work.project.shots.values();
    let used = all.filter(|(belongs_to, _)| *belongs_to == film);
    let used = used.map(|(_, shot)| &shot.number);
    let highest = used
        .chain(&work.film(film)?.retired_numbers)
        .filter_map(|number| {
            let rest = number.strip_prefix(&start)?;
            let end = rest.find(|c: char| !c.is_ascii_digit());
            rest[..end.unwrap_or(rest.len())].parse().ok()
        });
    let highest: u32 = highest.max().unwrap_or(0);
    Ok(format!("{start}{:04}", highest.saturating_add(10)))
}
