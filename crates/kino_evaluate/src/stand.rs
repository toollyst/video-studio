//! Where everything in a scene stands at a moment, and how it is turned.

use std::rc::Rc;

use kino_document::{
    Body, Entity, Layer, LookAt, Own, Place as At, Placement, PlacementId, Point, Project, SceneId,
    Turn,
};
use kino_frame::{Camera, Place};
use kino_math::{Mat3, Quat, Time, length, subtract, unit};

use crate::facing::{self, Axes, Looks, apply};
use crate::frame::{Frame, shaped, swapped, times};
use crate::kept::Kept;
use crate::layers::{hand, own_at};
use crate::order::{Grain, Order, STEPS, Step};
use crate::path::SAME;
use crate::scene::{What, Whereabouts, fixed, measured, now, what};
use crate::way::{Track, is_whole, points_of};

/// What is found of a scene, one grain after another in their order.
pub(crate) struct Standing<'a> {
    pub project: &'a Project,
    pub scene: SceneId,
    time: Time,
    order: &'a Order,
    /// By their numbers.
    all: Vec<Known<'a>>,
}

struct Known<'a> {
    /// The placement and its entity, or why neither can be calculated.
    is: Result<(&'a Placement, &'a Entity), String>,
    /// The layer that was made by hand and counts, and why it does not when it is broken.
    hand: (Option<&'a Layer>, Option<String>),
    /// The same as its keys make it now, when it has any, and whether its size comes from them.
    own: Option<Box<(Own<'a>, bool)>>,
    /// Which of its keys do nothing.
    say: Vec<String>,
    spot: Result<Spot<'a>, String>,
    turned: Result<Turned, String>,
}

/// Where a placement is, whichever way it looks.
struct Spot<'a> {
    p: [f64; 3],
    speed: f64,
    /// The layer that was made by hand and counts, unless its motion is broken.
    layer: Option<&'a Layer>,
    /// Its path, once it has begun and leads anywhere, and how far it is on it.
    on: Option<(Rc<Track>, &'a [Point], f64)>,
    /// Why it stands still, when it would move.
    held: Option<String>,
}

/// How it is turned.
struct Turned {
    turn: Axes,
    /// The same, to the last digit of what stands in the file when nothing turns it.
    q: [f64; 4],
    /// What everything stands in that goes along with it.
    frame: Frame,
    /// Whether keys say how large it is, or what it takes its size from.
    sized: bool,
    /// Why it stands still when it would move, or does not look where it would.
    say: Vec<String>,
}

/// One placement at one moment.
pub(crate) struct Stands {
    pub what: What,
    pub place: Place,
    pub q: [f64; 4],
    pub whereabouts: Whereabouts,
    /// Whether the camera sees it.
    pub seen: bool,
    /// Whether keys say how large, long or bright it is.
    pub sized: bool,
    pub say: Vec<String>,
}

const ALONG: &str = "it goes along with something else, ";
const AROUND: &str = "it and something else wait for each other";

impl Kept {
    /// One placement at `time`, without the rest of its scene.
    pub(crate) fn stands(
        &mut self,
        project: &Project,
        id: PlacementId,
        time: Time,
    ) -> Result<Stands, String> {
        self.only(project, id, time, |all, number| all.stands(number))
    }

    /// What everything stands in at `time` that goes along with this one.
    ///
    /// # Errors
    /// When there is no such placement, or nobody can say. The text says why.
    pub fn frame_at(
        &mut self,
        project: &Project,
        id: PlacementId,
        time: Time,
    ) -> Result<Frame, String> {
        self.only(project, id, time, |all, number| {
            let turned = all.all[number].turned.as_ref();
            turned.map(|is| is.frame).map_err(Clone::clone)
        })
    }

    fn only<T>(
        &mut self,
        project: &Project,
        id: PlacementId,
        time: Time,
        look: impl FnOnce(&Standing, usize) -> Result<T, String>,
    ) -> Result<T, String> {
        let (scene, _) = project.placements.get(&id).ok_or("it is not there")?;
        let order = Order::up_to(project, *scene, id);
        let number = order.number(id).ok_or("it is not there")?;
        look(&Standing::new(self, project, *scene, &order, time), number)
    }
}

impl<'a> Standing<'a> {
    pub fn new(
        kept: &mut Kept,
        project: &'a Project,
        scene: SceneId,
        order: &'a Order,
        time: Time,
    ) -> Self {
        #[cfg(test)]
        (kept.stood += order.row.len());
        let known = order.needs.iter().map(|(id, _)| {
            let (is, hand, mut say) = (whole(project, *id), hand(project, scene, *id), Vec::new());
            let own = is.as_ref().ok();
            let own = own.and_then(|is| own_at(project, scene, *is, hand.0, time, &mut say));
            Known {
                is,
                hand,
                own,
                say,
                spot: Err(String::new()),
                turned: Err(String::new()),
            }
        });
        let mut all = Self {
            project,
            scene,
            time,
            order,
            all: known.collect(),
        };
        for (Grain { number, turn }, goes_around) in &order.row {
            let why = || match &all.all[*number].is {
                Ok(_) => AROUND.into(),
                Err(why) => why.clone(),
            };
            if *turn {
                let is = if *goes_around {
                    Err(why())
                } else {
                    all.turn(*number)
                };
                all.all[*number].turned = is;
            } else {
                let is = if *goes_around {
                    Err(why())
                } else {
                    all.place(kept, *number)
                };
                all.all[*number].spot = is;
            }
        }
        all
    }

    /// Which placement every number is.
    pub fn ids(&self) -> impl Iterator<Item = &PlacementId> {
        self.order.needs.iter().map(|(id, _)| id)
    }

    fn is(&self, number: usize) -> Result<(&'a Placement, &'a Entity), String> {
        self.all[number].is.clone()
    }

    /// The same as its keys make it at this moment.
    fn as_keyed(&self, number: usize) -> Result<&Placement, String> {
        let (is, _) = self.is(number)?;
        let own = self.all[number].own.as_deref();
        Ok(own.map_or(is, |(own, _)| &*own.placement))
    }

    /// Whether what this one takes its size from has it from keys.
    fn is_in_sized(&self, is: &Placement) -> bool {
        let parent = is.parent.as_ref().filter(|parent| parent.inherit_scale);
        let number = parent.and_then(|parent| self.order.number(parent.placement));
        let turned = number.and_then(|number| self.all[number].turned.as_ref().ok());
        turned.is_some_and(|turned| turned.sized)
    }

    /// What this one is in, when it goes along with something.
    pub fn along(&self, is: &Placement) -> Result<Option<&Frame>, String> {
        let Some(parent) = &is.parent else {
            return Ok(None);
        };
        let number = self.order.number(parent.placement);
        let why = match number.map(|number| &self.all[number].turned) {
            Some(Ok(turned)) => return Ok(Some(&turned.frame)),
            // Of a long chain only the first one says it.
            Some(Err(why)) => why.strip_prefix(ALONG).unwrap_or(why),
            None => "which is not in this scene",
        };
        Err(format!("{ALONG}{why}"))
    }

    /// Where it is, once it is known what it goes along with.
    fn place(&self, kept: &mut Kept, number: usize) -> Result<Spot<'a>, String> {
        let (is, _) = self.is(number)?;
        let along = self.along(is)?;
        let mut spot = Spot {
            p: [0.0; 3],
            speed: 0.0,
            layer: None,
            on: None,
            held: None,
        };
        for step in STEPS {
            match step {
                Step::Stand => spot = self.own_spot(kept, number, is)?,
                Step::Along => spot.p = along.map_or(spot.p, |frame| frame.place(spot.p)),
                _ => {}
            }
        }
        Ok(spot)
    }

    /// Where it is in what it goes along with.
    fn own_spot(&self, kept: &mut Kept, number: usize, is: &Placement) -> Result<Spot<'a>, String> {
        let (project, of) = (self.project, (self.scene, is.id));
        let (hand, held) = self.all[number].hand.clone();
        let mut spot = Spot {
            p: [0.0; 3],
            speed: 0.0,
            layer: hand,
            on: None,
            held,
        };
        let path = hand.map(|layer| (layer, points_of(layer)));
        if let Some((layer, points)) = path.filter(|(_, points)| !points.is_empty()) {
            is_whole(layer)?;
            let track = kept.track(project, of, points);
            // A path without any moment does not move anything.
            if let Some((_, path, (s, speed))) =
                track.walk(points, &project.settings.calc, self.time)
            {
                (spot.p, spot.speed) = (path.place(s), speed);
                // Before the path begins it is still turned as it stands.
                let goes = track.first <= Some(self.time) && path.length() > 0.0;
                spot.on = goes.then(|| (Rc::clone(&track), points, s));
                return Ok(spot);
            }
        }
        if let Some(Looks::At(_)) = spot.layer.map(Looks::of)
            && let Some(why) = spot.layer.and_then(|layer| is_whole(layer).err())
        {
            (spot.layer, spot.held) = (None, Some(why));
        }
        spot.p = *fixed(&is.at.p, "position")?;
        Ok(spot)
    }

    /// How it is turned, once it is known where it is and what it looks at.
    fn turn(&self, number: usize) -> Result<Turned, String> {
        let (is, entity) = self.is(number)?;
        let along = self.along(is)?;
        let Turn(q) = *fixed(&is.at.q, "direction")?;
        let own = Quat(q).to_axes().ok_or("its direction is none")?;
        let spot = self.all[number].spot.as_ref().map_err(Clone::clone)?;
        let front = front_of(entity);
        let looks = spot.layer.map_or(Looks::Still, Looks::of);
        let mut say = self.all[number].say.clone();
        say.extend(spot.held.clone());
        if is.parent.as_ref().is_some_and(|it| it.part.is_some()) {
            say.push("it goes along with the whole of it, and not with the part yet".into());
        }

        // Without its path, and with it.
        let (mut still, mut turn) = (own, own);
        for step in STEPS {
            match (step, looks) {
                (Step::Stand, Looks::Along(along)) => {
                    let calc = &self.project.settings.calc;
                    let on = spot.on.as_ref().and_then(|(track, points, s)| {
                        let (_, path, _) = track.walk(points, calc, self.time)?;
                        facing::on_path(calc.way("facing"), path, *s, along, front, Quat(q))
                    });
                    turn = on.unwrap_or(still);
                }
                (Step::Along, _) => {
                    if let Some(frame) = along {
                        [still, turn] = [still, turn].map(|is| times(&frame.turn, &is));
                    }
                }
                (Step::Look, Looks::At(at)) => {
                    let (to, why) = self.aim(is.id, at);
                    say.extend(why);
                    let way = to.map(|to| subtract(to, spot.p));
                    let way = way.filter(|way| length(*way) >= SAME).and_then(unit);
                    turn = way.map_or(still, |way| facing::turn(front, way, &still));
                }
                _ => {}
            }
        }
        let turned = Some(turn).filter(|turn| *turn != own);
        let q = turned
            .and_then(Quat::from_axes)
            .map_or(q, |turned| turned.0);

        let size = &self.as_keyed(number)?.at.s;
        let (k, s) = (is.at.k, now(size, "size", self.time)?);
        let sized =
            size.fixed().is_none() || self.all[number].own.as_ref().is_some_and(|own| own.1);
        let sized = sized || self.is_in_sized(is);
        let mut stretch = along.and_then(|frame| frame.stretch);
        if is.parent.as_ref().is_some_and(|it| !it.inherit_scale) {
            stretch = None;
        }
        if k != [0.0; 3] || s != [1.0; 3] {
            // What it does to its own axes, seen from the world.
            let shape = shaped(&turn, k, s, stretch.as_ref());
            stretch = Some(times(&shape, &swapped(&turn)));
        }
        let (p, frame) = (spot.p, turn);
        let frame = Frame {
            p,
            turn: frame,
            stretch,
        };
        Ok(Turned {
            turn,
            q,
            frame,
            sized,
            say,
        })
    }

    /// Where to look for what `at` is about, and what is not as it says. Without a place it
    /// looks nowhere.
    fn aim(&self, own: PlacementId, at: &LookAt) -> (Option<[f64; 3]>, Option<String>) {
        let target = &at.target;
        let say = |why: &str| Some(format!("it is turned as it stands: {why}"));
        if target.placement == Some(own) {
            return (None, say("it cannot look at itself"));
        }
        let there = target.placement.and_then(|id| self.order.number(id));
        let Some(other) = there else {
            let gone = "what it looks at is gone";
            return match (target.placement, target.p) {
                (None, None) => (None, say("what it looks at cannot be found yet")),
                (Some(_), None) => (None, say(gone)),
                (None, p) => (p, None),
                (_, p) => (p, Some(gone.into())),
            };
        };
        match &self.all[other].spot {
            Ok(is) => {
                let part = target.part.as_ref();
                let part = part.map(|_| "it looks at the whole of it, and not at the part yet");
                (Some(is.p), part.map(String::from))
            }
            Err(why) => (None, say(&format!("what it looks at has no place, {why}"))),
        }
    }

    /// All there is to know about one of them.
    pub fn stands(&self, number: usize) -> Result<Stands, String> {
        let (is, entity) = self.is(number)?;
        let within = self.along(is)?.copied();
        let known = &self.all[number];
        let own = known.own.as_deref().map(|(own, _)| own);
        let (body, materials) = own.map_or((&entity.body, &entity.materials), |own| {
            (&*own.body, &*own.materials)
        });
        let mut what = what(entity, body, materials, self.time)?;
        let turned = known.turned.as_ref().map_err(Clone::clone)?;
        let spot = known.spot.as_ref().map_err(Clone::clone)?;
        let (p, speed, Turned { turn, q, .. }) = (spot.p, spot.speed, turned);

        let sized = turned.sized || !measured(&entity.body);
        // Handles can lead below any lens and any light. What is written down like that stays.
        match &mut what {
            What::Camera(lens) if sized => *lens = lens.with_some_lens(),
            What::Sun(lux) if sized => *lux = lux.max(0.0),
            _ => {}
        }

        let keyed = self.as_keyed(number)?;
        let axes = if matches!(what, What::Shape(..)) {
            let size = now(&keyed.at.s, "size", self.time)?.map(|x| x * entity.scale);
            let inherits = is.parent.as_ref().is_some_and(|it| it.inherit_scale);
            let stretch = within.filter(|_| inherits).and_then(|it| it.stretch);
            shaped(turn, is.at.k, size, stretch.as_ref())
        } else {
            *turn
        };
        let place = Place {
            at: subtract(p, apply(&axes, entity.pivot)),
            turn: Mat3(axes.map(|axis| axis.map(|x| x as f32))),
        };
        let facing = apply(turn, front_of(entity));
        let numbers = p.iter().chain(&place.at).chain(&facing).chain([&speed]);
        let sizes = place.turn.0.as_flattened();
        if !(numbers.into_iter().all(|x| x.is_finite()) && sizes.iter().all(|x| x.is_finite())) {
            return Err("a number in it is too large".into());
        }
        if let What::Camera(lens) = what
            && (Camera { place, ..lens }).axes().is_none()
        {
            return Err("its lens or its sensor has no size".into());
        }
        Ok(Stands {
            what,
            place,
            q: *q,
            whereabouts: Whereabouts {
                p,
                facing,
                speed,
                within,
            },
            seen: keyed.show.picture,
            sized,
            say: turned.say.clone(),
        })
    }
}

/// A placement that can be calculated at all, and its entity.
fn whole(project: &Project, id: PlacementId) -> Result<(&Placement, &Entity), String> {
    let (scene, is) = project.placements.get(&id).ok_or("it is not there")?;
    if let Some(broken) = project.stops(At::Placement(*scene, id)) {
        return Err(broken.say.clone());
    }
    let entity = project.entities.get(&is.entity);
    Ok((is, entity.ok_or("its entity is not there")?))
}

/// Whether only its place and its direction count, because it is a camera or a light.
#[must_use]
pub fn has_no_size(entity: &Entity) -> bool {
    match &entity.body {
        Body::Camera(_) | Body::Sun(_) => true,
        Body::Other(_) => ["camera", "light"].contains(&entity.kind.as_str()),
        _ => false,
    }
}

/// Which way it looks before anything turns it. A camera always looks along its own -z, and
/// light goes along it.
fn front_of(entity: &Entity) -> [f64; 3] {
    if has_no_size(entity) {
        [0.0, 0.0, -1.0]
    } else {
        unit(entity.forward).unwrap_or([0.0, 0.0, 1.0])
    }
}
