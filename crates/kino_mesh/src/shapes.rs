use std::f64::consts::PI;

use kino_math::{atan2, cos, sin, sqrt, tan, unit};

use crate::model::{Edge, HARD, Model, SEAM, Uv};

/// The corners of a face that takes a whole picture, from its top left on.
const WHOLE: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

/// The shapes that are only numbers. All are around the origin, with their front at +z, and
/// empty when something of what makes their size is not above zero. Except for the box, the ball
/// and the plane, one metre of the surface is 1 on the picture.
impl Model {
    /// A box: width, height and depth. Every side takes a whole picture.
    #[must_use]
    pub fn block(size: [f32; 3]) -> Self {
        if !size.iter().all(|x| usable((*x).into())) {
            return Self::default();
        }
        // The number of a point says on which side it is: 1 for right, 2 for up, 4 for front.
        let half = |on: bool, size: f32| if on { size / 2.0 } else { -size / 2.0 };
        let points = (0..8).map(|at| [0, 1, 2].map(|i| half(at >> i & 1 == 1, size[i])));
        let mut corners = Vec::new();
        for [normal, right, up] in SIDES {
            corners.extend(WHOLE.map(|[u, v]| {
                let (x, y) = (2.0 * f64::from(u) - 1.0, 1.0 - 2.0 * f64::from(v));
                let on = |i: usize| normal[i] + right[i] * x + up[i] * y > 0.0;
                u32::from(on(0)) | u32::from(on(1)) << 1 | u32::from(on(2)) << 2
            }));
        }
        let edges = (0..8).flat_map(|at| [1, 2, 4].map(|other| [at, at | other]));
        let edges = edges.filter(|[a, b]| a != b);
        Self {
            points: points.collect(),
            sizes: vec![4; 6],
            corners,
            edges: edges.map(|ends| edge(ends, HARD | SEAM)).collect(),
            uvs: flat(WHOLE.repeat(6)),
            ..Self::default()
        }
    }

    /// A box whose edges and corners are round, with this radius and so many pieces for half of
    /// a corner (1 to 64). More than half of its shortest side is as much as that. Every side
    /// takes a whole picture, up to the middle of the round parts.
    #[must_use]
    pub fn rounded(size: [f64; 3], round: f64, steps: u32) -> Self {
        let round = size.iter().fold(round, |round, x| round.min(x / 2.0));
        if !usable(round) || !size.into_iter().all(usable) {
            return Self::block(size.map(|x| x as f32));
        }
        let steps = steps.clamp(1, 64);
        // The lines that cross a side: where the box inside of it ends there, how far outwards
        // the surface looks, and where that is on the picture.
        let lines = size.map(|size| {
            let inner = size / 2.0 - round;
            let one = |n: u32| {
                let part = f64::from(n) / f64::from(steps);
                // Exactly the same from both sides that meet there.
                let out = if n == steps {
                    1.0
                } else {
                    tan(PI / 4.0 * part)
                };
                (inner, out, (inner + round * part) / size)
            };
            let left = (0..=steps).rev().map(one).map(|(a, b, c)| (-a, -b, -c));
            // Without anything flat in between, both lines in the middle are the same.
            let right = u32::from(inner <= 0.0)..=steps;
            left.chain(right.map(one)).collect::<Vec<_>>()
        });
        let last = [0, 1, 2].map(|i| lines[i].len() as u32 - 1);
        let mut to = Maker::default();
        for z in 0..=last[2] {
            for y in 0..=last[1] {
                for x in 0..=last[0] {
                    let at = [x, y, z];
                    if [0, 1, 2].iter().any(|i| at[*i] == 0 || at[*i] == last[*i]) {
                        let out = toward(&lines, at).map(|x| x * round);
                        to.point([0, 1, 2].map(|i| lines[i][at[i] as usize].0 + out[i]));
                    }
                }
            }
        }
        // Whole layers at both ends, and only what is around the others.
        let number = |[x, y, z]: [u32; 3]| {
            let (wide, high) = (last[0] + 1, last[1] + 1);
            if z == 0 {
                return y * wide + x;
            }
            let before = wide * high + (z - 1) * 2 * (last[0] + last[1]);
            before
                + match y {
                    _ if z == last[2] => y * wide + x,
                    0 => x,
                    _ if y == last[1] => wide + 2 * (y - 1) + x,
                    _ => wide + 2 * (y - 1) + u32::from(x > 0),
                }
        };
        for [normal, right, up] in SIDES {
            let axis = |way: [f64; 3]| (0..3).position(|i| way[i] != 0.0).unwrap_or_default();
            let (n, u, v) = (axis(normal), axis(right), axis(up));
            let step = |way: f64, at: u32, last: u32| if way > 0.0 { at } else { last - at };
            for down in 0..last[v] {
                for along in 0..last[u] {
                    to.face(WHOLE.map(|[a, b]| {
                        let mut at = [0; 3];
                        at[n] = step(normal[n], last[n], last[n]);
                        at[u] = step(right[u], along + a as u32, last[u]);
                        at[v] = step(-up[v], down + b as u32, last[v]);
                        let [x, y] = [(u, right), (v, up)]
                            .map(|(i, way)| lines[i][at[i] as usize].2 * way[i]);
                        (number(at), toward(&lines, at), [0.5 + x, 0.5 - y])
                    }));
                }
            }
        }
        to.done()
    }

    /// A flat piece that lies there and faces up: from left to right and from back to front. It
    /// takes a whole picture.
    #[must_use]
    pub fn plane(size: [f32; 2]) -> Self {
        if !size.iter().all(|x| usable((*x).into())) {
            return Self::default();
        }
        let [x, z] = size.map(|x| x / 2.0);
        Self {
            points: vec![[-x, 0.0, -z], [-x, 0.0, z], [x, 0.0, z], [x, 0.0, -z]],
            sizes: vec![4],
            corners: vec![0, 1, 2, 3],
            uvs: flat(WHOLE.to_vec()),
            ..Self::default()
        }
    }

    /// A ball, made of `around` pieces around (3 to 1024) and `up` from bottom to top (2 to
    /// 1024). It takes a whole picture, with the middle of that at the front.
    #[must_use]
    pub fn ball(radius: f32, around: u32, up: u32) -> Self {
        let (around, up) = (around.clamp(3, 1024), up.clamp(2, 1024));
        let rows = (0..=up).map(|row| Ring {
            row,
            lift: 0.0,
            down: f64::from(row) / f64::from(up),
        });
        let rows: Vec<_> = rows.collect();
        round(radius.into(), &rows, around, 1.0)
    }

    /// A cylinder that stands upright, with one face at the top and one at the bottom, and
    /// `around` pieces around (3 to 1024).
    #[must_use]
    pub fn cylinder(radius: f64, height: f64, around: u32) -> Self {
        if !usable(radius) || !usable(height) {
            return Self::default();
        }
        let around = around.clamp(3, 1024);
        let (mut to, wide) = (Maker::default(), piece(radius, around));
        for y in [height / 2.0, -height / 2.0] {
            to.ring(radius, y, around);
        }
        for column in 0..around {
            to.face(PIECE.map(|(row, aside)| {
                let at = column + aside;
                let uv = [f64::from(at) * wide, f64::from(row) * height];
                (row * around + at % around, side(at, around), uv)
            }));
        }
        to.lid(0, around, 1.0);
        to.lid(around, around, -1.0);
        to.edge([0, around], SEAM);
        to.done()
    }

    /// A cone that stands upright, with one face at the bottom and `around` pieces around (3 to
    /// 1024). The normals at its tip are very short, because it looks nowhere: what is in between
    /// is then as at the bottom right below, which is what a cone is like.
    #[must_use]
    pub fn cone(radius: f64, height: f64, around: u32) -> Self {
        if !usable(radius) || !usable(height) {
            return Self::default();
        }
        let around = around.clamp(3, 1024);
        let (mut to, half) = (Maker::default(), piece(radius, around) / 2.0);
        to.ring(radius, -height / 2.0, around);
        to.point([0.0, height / 2.0, 0.0]);
        // Laid flat it is a part of a circle, whose middle is the tip.
        let long = sqrt(radius * radius + height * height);
        let angle = 2.0 * atan2(half, sqrt(long * long - half * half));
        let normal = |at: u32| {
            let [x, _, z] = turned(at.into(), around);
            let normal = [x * height, radius, z * height];
            unit(normal).unwrap_or([0.0, 1.0, 0.0])
        };
        for column in 0..around {
            let foot = |at: u32| {
                let turn = angle * (f64::from(at) - f64::from(around) / 2.0);
                let uv = [long * sin(turn), long * cos(turn)];
                (at % around, normal(at), uv)
            };
            let tip = (around, [0.0, TIP, 0.0], [0.0; 2]);
            to.face([tip, foot(column), foot(column + 1)]);
        }
        to.lid(0, around, -1.0);
        to.edge([0, around], SEAM);
        to.done()
    }

    /// A cylinder that stands upright between two halves of a ball: `length` is only what is
    /// straight, and can be zero. `around` pieces around (3 to 1024), and `up` for each half (1
    /// to 512).
    #[must_use]
    pub fn capsule(radius: f64, length: f64, around: u32, up: u32) -> Self {
        let (around, up) = (around.clamp(3, 1024), up.clamp(1, 512));
        let length = if usable(length) { length } else { 0.0 };
        let arc = 2.0 * radius * sin(PI / 4.0 / f64::from(up));
        let ring = |row: u32, end: f64| Ring {
            row,
            lift: -end * length / 2.0,
            down: f64::from(row) * arc + (end + 1.0) / 2.0 * length,
        };
        let above = (0..=up).map(|row| ring(row, -1.0));
        // Without anything straight in between, both rings in the middle are the same.
        let below = (up + u32::from(length == 0.0)..=2 * up).map(|row| ring(row, 1.0));
        let rows: Vec<_> = above.chain(below).collect();
        let wide = piece(radius, around) * f64::from(around);
        round(radius, &rows, around, wide)
    }

    /// Stairs that go up from the front to the back: width, height and depth of all of it, and
    /// how many there are (1 to 1024).
    #[must_use]
    pub fn stairs(size: [f64; 3], steps: u32) -> Self {
        let steps = steps.clamp(1, 1024);
        let part = |n: u32| f64::from(n) / f64::from(steps);
        let step = |n: u32| [[part(n), part(n + 1)], [part(n + 1), part(n + 1)]];
        let outline = [[0.0; 2]].into_iter().chain((0..steps).flat_map(step));
        pulled(size, outline.chain([[1.0, 0.0]]).collect())
    }

    /// A ramp that goes up from the front to the back: width, height and depth.
    #[must_use]
    pub fn ramp(size: [f64; 3]) -> Self {
        pulled(size, vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0]])
    }

    /// The same, with its lowest point at the height of the origin.
    #[must_use]
    pub fn on_floor(mut self) -> Self {
        let low = self.bounds().map_or(0.0, |[least, _]| f64::from(least[1]));
        for point in &mut self.points {
            point[1] = (f64::from(point[1]) - low) as f32;
        }
        self
    }
}

/// Where each side of a box looks, what is right on it, and what is up.
const SIDES: [[[f64; 3]; 3]; 6] = {
    const X: [f64; 3] = [1.0, 0.0, 0.0];
    const Y: [f64; 3] = [0.0, 1.0, 0.0];
    const Z: [f64; 3] = [0.0, 0.0, 1.0];
    const LEFT: [f64; 3] = [-1.0, 0.0, 0.0];
    const DOWN: [f64; 3] = [0.0, -1.0, 0.0];
    const BACK: [f64; 3] = [0.0, 0.0, -1.0];
    [
        [X, BACK, Y],
        [LEFT, Z, Y],
        [Y, X, BACK],
        [DOWN, X, Z],
        [Z, X, Y],
        [BACK, LEFT, Y],
    ]
};

/// How long the normal at the tip of a cone is. Without one nobody could say where it looks when a
/// point of a picture is right on it.
const TIP: f64 = 1e-6;

/// The corners of a piece of something round, by how many rings it is down and how many pieces
/// around.
const PIECE: [(u32, u32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];

/// A shape that is being made.
#[derive(Default)]
struct Maker {
    model: Model,
    uv: Vec<[f32; 2]>,
}

impl Maker {
    fn point(&mut self, p: [f64; 3]) {
        self.model.points.push(p.map(|x| x as f32));
    }

    /// So many points around the axis that goes up.
    fn ring(&mut self, radius: f64, y: f64, around: u32) {
        for column in 0..around {
            let [x, _, z] = side(column, around);
            self.point([x * radius, y, z * radius]);
        }
    }

    /// Each corner is a point, which way the surface looks there, and where that is on a picture.
    fn face<const N: usize>(&mut self, corners: [(u32, [f64; 3], [f64; 2]); N]) {
        self.model.sizes.push(N as u32);
        for corner in corners {
            self.corner(corner);
        }
    }

    fn corner(&mut self, (point, normal, uv): (u32, [f64; 3], [f64; 2])) {
        self.model.corners.push(point);
        self.model.normals.push(normal.map(|x| x as f32));
        self.uv.push(uv.map(|x| x as f32));
    }

    /// One flat face for the ring that begins with this point. It looks up or down.
    fn lid(&mut self, first: u32, around: u32, up: f64) {
        self.model.sizes.push(around);
        for n in 0..around {
            let at = if up > 0.0 { n } else { around - 1 - n };
            let [x, _, z] = self.model.points[(first + at) as usize].map(f64::from);
            self.corner((first + at, [0.0, up, 0.0], [x, z * up]));
            self.edge([first + n, first + (n + 1) % around], HARD | SEAM);
        }
    }

    fn edge(&mut self, ends: [u32; 2], mark: u8) {
        self.model.edges.push(edge(ends, mark));
    }

    fn done(self) -> Model {
        let mut model = self.model;
        model.uvs = flat(self.uv);
        model
    }
}

fn edge([a, b]: [u32; 2], mark: u8) -> Edge {
    Edge {
        points: [a.min(b), a.max(b)],
        mark,
        ..Edge::default()
    }
}

/// So many points around something that is round. `row` of the last one is the lowest of a ball,
/// `lift` is how much higher it is than on a ball, and `down` how far down on the picture.
struct Ring {
    row: u32,
    lift: f64,
    down: f64,
}

/// What is round in all directions, from its highest point to its lowest. `wide` is once around
/// on the picture.
fn round(radius: f64, rows: &[Ring], around: u32, wide: f64) -> Model {
    if !usable(radius) {
        return Model::default();
    }
    let up = rows.last().map_or(1, |last| last.row);
    let toward = |row: u32, column: u32| {
        // Exactly zero at both ends, so that all points there are one.
        let down = PI * f64::from(row) / f64::from(up);
        let out = if row.is_multiple_of(up) {
            0.0
        } else {
            sin(down)
        };
        let [x, _, z] = side(column, around);
        [out * x, cos(down), out * z]
    };
    let end = rows.len() - 1;
    let number = |at: usize, column: u32| match at {
        0 => 0,
        _ if at == end => 1 + (end as u32 - 1) * around,
        _ => 1 + (at as u32 - 1) * around + column % around,
    };
    let mut to = Maker::default();
    for (at, ring) in rows.iter().enumerate() {
        let count = if at == 0 || at == end { 1 } else { around };
        for column in 0..count {
            let [x, y, z] = toward(ring.row, column).map(|x| x * radius);
            to.point([x, y + ring.lift, z]);
        }
        if at > 0 {
            to.edge([number(at - 1, 0), number(at, 0)], SEAM);
        }
    }
    for at in 0..end {
        for column in 0..around {
            let corner = |(down, aside): (u32, u32)| {
                let (at, column) = (at + down as usize, column + aside);
                let uv = [f64::from(column) * wide / f64::from(around), rows[at].down];
                (number(at, column), toward(rows[at].row, column), uv)
            };
            match PIECE.map(corner) {
                [a, b, c, _] if at == 0 => to.face([a, b, c]),
                [a, _, c, d] if at + 1 == end => to.face([a, c, d]),
                all => to.face(all),
            }
        }
    }
    to.done()
}

/// Something with the same outline all the way from its left to its right. The outline begins at
/// the bottom of the front and ends at that of the back: how far back and how far up, both from
/// 0 to 1.
fn pulled([wide, high, deep]: [f64; 3], outline: Vec<[f64; 2]>) -> Model {
    if ![wide, high, deep].into_iter().all(usable) {
        return Model::default();
    }
    let count = outline.len() as u32;
    let mut model = Model::default();
    let half = wide / 2.0;
    let at = outline.iter().map(|[back, up]| (0.5 - back, up - 0.5));
    let at: Vec<_> = at.map(|(z, y)| [y * high, z * deep]).collect();
    for x in [-half, half] {
        let side = at.iter().map(|[y, z]| [x, *y, *z].map(|x| x as f32));
        model.points.extend(side);
    }
    let (mut uv, mut far) = (Vec::new(), 0.0);
    for from in 0..count {
        let to = (from + 1) % count;
        let [a, b] = [from, to].map(|n| at[n as usize]);
        let next = far + sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        // Pictures on the back stand upright too.
        let turned = if b[0] < a[0] { -1.0 } else { 1.0 };
        model.sizes.push(4);
        for (point, x, far) in [
            (to, -half, next),
            (from, -half, far),
            (count + from, half, far),
            (count + to, half, next),
        ] {
            model.corners.push(point);
            uv.push([x * turned, -far * turned]);
        }
        let is_cut = from == 0 || from + 2 >= count;
        let mark = if is_cut { HARD | SEAM } else { HARD };
        model.edges.push(edge([from, count + from], mark));
        for side in [0, count] {
            let ends = [side + from, side + to];
            model.edges.push(edge(ends, HARD | SEAM));
        }
        far = next;
    }
    for (first, way) in [(0, 1.0), (count, -1.0)] {
        model.sizes.push(count);
        for n in 0..count {
            let n = if way > 0.0 { n } else { count - 1 - n };
            let [y, z] = at[n as usize];
            model.corners.push(first + n);
            uv.push([z * way, -y]);
        }
    }
    model.uvs = flat(uv.into_iter().map(|at| at.map(|x| x as f32)).collect());
    model
}

/// Which way the surface of a box with round corners looks where these lines meet.
fn toward(lines: &[Vec<(f64, f64, f64)>; 3], at: [u32; 3]) -> [f64; 3] {
    let way = [0, 1, 2].map(|i| lines[i][at[i] as usize].1);
    // On a side, its own line is the last one, which looks outwards as far as any.
    unit(way).unwrap_or_default()
}

/// So many of `around` pieces away from the back, over the left.
fn turned(pieces: f64, around: u32) -> [f64; 3] {
    let turn = 2.0 * PI * pieces / f64::from(around);
    [-sin(turn), 0.0, -cos(turn)]
}

/// Where a piece begins. The last one ends where the first begins.
fn side(column: u32, around: u32) -> [f64; 3] {
    turned((column % around).into(), around)
}

/// How wide a piece is, straight from its beginning to its end.
fn piece(radius: f64, around: u32) -> f64 {
    2.0 * radius * sin(PI / f64::from(around))
}

fn flat(at: Vec<[f32; 2]>) -> Vec<Uv> {
    let name = "uv".into();
    vec![Uv { name, at }]
}

fn usable(size: f64) -> bool {
    size.is_finite() && size > 0.0
}
