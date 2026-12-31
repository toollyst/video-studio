//! Where something comes to be that a hand lets go of in a picture.

use kino_document::{Entity, EntityId, PlacementId, Project};
use kino_frame::{Camera, Place};
use kino_math::{Quat, add, cross, dot, subtract, unit};

use crate::kept::Kept;
use crate::look::bodies::shapes_of;
use crate::scene::SceneMoment;
use crate::seen::hit::Ray;
use crate::stand::has_no_size;
use crate::way::facing::apply;

/// How a hand lets go of something.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LetGo {
    /// The point of the picture, and its shape.
    pub point: [f64; 2],
    #[allow(missing_docs)]
    pub aspect: f64,
    /// Whether it stays in the air, whatever there is.
    pub air: bool,
    /// What does not count, because it is in the hand.
    pub without: Option<PlacementId>,
    /// It is turned by up to so many degrees to either side.
    pub turn: f64,
    /// It is larger or smaller by up to such a part.
    pub size: f64,
    /// With the same one it is turned and sized in the same way.
    pub seed: i64,
}

/// Where that is, and on what.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct Landing {
    pub p: [f64; 3],
    pub q: Quat,
    pub s: f64,
    pub on: Option<PlacementId>,
    /// `floor`, `wall`, `ceiling` or `air`.
    pub side: &'static str,
}

const UP: [f64; 3] = [0.0, 1.0, 0.0];
const AXES: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], UP, [0.0, 0.0, 1.0]];
/// No turn.
const STILL: Quat = Quat([0.0, 0.0, 0.0, 1.0]);

/// Two numbers from -1 to 1 that look like chance.
fn chance(seed: i64) -> [f64; 2] {
    let mut state = seed.cast_unsigned();
    [(); 2].map(|()| {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = state;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ (x >> 31)) >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
    })
}

/// What something looks like from the front: to its right, up and ahead. What looks up or down
/// has its top at the back.
fn own_axes(forward: [f64; 3]) -> [[f64; 3]; 3] {
    let ahead = unit(forward).unwrap_or([0.0, 0.0, 1.0]);
    let side = |up| unit(cross(up, ahead));
    let right = side(UP).or_else(|| side([0.0, 0.0, -ahead[1]]));
    let right = right.unwrap_or([1.0, 0.0, 0.0]);
    [right, cross(ahead, right), ahead]
}

/// The turn that takes one set of axes to another one.
fn between(from: [[f64; 3]; 3], to: [[f64; 3]; 3]) -> Quat {
    let axes = [0, 1, 2].map(|i| {
        let part = |n: usize| to[n].map(|x| x * from[n][i]);
        add(add(part(0), part(1)), part(2))
    });
    Quat::from_axes(axes).unwrap_or(STILL)
}

/// How far these reach along each of three ways, back and ahead. What is higher than `up_to` along
/// the second one does not count. There can be a million of them for every step of a hand.
fn reach(points: &[[f32; 3]], ways: [[f64; 3]; 3], up_to: f64) -> [[f64; 2]; 3] {
    let mut all = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
    for point in points {
        let point = point.map(f64::from);
        let far = ways.map(|way| dot(point, way));
        if far[1] <= up_to {
            for (all, far) in all.iter_mut().zip(far) {
                *all = [all[0].min(far), all[1].max(far)];
            }
        }
    }
    all
}

fn middle([a, b]: [f64; 2]) -> f64 {
    (a + b) / 2.0
}

/// Where a ray meets the height 0, when somebody can mean that: not farther away than `most`.
fn ground(camera: &Camera, (from, way): Ray, most: f64) -> Option<[f64; 3]> {
    let far = -from[1] / way[1];
    let is_near = match camera.flat {
        Some(_) => way[1].abs() > 0.1 && far.is_finite(),
        None => far > 0.0 && far <= most,
    };
    is_near.then(|| [from[0] + way[0] * far, 0.0, from[2] + way[2] * far])
}

impl Kept {
    /// Where an entity comes to be when a hand lets go of it there: it stands on what looks up,
    /// has its back to a wall and hangs from what looks down. Where nothing is it stands at the
    /// height 0, and in the sky it is as far away as what is in the middle of the picture.
    ///
    /// # Errors
    /// When nothing is seen there, or there is no such entity. The text says why.
    pub fn landing(
        &mut self,
        project: &Project,
        is: &SceneMoment,
        entity: EntityId,
        how: &LetGo,
    ) -> Result<Landing, String> {
        let entity = project.entities.get(&entity).ok_or("it is not there")?;
        let camera = &is.moment.camera;
        let ray = |point| camera.ray(point, how.aspect);
        let ray_here = ray(how.point).ok_or("no camera sees anything there")?;
        let [by_turn, by_size] = chance(how.seed);
        let s = 1.0 + by_size * how.size;
        let turned = |axis| Quat::about(axis, (by_turn * how.turn).to_radians());
        let turned = |axis| turned(axis).unwrap_or(STILL);

        let points = self.points_of(entity);
        let points = if points.is_empty() {
            &[[0.0; 3]][..]
        } else {
            &points
        };
        let own = |q: Quat, axes: [[f64; 3]; 3]| {
            axes.map(|axis| q.back().turn(axis).map(|x| x * entity.scale * s))
        };
        let has_eyes = has_no_size(entity);
        let kind = if has_eyes { entity.kind() } else { "shape" };
        let upright = match (kind, camera.axes()) {
            // It sees what is seen now, but in a plan that would be the floor.
            ("camera", Some(axes)) if camera.flat.is_none() => {
                Quat::from_axes(axes).unwrap_or(STILL)
            }
            ("camera", _) => STILL,
            ("light", _) => {
                let light = &project.usual.light;
                let aside = Quat::about(UP, light.aside.to_radians());
                let down = Quat::about([1.0, 0.0, 0.0], (-light.down).to_radians());
                aside.zip(down).map_or(STILL, |(a, b)| a * b)
            }
            _ => turned(UP),
        };

        let hand = &project.usual.marks().hand;
        let mut first = |ray: Ray| {
            let hits = self.hits(is, ray, camera.begins(ray.1)).into_iter();
            let mut hits = hits.filter(|hit| Some(hit.placement) != how.without);
            hits.next()
        };
        let hit = (!how.air).then(|| first(ray_here)).flatten();
        let surface = hit.map(|hit| (hit.at, hit.normal, Some(hit.placement)));
        let surface = surface.or_else(|| {
            let at = ground(camera, ray_here, hand.far).filter(|_| !how.air)?;
            Some((at, UP, None))
        });
        let land = |at: [f64; 3], q: Quat, off: [f64; 3], (on, side)| Landing {
            p: subtract(at, off).map(|x| (x * 1e6).round() / 1e6 + 0.0),
            q,
            s,
            on,
            side,
        };
        let Some((at, normal, on)) = surface else {
            let off = reach(points, own(upright, AXES), f64::INFINITY).map(middle);
            let at = self.in_the_air(is, (how, project.usual.ahead, hand.far), ray_here);
            return Ok(land(at, upright, off, (None, "air")));
        };
        if normal[1].abs() < hand.steep() {
            let high = subtract(UP, normal.map(|x| x * normal[1]));
            let high = unit(high).unwrap_or(UP);
            let axes = [cross(high, normal), high, normal];
            let q = match has_eyes {
                true => upright,
                false => turned(normal) * between(own_axes(entity.forward), axes),
            };
            let [right, high, ahead] = reach(points, own(q, axes), f64::INFINITY);
            let back = [middle(right), middle(high), ahead[0]];
            let part = |n: usize| axes[n].map(|x| x * back[n]);
            let off = add(add(part(0), part(1)), part(2));
            return Ok(land(at, q, off, (on, "wall")));
        }
        let ways = own(upright, AXES);
        let all @ [wide, high, deep] = reach(points, ways, f64::INFINITY);
        if normal[1] < 0.0 {
            let off = [middle(wide), high[1], middle(deep)];
            return Ok(land(at, upright, off, (on, "ceiling")));
        }
        // It stands on the middle of the lowest of it, as when it is put onto the ground.
        let most = all.map(|[a, b]| b - a).into_iter().fold(0.0, f64::max);
        let [wide, _, deep] = reach(points, ways, high[0] + most * 1e-5).map(middle);
        let eyes = if has_eyes { project.usual.eyes } else { 0.0 };
        let off = [wide, high[0] - eyes, deep];
        Ok(land(at, upright, off, (on, "floor")))
    }

    /// The corners of all shapes in an entity, seen from that.
    fn points_of(&mut self, entity: &Entity) -> Vec<[f32; 3]> {
        let mut all = Vec::new();
        for (shape, place) in shapes_of(entity) {
            let solid = self.solid(shape.key(), &shape);
            let axes = place.turn.columns();
            let is_same = place == Place::default();
            all.extend(solid.points().iter().map(|point| match is_same {
                true => *point,
                false => add(place.at, apply(&axes, point.map(f64::from))).map(|x| x as f32),
            }));
        }
        all
    }

    /// The place in this direction that is as far ahead as what somebody looks at, or as is
    /// usual.
    fn in_the_air(
        &mut self,
        is: &SceneMoment,
        (how, usual, most): (&LetGo, f64, f64),
        (from, way): Ray,
    ) -> [f64; 3] {
        let camera = &is.moment.camera;
        let Some([.., back]) = camera.axes() else {
            return from;
        };
        if camera.flat.is_some() {
            // Level, unless that is seen from the side.
            let normal = if back[1].abs() > 0.1 { UP } else { back };
            let far = dot(subtract(camera.place.at, from), normal) / dot(way, normal);
            return add(from, way.map(|x| x * far));
        }
        let ahead = |at| -dot(subtract(at, camera.place.at), back);
        let there = camera.ray([0.5, 0.5], how.aspect).and_then(|ray| {
            let hits = self.hits(is, ray, camera.begins(ray.1)).into_iter();
            let mut hits = hits.filter(|hit| Some(hit.placement) != how.without);
            hits.next().map(|hit| hit.at).or(ground(camera, ray, most))
        });
        let far = there.map_or(usual, ahead) / -dot(way, back);
        add(from, way.map(|x| x * far))
    }
}
