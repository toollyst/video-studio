//! Turning and sizing by so much, which is what a hand does with the rings and squares.

use kino_document::{
    Field, Is, Json, LayerId, Place, Placement, PlacementId, PointId, Project, SceneId, ShotId,
    TakeId, Turn, TurnAxes, Value,
};
use kino_evaluate::{Frame, Kept, angle_hidden, angles_of, apply, layer_of, said, undone, volume};
use kino_math::{AxisOrder, Quat, Time, add, dot, length, subtract, unit};

use super::facing::{SetFacing, set_facing};
use super::keys::{Ids, has_keys, say_value};
use super::motion::{SetPointAt, When, goes, has_path, set_point_at};
use super::parent::moment;
use super::placement::{DIRECTION, Move, Rotate, SIZE, go_to, not_fixed, rotate, size};
use super::turning::too_far;
use crate::about::define;
use crate::envelope::Refusal;
use crate::others::TurningOf;
use crate::work::{Done, Work};

define! {
    /// Turns something by so many degrees: around one of its own axes, or around a direction of
    /// the world. What moves, or is turned over time, is only turned otherwise at this moment.
    Command "placement.turnBy" => turn_by, Edit, Quick, ["이만큼 돌리기", "Turn by"] when ["placement"],
    TurnBy {
        /// What is turned.
        placement: PlacementId,
        /// By how many degrees, counterclockwise for whom the axis points at. It can be more than
        /// once around.
        by: f64 => ["15"],
        /// The one of its three angles that changes. Then the two others stay as they are.
        axis: Option<String> where ["x", "y", "z"],
        /// Instead of `axis` a direction of the world.
        around: Option<[f64; 3]> => ["[0,1,0]"],
        /// Only with `around`: the place in the world around which it goes too, in meters.
        /// Without it, it stays where it is.
        about: Option<[f64; 3]>,
        /// Whether all of its path and of how it is turned over time comes along.
        whole: Option<bool>,
        /// Whether something that looks where its path goes, or at something else, is turned by
        /// hand from now on. It begins as it is turned at this moment.
        by_hand as "byHand": Option<bool>,
        /// The moment of the scene. Needed when it moves or is turned over time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
        /// Needed when it goes to another place and there is no point at this moment yet.
        point: Option<PointId> = new,
        /// Needed when the path begins earlier with this.
        start: Option<PointId> = new,
    }

    /// Makes something so many times as large as it is, in all directions or in one.
    Command "placement.growBy" => grow_by, Edit, Quick, ["이만큼 키우기", "Size by"] when ["placement"],
    GrowBy {
        /// What gets another size.
        placement: PlacementId,
        /// So many times, more than 0.
        by: f64 => ["2"],
        /// Only in one direction: the one of its own axes that is the nearest to this direction
        /// of the world.
        along: Option<[f64; 3]>,
        /// The place in the world from which it goes away by as much, in meters. Without it, it
        /// stays where it is.
        about: Option<[f64; 3]>,
        /// The moment of the scene. Needed when it moves or its size changes with time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
        /// Needed when it goes to another place and there is no point at this moment yet.
        point: Option<PointId> = new,
        /// Needed when the path begins earlier with this.
        start: Option<PointId> = new,
    }
}

/// Something at a moment: where, and what it goes along with.
pub struct Now {
    pub scene: SceneId,
    pub id: PlacementId,
    pub t: Time,
    p: [f64; 3],
    within: Option<Frame>,
    /// How it is turned as seen from there.
    q: Quat,
}

impl Now {
    pub fn of(work: &Work, id: PlacementId, t: Option<Time>, film: Option<Time>) -> Done<Self> {
        Self::at(work.project, id, work.seen, moment(work, t, film)?)
    }

    fn at(project: &Project, id: PlacementId, shot: Option<ShotId>, t: Time) -> Done<Self> {
        let (scene, is) = there(project, id)?;
        let shot = shot.and_then(|shot| project.shots.get(&shot));
        let shot = shot.filter(|(_, shot)| shot.scene == Some(*scene));
        let mut kept = Kept::default();
        let (kept, seen) = kept.in_shot(project, shot.map(|(_, shot)| shot.id));
        let why = |why| Refusal::bad(format!("nobody knows where {id} is then: {why}"));
        let is_at = kept.whereabouts(seen, id, t).map_err(why)?;
        let q = kept.rests_at(seen, id, t).map_err(why)?.q;
        let own = is.at.q.fixed().ok_or_else(not_fixed)?;
        Ok(Self {
            scene: *scene,
            id,
            t,
            p: is_at.p,
            within: is_at.within,
            q: q.unwrap_or(Quat(own.q())),
        })
    }

    /// A direction of the world as seen from what it goes along with, and on which side of a
    /// mirror that is: 1, or -1.
    fn inside(&self, way: [f64; 3]) -> Done<([f64; 3], f64)> {
        let Some(frame) = self.within else {
            return Ok((long(way)?, 1.0));
        };
        let axes = frame.axes();
        let back = undone(&axes).ok_or_else(flat)?;
        let way = long(apply(&back, way))?;
        Ok((way, volume(axes).signum()))
    }

    /// A place of the world as seen from there.
    fn place(&self, p: [f64; 3]) -> Done<[f64; 3]> {
        let Some(frame) = self.within else {
            return Ok(p);
        };
        let back = undone(&frame.axes()).ok_or_else(flat)?;
        Ok(apply(&back, subtract(p, frame.p)))
    }

    /// Goes where `to` says that this place of the world is then: at this moment, or with all of
    /// its path.
    pub fn go(
        &self,
        work: &mut Work,
        to: &dyn Fn([f64; 3]) -> [f64; 3],
        whole: bool,
        ids: Ids,
    ) -> Done {
        let (scene, id) = (self.scene, self.id);
        if whole || !has_path(work, scene, id, true) {
            let p = *work.placement(id)?.1.at.p.fixed().ok_or_else(not_fixed)?;
            let p = to(self.within.map_or(p, |frame| frame.place(p)));
            let p = self.place(p)?;
            return go_to(work, Move { placement: id, p });
        }
        let p = to(self.p);
        if length(subtract(p, self.p)) < 1e-6 {
            return Ok(());
        }
        let args = SetPointAt {
            placement: id,
            t: Some(self.t),
            film_t: None,
            p: self.place(p)?,
            into: ids.into,
            take: ids.take,
            layer: ids.layer,
            point: ids.point,
            start: ids.start,
        };
        set_point_at(work, args)
    }
}

fn there(project: &Project, id: PlacementId) -> Done<&(SceneId, Placement)> {
    let is = project.placements.get(&id);
    is.ok_or_else(|| Refusal::unknown(format!("there is no placement {id}")))
}

fn no_length() -> Refusal {
    Refusal::range("a direction needs a length")
}

fn long(way: [f64; 3]) -> Done<[f64; 3]> {
    unit(way).ok_or_else(no_length)
}

fn flat() -> Refusal {
    Refusal::bad("what it goes along with has no size then")
}

/// What is so little that it only comes from rounding.
const NOTHING: f64 = 1e-9;

fn tidy(e: f64) -> f64 {
    (e * 1e9).round() / 1e9
}

/// The three angles at a moment of its own time, as the layer into which a hand goes says them,
/// and their order.
fn angles_at(project: &Project, id: PlacementId, own: Time, into: Option<LayerId>) -> Done<Angles> {
    let mut e = [0.0; 3];
    for (axis, field) in FIELDS.iter().enumerate() {
        let is = said(project, id, field, own, into, false).ok_or_else(not_fixed)?;
        e[axis] = is.value().1.to()?;
    }
    let (scene, _) = there(project, id)?;
    let motion = project.motions.get(&(*scene, id));
    let layer = motion.and_then(|motion| layer_of(motion, into));
    let turning = layer.and_then(|layer| layer.turning());
    let still = angles_of(project, id, None).ok_or_else(not_fixed)?;
    Ok((e, turning.map_or(still.1, |axes| axes.order)))
}

type Angles = ([f64; 3], AxisOrder);

const FIELDS: [&str; 3] = ["turn.x", "turn.y", "turn.z"];

pub fn turn_by(work: &mut Work, args: TurnBy) -> Done {
    turned_by(work, args, false)
}

/// With `every`, an angle that stays as it is gets a key at this moment too when others do, so
/// that all of the picture is held then.
pub fn turned_by(work: &mut Work, args: TurnBy, every: bool) -> Done {
    let id = args.placement;
    let axis = match (args.axis.as_deref(), args.around) {
        (Some(name), None) => {
            let axis = ["x", "y", "z"].iter().position(|one| *one == name);
            Some(axis.ok_or_else(|| Refusal::bad(format!("there is no axis \"{name}\"")))?)
        }
        (None, Some(_)) => None,
        _ => {
            let why = "either \"axis\" or \"around\" says around what, and only one of them";
            return Err(Refusal::bad(why));
        }
    };
    if axis.is_some() && args.about.is_some() {
        return Err(Refusal::bad("\"about\" is only for \"around\""));
    }
    if args.by.abs() > TurnAxes::FAR {
        return Err(too_far());
    }
    let now = Now::of(work, id, args.t, args.film_t)?;
    let own = work.placement(id)?.1.clock.own(now.t);
    let whole = args.whole == Some(true);
    let ids = Ids {
        into: args.into,
        take: args.take,
        layer: args.layer,
        point: args.point,
        start: args.start,
    };

    let mut why = hidden(work.project, id, own, args.into);
    if why.is_some() && args.by_hand == Some(true) {
        let args = SetFacing::stand(id, args.into);
        set_facing(work, args)?;
        let at = Place::Placement(now.scene, id);
        let old = *work.placement(id)?.1.at.q.fixed().ok_or_else(not_fixed)?;
        work.set(at, &DIRECTION, &old.changed_to(now.q))?;
        // What it said about its angles over time before that counts again.
        why = None;
    }

    if let (Some(about), Some(around)) = (args.about, args.around) {
        let turn = Quat::about(around, args.by.to_radians()).ok_or_else(no_length)?;
        let to = |p| add(about, turn.turn(subtract(p, about)));
        now.go(work, &to, whole, ids)?;
    }
    if let Some(why) = why.filter(|_| !whole) {
        work.left(
            id,
            "turn",
            format!("{why}, and \"byHand\" turns it by hand from now on"),
        );
        return Ok(());
    }

    let mut turns = false;
    for field in FIELDS {
        turns |= has_keys(work, id, field, args.into)?;
    }
    let keyed = !whole && (turns || has_path(work, now.scene, id, true));
    let still = angles_of(work.project, id, None).ok_or_else(not_fixed)?;
    let said = if keyed {
        angles_at(work.project, id, own, args.into)?
    } else {
        still
    };
    // Turned by hand since just now it begins as it was seen, whatever its keys said.
    let (is, order) = match args.by_hand {
        Some(true) if keyed => (said.1.near(now.q, said.0), said.1),
        _ => said,
    };
    let mut to = is;
    if let Some(axis) = axis {
        to[axis] = tidy(is[axis] + args.by);
    } else if let Some(around) = args.around {
        let (way, side) = now.inside(around)?;
        to = turned(order, is, way, args.by * side)?;
    }
    if to.iter().any(|angle| angle.abs() > TurnAxes::FAR) {
        return Err(too_far());
    }
    if !keyed {
        let turned = Rotate {
            placement: id,
            q: None,
            e: Some(to),
            order: Some(order.name().into()),
            alone: Some(!whole),
        };
        rotate(work, turned)?;
        if !whole || args.about.is_some() {
            return Ok(());
        }
        // The path has turned around where it begins, and this moment of it is where it was.
        let is = Now::of(work, id, args.t, args.film_t)?;
        let back = subtract(now.p, is.p);
        return is.go(work, &|p| add(p, back), true, ids);
    }

    let when = When::own(work, id, Some(now.t), None)?;
    if !turns && when.begins().is_none() {
        // Before the shot nobody sees it, so this is how it is placed.
        let new = Value::Fixed(Turn::Angles(to, order));
        return work.set(Place::Placement(now.scene, id), &DIRECTION, &new);
    }
    for (axis, field) in FIELDS.iter().enumerate() {
        if !every && (to[axis] - said.0[axis]).abs() < NOTHING {
            continue;
        }
        let fresh = !has_keys(work, id, field, args.into)?;
        if let Some(first) = when.begins().filter(|_| fresh) {
            say_value(work, id, field, &first, &is[axis].write(), ids)?;
        }
        say_value(work, id, field, &when, &to[axis].write(), ids)?;
    }
    Ok(())
}

/// The angles after a turn around a direction. Around the outermost axis it only changes that
/// angle, which so counts how often it goes around.
fn turned(order: AxisOrder, e: [f64; 3], way: [f64; 3], by: f64) -> Done<[f64; 3]> {
    let outer = ["X", "Y", "Z"]
        .iter()
        .position(|one| order.name().starts_with(one));
    let outer = outer.unwrap_or(1);
    // How far it is from that axis. The length along it says much less of that.
    let mut beside = way;
    beside[outer] = 0.0;
    if length(beside) < NOTHING {
        let mut to = e;
        to[outer] = tidy(e[outer] + by * way[outer].signum());
        return Ok(to);
    }
    let turn = Quat::about(way, by.to_radians()).ok_or_else(no_length)?;
    let near = order.near(turn * order.turn(e), e);
    Ok([0, 1, 2].map(|i| {
        if (near[i] - e[i]).abs() < NOTHING {
            e[i]
        } else {
            near[i]
        }
    }))
}

/// Why turning something by hand does not show at a moment of its own time, if it does not
/// because it looks somewhere.
fn hidden(project: &Project, id: PlacementId, own: Time, into: Option<LayerId>) -> Option<String> {
    let (scene, _) = project.placements.get(&id)?;
    let motion = project.motions.get(&(*scene, id))?;
    let layer = layer_of(motion, into)?;
    let facing = layer.facing.as_ref()?;
    // Without a path nothing says where that goes.
    let looks = facing.at.is_some() || facing.along.is_some() && goes(Some(motion), true);
    looks.then(|| angle_hidden(project, id, layer, own))?
}

/// The answer to `placement.turning`: around what a hand can turn something, and how it is turned.
///
/// # Errors
/// When nobody knows that.
pub fn turning(project: &Project, args: TurningOf) -> Done<Json> {
    let TurningOf {
        placement: id,
        shot,
        t,
        into,
    } = args;
    let now = Now::at(project, id, shot, t)?;
    let own = there(project, id)?.1.clock.own(t);
    let (e, order) = angles_at(project, id, own, into)?;
    // The outermost axis stands still, and each other one goes along with those outside of it.
    let mut axes = [[0.0; 3]; 3];
    let mut outside = [0.0; 3];
    for name in order.name().bytes() {
        let axis = usize::from(name - b'X');
        let mut way = [0.0; 3];
        way[axis] = 1.0;
        let way = order.turn(outside).turn(way);
        axes[axis] = match now.within {
            Some(frame) => {
                let all = frame.axes();
                let way = unit(apply(&all, way)).ok_or_else(flat)?;
                // In a mirror it goes around the other way.
                way.map(|x| x * volume(all).signum())
            }
            None => way,
        };
        outside[axis] = e[axis];
    }
    let why = hidden(project, id, own, into);
    let fields = [
        ("p", now.p.write()),
        ("axes", axes.write()),
        ("e", e.write()),
        ("order", order.write()),
        ("why", why.write()),
    ];
    let fields = fields.map(|(name, is)| (name.into(), is));
    Ok(Is::Object(fields.into()).into())
}

fn grow_by(work: &mut Work, args: GrowBy) -> Done {
    let id = args.placement;
    if !(args.by > 0.0 && args.by.is_finite()) {
        return Err(Refusal::range("\"by\" has to be more than 0"));
    }
    let now = Now::of(work, id, args.t, args.film_t)?;
    let ids = Ids {
        into: args.into,
        take: args.take,
        layer: args.layer,
        point: args.point,
        start: args.start,
    };
    let along = args.along.map(long).transpose()?;
    // Which of its own axes is meant.
    let only = along.map(|way| -> Done<usize> {
        let own = now.q.to_axes().ok_or_else(not_fixed)?;
        let seen = own.map(|axis| {
            let axis = now.within.map_or(axis, |frame| apply(&frame.axes(), axis));
            unit(axis).map_or(0.0, |axis| dot(axis, way).abs())
        });
        let best = |best: usize, i: usize| if seen[i] > seen[best] { i } else { best };
        Ok((0..3).fold(0, best))
    });
    let only = only.transpose()?;
    let larger = |s: [f64; 3]| {
        let s = [0, 1, 2].map(|i| {
            s[i] * if only.is_none_or(|one| one == i) {
                args.by
            } else {
                1.0
            }
        });
        let fits = s.iter().all(|x| (SMALLEST..=LARGEST).contains(&x.abs()));
        let why = || Refusal::range("so large or small nothing can be");
        fits.then_some(s).ok_or_else(why)
    };

    if let Some(about) = args.about {
        let to = |p| {
            let away = subtract(p, about);
            let more = match along {
                Some(way) => way.map(|x| x * dot(away, way)),
                None => away,
            };
            add(p, more.map(|x| x * (args.by - 1.0)))
        };
        now.go(work, &to, false, ids)?;
    }
    if has_keys(work, id, "at.s", args.into)? {
        let when = When::own(work, id, Some(now.t), None)?;
        let is = said(work.project, id, "at.s", when.t, args.into, false).ok_or_else(not_fixed)?;
        let s = larger(is.value().1.to()?)?;
        return say_value(work, id, "at.s", &when, &s.write(), ids);
    }
    let is = *work.placement(id)?.1.at.s.fixed().ok_or_else(|| {
        Refusal::bad("its size is not a fixed value").fix("give it a fixed one first")
    })?;
    let s = size(larger(is)?)?;
    work.set(Place::Placement(now.scene, id), &SIZE, &s)
}

/// So many times as large as it is made a hand makes something at least and at most.
const SMALLEST: f64 = 1e-6;
const LARGEST: f64 = 1e6;
