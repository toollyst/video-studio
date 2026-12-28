use std::collections::BTreeSet;

use kino_document::{
    Along, Axes, Change, Field, FilmId, Layer, LayerId, Motion, Pace, Path, Place, PlacementId,
    Point, PointId, SceneId, SeedId, Shot, Step, Take, TakeId, TurnAxes, range,
};
use kino_evaluate::{
    Elsewhere, FilmFrames, Kept, Now, Rests, SAME, axes_elsewhere, corner_of, curves_of,
    handles_of, is_alone, laid_at, place_for, place_in_path, rests, scene_time, time_in_shot,
    under_rig,
};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time, add, atan2, length, split, subtract, unit};

use super::early::{self, begins_here};
use super::follow::{all_of, pull, says_where};
use super::keys;
use super::placement::{DIRECTION, POSITION, not_fixed};
use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::{Code, Refusal};
use crate::names::Called;
use crate::work::{Done, Work, there, tidy};

/// The points of a path in a layer.
pub fn points(layer: &Layer) -> &[Point] {
    let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
    path.map_or(&[], |path| &path.points)
}

/// Whether a layer says where the placement is, or with `adds` also one that only says by how much
/// it differs from another, or something that a camera stands on.
pub fn has_path(work: &Work, scene: SceneId, id: PlacementId, adds: bool) -> bool {
    goes(work.project.motions.get(&(scene, id)), adds)
}

/// The same when only the motion is there.
pub fn goes(motion: Option<&Motion>, adds: bool) -> bool {
    let mut layers = motion.iter().flat_map(|m| &m.takes).flat_map(|t| &t.layers);
    let counts = |mode: &str| mode == "over" || adds && mode == "add";
    layers.any(|layer| layer.rig.is_some() || counts(&layer.mode) && says_where(layer))
}

/// A speed that can still be written down.
fn long(is: f64) -> Done<f64> {
    let why = || Refusal::range("it would be endlessly fast there");
    is.is_finite().then_some(is).ok_or_else(why)
}

/// How exact numbers are when a path is carried somewhere.
pub struct Rounding {
    pub round: fn([f64; 3]) -> [f64; 3],
    /// Handles that end no further apart than this are the same.
    pub same: f64,
    /// How many times as long everything gets by that.
    pub longer: f64,
    /// Whether all it does is to go somewhere else.
    pub shifts: bool,
    /// Where it stands without its layers, before and after that.
    pub stands: [[f64; 3]; 2],
}

/// Changes where the points of all these paths are, and which way their handles go. What is up is
/// not calculated like the other directions. So a point whose handles would come out differently
/// now gets its old ones as its own, and the path keeps its shape. What is said in meters about
/// going along it gets longer with it. How much a layer adds stays the same wherever that is, and
/// is only turned and stretched.
pub fn carried(
    takes: &mut [Take],
    to: &dyn Fn([f64; 3]) -> [f64; 3],
    Rounding {
        round,
        same,
        longer,
        shifts,
        stands,
    }: &Rounding,
) -> Done {
    let counts = |mode: &str| mode == "over" || mode == "add" && !shifts;
    let turned = |p, handle| subtract(to(add(p, handle)), to(p));
    // Under a camera, whatever its layer does to the ones below.
    let layers = takes.iter_mut().flat_map(|take| &mut take.layers);
    for rig in layers.filter_map(|layer| layer.rig.as_mut()) {
        for stay in rig.base.iter_mut().filter(|part| part.kind == "stay") {
            stay.p = stay.p.map(|p| round(to(p)));
        }
        if *shifts {
            continue;
        }
        let [x, _, z] = turned([0.0; 3], [0.0, 0.0, -1.0]);
        let aside = atan2(-x, -z).to_degrees();
        for arm in rig.arm.iter_mut().filter(|part| part.kind == "arm") {
            // Less is rounding.
            if aside.abs() > 1e-9 {
                *arm.values.entry("swing".into()).or_insert(0.0) += aside;
            }
            if let Some(length) = arm.values.get_mut("length").filter(|_| *longer != 1.0) {
                *length = long(*length * longer)?;
            }
        }
        for fix in &mut rig.fix {
            fix.p = fix.p.map(|p| round(turned([0.0; 3], p)));
        }
    }
    let layers = takes.iter_mut().flat_map(|take| &mut take.layers);
    for layer in layers.filter(|layer| counts(&layer.mode)) {
        let adds = layer.mode == "add";
        let facing = layer.facing.as_mut();
        let along = facing.and_then(|facing| facing.along.as_mut());
        if let Some(along) = along.filter(|_| *longer != 1.0) {
            along.reach *= longer;
            within(range::reach(along.reach))?;
        }
        for follow in all_of(layer) {
            let is_world = follow.target.placement.is_none();
            if !is_world {
                follow.most = follow.most.map(|most| long(most * longer)).transpose()?;
            }
            // Beside something it goes along with that, wherever it is seen from.
            follow.offset = match follow.offset {
                Some(p) if is_world => Some(round(to(p))),
                Some(way) if follow.side.is_empty() => Some(round(turned([0.0; 3], way))),
                other => other,
            };
        }
        let turned_alone = |p| turned([0.0; 3], p);
        if let Some(axes) = layer.position.as_mut().and_then(|is| is.axes.as_mut()) {
            // What adds begins at nothing, wherever that is.
            let (to, still): (&dyn Fn([f64; 3]) -> [f64; 3], _) = match adds {
                true => (&turned_alone, [[0.0; 3]; 2]),
                false => (to, *stands),
            };
            let (off, round) = (*same, *round);
            *axes = axes_elsewhere(
                axes,
                &Elsewhere {
                    to,
                    still,
                    off,
                    round,
                },
            );
        }
        let path = layer.position.as_mut().and_then(|is| is.path.as_mut());
        let Some(Path { points, .. }) = path else {
            continue;
        };
        let was = points.iter().zip(handles_of(points));
        let was = was.map(|(point, both)| both.map(|handle| turned(point.p, handle)));
        let was: Vec<_> = was.collect();
        for point in &mut *points {
            let handle = |handle| round(turned(point.p, handle));
            (point.r#in, point.out) = (point.r#in.map(handle), point.out.map(handle));
            point.p = round(match adds {
                true => turned([0.0; 3], point.p),
                false => to(point.p),
            });
            for pace in [&mut point.arrive, &mut point.leave] {
                if let Pace::Speed(speed) = pace {
                    *speed = long(*speed * longer)?;
                }
            }
            within(range::far(point))?;
        }
        let now = handles_of(points);
        for (point, both) in points.iter_mut().zip(was.into_iter().zip(now)) {
            let differs = |side: usize| length(subtract(both.0[side], both.1[side])) > *same;
            if point.shape == "auto" && (differs(0) || differs(1)) {
                point.shape = "free".into();
                [point.r#in, point.out] = both.0.map(|handle| Some(round(handle)));
                within(range::far(point))?;
            }
        }
    }
    Ok(())
}

/// The same for all paths of a placement, in whole micrometers.
pub fn carry(
    work: &mut Work,
    scene: SceneId,
    id: PlacementId,
    to: &dyn Fn([f64; 3]) -> [f64; 3],
    shifts: bool,
) -> Done {
    let Some(motion) = work.project.motions.get(&(scene, id)) else {
        return Ok(());
    };
    let mut takes = motion.takes.clone();
    let stands = work.placement(id)?.1.at.p.fixed().copied();
    let stands = stands.unwrap_or_default();
    let rounding = Rounding {
        round: tidy,
        same: 1e-5,
        longer: 1.0,
        shifts,
        stands: [stands, to(stands)],
    };
    carried(&mut takes, to, &rounding)?;
    work.set(Place::Motion(scene, id), &[Step::Field("takes")], &takes)
}

define! {
    /// Says where something is at a moment. The first time this makes a path from where it
    /// stood when the shot on screen began.
    Command "motion.setPointAt" => set_point_at, Edit, Quick,
        ["이 순간에 여기", "At this moment it is here"] when ["placement", "here"],
    SetPointAt {
        /// What moves.
        placement: PlacementId,
        /// The moment of the scene.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Where it is then, in meters. When it goes along with something else, as seen from there.
        /// The layer gets what it needs for that.
        p: [f64; 3],
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
        /// Needed when there is no point at this moment yet.
        point: Option<PointId> = new,
        /// Needed when the path begins earlier with this.
        start: Option<PointId> = new,
    }

    /// Gives a point of a path a name.
    Command "motion.setPointName" => set_point_name, Edit, Quick,
        ["지점 이름", "Name a point of a path"] when ["placement", "moves"],
    SetPointName {
        /// What moves.
        placement: PlacementId,
        /// The point.
        point: PointId,
        /// What it is called from now on. An empty text takes the name away.
        name: Called,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Takes away everything that moves something, and what turns it over time. It stands still
    /// from now on. Other values that change with time go on doing that.
    Command "motion.clear" => clear, Delete, Quick, ["움직임 지우기", "Make it stand still"] when ["placement", "moves"],
    Clear {
        /// What stands still.
        placement: PlacementId,
        /// `now` leaves it where it is seen at a moment, and turned like that. `start` is where it
        /// was placed, which is usual.
        keep: Option<String> where ["now", "start"],
        /// The moment of the scene, for `now`.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Instead of `keep` where it stands, in meters.
        p: Option<[f64; 3]>,
    }
}

/// Whether there is anything at all in a layer.
pub fn says_something(layer: &Layer) -> bool {
    layer.position.is_some()
        || layer.facing.is_some()
        || !layer.channels.is_empty()
        || layer.rig.is_some()
        || !layer.focus.is_empty()
        || !(layer.acts.is_empty() && layer.clips.is_empty())
        || !(layer.body.is_empty() && layer.face.is_empty())
}

fn clear(work: &mut Work, args: Clear) -> Done {
    let id = args.placement;
    let (scene, is) = work.placement(id)?;
    let (scene, q) = (*scene, is.at.q.fixed().copied());
    let mut stays = Rests {
        p: args.p.map(tidy),
        q: None,
    };
    match args.keep.as_deref() {
        Some(_) if args.p.is_some() => {
            return Err(Refusal::bad(
                "either \"keep\" or \"p\" says where it stands, not both",
            ));
        }
        Some("now") => {
            let t = When::of(work, args.t, args.film_t)?.t;
            let why = |why| Refusal::bad(format!("nobody knows where {id} is then: {why}"));
            let all = &mut Kept::default();
            stays = all.rests_at(work.project, id, t).map_err(why)?;
        }
        None | Some("start") => {}
        Some(other) => {
            return Err(Refusal::bad(format!("there is no \"{other}\"")).fix("now or start"));
        }
    }
    if let Some(motion) = work.project.motions.get(&(scene, id)) {
        let (at, mut takes) = (Place::Motion(scene, id), motion.takes.clone());
        let mut layers = takes.iter().flat_map(|take| &take.layers);
        if let Some(layer) = layers.find(|layer| layer.locked) {
            let why = format!("the layer \"{}\" of what moves {id} is locked", layer.name);
            return Err(Refusal::new(Code::Locked, why).fix("let it go first with layer.set"));
        }
        for take in &mut takes {
            for layer in &mut take.layers {
                (layer.position, layer.facing) = (None, None);
            }
            // One that is alone hides others, also when nothing is in it.
            take.layers
                .retain(|layer| layer.solo || says_something(layer));
        }
        let mut layers = takes.iter().flat_map(|take| &take.layers);
        if layers.any(says_something) {
            work.set(at, &[Step::Field("takes")], &takes)?;
        } else {
            work.delete(at)?;
        }
    }
    let at = Place::Placement(scene, id);
    if let Some(p) = stays.p {
        work.set(at, &POSITION, &p)?;
    }
    match q.zip(stays.q) {
        Some((q, new)) => work.set(at, &DIRECTION, &q.changed_to(new)),
        None => Ok(()),
    }
}

/// "At this moment it is here": what `motion.setPointAt` was asked for.
struct Ask {
    scene: SceneId,
    id: PlacementId,
    p: [f64; 3],
    when: When,
    take: Option<TakeId>,
    layer: Option<LayerId>,
    point: Option<PointId>,
    first: Option<PointId>,
}

/// A moment of the scene or of the own time of something, and what counts as the same one: all from
/// the one to the other.
pub struct When {
    pub t: Time,
    same: [Time; 2],
    /// Where the shot on screen begins.
    pub start: Time,
    /// The same moment without what lets it move only every so many frames.
    between: Time,
    /// Whether that time never goes on.
    still: bool,
    /// The moment of the scene that was said, if it was one.
    pub scene: Option<Time>,
}

impl When {
    /// Either the moment of the scene or that of the film.
    pub fn of(work: &Work, t: Option<Time>, film: Option<Time>) -> Done<Self> {
        match (film, t) {
            (Some(film), None) => when_in_film(work, film),
            (None, Some(t)) => when_in_scene(work, t),
            (None, None) => Err(missing("t")),
            _ => Err(Refusal::bad("either \"t\" or \"T\" says when, not both")),
        }
    }

    /// The same for a command that also takes the own time of something as it is written.
    pub fn said(work: &Work, id: PlacementId, all: [Option<Time>; 3]) -> Done<Self> {
        match all {
            [t, film, None] => Self::own(work, id, t, film),
            [None, None, Some(own)] => Ok(Self {
                scene: None,
                ..Self::brief(own)
            }),
            _ => Err(Refusal::bad(
                "either \"t\", \"T\" or \"own\" says when, and only one of them",
            )),
        }
    }

    /// A moment of its own time, and when that is in the scene, if ever.
    pub fn at(scene: Option<Time>, own: Time) -> Self {
        let is = Self::brief(own);
        Self { scene, ..is }
    }

    /// This moment, and what is less than two points have to be apart from it.
    fn brief(t: Time) -> Self {
        Self {
            t,
            same: around([t; 2], BRIEF),
            start: Time::default(),
            between: t,
            still: false,
            scene: Some(t),
        }
    }

    /// The same in the own time of something, which is where all that is said about it is written.
    pub fn own(work: &Work, id: PlacementId, t: Option<Time>, film: Option<Time>) -> Done<Self> {
        let when = Self::of(work, t, film)?;
        let clock = &work.placement(id)?.1.clock;
        if clock.is_usual() {
            return Ok(when);
        }
        let t = clock.own(when.t);
        // What it comes to within this frame. While it holds still it came there before.
        let late = when
            .t
            .flicks()
            .saturating_sub(clock.shown_at(when.t).flicks());
        let own = |t: Time, by: i64| {
            let t = t.flicks().saturating_sub(late).saturating_sub(by);
            clock.own_between(Time::from_flicks(t)).flicks()
        };
        let [from, until] = when.same;
        let (before, last) = (own(from, 1), own(until, 0));
        let came = match clock.runs_back() {
            true => [last, before.saturating_sub(1)],
            false => [before.saturating_add(1), last],
        };
        let brief = around([t; 2], BRIEF).map(Time::flicks);
        let same = [came[0].min(brief[0]), came[1].max(brief[1])];
        Ok(Self {
            t,
            same: same.map(Time::from_flicks),
            start: clock.own(when.start),
            between: clock.own_between(when.t),
            still: clock.stands_still(),
            scene: when.scene,
        })
    }

    /// Both of them.
    pub fn now(&self) -> Now {
        let scene = self.scene.unwrap_or(self.t);
        Now { scene, own: self.t }
    }

    /// For what is new at this moment, which nobody could place in a time that stands still.
    pub fn placed(&self) -> Done {
        if !self.still {
            return Ok(());
        }
        let why = "its clock stands still, so nothing can come at another moment of its own time";
        Err(Refusal::bad(why).fix("give it a \"rate\" first: clock.set"))
    }

    /// The same moment, also where it does not move because it only does every so many frames.
    pub fn in_between(&self) -> Self {
        let by = |t: Time| {
            let by = self.between.flicks().saturating_sub(self.t.flicks());
            Time::from_flicks(t.flicks().saturating_add(by))
        };
        Self {
            t: self.between,
            same: self.same.map(by),
            ..*self
        }
    }

    /// Where the shot on screen begins, when that is earlier. What is said for the first time is
    /// as it was then.
    pub fn begins(&self) -> Option<Self> {
        let earlier = !self.is(self.start) && earlier(self.start, self.t);
        earlier.then(|| Self::brief(self.start))
    }

    pub fn is(&self, t: Time) -> bool {
        (self.same[0]..=self.same[1]).contains(&t)
    }
}

/// Less than a millisecond apart is the same moment for everybody.
pub const BRIEF: i64 = FLICKS_PER_SECOND / 1000 - 1;

fn earlier(a: Time, b: Time) -> bool {
    a.flicks().saturating_add(BRIEF) < b.flicks()
}

fn around(t: [Time; 2], by: i64) -> [Time; 2] {
    let [from, to] = t.map(Time::flicks);
    [from.saturating_sub(by), to.saturating_add(by)].map(Time::from_flicks)
}

/// Handles that were made by hand do not know that the curve from `after` to the next point ends
/// or begins elsewhere now: at `p`, which was at `u` on it. They get shorter as that does, or
/// nobody would know why something goes too far and comes back. Those between two points at one
/// place did nothing up to now, and are taken away.
fn fit(points: &mut [Point], after: usize, u: f64, p: [f64; 3]) {
    let curve = curves_of(points, &handles_of(points))[after];
    let [[a, ab, _, middle], [_, _, cd, d]] = split(curve, u);
    let (next, rests) = (after + 1, rests(points, after, after + 1));
    let shorter = |end, handle| {
        let [was, is] = [middle, p].map(|p| length(subtract(p, end)));
        let by = if is < was { is / was } else { 1.0 };
        (!rests).then(|| tidy(subtract(handle, end).map(|x| x * by)))
    };
    let (before, behind) = (corner_of(points, after), corner_of(points, next));
    let free = |point: &&mut Point| point.shape == "free";
    for point in points[before.start..next].iter_mut().filter(free) {
        point.out = point.out.and(shorter(a, ab));
    }
    for point in points[next..behind.end].iter_mut().filter(free) {
        point.r#in = point.r#in.and(shorter(d, cd));
    }
}

/// Whether it is still there at `t`, which is after it came.
fn stands(point: &Point, t: Time) -> bool {
    let left = point.leaves().filter(|_| point.stay > Time::default());
    left.is_some_and(|left| !earlier(left, t))
}

/// At an end of a path nobody sees the handle that points away from it, so one without a length
/// was not made by hand. When the path goes on there to `p`, it goes straight through that point,
/// but never lower or higher than from there to `p`: what comes down to a floor stays on it.
fn go_on(points: &mut [Point], index: usize, p: [f64; 3]) {
    let Some(last) = points.len().checked_sub(1) else {
        return;
    };
    let (end, out) = match index {
        0 => (0, 0),
        _ if index > last => (last, 1),
        _ => return,
    };
    let away = |point: &Point| [point.r#in, point.out][out].unwrap_or_default();
    let [inside, far] = [handles_of(points)[end][1 - out], subtract(p, points[end].p)];
    let (Some(way), true) = (unit(inside), length(far) > SAME) else {
        return;
    };
    if points[end].shape != "free" || length(inside) <= SAME || length(away(&points[end])) > SAME {
        return;
    }
    let mut handle = way.map(|x| -x * (length(far) / 3.0));
    handle[1] = handle[1].clamp(far[1].min(0.0), far[1].max(0.0));
    let handle = Some(tidy(handle));
    let corner = corner_of(points, end);
    for point in &mut points[corner] {
        if point.shape == "free" {
            *[&mut point.r#in, &mut point.out][out] = handle;
        }
    }
}

/// Why a layer cannot do that.
pub fn no_use(what: &str) -> Refusal {
    let why = format!("whatever this layer says, {what} stays as it is at this moment");
    Refusal::bad(why).fix("turn the layer on, give it some weight, or choose another one")
}

/// What the layer has to say so that something is seen at `p`, also a camera on an arm.
pub fn says(
    work: &Work,
    id: PlacementId,
    layer: Option<&Layer>,
    now: Now,
    p: [f64; 3],
) -> Done<Place3> {
    let Some(layer) = layer else {
        return Ok(tidy(p));
    };
    let is = under(work, id, now.own, p, true)?;
    let is = place_for(work.project, id, layer.id, now, is).ok_or_else(|| no_use("its place"))?;
    // What lies on something else needs every digit to come out there.
    Ok(if is == p { tidy(p) } else { is })
}
type Place3 = [f64; 3];

/// Where it is without what a camera stands on, when it is seen at `p`.
fn under(work: &Work, id: PlacementId, t: Time, p: [f64; 3], moves: bool) -> Done<Place3> {
    let fix = "turn its dolly on, or take away where that stays: camera.setRig";
    let why = || Refusal::bad("what the camera stands on keeps it where it is now").fix(fix);
    under_rig(work.project, id, t, p, moves).ok_or_else(why)
}

/// A point has a time already, and is moved, or it is a new one. Whatever stood still when the
/// shot on screen began still stands there then, so that no shot before it looks different.
pub fn set_point_at(work: &mut Work, args: SetPointAt) -> Done {
    let id = args.placement;
    let mut ask = Ask {
        scene: work.placement(id)?.0,
        id,
        p: tidy(args.p),
        when: When::own(work, id, args.t, args.film_t)?,
        take: args.take,
        layer: args.layer,
        point: args.point,
        first: args.start,
    };
    let at = Place::Motion(ask.scene, id);
    let (t, start) = (ask.when.t, ask.when.start);

    let motion = work.project.motions.get(&(ask.scene, id));
    let spot = Spot::into(motion, args.into)?;
    let now = ask.when.now();
    let to = |work: &Work, layer: &Layer| says(work, id, Some(layer), now, args.p);
    if pull(work, (ask.scene, id), spot, now, to)? {
        return Ok(());
    }
    let motion = work.project.motions.get(&(ask.scene, id));
    let layer = motion.zip(spot).and_then(|(it, spot)| spot.is(it));
    if let Some((layer, spot)) = layer.filter(|layer| layer.going().is_some()).zip(spot) {
        let p = says(work, id, Some(layer), now, args.p)?;
        let layer = layer.clone();
        return keys::here(work, id, (&layer, spot), &ask.when, p);
    }
    let motion = work.project.motions.get(&(ask.scene, id));
    let mut new = New::of(motion);
    let layer = motion.zip(spot).and_then(|(it, spot)| spot.is(it));
    let there = layer.map_or(&[][..], points);
    let timed = there.iter().enumerate();
    let timed: Vec<_> = timed
        .filter_map(|(index, point)| Some((index, point.t?, point.p)))
        .collect();
    let nearest = (0..timed.len()).min_by_key(|i| timed[*i].1.flicks().abs_diff(t.flicks()));
    let nearest = nearest.filter(|i| ask.when.is(timed[*i].1));
    let alone = motion
        .zip(layer)
        .is_none_or(|(motion, layer)| is_alone(motion, layer));
    let Some(spot) = spot.filter(|_| !timed.is_empty()) else {
        if alone && ask.when.is(start) {
            let p = tidy(under(work, id, t, args.p, false)?);
            return work.set(Place::Placement(ask.scene, id), &POSITION, &p);
        }
        ask.p = says(work, id, layer, now, args.p)?;
        return begin(work, &ask, spot, new);
    };
    let own = nearest.map_or(t, |i| timed[i].1);
    ask.p = says(work, id, layer, Now { own, ..now }, args.p)?;
    let (mut points, mut fits) = (Vec::new(), there.to_vec());
    if let Some((moved, _, p)) = nearest.map(|i| timed[i]) {
        let rest = |after: usize| after + 1 < there.len() && rests(there, after, after + 1);
        let sides = moved.saturating_sub(1)..=moved;
        for after in sides.filter(|after| p != ask.p && rest(*after)) {
            fit(&mut fits, after, 0.0, p);
        }
    } else {
        ask.when.placed()?;
        let (index, u) = place_in_path(&work.project.settings.calc, there, t);
        points.push((index, new.point("point", ask.point, t, ask.p)?));
        if (1..there.len()).contains(&index) {
            fit(&mut fits, index - 1, u, ask.p);
        }
        // It goes on from where it stands by then: when the shot begins, or else at once.
        let stays = timed.iter().rfind(|(_, at, _)| *at < t);
        if let Some((index, at, _)) = stays.filter(|(index, ..)| stands(&there[*index], t)) {
            let still = !ask.when.is(start) && earlier(start, t) && *at < start;
            let until = if still { start } else { *at };
            fits[*index].stay = Time::from_flicks(until.flicks() - at.flicks());
        }
    }
    // Where it stood when the shot began, if it did and that would be another place now.
    let earlier_than = |t: Time| timed.iter().take_while(|one| earlier(one.1, t)).count();
    let next = earlier_than(start);
    let stood = match (next.checked_sub(1).map(|i| timed[i]), timed.get(next)) {
        (_, Some((_, first, _))) if !earlier(start, *first) => None,
        (None, Some((index, _, p))) if nearest.is_none() => Some((*index, *p)),
        (Some((index, ..)), _) if stands(&there[index], start) => None,
        (Some((index, _, p)), None) if nearest.is_none() => Some((index + 1, p)),
        (Some((index, _, p)), Some((later, ..))) if rests(there, index, *later) => {
            Some((index + 1, p))
        }
        _ => None,
    };
    let beside = nearest.map_or(earlier_than(t) == next, |i| i == next || i + 1 == next);
    if let Some((index, p)) = stood.filter(|_| beside && !ask.when.is(start)) {
        // Of a scene that runs backwards one sees the new place before that.
        let index = points
            .first()
            .map_or(index, |(new, _)| if start < t { index } else { *new });
        points.push((index, new.point("start", ask.first, start, p)?));
    }
    if let [(index, new)] = &points[..] {
        go_on(&mut fits, *index, new.p);
    }
    let fits = fits.into_iter().enumerate();
    let fits: Vec<_> = fits.filter(|(at, point)| *point != there[*at]).collect();
    kino_math::sort_by(&mut points, |a, b| a.1.t.cmp(&b.1.t));
    for (index, point) in fits {
        let path = [&spot.points()[..], &[Step::At(index)]].concat();
        work.set(at, &path, &point)?;
    }
    if let Some(moved) = nearest {
        let mut path = spot.points().to_vec();
        path.extend([Step::At(timed[moved].0), Step::Field("p")]);
        work.set(at, &path, &ask.p)?;
    }
    for (before, (index, point)) in points.into_iter().enumerate() {
        let (path, is) = (spot.points().into(), point.write());
        let index = index + before;
        work.change(Change::Insert {
            at,
            path,
            index,
            is,
        })?;
    }
    widen(work, at, spot)
}

fn set_point_name(work: &mut Work, args: SetPointName) -> Done {
    let SetPointName {
        placement: id,
        point,
        name,
        into,
    } = args;
    let scene = work.placement(id)?.0;
    let motion = work.project.motions.get(&(scene, id));
    let spot = Spot::into(motion, into)?;
    let found = motion.zip(spot).and_then(|(motion, spot)| {
        let index = spot.there(motion).iter().position(|one| one.id == point)?;
        Some((spot, index))
    });
    let (spot, index) = there(found, "point", point)?;
    let mut path = spot.points().to_vec();
    path.extend([Step::At(index), Step::Field("name")]);
    let (at, to) = (
        Place::Motion(scene, id),
        (!name.0.is_empty()).then(|| name.0.write()),
    );
    work.change(Change::Set { at, path, to })
}

/// Makes a path that begins at `now` where it stands then and comes to `p` a moment later.
pub fn begin_at(
    work: &mut Work,
    (scene, id): (SceneId, PlacementId),
    spot: Option<Spot>,
    (now, p): (&When, [f64; 3]),
    seed: SeedId,
) -> Done {
    let motion = work.project.motions.get(&(scene, id));
    let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
    let back = work.placement(id)?.1.clock.runs_back();
    let later = if back { -2 } else { 2 } * (BRIEF + 1);
    let when = When {
        start: now.t,
        ..When::brief(Time::from_flicks(now.t.flicks().saturating_add(later)))
    };
    let ask = Ask {
        scene,
        id,
        p: says(work, id, layer, now.now(), p)?,
        when,
        take: TakeId::parse(&seed.nth(0, "tk")),
        layer: LayerId::parse(&seed.nth(1, "ly")),
        point: PointId::parse(&seed.nth(2, "pt")),
        first: PointId::parse(&seed.nth(3, "pt")),
    };
    begin(work, &ask, spot, New::of(motion))
}

/// Makes a path of two points, because one alone does not move anything: where it was when
/// the shot began, and the new one. What lies on something else needs only the new one then.
fn begin(work: &mut Work, ask: &Ask, spot: Option<Spot>, mut new: New) -> Done {
    ask.when.placed()?;
    let placement = &work.placement(ask.id)?.1;
    let motion = work.project.motions.get(&(ask.scene, ask.id));
    let spot = spot.filter(|spot| spot.layer.is_some());
    let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
    let alone = motion
        .zip(layer)
        .is_none_or(|(motion, layer)| is_alone(motion, layer));
    let from = match (layer, motion) {
        // It did nothing up to now.
        (Some(layer), _) if layer.mode == "add" => [0.0; 3],
        (Some(layer), Some(motion)) if !alone => {
            let below = placement.at.p.fixed().copied();
            let start = Now::by(&placement.clock, ask.when.start);
            let was = laid_at(work.project, ask.id, motion, below, start).or(below);
            let was = was.ok_or_else(not_fixed)?;
            place_for(work.project, ask.id, layer.id, start, was).unwrap_or(was)
        }
        _ => *placement.at.p.fixed().ok_or_else(not_fixed)?,
    };
    let last = new.point("point", ask.point, ask.when.t, ask.p)?;
    let mut both = vec![last];
    if !ask.when.is(ask.when.start) {
        both.insert(0, new.point("start", ask.first, ask.when.start, from)?);
    }
    kino_math::sort_by(&mut both, |a, b| a.t.cmp(&b.t));
    let at = Place::Motion(ask.scene, ask.id);
    let there = layer.map_or(&[][..], points);
    let range = [both.first(), both.last()].map(|one| one.and_then(|one| one.t));
    let range = range.map(|t| t.unwrap_or(ask.when.t));
    let late = both.split_off(1);
    let points = [both, there.to_vec(), late].concat();
    let entity = work.project.entities.get(&placement.entity);
    // A camera keeps looking where it looks.
    let turns = alone && entity.is_none_or(|entity| entity.kind != "camera");
    if let Some(spot) = spot {
        // Up to now only its values changed, and nobody said which way it looks.
        let new = layer.is_some_and(|is| is.facing.is_none() && !is.channels.is_empty());
        work.set(at, &spot.points(), &points)?;
        if new && turns {
            let path = [&spot.layer()[..], &["facing", "along"].map(Step::Field)].concat();
            work.set(at, &path, &Along::default())?;
            let early = begins_here(work, ask.id, &points);
            early::say(work, at, spot, early.as_ref())?;
        }
        return widen(work, at, spot);
    }

    let mut layer = Layer::default();
    let path = &mut layer.position.get_or_insert_default().path;
    let path = path.get_or_insert_default();
    if turns {
        path.early = begins_here(work, ask.id, &points);
    }
    path.points = points;
    if turns {
        layer.facing.get_or_insert_default().along = Some(Along::default());
    }
    add_layer(work, at, layer, None, range, new, (ask.take, ask.layer))
}

/// Puts a layer made by hand into the take that counts, on top without an `index`. What nothing
/// moves yet gets a take too, from the first of these moments to the second.
pub fn add_layer(
    work: &mut Work,
    at: Place,
    mut layer: Layer,
    index: Option<i64>,
    range: [Time; 2],
    mut new: New,
    (take, id): (Option<TakeId>, Option<LayerId>),
) -> Done {
    let Place::Motion(scene, placement) = at else {
        return Ok(());
    };
    layer.id = new.id("layer", id)?;
    let motion = work.project.motions.get(&(scene, placement));
    if let Some((spot, motion)) = motion.and_then(|motion| Some((Spot::of(motion)?, motion))) {
        let most = motion.takes[spot.take].layers.len();
        let index = index.map_or(Ok(most), |index| place_among(index, most))?;
        let (path, is) = (spot.layers().into(), layer.write());
        work.change(Change::Insert {
            at,
            path,
            index,
            is,
        })?;
        let layer = Some(index);
        return widen(work, at, Spot { layer, ..spot });
    }
    index.map_or(Ok(0), |index| place_among(index, 0))?;
    let take = Take {
        id: new.id("take", take)?,
        range,
        layers: vec![layer],
        ..Take::default()
    };
    if motion.is_some() {
        work.set(at, &[Step::Field("active")], &take.id)?;
        return work.set(at, &[Step::Field("takes")], &vec![take]);
    }
    let motion = Motion {
        placement,
        active: Some(take.id),
        takes: vec![take],
        ..Motion::default()
    };
    work.create(at, &motion)
}

/// A number from 0 to `most`: where a layer comes to lie among the others.
pub fn place_among(index: i64, most: usize) -> Done<usize> {
    let why = || Refusal::range(format!("\"index\" is from 0 to {most}"));
    let index = usize::try_from(index).ok().filter(|index| *index <= most);
    index.ok_or_else(why)
}

fn seen<'a>(work: &'a Work) -> Option<&'a (FilmId, Shot)> {
    work.project.shots.get(&work.seen?)
}

/// The moment `t` of a scene. Half a frame before and after it is the same when a shot is on
/// screen, but never less than two points have to be apart.
fn when_in_scene(work: &Work, t: Time) -> Done<When> {
    let Some((film, shot)) = seen(work) else {
        return Ok(When::brief(t));
    };
    let [frames, seconds] = work
        .project
        .films
        .get(film)
        .map_or([24, 1], |film| film.fps);
    let rate = FrameRate::new(frames, seconds);
    let rate = rate.ok_or_else(|| Refusal::bad("a film cannot have 0 frames per second"))?;
    Ok(When {
        t,
        same: around([t; 2], rate.share(0.5).flicks().max(BRIEF)),
        start: scene_time(shot, Time::default()),
        ..When::brief(t)
    })
}

/// The moment `film` of a film, as the shot on screen shows it, also where another shot is by
/// then. The same is what one would see in this frame: that is little of the scene when it runs
/// slowly, and nothing when it stands still.
fn when_in_film(work: &Work, film: Time) -> Done<When> {
    let why = || Refusal::bad("\"T\" is a moment of a film").fix("say in \"seenShot\" which shot");
    let (id, shot) = seen(work).ok_or_else(why)?;
    let frames = FilmFrames::of(work.project, *id).map_err(Refusal::bad)?;
    let first = frames.shots.iter().find(|one| Some(one.shot) == work.seen);
    let first = first.ok_or_else(|| Refusal::bad("this shot is not in its film now"))?;
    let k = frames.rate.nearest_frame(film).saturating_sub(first.first);
    let at = |k, shutter| scene_time(shot, time_in_shot(frames.rate, k, shutter));
    let (a, t, b) = (at(k, -0.5), at(k, 0.0), at(k, 0.5));
    Ok(When {
        t,
        same: around([a.min(b).min(t), a.max(b).max(t)], BRIEF),
        start: scene_time(shot, Time::default()),
        ..When::brief(t)
    })
}

/// The take that counts, and a layer in it: the one that is meant, or the uppermost that was made
/// by hand.
#[derive(Clone, Copy)]
pub struct Spot {
    pub take: usize,
    layer: Option<usize>,
}

impl Spot {
    pub fn of(motion: &Motion) -> Option<Self> {
        let (take, layer) = motion.hand_layer();
        take.map(|take| Self { take, layer })
    }

    /// The layer `into`, when somebody says which one.
    pub fn into(motion: Option<&Motion>, into: Option<LayerId>) -> Done<Option<Self>> {
        let Some(id) = into else {
            return Ok(motion.and_then(Self::of));
        };
        let layers = motion.map_or(&[][..], Motion::layers);
        let layer = layers.iter().position(|layer| layer.id == id);
        let layer = Some(there(layer, "layer", id)?);
        if layer.is_some_and(|layer| layers[layer].from != "hand") {
            return Err(Refusal::bad("this layer was not made by hand").fix("choose another one"));
        }
        let spot = motion.and_then(Self::of);
        Ok(spot.map(|spot| Self { layer, ..spot }))
    }

    /// All layers of the take that counts.
    pub fn all(motion: &Motion) -> impl Iterator<Item = Self> {
        let layers = 0..motion.layers().len();
        let take = motion.hand_layer().0.unwrap_or_default();
        layers.map(move |layer| Self {
            take,
            layer: Some(layer),
        })
    }

    /// Every layer of every take.
    pub fn every(motion: &Motion) -> impl Iterator<Item = Self> {
        let takes = motion.takes.iter().enumerate();
        takes.flat_map(|(take, is)| {
            let layers = 0..is.layers.len();
            layers.map(move |layer| Self {
                take,
                layer: Some(layer),
            })
        })
    }

    /// The number of the layer in its take.
    pub fn number(self) -> usize {
        self.layer.unwrap_or_default()
    }

    /// The points that are there.
    pub fn there(self, motion: &Motion) -> &[Point] {
        let layers = &motion.takes[self.take].layers;
        self.layer.map_or(&[], |layer| points(&layers[layer]))
    }

    /// The layer that counts, if there is one.
    pub fn is(self, motion: &Motion) -> Option<&Layer> {
        motion.takes[self.take].layers.get(self.layer?)
    }

    /// The way to that layer.
    pub fn layer(self) -> [Step; 4] {
        let [takes, take, layers] = self.layers();
        [
            takes,
            take,
            layers,
            Step::At(self.layer.unwrap_or_default()),
        ]
    }

    /// The way to all layers of the take.
    pub fn layers(self) -> [Step; 3] {
        [
            Step::Field("takes"),
            Step::At(self.take),
            Step::Field("layers"),
        ]
    }

    pub fn points(self) -> [Step; 7] {
        let [takes, take, layers, layer] = self.layer();
        let [position, path, points] = ["position", "path", "points"].map(Step::Field);
        [takes, take, layers, layer, position, path, points]
    }
}

/// Makes the take reach from the first point or key of a layer to its last one. It never gets
/// shorter.
pub fn widen(work: &mut Work, at: Place, spot: Spot) -> Done {
    let Place::Motion(scene, id) = at else {
        return Ok(());
    };
    let motion = work.project.motions.get(&(scene, id));
    let Some(motion) = motion else {
        return Ok(());
    };
    let [mut from, mut to] = motion.takes[spot.take].range;
    for point in spot.there(motion) {
        if let (Some(t), Some(leaves)) = (point.t, point.leaves()) {
            (from, to) = (from.min(t), to.max(leaves));
        }
    }
    let channels = spot.is(motion).into_iter().flat_map(|is| &is.channels);
    let keys = channels.flat_map(|channel| &channel.keys).map(|key| key.t);
    let angles = spot.is(motion).and_then(Layer::turning);
    let going = spot.is(motion).and_then(Layer::going);
    let keys = keys.chain(going.into_iter().flat_map(Axes::moments));
    for t in keys.chain(angles.into_iter().flat_map(TurnAxes::moments)) {
        (from, to) = (from.min(t), to.max(t));
    }
    let path = [
        Step::Field("takes"),
        Step::At(spot.take),
        Step::Field("range"),
    ];
    work.set(at, &path, &[from, to])
}

/// Hands out the new ids. Those inside a motion only have to be different from each other.
pub struct New(BTreeSet<String>);

impl New {
    pub fn of(motion: Option<&Motion>) -> Self {
        let mut used = BTreeSet::new();
        for take in motion.iter().flat_map(|motion| &motion.takes) {
            used.insert(take.id.to_string());
            for layer in &take.layers {
                used.insert(layer.id.to_string());
                used.extend(points(layer).iter().map(|point| point.id.to_string()));
            }
        }
        Self(used)
    }

    pub fn id<T: ToString>(&mut self, name: &str, id: Option<T>) -> Done<T> {
        let id = id.ok_or_else(|| missing(name).fix("it is the id of something new"))?;
        let text = id.to_string();
        if self.0.insert(text.clone()) {
            Ok(id)
        } else {
            Err(Refusal::bad(format!("{text} is already used")))
        }
    }

    fn point(&mut self, name: &str, id: Option<PointId>, t: Time, p: [f64; 3]) -> Done<Point> {
        Ok(Point {
            id: self.id(name, id)?,
            p,
            t: Some(t),
            ..Point::default()
        })
    }
}
