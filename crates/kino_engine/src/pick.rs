//! What is seen at a point of a picture.

use std::cell::RefCell;

use kino_commands::Refusal;
use kino_commands::others::Pick;
use kino_document::{Field, Is, Json, LayerId, PlacementId, PointId, Project};
use kino_evaluate::{
    Form, Frame, Kept, PIECES, SceneMoment, Shape, Through, apply, corner_of, way_of,
};
use kino_frame::Thing;
use kino_math::{Mat3, add, cross, dot, on_curve, subtract, unit};
use kino_session::{Grip, Hand, take};

use crate::ask::{shows, there};
use crate::film::{camera, frames_of};
use crate::outline::{object, text};

/// The answer to `view.pick`, see `ask.rs`.
pub fn answer_pick(project: &Project, kept: &RefCell<Kept>, args: Pick) -> Result<Json, Refusal> {
    let kept = &mut *kept.borrow_mut();
    let (point, aspect) = (args.point, args.aspect);
    if aspect <= 0.0 {
        return Err(Refusal::bad("\"aspect\" is not more than 0"));
    }
    let through = args.view.map(Through::View);
    let through = through.or(args.camera.map(|id| Through::Camera(Some(id))));
    let film = (args.film, args.n, args.shot);
    let (at, t, scene, shot) = if let ((Some(film), Some(n), None), None, None, None) =
        (film, args.scene, args.t, &through)
    {
        let (_, frames) = frames_of(project, film)?;
        let is = kept.evaluate_film(project, &frames, n, 0.0);
        let is = is.ok_or_else(|| Refusal::bad(format!("the film has no frame {n}")))?;
        (is.at, is.t, is.scene, Some(is.shot))
    } else if let (None, None, Some(scene), Some(t)) = (args.film, args.n, args.scene, args.t) {
        let through = through.unwrap_or(Through::Camera(None));
        shows(project, args.shot, |shown| shown == scene)?;
        let is = kept.evaluate_in_shot(project, args.shot, (scene, t), through);
        (is, t, Some(scene), args.shot)
    } else {
        let why = "a picture is \"film\" and \"n\", or \"scene\" and \"t\"";
        return Err(Refusal::bad(why));
    };
    let mut paths = args.paths.unwrap_or_default();
    paths.iter().try_for_each(|id| there(project, *id))?;
    paths.retain(|id| Some(project.placements[id].0) == scene);
    let hand = Hand {
        point,
        aspect,
        reach: args.reach.unwrap_or(REACH),
    };
    // The points are as seen from what they are in.
    let (kept, seen) = kept.in_shot(project, shot);
    let paths = paths.into_iter().filter_map(|id| {
        let parent = project.placements[&id].1.parent.as_ref();
        let within = parent.map(|it| kept.frame_at(seen, it.placement, t));
        Some((id, within.transpose().ok()?))
    });
    let path = on_path(
        project,
        &at,
        &paths.collect::<Vec<_>>(),
        (args.open, args.into),
        &hand,
    );
    let hits = hits(&at, point, aspect).into_iter();
    let hits = hits.map(|(id, at)| object([("placement", text(id)), ("at", at.write())]));
    Ok(object([
        ("hits", Is::List(hits.collect()).into()),
        ("t", t.write()),
        ("camera", camera(&at, aspect)),
        ("path", path.unwrap_or_else(|| Is::Nothing.into())),
    ]))
}

/// How far from a hand what it takes can be, in heights of the picture.
const REACH: f64 = 0.012;

/// What a hand takes of these paths: a handle of the point that is open, a point, or the line.
/// One that cannot be calculated is not seen either.
fn on_path(
    project: &Project,
    is: &SceneMoment,
    paths: &[(PlacementId, Option<Frame>)],
    (open, into): (Option<PointId>, Option<LayerId>),
    hand: &Hand,
) -> Option<Json> {
    let camera = &is.moment.camera;
    let [.., back] = camera.axes()?;
    let seen = |at| {
        let ahead = -dot(subtract(at, camera.place.at), back);
        Some((camera.point(at, hand.aspect)?, ahead))
    };
    let ways = paths.iter().map(|(id, within)| {
        let mut way = way_of(project, *id, into).unwrap_or_default();
        if let Some(within) = within {
            let axes = within.axes();
            way.points
                .iter_mut()
                .for_each(|is| is.p = within.place(is.p));
            let handles = way.handles.as_flattened_mut().iter_mut();
            handles.for_each(|handle| *handle = apply(&axes, *handle));
            let places = way.curves.as_flattened_mut().iter_mut();
            places.for_each(|p| *p = within.place(*p));
        }
        way
    });
    let ways: Vec<_> = ways.collect();
    let (mut grips, mut are) = (Vec::new(), Vec::new());
    let mut put = |rank, places: [[f64; 3]; 2], what| {
        if let [Some(from), Some(to)] = places.map(seen) {
            let ends = [from, to];
            grips.push(Grip { rank, ends });
            are.push((what, places[0]));
        }
    };
    for (path, way) in ways.iter().enumerate() {
        for (index, (point, handles)) in way.points.iter().zip(&way.handles).enumerate() {
            put(1, [point.p; 2], (path, index, "point"));
            for (handle, name) in handles.iter().zip(["in", "out"]) {
                // One without a length is under its point.
                if Some(point.id) == open && *handle != [0.0; 3] {
                    put(0, [add(point.p, *handle); 2], (path, index, name));
                }
            }
        }
        for (piece, ends) in way.line().windows(2).enumerate() {
            put(2, [ends[0], ends[1]], (path, piece, "line"));
        }
    }
    let (found, part) = take(&grips, hand)?;
    let ((path, index, name), at) = are[found];
    let (way, placement) = (&ways[path], text(paths[path].0));
    if name == "line" {
        let u = ((index % PIECES) as f64 + part) / PIECES as f64;
        let (after, u) = (index / PIECES, u.clamp(0.001, 0.999));
        return Some(object([
            ("is", text(name)),
            ("placement", placement),
            ("after", text(way.points[after].id)),
            ("u", u.write()),
            ("at", on_curve(&way.curves[after], u).write()),
        ]));
    }
    let corner = way.points[corner_of(&way.points, index)].iter();
    let ids = Is::List(corner.map(|point| text(point.id)).collect());
    Some(object([
        ("is", text(name)),
        ("placement", placement),
        ("points", ids.into()),
        ("at", at.write()),
    ]))
}

/// What the ray through a point of the picture meets, and where, the nearest first. A shape
/// counts as the box around it.
fn hits(is: &SceneMoment, point: [f64; 2], aspect: f64) -> Vec<(PlacementId, [f64; 3])> {
    let camera = &is.moment.camera;
    let (Some(ray), Some([.., back])) = (camera.ray(point, aspect), camera.axes()) else {
        return Vec::new();
    };
    let from = camera.place.at;
    // Along the ray it is a bit further to what lies at the side.
    let near = camera.near / -dot(ray, back);
    let things = is.moment.all().filter(|thing| thing.seen);
    let mut all: Vec<(f64, PlacementId)> = things
        .filter_map(|thing| {
            let far = meets(thing, is.shape(thing.mesh)?, from, ray, near)?;
            Some((far, is.numbers[thing.number as usize]))
        })
        .collect();
    kino_math::sort_by(&mut all, |(a, _), (b, _)| a.total_cmp(b));
    let place = |far: f64| [0, 1, 2].map(|i| from[i] + ray[i] * far);
    all.into_iter().map(|(far, id)| (id, place(far))).collect()
}

/// What a thing stands on: the place right under its middle, when something is there. A floor
/// stands on itself. `None` when it hangs in the air, as photos and texts do.
pub fn under(is: &SceneMoment, id: PlacementId) -> Option<[f64; 3]> {
    let shape = |thing: &Thing| is.shape(thing.mesh);
    // What is as flat as a photo is a floor when it lies, and nothing to stand on otherwise.
    let lies = |thing: &Thing| {
        let [_, normal, _] = thing.place.turn.columns();
        unit(normal).is_some_and(|normal| normal[1].abs() > 0.5)
    };
    let flat = |thing: &Thing| shape(thing).is_some_and(|is| is.form == Form::Plane);
    let things = is.moment.all().filter(|thing| thing.seen);
    let (own, others): (Vec<_>, Vec<_>) =
        things.partition(|thing| is.numbers[thing.number as usize] == id);
    let own = *own.first()?;
    if flat(own) && lies(own) {
        return Some(own.place.at);
    }
    let [_, up, _] = own.place.turn.columns();
    let middle = shape(own)?.middle()[1];
    let at = [0, 1, 2].map(|i| own.place.at[i] + up[i] * middle);
    let down = |thing: &Thing| meets(thing, shape(thing)?, at, [0.0, -1.0, 0.0], 0.0);
    let others = others
        .into_iter()
        .filter(|thing| !flat(thing) || lies(thing));
    let far = others.filter_map(down).min_by(f64::total_cmp)?;
    // It may be a bit above that, and still nobody would say that it flies.
    (far <= down(own)? * 1.1 + 0.02).then(|| [at[0], at[1] - far, at[2]])
}

/// What is flat gets a bit of thickness, so that there are directions to go into.
fn with_thickness(turn: Mat3) -> Mat3 {
    let [x, y, z] = turn.columns();
    let flat = |axis: [f64; 3]| axis == [0.0; 3];
    let thin = |a, b| unit(cross(a, b)).map_or([0.0; 3], |up| up.map(|x| x * 1e-6));
    let columns = match [flat(x), flat(y), flat(z)] {
        [true, false, false] => [thin(y, z), y, z],
        [false, true, false] => [x, thin(z, x), z],
        [false, false, true] => [x, y, thin(x, y)],
        _ => return turn,
    };
    Mat3(columns.map(|column| column.map(|x| x as f32)))
}

/// How far along the ray the box around a thing is met. Its near side does not count where
/// nothing is seen yet: whoever stands in a room sees the wall on the other side.
fn meets(thing: &Thing, shape: &Shape, from: [f64; 3], ray: [f64; 3], near: f64) -> Option<f64> {
    // Into the directions of the thing itself, where the box is straight.
    let turn = with_thickness(thing.place.turn);
    let (rows, volume) = (turn.cofactors(), turn.determinant());
    let way = subtract(from, thing.place.at);
    let (mut first, mut last) = (f64::NEG_INFINITY, f64::INFINITY);
    for ((row, size), middle) in rows.into_iter().zip(shape.size).zip(shape.middle()) {
        let (at, go) = (dot(row, way) / volume - middle, dot(row, ray) / volume);
        let half = (size / 2.0).max(1e-6);
        if go == 0.0 {
            if at.abs() > half {
                return None;
            }
            continue;
        }
        let (a, b) = ((-half - at) / go, (half - at) / go);
        (first, last) = (first.max(a.min(b)), last.min(a.max(b)));
    }
    let far = if first >= near { first } else { last };
    (first <= last && far >= near && far.is_finite()).then_some(far)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use kino_document::{Files, Turn, Value, View};
    use kino_evaluate::evaluate_scene;
    use kino_math::{Quat, Time, cross, length};

    use super::*;
    use crate::here_tests::{Dice, between, points_of};

    #[test]
    fn what_is_seen_is_what_is_picked() {
        let text = include_str!("../../../tests/commands/two-shots.txt");
        let files = kino_commands::run_file(&Files::new(), text).unwrap().files;
        let mut project = Project::open(&files).unwrap().0;
        project.motions.clear();
        let ids: Vec<_> = project.placements.keys().copied().collect();
        let shapes = [0, 1, 2].map(|n| project.placements[&ids[n]].1.entity);
        let mut put = |number: usize, p: [f64; 3], shape: usize, turn: [f64; 4], size: [f64; 3]| {
            let is = &mut project.placements.get_mut(&ids[number]).unwrap().1;
            is.entity = shapes[shape];
            let at = &mut is.at;
            (at.p, at.q, at.s) = (
                Value::Fixed(p),
                Value::Fixed(Turn::Quat(turn)),
                Value::Fixed(size),
            );
            let (scene, camera) = (project.placements[&ids[3]].0, Some(ids[3]));
            evaluate_scene(&project, scene, Through::Camera(camera), Time::default())
        };
        let (straight, one, away) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3], [0.0, 0.0, 900.0]);
        put(0, away, 0, straight, one);
        let camera = put(2, away, 2, straight, one).moment.camera;
        let from = camera.place.at;
        let mut dice = Dice(5);
        for round in 0..200 {
            let point = [0; 2].map(|_| between(&mut dice, 0.05, 0.95));
            let (ray, far) = (
                camera.ray(point, 1.5).unwrap(),
                between(&mut dice, 8.0, 90.0),
            );
            let turn = Quat([0; 4].map(|_| between(&mut dice, -1.0, 1.0)))
                .unit()
                .unwrap();
            let size = [0; 3].map(|_| between(&mut dice, 0.1, 3.0));
            let p = [0, 1, 2].map(|i| from[i] + ray[i] * far);
            let is = put(1, p, round % 3, turn.0, size);
            let found = hits(&is, point, 1.5);
            let [(id, at)] = found[..] else {
                panic!("{round}")
            };
            // It does not matter that all of them stand still.
            let mut moving = is.clone();
            moving.moment.things = is.moment.still.to_vec();
            (moving.shapes, moving.moment.still) = (is.still.shapes.clone(), Arc::default());
            moving.still = Arc::default();
            assert!(moving.moment.things.len() == 3 && hits(&moving, point, 1.5) == found);
            assert!(ids.iter().all(|id| under(&moving, *id) == under(&is, *id)));
            assert_eq!(id, ids[1]);
            assert!(length(cross(subtract(at, from), ray)) < 1e-6, "{at:?}");
        }
        // One behind the other, nothing at all, and what is behind the camera.
        let mut both = |box_z, ball_z, point| {
            put(1, [0.0, 2.2, box_z], 1, straight, one);
            let is = put(2, [0.0, 2.2, ball_z], 2, straight, one);
            hits(&is, point, 1.5)
                .iter()
                .map(|hit| hit.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(both(2.0, -4.0, [0.5; 2]), [ids[1], ids[2]]);
        assert_eq!(both(-6.0, 1.0, [0.5; 2]), [ids[2], ids[1]]);
        assert_eq!(both(-6.0, 1.0, [0.02; 2]), []);
        assert_eq!(both(20.0, 900.0, [0.5; 2]), []);
    }

    #[test]
    fn what_stands_on_something_is_told_from_what_hangs_in_the_air() {
        let text = include_str!("../../../tests/commands/two-shots.txt");
        let files = kino_commands::run_file(&Files::new(), text).unwrap().files;
        let mut project = Project::open(&files).unwrap().0;
        let ids: Vec<_> = project.placements.keys().copied().collect();
        let [floor, moving, ball, camera] = [0, 1, 2, 3].map(|n| ids[n]);
        let ask = |project: &Project, id| {
            let t = Time::from_flicks(2 * kino_math::FLICKS_PER_SECOND);
            let is = evaluate_scene(project, project.placements[&id].0, Through::Camera(None), t);
            under(&is, id)
        };
        assert_eq!(ask(&project, floor), Some([0.0; 3]));
        // As flat as a floor is, it counts as a micrometer thick.
        let foot =
            |project: &Project, id| ask(project, id).map(|at| at.map(|x| (x * 1e5).round() / 1e5));
        assert_eq!(foot(&project, moving), Some([0.0, 0.0, 2.0]));
        assert_eq!(ask(&project, camera), None);
        for (p, stands) in [
            ([3.0, 1.0, -4.0], Some([3.0, 0.0, -4.0])),
            ([3.0, 0.8, -4.0], Some([3.0, 0.0, -4.0])),
            ([3.0, 1.5, -4.0], None),
            ([30.0, 1.0, -4.0], None),
            // On top of the box, which is there by then.
            ([0.0, 2.4, 2.0], Some([0.0, 1.4, 2.0])),
        ] {
            project.placements.get_mut(&ball).unwrap().1.at.p = Value::Fixed(p);
            assert_eq!(foot(&project, ball), stands, "{p:?}");
        }
        // The same floor as a photo, with something right over its edge.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let photo = &mut project.placements.get_mut(&floor).unwrap().1.at;
        photo.q = Value::Fixed(Turn::Quat([half, 0.0, 0.0, half]));
        photo.p = Value::Fixed([0.0, -20.0, 0.0]);
        project.placements.get_mut(&ball).unwrap().1.at.p = Value::Fixed([3.0, 1.0, 0.0]);
        assert_eq!((ask(&project, ball), ask(&project, floor)), (None, None));
    }

    #[test]
    fn a_hand_takes_a_handle_then_a_point_then_the_line() {
        let example = include_str!("../../../tests/commands/two-shots.txt");
        let all = kino_commands::run_file(&Files::new(), example).unwrap();
        let mut project = Project::open(&all.files).unwrap().0;
        let (scene, id) = *project.motions.keys().next().unwrap();
        let points = points_of(&mut project);
        // The one in the middle has handles of its own, and one more at the same place.
        points[1].shape = "free".into();
        (points[1].r#in, points[1].out) = (Some([-1.0, 0.3, 0.5]), Some([2.0, 0.0, 0.0]));
        let mut twice = points[1].clone();
        twice.id = PointId::new(9, [9; 10]);
        points.insert(2, twice);
        // From the last one a hand reaches the handle, the point and the line at the same time.
        points[3].shape = "free".into();
        points[3].out = Some([0.008, 0.0, 0.0]);
        let points = points.clone();
        let line = way_of(&project, id, None).unwrap().curves;
        let far = |view: &View, aspect: f64, open: Option<PointId>, point: [f64; 2]| {
            let args = Pick {
                film: None,
                n: None,
                scene: Some(scene),
                t: Some(Time::default()),
                shot: None,
                camera: None,
                view: Some(view.clone()),
                point,
                aspect,
                paths: Some(vec![id]),
                open,
                reach: None,
                into: None,
            };
            let kept = RefCell::default();
            let path = answer_pick(&project, &kept, args)
                .unwrap()
                .get("path")
                .cloned();
            path.filter(|path| path.is != Is::Nothing)
        };
        let word = |json: &Json, name| json.get(name).unwrap().is.text().map(str::to_string);
        // From in front of the path, and from between its points.
        let views = [[0.0, 3.0, 14.0], [9.0, 0.9, 1.0]].map(|p| View {
            p,
            ..View::default()
        });
        for (number, view) in views.iter().enumerate() {
            let through = Through::View(view.clone());
            let camera = evaluate_scene(&project, scene, through, Time::default());
            let camera = camera.moment.camera;
            for aspect in [16.0 / 9.0, 0.6] {
                let off = |at: [f64; 3], hand: [f64; 2]| {
                    let [x, y] = camera.point(at, aspect).unwrap();
                    ((x - hand[0]) * aspect).hypot(y - hand[1])
                };
                let mut seen = [0; 3];
                for (at, open, is, whose) in [
                    (add(points[1].p, [-1.0, 0.3, 0.5]), Some(1), "in", 1..3),
                    (add(points[1].p, [2.0, 0.0, 0.0]), Some(1), "out", 1..3),
                    (points[1].p, None, "point", 1..3),
                    (points[1].p, Some(1), "point", 1..3),
                    (points[0].p, None, "point", 0..1),
                    // The point is nearer than the handle, and the line than the point.
                    (points[3].p, Some(3), "out", 3..4),
                    (on_curve(&line[2], 0.9995), None, "point", 3..4),
                ] {
                    let Some(hand) = camera.point(at, aspect) else {
                        continue;
                    };
                    let held = far(view, aspect, open.map(|at: usize| points[at].id), hand);
                    let held = held.unwrap();
                    assert_eq!(word(&held, "is").unwrap(), is, "{hand:?}");
                    let ids = points[whose].iter().map(|point| text(point.id)).collect();
                    assert_eq!(held.get("points").unwrap().is, Is::List(ids));
                    seen[0] += 1;
                }
                // All over the picture, whatever is taken is in front of the camera and near.
                for spot in 0..10_000 {
                    let hand = [spot % 100, spot / 100].map(|x| f64::from(x) / 100.0);
                    let Some(held) = far(view, aspect, None, hand) else {
                        continue;
                    };
                    let at: [f64; 3] = held.get("at").unwrap().clone().to().unwrap();
                    assert!(off(at, hand) <= REACH * 1.05, "{at:?} {hand:?}");
                    if word(&held, "is").unwrap() == "line" {
                        let after = word(&held, "after").unwrap();
                        let after = points.iter().position(|one| one.id.to_string() == after);
                        let u: f64 = held.get("u").unwrap().clone().to().unwrap();
                        assert_eq!(on_curve(&line[after.unwrap()], u), at);
                        seen[1 + usize::from(after == Some(0))] += 1;
                    }
                }
                assert!(seen[1] + seen[2] > 50, "{seen:?}");
                assert_eq!(seen[0], [7, 3][number], "{seen:?}");
            }
        }
        assert_eq!(far(&views[0], 1.5, None, [0.02, 0.02]), None);
    }
}
