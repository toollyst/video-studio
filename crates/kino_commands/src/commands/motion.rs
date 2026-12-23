use std::collections::BTreeSet;

use kino_document::{
    Along, Change, Field, Layer, LayerId, Motion, Place, PlacementId, Point, PointId, SceneId,
    Step, Take, TakeId,
};
use kino_math::{FLICKS_PER_SECOND, Time};

use super::placement::{POSITION, not_fixed};
use crate::about::define;
use crate::args::missing;
use crate::envelope::Refusal;
use crate::work::{Done, Work, tidy};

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

/// Changes where the points of all these paths are.
pub fn carry(
    work: &mut Work,
    scene: SceneId,
    id: PlacementId,
    to: impl Fn([f64; 3]) -> [f64; 3],
) -> Done {
    let Some(motion) = work.project.motions.get(&(scene, id)) else {
        return Ok(());
    };
    let mut takes = motion.takes.clone();
    let layers = takes.iter_mut().flat_map(|take| &mut take.layers);
    let paths = layers
        .filter(|layer| layer.mode == "over")
        .filter_map(|layer| layer.position.as_mut()?.path.as_mut());
    for point in paths.flat_map(|path| &mut path.points) {
        point.p = tidy(to(point.p));
        if !point.p.iter().all(|x| x.is_finite()) {
            return Err(Refusal::range(
                "a point of its path would be endlessly far away",
            ));
        }
    }
    work.set(Place::Motion(scene, id), &[Step::Field("takes")], &takes)
}

define! {
    /// Says where something is at a moment. The first time this makes a path from where it
    /// stood when the shot on screen began.
    Command "motion.setPointAt" => set_point_at, Edit, Quick,
        ["이 순간에 여기", "At this moment it is here"],
    SetPointAt {
        /// What moves.
        placement: PlacementId,
        /// The moment of the scene.
        t: Time,
        /// Where it is then, in meters.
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

    /// Takes away everything that moves something. It stands still from now on.
    Command "motion.clear" => clear, Delete, Quick, ["움직임 지우기", "Make it stand still"],
    Clear {
        /// What stands still.
        placement: PlacementId,
        /// Where it stands, in meters. Without it where it stood before.
        p: Option<[f64; 3]>,
    }
}

fn clear(work: &mut Work, Clear { placement: id, p }: Clear) -> Done {
    let scene = work.placement(id)?.0;
    if work.project.motions.contains_key(&(scene, id)) {
        work.delete(Place::Motion(scene, id))?;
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
    t: Time,
    p: [f64; 3],
    /// Where the shot on screen begins.
    start: Time,
    take: Option<TakeId>,
    layer: Option<LayerId>,
    point: Option<PointId>,
    first: Option<PointId>,
}

fn set_point_at(work: &mut Work, args: SetPointAt) -> Done {
    let id = args.placement;
    let (start, near) = seen(work);
    let ask = Ask {
        scene: work.placement(id)?.0,
        id,
        t: args.t,
        p: tidy(args.p),
        start,
        take: args.take,
        layer: args.layer,
        point: args.point,
        first: args.start,
    };
    let (t, at) = (ask.t, Place::Motion(ask.scene, id));
    let same = |a: Time, b: Time| a.flicks().abs_diff(b.flicks()) <= near;

    let motion = work.project.motions.get(&(ask.scene, id));
    let mut new = New::of(motion);
    let spot = motion.and_then(Spot::of);
    let there = motion
        .zip(spot)
        .map_or(&[][..], |(it, spot)| spot.there(it));
    let timed = || {
        let all = there.iter().enumerate();
        all.filter_map(|(index, point)| Some((index, point.t?, point.p)))
    };
    let Some((spot, (_, earliest, from))) = spot.zip(timed().next()) else {
        if same(t, start) {
            return work.set(Place::Placement(ask.scene, id), &POSITION, &ask.p);
        }
        return begin(work, &ask, new);
    };
    let nearest = timed().min_by_key(|(_, is, _)| is.flicks().abs_diff(t.flicks()));
    if let Some((index, ..)) = nearest.filter(|(_, is, _)| same(*is, t)) {
        let mut path = spot.points().to_vec();
        path.extend([Step::At(index), Step::Field("p")]);
        work.set(at, &path, &ask.p)?;
        return widen(work, &ask, spot.take);
    }
    let mut points = vec![new.point("point", ask.point, t, ask.p)?];
    if t < earliest && start < earliest && !same(start, t) && !same(start, earliest) {
        // It stood where the path began. It still does, until it goes to the new point.
        points.push(new.point("start", ask.first, start, from)?);
        kino_math::sort_by(&mut points, |a, b| a.t.cmp(&b.t));
    }
    let next = timed().find(|(_, is, _)| *is > t);
    let index = next.map_or(there.len(), |(index, ..)| index);
    for (point, index) in points.into_iter().zip(index..) {
        let (path, is) = (spot.points().into(), point.write());
        work.change(Change::Insert {
            at,
            path,
            index,
            is,
        })?;
    }
    widen(work, &ask, spot.take)
}

/// Makes a path of two points, because one alone does not move anything: where it was when
/// the shot began, and the new one.
fn begin(work: &mut Work, ask: &Ask, mut new: New) -> Done {
    let placement = &work.placement(ask.id)?.1;
    let from = *placement.at.p.fixed().ok_or_else(not_fixed)?;
    let mut both = [
        new.point("start", ask.first, ask.start, from)?,
        new.point("point", ask.point, ask.t, ask.p)?,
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
    let range = [early.t, late.t].map(|t| t.unwrap_or(ask.t));
    let ends = (vec![early], vec![late]);
    let points = [ends.0, there.to_vec(), ends.1].concat();
    if let Some(spot) = spot.filter(|spot| spot.layer.is_some()) {
        work.set(at, &spot.points(), &points)?;
        return widen(work, ask, spot.take);
    }

    let mut layer = Layer {
        id: new.id("layer", ask.layer)?,
        ..Layer::default()
    };
    let path = &mut layer.position.get_or_insert_default().path;
    path.get_or_insert_default().points = points;
    let entity = work.project.entities.get(&placement.entity);
    // A camera keeps looking where it looks.
    if entity.is_none_or(|entity| entity.kind != "camera") {
        layer.facing.get_or_insert_default().along = Some(Along::default());
    }
    if let (Some(spot), Some(motion)) = (spot, motion) {
        let index = motion.takes[spot.take].layers.len();
        let (path, is) = (spot.layers().into(), layer.write());
        work.change(Change::Insert {
            at,
            path,
            index,
            is,
        })?;
        return widen(work, ask, spot.take);
    }
    let take = Take {
        id: new.id("take", ask.take)?,
        range,
        layers: vec![layer],
        ..Take::default()
    };
    if motion.is_some() {
        work.set(at, &[Step::Field("active")], &take.id)?;
        return work.set(at, &[Step::Field("takes")], &vec![take]);
    }
    let motion = Motion {
        placement: ask.id,
        active: Some(take.id),
        takes: vec![take],
        ..Motion::default()
    };
    work.create(at, &motion)
}

/// Where the shot on screen begins in its scene, and how far apart two moments may be to
/// count as the same: half a frame, or less than a millisecond when no shot is on screen.
fn seen(work: &Work) -> (Time, u64) {
    let shot = work.seen.and_then(|id| work.project.shots.get(&id));
    let Some((film, shot)) = shot else {
        return (Time::default(), FLICKS_PER_SECOND as u64 / 1000 - 1);
    };
    let start = shot.time.first().and_then(|span| span.t);
    let film = work.project.films.get(film);
    let [frames, seconds] = film.map_or([24, 1], |film| film.fps);
    let half = FLICKS_PER_SECOND as u64 * u64::from(seconds) / (2 * u64::from(frames));
    (start.unwrap_or_default(), half)
}

/// The take that counts, and the uppermost layer in it that was made by hand.
#[derive(Clone, Copy)]
struct Spot {
    take: usize,
    layer: Option<usize>,
}

impl Spot {
    fn of(motion: &Motion) -> Option<Self> {
        let (take, layer) = motion.hand_layer();
        take.map(|take| Self { take, layer })
    }

    /// The points that are there.
    fn there(self, motion: &Motion) -> &[Point] {
        let layers = &motion.takes[self.take].layers;
        self.layer.map_or(&[], |layer| points(&layers[layer]))
    }

    fn layers(self) -> [Step; 3] {
        [
            Step::Field("takes"),
            Step::At(self.take),
            Step::Field("layers"),
        ]
    }

    fn points(self) -> [Step; 7] {
        let [takes, take, layers] = self.layers();
        let layer = Step::At(self.layer.unwrap_or_default());
        let [position, path, points] = ["position", "path", "points"].map(Step::Field);
        [takes, take, layers, layer, position, path, points]
    }
}

/// Makes the take reach from its first point to its last one. It never gets shorter.
fn widen(work: &mut Work, ask: &Ask, take: usize) -> Done {
    let motion = work.project.motions.get(&(ask.scene, ask.id));
    let Some((motion, spot)) = motion.and_then(|motion| Some((motion, Spot::of(motion)?))) else {
        return Ok(());
    };
    let [mut from, mut to] = motion.takes[take].range;
    for t in spot.there(motion).iter().filter_map(|point| point.t) {
        (from, to) = (from.min(t), to.max(t));
    }
    let path = [Step::Field("takes"), Step::At(take), Step::Field("range")];
    work.set(Place::Motion(ask.scene, ask.id), &path, &[from, to])
}

/// Hands out the new ids. Those inside a motion only have to be different from each other.
struct New(BTreeSet<String>);

impl New {
    fn of(motion: Option<&Motion>) -> Self {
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

    fn id<T: ToString>(&mut self, name: &str, id: Option<T>) -> Done<T> {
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
