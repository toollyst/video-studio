//! What is seen at a point of a picture.

use kino_commands::Refusal;
use kino_commands::others::Pick;
use kino_document::{Field, Is, Json, PlacementId, Project};
use kino_evaluate::{SceneMoment, Shape, Through, evaluate_film, evaluate_scene};
use kino_frame::Thing;
use kino_math::{dot, subtract, unit};

use crate::film::{camera, frames_of};
use crate::outline::{object, text};

/// The answer to `view.pick`, see `ask.rs`.
pub fn answer_pick(project: &Project, args: Pick) -> Result<Json, Refusal> {
    let (point, aspect) = (args.point, args.aspect);
    if aspect <= 0.0 {
        return Err(Refusal::bad("\"aspect\" is not more than 0"));
    }
    let through = args.view.map(Through::View);
    let through = through.or(args.camera.map(|id| Through::Camera(Some(id))));
    let (at, t) = if let (Some(film), Some(n), None, None, None) =
        (args.film, args.n, args.scene, args.t, &through)
    {
        let (_, frames) = frames_of(project, film)?;
        let is = evaluate_film(project, &frames, n, 0.0);
        let is = is.ok_or_else(|| Refusal::bad(format!("the film has no frame {n}")))?;
        (is.at, is.t)
    } else if let (None, None, Some(scene), Some(t)) = (args.film, args.n, args.scene, args.t) {
        let through = through.unwrap_or(Through::Camera(None));
        (evaluate_scene(project, scene, through, t), t)
    } else {
        let why = "a picture is \"film\" and \"n\", or \"scene\" and \"t\"";
        return Err(Refusal::bad(why));
    };
    let hits = hits(&at, point, aspect).into_iter();
    let hits = hits.map(|(id, at)| object([("placement", text(id)), ("at", at.write())]));
    Ok(object([
        ("hits", Is::List(hits.collect()).into()),
        ("t", t.write()),
        ("camera", camera(&at, aspect)),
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
    let things = is.moment.things.iter().filter(|thing| thing.seen);
    let mut all: Vec<(f64, PlacementId)> = things
        .filter_map(|thing| {
            let far = meets(thing, is.shapes.get(&thing.mesh)?, from, ray, near)?;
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
    let shape = |thing: &Thing| is.shapes.get(&thing.mesh);
    // What is as flat as a photo is a floor when it lies, and nothing to stand on otherwise.
    let lies = |thing: &Thing| {
        let [_, normal, _] = thing.place.turn.columns();
        unit(normal).is_some_and(|normal| normal[1].abs() > 0.5)
    };
    let flat = |thing: &Thing| matches!(shape(thing), Some(Shape::Plane(_)));
    let things = is.moment.things.iter().filter(|thing| thing.seen);
    let (own, others): (Vec<_>, Vec<_>) =
        things.partition(|thing| is.numbers[thing.number as usize] == id);
    let own = *own.first()?;
    let at = own.place.at;
    if flat(own) && lies(own) {
        return Some(at);
    }
    let down = |thing: &Thing| meets(thing, shape(thing)?, at, [0.0, -1.0, 0.0], 0.0);
    let others = others
        .into_iter()
        .filter(|thing| !flat(thing) || lies(thing));
    let far = others.filter_map(down).min_by(f64::total_cmp)?;
    // It may be a bit above that, and still nobody would say that it flies.
    (far <= down(own)? * 1.1 + 0.02).then(|| [at[0], at[1] - far, at[2]])
}

/// How far along the ray the box around a thing is met. Its near side does not count where
/// nothing is seen yet: whoever stands in a room sees the wall on the other side.
fn meets(thing: &Thing, shape: &Shape, from: [f64; 3], ray: [f64; 3], near: f64) -> Option<f64> {
    let size = match *shape {
        Shape::Block(size) => size,
        Shape::Ball(radius) => [radius * 2.0; 3],
        Shape::Plane([x, z]) => [x, 0.0, z],
    };
    // Into the directions of the thing itself, where the box is straight.
    let (rows, volume) = (thing.place.turn.cofactors(), thing.place.turn.determinant());
    let way = subtract(from, thing.place.at);
    let (mut first, mut last) = (f64::NEG_INFINITY, f64::INFINITY);
    for (row, size) in rows.into_iter().zip(size) {
        let (at, go) = (dot(row, way) / volume, dot(row, ray) / volume);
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
    use kino_document::{Files, Turn, Value};
    use kino_math::{Quat, Time, cross, length};

    use super::*;
    use crate::here_tests::{Dice, between};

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
                Value::Fixed(Turn(turn)),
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
            let [(id, at)] = hits(&put(1, p, round % 3, turn.0, size), point, 1.5)[..] else {
                panic!("{round}")
            };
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
        photo.q = Value::Fixed(Turn([half, 0.0, 0.0, half]));
        photo.p = Value::Fixed([0.0, -20.0, 0.0]);
        project.placements.get_mut(&ball).unwrap().1.at.p = Value::Fixed([3.0, 1.0, 0.0]);
        assert_eq!((ask(&project, ball), ask(&project, floor)), (None, None));
    }
}
