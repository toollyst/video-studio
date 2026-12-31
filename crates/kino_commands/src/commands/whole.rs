//! What is done with all that moves something at once: every layer that was made by hand, in the
//! take that counts.

use std::collections::{BTreeMap, BTreeSet};

use kino_document::{
    ANGLES, Axes, Channel, During, Field, Follow, Handle, Is, Key, Layer, Motion, Own, PLACES,
    Pace, Place, Placement, PlacementId, Point, Position, Project, SceneId, SeedId, Step, Take,
    Target, Turn, TurnAxes, Value,
};
use kino_evaluate::{
    Elsewhere, Kept, Looks, Now, axes_elsewhere, follows, laid_at, looks, looks_back, on_rig_at,
    rests, said_at, value_at, whereabouts,
};
use kino_math::{AxisOrder, Time, add, length, subtract};

use super::early::keeps_looking;
use super::follow::says_where;
use super::keys::fits;
use super::motion::{BRIEF, Rounding, When, carried, points, says_something};
use super::parent::{carried_over, takes_for};
use super::placement::{DIRECTION, POSITION, not_fixed};
use super::set::{find_ids, put_ids};
use crate::about::define;
use crate::args::missing;
use crate::envelope::{Code, Refusal};
use crate::work::{Done, Work, tidy};

define! {
    /// Gives others all that moves something: its path, where it looks, its values, its layers
    /// and what a camera stands on. Whatever moved them before goes away. What one of them cannot
    /// have is left out, and the answer says so under `left`.
    Command "motion.paste" => paste, Edit, Quick,
        ["움직임 붙이기", "Paste a motion"] when ["placement", "moves"],
    Paste {
        /// What moves like that already. It stays as it is.
        from: PlacementId,
        /// What moves like that from now on. It can stand in another scene.
        to: Vec<PlacementId>,
        /// `start` begins where each of them stands, which is usual, and `keep` goes where the
        /// other one goes.
        place: Option<String> where ["start", "keep"],
        /// The ids of all that is new come from this.
        seed: SeedId = new,
    }

    /// Lets something move the other way around in the same time: from where it ended to where it
    /// began. Twice is as before. What it follows, what a camera stands on for a while, and how far
    /// away it is sharp, stay as they are, and the answer says so under `left`.
    Command "motion.reverse" => reverse, Edit, Quick,
        ["거꾸로 움직이기", "Reverse"] when ["placement", "moves"],
    Reverse {
        /// What moves.
        placement: PlacementId,
    }

    /// Lets something move as in a mirror that stands where it begins. Twice is as before. What it
    /// follows and what a camera stands on stay as they are, and the answer says so under `left`.
    Command "motion.mirror" => mirror, Edit, Quick,
        ["좌우 뒤집기", "Mirror left and right"] when ["placement", "moves"],
    Mirror {
        /// What moves.
        placement: PlacementId,
        /// Which way is turned around, as seen from what it goes along with. `x` is left and
        /// right, which is usual, `y` up and down, and `z` front and back.
        axis: Option<String> where ["x", "y", "z"],
    }

    /// Lets something take more or less time for all that it does. It begins when it did, or is
    /// at another moment that stays where it is.
    Command "motion.stretch" => stretch, Edit, Quick,
        ["움직임 늘이기", "Make it take longer"] when ["placement", "moves"],
    Stretch {
        /// What moves.
        placement: PlacementId,
        /// How many times as long it takes: 2 is twice as long, and so half as fast.
        rate: Option<f64> => ["2"],
        /// Instead of `rate` a moment of the scene, and `t` or `T` says when what it does there
        /// comes from now on.
        from: Option<Time>,
        /// The moment of the scene to which that comes.
        t: Option<Time>,
        /// The same as a moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The moment of the scene that stays where it is. Without it that is its beginning.
        fixed: Option<Time>,
    }

    /// Lets something do all that it does later or earlier.
    Command "motion.shift" => shift, Edit, Quick,
        ["움직임 밀기", "Move it later"] when ["placement", "moves"],
    Shift {
        /// What moves.
        placement: PlacementId,
        /// How much later in its own time. Below 0 it is earlier.
        by: Option<Time> => ["705600000"],
        /// Instead of `by` a moment of the scene, and `t` or `T` says when what it does there
        /// comes from now on.
        from: Option<Time>,
        /// The moment of the scene to which that comes.
        t: Option<Time>,
        /// The same as a moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

/// How something moves, and which of its takes counts.
struct Whole {
    at: Place,
    placement: PlacementId,
    takes: Vec<Take>,
    take: usize,
}

impl Whole {
    fn of(work: &Work, id: PlacementId) -> Done<Self> {
        let (scene, _) = work.placement(id)?;
        let motion = work.project.motions.get(&(*scene, id));
        let take = motion.and_then(|motion| motion.hand_layer().0);
        let found = motion.zip(take).map(|(motion, take)| Self {
            at: Place::Motion(*scene, id),
            placement: id,
            takes: motion.takes.clone(),
            take,
        });
        let found = found.filter(|all| by_hand(&all.takes[all.take]).any(says_something));
        found.ok_or_else(|| Refusal::bad(format!("nothing moves {id}")))
    }

    fn take(&mut self) -> &mut Take {
        &mut self.takes[self.take]
    }

    fn put(self, work: &mut Work) -> Done {
        work.set(self.at, &[Step::Field("takes")], &self.takes)
    }

    /// Gives every moment in it another one, and also those at which its own time holds still. So
    /// it does that where it did before.
    fn retimed(mut self, work: &mut Work, by: Retime) -> Done {
        let (mut walk, take) = (Walk { by, close: None }, self.take());
        for layer in take.layers.iter_mut().filter(|layer| layer.from == "hand") {
            walk.layer(layer)?;
        }
        let [a, b] = take.range.map(|t| walk.by.at(t));
        let (a, b) = (a?, b?);
        take.range = [a.min(b), a.max(b)];
        if let Some((t, what)) = walk.close {
            let why = "and what comes next would be less than a millisecond apart";
            let say = format!("{what} at {:.3}s {why}", t.seconds());
            let fix = "make it longer than that, or take one of them away first";
            return Err(Refusal::new(Code::TimeOrder, say).fix(fix));
        }
        let (scene, is) = work.placement(self.placement)?;
        let (at, mut hold) = (Place::Placement(*scene, is.id), is.clock.hold.clone());
        for one in &mut hold {
            one.at = walk.by.at(one.at)?;
        }
        if !hold.is_empty() {
            work.set(at, &[Step::Field("clock"), Step::Field("hold")], &hold)?;
        }
        self.put(work)
    }
}

fn by_hand(take: &Take) -> impl Iterator<Item = &Layer> {
    take.layers.iter().filter(|layer| layer.from == "hand")
}

/// Only what is seen of a take.
fn that_count(take: &Take) -> Take {
    let mut take = take.clone();
    take.layers.retain(|layer| layer.from == "hand" && layer.on);
    if take.layers.iter().any(|layer| layer.solo) {
        take.layers.retain(|layer| layer.solo);
    }
    take
}

/// A take as if it was all that moves `placement`.
fn alone(placement: PlacementId, take: Take) -> Motion {
    let takes = vec![take];
    Motion {
        placement,
        takes,
        ..Motion::default()
    }
}

/// What changes a moment into another one.
enum Retime {
    /// As far from the end as it was from the beginning. This is the sum of both.
    Back(i128),
    /// So many times as far from the first moment.
    Longer(i64, f64),
    Later(i64),
}

impl Retime {
    fn at(&self, t: Time) -> Done<Time> {
        let t = i128::from(t.flicks());
        let new = match self {
            Self::Back(sum) => sum - t,
            Self::Longer(from, rate) => {
                let from = i128::from(*from);
                from.saturating_add(((t - from) as f64 * rate).round() as i128)
            }
            Self::Later(by) => t + i128::from(*by),
        };
        let why = || Refusal::range("that is too long for any film").fix("use a smaller number");
        i64::try_from(new).map(Time::from_flicks).map_err(|_| why())
    }

    /// How far a handle is from its key then.
    fn long(&self, t: Time) -> Time {
        Time::from_flicks(match self {
            Self::Back(_) => t.flicks().saturating_neg(),
            Self::Longer(_, rate) => (t.flicks() as f64 * rate).round() as i64,
            Self::Later(_) => t.flicks(),
        })
    }

    fn is_back(&self) -> bool {
        matches!(self, Self::Back(_))
    }
}

/// How much later the second one is.
fn far(from: Time, to: Time) -> Time {
    Time::from_flicks(to.flicks().saturating_sub(from.flicks()))
}

/// Goes to every moment that there is in a layer. Whoever adds one adds it here.
struct Walk {
    by: Retime,
    /// The first two that are too close to each other now, and were not before.
    close: Option<(Time, String)>,
}

impl Walk {
    fn layer(&mut self, layer: &mut Layer) -> Done {
        let path = layer.position.as_mut().and_then(|is| is.path.as_mut());
        path.map_or(Ok(()), |path| self.points(&mut path.points))?;
        for Channel { field, keys, .. } in &mut layer.channels {
            let switch = keys.iter().all(|key| matches!(key.v.is, Is::Bool(_)));
            self.keys(keys, switch, field)?;
        }
        let axes = layer.facing.as_mut().and_then(|is| is.axes.as_mut());
        for (axis, name) in axes.into_iter().flat_map(TurnAxes::all_mut).zip(ANGLES) {
            self.keys(&mut axis.keys, false, name)?;
        }
        let axes = layer.position.as_mut().and_then(|is| is.axes.as_mut());
        for (axis, name) in axes.into_iter().flat_map(Axes::all_mut).zip(PLACES) {
            self.keys(&mut axis.keys, false, name)?;
        }
        if let Value::Keys(weight) = &mut layer.weight {
            self.keys(&mut weight.keys, false, "weight")?;
        }
        if self.by.is_back() {
            return Ok(());
        }
        let rig = layer.rig.iter_mut();
        for part in rig.flat_map(|rig| {
            let all = [&mut rig.base, &mut rig.arm, &mut rig.head];
            all.into_iter()
                .chain([&mut rig.hand, &mut rig.fix])
                .flatten()
        }) {
            if let Some(during) = &mut part.range {
                self.during(during, &mut part.blend, "what it stands on")?;
            }
        }
        let position = layer.position.iter_mut();
        for span in position.flat_map(|position| &mut position.spans) {
            self.during(&mut span.range, &mut span.blend, "what it follows")?;
        }
        for focus in &mut layer.focus {
            self.during(&mut focus.range, &mut focus.blend, "its focus")?;
            if let Some(Value::Keys(distance)) = &mut focus.distance {
                self.keys(&mut distance.keys, false, "focus")?;
            }
        }
        Ok(())
    }

    /// What has no beginning, or no end, still has none.
    fn during(&mut self, during: &mut During, blend: &mut Time, what: &str) -> Done {
        let end = during.end;
        if during.never_begins() {
            *blend = self.by.long(*blend);
        } else {
            during.from = self.span(during.from, end, blend, what)?;
        }
        during.end = end.map(|end| self.by.at(end)).transpose()?;
        Ok(())
    }

    /// When a part begins that takes a while to come in.
    fn span(&mut self, from: Time, end: Option<Time>, blend: &mut Time, what: &str) -> Done<Time> {
        let new = self.by.at(from)?;
        let fits = end.is_none_or(|end| *blend <= far(from, end));
        *blend = self.by.long(*blend);
        if let Some(end) = end {
            let is = [new, self.by.at(end)?];
            self.apart([from, end], is, 0, || what.into());
            if fits {
                *blend = (*blend).min(far(is[0], is[1]));
            }
        }
        Ok(new)
    }

    fn apart(&mut self, was: [Time; 2], is: [Time; 2], least: i64, what: impl Fn() -> String) {
        let near = |[a, b]: [Time; 2]| a.flicks().abs_diff(b.flicks()) <= least.unsigned_abs();
        let is_first = self.close.as_ref().is_none_or(|(t, _)| was[0] < *t);
        if near(is) && !near(was) && is_first {
            self.close = Some((was[0], what()));
        }
    }

    fn points(&mut self, points: &mut [Point]) -> Done {
        let mut last: Option<(usize, [Time; 2])> = None;
        for at in 0..points.len() {
            let (Some(t), Some(leaves)) = (points[at].t, points[at].leaves()) else {
                continue;
            };
            let [a, b] = [self.by.at(t)?, self.by.at(leaves)?];
            if let Some((before, [was, is])) = last {
                self.apart([was, t], [is, a], BRIEF, || {
                    let name = points[before].name.as_ref().filter(|name| !name.is_empty());
                    name.map_or(format!("point {}", before + 1), |name| {
                        format!("the point \"{name}\"")
                    })
                });
            }
            last = Some((at, [leaves, b]));
            points[at].t = Some(a.min(b));
            if points[at].stay > Time::default() {
                points[at].stay = far(a.min(b), a.max(b));
            }
        }
        if let Retime::Longer(_, rate) = self.by {
            for point in &mut *points {
                for pace in [&mut point.arrive, &mut point.leave] {
                    if let Pace::Speed(speed) = pace {
                        *speed /= rate;
                        if !speed.is_finite() {
                            return Err(Refusal::range("it would be endlessly fast there"));
                        }
                    }
                }
            }
        }
        if self.by.is_back() && last.is_some() {
            points.reverse();
            for point in points {
                std::mem::swap(&mut point.arrive, &mut point.leave);
                std::mem::swap(&mut point.r#in, &mut point.out);
            }
        }
        Ok(())
    }

    fn keys<T>(&mut self, keys: &mut [Key<T>], switch: bool, name: &str) -> Done {
        let was: Vec<Time> = keys.iter().map(|key| key.t).collect();
        for key in &mut *keys {
            key.t = self.by.at(key.t)?;
            for handle in [&mut key.r#in, &mut key.out].into_iter().flatten() {
                handle.t = self.by.long(handle.t);
            }
        }
        for (at, was) in was.windows(2).enumerate() {
            let is = [keys[at].t, keys[at + 1].t];
            self.apart([was[0], was[1]], is, BRIEF, || format!("\"{name}\""));
            if let Retime::Longer(..) = self.by {
                // Rounding does not lead beyond the next key.
                let long = far(is[0], is[1]);
                let within = |handle: &mut Option<Handle<T>>, to: fn(Time, Time) -> Time| {
                    handle.iter_mut().for_each(|is| is.t = to(is.t, long));
                };
                within(&mut keys[at].out, |t, long| t.min(long));
                within(&mut keys[at + 1].r#in, |t, long| {
                    t.max(far(long, Time::default()))
                });
            }
        }
        if self.by.is_back() {
            keys.reverse();
            for key in &mut *keys {
                std::mem::swap(&mut key.r#in, &mut key.out);
            }
            // It says how to go on to the next one, which is the one before now.
            let mut shapes: Vec<_> = keys.iter().map(|key| key.shape.clone()).collect();
            shapes.rotate_left(usize::from(!keys.is_empty()));
            let last = keys.len().saturating_sub(1);
            for (at, (key, shape)) in keys.iter_mut().zip(shapes).enumerate() {
                key.shape = match shape.as_str() {
                    // After the last one there is nothing.
                    _ if at == last => shape,
                    "jump" => "step".into(),
                    "step" => "jump".into(),
                    _ if switch => "jump".into(),
                    _ => shape,
                };
            }
        }
        Ok(())
    }
}

/// The first and the last moment of a path or a key, and with `parts` also those of what a camera
/// stands on, of what it follows and of its focus.
fn moments(take: &Take, parts: bool) -> Option<[Time; 2]> {
    let all: Vec<_> = by_hand(take)
        .flat_map(|layer| moments_in(layer, parts))
        .collect();
    Some([*all.iter().min()?, *all.iter().max()?])
}

/// The same for one layer, but all of them, from the first to the last.
fn moments_in(layer: &Layer, parts: bool) -> BTreeSet<Time> {
    let mut all = BTreeSet::new();
    for point in points(layer) {
        all.extend(point.t.into_iter().chain(point.leaves()));
    }
    let keys = layer.channels.iter().flat_map(|is| &is.keys);
    all.extend(keys.map(|key| key.t));
    let axes = layer.facing.as_ref().and_then(|is| is.axes.as_ref());
    all.extend(axes.into_iter().flat_map(TurnAxes::moments));
    all.extend(layer.going().into_iter().flat_map(Axes::moments));
    if let Value::Keys(weight) = &layer.weight {
        all.extend(weight.keys.iter().map(|key| key.t));
    }
    if parts {
        let rig = layer.rig.iter().flat_map(|rig| rig.levels());
        let during = rig.flat_map(|(_, all)| all).filter_map(|part| part.range);
        let spans = layer.position.iter().flat_map(|position| &position.spans);
        let focus = layer.focus.iter().map(|focus| focus.range);
        for is in during.chain(spans.map(|span| span.range)).chain(focus) {
            all.extend((!is.never_begins()).then_some(is.from));
            all.extend(is.end);
        }
    }
    all
}

/// Whether a point without a time bends the path otherwise when it is gone the other way around:
/// one before something that stands still at first, or after something that does so at last.
fn folds(points: &[Point]) -> bool {
    let timed: Vec<_> = (0..points.len())
        .filter(|at| points[*at].t.is_some())
        .collect();
    let ([first, second, ..], [.., before, last], 3..) = (&timed[..], &timed[..], timed.len())
    else {
        return false;
    };
    *first > 0 && rests(points, *first, *second)
        || last + 1 < points.len() && rests(points, *before, *last)
}

fn reverse(work: &mut Work, Reverse { placement: id }: Reverse) -> Done {
    let mut whole = Whole::of(work, id)?;
    let Some([first, last]) = moments(whole.take(), false) else {
        return left_as_it_was(work, &whole);
    };
    let ends = |points: &[Point]| {
        let is_open = points.last().is_some_and(|last| last.t.is_none());
        is_open && points.iter().any(|point| point.t.is_some())
    };
    if by_hand(whole.take()).any(|layer| ends(points(layer))) {
        let why = "the last point of its path has no time, so nobody knows when it begins there";
        return Err(Refusal::new(Code::NoFirstTime, why).fix("give the last point a time first"));
    }
    let bends = by_hand(whole.take()).any(|layer| folds(points(layer)));
    if bends {
        let why = "a point without a time bends its path where it stands still, so it does not \
                   go exactly the same way back";
        work.left(id, "path", why);
    }
    left_as_it_was(work, &whole)?;
    let sum = i128::from(first.flicks()) + i128::from(last.flicks());
    whole.retimed(work, Retime::Back(sum))
}

/// Says what does not go the other way around.
fn left_as_it_was(work: &mut Work, whole: &Whole) -> Done {
    let layers = || by_hand(&whole.takes[whole.take]);
    let mut rig = layers().filter_map(|layer| layer.rig.as_ref());
    if rig.any(|rig| {
        rig.levels()
            .any(|(_, all)| all.iter().any(|part| part.range.is_some()))
    }) {
        let why = "what it stands on for a while does so when it did before";
        work.left(whole.placement, "camera", why);
    }
    if layers().any(follows) {
        let why = "it follows the same as before, at the same moments";
        work.left(whole.placement, "path", why);
    }
    if layers().any(|layer| !layer.focus.is_empty()) {
        let why = "how far away it is sharp is as it was before at every moment";
        work.left(whole.placement, "focus", why);
    }
    Ok(())
}

/// The own time of something at one moment, and at another one to which that comes. Nothing when
/// nobody asked for that.
pub fn from_to(
    work: &Work,
    id: PlacementId,
    from: Option<Time>,
    [t, film_t]: [Option<Time>; 2],
) -> Done<Option<[i64; 2]>> {
    if (from, t, film_t) == (None, None, None) {
        return Ok(None);
    }
    let own = |t, film_t| -> Done<i64> {
        let when = When::own(work, id, t, film_t)?;
        when.placed()?;
        Ok(when.in_between().t.flicks())
    };
    let from = from.ok_or_else(|| missing("from"))?;
    Ok(Some([own(Some(from), None)?, own(t, film_t)?]))
}

fn stretch(work: &mut Work, args: Stretch) -> Done {
    let placement = args.placement;
    let mut whole = Whole::of(work, placement)?;
    let fixed = args
        .fixed
        .map(|t| When::own(work, placement, Some(t), None));
    let fixed = fixed.transpose()?.map(|when| when.in_between().t.flicks());
    let fixed = fixed.unwrap_or_else(|| {
        let ends = moments(whole.take(), true);
        ends.map_or(0, |[first, _]| first.flicks())
    });
    let to = from_to(work, placement, args.from, [args.t, args.film_t])?;
    let rate = match (args.rate, to) {
        (Some(rate), None) => rate,
        (None, None) => return Err(missing("rate")),
        (Some(_), Some(_)) => {
            let why = "either \"rate\" says how much longer, or \"from\" and \"t\" or \"T\"";
            return Err(Refusal::bad(why));
        }
        (None, Some([from, to])) => {
            let [was, is] = [from, to].map(|t| i128::from(t) - i128::from(fixed));
            if was == 0 {
                let why = "\"from\" is the moment that stays where it is";
                return Err(Refusal::bad(why).fix("say another one"));
            }
            is as f64 / was as f64
        }
    };
    if !(rate > 0.0 && rate.is_finite()) {
        let why = "\"rate\" is how many times as long it takes, and more than 0";
        return Err(Refusal::range(why).fix("2 is twice as long, 0.5 half as long"));
    }
    keeps_looking(work, placement, |work| {
        whole.retimed(work, Retime::Longer(fixed, rate))
    })
}

fn shift(work: &mut Work, args: Shift) -> Done {
    let placement = args.placement;
    let whole = Whole::of(work, placement)?;
    let to = from_to(work, placement, args.from, [args.t, args.film_t])?;
    let by = match (args.by, to) {
        (Some(by), None) => by.flicks(),
        (None, Some([from, to])) => to.saturating_sub(from),
        (None, None) => return Err(missing("by")),
        (Some(_), Some(_)) => {
            let why = "either \"by\" says how much later, or \"from\" and \"t\" or \"T\"";
            return Err(Refusal::bad(why));
        }
    };
    keeps_looking(work, placement, |work| {
        whole.retimed(work, Retime::Later(by))
    })
}

/// The other side of a number, when `sum` is what both are together. What is written with so many
/// digits stays like that, so that twice is as before to the last one.
fn across(sum: f64, x: f64, digits: f64) -> f64 {
    let whole = |x: f64| x.abs() < 1e9 && (x * digits).round() / digits == x;
    let new = sum - x;
    // Nobody writes -0.
    0.0 + if whole(x) && whole(sum) {
        (new * digits).round() / digits
    } else {
        new
    }
}

/// What a mirror across this axis does.
struct Glass(usize);

impl Glass {
    /// A direction, or how much is added to something.
    fn way(&self, mut by: [f64; 3]) -> [f64; 3] {
        by[self.0] = 0.0 - by[self.0];
        by
    }

    /// `sum` is twice where the mirror stands.
    fn place(&self, sum: f64, mut p: [f64; 3]) -> [f64; 3] {
        p[self.0] = across(sum, p[self.0], 1e6);
        p
    }

    /// Whether the angles around the three axes go the other way around. A mirror in front turns
    /// the front around too. So that is half a turn around y, which goes past all that lies
    /// outside of it.
    fn turns(&self, order: AxisOrder) -> [bool; 3] {
        let name = order.name();
        let is_inside = |axis| name.find(axis) > name.find('Y');
        match self.0 {
            0 => [false, true, true],
            1 => [true, false, true],
            _ => [!is_inside('X'), true, is_inside('Z')],
        }
    }

    fn angle(&self, axis: usize, order: AxisOrder, is: f64, is_handle: bool) -> f64 {
        match self.turns(order)[axis] {
            true if self.0 == 2 && axis == 1 && !is_handle => across(180.0, is, 1e9),
            true => 0.0 - is,
            false => is,
        }
    }

    /// The angles of a layer. Those of one that adds only say how much more it is.
    fn axes(&self, layer: &mut Layer) {
        let adds = layer.mode == "add";
        // Added as one turn they lie inside of that half a turn, and it is gone from both sides.
        let is_front = self.0 == 2 && adds && layer.add_by != "axes";
        let glass = if is_front { &Self(0) } else { self };
        let Some(axes) = layer.facing.as_mut().and_then(|is| is.axes.as_mut()) else {
            return;
        };
        let order = axes.order;
        for (n, axis) in axes.all_mut().into_iter().enumerate() {
            for key in &mut axis.keys {
                key.v = glass.angle(n, order, key.v, adds);
                for handle in [&mut key.r#in, &mut key.out].into_iter().flatten() {
                    handle.v = glass.angle(n, order, handle.v, true);
                }
            }
        }
    }

    /// What the layers that one sees read from how something stands. `motion` has all of them.
    fn reads(motion: &Motion, seen: &[Layer]) -> Reads {
        let mut all = Reads::default();
        // Whether what is below can be how it stands.
        let mut stands = true;
        for layer in seen.iter().filter(|one| one.weight != Value::Fixed(0.0)) {
            let order = match looks(motion, layer) {
                Looks::Still => continue,
                Looks::Turned(axes) => Some(axes.order),
                _ => None,
            };
            match order {
                None => all.leans |= stands,
                Some(_) if layer.mode == "add" => {
                    all.angles.extend(read_by(layer).filter(|_| stands));
                }
                Some(_) => {
                    if layer.weight == Value::Fixed(1.0) {
                        all = Reads::default();
                    }
                    stands &= layer.weight.fixed().is_none();
                    all.angles.extend(read_by(layer));
                }
            }
        }
        all
    }

    /// How something stands, in the angles of this order.
    fn turned(&self, is: &Turn, order: AxisOrder) -> Turn {
        let e = is.angles(order);
        Turn::Angles([0, 1, 2].map(|n| self.angle(n, order, e[n], false)), order)
    }

    /// The same, written like before.
    fn as_written(&self, is: &Turn) -> Turn {
        match *is {
            Turn::Angles(_, order) => self.turned(is, order),
            Turn::Quat([x, y, z, w]) => Turn::Quat(match self.0 {
                0 => [x, 0.0 - y, 0.0 - z, w],
                1 => [0.0 - x, y, 0.0 - z, w],
                _ => [0.0 - z, w, 0.0 - x, y],
            }),
        }
    }

    /// Whether all that is read from `new` is what one reads from `old`, in the mirror.
    fn fits(&self, reads: &Reads, old: &Turn, new: &Turn) -> bool {
        let is_same = |(order, axes): &(AxisOrder, [bool; 3])| {
            let (wanted, is) = (self.turned(old, *order).angles(*order), new.angles(*order));
            let off = |n: &usize| (is[*n] - wanted[*n] + 180.0).rem_euclid(360.0) - 180.0;
            (0..3).filter(|n| axes[*n]).all(|n| off(&n).abs() < 1e-6)
        };
        let is_back = reads.leans && looks_back(&self.as_written(old), new);
        reads.angles.iter().all(is_same) && !is_back
    }

    /// How something stands, so that each layer reads there what it did, in the mirror: those that
    /// one sees, and the others if that is possible, too. And whether those that one sees do.
    fn stands(&self, is: &Turn, motion: &Motion) -> (Turn, bool) {
        let take = &motion.takes[0];
        let seen = Self::reads(motion, &that_count(take).layers);
        let mut every = seen.clone();
        every.angles.extend(by_hand(take).filter_map(read_by));
        let ways = || {
            let orders = every.angles.iter().map(|(order, _)| order);
            let others = orders.map(|order| self.turned(is, *order));
            [self.as_written(is)].into_iter().chain(others)
        };
        let best = |reads: &Reads| ways().find(|new| self.fits(reads, is, new));
        let new = best(&every).or_else(|| best(&seen));
        let is_right = new.is_some();
        (new.unwrap_or_else(|| self.as_written(is)), is_right)
    }
}

/// What layers read from how something stands.
#[derive(Clone, Default)]
struct Reads {
    /// The angles of an order, and which of them.
    angles: Vec<(AxisOrder, [bool; 3])>,
    /// Whether one that looks where its path goes leans like that.
    leans: bool,
}

/// Where something looks when nobody but itself turns it: it stands in nothing, on nothing and
/// looks at nothing. None when it never looks where its path goes or its angles say. It is asked
/// at some moments all along, and in the middle between any two moments of a layer. So it is also
/// seen when that is only short.
fn looks_alone(project: &Project, motion: &Motion) -> Vec<[f64; 3]> {
    const TIMES: i128 = 48;
    const MOST: usize = 2000;
    let id = motion.placement;
    let Some((scene, is)) = project.placements.get(&id) else {
        return Vec::new();
    };
    let mut motion = motion.clone();
    for layer in motion.takes.iter_mut().flat_map(|take| &mut take.layers) {
        layer.rig = None;
        layer.facing.take_if(|facing| facing.at.is_some());
        if let Some(position) = &mut layer.position {
            (position.follow, position.spans) = (None, Vec::new());
        }
    }
    let ends = moments(&motion.takes[0], false);
    let looks =
        |layer: &Layer| layer.weight != Value::Fixed(0.0) && looks(&motion, layer) != Looks::Still;
    let layers = that_count(&motion.takes[0]).layers;
    let Some([a, b]) = ends.filter(|_| layers.iter().any(looks)) else {
        return Vec::new();
    };
    let mut own = is.clone();
    (own.parent, own.clock) = (None, Default::default());
    let mut only = Project::default();
    only.settings.clone_from(&project.settings);
    if let Some(entity) = project.entities.get(&is.entity) {
        only.entities.insert(is.entity, entity.clone());
    }
    only.placements.insert(id, (*scene, own));
    only.motions.insert((*scene, id), motion);
    let [a, b] = [a, b].map(|t| i128::from(t.flicks()));
    let mut all: BTreeSet<_> = (0..=TIMES).map(|n| a + (b - a) * n / TIMES).collect();
    for layer in layers {
        let moments: Vec<_> = moments_in(&layer, true).into_iter().collect();
        let middle = |is: &[Time]| i128::midpoint(is[0].flicks().into(), is[1].flicks().into());
        all.extend(moments.windows(2).map(middle));
    }
    let all: Vec<_> = all.into_iter().collect();
    let count = all.len().min(MOST);
    let some = (0..count).filter_map(|n| i64::try_from(all[n * all.len() / count]).ok());
    let mut kept = Kept::default();
    some.filter_map(|t| kept.whereabouts(&only, id, Time::from_flicks(t)).ok())
        .map(|is| is.facing)
        .collect()
}

/// The angles that a layer takes from how something stands: those without keys, or all to which
/// it adds. There are two ways to write a direction in one order, and they only differ for what
/// is added to the angle in the middle.
fn read_by(layer: &Layer) -> Option<(AxisOrder, [bool; 3])> {
    let (axes, adds) = (layer.turning()?, layer.mode == "add");
    let has_no_keys = axes.all().map(|axis| axis.keys.is_empty());
    let middle = ["X", "Y", "Z"].map(|axis| axes.order.name().find(axis) == Some(1));
    let differs = layer.add_by == "axes" && (0..3).any(|n| middle[n] && !has_no_keys[n]);
    match adds {
        true => differs.then_some((axes.order, [true; 3])),
        false => Some((axes.order, has_no_keys)),
    }
}

/// Twice a place, in whole micrometers. In the middle between two it is the even one, whatever
/// the last digits are. So it is the same again when it is asked in the mirror.
fn twice(x: f64) -> f64 {
    ((x * 2e6 * 1024.0).round() / 1024.0).round_ties_even() / 1e6
}

fn mirror(
    work: &mut Work,
    Mirror {
        placement: id,
        axis,
    }: Mirror,
) -> Done {
    let glass = Glass(match axis.as_deref() {
        None | Some("x") => 0,
        Some("y") => 1,
        _ => 2,
    });
    let mut whole = Whole::of(work, id)?;
    let (scene, is) = work.placement(id)?;
    let (at, stands) = (Place::Placement(*scene, id), is.at.clone());
    let p = *stands.p.fixed().ok_or_else(not_fixed)?;
    // It stands where one sees it begin, whatever is hidden or lies below.
    let t = moments(whole.take(), false).map_or(Time::default(), |[t, _]| t);
    let seen = alone(id, that_count(whole.take()));
    let now = Now::by(&is.clock, t);
    let begins = laid_at(work.project, id, &seen, Some(p), now).unwrap_or(p);
    let sum = twice(begins[glass.0]);
    let was = alone(id, whole.take().clone());
    for layer in &mut whole.take().layers {
        if layer.from != "hand" {
            continue;
        }
        let adds = layer.mode == "add";
        let path = layer.position.as_mut().and_then(|is| is.path.as_mut());
        for point in path.into_iter().flat_map(|path| &mut path.points) {
            point.p = match adds {
                true => glass.way(point.p),
                false => glass.place(sum, point.p),
            };
            for handle in [&mut point.r#in, &mut point.out].into_iter().flatten() {
                *handle = glass.way(*handle);
            }
        }
        // Only what goes across the mirror goes the other way.
        let axes = layer.position.as_mut().and_then(|is| is.axes.as_mut());
        let keys = axes.map(|axes| &mut axes.all_mut()[glass.0].keys);
        for key in keys.into_iter().flatten() {
            key.v = match adds {
                true => 0.0 - key.v,
                false => across(sum, key.v, 1e6),
            };
            for handle in [&mut key.r#in, &mut key.out].into_iter().flatten() {
                handle.v = 0.0 - handle.v;
            }
        }
        glass.axes(layer);
    }
    if by_hand(whole.take()).any(|layer| layer.rig.is_some()) {
        let why = "what it stands on is not in the mirror and stays as it is";
        work.left(id, "camera", why);
    }
    if by_hand(whole.take()).any(follows) {
        let why = "what it follows is not in the mirror, so it follows that on the same side";
        work.left(id, "path", why);
    }
    let turns = by_hand(whole.take()).any(|layer| layer.turning().is_some());
    let mut looks = vec![looks_alone(work.project, &was)];
    let mut is_right = true;
    if turns {
        let q = stands.q.fixed().ok_or_else(not_fixed)?;
        let (new, fits) = glass.stands(q, &was);
        work.set(at, &DIRECTION, &new)?;
        is_right = fits;
    }
    looks.push(looks_alone(work.project, &alone(id, whole.take().clone())));
    // How it stands is no motion. So that stays as it is while no layer turns it.
    let is_same = |(old, new): (&[f64; 3], &[f64; 3])| {
        let off = |from| length(subtract(from, *new));
        off(glass.way(*old)) < 1e-4 || !turns && off(*old) < 1e-4
    };
    if !is_right || !looks[0].iter().zip(&looks[1]).all(is_same) {
        let why = "it leans or adds to its angles in a way that is another one in this mirror, so \
                   it can look somewhere else";
        work.left(id, "path", why);
    }
    whole.put(work)?;
    let new = glass.place(sum, p);
    if new != p {
        work.set(at, &POSITION, &new)?;
    }
    Ok(())
}

fn paste(work: &mut Work, args: Paste) -> Done {
    let (from, keeps) = match args.place.as_deref() {
        Some("keep") => (args.from, true),
        _ => (args.from, false),
    };
    let mut seen = BTreeSet::from([from]);
    let whole = Whole::of(work, from)?;
    if args.to.is_empty() {
        return Err(Refusal::bad("\"to\" says what moves like that then"));
    }
    if let Some(twice) = args.to.iter().find(|id| !seen.insert(**id)) {
        let why = match *twice == from {
            true => format!("{from} moves like that already"),
            false => format!("{twice} is in \"to\" twice"),
        };
        return Err(Refusal::bad(why));
    }
    let (scene, is) = work.placement(from)?.clone();
    let mut count = 0;
    let t = moments(&whole.takes[whole.take], true).map_or(Time::default(), |[t, _]| t);
    // When that is in the scene. The clocks stay whose they are.
    let seen_at = is.clock.seen_at(t).unwrap_or(t);
    // What one of them does then says nothing about where the others begin.
    let mut all = Vec::new();
    for id in args.to {
        let to = work.placement(id)?.clone();
        let same = is.parent.as_ref().map(|is| is.placement)
            == to.1.parent.as_ref().map(|is| is.placement);
        let mut takes = whole.takes.clone();
        if keeps && !same {
            let (new, bends) = takes_for(work, (scene, &is), &to.1, seen_at)?;
            takes = new;
            tell_of_parents(work, [&is, &to.1], &takes[whole.take], bends);
        }
        let mut take = takes.swap_remove(whole.take);
        take.layers.retain(|layer| layer.from == "hand");
        fitted(work, (scene, &is), &to, &mut take, seen_at)?;
        alone_follows(
            work,
            (scene, &is),
            &to,
            &mut take,
            (seen_at, keeps && !same),
        )?;
        if keeps && same {
            let stands = [&is, &to.1].map(|is| is.at.p.fixed().copied());
            if let [Some(was), Some(new)] = stands {
                stands_too(&mut take, [was, new]);
            }
        }
        let old = take.clone();
        if !keeps {
            starts_there(work, &is, &to.1, &mut take, t)?;
        }
        tell_of_start(work, [&is, &to.1], [&old, &take], t, keeps);

        let mut json = take.write();
        let mut ids = BTreeMap::new();
        find_ids(Some(&json), &mut |id| {
            count += 1;
            ids.insert(id.to_string(), args.seed.nth(count, &id[..2]));
        });
        put_ids(&mut json, &ids);
        all.push((to.0, id, json.to::<Take>()?));
    }
    for (scene, id, take) in all {
        let at = Place::Motion(scene, id);
        if work.project.motions.contains_key(&(scene, id)) {
            work.set(at, &[Step::Field("active")], &take.id)?;
            work.set(at, &[Step::Field("takes")], &vec![take])?;
        } else {
            let motion = Motion {
                placement: id,
                active: Some(take.id),
                takes: vec![take],
                ..Motion::default()
            };
            work.create(at, &motion)?;
        }
    }
    Ok(())
}

/// What is not the same all the time when both go along with something else.
fn tell_of_parents(work: &mut Work, both: [&Placement; 2], take: &Take, bends: bool) {
    let id = both[1].id;
    let moves = |is: &Placement| {
        let mut parent = is.parent.as_ref();
        // Nothing goes along with itself, but a file can say so.
        for _ in 0..work.project.placements.len() {
            let above = parent.and_then(|is| work.project.placements.get(&is.placement));
            let Some((scene, above)) = above else {
                return false;
            };
            let keys = matches!(above.at.s, Value::Keys(_));
            if keys || work.project.motions.contains_key(&(*scene, above.id)) {
                return true;
            }
            parent = above.parent.as_ref();
        }
        false
    };
    if both.into_iter().any(moves) {
        let why = "what one of them goes along with moves, so it is only at the same place when \
                   it begins";
        work.left(id, "parent", why);
    }
    let arms = by_hand(take).any(|layer| layer.rig.as_ref().is_some_and(|rig| !rig.arm.is_empty()));
    if arms && bends {
        let why = "what it goes along with leans otherwise, so its arm points somewhere else";
        work.left(id, "camera", why);
    }
}

/// Leaves out what another one cannot have, and looks where it looked when that is not there.
fn fitted(
    work: &mut Work,
    (scene, from): (SceneId, &Placement),
    (there, is): &(SceneId, Placement),
    take: &mut Take,
    t: Time,
) -> Done {
    let entity = work.entity(is.entity)?.clone();
    let own = Own::of(is, &entity);
    let their_entity = work.entity(from.entity)?.clone();
    let theirs = Own::of(from, &their_entity);
    let is_camera = entity.camera().is_some();
    for layer in take.layers.iter_mut() {
        layer.channels.retain_mut(|row| {
            let on = row.on.as_mut().and_then(|on| on.placement.as_mut());
            on.into_iter()
                .filter(|on| **on == from.id)
                .for_each(|on| *on = is.id);
            let keyed = own.keyed(&row.field);
            let known = keyed.is_some_and(|keyed| {
                let same = theirs.keyed(&row.field) == Some(keyed);
                same || row.keys.iter().all(|key| fits(keyed, &key.v))
            });
            if !known {
                let why = match keyed {
                    Some(_) => format!("its \"{}\" is another sort of value", row.field),
                    None => format!("it has no \"{}\"", row.field),
                };
                work.left(is.id, "value", why);
            }
            known
        });
        if !is_camera && layer.rig.take().is_some() {
            work.left(is.id, "camera", "only a camera stands on something");
        }
        if !is_camera && !std::mem::take(&mut layer.focus).is_empty() {
            work.left(is.id, "focus", "only a camera is sharp somewhere");
        }
        let at = layer.facing.iter_mut().filter_map(|is| is.at.as_mut());
        let heads = layer.rig.iter_mut().flat_map(|rig| &mut rig.head);
        let all = at.chain(heads.filter_map(|part| part.at.as_mut()));
        let all = all.map(|at| &mut at.target);
        for target in all.chain(layer.focus.iter_mut().filter_map(|is| is.target.as_mut())) {
            let Some(other) = target.placement else {
                continue;
            };
            if other != is.id && *there == scene {
                continue;
            }
            let was = whereabouts(work.project, other, t).ok().map(|is| is.p);
            let p = was.or(target.p);
            *target = Target {
                p,
                ..Target::default()
            };
            let why = match other == is.id {
                true => "it cannot look at itself, so it looks where that was",
                false => "what it looks at is in another scene, so it looks where that was",
            };
            work.left(is.id, "target", why);
        }
    }
    Ok(())
}

/// What another one cannot follow, because that is itself or stands in another scene: it stays
/// where the one before was when it began to follow that.
fn alone_follows(
    work: &mut Work,
    (scene, from): (SceneId, &Placement),
    (there, is): &(SceneId, Placement),
    take: &mut Take,
    (t, is_carried): (Time, bool),
) -> Done {
    for (n, layer) in take.layers.iter_mut().enumerate() {
        let Some(position) = &mut layer.position else {
            continue;
        };
        let base = position.follow.iter_mut().map(|follow| (t, follow));
        let spans = position.spans.iter_mut().filter_map(|span| {
            let begins = (!span.range.never_begins()).then_some(span.range.from);
            let begins = begins.and_then(|own| from.clock.seen_at(own));
            Some((
                begins.map_or(t, |begins| begins.max(t)),
                span.follow.as_mut()?,
            ))
        });
        for (t, follow) in base.chain(spans) {
            let Some(other) = follow.target.placement else {
                continue;
            };
            if other != is.id && *there == scene {
                continue;
            }
            let alone = Layer {
                position: Some(Position {
                    follow: Some(follow.clone()),
                    ..Position::default()
                }),
                ..Layer::default()
            };
            let p = said_at(work.project, from.id, (n, &alone), t).ok();
            let p = p.or_else(|| from.at.p.fixed().copied());
            let p = p.ok_or_else(not_fixed)?;
            let p = if is_carried {
                carried_over(work, from, is, t, p)?
            } else {
                p
            };
            *follow = Follow {
                target: Target::default(),
                side: String::new(),
                distance: None,
                offset: Some(tidy(p)),
                ..follow.clone()
            };
            let why = match other == is.id {
                true => "it cannot follow itself, so it stays where the other one was then",
                false => "what it follows is in another scene, so it stays where the other one was",
            };
            work.left(is.id, "path", why);
        }
    }
    Ok(())
}

/// Writes down where it is along the axes without keys, when the other one stands elsewhere.
fn stands_too(take: &mut Take, still: [[f64; 3]; 2]) {
    let layers = take.layers.iter_mut().filter(|layer| layer.mode != "add");
    for axes in layers.filter_map(|layer| layer.position.as_mut()?.axes.as_mut()) {
        let by = Elsewhere {
            to: &|p| p,
            still,
            off: 1e-5,
            round: |p| p,
        };
        *axes = axes_elsewhere(axes, &by);
    }
}

/// The same take somewhere else.
fn shifted(take: &Take, by: [f64; 3], round: fn([f64; 3]) -> [f64; 3]) -> Done<Take> {
    let mut new = vec![take.clone()];
    let rounding = Rounding {
        round,
        same: 1e-5,
        longer: 1.0,
        shifts: true,
        // An axis without keys stays where this one stands.
        stands: [[0.0; 3], by],
    };
    carried(&mut new, &|p| add(p, by), &rounding)?;
    Ok(new.swap_remove(0))
}

/// The path of a layer somewhere else, also when it only adds.
fn slid(layer: &Layer, by: [f64; 3]) -> Done<Layer> {
    let bare = Layer {
        mode: "over".into(),
        rig: None,
        ..layer.clone()
    };
    let bare = Take {
        layers: vec![bare],
        ..Take::default()
    };
    Ok(Layer {
        position: shifted(&bare, by, tidy)?.layers.swap_remove(0).position,
        ..layer.clone()
    })
}

/// Where a take has something that stands at `stands`, as far as that is seen.
fn seen_at(project: &Project, id: PlacementId, take: &Take, stands: [f64; 3], t: Time) -> [f64; 3] {
    let is = project.placements.get(&id);
    let now = is.map_or(Now { scene: t, own: t }, |(_, is)| Now::by(&is.clock, t));
    on_rig_at(project, id, &alone(id, that_count(take)), stands, now).unwrap_or(stands)
}

/// Moves all paths so that it begins where it stands.
fn starts_there(work: &Work, from: &Placement, to: &Placement, take: &mut Take, t: Time) -> Done {
    let stays = |layer: &Layer| {
        let base = layer.rig.iter().flat_map(|rig| &rig.base);
        base.into_iter().any(|part| part.p.is_some()) || follows(layer)
    };
    let goes = |layer: &Layer| !points(layer).is_empty() || layer.going().is_some();
    if by_hand(take).all(|layer| !goes(layer) && !stays(layer)) {
        return Ok(());
    }
    let wanted = *to.at.p.fixed().ok_or_else(not_fixed)?;
    if let [one] = &that_count(take).layers[..]
        && one.mode != "add"
        && one.weight == Value::Fixed(1.0)
        && one.rig.is_none()
        && !follows(one)
        && !points(one).is_empty()
    {
        let first = points(one).iter().position(|point| point.t.is_some());
        let first = first.unwrap_or(0);
        let mut new = shifted(take, subtract(wanted, points(one)[first].p), tidy)?;
        // To the last digit, also when that is no whole micrometer.
        let mut same = new.layers.iter_mut().filter(|layer| layer.id == one.id);
        let path = same.find_map(|layer| layer.position.as_mut()?.path.as_mut());
        path.into_iter()
            .for_each(|path| path.points[first].p = wanted);
        *take = new;
        return Ok(());
    }
    let seen = |take: &Take| seen_at(work.project, to.id, take, wanted, t);
    let count = that_count(take);
    let mut paths = count.layers.iter().filter(|one| goes(one));
    let adding = paths.clone().filter(|layer| layer.mode == "add");
    // Whether it always counts as much, how much it does, and which one it is.
    let adding = adding.filter_map(|layer| {
        let much = value_at(&layer.weight, t).filter(|much| *much > 1e-9)?;
        Some((layer.weight.fixed().is_some(), much, layer.id))
    });
    let adds = adding.max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let is_full = |layer: &Layer| layer.mode == "over" && layer.weight == Value::Fixed(1.0);
    if paths.next().is_some_and(is_full) || !adds.is_some_and(|(always, ..)| always) {
        // Where it is at first depends on each number alone. So two tries tell all there is.
        let (none, all) = (seen(take), seen(&shifted(take, [1.0; 3], |p| p)?));
        let one = |i: usize| {
            let (by, far) = (all[i] - none[i], wanted[i] - none[i]);
            // Along an axis without keys it is there already.
            let is_there = by.abs() <= 1e-9 && far.abs() <= 1e-9;
            is_there
                .then_some(0.0)
                .or((by.abs() > 1e-9).then(|| far / by))
        };
        if let (Some(x), Some(y), Some(z)) = (one(0), one(1), one(2)) {
            *take = shifted(take, [x, y, z], tidy)?;
            return Ok(());
        }
    }

    // It stands somewhere else, and one that adds takes away what is there at first without that.
    // When this one always counts as much, all goes the same way.
    let by = subtract(wanted, *from.at.p.fixed().ok_or_else(not_fixed)?);
    *take = shifted(take, by, tidy)?;
    let Some((_, much, which)) = adds else {
        return Ok(());
    };
    let rest = subtract(wanted, seen(take));
    let mut is_above = false;
    for layer in &mut take.layers {
        if layer.id == which {
            is_above = true;
            *layer = slid(layer, rest.map(|x| x / much))?;
        } else if is_above && layer.from == "hand" && layer.mode == "over" {
            // What covers it goes along with it.
            *layer = slid(layer, rest)?;
        }
        for part in layer.rig.iter_mut().flat_map(|rig| &mut rig.base) {
            part.p = part.p.map(|p| tidy(add(p, rest)));
        }
    }
    Ok(())
}

/// Says when it does not begin where it was wanted, or does not go the same way from there.
fn tell_of_start(
    work: &mut Work,
    [from, to]: [&Placement; 2],
    [old, new]: [&Take; 2],
    t: Time,
    keeps: bool,
) {
    let (Some(stood), Some(stands)) = (from.at.p.fixed(), to.at.p.fixed()) else {
        return;
    };
    let count = that_count(new);
    let goes = count.layers.iter().any(says_where);
    let has_rig = count.layers.iter().any(|layer| layer.rig.is_some());
    // Only when these change, more or less is seen of what covers and of what is below.
    let mut times = vec![t];
    for layer in &count.layers {
        if let Value::Keys(weight) = &layer.weight {
            times.extend(weight.keys.iter().map(|key| key.t));
        }
        let base = layer.rig.iter().flat_map(|rig| &rig.base);
        let spans = layer.position.iter().flat_map(|position| &position.spans);
        let spans = spans.map(|span| span.range);
        for during in base.filter_map(|part| part.range).chain(spans) {
            times.extend((!during.never_begins()).then_some(during.from));
            times.extend(during.end);
        }
    }
    let seen = |take: &Take, stands: [f64; 3], t| seen_at(work.project, to.id, take, stands, t);
    let differs = |a, b| length(subtract(a, b)) > 1e-4;
    let (began, begins) = (seen(old, *stood, t), seen(new, *stands, t));
    let says = if keeps {
        let same = from.parent == to.parent && stood == stands;
        let other = add(*stands, [1.0; 3]);
        let shows = |t: &Time| differs(seen(new, *stands, *t), seen(new, other, *t));
        (goes && !same && times.iter().any(shows)).then_some((
            "path",
            "it adds to where this stands, so it does not go where the other one goes",
        ))
    } else if !goes && !has_rig {
        None
    } else if differs(begins, *stands) {
        let what = if has_rig { "camera" } else { "path" };
        Some((what, "nothing in it can be moved so that it begins here"))
    } else {
        let way = |take, stands, first, t: &Time| subtract(seen(take, stands, *t), first);
        let other = |t: &Time| differs(way(old, *stood, began, t), way(new, *stands, begins, t));
        times.iter().any(other).then_some((
            "path",
            "how much of its layers is seen changes, so it begins here and then goes another way",
        ))
    };
    if let Some((what, why)) = says {
        work.left(to.id, what, why);
    }
}
