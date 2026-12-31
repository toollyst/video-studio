//! Lets something that is moved meet others exactly, or go in steps.

use kino_document::{PlacementId, Project, SceneId};
use kino_frame::Thing;
use kino_math::{Time, add, dot, length, subtract, unit};

use crate::kept::Kept;
use crate::order::moved_with;
use crate::scene::SceneMoment;
use crate::seen::hit::bounds_of;
use crate::way::facing::apply;

type Three = [f64; 3];

/// Where something would go, and what it may meet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SnapTo {
    /// Where the first of them would be in the world.
    pub to: Three,
    /// So many meters away from something it goes there.
    pub near: f64,
    /// It goes in steps of so many meters, counted from the middle of the world.
    pub grid: Option<f64>,
    /// Whether it meets the sides and the middles of others.
    pub things: bool,
    /// It only goes along this.
    pub along: Option<Three>,
    /// Or it only goes in a plane, whose normal this is.
    pub flat: Option<Three>,
}

/// Where it is then, and what it met.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct Snapped {
    pub p: Three,
    pub met: Vec<Met>,
}

/// In one direction a side or the middle of it is where one of another is.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct Met {
    pub on: PlacementId,
    /// Whether that is the middle of both.
    pub middle: bool,
    /// From the middle of the other one to the middle of this, both as far in that direction as
    /// what they met with.
    pub from: Three,
    pub to: Three,
}

/// The least and the most along three directions.
type Reach = [[f64; 2]; 3];
/// Three directions at right angles, and how far what is moved reaches along each.
struct Frame {
    axes: [Three; 3],
    its: Reach,
}
/// How far away it is from meeting something in a direction, and how much that counts against it.
#[derive(Clone, Copy)]
struct Near {
    off: f64,
    cost: f64,
    met: Met,
}

const WORLD: [Three; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// More directions than these are not looked at.
const FRAMES: usize = 16;
/// And no more things than these.
const OTHERS: usize = 200;
/// A shape with more points counts as the box around it.
const POINTS: usize = 10_000;

/// The directions of the sides of a thing, when they are at right angles.
fn sides(thing: &Thing) -> Option<[Three; 3]> {
    let [a, b, c] = thing.place.turn.columns().map(unit);
    let all = [a?, b?, c?];
    let lean = |i: usize, j: usize| dot(all[i], all[j]).abs() > 1e-6;
    (!lean(0, 1) && !lean(1, 2) && !lean(0, 2)).then_some(all)
}

fn is_along(a: Three, b: Three) -> bool {
    dot(a, b).abs() > 1.0 - 1e-9
}

/// Where the middle is between the least and the most.
fn middle([least, most]: [f64; 2]) -> f64 {
    (least + most) / 2.0
}

/// How far two of them are apart.
fn gap(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[1]).max(b[0] - a[1]).max(0.0)
}

impl Kept {
    /// How far a thing reaches along these directions.
    fn reaches(&mut self, is: &SceneMoment, thing: &Thing, axes: &[Three; 3]) -> Reach {
        let at = axes.map(|axis| dot(axis, thing.place.at));
        let Some(shape) = is.shape(thing.mesh) else {
            return at.map(|at| [at, at]);
        };
        let turn = thing.place.turn.columns();
        let own = sides(thing).is_some_and(|own| {
            let fits = |axis: &Three| own.iter().any(|side| is_along(*axis, *side));
            axes.iter().all(fits)
        });
        if !own {
            let solid = self.solid(thing.mesh, shape);
            if solid.points().len() <= POINTS {
                let mut all = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
                for point in solid.points() {
                    let p = add(thing.place.at, apply(&turn, point.map(f64::from)));
                    for (axis, [least, most]) in axes.iter().zip(&mut all) {
                        let far = dot(*axis, p);
                        (*least, *most) = (least.min(far), most.max(far));
                    }
                }
                return all;
            }
        }
        let middle = add(thing.place.at, apply(&turn, shape.middle()));
        axes.map(|axis| {
            let half = (0..3).map(|i| (dot(axis, turn[i]) * shape.size[i]).abs() / 2.0);
            let (at, half) = (dot(axis, middle), half.sum::<f64>());
            [at - half, at + half]
        })
    }

    /// Where `these` are when the first of them goes somewhere, all of them together with what goes
    /// along with them. Where a side or the middle of them is near to one of something else in the
    /// scene, it is exactly there. In a direction in which nothing is near it goes in steps. Only
    /// what is seen and not far away counts, the nearest first, and all is met along the sides of
    /// that.
    ///
    /// # Errors
    /// When nobody knows where it is. The text says why.
    pub fn snap(
        &mut self,
        project: &Project,
        (scene, t, is): (SceneId, Time, &SceneMoment),
        these: &[PlacementId],
        how: &SnapTo,
    ) -> Result<Snapped, String> {
        let now = match these.first() {
            Some(id) => self.whereabouts(project, *id, t)?.p,
            None => how.to,
        };
        let way = subtract(how.to, now);
        let can = |axis: Three| match (how.along, how.flat) {
            (Some(along), _) => unit(along).is_some_and(|along| is_along(axis, along)),
            (None, Some(flat)) => dot(axis, flat).abs() < 1e-6 * length(flat),
            (None, None) => true,
        };
        let (mut p, mut met, mut left) = (how.to, Vec::new(), true);
        if how.things {
            let (axes, best) = self.nearest(project, (scene, is), these, (how, way), &can);
            let best: Vec<_> = (axes.iter().zip(best))
                .filter_map(|(axis, best)| Some((*axis, best?)))
                .collect();
            for (axis, best) in &best {
                p = add(p, axis.map(|x| x * best.off));
                left &= WORLD.iter().any(|one| is_along(*one, *axis));
            }
            // What it met with moves with it in the other directions.
            for (n, (_, one)) in best.iter().enumerate() {
                let mut one = one.met;
                for (axis, other) in best
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != n)
                    .map(|is| is.1)
                {
                    one.to = add(one.to, axis.map(|x| x * other.off));
                }
                met.push(one);
            }
            if let Some(step) = how.grid.filter(|step| *step > 0.0 && left) {
                let free = |axis: Three| !best.iter().any(|(one, _)| is_along(*one, axis));
                p = in_steps(p, step, |axis| can(axis) && free(axis));
            }
        } else if let Some(step) = how.grid.filter(|step| *step > 0.0) {
            p = in_steps(p, step, can);
        }
        let p = p.map(|x| (x * 1e6).round() / 1e6 + 0.0);
        Ok(Snapped { p, met })
    }

    /// Along which directions something is nearest, and what in each of them.
    fn nearest(
        &mut self,
        project: &Project,
        (scene, is): (SceneId, &SceneMoment),
        these: &[PlacementId],
        (how, way): (&SnapTo, Three),
        can: &dyn Fn(Three) -> bool,
    ) -> ([Three; 3], [Option<Near>; 3]) {
        let mut goes = moved_with(project, scene, these);
        goes.extend(these);
        let of = |thing: &Thing| is.numbers[thing.number as usize];
        let (mut its, mut others) = (Vec::new(), Vec::new());
        for thing in is.moment.all().filter(|thing| thing.seen) {
            if goes.contains(&of(thing)) {
                its.push(thing);
            } else {
                others.push(thing);
            }
        }
        // Of the many that a scene can have only the nearest are looked at more exactly.
        let none = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        let wide = its.iter().fold(none, |[least, most], thing| {
            let [a, b] = bounds_of(thing, is.shape(thing.mesh));
            let i = [0, 1, 2];
            [
                i.map(|i| least[i].min(f64::from(a[i]) + way[i])),
                i.map(|i| most[i].max(f64::from(b[i]) + way[i])),
            ]
        });
        let wide = if its.is_empty() { [how.to; 2] } else { wide };
        // From corner to corner, because the sides of something else can lie across it.
        let far = (length(subtract(wide[1], wide[0])) * 3.0).max(how.near * 40.0);
        let mut others: Vec<_> = (others.into_iter())
            .map(|thing| {
                let [a, b] = bounds_of(thing, is.shape(thing.mesh));
                let off = [0, 1, 2]
                    .map(|i| gap([wide[0][i], wide[1][i]], [f64::from(a[i]), f64::from(b[i])]));
                (length(off), thing)
            })
            .filter(|(off, _)| *off <= far + how.near)
            .collect();
        kino_math::sort_by(&mut others, |a, b| a.0.total_cmp(&b.0));
        others.truncate(OTHERS);
        let mut frames: Vec<(Frame, [Option<Near>; 3])> = Vec::new();
        for (_, other) in others {
            let axes = sides(other).unwrap_or(WORLD);
            let same = |(frame, _): &(Frame, _)| {
                let has = |axis: &Three| frame.axes.iter().any(|one| is_along(*one, *axis));
                axes.iter().all(has)
            };
            let at = match frames.iter().position(same) {
                Some(at) => at,
                None if frames.len() == FRAMES => continue,
                None => {
                    let to = axes.map(|axis| [dot(axis, how.to); 2]);
                    let none = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
                    let all = its.iter().fold(none, |all, thing| {
                        let one = self.reaches(is, thing, &axes);
                        [0, 1, 2].map(|i| [all[i][0].min(one[i][0]), all[i][1].max(one[i][1])])
                    });
                    let went = |i: usize| all[i].map(|x| x + dot(axes[i], way));
                    let its = if its.is_empty() {
                        to
                    } else {
                        [0, 1, 2].map(went)
                    };
                    frames.push((Frame { axes, its }, [None; 3]));
                    frames.len() - 1
                }
            };
            let (Frame { axes, its }, best) = &mut frames[at];
            let there = self.reaches(is, other, axes);
            for i in 0..3 {
                if !can(axes[i]) {
                    continue;
                }
                let [j, k] = [(i + 1) % 3, (i + 2) % 3];
                let apart = gap(its[j], there[j]).hypot(gap(its[k], there[k]));
                if apart > far {
                    continue;
                }
                let ([a, b], [c, d]) = (its[i], there[i]);
                let middles = (middle(there[i]) - middle(its[i]), middle(there[i]), true);
                for (off, at, is_middle) in [
                    (c - a, c, false),
                    (d - b, d, false),
                    (d - a, d, false),
                    (c - b, c, false),
                    middles,
                ] {
                    // Of two that are as near a side is meant.
                    let cost =
                        off.abs() / how.near + apart / far + if is_middle { 0.01 } else { 0.0 };
                    if off.abs() > how.near || best[i].is_some_and(|best| best.cost <= cost) {
                        continue;
                    }
                    let point = |reach: &Reach| {
                        let far = |n: usize| if n == i { at } else { middle(reach[n]) };
                        (0..3).fold([0.0; 3], |p, n| add(p, axes[n].map(|x| x * far(n))))
                    };
                    let met = Met {
                        on: of(other),
                        middle: is_middle,
                        from: point(&there),
                        to: point(its),
                    };
                    best[i] = Some(Near { off, cost, met });
                }
            }
        }
        let cost = |best: &[Option<Near>; 3]| {
            let all = best.iter().flatten().map(|one| one.cost);
            all.fold(f64::INFINITY, f64::min)
        };
        let mut least = (WORLD, [None; 3], f64::INFINITY);
        for (frame, best) in frames {
            let cost = cost(&best);
            if cost < least.2 {
                least = (frame.axes, best, cost);
            }
        }
        (least.0, least.1)
    }
}

/// The nearest whole step in every direction in which it can go.
fn in_steps(mut p: Three, step: f64, can: impl Fn(Three) -> bool) -> Three {
    for (x, axis) in p.iter_mut().zip(WORLD) {
        let to = (*x / step).round() * step;
        if can(axis) && to.is_finite() {
            *x = to;
        }
    }
    p
}
