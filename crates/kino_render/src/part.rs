//! A large picture in parts. What only depends on how large the whole one is, such as where the
//! shadows are looked at from and how wide the largest circle is, is the same in each of them.

use kino_frame::{Camera, Moment, Opened, Part};
use kino_gpu::Gpu;
use kino_math::{add, sqrt};

use crate::scene_pass::lens;
use crate::{Meshes, Pictures, ScenePass, shadows};

/// The moment as the camera sees it that films only this part.
pub(crate) fn only(moment: &Moment, part: &Part) -> Moment {
    let mut is = moment.clone();
    is.camera = moment.camera.only(part);
    if let Some(Opened { cameras, .. }) = &mut is.opened {
        *cameras = cameras.map(|camera| camera.only(part));
    }
    is
}

/// How far apart two places of a picture are at most, in halves of its width, when they are seen
/// through these two cameras. Endless when one of them does not see it.
fn apart(before: ([f64; 3], &Camera), after: ([f64; 3], &Camera), aspect: f64) -> f64 {
    let point = |(at, camera): ([f64; 3], &Camera)| camera.point(at, aspect);
    match (point(before), point(after)) {
        (Some([a, b]), Some([c, d])) => {
            let (x, y) = (2.0 * (a - c), 2.0 * (b - d) / aspect);
            sqrt(x * x + y * y)
        }
        _ => f64::INFINITY,
    }
}

impl ScenePass {
    /// A part of a picture can begin at multiples of this. What is blurred is seen from as many
    /// points at once, and corners are looked at from every second one in groups of four.
    pub const STEP: u32 = 64;

    /// How many points around a part of a picture of this size have to be drawn with it, so that
    /// all in it is as in the whole one: as far as something is blurred or spread in it, and as far
    /// as a corner is dark. The pictures of this moment have to be on the card.
    pub fn around(
        &mut self,
        gpu: &Gpu,
        moment: &Moment,
        size: [u32; 2],
        (meshes, pictures): (&Meshes, &Pictures),
    ) -> u32 {
        let whole = Part {
            whole: size,
            at: [0; 2],
            size,
        };
        let camera = &moment.camera;
        let [wide, high] = size.map(f64::from);
        let aspect = wide / high;
        self.ready(gpu, (camera, whole), moment, (meshes, pictures), None);
        let Some((is, _, axes)) = lens(camera, aspect).filter(|_| camera.flat.is_none()) else {
            return Self::STEP;
        };
        let nearest = shadows::nearest(&self.list, camera, is, &axes);
        let nearest = nearest.unwrap_or(f64::INFINITY).max(camera.near);
        let quality = self.quality;
        let mut far: f64 = 0.0;
        if quality.ways > 0 && moment.corners.amount > 0.0 {
            let reach = moment.corners.reach * f64::from(is[1]) * high / 2.0 / nearest;
            far = far.max(reach.min(quality.within * high));
        }
        if let Some([all, one]) = camera.circles(aspect).filter(|_| quality.blur > 0) {
            let circle = all.abs().max((all + one / nearest).abs()) * camera.blurs * wide / 2.0;
            far = far.max(circle.min(quality.widest * high));
        }
        if let Some(opened) = moment.opened.as_ref().filter(|_| quality.streaks > 0) {
            let longest = quality.longest * high;
            far = far.max((way(moment, opened, nearest, aspect, meshes) * wide / 2.0).min(longest));
        }
        (far.ceil() as u32).saturating_add(Self::STEP)
    }
}

/// The longest way that something goes in the picture, in halves of its width. Nothing goes along
/// a straight line between the places that are looked at, so it is a little more.
fn way(moment: &Moment, opened: &Opened, nearest: f64, aspect: f64, meshes: &Meshes) -> f64 {
    let camera = &moment.camera;
    let mut longest: f64 = 0.0;
    // What stands still, at the corners, the sides and in the middle, as near as anything is and as
    // far away as one likes.
    for n in 0..9 {
        let point = [f64::from(n % 3) / 2.0, f64::from(n / 3) / 2.0];
        let Some((from, way)) = camera.ray(point, aspect) else {
            return f64::INFINITY;
        };
        let begins = camera.begins(way) * nearest / camera.near;
        for far in [begins, begins * 2.0, begins * 8.0, 1e9] {
            let at = add(from, way.map(|x| x * far));
            for other in &opened.cameras {
                longest = longest.max(apart((at, camera), (at, other), aspect));
            }
        }
    }
    for (thing, ways) in moment.things.iter().zip(&opened.places) {
        let (Some(ways), Some(Some(mesh))) = (ways, meshes.get(thing.mesh)) else {
            continue;
        };
        for corner in 0..8_usize {
            let own = [0, 1, 2].map(|i| f64::from(mesh.ends[corner >> i & 1][i]));
            let place = |is: &kino_frame::Place| {
                let [x, y, z] = is.turn.columns();
                [0, 1, 2].map(|i| is.at[i] + x[i] * own[0] + y[i] * own[1] + z[i] * own[2])
            };
            let now = place(&thing.place);
            for (is, other) in ways.iter().zip(&opened.cameras) {
                longest = longest.max(apart((now, camera), (place(is), other), aspect));
            }
        }
    }
    longest * 1.25
}
