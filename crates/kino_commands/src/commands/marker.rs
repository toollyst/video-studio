//! Markers: a name for a moment of a film, a shot, a scene or another marker, and the points and
//! keys that go along with one.

use std::collections::BTreeMap;

use kino_document::{
    Anchor, FilmId, Home, Json, KeysOf, LayerId, Marker, MarkerId, Motion, Place, PlacementId,
    PointId, Project, Row, RowId, SceneId, ShotId, Step, range,
};
use kino_evaluate::{Anchors, FilmFrames, Found, seen_at};
use kino_math::Time;

use super::cut::{add, subtract};
use super::motion::{BRIEF, Spot, widen};
use super::move_keys::Few;
use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::Refusal;
use crate::names::Called;
use crate::shape::OrNull;
use crate::work::{Done, Work, there};

define! {
    /// Gives a moment a name. It stays where it is in the film, or goes along with a shot, with a
    /// moment of a scene or with another marker, whatever happens to the film.
    Command "marker.add" => add_marker, Edit, Quick, ["마커 꽂기", "Add a marker"],
    AddMarker {
        /// The new marker.
        id: MarkerId = new,
        /// The film.
        film: FilmId,
        /// What it is called.
        name: Option<Called>,
        /// The moment of the film.
        t: Option<Time> => ["705600000"],
        /// What it goes along with. Without it only the film.
        to: Option<String> where ["film", "shot", "scene", "marker"],
        /// Which shot, scene or marker that is. Without it the shot, or the scene, that is seen
        /// at `t`.
        of: Option<String> => ["\"sh_…\""],
        /// Instead of `t` how long after the beginning of that it is.
        at: Option<Time>,
        /// Its color.
        color: Option<OrNull<Json>> => [r#"{"space":"srgb","v":[1,0.6,0.2]}"#],
        /// What somebody has to say about it.
        note: Option<String> => ["\"The door closes\""],
    }

    /// Changes a marker. Only what is given changes. When it goes along with something else it
    /// stays at the same moment, and when it moves, all that goes along with it moves too.
    Command "marker.set" => set_marker, Edit, Quick, ["마커 바꾸기", "Change a marker"],
    SetMarker {
        /// The marker.
        marker: MarkerId,
        /// What it is called from now on.
        name: Option<Called>,
        /// The moment of the film at which it is from now on.
        t: Option<Time> => ["705600000"],
        /// Of which film `t` is a moment. Without it of the one in which the marker was made.
        film: Option<FilmId>,
        /// What it goes along with from now on.
        to: Option<String> where ["film", "shot", "scene", "marker"],
        /// Which shot, scene or marker that is. Without it the shot, or the scene, that is seen
        /// then.
        of: Option<String> => ["\"sh_…\""],
        /// Instead of `t` how long after the beginning of that it is.
        at: Option<Time>,
        /// Whether it goes as far as what goes along with it can when something is in the way,
        /// instead of not at all.
        nearest: Option<bool>,
        /// Its color, or `null` for the usual one.
        color: Option<OrNull<Json>> => [r#"{"space":"srgb","v":[1,0.6,0.2]}"#],
        /// What somebody has to say about it.
        note: Option<String> => ["\"The door closes\""],
    }

    /// Deletes a marker. What went along with it stays where it is.
    Command "marker.delete" => delete_marker, Delete, Quick, ["마커 지우기", "Delete a marker"],
    DeleteMarker {
        /// The marker.
        marker: MarkerId,
    }

    /// Lets points and keys go along with a marker of their scene. They stay where they are, and
    /// move by as much as the marker from then on.
    Command "motion.goWith" => go_with, Edit, Quick,
        ["마커를 따라가기", "Go along with a marker"] when ["placement", "moves"],
    GoWith {
        /// What moves.
        of: PlacementId,
        /// Which points of its path. Each has a moment.
        points: Option<Vec<PointId>>,
        /// Which keys of its values, by their own time.
        keys: Option<Vec<KeysOf>> => [r#"[{"field":"at.s","at":[705600000]}]"#],
        /// The marker, or `null` for none any more.
        marker: OrNull<MarkerId>,
        /// The layer with the keys. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

const ANCHOR: Step = Step::Field("anchor");

/// A marker, and where it is written.
fn marker(work: &Work, id: MarkerId) -> Done<(FilmId, Place, Marker)> {
    let id = RowId::Marker(id);
    let found = match work.project.rows.get(&id) {
        Some((Home::Film(film), Row::Marker(marker))) => {
            let at = Place::Row(Home::Film(*film), id);
            Some((*film, at, (**marker).clone()))
        }
        _ => None,
    };
    there(found, "marker", id)
}

/// What is seen at a moment of a film.
pub(super) fn at_moment(work: &Work, frames: &FilmFrames, t: Time) -> Found {
    let seen = seen_at(work.project, frames, t);
    let scene = seen.and_then(|(shot, _, t)| {
        let (_, shot) = work.project.shots.get(&shot)?;
        Some((kino_evaluate::scene_of(work.project, shot)?, t))
    });
    Found {
        scene,
        film: vec![t],
        shot: seen.map(|(shot, ..)| shot),
        ..Found::default()
    }
}

fn not_seen(is: &Found) -> Refusal {
    let why = is.say.clone();
    let why = why.unwrap_or_else(|| "nobody sees this moment in the film".into());
    Refusal::bad(why).fix("say with \"t\" at which moment of the film it is from now on")
}

/// Attached to that, so that it is where it was found.
pub(super) fn attached(
    work: &Work,
    film: FilmId,
    frames: &FilmFrames,
    [to, of]: [Option<&str>; 2],
    is: &Found,
) -> Done<Anchor> {
    let moment = || is.film.first().copied().ok_or_else(|| not_seen(is));
    let to = to.unwrap_or("film");
    let none = |what: &str| Refusal::unknown(format!("there is no {what} {}", of.unwrap_or("")));
    let anchor = |of: String, offset| Anchor {
        to: to.into(),
        of: Some(of),
        offset,
        ..Anchor::default()
    };
    Ok(match to {
        "shot" => {
            let t = moment()?;
            let shot = match of {
                Some(id) => Some(ShotId::parse(id).ok_or_else(|| none(to))?),
                None => at_moment(work, frames, t).shot,
            };
            let shot = shot.ok_or_else(|| Refusal::bad("no shot is seen at this moment"))?;
            work.shot(shot)?;
            let here = frames.shots.iter().find(|one| one.shot == shot);
            let here = here.ok_or_else(|| Refusal::bad("this shot is not in the film now"))?;
            anchor(
                shot.to_string(),
                subtract(t, frames.rate.start_of(here.first)),
            )
        }
        "scene" => {
            let seen = is.scene.ok_or_else(|| {
                let why = "no scene is seen at this moment of the film";
                Refusal::bad(why).fix("say which one with \"of\", and with \"at\" the moment of it")
            })?;
            if let Some(id) = of {
                let id = SceneId::parse(id).ok_or_else(|| none(to))?;
                work.scene(id)?;
                if id != seen.0 {
                    let why = "another scene is seen at this moment of the film";
                    return Err(Refusal::bad(why).fix("say with \"at\" which moment of the scene"));
                }
            }
            anchor(seen.0.to_string(), seen.1)
        }
        "marker" => {
            let id = of.ok_or_else(|| missing("of"))?;
            let other = MarkerId::parse(id).ok_or_else(|| none(to))?;
            let (own, _, other) = marker(work, other)?;
            let base = Anchors::of(work.project, film, frames).at(&other.anchor, own);
            let offset = match (base.scene, is.scene) {
                (Some((a, base)), Some((b, t))) if a == b => subtract(t, base),
                (Some(_), _) => {
                    let why = "that marker goes along with another scene than is seen then";
                    return Err(Refusal::bad(why).fix("say with \"at\" how long after it this is"));
                }
                (None, _) => {
                    let base_is = base.film.first().copied();
                    subtract(moment()?, base_is.ok_or_else(|| not_seen(&base))?)
                }
            };
            anchor(id.into(), offset)
        }
        _ if of.is_some() => {
            let why = "\"of\" says which shot, scene or marker, so \"to\" has to be one of these";
            return Err(Refusal::bad(why));
        }
        _ => Anchor {
            to: to.into(),
            offset: moment()?,
            ..Anchor::default()
        },
    })
}

/// So long after the beginning of that, wherever that is.
pub(super) fn after(work: &Work, [to, of]: [Option<&str>; 2], offset: Time) -> Done<Anchor> {
    let to = to.unwrap_or("film");
    if to == "film" && of.is_some() {
        let why = "\"of\" says which shot, scene or marker, so \"to\" has to be one of these";
        return Err(Refusal::bad(why));
    }
    if to != "film" {
        let id = of.ok_or_else(|| missing("of"))?;
        let is = match to {
            "shot" => ShotId::parse(id).map(|id| work.shot(id).map(|_| ())),
            "scene" => SceneId::parse(id).map(|id| work.scene(id).map(|_| ())),
            _ => MarkerId::parse(id).map(|id| marker(work, id).map(|_| ())),
        };
        is.ok_or_else(|| Refusal::unknown(format!("there is no {to} {id}")))??;
    }
    Ok(Anchor {
        to: to.into(),
        of: of.map(String::from),
        offset,
        ..Anchor::default()
    })
}

pub(super) fn no_two(t: Option<Time>, at: Option<Time>) -> Done {
    match (t, at) {
        (Some(_), Some(_)) => Err(Refusal::bad(
            "either \"t\" or \"at\" says when it is, not both",
        )),
        _ => Ok(()),
    }
}

fn a_color(color: Option<OrNull<Json>>) -> Done<Option<Option<Json>>> {
    let color = color.map(|OrNull(color)| color);
    if let Some(Some(color)) = &color {
        within(range::sky(Some(color)))?;
    }
    Ok(color)
}

fn add_marker(work: &mut Work, args: AddMarker) -> Done {
    let film = args.film;
    work.film(film)?;
    no_two(args.t, args.at)?;
    let to = [args.to.as_deref(), args.of.as_deref()];
    let anchor = match (args.t, args.at) {
        (_, Some(at)) => after(work, to, at)?,
        (Some(t), None) => {
            let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
            attached(work, film, &frames, to, &at_moment(work, &frames, t))?
        }
        (None, None) => return Err(missing("t")),
    };
    let marker = Marker {
        id: args.id,
        name: args.name.map(|name| name.0).unwrap_or_default(),
        anchor,
        color: a_color(args.color)?.flatten(),
        note: args.note.unwrap_or_default(),
        ..Marker::default()
    };
    let at = Place::Row(Home::Film(film), RowId::Marker(args.id));
    work.create(at, &marker)
}

fn set_marker(work: &mut Work, args: SetMarker) -> Done {
    let (own, at, is) = marker(work, args.marker)?;
    no_two(args.t, args.at)?;
    let film = args.film.unwrap_or(own);
    work.film(film)?;
    let new = args.to.is_some() || args.of.is_some();
    // A shot or a scene that nobody named again is the one that is seen where it goes.
    let kept = is.anchor.of.as_deref().filter(|_| is.anchor.to == "marker");
    let to = match is.anchor.to.as_str() {
        "map" => "shot",
        to => to,
    };
    let to = [args.to.as_deref().or(Some(to)), args.of.as_deref()];
    let anchor = if let Some(offset) = args.at {
        if new {
            Some(after(work, to, offset)?)
        } else {
            Some(Anchor {
                offset,
                ..is.anchor.clone()
            })
        }
    } else if new || args.t.is_some() {
        let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
        let now = match args.t {
            // At the end of the film nothing is seen any more.
            Some(t) if args.nearest == Some(true) && to[0] != Some("film") => {
                let last = frames.rate.start_of((frames.frames - 1).max(0));
                at_moment(work, &frames, t.min(last))
            }
            Some(t) => at_moment(work, &frames, t),
            None => {
                let mut now = Anchors::of(work.project, film, &frames).at(&is.anchor, film);
                if let (None, Some(t)) = (now.scene, now.film.first()) {
                    now.scene = at_moment(work, &frames, *t).scene;
                }
                now
            }
        };
        let to = if new { to } else { [to[0], kept] };
        if film != own && matches!(to[0], Some("film" | "shot")) {
            let why = "it belongs to another film, and can only go along with that one's shots";
            let fix = "let it go along with the scene, or change it in its own film";
            return Err(Refusal::bad(why).fix(fix));
        }
        Some(attached(work, film, &frames, to, &now)?)
    } else {
        None
    };
    if let Some(name) = args.name {
        work.set(at, &[Step::Field("name")], &name.0)?;
    }
    if let Some(note) = args.note {
        work.set(at, &[Step::Field("note")], &note)?;
    }
    if let Some(color) = a_color(args.color)? {
        work.set(at, &[Step::Field("color")], &color)?;
    }
    match anchor {
        Some(anchor) if args.nearest == Some(true) => {
            let anchor = as_far(work, at, &is.anchor, anchor);
            take_to(work, at, &anchor)
        }
        Some(anchor) => take_to(work, at, &anchor),
        None => Ok(()),
    }
}

/// Attaches a marker to this, and takes along what goes with it.
fn take_to(work: &mut Work, at: Place, anchor: &Anchor) -> Done {
    let was = in_scenes(work.project);
    work.set(at, &[ANCHOR], anchor)?;
    carry(work, &was)
}

/// What is nearest to `to` on the way there from where the marker `is`, so that all that goes
/// along with it can come there too. It is the same whatever was tried before.
fn as_far(work: &Work, at: Place, is: &Anchor, to: Anchor) -> Anchor {
    let fits = |anchor: &Anchor| {
        let mut project = work.project.clone();
        let mut trial = Work::new(&mut project, work.seen);
        let done = take_to(&mut trial, at, anchor).and_then(|()| settle(&mut trial));
        done.and_then(|()| trial.check()).is_ok()
    };
    // On the way to something else there is nothing.
    if (&is.to, &is.of) != (&to.to, &to.of) || fits(&to) {
        return to;
    }
    let (mut near, mut far) = (is.offset.flicks(), to.offset.flicks());
    while near.abs_diff(far) > BRIEF.unsigned_abs() {
        let offset = near.midpoint(far);
        let between = Anchor {
            offset: Time::from_flicks(offset),
            ..to.clone()
        };
        if fits(&between) {
            near = offset;
        } else {
            far = offset;
        }
    }
    Anchor {
        offset: Time::from_flicks(near),
        ..to
    }
}

fn delete_marker(work: &mut Work, DeleteMarker { marker: id }: DeleteMarker) -> Done {
    let (_, at, is) = marker(work, id)?;
    super::audio::without(work, id, &is.anchor)?;
    work.delete(at)
}

/// When every marker is that goes along with a scene.
type InScenes = BTreeMap<MarkerId, (SceneId, Time)>;

fn in_scenes(project: &Project) -> InScenes {
    let all = project.rows.keys().filter_map(|id| match id {
        RowId::Marker(id) => Some((*id, project.marker_in_scene(*id)?)),
        _ => None,
    });
    kino_math::map(all)
}

fn marker_of(anchor: &Anchor) -> Option<MarkerId> {
    let id = anchor.of.as_deref().filter(|_| anchor.to == "marker")?;
    MarkerId::parse(id)
}

/// The layer in which something with this path is.
fn spot(path: &[Step]) -> Option<Spot> {
    let [_, Step::At(take), _, Step::At(layer), ..] = path else {
        return None;
    };
    Some(Spot::at(*take, *layer))
}

/// Some markers are elsewhere now than they were. What goes along with them does so.
fn carry(work: &mut Work, was: &InScenes) -> Done {
    let now = in_scenes(work.project);
    let moved = |id: &MarkerId| was.get(id) != now.get(id);
    if !was.keys().any(moved) {
        return Ok(());
    }
    let all: Vec<_> = work.project.motions.iter().collect();
    let all: Vec<_> = all
        .into_iter()
        .map(|(at, motion)| (*at, motion.bound()))
        .filter(|(_, bound)| !bound.is_empty())
        .collect();
    for ((scene, id), bound) in all {
        let at = Place::Motion(scene, id);
        let clock = work.placement(id)?.1.clock.clone();
        let mut spots = Vec::new();
        for one in bound {
            let Some(marker) = marker_of(&one.anchor).filter(moved) else {
                continue;
            };
            let there = now.get(&marker).filter(|(is, _)| *is == scene);
            let Some((_, base)) = there else {
                let_go(work, at, &one.path)?;
                let why = "its marker is no moment of its scene any more, so it stays where it is";
                work.left(id, "marker", why);
                continue;
            };
            let t = clock.own(add(*base, one.anchor.offset));
            work.set(at, &[&one.path[..], &[Step::Field("t")]].concat(), &t)?;
            spots.extend(spot(&one.path));
        }
        for spot in spots {
            widen(work, at, spot)?;
        }
    }
    Ok(())
}

fn let_go(work: &mut Work, at: Place, path: &[Step]) -> Done {
    work.clear_at(at, [path, &[ANCHOR]].concat())
}

/// Whatever moved a point or a key that goes along with a marker, from now on it is so much
/// before or after that as it is now. One that came into another scene goes along with nothing.
pub fn settle(work: &mut Work) -> Done {
    let changed = work.touched().into_iter().filter_map(|at| match at {
        Place::Motion(scene, id) | Place::Placement(scene, id) => Some((scene, id)),
        _ => None,
    });
    for (scene, id) in kino_math::set(changed) {
        let bound = work.project.motions.get(&(scene, id)).map(Motion::bound);
        let Some(bound) = bound.filter(|bound| !bound.is_empty()) else {
            continue;
        };
        let Some((_, placement)) = work.project.placements.get(&id) else {
            continue;
        };
        let clock = placement.clock.clone();
        let at = Place::Motion(scene, id);
        for one in bound {
            let is_there = |id: &MarkerId| work.project.rows.contains_key(&RowId::Marker(*id));
            let Some(marker) = marker_of(&one.anchor).filter(is_there) else {
                continue;
            };
            let base = work.project.marker_in_scene(marker);
            let Some((_, base)) = base.filter(|(is, _)| *is == scene) else {
                let_go(work, at, &one.path)?;
                let why = "its marker is a moment of another scene, so it goes along with that no more and stays when it is";
                work.left(id, "marker", why);
                continue;
            };
            let said = clock.own(add(base, one.anchor.offset));
            if said.flicks().abs_diff(one.t.flicks()) <= BRIEF.unsigned_abs() {
                continue;
            }
            if let Some(t) = clock.seen_at(one.t) {
                let path = [&one.path[..], &[ANCHOR, Step::Field("offset")]].concat();
                work.set(at, &path, &subtract(t, base))?;
            }
        }
    }
    Ok(())
}

fn go_with(work: &mut Work, args: GoWith) -> Done {
    let id = args.of;
    let (scene, placement) = work.placement(id)?;
    let (scene, clock) = (*scene, placement.clock.clone());
    let base = args.marker.0.map(|id| {
        marker(work, id)?;
        let base = work.project.marker_in_scene(id);
        let Some((_, base)) = base.filter(|(is, _)| *is == scene) else {
            let why = "only a marker of its own scene can move something in it";
            let fix = "let the marker go along with the scene first, by marker.set with \"to\"";
            return Err(Refusal::bad(why).fix(fix));
        };
        Ok((id, base))
    });
    let base = base.transpose()?;
    let at = Place::Motion(scene, id);
    let mut all: Vec<(Vec<Step>, Time)> = Vec::new();
    let motion = work.project.motions.get(&(scene, id));
    for point in args.points.iter().flatten() {
        let found = motion.and_then(|motion| point_at(motion, *point));
        let (path, t) = there(found, "point", point)?;
        let t = t.ok_or_else(|| {
            let why = "a point without a moment only bends the way, so no marker can move it";
            Refusal::bad(why).fix("say when it arrives first, by motion.setPointTime")
        })?;
        all.push((path, t));
    }
    for keys in args.keys.into_iter().flatten() {
        let few = Few::of(work, id, keys, args.into)?;
        all.extend(few.each());
    }
    if all.is_empty() {
        return Err(Refusal::bad(
            "\"points\" or \"keys\" says what goes along with it",
        ));
    }
    for (path, t) in all {
        let Some((marker, base)) = base else {
            let_go(work, at, &path)?;
            continue;
        };
        let t = clock.seen_at(t).ok_or_else(|| {
            let why = "its own time stands still, so nothing in it can move to another moment";
            Refusal::bad(why)
        })?;
        let anchor = Anchor {
            to: "marker".into(),
            of: Some(marker.to_string()),
            offset: subtract(t, base),
            ..Anchor::default()
        };
        work.set(at, &[&path[..], &[ANCHOR]].concat(), &Some(anchor))?;
    }
    Ok(())
}

/// Where a point is written, and when it is.
fn point_at(motion: &Motion, id: PointId) -> Option<(Vec<Step>, Option<Time>)> {
    for (take, is) in motion.takes.iter().enumerate() {
        for (layer, is) in is.layers.iter().enumerate() {
            let path = is.position.as_ref().and_then(|is| is.path.as_ref());
            let points = path.map_or(&[][..], |path| &path.points);
            if let Some(n) = points.iter().position(|point| point.id == id) {
                let way = [
                    &Spot::at(take, layer).layer()[..],
                    &[
                        Step::Field("position"),
                        Step::Field("path"),
                        Step::Field("points"),
                        Step::At(n),
                    ],
                ];
                return Some((way.concat(), points[n].t));
            }
        }
    }
    None
}

/// Every marker that goes along with this shot is attached as `to` says from now on.
pub(super) fn along(work: &mut Work, shot: ShotId, to: impl Fn(Anchor) -> Done<Anchor>) -> Done {
    let of = shot.to_string();
    let rows = work.project.rows.iter();
    let all = rows.filter_map(|(id, (home, row))| match row {
        Row::Marker(marker) if marker.anchor.of.as_ref() == Some(&of) => {
            Some((Place::Row(*home, *id), marker.anchor.clone()))
        }
        _ => None,
    });
    for (at, anchor) in all.collect::<Vec<_>>() {
        work.set(at, &[ANCHOR], &to(anchor)?)?;
    }
    Ok(())
}
