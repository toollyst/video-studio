use std::cmp::Ordering;

use kino_math::unit;

/// Which way a face looks, with a length of twice its area. Nothing when it has no inside.
pub(crate) fn across(points: &[[f32; 3]], face: &[u32]) -> [f64; 3] {
    let wide = |at: u32| points[at as usize].map(f64::from);
    let first = face.first().map_or([0.0; 3], |at| wide(*at));
    // Seen from its first corner, so that it is as exact far away from the middle of everything.
    let seen = |at: u32| kino_math::subtract(wide(at), first);
    let mut sum = [0.0; 3];
    for (i, at) in face.iter().enumerate() {
        let (a, b) = (seen(*at), seen(face[(i + 1) % face.len()]));
        sum = kino_math::add(sum, kino_math::cross(a, b));
    }
    sum
}

pub(crate) fn facing(points: &[[f32; 3]], face: &[u32]) -> Option<[f64; 3]> {
    unit(across(points, face))
}

/// Splits a face into triangles, always two fewer than it has corners, which are counted from 0
/// here. It can have dents, but no holes. One that crosses itself is split in some way too.
///
/// Where it is split depends on where the points are. So what moves is split once, as it is at
/// rest: otherwise it would flicker.
#[must_use]
pub fn split(points: &[[f32; 3]], face: &[u32]) -> Vec<[u32; 3]> {
    if face.len() < 4 {
        return if face.len() == 3 {
            vec![[0, 1, 2]]
        } else {
            Vec::new()
        };
    }
    // Seen from its front along the axis that it faces the most, no number has to be rounded.
    let across = across(points, face);
    let size = across.map(f64::abs);
    let (u, v, front) = if size[0] >= size[1] && size[0] >= size[2] {
        (1, 2, across[0])
    } else if size[1] >= size[2] {
        (2, 0, across[1])
    } else {
        (0, 1, across[2])
    };
    let (u, v) = if front < 0.0 { (v, u) } else { (u, v) };
    let flat = face.iter().map(|at| {
        let p = points[*at as usize];
        [p[u], p[v]]
    });
    let flat: Vec<[f32; 2]> = flat.collect();
    if let [a, b, c, d] = flat[..] {
        let turns = |one, two| [one, two].contains(&Ordering::Less);
        let other = turns(side(a, b, c), side(a, c, d)) && !turns(side(a, b, d), side(b, c, d));
        return match other {
            true => vec![[0, 1, 3], [1, 2, 3]],
            false => vec![[0, 1, 2], [0, 2, 3]],
        };
    }
    Ears::new(&flat).cut()
}

/// On which side of the way from `a` to `b` is `c`: `Greater` is left. It is never wrong,
/// because nothing in it is rounded: each product of two `f32` is exact, and so is every sum
/// together with what was lost in it.
pub(crate) fn side(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Ordering {
    let times = |x: f32, y: f32| f64::from(x) * f64::from(y);
    let products = [
        times(a[0], b[1]),
        -times(a[1], b[0]),
        times(b[0], c[1]),
        -times(b[1], c[0]),
        times(c[0], a[1]),
        -times(c[1], a[0]),
    ];
    // Together these are the sum so far, each too small to be seen in the next one.
    let mut parts = [0.0_f64; 6];
    for (count, product) in products.into_iter().enumerate() {
        let mut sum = product;
        for part in &mut parts[..count] {
            let both = sum + *part;
            let of_part = both - sum;
            *part = (sum - (both - of_part)) + (*part - of_part);
            sum = both;
        }
        parts[count] = sum;
    }
    let largest = parts.iter().rev().find(|part| **part != 0.0);
    largest
        .and_then(|part| part.partial_cmp(&0.0))
        .unwrap_or(Ordering::Equal)
}

/// What is left of a face while one corner after another is cut off.
struct Ears<'a> {
    flat: &'a [[f32; 2]],
    /// The corners before and after each one.
    before: Vec<usize>,
    after: Vec<usize>,
    /// Which way the edge turns there: `Greater` is outward, and `None` is a corner that is gone.
    turns: Vec<Option<Ordering>>,
    /// Those that do not turn outward, and some others. Only they can be in the way.
    dents: Vec<usize>,
}

impl<'a> Ears<'a> {
    fn new(flat: &'a [[f32; 2]]) -> Self {
        let count = flat.len();
        let mut all = Self {
            flat,
            before: (0..count).map(|at| (at + count - 1) % count).collect(),
            after: (0..count).map(|at| (at + 1) % count).collect(),
            turns: vec![Some(Ordering::Greater); count],
            dents: Vec::new(),
        };
        (0..count).for_each(|at| all.look(at));
        all
    }

    fn cut(mut self) -> Vec<[u32; 3]> {
        let mut triangles = Vec::with_capacity(self.flat.len() - 2);
        let mut at = 0;
        for left in (3..=self.flat.len()).rev() {
            let around = std::iter::successors(Some(at), |at| Some(self.after[*at])).take(left);
            let found = around.clone().find(|at| self.is_ear(*at));
            // Without any, the face crosses itself or some corners are in one place or line.
            // What has no area can go without harm.
            let first = |wanted| around.clone().find(|at| self.turns[*at] == Some(wanted));
            let ear = found.or_else(|| first(Ordering::Equal));
            let ear = ear.or_else(|| first(Ordering::Greater)).unwrap_or(at);
            let (before, after) = (self.before[ear], self.after[ear]);
            triangles.push([before, ear, after].map(|at| at as u32));
            (self.after[before], self.before[after]) = (after, before);
            self.turns[ear] = None;
            self.look(before);
            self.look(after);
            at = after;
        }
        triangles
    }

    fn corners(&self, at: usize) -> [[f32; 2]; 3] {
        [self.before[at], at, self.after[at]].map(|at| self.flat[at])
    }

    fn look(&mut self, at: usize) {
        let [a, b, c] = self.corners(at);
        let (was, is) = (self.turns[at], side(a, b, c));
        self.turns[at] = Some(is);
        if was == Some(Ordering::Greater) && is != Ordering::Greater {
            self.dents.push(at);
        }
    }

    /// Whether this corner can be cut off: nothing else is in it, or on the line of the cut.
    fn is_ear(&self, at: usize) -> bool {
        if self.turns[at] != Some(Ordering::Greater) {
            return false;
        }
        let corners @ [a, b, c] = self.corners(at);
        let ends = [self.before[at], self.after[at]];
        let least = [0, 1].map(|i| a[i].min(b[i]).min(c[i]));
        let most = [0, 1].map(|i| a[i].max(b[i]).max(c[i]));
        !self.dents.iter().any(|dent| {
            let p = self.flat[*dent];
            let near = [0, 1].map(|i| least[i] <= p[i] && p[i] <= most[i]);
            near == [true; 2]
                && !ends.contains(dent)
                && !matches!(self.turns[*dent], None | Some(Ordering::Greater))
                && (0..3).all(|i| side(corners[i], corners[(i + 1) % 3], p) != Ordering::Less)
        })
    }
}
