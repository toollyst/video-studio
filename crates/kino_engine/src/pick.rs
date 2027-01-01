//! What is seen at a point of a picture.

use std::cell::RefCell;
use std::rc::Rc;

use kino_commands::Refusal;
use kino_commands::others::{Pick, PlanOf};
use kino_document::{
    Field, FilmId, Is, Json, PlacementId, PointId, Project, SceneId, ShotId, View,
};
use kino_evaluate::{
    DOWN, Form, Ground, Hit, Kept, PIECES, SceneMoment, Through, Trace, above, above_seen,
    above_these, camera_of, corner_of, side_of, unseen,
};
use kino_frame::Thing;
use kino_math::{Time, add, dot, length, on_curve, subtract, unit};
use kino_mesh::Side;
use kino_session::{Grip, Hand, take};

use crate::ask::{shows, there};
use crate::film::{frames_of, sight};
use crate::outline::{object, or_nothing, text};

/// Which picture somebody means: a frame of a film, or a scene at a moment.
pub struct Which {
    pub film: (Option<FilmId>, Option<i64>),
    pub scene: (Option<SceneId>, Option<Time>),
    pub shot: Option<ShotId>,
    pub through: Option<Through>,
}

impl Which {
    pub fn through(camera: Option<PlacementId>, view: Option<View>) -> Option<Through> {
        let camera = camera.map(|id| Through::Camera(Some(id)));
        view.map(Through::View).or(camera)
    }

    /// What there is in it. It has no `scene` when the shot has none. In a plan the cameras and
    /// lights are points too.
    pub fn at(self, project: &Project, kept: &mut Kept) -> Result<Seen, Refusal> {
        let mut seen = self.seen(project, kept)?;
        if let (Some(scene), Some(_)) = (seen.scene, seen.at.moment.camera.flat) {
            let (kept, project) = kept.in_shot(project, seen.shot);
            seen.at.with_points(&unseen(kept, project, (scene, seen.t)));
        }
        Ok(seen)
    }

    fn seen(self, project: &Project, kept: &mut Kept) -> Result<Seen, Refusal> {
        let none = (None, None);
        if let ((Some(film), Some(n)), scene, None) = (self.film, self.scene, self.shot)
            && scene == none
        {
            let (_, frames) = frames_of(project, film)?;
            let camera = match self.through {
                Some(Through::Camera(camera)) => camera,
                _ => None,
            };
            let is = kept.evaluate_film_by(project, &frames, n, 0.0, camera);
            let mut is = is.ok_or_else(|| Refusal::bad(format!("the film has no frame {n}")))?;
            if let Some(Through::View(view)) = self.through
                && !is.at.see_from(project, view)
            {
                return Err(Refusal::bad("this \"view\" has no direction, or no lens"));
            }
            let (at, t, scene, shot) = (is.at, is.t, is.scene, Some(is.shot));
            Ok(Seen { at, t, scene, shot })
        } else if let ((None, None), (Some(scene), Some(t))) = (self.film, self.scene) {
            let through = self.through.unwrap_or(Through::Camera(None));
            shows(project, self.shot, |shown| shown == scene)?;
            let at = kept.evaluate_in_shot(project, self.shot, (scene, t), through);
            let (scene, shot) = (Some(scene), self.shot);
            Ok(Seen { at, t, scene, shot })
        } else {
            let why = "a picture is \"film\" and \"n\", or \"scene\" and \"t\"";
            Err(Refusal::bad(why))
        }
    }
}

/// The moment of a picture that somebody means.
pub struct Seen {
    pub at: SceneMoment,
    pub t: Time,
    pub scene: Option<SceneId>,
    pub shot: Option<ShotId>,
}

/// The answer to `view.pick`, see `ask.rs`.
pub fn answer_pick(project: &Project, kept: &RefCell<Kept>, args: Pick) -> Result<Json, Refusal> {
    let kept = &mut *kept.borrow_mut();
    let (point, aspect) = (args.point, args.aspect);
    if aspect <= 0.0 {
        return Err(Refusal::bad("\"aspect\" is not more than 0"));
    }
    let which = Which {
        film: (args.film, args.n),
        scene: (args.scene, args.t),
        shot: args.shot,
        through: Which::through(args.camera, args.view),
    };
    let Seen { at, t, scene, shot } = which.at(project, kept)?;
    let mut paths = args.paths.unwrap_or_default();
    paths.iter().try_for_each(|id| there(project, *id))?;
    paths.retain(|id| Some(project.placements[id].0) == scene);
    let hand = Hand {
        point,
        aspect,
        reach: args.reach.unwrap_or(project.usual.marks().hand.reach),
    };
    // One that cannot be calculated is not seen either.
    let ways = paths.into_iter().filter_map(|id| {
        let trace = kept.trace_in_shot(project, shot, (id, args.into), t);
        Some((id, trace?))
    });
    let path = on_path(&at, &ways.collect::<Vec<_>>(), args.open, &hand);
    let counts = |id: &PlacementId| args.pinned != Some(false) || !project.placements[id].1.pinned;
    let inside = |kept: &mut Kept, id: PlacementId, at: [f64; 3]| {
        let (kept, project) = kept.in_shot(project, shot);
        kept.frame_at(project, id, t).ok()?.inside(at)
    };
    let row =
        |kept: &mut Kept, id, at: [f64; 3], normal: [f64; 3], far: f64, on: Option<(u32, &str)>| {
            let inside = (args.inside == Some(true)).then(|| inside(kept, id, at));
            object([
                ("inside", inside.flatten().write()),
                ("placement", text(id)),
                ("at", at.write()),
                ("normal", normal.write()),
                ("distance", far.write()),
                ("face", on.map(|(face, _)| i64::from(face)).write()),
                ("side", or_nothing(on.map(|(_, side)| side))),
            ])
        };
    // They are drawn over the picture, so nothing is in front of them.
    let points = points_at(&at, point, aspect, project.usual.marks().hand.point).into_iter();
    let points = points.filter(|(id, ..)| counts(id));
    let mut all: Vec<_> = points
        .map(|(id, at, normal, far)| row(kept, id, at, normal, far, None))
        .collect();
    let hits = hits(kept, &at, point, aspect).into_iter();
    all.extend(hits.filter(|hit| counts(&hit.placement)).map(|hit| {
        let (_, one) = &project.placements[&hit.placement];
        let entity = project.entities.get(&one.entity);
        let forward = entity.map_or([0.0, 0.0, 1.0], |entity| entity.forward);
        let on = Some((hit.face, side_of(hit.own, forward)));
        row(kept, hit.placement, hit.at, hit.normal, hit.far, on)
    }));
    // Nobody worked out how bright it is there.
    let its = at.camera.as_ref().map_or(Is::Nothing.into(), |view| {
        sight(view, &at.moment.camera, aspect, None)
    });
    Ok(object([
        ("hits", Is::List(all).into()),
        ("t", t.write()),
        ("camera", its),
        ("path", path.unwrap_or_else(|| Is::Nothing.into())),
    ]))
}

/// The answer to `view.plan`.
pub fn answer_plan(project: &Project, kept: &RefCell<Kept>, args: PlanOf) -> Result<Json, Refusal> {
    let kept = &mut *kept.borrow_mut();
    let (scene, aspect) = (args.scene, args.aspect);
    if aspect <= 0.0 {
        return Err(Refusal::bad("\"aspect\" is not more than 0"));
    }
    if !project.scenes.contains_key(&scene) {
        return Err(Refusal::unknown(format!("there is no scene {scene}")));
    }
    let q = args.q.unwrap_or(DOWN);
    let view = match args.placements {
        None if args.seen == Some(true) => above_seen(kept, project, scene, q, aspect),
        None => above(kept, project, scene, q, aspect),
        Some(these) => {
            these.iter().try_for_each(|id| there(project, *id))?;
            shows(project, args.shot, |shown| shown == scene)?;
            let t = args.t.unwrap_or_default();
            let through = Through::Camera(None);
            let is =
                kept.unlit(|kept| kept.evaluate_in_shot(project, args.shot, (scene, t), through));
            let (kept, project) = kept.in_shot(project, args.shot);
            above_these(kept, project, (scene, t, &is), &these, q, aspect)
        }
    };
    let camera = camera_of(project, &view);
    let camera = camera.ok_or_else(|| Refusal::bad("\"q\" is no direction"))?;
    Ok(sight(&view, &camera, aspect, None))
}

/// What a hand takes of these paths: a handle of the point that is open, a point, or the line.
fn on_path(
    is: &SceneMoment,
    paths: &[(PlacementId, Rc<Trace>)],
    open: Option<PointId>,
    hand: &Hand,
) -> Option<Json> {
    let camera = &is.moment.camera;
    let seen = |at| Some((camera.point(at, hand.aspect)?, camera.ahead(at)?));
    let (mut grips, mut are) = (Vec::new(), Vec::new());
    let mut put = |rank, places: [[f64; 3]; 2], what| {
        if let [Some(from), Some(to)] = places.map(seen) {
            let ends = [from, to];
            grips.push(Grip { rank, ends });
            are.push((what, places[0]));
        }
    };
    for (path, (_, trace)) in paths.iter().enumerate() {
        let way = &trace.way;
        for (index, (point, handles)) in way.points.iter().zip(&way.handles).enumerate() {
            let p = trace.point(index);
            put(1, [p; 2], (path, index, "point"));
            for (handle, name) in handles.iter().zip(["in", "out"]) {
                // One without a length is under its point.
                if Some(point.id) == open && *handle != [0.0; 3] {
                    put(0, [add(p, *handle); 2], (path, index, name));
                }
            }
        }
        for (piece, ends) in trace.line.windows(2).enumerate() {
            put(2, [ends[0], ends[1]], (path, piece, "line"));
        }
    }
    let (found, part) = take(&grips, hand)?;
    let ((path, index, name), at) = are[found];
    let (placement, trace) = &paths[path];
    let (way, placement) = (&trace.way, text(placement));
    if name == "line" {
        let away = trace.away(index as f64 + part);
        let u = ((index % PIECES) as f64 + part) / PIECES as f64;
        let (after, u) = (index / PIECES, u.clamp(0.001, 0.999));
        return Some(object([
            ("is", text(name)),
            ("placement", placement),
            ("after", text(way.points[after].id)),
            ("u", u.write()),
            ("at", add(on_curve(&way.curves[after], u), away).write()),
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

type PointAt = (PlacementId, [f64; 3], [f64; 3], f64);

/// The points of a scene that are shown at a point of the picture, the nearest first: where each
/// is, the way from there to the camera, and how far that is. Each is `half` as large, in heights
/// of the picture.
fn points_at(is: &SceneMoment, point: [f64; 2], aspect: f64, half: f64) -> Vec<PointAt> {
    let camera = &is.moment.camera;
    let mut all: Vec<PointAt> = Vec::new();
    for (id, overlay) in &is.overlays {
        let at = overlay.place.at;
        let Some(seen) = camera.point(at, aspect) else {
            continue;
        };
        let [x, y] = [(seen[0] - point[0]) * aspect, seen[1] - point[1]];
        // In a flat picture it is seen from where all rays begin.
        let from = camera.ray(seen, aspect);
        let from = from.map_or(camera.place.at, |(from, _)| from);
        let way = subtract(from, at);
        if let Some(normal) = unit(way).filter(|_| x * x + y * y <= half * half) {
            all.push((*id, at, normal, length(way)));
        }
    }
    kino_math::sort_by(&mut all, |a, b| a.3.total_cmp(&b.3));
    all
}

/// A part of a picture, from its corner at the top left to the one at the bottom right.
pub struct Part {
    least: [f64; 2],
    most: [f64; 2],
}

impl Part {
    pub fn new([a, b, c, d]: [f64; 4]) -> Self {
        Self {
            least: [a.min(c), b.min(d)],
            most: [a.max(c), b.max(d)],
        }
    }

    pub fn has(&self, [x, y]: [f64; 2]) -> bool {
        let is = |x, i: usize| self.least[i] <= x && x <= self.most[i];
        is(x, 0) && is(y, 1)
    }

    /// The points of the scene that are shown there. Nothing is ever in front of them.
    pub fn points(&self, is: &SceneMoment, aspect: f64) -> Vec<PlacementId> {
        let shown = is.overlays.iter().filter(|(_, overlay)| {
            let point = is.moment.camera.point(overlay.place.at, aspect);
            point.is_some_and(|point| self.has(point))
        });
        shown.map(|(id, _)| *id).collect()
    }

    /// All else that would be seen there if nothing were in front of it.
    pub fn covered(&self, kept: &mut Kept, is: &SceneMoment, aspect: f64) -> Vec<PlacementId> {
        let camera = &is.moment.camera;
        let Some([right, up, back]) = camera.axes() else {
            return Vec::new();
        };
        let [sx, sy] = camera.scale(aspect);
        // What is at `at` of half the picture lies on the side of a plane through the camera, or
        // beside it when that is flat.
        let side = |axis: [f64; 3], scale: f64, at: f64, way: f64| match camera.flat {
            None => (
                [0, 1, 2].map(|i| (axis[i] * scale + back[i] * at) * way),
                0.0,
            ),
            Some(_) => (axis.map(|x| x * scale * way), at * way),
        };
        let ([left, top], [far, low]) = (self.least, self.most);
        let sides = [
            side(right, sx, 2.0 * left - 1.0, 1.0),
            side(right, sx, 2.0 * far - 1.0, -1.0),
            side(up, sy, 1.0 - 2.0 * low, 1.0),
            side(up, sy, 1.0 - 2.0 * top, -1.0),
            (back.map(|x| -x), camera.near),
        ];
        let mut sides = sides.map(|(way, near)| Side {
            way,
            far: -dot(way, camera.place.at) - near,
        });
        if let Some(flat) = camera.flat {
            sides[4] = Side {
                way: flat.toward.map(|x| -x),
                far: flat.first,
            };
        }
        kept.within(is, &sides)
    }
}

/// What the ray through a point of the picture meets, the nearest first.
fn hits(kept: &mut Kept, is: &SceneMoment, point: [f64; 2], aspect: f64) -> Vec<Hit> {
    let camera = &is.moment.camera;
    let ray = camera.ray(point, aspect);
    ray.map_or(Vec::new(), |ray| kept.hits(is, ray, camera.begins(ray.1)))
}

/// What a thing stands on: the place right under the middle of it, when something is there. A
/// floor stands on itself. `None` when it hangs in the air, as photos and texts do.
pub fn under(
    kept: &mut Kept,
    project: &Project,
    (scene, is): (SceneId, &SceneMoment),
    id: PlacementId,
) -> Option<[f64; 3]> {
    let own = |thing: &&Thing| thing.seen && is.numbers[thing.number as usize] == id;
    let own = is.moment.all().find(own)?;
    let [_, normal, _] = own.place.turn.columns();
    let lies = unit(normal).is_some_and(|normal| normal[1].abs() > 0.5);
    if lies && is.shape(own.mesh)?.form == Form::Plane {
        return Some(own.place.at);
    }
    let (mut ground, feet) = Ground::new(kept, project, (scene, is), &[id]);
    let foot = feet.first()?.1?;
    let height = ground.under(&foot)?;
    // It may be a bit above that, and still nobody would say that it flies.
    let is_there = foot.at[1] - height <= foot.middle * 0.1 + 0.02;
    is_there.then(|| [foot.at[0], height, foot.at[2]])
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use kino_document::{Files, Turn, Value};
    use kino_evaluate::evaluate_scene;
    use kino_math::{Quat, cross};

    use super::*;
    use crate::tests::here::{Dice, between, points_of};

    #[test]
    fn what_is_too_clear_to_be_seen_is_not_picked() {
        let text = include_str!("../../../tests/commands/two-shots.txt");
        let files = kino_commands::run_file(&Files::new(), text).unwrap().files;
        let project = Project::open(&files).unwrap().0;
        let scene = *project.scenes.keys().next().unwrap();
        let camera = Through::Camera(project.placements.keys().nth(3).copied());
        let mut is = evaluate_scene(&project, scene, camera, Time::default());
        let mut kept = Kept::default();
        let whole = Part::new([0.0, 0.0, 1.0, 1.0]);
        for (opacity, seen) in [(0.0, false), (0.49, false), (0.5, true), (1.0, true)] {
            let still = Arc::make_mut(&mut is.moment.still);
            let things = still.iter_mut().chain(&mut is.moment.things);
            things.for_each(|thing| thing.surface.opacity = opacity);
            let any = (0..81).any(|n| {
                let point = [n % 9, n / 9].map(|x| f64::from(x) / 8.0);
                !hits(&mut kept, &is, point, 1.5).is_empty()
            });
            assert_eq!(any, seen, "{opacity}");
            let within = whole.covered(&mut kept, &is, 1.5);
            assert_eq!(!within.is_empty(), seen, "{opacity}");
        }
    }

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
        let (mut dice, mut kept) = (Dice(5), Kept::default());
        for round in 0..200 {
            let point = [0; 2].map(|_| between(&mut dice, 0.05, 0.95));
            let (ray, far) = (
                camera.ray(point, 1.5).unwrap().1,
                between(&mut dice, 8.0, 90.0),
            );
            let turn = Quat([0; 4].map(|_| between(&mut dice, -1.0, 1.0)))
                .unit()
                .unwrap();
            let size = [0; 3].map(|_| between(&mut dice, 0.1, 3.0));
            let p = [0, 1, 2].map(|i| from[i] + ray[i] * far);
            let is = put(1, p, round % 3, turn.0, size);
            let found = hits(&mut kept, &is, point, 1.5);
            let [hit] = found[..] else {
                panic!("{round}: {found:?}")
            };
            // It does not matter that all of them stand still.
            let mut moving = is.clone();
            moving.moment.things = is.moment.still.to_vec();
            (moving.shapes, moving.moment.still) = (is.still.shapes.clone(), Arc::default());
            moving.still = Arc::default();
            assert!(moving.moment.things.len() == 3);
            assert!(hits(&mut kept, &moving, point, 1.5) == found);
            assert_eq!(hit.placement, ids[1]);
            let away = subtract(hit.at, from);
            assert!(length(cross(away, ray)) < 1e-6 && (length(away) - hit.far).abs() < 1e-6);
            // It is a side that looks here.
            assert!(dot(hit.normal, ray) <= 0.0 && (length(hit.normal) - 1.0).abs() < 1e-9);
        }
        // One behind the other, nothing at all, and what is behind the camera.
        let mut both = |box_z, ball_z, point| {
            put(1, [0.0, 2.2, box_z], 1, straight, one);
            let is = put(2, [0.0, 2.2, ball_z], 2, straight, one);
            hits(&mut kept, &is, point, 1.5)
                .iter()
                .map(|hit| hit.placement)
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
            let scene = project.placements[&id].0;
            let is = evaluate_scene(project, scene, Through::Camera(None), t);
            under(&mut Kept::default(), project, (scene, &is), id)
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

    /// What stands on its feet is taken where its middle goes, and not at its feet.
    #[test]
    fn a_hand_takes_a_way_where_it_is_seen() {
        let example = include_str!("../../../tests/commands/two-shots.txt");
        let all = kino_commands::run_file(&Files::new(), example).unwrap();
        let mut project = Project::open(&all.files).unwrap().0;
        let (scene, id) = *project.motions.keys().next().unwrap();
        let entity = project.placements[&id].1.entity;
        let body = r#"{"shape":"box","origin":"floor","params":{"size":[1,3,1]}}"#;
        let body = kino_document::Body::of("shape", Json::read(body, 1).unwrap()).unwrap();
        let entity = project.entities.get_mut(&entity).unwrap();
        entity.parts.get_mut("main").unwrap().body = body;
        let points = points_of(&mut project).clone();
        let line = kino_evaluate::way_of(&project, id, None).curves;
        let view = View {
            p: [0.0, 3.0, 14.0],
            ..View::default()
        };
        let through = Through::View(view.clone());
        let camera = evaluate_scene(&project, scene, through, Time::default());
        for (at, is) in [
            (points[1].p, "point"),
            (points[0].p, "point"),
            (on_curve(&line[0], 0.4), "line"),
        ] {
            let kept = &RefCell::default();
            let ask = |at| {
                let args = Pick {
                    inside: None,
                    film: None,
                    n: None,
                    scene: Some(scene),
                    t: Some(Time::default()),
                    shot: None,
                    camera: None,
                    view: Some(view.clone()),
                    point: camera.moment.camera.point(at, 1.5).unwrap(),
                    aspect: 1.5,
                    paths: Some(vec![id]),
                    open: None,
                    reach: None,
                    pinned: None,
                    into: None,
                };
                let said = answer_pick(&project, kept, args).unwrap();
                said.get("path")
                    .cloned()
                    .filter(|path| path.is != Is::Nothing)
            };
            let above = add(at, [0.0, 1.5, 0.0]);
            assert!(ask(at).is_none());
            let held = ask(above).unwrap();
            assert_eq!(held.get("is").unwrap().is.text().unwrap(), is);
            let said: [f64; 3] = held.get("at").unwrap().clone().to().unwrap();
            assert!(length(subtract(said, above)) < 0.02, "{said:?} {above:?}");
        }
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
        let line = kino_evaluate::way_of(&project, id, None).curves;
        // As in the app, where it is the same for as long as nothing changes.
        let kept = RefCell::default();
        let far = |view: &View, aspect: f64, open: Option<PointId>, point: [f64; 2]| {
            let args = Pick {
                inside: None,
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
                pinned: None,
                into: None,
            };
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
                let reach = project.usual.marks().hand.reach;
                // All over the picture, whatever is taken is in front of the camera and near.
                for spot in 0..10_000 {
                    let hand = [spot % 100, spot / 100].map(|x| f64::from(x) / 100.0);
                    let Some(held) = far(view, aspect, None, hand) else {
                        continue;
                    };
                    let at: [f64; 3] = held.get("at").unwrap().clone().to().unwrap();
                    assert!(off(at, hand) <= reach * 1.05, "{at:?} {hand:?}");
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
