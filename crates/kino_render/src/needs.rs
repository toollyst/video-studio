//! How fine the pictures on surfaces have to be for a picture of a moment. That depends on what
//! is in it and from where it is seen, and on nothing that was drawn before.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_1_PI;

use kino_frame::{
    Behind, Camera, Light, Maps, Moment, PaintKey, PictureKey, PictureShape, Slot, Thing,
};
use kino_math::{cross, dot, length, log2, sqrt, subtract, unit};
use kino_mesh::Mesh;

use crate::Meshes;

/// For each picture the first level of it that is looked up anywhere.
pub type Levels = BTreeMap<PictureKey, u32>;

/// A quarter of a level is told apart, from 2⁻³² to 2³².
const STEPS: usize = 256;

/// How far the coordinates of a shape go in a metre of it, where that is the least and along the
/// way on which it is the least. What covers less than half a percent of it does not count: at
/// the seams of something that was scanned there are always some slivers.
pub(crate) fn tightest(mesh: &Mesh) -> f32 {
    if mesh.uvs.is_empty() {
        return 0.0;
    }
    let mut covers = [0.0; STEPS];
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|corner| mesh.points[corner as usize].map(f64::from));
        let [p, q, r] = corners.map(|corner| mesh.uvs[corner as usize].map(f64::from));
        let (b, c) = (subtract(b, a), subtract(c, a));
        let area = length(cross(b, c));
        let long = length(b);
        if !(area > 0.0 && long > 0.0 && area.is_finite()) {
            continue;
        }
        // On the triangle, along its first side and at a right angle to that.
        let (x, y) = (dot(c, b) / long, area / long);
        let along = [0, 1].map(|i| (q[i] - p[i]) / long);
        let beside = [0, 1].map(|i| (r[i] - p[i] - along[i] * x) / y);
        let least = least([[along[0], beside[0]], [along[1], beside[1]]]);
        let step = (log2(least) * 4.0).floor() + STEPS as f64 / 2.0;
        // With no length at all that is the first one, and so it is without a number.
        covers[step.clamp(0.0, STEPS as f64 - 1.0) as usize] += area;
    }
    let most = covers.iter().sum::<f64>() * 0.005;
    let mut sum = 0.0;
    let step = covers.iter().position(|area| {
        sum += area;
        sum > most
    });
    match step {
        None | Some(0) => 0.0,
        Some(step) => kino_math::pow(2.0, (step as f64 - STEPS as f64 / 2.0) / 4.0) as f32,
    }
}

/// By how much this makes something longer, along the way on which that is the least.
fn least([[a, b], [c, d]]: [[f64; 2]; 2]) -> f64 {
    let sum = a * a + b * b + c * c + d * d;
    let area = a * d - b * c;
    let apart = sqrt((sum * sum - 4.0 * area * area).max(0.0));
    // The other one of the two is easy to tell exactly, and both together are the area.
    let largest = sqrt((sum + apart) / 2.0);
    if largest > 0.0 {
        area.abs() / largest
    } else {
        0.0
    }
}

/// How a picture lies on something, without the size of the picture, which nobody knows before
/// its file was read. Then how far one goes on the surface, at least, to the next point of the
/// picture that is drawn.
type Lies = ([[f32; 2]; 2], f64);

/// What pictures of moments need.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Needs(BTreeMap<PictureKey, Vec<Lies>>);

/// From where something is seen.
struct Eye<'a> {
    camera: &'a Camera,
    /// See [`Camera::across`].
    axes: [[f64; 3]; 3],
    /// See [`Camera::scale`].
    scale: [f64; 2],
    /// How far a point of the picture goes, one metre ahead. In a flat one that is everywhere.
    step: f64,
    /// At the edge of a picture it goes less far than that: by this, for every metre from the
    /// camera and not only ahead.
    edge: f64,
}

impl Needs {
    /// What is needed for a picture of `moment` that is so wide and so high.
    #[must_use]
    pub fn of(moment: &Moment, [width, height]: [u32; 2], meshes: &Meshes) -> Self {
        let mut all = Self::default();
        all.add(moment, [width, height], meshes);
        all
    }

    /// Something else is needed too.
    pub fn add(&mut self, moment: &Moment, [width, height]: [u32; 2], meshes: &Meshes) {
        let camera = &moment.camera;
        let aspect = f64::from(width) / f64::from(height.max(1));
        let Some(axes) = camera.axes() else {
            return;
        };
        let scale = camera.scale(aspect);
        let corner = camera.corner(aspect);
        let eye = Eye {
            camera,
            axes: camera.across(axes),
            scale,
            step: 2.0 / (scale[0] * f64::from(width.max(1))),
            edge: 1.0 / (corner * corner),
        };
        for thing in moment.things.iter().chain(&*moment.still) {
            if let Some(maps) = thing.maps.as_ref().filter(|_| thing.seen) {
                self.thing(thing, maps, &eye, meshes);
            }
        }
        // All around once is from one edge of a photo to the other, and half of that from above
        // to below.
        let around = [[FRAC_1_PI as f32 / 2.0, 0.0], [0.0, FRAC_1_PI as f32]];
        if let Behind::Photo(photo) = &moment.background {
            self.lies(photo.picture, around, eye.step * eye.edge);
        }
        for light in &moment.lights {
            if let Light::Photo(photo) = light {
                // It is made for that, and all of it counts.
                self.lies(photo.picture, around, 0.0);
            }
        }
    }

    /// One goes at least so far on something to the next point of a picture that lies there so.
    fn lies(&mut self, key: PictureKey, how: [[f32; 2]; 2], far: f64) {
        let all = self.0.entry(key).or_default();
        match all.iter_mut().find(|(there, _)| *there == how) {
            Some((_, least)) => *least = least.min(far),
            None => all.push((how, far)),
        }
    }

    fn thing(&mut self, thing: &Thing, maps: &Maps, eye: &Eye<'_>, meshes: &Meshes) {
        let Some(Some(mesh)) = meshes.get(thing.mesh) else {
            return;
        };
        let (step, is_seen) = eye.sees(thing, mesh.ends);
        for take in &maps.takes {
            // What a picture cuts out has a shadow, and that can be seen when the thing is not. A
            // paint can cut something out by any of them, and push it to where it is seen.
            let cuts = take.slot == Slot::Opacity || thing.paint != PaintKey::default();
            let is_needed = is_seen || thing.shadow && cuts;
            let Some((key, _)) = maps.pictures.get(take.picture).filter(|_| is_needed) else {
                continue;
            };
            // From three sides it goes a metre in a metre, and less where it lies aslant.
            let tight = match take.sides || !mesh.uvs {
                true => 0.577,
                false => f64::from(mesh.tightest),
            };
            let turn = take.from.map(|[a, b, _]| [a, b]);
            self.lies(*key, turn, tight * step);
        }
    }

    /// The pictures that something needs.
    pub fn all(&self) -> impl Iterator<Item = PictureKey> {
        self.0.keys().copied()
    }

    /// The first level that is looked up of one that has this shape. `None` when nothing needs it.
    #[must_use]
    pub fn level(&self, key: PictureKey, shape: &PictureShape) -> Option<u32> {
        let [width, height] = shape.size.map(f64::from);
        let far = |([[a, b], [c, d]], step): &Lies| {
            let [a, b, c, d] = [a, b, c, d].map(|x| f64::from(*x));
            least([[a * width, b * width], [c * height, d * height]]) * step
        };
        // So many points of the picture lie between two that are drawn.
        let far = self.0.get(&key)?.iter().map(far).fold(f64::MAX, f64::min);
        // Where that is farther along one way than along the other, a card takes several, and a
        // whole number of them. So they can be from a level that is finer by one.
        let level = log2(far).floor() - 1.0;
        Some(level.clamp(0.0, f64::from(shape.levels() - 1)) as u32)
    }
}

impl Eye<'_> {
    /// How far one goes on something, at least, to the next point of the picture, measured as the
    /// thing itself is. And whether it can be in the picture at all.
    fn sees(&self, thing: &Thing, [low, high]: [[f32; 3]; 2]) -> (f64, bool) {
        let columns = thing.place.turn.columns();
        let long = columns.map(length);
        let largest = long.into_iter().fold(0.0, f64::max);
        let middle = [0, 1, 2].map(|i| f64::midpoint(low[i].into(), high[i].into()));
        let half = [0, 1, 2].map(|i| (f64::from(high[i]) - f64::from(low[i])) / 2.0);
        let away = subtract(thing.place.at, self.camera.place.at);
        let along = |by: [f64; 3]| {
            [0, 1, 2].map(|i| (0..3).map(|n| columns[n][i] * by[n]).sum::<f64>() + away[i])
        };
        let middle = along(middle);
        let far = [0, 1, 2].map(|i| long[i] * half[i]);
        let is_seen = self.is_seen(middle, far.iter().sum());
        if self.camera.flat.is_some() {
            return (self.step / largest, is_seen);
        }
        // The camera from the middle of the box, along its three ways. When they are not at right
        // angles they say nothing, and it could be as near as that.
        let others = |i: usize| [(i + 1) % 3, (i + 2) % 3];
        let is_right = (0..3).all(|i| {
            let [j, _] = others(i);
            dot(columns[i], columns[j]).abs() <= 1e-6 * long[i] * long[j]
        });
        let nearest = [0, 1, 2].map(|i| {
            // Something as flat as a photo has no length along one of them.
            let [j, k] = others(i);
            let way = unit(columns[i]).or_else(|| unit(cross(columns[j], columns[k])));
            way.map_or(0.0, |way| (dot(middle, way).abs() - far[i]).max(0.0))
        });
        let from_ball = length(middle) - far.iter().sum::<f64>();
        let nearest = if is_right { length(nearest) } else { from_ball };
        let nearest = nearest.max(self.camera.near);
        (nearest * self.edge * self.step / largest, is_seen)
    }

    /// Whether a ball that is so large and has its middle there can be in the picture. `far` can be
    /// more than it has to be.
    fn is_seen(&self, middle: [f64; 3], far: f64) -> bool {
        let [x, y, z] = self.axes.map(|axis| dot(middle, axis));
        let sides = [(x, self.scale[0]), (y, self.scale[1])];
        if self.camera.flat.is_some() {
            return sides
                .iter()
                .all(|(at, scale)| (at.abs() - far) * scale <= 1.0);
        }
        // Outside of a side of what it sees: how far from that plane.
        let is_inside =
            |(at, scale): &(f64, f64)| at.abs() * scale + z <= far * sqrt(scale * scale + 1.0);
        far - z >= self.camera.near && sides.iter().all(is_inside)
    }
}
