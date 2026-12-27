//! A plan of a scene: seen from above, where nothing gets smaller with the distance, and every
//! kind of thing has one color.

use std::sync::Arc;

use kino_document::{PlacementId, Project, SceneId, View};
use kino_frame::{Behind, Camera, Finish, Light, Moment, PaintKey, Surface, Thing, WHITE};
use kino_math::color::{Space, light};
use kino_math::{Quat, Time, add, dot, sqrt};

use crate::follow::all_of;
use crate::hit::{bounds_of, reach};
use crate::kept::Kept;
use crate::order::moved_with;
use crate::place::places_at;
use crate::scene::{SceneMoment, camera_of};
use crate::stack::that_count;
use crate::stand::Standing;
use crate::way::points_of;

/// Straight down, with the far side of the scene (-z) at the upper edge.
pub const DOWN: [f64; 4] = [
    -std::f64::consts::FRAC_1_SQRT_2,
    0.0,
    0.0,
    std::f64::consts::FRAC_1_SQRT_2,
];

/// A plan of everything that has a fixed place in `scene`, and of the points of its paths. What
/// goes along with something is where that has it at the beginning. It does not depend on the
/// time, so it stands still while a film plays. `q` says from where, and the picture is as wide as
/// `aspect` times its height.
#[must_use]
pub fn above(kept: &mut Kept, project: &Project, scene: SceneId, q: [f64; 4], aspect: f64) -> View {
    let mut places: Vec<[f64; 3]> = Vec::new();
    let all = project.placements.values();
    let along = all.filter(|(at, is)| *at == scene && is.parent.is_some());
    // All at once, because everything in a long chain needs all that is before it.
    let stills = (along.count() > 0).then(|| kept.stills(project, scene));
    let beginning = |stills| Standing::with(kept, project, scene, stills, Time::default());
    let standing = stills.as_deref().map(beginning);
    for (id, (at, placement)) in &project.placements {
        if *at != scene {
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
    all_of_these(&places, q, aspect, 10.0)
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
            let ends = bounds_of(thing, is.shape(thing.mesh));
            let corner = |n: usize| [0, 1, 2].map(|axis| f64::from(ends[n >> axis & 1][axis]));
            places.extend((0..8).map(corner));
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
        cut: None,
        unknown: Default::default(),
    }
}

/// What a thing of this category looks like, in sRGB.
fn color_of(category: &str) -> [f64; 3] {
    match category {
        "person" => [0.33, 0.56, 0.86],
        "vehicle" => [0.84, 0.41, 0.33],
        "background" => [0.42, 0.47, 0.45],
        "light" => [0.92, 0.83, 0.42],
        "camera" => [0.6, 0.48, 0.82],
        "title" => [0.86, 0.5, 0.7],
        _ => [0.76, 0.77, 0.79],
    }
}

/// From sRGB to the light that everything is calculated in.
fn as_light(color: [f64; 3]) -> [f32; 3] {
    let color = Space::Linear.to_acescg(color.map(light));
    color.map(|x| x as f32)
}

/// This much light makes a white surface as bright as the screen can be.
const FULL: f64 = std::f64::consts::PI * WHITE;

impl SceneMoment {
    /// The same, in which every kind of thing has one color, and light from where it is seen.
    #[must_use]
    pub fn plain(&self, project: &Project, camera: Camera) -> Moment {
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
        Moment {
            things: all(&self.moment.things),
            still: Arc::new(all(&self.moment.still)),
            lights: vec![
                Light::Sun {
                    toward,
                    lux: (0.7 * FULL) as f32,
                    color: [1.0; 3],
                },
                Light::Around {
                    lux: (0.35 * FULL) as f32,
                    color: [1.0; 3],
                },
            ],
            camera,
            background: Behind::Screen([0.03; 3]),
            finish: Finish::default(),
        }
    }

    /// Sees all of it from `view` instead, when there is such a camera.
    pub fn see_from(&mut self, view: View) -> bool {
        let Some(mut camera) = camera_of(&view) else {
            return false;
        };
        self.fit(&mut camera);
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
