use std::collections::BTreeSet;

use kino_document::{
    Along, Change, Field, FilmId, Layer, LayerId, Motion, Pace, Path, Place, PlacementId, Point,
    PointId, SceneId, Shot, Step, Take, TakeId, range,
};
use kino_evaluate::{
    FilmFrames, SAME, corner_of, curves_of, handles_of, place_in_path, rests, scene_time,
    time_in_shot,
};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time, add, length, split, subtract, unit};

use super::placement::{POSITION, not_fixed};
use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::Refusal;
use crate::work::{Done, Work, there, tidy};

/// The points of a path in a layer.
fn points(layer: &Layer) -> &[Point] {
    let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
    path.map_or(&[], |path| &path.points)
}

/// Whether there is a path that says where the placement is, and not only by how much it
/// differs from another.
pub fn has_path(work: &Work, scene: SceneId, id: PlacementId) -> bool {
    let motion = work.project.motions.get(&(scene, id));
    let mut layers = motion.iter().flat_map(|m| &m.takes).flat_map(|t| &t.layers);
    layers.any(|layer| layer.mode == "over" && !points(layer).is_empty())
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
}

/// Changes where the points of all these paths are, and which way their handles go. What is up is
/// not calculated like the other directions. So a point whose handles would come out differently
/// now gets its old ones as its own, and the path keeps its shape. What is said in meters about
/// going along it gets longer with it.
pub fn carried(
    takes: &mut [Take],
    to: &dyn Fn([f64; 3]) -> [f64; 3],
    Rounding {
        round,
        same,
        longer,
    }: &Rounding,
) -> Done {
    let layers = takes.iter_mut().flat_map(|take| &mut take.layers);
    let turned = |p, handle| subtract(to(add(p, handle)), to(p));
    for layer in layers.filter(|layer| layer.mode == "over") {
        let facing = layer.facing.as_mut();
        let along = facing.and_then(|facing| facing.along.as_mut());
        if let Some(along) = along.filter(|_| *longer != 1.0) {
            along.reach *= longer;
            within(range::reach(along.reach))?;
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
            point.p = round(to(point.p));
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
) -> Done {
    let Some(motion) = work.project.motions.get(&(scene, id)) else {
        return Ok(());
    };
    let mut takes = motion.takes.clone();
    let rounding = Rounding {
        round: tidy,
        same: 1e-5,
        longer: 1.0,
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
        p: [f64; 3],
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
        name: String,
    }

    /// Takes away everything that moves something. It stands still from now on. Values that
    /// change with time go on doing that.
    Command "motion.clear" => clear, Delete, Quick, ["움직임 지우기", "Make it stand still"] when ["placement", "moves"],
    Clear {
        /// What stands still.
        placement: PlacementId,
        /// Where it stands, in meters. Without it where it stood before.
        p: Option<[f64; 3]>,
    }
}

fn clear(work: &mut Work, Clear { placement: id, p }: Clear) -> Done {
    let scene = work.placement(id)?.0;
    if let Some(motion) = work.project.motions.get(&(scene, id)) {
        let (at, mut takes) = (Place::Motion(scene, id), motion.takes.clone());
        let mut layers = takes.iter_mut().flat_map(|take| &mut take.layers);
        let changes = layers.any(|layer| !layer.channels.is_empty());
        for layer in takes.iter_mut().flat_map(|take| &mut take.layers) {
            (layer.position, layer.facing) = (None, None);
        }
        if changes {
            work.set(at, &[Step::Field("takes")], &takes)?;
        } else {
            work.delete(at)?;
        }
    }
    match p {
        Some(p) => work.set(Place::Placement(scene, id), &POSITION, &tidy(p)),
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

/// A moment of the scene, and what counts as the same one: all from the one to the other.
pub struct When {
    pub t: Time,
    same: [Time; 2],
    /// Where the shot on screen begins.
    start: Time,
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
/// was not made by hand. When the path goes on there to `p`, it goes straight through that point.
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
    let handle = Some(tidy(way.map(|x| -x * (length(far) / 3.0))));
    let corner = corner_of(points, end);
    for point in &mut points[corner] {
        if point.shape == "free" {
            *[&mut point.r#in, &mut point.out][out] = handle;
        }
    }
}

/// A point has a time already, and is moved, or it is a new one. Whatever stood still when the
/// shot on screen began still stands there then, so that no shot before it looks different.
fn set_point_at(work: &mut Work, args: SetPointAt) -> Done {
    let id = args.placement;
    let ask = Ask {
        scene: work.placement(id)?.0,
        id,
        p: tidy(args.p),
        when: When::of(work, args.t, args.film_t)?,
        take: args.take,
        layer: args.layer,
        point: args.point,
        first: args.start,
    };
    let (when, at) = (&ask.when, Place::Motion(ask.scene, id));
    let (t, start) = (when.t, when.start);

    let motion = work.project.motions.get(&(ask.scene, id));
    let mut new = New::of(motion);
    let spot = motion.and_then(Spot::of);
    let there = motion
        .zip(spot)
        .map_or(&[][..], |(it, spot)| spot.there(it));
    let timed = there.iter().enumerate();
    let timed: Vec<_> = timed
        .filter_map(|(index, point)| Some((index, point.t?, point.p)))
        .collect();
    let Some(spot) = spot.filter(|_| !timed.is_empty()) else {
        if when.is(start) {
            return work.set(Place::Placement(ask.scene, id), &POSITION, &ask.p);
        }
        return begin(work, &ask, new);
    };
    let nearest = (0..timed.len()).min_by_key(|i| timed[*i].1.flicks().abs_diff(t.flicks()));
    let nearest = nearest.filter(|i| when.is(timed[*i].1));
    let (mut points, mut fits) = (Vec::new(), there.to_vec());
    if let Some((moved, _, p)) = nearest.map(|i| timed[i]) {
        let rest = |after: usize| after + 1 < there.len() && rests(there, after, after + 1);
        let sides = moved.saturating_sub(1)..=moved;
        for after in sides.filter(|after| p != ask.p && rest(*after)) {
            fit(&mut fits, after, 0.0, p);
        }
    } else {
        let (index, u) = place_in_path(&work.project.settings.calc, there, t);
        points.push((index, new.point("point", ask.point, t, ask.p)?));
        if (1..there.len()).contains(&index) {
            fit(&mut fits, index - 1, u, ask.p);
        }
        // It goes on from where it stands by then: when the shot begins, or else at once.
        let stays = timed.iter().rfind(|(_, at, _)| *at < t);
        if let Some((index, at, _)) = stays.filter(|(index, ..)| stands(&there[*index], t)) {
            let still = !when.is(start) && earlier(start, t) && *at < start;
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
    if let Some((index, p)) = stood.filter(|_| beside && !when.is(start)) {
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
    widen(work, at, spot.take)
}

fn set_point_name(work: &mut Work, args: SetPointName) -> Done {
    let SetPointName {
        placement: id,
        point,
        name,
    } = args;
    let scene = work.placement(id)?.0;
    let motion = work.project.motions.get(&(scene, id));
    let found = motion.and_then(|motion| {
        let spot = Spot::of(motion)?;
        let index = spot.there(motion).iter().position(|one| one.id == point)?;
        Some((spot, index))
    });
    let (spot, index) = there(found, "point", point)?;
    let mut path = spot.points().to_vec();
    path.extend([Step::At(index), Step::Field("name")]);
    let (at, to) = (
        Place::Motion(scene, id),
        (!name.is_empty()).then(|| name.write()),
    );
    work.change(Change::Set { at, path, to })
}

/// Makes a path of two points, because one alone does not move anything: where it was when
/// the shot began, and the new one.
fn begin(work: &mut Work, ask: &Ask, mut new: New) -> Done {
    let placement = &work.placement(ask.id)?.1;
    let from = *placement.at.p.fixed().ok_or_else(not_fixed)?;
    let mut both = [
        new.point("start", ask.first, ask.when.start, from)?,
        new.point("point", ask.point, ask.when.t, ask.p)?,
    ];
    if both[1].t < both[0].t {
        both.swap(0, 1);
    }
    let at = Place::Motion(ask.scene, ask.id);
    let motion = work.project.motions.get(&(ask.scene, ask.id));
    let spot = motion.and_then(Spot::of);
    let there = motion
        .zip(spot)
        .map_or(&[][..], |(it, spot)| spot.there(it));
    let [early, late] = both;
    let range = [early.t, late.t].map(|t| t.unwrap_or(ask.when.t));
    let ends = (vec![early], vec![late]);
    let points = [ends.0, there.to_vec(), ends.1].concat();
    let entity = work.project.entities.get(&placement.entity);
    // A camera keeps looking where it looks.
    let turns = entity.is_none_or(|entity| entity.kind != "camera");
    if let Some(spot) = spot.filter(|spot| spot.layer.is_some()) {
        let layer = motion.and_then(|motion| spot.is(motion));
        // Up to now only its values changed, and nobody said which way it looks.
        let new = layer.is_some_and(|is| is.facing.is_none() && !is.channels.is_empty());
        work.set(at, &spot.points(), &points)?;
        if new && turns {
            let path = [&spot.layer()[..], &["facing", "along"].map(Step::Field)].concat();
            work.set(at, &path, &Along::default())?;
        }
        return widen(work, at, spot.take);
    }

    let mut layer = Layer::default();
    let path = &mut layer.position.get_or_insert_default().path;
    path.get_or_insert_default().points = points;
    if turns {
        layer.facing.get_or_insert_default().along = Some(Along::default());
    }
    add_layer(work, at, layer, range, new, (ask.take, ask.layer))
}

/// Puts a layer made by hand on top of the take that counts. What nothing moves yet gets a take
/// too, from the first of these moments to the second.
pub fn add_layer(
    work: &mut Work,
    at: Place,
    mut layer: Layer,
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
        let index = motion.takes[spot.take].layers.len();
        let (path, is) = (spot.layers().into(), layer.write());
        work.change(Change::Insert {
            at,
            path,
            index,
            is,
        })?;
        return widen(work, at, spot.take);
    }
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

fn seen<'a>(work: &'a Work) -> Option<&'a (FilmId, Shot)> {
    work.project.shots.get(&work.seen?)
}

/// The moment `t` of a scene. Half a frame before and after it is the same when a shot is on
/// screen, but never less than two points have to be apart.
fn when_in_scene(work: &Work, t: Time) -> Done<When> {
    let Some((film, shot)) = seen(work) else {
        let (same, start) = (around([t; 2], BRIEF), Time::default());
        return Ok(When { t, same, start });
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
    })
}

/// The take that counts, and the uppermost layer in it that was made by hand.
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

    fn layers(self) -> [Step; 3] {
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

/// Makes the take reach from its first point or key to its last one. It never gets shorter.
pub fn widen(work: &mut Work, at: Place, take: usize) -> Done {
    let Place::Motion(scene, id) = at else {
        return Ok(());
    };
    let motion = work.project.motions.get(&(scene, id));
    let Some((motion, spot)) = motion.and_then(|motion| Some((motion, Spot::of(motion)?))) else {
        return Ok(());
    };
    let [mut from, mut to] = motion.takes[take].range;
    for point in spot.there(motion) {
        if let (Some(t), Some(leaves)) = (point.t, point.leaves()) {
            (from, to) = (from.min(t), to.max(leaves));
        }
    }
    let channels = spot.is(motion).into_iter().flat_map(|is| &is.channels);
    for key in channels.flat_map(|channel| &channel.keys) {
        (from, to) = (from.min(key.t), to.max(key.t));
    }
    let path = [Step::Field("takes"), Step::At(take), Step::Field("range")];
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
