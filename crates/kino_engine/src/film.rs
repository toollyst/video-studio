//! Which frame of a film is which picture, for those who ask from outside.

use std::fmt::Write;

use kino_commands::Refusal;
use kino_commands::others::{AmountRead, FramesAt, TimeRead};
use kino_document::{
    Field, Files, Film, FilmId, Is, Json, Placement, PlacementId, Project, Shot, ShotId, View,
};
use kino_evaluate::{
    FilmFrames, FilmMoment, Overlay, Parts, SceneMoment, first_film, longer, moves_until,
    pictures_at, scene_of, scene_time, time_in_shot,
};
use kino_frame::Camera;
use kino_math::color::on_screen;
use kino_math::{Amount, FrameRate, Sign, Time, Timecode, Unread};

use crate::answer::line;
use crate::ask::{is_called, left_out_rows, the_only};
use crate::info::rate;
use crate::outline::{object, or_nothing, text};

/// The answer to `film.frames`, see `ask.rs`.
pub fn answer_frames(project: &Project, id: FilmId) -> Result<Json, Refusal> {
    let (film, all) = frames_of(project, id)?;
    let mut before: Option<&Shot> = None;
    let shots = all.shots.iter().map(|shot| {
        let is = &project.shots[&shot.shot].1;
        let scene = scene_of(project, is);
        let same = before.filter(|before| scene.is_some() && scene_of(project, before) == scene);
        let begins = scene_time(is, Time::default()).flicks();
        let ended = same.map(|before| scene_time(before, before.length).flicks());
        let jump = ended.map(|ended| Time::from_flicks(begins.saturating_sub(ended)));
        let waits = |k: &i64| scene_time(is, time_in_shot(all.rate, *k, 0.0)) < Time::default();
        let waits = (0..shot.frames).take_while(|k| scene.is_some() && waits(k));
        before = Some(is);
        object([
            ("shot", text(shot.shot)),
            ("start", shot.start.write()),
            ("first", shot.first.write()),
            ("frames", shot.frames.write()),
            ("before", (waits.count() as i64).write()),
            ("jump", jump.write()),
        ])
    });
    let shots = shots.collect();
    let goes_on = before.and_then(|last| {
        let until = moves_until(project, scene_of(project, last)?)?;
        longer(last, all.rate, until)
    });
    Ok(object([
        ("fps", film.fps.write()),
        ("length", all.length.write()),
        ("frames", all.frames.write()),
        ("shots", Is::List(shots).into()),
        ("goesOn", goes_on.write()),
        ("lastShotAuto", film.last_shot_auto.write()),
    ]))
}

/// The answer to `film.framesAt`, see `ask.rs`.
pub fn answer_frames_at(project: &Project, args: &FramesAt) -> Result<Json, Refusal> {
    let (_, all) = frames_of(project, args.film)?;
    let (shot, _) = all.at(args.at).ok_or_else(|| {
        let last = all.frames - 1;
        Refusal::bad(format!(
            "the film has no frame {}, only 0 to {last}",
            args.at
        ))
    })?;
    let is = &project.shots[&shot.shot].1;
    let pictures = pictures_at(is, all.rate, shot.frames, &args.moments);
    let numbers: Vec<i64> = pictures.iter().map(|k| shot.first + k).collect();
    Ok(object([("frames", numbers.write())]))
}

/// What the frames of a film are called.
///
/// # Errors
/// When there is no such film, or it has no frames in a second.
pub fn timecode_of(project: &Project, id: FilmId) -> Result<Timecode, Refusal> {
    let (film, rate) = rate_of(project, id)?;
    // One that is wrong is in the list of problems, and counts as 0.
    Ok(Timecode::new(&film.start_timecode, rate).unwrap_or(Timecode::midnight(rate)))
}

/// What the frames of these parts are called, for a file: how many names a second has, 1 when that
/// is with drop frame, and for each part how many frames it has and which frame since midnight
/// its first one is. Nothing when that says no more than that it begins at 0, or when there is
/// no room for it.
#[must_use]
pub fn tape_of(project: &Project, id: FilmId, parts: &Parts) -> Vec<i32> {
    let Ok(names) = timecode_of(project, id) else {
        return Vec::new();
    };
    let (_, each, drop) = names.count(0);
    let mut all = vec![
        Some(each).filter(|each| (1..256).contains(each)),
        Some(drop.into()),
    ];
    let mut is_plain = !drop;
    for part in parts.each() {
        let (first, ..) = names.count(part.start);
        is_plain &= first == 0;
        all.extend([Some(i128::from(part.end - part.start)), Some(first)]);
    }
    let all = all.into_iter().map(|is| i32::try_from(is?).ok());
    let all = all.collect::<Option<Vec<_>>>();
    all.filter(|_| !is_plain).unwrap_or_default()
}

/// Reads what somebody typed for a moment of a film or a scene, for how long something is, or for
/// what the first frame is called.
pub fn read_time(project: &Project, args: TimeRead) -> Result<Json, Refusal> {
    let (typed, now) = (args.text, args.now.unwrap_or_default());
    let names = args.film.map(|id| timecode_of(project, id)).transpose()?;
    let names = names.unwrap_or(Timecode::midnight(FrameRate::default()));
    let (mut all, name, fixed);
    match args.kind.as_str() {
        kind @ ("film" | "moment" | "scene" | "length" | "shift") => {
            let (names, read) = match kind {
                "film" => (names, names.read(&typed, now)),
                "moment" => (names, names.read_exactly(&typed, Sign::From(now))),
                _ => {
                    let names = names.from_zero();
                    let signs = match kind {
                        "shift" => Sign::Its(now),
                        _ => Sign::From(now),
                    };
                    (names, names.read_exactly(&typed, signs))
                }
            };
            let read = read.map_err(unread)?;
            all = vec![("t", read.t.write()), ("frame", read.frame.write())];
            (name, fixed) = (names.write(read.frame), read.fixed);
        }
        "start" => {
            all = Vec::new();
            (name, fixed) = names.read_start(&typed).map_err(unread)?;
        }
        other => {
            let all = "film, moment, start, scene, length or shift";
            let why = format!("nothing can be read as \"{other}\", only as {all}");
            return Err(Refusal::bad(why));
        }
    }
    all.push(("text", text(name)));
    all.extend(fixed.then(|| ("fixed", true.write())));
    let all = all.into_iter().map(|(name, json)| (name.into(), json));
    Ok(Is::Object(all.collect()).into())
}

/// Reads what somebody typed for how much something is.
pub fn read_amount(project: &Project, args: AmountRead) -> Result<Json, Refusal> {
    let kind = args.kind.as_str();
    let mut all = Amount::NAMES.into_iter();
    let Some((_, of)) = all.find(|(name, _)| *name == kind) else {
        let names = Amount::NAMES.map(|(name, _)| name).join(", ");
        let why = format!("nothing can be read as \"{kind}\", only as {names}");
        return Err(Refusal::bad(why));
    };
    let film = args.film.map(|id| rate_of(project, id)).transpose()?;
    let rate = film.map(|(_, rate)| rate);
    let is = of.read(&args.text, args.now.unwrap_or_default(), rate);
    Ok(object([("value", is.map_err(unread)?.write())]))
}

fn rate_of(project: &Project, id: FilmId) -> Result<(&Film, FrameRate), Refusal> {
    let film = project.films.get(&id);
    let film = film.ok_or_else(|| Refusal::unknown(format!("there is no film {id}")))?;
    let [frames, seconds] = film.fps;
    let rate = FrameRate::new(frames, seconds);
    let rate = rate.ok_or_else(|| Refusal::bad("the film has no frames in a second"))?;
    Ok((film, rate))
}

fn unread(Unread { say, fix, too_far }: Unread) -> Refusal {
    let refusal = match too_far {
        true => Refusal::range(say),
        false => Refusal::bad(say),
    };
    let fix = Some(fix);
    Refusal { fix, ..refusal }
}

/// A film and its frames.
pub fn frames_of(project: &Project, id: FilmId) -> Result<(&Film, FilmFrames), Refusal> {
    let film = project.films.get(&id);
    let film = film.ok_or_else(|| Refusal::unknown(format!("there is no film {id}")))?;
    Ok((film, FilmFrames::of(project, id).map_err(Refusal::bad)?))
}

/// What is on screen. `t` is the moment of the scene, `scene` is `null` when there is only a
/// colour, and `nothing` says why there is only grey. Outside of the film all of it is `null`.
///
/// ```json
/// {"shot":"sh_…", "k":0, "t":1764000000, "still":false, "scene":"sc_…", "nothing":null,
///  "leftOut":[], "overlays":[],
///  "camera":{"p":[0,1.6,8], "q":[0,0,0,1], "lens":35, "sensor":[36,20.25],
///            "right":[0.514,0,0], "up":[0,0.289,0], "back":[0,0,1]}}
/// ```
///
/// `still` is whether the frame before or after it shows the same moment. `camera` is from
/// where it is seen, and `null` when nothing is. A point (x, y) of the picture, from (0, 0) at
/// the top left to (1, 1), lies in the direction right · (2x − 1) + up · (1 − 2y) − back. For
/// that, `aspect` is the width of the picture divided by its height.
pub fn shown(is: Option<&FilmMoment>, aspect: f64) -> Json {
    let Some(is) = is else {
        return Is::Nothing.into();
    };
    object([
        ("shot", text(is.shot)),
        ("k", is.k.write()),
        ("t", is.t.write()),
        ("still", Is::Bool(is.still).into()),
        ("scene", or_nothing(is.scene)),
        ("nothing", or_nothing(is.nothing.as_ref())),
        ("leftOut", left_out_rows(&is.at)),
        ("overlays", overlays(&is.at)),
        ("camera", camera(&is.at, aspect)),
    ])
}

/// The same for a scene, which only has `leftOut`, `overlays` and `camera`.
pub fn seen(is: &SceneMoment, aspect: f64) -> String {
    let left_out = left_out_rows(is);
    line(&object([
        ("leftOut", left_out),
        ("overlays", overlays(is)),
        ("camera", camera(is, aspect)),
    ]))
}

/// The points in the scene, which are drawn over the picture and never in it: where each is,
/// where its axes and its front go, and its color in sRGB from 0 to 1.
fn overlays(is: &SceneMoment) -> Json {
    let row = |(id, is): &(PlacementId, Overlay)| {
        let color = is.color.map(|x| on_screen(x.into()).clamp(0.0, 1.0));
        object([
            ("placement", text(id)),
            ("form", text(is.form)),
            ("p", is.place.at.write()),
            ("axes", is.place.turn.columns().to_vec().write()),
            ("front", is.facing.write()),
            ("color", color.write()),
        ])
    };
    Is::List(is.overlays.iter().map(row).collect()).into()
}

pub fn camera(is: &SceneMoment, aspect: f64) -> Json {
    let view = is.camera.as_ref();
    view.map_or(Is::Nothing.into(), |view| {
        let brighter = is.moment.ev - is.moment.camera.ev;
        sight(view, &is.moment.camera, aspect, Some(brighter))
    })
}

/// The camera of this view, and by how many stops it is brighter than its scene, when that is known.
/// `null` when it sees nothing.
pub fn sight(view: &View, camera: &Camera, aspect: f64, brighter: Option<f64>) -> Json {
    let sides = camera.sides(aspect);
    sides.map_or(Is::Nothing.into(), |[right, up, back]| {
        object([
            ("p", view.p.write()),
            ("q", view.q.write()),
            ("lens", view.lens.write()),
            ("sensor", view.sensor.write()),
            ("across", view.across.write()),
            ("brighter", brighter.write()),
            ("right", right.write()),
            ("up", up.write()),
            ("back", back.write()),
        ])
    })
}

/// Reads a view as it stands in the answer above.
///
/// # Errors
/// When it is none.
pub fn view(text: &str) -> Result<View, Refusal> {
    Ok(Json::read(text, 1)?.to()?)
}

/// The frame of a film that is on screen at `time`. `None` before and after the film. What is
/// left of a film after its last whole frame belongs to that one.
#[must_use]
pub fn frame_of(frames: &FilmFrames, time: Time) -> Option<i64> {
    let inside = frames.frames > 0 && time >= Time::default() && time < frames.length;
    inside.then(|| frames.rate.frame_at(time).min(frames.frames - 1))
}

/// The camera in the scene of a shot that is called `which`: its id, its label, or the name of
/// its entity.
///
/// # Errors
/// When there is not exactly one, or it is something else. Says what is wrong, and why.
pub fn camera_of_shot(
    project: &Project,
    shot: ShotId,
    which: &str,
) -> Result<PlacementId, (String, String)> {
    let shot = project.shots.get(&shot);
    let scene = shot.and_then(|(_, shot)| scene_of(project, shot));
    let scene = scene.ok_or_else(|| {
        let what = format!("the camera \"{which}\" has nothing to see in this shot");
        (what, "the shot shows no scene".into())
    })?;
    let here = project.placements.values();
    let here = here.filter(|(stands_in, _)| *stands_in == scene);
    let mut here: Vec<_> = here.map(|(_, placement)| placement).collect();
    kino_math::sort_by(&mut here, |a, b| a.order.cmp(&b.order));
    let id = PlacementId::parse(which);
    let called = |it: &&&Placement| id == Some(it.id) || is_called(project, it, which);
    let what = match here.iter().filter(called).collect::<Vec<_>>()[..] {
        [] => format!("there is no camera \"{which}\" in this shot's scene"),
        [one] if is_camera(project, one) => return Ok(one.id),
        [_] => format!("\"{which}\" is not a camera"),
        ref all => {
            let ids: Vec<_> = all.iter().map(|it| it.id.to_string()).collect();
            let what = format!("several in this shot's scene are called \"{which}\"");
            return Err((what, format!("their ids are: {}", ids.join(", "))));
        }
    };
    let cameras = here.iter().filter(|it| is_camera(project, it));
    let names: Vec<_> = cameras.map(|it| placement_name(project, it.id)).collect();
    Err((what, format!("the cameras there are: {}", names.join(", "))))
}

pub fn is_camera(project: &Project, placement: &Placement) -> bool {
    let entity = project.entities.get(&placement.entity);
    entity.is_some_and(|entity| entity.camera().is_some())
}

/// What people call a placement: its label, or the name of its entity.
#[must_use]
pub fn placement_name(project: &Project, id: PlacementId) -> String {
    let placement = project.placements.get(&id).map(|(_, placement)| placement);
    let entity = placement.and_then(|it| project.entities.get(&it.entity));
    let label = placement.and_then(|it| it.label.clone());
    let name = label.or_else(|| entity.map(|entity| entity.name.clone()));
    name.unwrap_or_else(|| id.to_string())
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
    let rate = rate(project.films[&id].fps);
    let note = format!(
        "not seen at {rate} frames per second: {}",
        unseen.join(", ")
    );
    Ok((table, (!unseen.is_empty()).then_some(note)))
}

fn find(project: &Project, which: Option<&str>) -> Result<FilmId, String> {
    let Some(which) = which else {
        return first_film(project).ok_or_else(|| "there is no film in it".into());
    };
    let films = project.films.iter();
    let is = |id: &FilmId, film: &Film| film.name == which || id.to_string() == which;
    let all = films.filter(|(id, film)| is(id, film)).map(|(id, _)| *id);
    the_only(all.collect(), which, "there is no film called")
}
