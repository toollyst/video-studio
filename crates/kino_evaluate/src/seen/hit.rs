//! What a ray meets in a scene, and on what something would stand there.

use std::rc::Rc;

use kino_document::{PlacementId, Project, SceneId};
use kino_frame::{MeshKey, Thing};
use kino_math::{Mat3, add, cross, dot, unit};
use kino_mesh::{Bounds, Met, Side, Solid, Tree};

use crate::kept::Kept;
use crate::look::shape::Shape;
use crate::order::in_order;
use crate::scene::SceneMoment;
use crate::way::facing::{Axes, apply};

/// From where, and which way, with length 1.
pub type Ray = ([f64; 3], [f64; 3]);

/// What a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// What it is.
    pub placement: PlacementId,
    /// Where it is met.
    pub at: [f64; 3],
    /// How far away that is.
    pub far: f64,
    /// Which way the surface looks there, on the side that the ray comes from, with length 1.
    pub normal: [f64; 3],
    /// The same on its outside, as the entity itself is turned.
    pub own: [f64; 3],
    /// Which face of its shape.
    pub face: u32,
}

/// So many shapes are kept, more than anybody has in one scene.
const SOLIDS: usize = 512;

/// What is flat gets a bit of thickness, so that there are directions to go into.
fn with_thickness(turn: Mat3) -> Axes {
    let [x, y, z] = turn.columns();
    let flat = |axis: [f64; 3]| axis == [0.0; 3];
    let thin = |a, b| unit(cross(a, b)).map_or([0.0; 3], |up| up.map(|x| x * 1e-6));
    match [flat(x), flat(y), flat(z)] {
        [true, false, false] => [thin(y, z), y, z],
        [false, true, false] => [x, thin(z, x), z],
        [false, false, true] => [x, y, thin(x, y)],
        _ => [x, y, z],
    }
}

/// Whether there is anything of it to press. In a plan everything has its color.
fn can_be_pressed(is: &SceneMoment, thing: &Thing) -> bool {
    thing.seen && (is.moment.camera.flat.is_some() || !thing.is_clear())
}

/// How far a thing reaches from its origin at the most, squared.
pub(crate) fn reach(thing: &Thing, shape: &Shape) -> f64 {
    let far = add(shape.size.map(|x| x / 2.0), shape.middle());
    let size: f64 = thing
        .place
        .turn
        .columns()
        .map(|axis| dot(axis, axis))
        .iter()
        .sum();
    dot(far, far) * size * 1.000_001 + 1e-12
}

/// Where a thing is met, with the way out of it as it is turned in the world. The ray goes into
/// the directions of the thing, so that its shape stays as it is.
fn meets(thing: &Thing, solid: &Solid, (from, way): Ray, near: f64) -> Option<(Met, [f64; 3])> {
    let [x, y, z] = with_thickness(thing.place.turn);
    let rows = [cross(y, z), cross(z, x), cross(x, y)];
    let volume = dot(x, rows[0]);
    let into = |v: [f64; 3]| rows.map(|row| dot(row, v) / volume);
    let start = [0, 1, 2].map(|i| from[i] - thing.place.at[i]);
    let met = solid.first(into(start), into(way), near, f64::INFINITY)?;
    // One that is mirrored is turned inside out by this.
    let normal = apply(&rows, met.normal).map(|x| x * volume.signum());
    Some((met, unit(normal)?))
}

impl Kept {
    /// The triangles of a shape, for rays. They are made when something first comes near.
    pub(crate) fn solid(&mut self, key: MeshKey, shape: &Shape) -> Rc<Solid> {
        if let Some((_, solid)) = self.solids.iter().find(|(is, _)| *is == key) {
            return Rc::clone(solid);
        }
        if self.solids.len() >= SOLIDS {
            self.solids.clear();
        }
        let solid = Rc::new(Solid::new(shape.drawn()));
        self.solids.push((key, Rc::clone(&solid)));
        solid
    }

    /// All that this ray meets of what is seen, the nearest first, and each of them once. Nothing
    /// counts that is nearer than `near`: whoever stands in a room sees the wall on the other side.
    pub fn hits(&mut self, is: &SceneMoment, ray: Ray, near: f64) -> Vec<Hit> {
        let (from, way) = ray;
        let mut all = Vec::new();
        for thing in is.moment.all().filter(|thing| can_be_pressed(is, thing)) {
            let Some(shape) = is.shape(thing.mesh) else {
                continue;
            };
            // A look from the side is enough for nearly all of them.
            let to = [0, 1, 2].map(|i| thing.place.at[i] - from[i]);
            let beside = cross(to, way);
            if dot(beside, beside) > reach(thing, shape) {
                continue;
            }
            let solid = self.solid(thing.mesh, shape);
            let Some((met, normal)) = meets(thing, &solid, ray, near) else {
                continue;
            };
            let toward = if dot(normal, way) > 0.0 { -1.0 } else { 1.0 };
            all.push(Hit {
                placement: is.numbers[thing.number as usize],
                at: [0, 1, 2].map(|i| from[i] + way[i] * met.far),
                far: met.far,
                normal: normal.map(|x| x * toward),
                own: unit(met.normal).unwrap_or_default(),
                face: met.face,
            });
        }
        kino_math::sort_by(&mut all, |a, b| a.far.total_cmp(&b.far));
        all
    }

    /// All that is seen and has any of it on all of these sides, also behind something else. Each
    /// is there once, in the order of the scene.
    pub fn within(&mut self, is: &SceneMoment, sides: &[Side]) -> Vec<PlacementId> {
        let mut all = Vec::new();
        for thing in is.moment.all().filter(|thing| can_be_pressed(is, thing)) {
            let Some(shape) = is.shape(thing.mesh) else {
                continue;
            };
            let far = reach(thing, shape);
            let is_out = |side: &Side| {
                let by = side.of(thing.place.at);
                by < 0.0 && by * by > far * dot(side.way, side.way)
            };
            if sides.iter().any(is_out) {
                continue;
            }
            // The sides go into the directions of the thing, as rays do.
            let axes = thing.place.turn.columns();
            let own = sides.iter().map(|side| Side {
                way: axes.map(|axis| dot(side.way, axis)),
                far: side.of(thing.place.at),
            });
            let own: Vec<_> = own.collect();
            if self.solid(thing.mesh, shape).is_within(&own) {
                all.push(is.numbers[thing.number as usize]);
            }
        }
        kino_math::sort_by(&mut all, Ord::cmp);
        all.dedup();
        all
    }
}

/// Which side of an entity looks this way, when its front looks to `forward`: `front`, `back`,
/// `left`, `right`, `top` or `bottom`.
#[must_use]
pub fn side_of(own: [f64; 3], forward: [f64; 3]) -> &'static str {
    let up = [0.0, 1.0, 0.0];
    let left = cross(up, forward);
    let sides = [
        (forward, ["front", "back"]),
        (up, ["top", "bottom"]),
        (left, ["left", "right"]),
    ];
    let mut best = (0.0, "front");
    for (axis, [name, other]) in sides {
        let is = dot(own, unit(axis).unwrap_or_default());
        // What looks as much to two sides counts for the first of these.
        if is.abs() > best.0 + 1e-9 {
            best = (is.abs(), if is > 0.0 { name } else { other });
        }
    }
    best.1
}

/// Something that can be put onto the ground, with all that goes along with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    /// The middle of the lowest that there is of it.
    pub at: [f64; 3],
    /// How high the middle of all of it is above that.
    pub middle: f64,
    /// And how high its uppermost point is.
    pub top: f64,
    /// How far all of it reaches along x and z to either side, on average.
    pub half: [f64; 2],
}

impl Foot {
    /// Of something that has no shape.
    #[must_use]
    pub fn of_point(at: [f64; 3]) -> Self {
        Self {
            at,
            middle: 0.0,
            top: 0.0,
            half: [0.0; 2],
        }
    }
}

/// The least and the most along x, y and z.
type Box3 = [[f64; 3]; 2];
const NOWHERE: Box3 = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
/// Those of some things that go along with none of the others.
type Feet = Vec<(PlacementId, Option<Foot>)>;

fn reaches(is: &mut Box3, p: [f64; 3]) {
    for i in 0..3 {
        is[0][i] = is[0][i].min(p[i]);
        is[1][i] = is[1][i].max(p[i]);
    }
}

/// Those of `these` that go along with none of the others, then all that is a part of them, with
/// the number of which one, and all else that is seen.
fn sorted_out<'a>(
    project: &Project,
    scene: SceneId,
    is: &'a SceneMoment,
    these: &[PlacementId],
) -> (Feet, Vec<(usize, &'a Thing)>, Vec<&'a Thing>) {
    // Each comes after what it goes along with.
    let mut with: Vec<Option<usize>> = vec![None; is.numbers.len()];
    let mut feet: Feet = Vec::new();
    let number = |id| is.numbers.binary_search(&id).ok();
    let mut these = these.to_vec();
    kino_math::sort_by(&mut these, Ord::cmp);
    for id in in_order(project, scene) {
        let (Some(at), Some((_, one))) = (number(id), project.placements.get(&id)) else {
            continue;
        };
        let parent = one
            .parent
            .as_ref()
            .and_then(|parent| number(parent.placement));
        with[at] = parent.and_then(|parent| with[parent]);
        if with[at].is_none() && these.binary_search(&id).is_ok() {
            with[at] = Some(feet.len());
            feet.push((id, None));
        }
    }
    let (mut its, mut things) = (Vec::new(), Vec::new());
    // What nobody sees counts only when there is nothing else.
    let mut is_seen = vec![false; feet.len()];
    for thing in is.moment.all() {
        match with[thing.number as usize] {
            Some(foot) => {
                is_seen[foot] |= thing.seen;
                its.push((foot, thing));
            }
            None if thing.seen => things.push(thing),
            None => {}
        }
    }
    its.retain(|(foot, thing)| thing.seen || !is_seen[*foot]);
    (feet, its, things)
}

/// All the points of these in the world.
fn points(
    kept: &mut Kept,
    is: &SceneMoment,
    its: &[(usize, &Thing)],
    each: &mut dyn FnMut(usize, [f64; 3]),
) {
    for (foot, thing) in its {
        let Some(shape) = is.shape(thing.mesh) else {
            continue;
        };
        let solid = kept.solid(thing.mesh, shape);
        let turn = thing.place.turn.columns();
        for point in solid.points() {
            each(
                *foot,
                add(thing.place.at, apply(&turn, point.map(f64::from))),
            );
        }
    }
}

/// The boxes around those of `these` that go along with none of the others, each with all that
/// goes along with it: the least and the most along the axes of the world. What has no shape has
/// none.
pub fn boxes(
    kept: &mut Kept,
    project: &Project,
    (scene, is): (SceneId, &SceneMoment),
    these: &[PlacementId],
) -> Vec<(PlacementId, Option<[[f64; 3]; 2]>)> {
    let (feet, its, _) = sorted_out(project, scene, is, these);
    let mut around = vec![NOWHERE; feet.len()];
    points(kept, is, &its, &mut |foot, p| reaches(&mut around[foot], p));
    let around = around
        .into_iter()
        .map(|is| is[0][0].is_finite().then_some(is));
    feet.into_iter().map(|(id, _)| id).zip(around).collect()
}

/// All that something can stand on that is seen at a moment.
pub struct Ground<'a> {
    kept: &'a mut Kept,
    is: &'a SceneMoment,
    things: Vec<&'a Thing>,
    /// When many ask.
    tree: Option<Tree>,
}

impl<'a> Ground<'a> {
    /// The feet of those of `these` that go along with none of the others, and all that they can
    /// stand on, which is nothing of them. What has no shape has no foot.
    pub fn new(
        kept: &'a mut Kept,
        project: &Project,
        (scene, is): (SceneId, &'a SceneMoment),
        these: &[PlacementId],
    ) -> (Self, Vec<(PlacementId, Option<Foot>)>) {
        let (mut feet, its, things) = sorted_out(project, scene, is, these);
        // First how far each reaches, and then where the lowest of it is.
        let mut around = vec![NOWHERE; feet.len()];
        points(kept, is, &its, &mut |foot, p| reaches(&mut around[foot], p));
        let mut lowest = vec![NOWHERE; feet.len()];
        points(kept, is, &its, &mut |foot, p| {
            let [least, most] = around[foot];
            let wide = (0..3).map(|i| most[i] - least[i]).fold(0.0, f64::max);
            if p[1] <= least[1] + wide * 1e-5 {
                reaches(&mut lowest[foot], p);
            }
        });
        for ((_, foot), ([least, most], [from, to])) in
            feet.iter_mut().zip(around.iter().zip(&lowest))
        {
            let middle = |i: usize| (from[i] + to[i]) / 2.0;
            let top = most[1] - least[1];
            *foot = top.is_finite().then(|| Foot {
                at: [middle(0), least[1], middle(2)],
                middle: top / 2.0,
                top,
                half: [0, 2].map(|i| (most[i] - least[i]) / 2.0),
            });
        }
        let tree = (feet.len() > 8).then(|| {
            let boxes = things
                .iter()
                .map(|thing| bounds_of(thing, is.shape(thing.mesh)));
            Tree::new(&boxes.collect::<Vec<_>>())
        });
        let ground = Self {
            kept,
            is,
            things,
            tree,
        };
        (ground, feet)
    }

    /// How high the ground is on which it would stand: the first surface under its middle. Out of
    /// what it is sunk into it comes, as long as its top looks out of that. What is all inside of
    /// something is in a room, and stands on the floor of it. `None` when nothing is there.
    pub fn under(&mut self, foot: &Foot) -> Option<f64> {
        let [x, mut low, z] = foot.at;
        let mut best = None;
        // Where it comes out it can be sunk into the next one.
        for _ in 0..32 {
            // What lies on something already, up to what was rounded off, lies on it.
            let from = [x, low + foot.middle + 1e-5, z];
            let top = low + foot.top - from[1];
            let Some(out) = self.first(from, Some(top)) else {
                return self.first(from, None).map(|far| from[1] - far).or(best);
            };
            low = from[1] + out;
            best = Some(low);
        }
        best
    }

    /// How far it is down to the first surface, or up to the last one that is no higher than `top`
    /// and seen from behind: whoever sees it like that is in it, or under a floor that has no
    /// thickness.
    fn first(&mut self, from: [f64; 3], top: Option<f64>) -> Option<f64> {
        let way = [0.0, if top.is_some() { 1.0 } else { -1.0 }, 0.0];
        let mut found: Option<f64> = None;
        let mut look = |thing: &Thing, until: f64| {
            let Some(shape) = self.is.shape(thing.mesh) else {
                return until;
            };
            let to = [0, 1, 2].map(|i| thing.place.at[i] - from[i]);
            if to[0] * to[0] + to[2] * to[2] > reach(thing, shape) {
                return until;
            }
            let solid = self.kept.solid(thing.mesh, shape);
            let Some((met, normal)) = meets(thing, &solid, (from, way), 0.0) else {
                return until;
            };
            match top {
                None => {
                    found = Some(met.far.min(until));
                    met.far.min(until)
                }
                Some(top) => {
                    if normal[1] > 0.0 && met.far <= top {
                        found = Some(found.map_or(met.far, |was| was.max(met.far)));
                    }
                    until
                }
            }
        };
        let far = top.unwrap_or(f64::INFINITY);
        match &self.tree {
            Some(tree) => tree.along(from, way, far, |one, far| {
                look(self.things[one as usize], far)
            }),
            None => {
                self.things.iter().fold(far, |far, thing| look(thing, far));
            }
        }
        found
    }
}

/// The box around a thing in the world.
pub(crate) fn bounds_of(thing: &Thing, shape: Option<&Shape>) -> Bounds {
    let turn = thing.place.turn.columns();
    let (size, middle) = shape.map_or_else(Default::default, |is| (is.size, is.middle()));
    let middle = add(thing.place.at, apply(&turn, middle));
    let half = [0, 1, 2].map(|i| {
        (0..3)
            .map(|axis| turn[axis][i].abs() * size[axis] / 2.0)
            .sum()
    });
    let half: [f64; 3] = half;
    [-1.0, 1.0].map(|way| [0, 1, 2].map(|i| (middle[i] + way * half[i]) as f32))
}
