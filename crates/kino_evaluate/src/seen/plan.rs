//! A plan of a scene: seen from above, where nothing gets smaller with the distance, and every
//! kind of thing has one color.

use std::sync::Arc;

use kino_document::{PlacementId, Project, SceneId, View};
use kino_frame::{
    Behind, Camera, Finish, Light, Moment, PaintKey, Place, Surface, Thing, possible, white_at,
};
use kino_math::color::{Space, light};
use kino_math::{Quat, Time, add, dot, sqrt, unit};

use crate::film::film_time::{goes_until, moments_in};
use crate::kept::Kept;
use crate::layers::place::places_at;
use crate::layers::stack::that_count;
use crate::order::moved_with;
use crate::scene::{Overlay, SceneMoment, Through, camera_of};
use crate::seen::hit::{bounds_of, reach};
use crate::stand::{Standing, has_no_size};
use crate::way::follow::all_of;
use crate::way::points_of;

/// Straight down, with the far side of the scene (-z) at the upper edge.
pub const DOWN: [f64; 4] = [
    -std::f64::consts::FRAC_1_SQRT_2,
    0.0,
    0.0,
    std::f64::consts::FRAC_1_SQRT_2,
];

/// A plan of everything in `scene`, wherever it is seen while that goes on, and of the points of
/// its paths. It does not depend on the time, so it stands still while a film plays. `q` says from
/// where, and the picture is as wide as `aspect` times its height.
#[must_use]
pub fn above(kept: &mut Kept, project: &Project, scene: SceneId, q: [f64; 4], aspect: f64) -> View {
    all_above(kept, project, (scene, false), q, aspect)
}

/// The same of all that can be in a picture, so without the cameras and the lights.
#[must_use]
pub fn above_seen(
    kept: &mut Kept,
    project: &Project,
    scene: SceneId,
    q: [f64; 4],
    aspect: f64,
) -> View {
    all_above(kept, project, (scene, true), q, aspect)
}

fn all_above(
    kept: &mut Kept,
    project: &Project,
    (scene, seen): (SceneId, bool),
    q: [f64; 4],
    aspect: f64,
) -> View {
    let mut places: Vec<[f64; 3]> = Vec::new();
    // Mountains far away would make dots of all the others, unless there is nothing else.
    let mut here = project
        .placements
        .iter()
        .filter(|(_, (at, _))| *at == scene);
    let counts = |id: PlacementId| !is_back(project, id) && !(seen && is_unseen(project, id));
    let some = here.any(|(id, _)| counts(*id));
    let all = project.placements.values();
    let along = all.filter(|(at, is)| *at == scene && is.parent.is_some());
    // All at once, because everything in a long chain needs all that is before it.
    let stills = (along.count() > 0).then(|| kept.stills(project, scene));
    let beginning = |stills| Standing::with(kept, project, scene, stills, Time::default());
    let standing = stills.as_deref().map(beginning);
    for (id, (at, placement)) in &project.placements {
        if *at != scene || (some && !counts(*id)) {
            continue;
        }
        let within = standing.as_ref().map(|all| all.along(placement));
        let Ok(within) = within.unwrap_or(Ok(None)) else {
            continue;
        };
        let seen = |p: [f64; 3]| within.map_or(p, |frame| frame.place(p));
        places.extend(placement.at.p.fixed().copied().map(seen));
        let motion = project.motions.get(&(scene, *id)).into_iter();
        // The points of one that adds are no places.
        let layers = motion.flat_map(that_count).filter(|is| is.mode == "over");
        for layer in layers {
            places.extend(points_of(layer).iter().map(|point| seen(point.p)));
            if let Some(axes) = layer.going() {
                let still = placement.at.p.fixed().copied().unwrap_or_default();
                let at = |t| seen(places_at(axes, still, t, false));
                places.extend(axes.moments().map(at));
            }
            // One that follows nothing stands at a place.
            for follow in layer.position.as_ref().map(all_of).unwrap_or_default() {
                let p = follow.offset.filter(|_| follow.target.placement.is_none());
                places.extend(p.map(seen));
            }
        }
    }
    let before = places.len();
    kept.unlit(|kept| all_the_time(kept, project, scene, &mut places));
    // What can be seen is as large as it is. What has no shape is somewhere too.
    let has_shape = places.len() > before;
    let least = if seen && has_shape { 0.01 } else { 10.0 };
    all_of_these(&places, q, aspect, least)
}

/// Whether there is nothing of it in any picture.
fn is_unseen(project: &Project, id: PlacementId) -> bool {
    let one = project.placements.get(&id);
    let entity = one.and_then(|(_, one)| project.entities.get(&one.entity));
    entity.is_some_and(has_no_size)
}

/// Whether it belongs to what is behind everything.
fn is_back(project: &Project, id: PlacementId) -> bool {
    let one = project.placements.get(&id);
    let entity = one.and_then(|(_, one)| project.entities.get(&one.entity));
    entity.is_none_or(|is| &*is.category == "background")
}

/// The corners of everything that is seen in `scene`, at many moments of it. Of a background
/// there are none: a floor or a sky is as large as it likes, and all the others would be dots.
fn all_the_time(kept: &mut Kept, project: &Project, scene: SceneId, places: &mut Vec<[f64; 3]>) {
    let back =
        |is: &SceneMoment, thing: &Thing| is_back(project, is.numbers[thing.number as usize]);
    let mut put = |is: &SceneMoment, things: &[Thing]| {
        for thing in things.iter().filter(|thing| thing.seen && !back(is, thing)) {
            places.extend(corners(is, thing));
        }
    };
    let first = kept.evaluate_scene(project, scene, Through::Camera(None), Time::default());
    put(&first, &first.moment.still);
    put(&first, &first.moment.things);
    // The more of them move, the fewer moments there are, so that it takes no longer.
    let most = (MANY / first.moment.things.len().max(1)).clamp(1, 32);
    let mut times = moments_in(project, scene);
    if times.len() > most {
        times.clear();
    }
    let end = goes_until(project, scene).flicks();
    let part = |n: usize| Time::from_flicks((i128::from(end) * n as i128 / most as i128) as i64);
    times.extend((1..=most).map(part));
    for t in times {
        let is = kept.evaluate_scene(project, scene, Through::Camera(None), t);
        put(&is, &is.moment.things);
    }
}

/// No more things than this are looked at to find how large a plan has to be.
const MANY: usize = 8_000;

/// The corners of the box around a thing.
pub(crate) fn corners(is: &SceneMoment, thing: &Thing) -> impl Iterator<Item = [f64; 3]> {
    let ends = bounds_of(thing, is.shape(thing.mesh));
    (0..8).map(move |n| [0, 1, 2].map(|axis| f64::from(ends[n >> axis & 1][axis])))
}

/// The same of some things as they are now, with all that goes along with them.
#[must_use]
pub fn above_these(
    kept: &mut Kept,
    project: &Project,
    (scene, t, is): (SceneId, Time, &SceneMoment),
    these: &[PlacementId],
    q: [f64; 4],
    aspect: f64,
) -> View {
    let mut all = moved_with(project, scene, these);
    all.extend(these);
    kino_math::sort_by(&mut all, Ord::cmp);
    let mut places = Vec::new();
    for thing in is.moment.all().filter(|thing| thing.seen) {
        if all
            .binary_search(&is.numbers[thing.number as usize])
            .is_ok()
        {
            places.extend(corners(is, thing));
        }
    }
    // What has no shape is somewhere too.
    let least = if places.is_empty() { 4.0 } else { 0.01 };
    for id in these {
        let is = kept.whereabouts(project, *id, t);
        places.extend(is.ok().map(|is| is.p));
    }
    all_of_these(&places, q, aspect, least)
}

/// All of these places, with some space around them, and never less than so many metres.
fn all_of_these(places: &[[f64; 3]], q: [f64; 4], aspect: f64, least: f64) -> View {
    let turn = Quat(q).unit().and_then(Quat::to_mat3).unwrap_or_default();
    let axes = turn.columns();
    let ends = axes.map(|axis| {
        let along = places.iter().map(|p| dot(*p, axis));
        let ends = along.fold(None, |ends: Option<(f64, f64)>, x| {
            Some(ends.map_or((x, x), |(low, high)| (low.min(x), high.max(x))))
        });
        ends.unwrap_or_default()
    });
    let far = ends.map(|(low, high)| high - low);
    let to = |n: usize| axes[n].map(|x| x * (ends[n].0 + ends[n].1) / 2.0);
    View {
        p: add(to(0), add(to(1), to(2))),
        q,
        lens: 35.0,
        sensor: [36.0, 20.25],
        across: Some((1.2 * far[0]).max(1.2 * far[1] * aspect).max(least)),
        ..View::default()
    }
}

/// From sRGB to the light that everything is calculated in.
fn as_light(color: [f64; 3]) -> [f32; 3] {
    let color = Space::Linear.to_acescg(color.map(light));
    color.map(|x| x as f32)
}

impl SceneMoment {
    /// The same, in which every kind of thing has one color, and light from where it is seen.
    #[must_use]
    pub fn plain(&self, project: &Project, camera: Camera) -> Moment {
        let colors = &project.usual.marks().plan.colors;
        let color_of = |category: &str| {
            let color = colors.get(category).or_else(|| colors.get("others"));
            color.copied().unwrap_or_default()
        };
        let plain = |thing: &Thing| {
            let one = project.placements.get(&self.numbers[thing.number as usize]);
            let entity = one.and_then(|(_, one)| project.entities.get(&one.entity));
            Thing {
                surface: Surface {
                    base_color: as_light(color_of(entity.map_or("", |is| &is.category))),
                    roughness: 1.0,
                    specular_weight: 0.0,
                    ..Surface::default()
                },
                maps: None,
                paint: PaintKey::default(),
                ..*thing
            }
        };
        let all = |things: &[Thing]| things.iter().map(plain).collect::<Vec<_>>();
        let [right, up, back] = camera.axes().unwrap_or_default();
        let toward = [0, 1, 2].map(|i| (back[i] + 0.35 * up[i] - 0.25 * right[i]) as f32);
        // This much light makes a white surface as bright as the screen can be.
        let full = std::f64::consts::PI * white_at(Camera::SUNNY);
        let camera = Camera {
            ev: Camera::SUNNY,
            ..camera
        };
        Moment {
            things: all(&self.moment.things),
            still: Arc::new(all(&self.moment.still)),
            lights: vec![
                Light::Sun {
                    toward,
                    lux: (0.7 * full) as f32,
                    color: [1.0; 3],
                    size: 0.0,
                    shadows: false,
                },
                Light::Around {
                    lux: (0.35 * full) as f32,
                    color: [1.0; 3],
                },
            ],
            camera,
            background: Behind::Screen([0.03; 3]),
            fog: None,
            corners: kino_frame::Corners::default(),
            opened: None,
            ev: Camera::SUNNY,
            finish: Finish::default(),
        }
    }

    /// Sees all of it from `view` instead, when there is such a camera.
    pub fn see_from(&mut self, project: &Project, view: View) -> bool {
        let Some(mut camera) = camera_of(project, &view) else {
            return false;
        };
        self.fit(&mut camera);
        camera.ev = possible(self.moment.ev - view.brighter);
        (self.moment.camera, self.camera) = (camera, Some(view));
        true
    }

    /// In a flat picture the rays begin above the highest thing, or where that is cut, and end
    /// below the lowest. The nearer both are, the better the card knows what is in front.
    pub fn fit(&self, camera: &mut Camera) {
        let Some(flat) = &mut camera.flat else {
            return;
        };
        let (mut high, mut low) = (f64::MIN, f64::MAX);
        for thing in self.moment.all().filter(|thing| thing.seen) {
            let at = dot(flat.toward, thing.place.at);
            // What is that far away would make all the others worse.
            if let Some(shape) = self.shape(thing.mesh)
                && at.abs() < 1e7
            {
                let far = sqrt(reach(thing, shape));
                (high, low) = (high.max(at + far), low.min(at - far));
            }
        }
        if high < low {
            (high, low) = (0.0, 0.0);
        }
        // A paint can move the surface out of its shape.
        let more = 1.0 + (high - low) / 100.0;
        flat.first = flat.first.min(high + more);
        flat.last = low.min(flat.first) - more;
    }
}

/// What is nowhere to be seen in a picture and still stands somewhere in a scene: a camera, with
/// what it sees, or a light.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct Unseen {
    pub placement: PlacementId,
    pub p: [f64; 3],
    pub camera: Option<Camera>,
}

/// All of those in `scene` at the time `t`, by their ids.
pub fn unseen(kept: &mut Kept, project: &Project, (scene, t): (SceneId, Time)) -> Vec<Unseen> {
    let mut these = Vec::new();
    for entity in project.entities.values() {
        if has_no_size(entity) {
            these.push(entity.id);
        }
    }
    let mut all = Vec::new();
    for (id, (at, is)) in &project.placements {
        if *at != scene || these.binary_search(&is.entity).is_err() {
            continue;
        }
        let camera = kept.camera_at(project, scene, *id, t).ok();
        let p = match &camera {
            Some(camera) => Some(camera.place.at),
            None => kept.whereabouts(project, *id, t).ok().map(|is| is.p),
        };
        all.extend(p.map(|p| Unseen {
            placement: *id,
            p,
            camera,
        }));
    }
    all
}

/// Something in a plan that has a name there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Named {
    /// What it is.
    pub placement: PlacementId,
    /// The middle of it.
    pub p: [f64; 3],
    /// Whether there is nothing to be seen of it, or so little that it needs a dot.
    pub dot: bool,
}

/// What is written and drawn over a plan. It is in no picture that is given out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// What should have its name there, the most important first.
    pub names: Vec<Named>,
    /// The cameras and lights.
    pub unseen: Vec<Unseen>,
    /// Where the sun is, with length 1.
    pub sun: Option<[f64; 3]>,
}

/// No more names than this, however much there is. In every part of a plan of which so many are
/// beside and below each other there is only one.
const NAMES: usize = 200;
const PARTS: [usize; 2] = [32, 18];

/// Whose name is there first, when there is no room for all of them.
fn rank_of(project: &Project, id: PlacementId) -> u8 {
    let entity = project.placements.get(&id).map(|(_, one)| one.entity);
    let entity = entity.and_then(|id| project.entities.get(&id));
    match entity.map_or("", |is| &is.category) {
        "camera" => 1,
        "person" => 2,
        "vehicle" => 3,
        "background" => 5,
        _ => 4,
    }
}

impl SceneMoment {
    /// What is written and drawn over the plan that `camera` sees. What has one of the numbers
    /// `chosen` comes first, which are in order.
    #[must_use]
    pub fn marks(
        &self,
        project: &Project,
        mut unseen: Vec<Unseen>,
        chosen: &[u32],
        (camera, aspect): (&Camera, f64),
    ) -> Marks {
        let Some(flat) = camera.flat else {
            return Marks::default();
        };
        let tiny = project.usual.marks().plan.dot * flat.across;
        let mut parts = vec![None; PARTS[0] * PARTS[1]];
        let mut put = |is: Named, is_chosen: bool| {
            let Some(at) = camera.point(is.p, aspect) else {
                return;
            };
            if !at.iter().all(|x| (0.0..1.0).contains(x)) {
                return;
            }
            let [x, y] = [0, 1].map(|i| (at[i] * PARTS[i] as f64) as usize);
            let part: &mut Option<(u8, Named)> = &mut parts[y * PARTS[0] + x];
            if let Some((0, _)) = part {
                return;
            }
            let rank = if is_chosen {
                0
            } else {
                rank_of(project, is.placement)
            };
            if part.as_ref().is_none_or(|(was, _)| rank < *was) {
                *part = Some((rank, is));
            }
        };
        let is_chosen = |id: &PlacementId| {
            let number = self.numbers.binary_search(id);
            number.is_ok_and(|at| chosen.binary_search(&(at as u32)).is_ok())
        };
        let mut without: Vec<_> = self
            .overlays
            .iter()
            .map(|(id, is)| (*id, is.place.at))
            .collect();
        without.extend(unseen.iter().map(|is| (is.placement, is.p)));
        for (placement, p) in without {
            if flat.shows(p) {
                let one = Named {
                    placement,
                    p,
                    dot: true,
                };
                put(one, is_chosen(&placement));
            }
        }
        // What is made of several parts has one name, in the middle of all of them that are seen.
        let mut all: Vec<Option<[[f64; 3]; 2]>> = vec![None; self.numbers.len()];
        for thing in self.moment.all().filter(|thing| thing.seen) {
            let ends = bounds_of(thing, self.shape(thing.mesh)).map(|end| end.map(f64::from));
            // The corner that is seen last when it is cut.
            let last = [0, 1, 2].map(|i| ends[usize::from(flat.toward[i] < 0.0)][i]);
            if !flat.shows(last) {
                continue;
            }
            let whole = &mut all[thing.number as usize];
            let [from, to] = whole.unwrap_or(ends);
            *whole = Some([
                [0, 1, 2].map(|i| from[i].min(ends[0][i])),
                [0, 1, 2].map(|i| to[i].max(ends[1][i])),
            ]);
        }
        for (number, ends) in all.into_iter().enumerate() {
            let Some(ends) = ends else { continue };
            let far = [0, 1, 2].map(|i| ends[1][i] - ends[0][i]);
            let one = Named {
                placement: self.numbers[number],
                p: [0, 1, 2].map(|i| ends[0][i] + far[i] / 2.0),
                dot: dot(far, far) < tiny * tiny,
            };
            put(one, chosen.binary_search(&(number as u32)).is_ok());
        }
        let mut names: Vec<_> = parts.into_iter().flatten().collect();
        kino_math::sort_by(&mut names, |(a, one), (b, two)| {
            a.cmp(b).then(one.placement.cmp(&two.placement))
        });
        names.truncate(NAMES);
        unseen.retain(|is| flat.shows(is.p));
        if unseen.len() > NAMES {
            // Of so many only those that have a name there. Nobody can tell the others apart.
            let mut named: Vec<_> = names.iter().map(|(_, one)| one.placement).collect();
            kino_math::sort_by(&mut named, PlacementId::cmp);
            unseen.retain(|is| named.binary_search(&is.placement).is_ok());
        }
        let sun = self.moment.lights.iter().find_map(|light| match light {
            Light::Sun { toward, .. } => unit(toward.map(f64::from)),
            _ => None,
        });
        Marks {
            names: names.into_iter().map(|(_, one)| one).collect(),
            unseen,
            sun,
        }
    }

    /// Shows all of these as points, and none that is cut off from the plan.
    pub fn with_points(&mut self, unseen: &[Unseen]) {
        for is in unseen {
            let overlay = Overlay {
                form: "ball",
                place: Place {
                    at: is.p,
                    ..Place::default()
                },
                facing: [0.0, 0.0, 1.0],
                color: [1.0; 3],
            };
            self.overlays.push((is.placement, overlay));
        }
        if let Some(flat) = self.moment.camera.flat {
            self.overlays.retain(|(_, is)| flat.shows(is.place.at));
        }
    }
}
