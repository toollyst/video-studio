use std::borrow::Cow;

use kino_math::{add, atan2, cross, dot, length, subtract, unit};

use crate::Mesh;
use crate::model::{HARD, Model, in_order};
use crate::split::{facing, split};

/// A box around something: its smallest and its largest corner.
pub type Bounds = [[f32; 3]; 2];

/// What is drawn of a [`Model`], and where each of it is from. It can be made again at any time.
/// Whoever puts it into another order does so with these lists too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    /// It has more points than the model where a corner looks different from the next face.
    pub mesh: Mesh,
    /// The point of the model for each point that is drawn.
    pub points: Vec<u32>,
    /// The face for each triangle.
    pub faces: Vec<u32>,
    /// And which three corners of that face it has, counted from 0.
    pub corners: Vec<[u32; 3]>,
}

const UP: [f64; 3] = [0.0, 1.0, 0.0];

impl Model {
    /// Which way one of the [`Model::faces`] looks, with length 1. Up when it has no inside.
    #[must_use]
    pub fn face_normal(&self, face: &[u32]) -> [f32; 3] {
        facing(&self.points, face).unwrap_or(UP).map(|x| x as f32)
    }

    /// Which way the surface faces at each corner. Without any [`Model::normals`], what is on
    /// both sides of an edge looks like one surface, unless the edge is [`HARD`] or does not
    /// have two faces that go on in each other.
    #[must_use]
    pub fn corner_normals(&self) -> Cow<'_, [[f32; 3]]> {
        if !self.normals.is_empty() {
            return Cow::Borrowed(&self.normals);
        }
        let surface = self.surfaces();
        let count = surface.iter().max().map_or(0, |last| last + 1);
        let (mut sums, mut at) = (vec![[0.0; 3]; count], 0);
        for face in self.faces() {
            let front = facing(&self.points, face);
            for i in 0..face.len() {
                let to = |other: usize| {
                    let [a, b] = [face[i], face[other % face.len()]];
                    let [a, b] = [a, b].map(|at| self.points[at as usize].map(f64::from));
                    subtract(b, a)
                };
                let (a, b) = (to(i + 1), to(i + face.len() - 1));
                let angle = atan2(length(cross(a, b)), dot(a, b));
                let sum = &mut sums[surface[at + i]];
                *sum = add(*sum, front.unwrap_or_default().map(|x| x * angle));
            }
            at += face.len();
        }
        let sums: Vec<_> = sums.into_iter().map(unit).collect();
        let (mut normals, mut at) = (Vec::with_capacity(self.corners.len()), 0);
        for face in self.faces() {
            let own = self.face_normal(face);
            let corners = &surface[at..at + face.len()];
            normals.extend(corners.iter().map(|one| match sums[*one] {
                Some(normal) => normal.map(|x| x as f32),
                None => own,
            }));
            at += face.len();
        }
        Cow::Owned(normals)
    }

    /// A number for each corner. It is the same for those at one point between which the surface
    /// goes on.
    fn surfaces(&self) -> Vec<usize> {
        let count = self.corners.len();
        let mut next: Vec<usize> = (1..=count).collect();
        let mut begin = 0;
        for face in self.faces() {
            next[begin + face.len() - 1] = begin;
            begin += face.len();
        }
        // The edges of all faces, and after them those that are hard.
        let hard = self.edges.iter().filter(|edge| edge.mark & HARD != 0);
        let hard: Vec<[u32; 2]> = hard.map(|edge| edge.points).collect();
        let way = |at: usize| match next.get(at) {
            Some(next) => [self.corners[at], self.corners[*next]],
            None => hard[at - count],
        };
        let ends = |at: usize| {
            let [a, b] = way(at);
            [a.min(b), a.max(b)]
        };
        let order = in_order(self.points.len(), count + hard.len(), ends);

        // Every corner points at an earlier one of the same surface, and the first at itself.
        let mut first: Vec<usize> = (0..count).collect();
        for edge in order.chunk_by(|a, b| ends(*a) == ends(*b)) {
            let &[one, two] = edge else { continue };
            if two >= count || way(one) == way(two) {
                continue;
            }
            for (mut a, mut b) in [(one, next[two]), (next[one], two)] {
                while first[a] != a {
                    first[a] = first[first[a]];
                    a = first[a];
                }
                while first[b] != b {
                    first[b] = first[first[b]];
                    b = first[b];
                }
                first[a.max(b)] = a.min(b);
            }
        }
        let mut surfaces = 0;
        for at in 0..count {
            first[at] = if first[at] == at {
                surfaces += 1;
                surfaces - 1
            } else {
                first[first[at]]
            };
        }
        first
    }

    /// Whether the surface goes all around something and faces away from that: at every edge two
    /// faces meet that go on in each other. Then no face can be seen from behind, unless somebody
    /// is inside.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        let count = self.corners.len();
        let mut ways = Vec::with_capacity(count);
        let mut six = 0.0;
        for face in self.faces() {
            for (i, a) in face.iter().enumerate() {
                ways.push([*a, face[(i + 1) % face.len()]]);
            }
            let at = |i: usize| self.points[face[i] as usize].map(f64::from);
            for i in 2..face.len() {
                six += dot(at(0), cross(at(i - 1), at(i)));
            }
        }
        let ends = |at: usize| {
            let [a, b] = ways[at];
            [a.min(b), a.max(b)]
        };
        let order = in_order(self.points.len(), count, ends);
        let mut edges = order.chunk_by(|a, b| ends(*a) == ends(*b));
        let go_on = |edge: &[usize]| matches!(edge, [a, b] if ways[*a] != ways[*b]);
        six > 0.0 && edges.all(go_on)
    }

    /// The triangles that are drawn, laid flat in the way with the number `uv`. Corners of one
    /// point that look the same are one, and everything is in the order in which it comes first.
    /// Only for what is fine for [`Model::check`].
    #[must_use]
    pub fn draw(&self, uv: usize) -> Drawn {
        const NONE: u32 = u32::MAX;
        let (normals, uvs) = (self.corner_normals(), self.uvs.get(uv));
        let mut to = Drawn::default();
        // The point that was drawn last for each of the model, and for each of those the one
        // before it.
        let (mut last, mut before) = (vec![NONE; self.points.len()], Vec::new());
        let (mut corners, mut begin) = (Vec::new(), 0);
        for (number, face) in self.faces().enumerate() {
            corners.clear();
            for (i, point) in face.iter().enumerate() {
                let normal = normals[begin + i];
                let uv = uvs.map_or([0.0; 2], |uvs| uvs.at[begin + i]);
                let (last, mesh) = (&mut last[*point as usize], &mut to.mesh);
                let mut drawn = *last;
                while drawn != NONE
                    && (mesh.normals[drawn as usize].map(f32::to_bits) != normal.map(f32::to_bits)
                        || mesh.uvs[drawn as usize].map(f32::to_bits) != uv.map(f32::to_bits))
                {
                    drawn = before[drawn as usize];
                }
                if drawn == NONE {
                    drawn = mesh.points.len() as u32;
                    before.push(*last);
                    *last = drawn;
                    mesh.points.push(self.points[*point as usize]);
                    mesh.normals.push(normal);
                    mesh.uvs.push(uv);
                    to.points.push(*point);
                }
                corners.push(drawn);
            }
            for three in split(&self.points, face) {
                to.mesh.triangles.push(three.map(|i| corners[i as usize]));
                to.faces.push(number as u32);
                to.corners.push(three);
            }
            begin += face.len();
        }
        to.mesh.closed = self.is_closed();
        to
    }

    /// How far all of the points reach. `None` without any.
    #[must_use]
    pub fn bounds(&self) -> Option<Bounds> {
        self.points.iter().fold(None, |bounds, p| wider(bounds, *p))
    }

    /// How far each of the parts reaches, as they are in [`Model::parts`]. `None` without a face.
    #[must_use]
    pub fn part_bounds(&self) -> Vec<Option<Bounds>> {
        let mut all = vec![None; self.parts.len()];
        for (face, part) in self.faces().zip(&self.part) {
            let Some(bounds) = (*part as usize).checked_sub(1).map(|at| &mut all[at]) else {
                continue;
            };
            for point in face {
                *bounds = wider(*bounds, self.points[*point as usize]);
            }
        }
        all
    }
}

fn wider(bounds: Option<Bounds>, p: [f32; 3]) -> Option<Bounds> {
    let [least, most] = bounds.unwrap_or([p; 2]);
    let axes = [0, 1, 2];
    Some([
        axes.map(|i| least[i].min(p[i])),
        axes.map(|i| most[i].max(p[i])),
    ])
}
