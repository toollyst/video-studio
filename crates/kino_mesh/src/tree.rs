//! Finds what a ray meets without looking at everything.

use kino_math::{cross, dot, subtract};

use crate::draw::{Bounds, Drawn};

/// So many are looked at one after another.
const LEAF: usize = 4;
/// Into so many slices a box is cut to find out where it is divided best.
const SLICES: usize = 16;
/// Below this it is divided into two halves, however they lie. So no way down gets long.
const DEEP: usize = 40;
/// Longer than any way down: it takes no more than 32 halves until one of 2³² is left.
const WAY: usize = DEEP + 34;

/// Boxes in boxes. It knows nothing but the box around each of some things.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    nodes: Vec<Node>,
    /// The numbers of the things. Those of a leaf stand beside each other.
    order: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    bounds: Bounds,
    /// The first of its two nodes, or of its things in the order.
    first: u32,
    /// How many things a leaf has, and 0 for one with two nodes.
    count: u32,
}

const NOTHING: Bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

fn around(a: Bounds, b: Bounds) -> Bounds {
    let axes = [0, 1, 2];
    [
        axes.map(|i| a[0][i].min(b[0][i])),
        axes.map(|i| a[1][i].max(b[1][i])),
    ]
}

/// Half the surface: how likely a ray comes through.
fn surface([least, most]: Bounds) -> f32 {
    let [x, y, z] = [0, 1, 2].map(|i| (most[i] - least[i]).max(0.0));
    x * y + y * z + z * x
}

/// Twice the middle, because only the order counts.
fn middle([least, most]: Bounds) -> [f32; 3] {
    [0, 1, 2].map(|i| least[i] + most[i])
}

/// Everything on one side of something flat: a point `p` with `p · way + far` of 0 or more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    /// Into which side that is.
    pub way: [f64; 3],
    /// How far inside the origin is, in lengths of `way`.
    pub far: f64,
}

impl Side {
    /// How far inside a point is. Below 0 it is outside.
    #[must_use]
    pub fn of(&self, p: [f64; 3]) -> f64 {
        dot(self.way, p) + self.far
    }

    /// The same for the point of a box that is furthest inside.
    fn most(&self, [least, most]: Bounds) -> f64 {
        let axis = |i: usize| {
            let [a, b] = [least[i], most[i]].map(|x| f64::from(x) * self.way[i]);
            a.max(b)
        };
        axis(0) + axis(1) + axis(2) + self.far
    }
}

impl Tree {
    /// A tree for things that are in these boxes, each with its place in the list as its number.
    #[must_use]
    pub fn new(boxes: &[Bounds]) -> Self {
        let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
        let mut nodes = Vec::new();
        if boxes.is_empty() {
            return Self { nodes, order };
        }
        let leaf = |first, count| Node {
            bounds: NOTHING,
            first,
            count,
        };
        nodes.push(leaf(0, order.len() as u32));
        let mut open = vec![(0, 0)];
        while let Some((at, deep)) = open.pop() {
            let Node { first, count, .. } = nodes[at];
            let its = &mut order[first as usize..][..count as usize];
            let all = its.iter().map(|one| boxes[*one as usize]);
            nodes[at].bounds = all.fold(NOTHING, around);
            if its.len() <= LEAF {
                continue;
            }
            let left = if deep < DEEP {
                divide(boxes, its)
            } else {
                None
            };
            let left = left.unwrap_or(its.len() / 2) as u32;
            let to = nodes.len();
            nodes.extend([leaf(first, left), leaf(first + left, count - left)]);
            (nodes[at].first, nodes[at].count) = (to as u32, 0);
            open.extend([(to, deep + 1), (to + 1, deep + 1)]);
        }
        // A ray that is calculated a bit beside a box still finds what is at its side.
        let [least, most] = nodes[0].bounds;
        let largest = |far: f32, x: &f32| far.max(x.abs());
        let bit = least.iter().chain(&most).fold(0.0, largest) * 2e-7;
        for Node { bounds, .. } in &mut nodes {
            bounds[0].iter_mut().for_each(|x| *x -= bit);
            bounds[1].iter_mut().for_each(|x| *x += bit);
        }
        Self { nodes, order }
    }

    /// Gives `look` the number of everything whose box the ray comes through, as a rule the
    /// nearest first, and until when it counts. `look` gives from when on it is not interested
    /// any more. All of that is in lengths of `way`.
    pub fn along(
        &self,
        from: [f64; 3],
        way: [f64; 3],
        mut far: f64,
        mut look: impl FnMut(u32, f64) -> f64,
    ) {
        let over = way.map(|x| 1.0 / if x.abs() < 1e-300 { 1e-300 } else { x });
        let enters = |node: &Node, far: f64| {
            let (mut first, mut last) = (0.0_f64, far);
            for i in 0..3 {
                let [a, b] = [0, 1].map(|n| (f64::from(node.bounds[n][i]) - from[i]) * over[i]);
                (first, last) = (first.max(a.min(b)), last.min(a.max(b)));
            }
            (first <= last * (1.0 + 1e-12)).then_some(first)
        };
        let mut open = [(0, 0.0); WAY];
        let mut count = usize::from(!self.nodes.is_empty());
        while count > 0 {
            count -= 1;
            let (at, begins) = open[count];
            if begins > far {
                continue;
            }
            let node = &self.nodes[at as usize];
            if node.count > 0 {
                for one in &self.order[node.first as usize..][..node.count as usize] {
                    far = look(*one, far);
                }
                continue;
            }
            let two = [node.first, node.first + 1];
            let [a, b] = two.map(|at| enters(&self.nodes[at as usize], far).map(|is| (at, is)));
            let is_later = matches!((a, b), (Some((_, a)), Some((_, b))) if a < b);
            for one in if is_later { [b, a] } else { [a, b] }.into_iter().flatten() {
                open[count] = one;
                count += 1;
            }
        }
    }

    /// Gives `look` the number of everything whose box can reach into what is on all of these
    /// sides, until it says `true`. Gives whether it did.
    pub fn within(&self, sides: &[Side], mut look: impl FnMut(u32) -> bool) -> bool {
        let mut open = Vec::from_iter((!self.nodes.is_empty()).then_some(0));
        while let Some(at) = open.pop() {
            let node: &Node = &self.nodes[at as usize];
            if sides.iter().any(|side| side.most(node.bounds) < 0.0) {
                continue;
            }
            if node.count == 0 {
                open.extend([node.first, node.first + 1]);
                continue;
            }
            let its = &self.order[node.first as usize..][..node.count as usize];
            if its.iter().any(|one| look(*one)) {
                return true;
            }
        }
        false
    }
}

/// Puts those first that come into the first of two boxes, and gives how many these are. `None`
/// when all have the same middle.
fn divide(boxes: &[Bounds], its: &mut [u32]) -> Option<usize> {
    let middles = its.iter().map(|one| middle(boxes[*one as usize]));
    let [least, most] = middles.fold(NOTHING, |all, p| around(all, [p; 2]));
    let slice = |axis: usize, middle: [f32; 3]| {
        let part = (middle[axis] - least[axis]) / (most[axis] - least[axis]);
        ((part * SLICES as f32) as usize).min(SLICES - 1)
    };
    // Every box is only fetched once for all three.
    let mut slices = [[(NOTHING, 0); SLICES]; 3];
    for one in &*its {
        let its = boxes[*one as usize];
        let middle = middle(its);
        for (axis, slices) in slices.iter_mut().enumerate() {
            let (bounds, count) = &mut slices[slice(axis, middle)];
            *bounds = around(*bounds, its);
            *count += 1;
        }
    }
    let mut best: Option<(f32, usize, usize)> = None;
    for axis in 0..3 {
        // Where one of them is no number they are not wide either.
        let is_wide = most[axis] > least[axis];
        if !is_wide {
            continue;
        }
        let slices = &slices[axis];
        // What it costs to look at all from each slice on, and then at all before it.
        let (mut after, mut all) = ([0.0; SLICES], (NOTHING, 0));
        for at in (1..SLICES).rev() {
            all = (around(all.0, slices[at].0), all.1 + slices[at].1);
            after[at] = surface(all.0) * all.1 as f32;
        }
        all = (NOTHING, 0);
        for at in 1..SLICES {
            all = (around(all.0, slices[at - 1].0), all.1 + slices[at - 1].1);
            let cost = surface(all.0) * all.1 as f32 + after[at];
            let is_fine = all.1 > 0 && all.1 < its.len();
            if is_fine && best.is_none_or(|(least, ..)| cost < least) {
                best = Some((cost, axis, at));
            }
        }
    }
    let (_, axis, at) = best?;
    let mut left = 0;
    for i in 0..its.len() {
        if slice(axis, middle(boxes[its[i] as usize])) < at {
            its.swap(i, left);
            left += 1;
        }
    }
    Some(left)
}

/// A shape that rays can meet: the triangles that are drawn, both sides of them.
#[derive(Clone, Debug, Default)]
pub struct Solid {
    points: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    /// The face of the model for each triangle.
    faces: Vec<u32>,
    tree: Tree,
}

/// Where a ray meets a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    /// How far away, in lengths of the way it goes.
    pub far: f64,
    /// The face of the model.
    pub face: u32,
    /// Which way that looks. Its length means nothing.
    pub normal: [f64; 3],
}

impl Solid {
    /// What can be met of something that is drawn.
    #[must_use]
    pub fn new(Drawn { mesh, faces, .. }: Drawn) -> Self {
        let (points, triangles) = (mesh.points, mesh.triangles);
        let boxes = triangles.iter().map(|three| {
            let corners = three.map(|at| [points[at as usize]; 2]);
            corners.into_iter().fold(NOTHING, around)
        });
        Self {
            tree: Tree::new(&boxes.collect::<Vec<_>>()),
            points,
            triangles,
            faces,
        }
    }

    /// All of its points. One of the model can be there more than once.
    #[must_use]
    pub fn points(&self) -> &[[f32; 3]] {
        &self.points
    }

    /// Whether any of it is on all of these sides.
    #[must_use]
    pub fn is_within(&self, sides: &[Side]) -> bool {
        self.tree.within(sides, |number| {
            let three = self.triangles[number as usize];
            let mut piece: Vec<_> = three
                .map(|at| self.points[at as usize].map(f64::from))
                .into();
            // What is left of the triangle when all that is outside is cut off.
            for side in sides {
                let mut left = Vec::with_capacity(piece.len() + 1);
                let mut from = piece[piece.len() - 1];
                for to in piece {
                    let (a, b) = (side.of(from), side.of(to));
                    if (a < 0.0) != (b < 0.0) {
                        let part = a / (a - b);
                        left.push([0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part));
                    }
                    if b >= 0.0 {
                        left.push(to);
                    }
                    from = to;
                }
                if left.is_empty() {
                    return false;
                }
                piece = left;
            }
            true
        })
    }

    /// What a ray meets first between `near` and `far`, which are in lengths of `way`.
    ///
    /// No ray gets through between two triangles that have an edge or a point in common. That is
    /// how Woop, Benthin and Wald do it, "Watertight Ray/Triangle Intersection", 2013: every
    /// point is moved so that the ray goes along one axis, and then both triangles have the very
    /// same numbers at their edge.
    #[must_use]
    pub fn first(&self, from: [f64; 3], way: [f64; 3], near: f64, far: f64) -> Option<Met> {
        // The axis along which it goes most.
        let [x, y, z] = way.map(f64::abs);
        let kz = if x > y && x > z {
            0
        } else if y > z {
            1
        } else {
            2
        };
        let (kx, ky) = ((kz + 1) % 3, (kz + 2) % 3);
        let (sx, sy) = (way[kx] / way[kz], way[ky] / way[kz]);
        let moved = |at: u32| {
            let p = subtract(self.points[at as usize].map(f64::from), from);
            [p[kx] - sx * p[kz], p[ky] - sy * p[kz], p[kz]]
        };
        let mut found = None;
        self.tree.along(from, way, far, |number, until| {
            let [a, b, c] = self.triangles[number as usize].map(moved);
            let u = c[0] * b[1] - c[1] * b[0];
            let v = a[0] * c[1] - a[1] * c[0];
            let w = b[0] * a[1] - b[1] * a[0];
            if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
                return until;
            }
            let is = (u * a[2] + v * b[2] + w * c[2]) / ((u + v + w) * way[kz]);
            // It is no number for one without a surface.
            if !(is >= near && is < until) {
                return until;
            }
            found = Some((is, number));
            is
        });
        let (far, number) = found?;
        let three = self.triangles[number as usize];
        let [a, b, c] = three.map(|at| self.points[at as usize].map(f64::from));
        Some(Met {
            far,
            face: self.faces[number as usize],
            normal: cross(subtract(b, a), subtract(c, a)),
        })
    }
}

impl Met {
    /// Whether a ray that goes this way comes out of the shape there, and not into it.
    #[must_use]
    pub fn is_out(&self, way: [f64; 3]) -> bool {
        dot(self.normal, way) > 0.0
    }
}
