//! How much a scene changes when something about its project does.

use kino_document::{
    Axes, During, Layer, Motion, PlacementId, PointId, Project, Rig, SceneId, SceneLength,
    TurnAxes, Value,
};
use kino_math::{FLICKS_PER_SECOND, Time, atan2, length, subtract};

use crate::kept::Kept;
use crate::layers::stack::that_count;
use crate::order::Order;
use crate::still::Part;
use crate::way::follow::follows;
use crate::way::points_of;

/// The layers of everything in a scene.
fn layers(project: &Project, scene: SceneId) -> impl Iterator<Item = &Layer> {
    let motions = project.motions.iter();
    let motions = motions.filter(move |((at, _), _)| *at == scene);
    motions.flat_map(|(_, motion)| that_count(motion))
}

/// The moments of a scene at which each of its things comes to those that `own` finds in how it
/// moves. What is written there is in its own time, and one that stands still in that has none.
pub fn moments_of<'a, T: Iterator<Item = Time> + 'a>(
    project: &'a Project,
    scene: SceneId,
    own: impl Fn(&'a Motion) -> T + 'a,
) -> impl Iterator<Item = Time> + 'a {
    let motions = project.motions.iter();
    let motions = motions.filter(move |((at, _), _)| *at == scene);
    motions.flat_map(move |((_, id), motion)| {
        let clock = project.placements.get(id).map(|(_, is)| &is.clock);
        own(motion).filter_map(move |t| clock.map_or(Some(t), |clock| clock.seen_at(t)))
    })
}

/// The moments that somebody gave to points of the paths and to angles in a scene, and at which
/// something under a camera or something that is followed begins and ends, or has come in when it
/// does not end.
pub(crate) fn moments(project: &Project, scene: SceneId) -> impl Iterator<Item = Time> {
    moments_of(project, scene, |motion| own_moments(motion).into_iter())
}

/// All that somebody said about when something is how, in its own time and one after the other:
/// the points of its path, and the other moments at which something is written.
#[must_use]
pub fn marks_of(motion: &Motion) -> Vec<(Time, Option<PointId>)> {
    let points = that_count(motion).flat_map(points_of);
    let mut all: Vec<_> = points.filter_map(|is| Some((is.t?, Some(is.id)))).collect();
    all.extend(own_moments(motion).into_iter().map(|t| (t, None)));
    for layer in that_count(motion) {
        let keys = layer.channels.iter().flat_map(|is| &is.keys);
        all.extend(keys.map(|key| (key.t, None)));
        if let Value::Keys(is) = &layer.weight {
            all.extend(is.keys.iter().map(|key| (key.t, None)));
        }
    }
    // What is at a point belongs to it.
    kino_math::sort_by(&mut all, |a, b| {
        (a.0, a.1.is_none()).cmp(&(b.0, b.1.is_none()))
    });
    all.dedup_by(|next, one| next.0 == one.0 && next.1.is_none());
    all
}

/// Whether `marks_of` has any.
#[must_use]
pub fn says_a_moment(motion: &Motion) -> bool {
    let mut layers = that_count(motion);
    layers.any(|layer| layer.channels.iter().any(|is| !is.keys.is_empty()))
        || !own_moments(motion).is_empty()
}

fn own_moments(motion: &Motion) -> Vec<Time> {
    let mut all = Vec::new();
    for layer in that_count(motion) {
        all.extend(points_of(layer).iter().filter_map(|point| point.t));
        let path = layer.position.as_ref().and_then(|is| is.path.as_ref());
        all.extend(path.and_then(kino_document::Path::early_at));
        all.extend(layer.going().into_iter().flat_map(Axes::moments));
        if let Some(angles) = layer.turning() {
            all.extend(TurnAxes::moments(angles));
        }
        let mut ranges = Vec::new();
        for (_, parts) in layer.rig.iter().flat_map(Rig::levels) {
            for part in parts {
                ranges.extend(part.range.map(|range| (range, part.blend)));
            }
        }
        for span in layer.position.iter().flat_map(|position| &position.spans) {
            if span.follow.is_some() {
                ranges.push((span.range, span.blend));
            }
        }
        for (range, blend) in ranges {
            let During { from, end } = range;
            let is_in = from.flicks().saturating_add(blend.flicks());
            all.extend((!range.never_begins()).then_some(from));
            all.push(end.unwrap_or(Time::from_flicks(is_in)));
        }
    }
    all
}

/// When a scene ends. One without a length of its own ends with the last thing that moves.
#[must_use]
pub fn end_of(project: &Project, scene: SceneId) -> Time {
    match project.scenes.get(&scene).map(|scene| scene.length) {
        Some(SceneLength::Fixed(length)) => length,
        _ => moments(project, scene).max().unwrap_or_default(),
    }
}

/// Something in a scene at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct Where {
    pub placement: PlacementId,
    pub scene: SceneId,
    pub time: Time,
}

/// How much two projects differ that have the same things in their scenes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Differs {
    /// How far something is from where it was, in metres, and where that is the most.
    pub far: f64,
    /// `None` when all is where it was.
    pub at: Option<Where>,
    /// How much something is turned otherwise, in degrees, and where that is the most.
    pub turn: f64,
    /// `None` when all looks where it did.
    pub turn_at: Option<Where>,
    /// How many of them are somewhere else or turned otherwise at some moment.
    pub moved: usize,
    /// How many were compared.
    pub of: usize,
    /// Whether somebody can say of only one of them where something is.
    pub lost: bool,
    /// The first moment at which nobody can say where something was.
    pub unseen: Option<Time>,
}

/// The longest scenes are not looked at more often than this.
const MOST: i64 = 100_000;

/// Compares where everything is in all scenes in which something moves: 24 times a second from
/// the beginning to the end, and at every moment of a path. A greater difference in between is
/// not found. Of two that are the same the earlier one counts, and then the smaller id.
#[must_use]
pub fn differs(a: &Project, b: &Project) -> Differs {
    let mut all = Differs::default();
    // Every path is made once, however many moments there are.
    let mut kept = [Kept::default(), Kept::default()];
    let scenes = a.scenes.keys();
    let moves = |scene: SceneId| {
        let mut rigs = layers(a, scene).filter(|layer| layer.rig.is_some() || follows(layer));
        rigs.next().is_some() || moments(a, scene).next().is_some()
    };
    for scene in scenes.filter(|scene| moves(**scene)) {
        let end = end_of(a, *scene).flicks().max(0);
        let step = (FLICKS_PER_SECOND / 24).max(end / MOST);
        let times = (0..=end / step).map(|i| Time::from_flicks(i * step));
        let end = Time::from_flicks(end);
        let times = times.chain([end]).chain(moments(a, *scene));
        let times: Vec<Time> = kino_math::set(times).into_iter().collect();
        let there = a.placements.iter().filter(|(_, (at, _))| at == scene);
        for (id, (_, placement)) in there {
            // What nothing moves is always where it is in the beginning.
            let moves = placement.parent.is_some() || a.motions.contains_key(&(*scene, *id));
            let times = &times[..if moves { times.len() } else { 1 }];
            all.of += 1;
            all.moved += usize::from(all.compare([a, b], &mut kept, *id, *scene, times));
        }
    }
    all
}

impl Differs {
    /// Whether this one is ever different.
    pub(crate) fn compare(
        &mut self,
        [a, b]: [&Project; 2],
        [a_kept, b_kept]: &mut [Kept; 2],
        placement: PlacementId,
        scene: SceneId,
        times: &[Time],
    ) -> bool {
        let mut moved = false;
        // What it needs is the same at every moment.
        let [one, two] = [a, b].map(|project| {
            let order = Order::up_to(project, scene, placement);
            let part = Part::all(&order);
            (order, part)
        });
        let of = (scene, placement);
        for time in times.iter().copied() {
            let was = a_kept.stands_in(a, of, (&one.0, &one.1), time);
            let is = b_kept.stands_in(b, of, (&two.0, &two.1), time);
            self.lost |= was.is_ok() != is.is_ok();
            if was.is_err() {
                self.unseen.get_or_insert(time);
            }
            let (Ok(was), Ok(is)) = (was, is) else {
                continue;
            };
            let [was, is] = [was, is].map(|is| (is.whereabouts.p, is.q));
            let bits = |(p, q): ([f64; 3], [f64; 4])| (p.map(f64::to_bits), q.map(f64::to_bits));
            if bits(was) == bits(is) {
                continue;
            }
            moved = true;
            let here = Where {
                placement,
                scene,
                time,
            };
            let far = length(subtract(is.0, was.0));
            self.lost |= !far.is_finite();
            most(&mut self.far, &mut self.at, far, here);
            most(
                &mut self.turn,
                &mut self.turn_at,
                between(was.1, is.1),
                here,
            );
        }
        moved
    }
}

fn most(most: &mut f64, at: &mut Option<Where>, is: f64, here: Where) {
    let first = |old: Where| (here.time, here.placement) < (old.time, old.placement);
    if is > *most || is > 0.0 && is == *most && at.is_some_and(first) {
        (*most, *at) = (is, Some(here));
    }
}

/// The angle between two directions, in degrees.
pub(crate) fn between(a: [f64; 4], b: [f64; 4]) -> f64 {
    let [x, y, z, w] = a;
    let [i, j, k, r] = b;
    let same = x * i + y * j + z * k + w * r;
    let other = [
        w * i - x * r - y * k + z * j,
        w * j + x * k - y * r - z * i,
        w * k - x * j + y * i - z * r,
    ];
    (2.0 * atan2(length(other), same.abs())).to_degrees()
}
