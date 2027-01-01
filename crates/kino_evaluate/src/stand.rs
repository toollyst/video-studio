//! Where everything in a scene stands at a moment, and how it is turned.

use kino_document::{
    Along, Entity, Facing, Focus, Layer, LayerId, LookAt, Motion, Own, Place as At, Placement,
    PlacementId, Project, Rig, Rule, SceneId, Turn, TurnAxes,
};
use kino_frame::{Camera, Place};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, add, dot, length, subtract, unit};

use crate::few::Few;
use crate::frame::{Frame, shaped, swapped, times};
use crate::kept::Kept;
use crate::layers::drawn::from_0;
use crate::layers::fit::angles_at;
use crate::layers::stack::{
    Angles, Laid, Now, On, adds, back, covered, laid_at, looks, on_top, places, stack, tells,
    that_weigh,
};
use crate::layers::{motion_of, own_at};
use crate::look::bodies::{Shown, Stood, all_of};
use crate::order::{AROUND, Grain, Order, STEPS, Step};
use crate::scene::{What, Whereabouts, all_across, fixed, measured, now};
use crate::still::{Part, Slot, Stills};
use crate::way::facing::{self, Axes, Looks, Still, apply};
use crate::way::follow::follows;
use crate::way::path::SAME;
use crate::way::rig::{self, LevelNow, Stand};

/// What is found of a scene, one grain after another in their order.
pub(crate) struct Standing<'a> {
    pub project: &'a Project,
    pub scene: SceneId,
    time: Time,
    order: &'a Order,
    part: &'a Part,
    /// Those that are calculated here, as they are in the part.
    all: Vec<Known<'a>>,
}

struct Known<'a> {
    /// Which moment it is for this one, and how fast that goes on.
    time: Time,
    fast: f64,
    /// The placement and its entity, or why neither can be calculated.
    is: Result<(&'a Placement, &'a Entity), String>,
    /// How it moves, unless that is broken, and what of it counts now.
    motion: Option<&'a Motion>,
    stack: Vec<Laid<'a>>,
    /// What lies on top of that in one shot alone.
    on_top: Vec<Laid<'a>>,
    /// What it stands on, when it is a camera.
    rig: Option<Stand<'a>>,
    /// How many levels of that are looked at, and how many of its layers can turn it.
    levels: usize,
    turning: usize,
    /// The same as its keys make it now, when it has any, and whether its size comes from them.
    own: Option<Box<(Own<'a>, bool)>>,
    /// What of it does nothing.
    say: Vec<String>,
    spot: Result<Spot<'a>, String>,
    turned: Result<Turned, String>,
}

/// Where a placement is, whichever way it looks.
struct Spot<'a> {
    p: [f64; 3],
    /// Where a camera was before its place was put right. From there it looks at things.
    eye: [f64; 3],
    speed: f64,
    /// How far it is on the path of each layer that has one.
    on: Vec<Option<On<'a>>>,
    /// What of what it follows is not as it says.
    say: Vec<String>,
}

/// How it is turned.
pub(crate) struct Turned {
    /// What everything stands in that goes along with it.
    pub frame: Frame,
    /// How that is turned, to the last digit of what stands in the file when nothing turns it.
    q: [f64; 4],
    /// Its angles, when it is turned just as somebody wrote them down.
    angles: Angles,
    /// Whether keys say how large it is, or what it takes its size from.
    sized: bool,
    /// Why it stands still when it would move, or does not look where it would.
    say: Vec<String>,
}

/// One thing that a placement shows, and where.
pub(crate) struct Seen {
    pub what: What,
    pub place: Place,
    pub q: [f64; 4],
    /// Which way its front looks, with length 1.
    pub facing: [f64; 3],
}

/// One placement at one moment.
pub(crate) struct Stands {
    /// All that there is to see of it.
    pub all: Few<Seen>,
    pub q: [f64; 4],
    pub whereabouts: Whereabouts,
    /// Whether the camera sees it.
    pub seen: bool,
    /// Whether it throws a shadow then.
    pub shadow: bool,
    /// Whether keys say how large, long or bright it is.
    pub sized: bool,
    pub say: Vec<String>,
}

const ALONG: &str = "it goes along with something else, ";
/// Nobody hears this: what stands still never needs what moves.
const NOT_HERE: &str = "it moves";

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

    /// The same when somebody asks often: the order goes up to it.
    pub(crate) fn stands_in(
        &mut self,
        project: &Project,
        (scene, id): (SceneId, PlacementId),
        (order, part): (&Order, &Part),
        time: Time,
    ) -> Result<Stands, String> {
        let number = order.number(id).ok_or("it is not there")?;
        let mut found = |one: usize| Found::of(project, scene, order.needs[one].0);
        let all = Standing::new(self, (project, scene), (order, part), time, &mut found);
        all.stands(number)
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
        let (this, project) = self.all_in(project);
        this.only(project, id, time, |all, number| {
            let turned = all.all[number].turned.as_ref();
            turned.map(|is| is.frame).map_err(Clone::clone)
        })
    }

    /// How the lowest `count` layers of a placement turn it within what it goes along with, when
    /// the scene is at `time` and it is at `own` in its own time. What a camera does with its head
    /// and its hand is not in it. Also its angles, when it is turned just as they say. The order
    /// goes up to it.
    pub(crate) fn turned_by(
        &mut self,
        project: &Project,
        (scene, id): (SceneId, PlacementId),
        (order, part): (&Order, &Part),
        [time, own]: [Time; 2],
        count: usize,
    ) -> Result<(Quat, Angles), String> {
        let number = order.number(id).ok_or("it is not there")?;
        let mut found = |one: usize| {
            let mut found = Found::of(project, scene, order.needs[one].0);
            if one == number {
                (found.levels, found.turning, found.own) = (2, count, Some(own));
            }
            found
        };
        let all = Standing::new(self, (project, scene), (order, part), time, &mut found);
        let turned = all.all[number].turned.as_ref().map_err(Clone::clone)?;
        let along = all.along(all.is(number)?.0)?;
        let q = match along {
            Some(frame) => Quat::from_axes(times(&swapped(&frame.turn), &turned.frame.turn)),
            None => Some(Quat(turned.q)),
        };
        Ok((q.ok_or("its direction is none")?, turned.angles))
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
        let part = Part::all(&order);
        let mut found = |number: usize| Found::of(project, *scene, order.needs[number].0);
        let standing = Standing::new(self, (project, *scene), (&order, &part), time, &mut found);
        look(&standing, number)
    }

    /// How something has to stand to be seen as it is at `time` of the scene when it loses its
    /// paths, what it follows and what turns it. What a camera stands on is not lost, and does its part again.
    ///
    /// # Errors
    /// When there is no such placement, or nobody can say. The text says why.
    pub fn rests_at(
        &mut self,
        project: &Project,
        id: PlacementId,
        time: Time,
    ) -> Result<Rests, String> {
        let (this, project) = self.all_in(project);
        this.until_known(project, |kept| kept.rests(project, id, time))
    }

    fn rests(&mut self, project: &Project, id: PlacementId, time: Time) -> Result<Rests, String> {
        let (scene, _) = project.placements.get(&id).ok_or("it is not there")?;
        let order = Order::up_to(project, *scene, id);
        let number = order.number(id).ok_or("it is not there")?;
        let part = Part::all(&order);
        // The head turns it once more, and so does the hand.
        let mut found = |one: usize| {
            let mut found = Found::of(project, *scene, order.needs[one].0);
            if one == number {
                found.levels = 2;
            }
            found
        };
        let all = Standing::new(self, (project, *scene), (&order, &part), time, &mut found);
        let (is, _) = all.is(number)?;
        let turned = all.all[number].turned.as_ref().map_err(Clone::clone)?;
        let along = all.along(is)?.map(|frame| frame.turn);
        let own = fixed(&is.at.q, "direction")?.q();
        let own = Quat(own).to_axes().ok_or("its direction is none")?;
        let still = along.map_or(own, |along| times(&along, &own));
        let turn = turned.frame.turn;
        let q = (turn != still).then(|| along.map_or(turn, |to| times(&swapped(&to), &turn)));

        let mut found = |one: usize| Found::of(project, *scene, order.needs[one].0);
        let all = Standing::new(self, (project, *scene), (&order, &part), time, &mut found);
        let mut spot = all.own_spot(self, number, is)?;
        let mut stack = all.all[number].stack.iter();
        let goes = spot.on.iter().any(Option::is_some) || stack.any(|laid| follows(laid.layer));
        all.on_rig(self, number, is, &mut spot)?;
        let seen = |lies| match all.all[number].rig {
            Some(rig) => {
                let on = rig.place(lies, &|| Ok(lies), all.all[number].time).ok()?;
                Some(on.map_or(lies, |[_, p]| p))
            }
            None => Some(lies),
        };
        Ok(Rests {
            p: goes.then(|| back(spot.p, seen)).flatten(),
            q: q.and_then(Quat::from_axes),
        })
    }

    /// What a camera stands on at `time`, and what each level of that does. The levels are those
    /// of the layer `into`, or else of the one that counts, or of the one that would be changed.
    ///
    /// # Errors
    /// When it is no camera, or nobody can say where it is. The text says why.
    pub fn rig_now(
        &mut self,
        project: &Project,
        (id, into): (PlacementId, Option<LayerId>),
        time: Time,
    ) -> Result<RigNow, String> {
        let (this, project) = self.all_in(project);
        let (scene, _) = project.placements.get(&id).ok_or("it is not there")?;
        let order = Order::up_to(project, *scene, id);
        let number = order.number(id).ok_or("it is not there")?;
        let part = Part::all(&order);
        let motion = project.motions.get(&(*scene, id));
        let shown = motion.and_then(|motion| rig_shown(motion, None));
        let asked = motion.filter(|_| into.is_some());
        let asked = asked.and_then(|motion| rig_shown(motion, into));
        let mut now = None;
        for level in 0..Rig::LEVELS.len() {
            let mut found = |one: usize| {
                let mut found = Found::of(project, *scene, order.needs[one].0);
                if one == number {
                    found.levels = level + 1;
                }
                found
            };
            let (of, order) = ((project, *scene), (&order, &part));
            let all = Standing::new(this, of, order, time, &mut found);
            let stands = all.stands(number)?;
            let camera = stands.all.iter().find_map(|one| match one.what {
                What::Camera(camera) => Some(camera),
                _ => None,
            });
            let camera = camera.ok_or("it is not a camera")?;
            let now = now.get_or_insert_with(|| {
                let laid = all.all[number].stack.iter().rev();
                let counts = laid
                    .map(|laid| laid.layer)
                    .find(|layer| layer.rig.is_some());
                let layer = asked.or(counts).or(shown).cloned();
                let decides = counts.map(|layer| layer.id);
                let is = layer.as_ref().map(|layer| layer.id);
                let covers = |is| covered(project, id, is, "rig", all.all[number].time, true);
                let held = match is.filter(|_| is != decides) {
                    None => None,
                    Some(is) if covers(is).is_some() => Some("a layer above says it"),
                    Some(_) => Some("its layer does nothing now"),
                };
                let rig = layer.as_ref().and_then(|layer| layer.rig.as_ref());
                let own = all.all[number].time;
                let levels = rig::levels_now(rig.unwrap_or(&Rig::default()), own, held);
                RigNow {
                    layer,
                    decides,
                    camera,
                    levels,
                }
            });
            let turned = all.all[number].turned.as_ref().map_err(Clone::clone)?;
            now.levels[level].p = stands.whereabouts.p;
            now.levels[level].turn = rig::angles(turned.frame.turn).map(f64::to_degrees);
        }
        now.ok_or_else(String::new)
    }
}

/// How something stands. What is `None` is as it is written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rests {
    /// Where, in what it goes along with.
    pub p: Option<[f64; 3]>,
    /// How it is turned there.
    pub q: Option<Quat>,
}

/// What a camera stands on at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct RigNow {
    /// The layer whose levels these are. Without one it stands on nothing.
    pub layer: Option<Layer>,
    /// The layer that counts now, which can be another one.
    pub decides: Option<LayerId>,
    /// Its lens, and how far away it is sharp.
    pub camera: Camera,
    /// See [`Rig::LEVELS`].
    pub levels: Vec<LevelNow>,
}

/// The layer that says what a camera stands on: this one, or the uppermost made by hand that does.
#[must_use]
pub fn rig_shown(motion: &Motion, into: Option<LayerId>) -> Option<&Layer> {
    let mut all = motion.layers().iter().rev();
    all.find(|layer| match into {
        Some(into) => layer.id == into,
        None => layer.from == "hand" && layer.rig.is_some(),
    })
}

/// The layer that says on what a camera is sharp: this one, or the uppermost made by hand that does.
#[must_use]
pub fn focus_shown(motion: &Motion, into: Option<LayerId>) -> Option<&Layer> {
    let mut all = motion.layers().iter().rev();
    all.find(|layer| match into {
        Some(into) => layer.id == into,
        None => layer.from == "hand" && !layer.focus.is_empty(),
    })
}

impl Known<'_> {
    /// How fast it is in the scene when it is so fast in its own time.
    fn passes(&self, speed: f64) -> f64 {
        // What stands still does so however fast it would be.
        if self.fast == 0.0 {
            return 0.0;
        }
        speed * self.fast
    }

    /// The same by how far it comes within a millisecond of its own time, or of the scene when it
    /// goes where others do. They go on also while it holds still.
    fn speed(
        &self,
        scene: Time,
        at: &mut dyn FnMut(Now) -> Result<[f64; 3], String>,
    ) -> Result<f64, String> {
        let half = FLICKS_PER_SECOND / 2000;
        let clock = self.is.as_ref().ok().map(|(is, _)| &is.clock);
        let mut all = self.stack.iter().chain(&self.on_top);
        let clock = clock.filter(|_| all.any(|laid| follows(laid.layer)));
        let mut near = |by| {
            let later = |t: Time| Time::from_flicks(t.flicks().saturating_add(by));
            let (scene, own) = match clock {
                Some(clock) => (later(scene), clock.own_between(later(scene))),
                None => (scene, later(self.time)),
            };
            at(Now { scene, own })
        };
        let [after, before] = [near(half)?, near(-half)?];
        let far = length(subtract(after, before)) * 1000.0;
        Ok(if clock.is_some() {
            far
        } else {
            self.passes(far)
        })
    }
}

impl<'a> Standing<'a> {
    /// Which moment of the scene it is.
    pub fn time(&self) -> Time {
        self.time
    }

    /// All of a scene. Only what moves is calculated.
    pub fn with(
        kept: &mut Kept,
        project: &'a Project,
        scene: SceneId,
        stills: &'a Stills,
        time: Time,
    ) -> Self {
        let (order, part) = (&*stills.order, &stills.part);
        let mut found = |number: usize| Found::of(project, scene, order.needs[number].0);
        Self::new(kept, (project, scene), (order, part), time, &mut found)
    }

    /// `found` gives what is written about a number of the order.
    pub fn new(
        kept: &mut Kept,
        (project, scene): (&'a Project, SceneId),
        (order, part): (&'a Order, &'a Part),
        time: Time,
        found: &mut dyn FnMut(usize) -> Found<'a>,
    ) -> Self {
        let known = part.here.iter().map(|number| {
            let found = found(*number);
            known(project, scene, time, found)
        });
        let mut all = Self {
            project,
            scene,
            time,
            order,
            part,
            all: known.collect(),
        };
        for (grain, goes_around) in &part.row {
            all.find(kept, *grain, *goes_around);
        }
        all
    }

    fn find(&mut self, kept: &mut Kept, Grain { number, turn }: Grain, goes_around: bool) {
        #[cfg(test)]
        (kept.stood += 1);
        let why = || match &self.all[number].is {
            Ok(_) => AROUND.into(),
            Err(why) => why.clone(),
        };
        if turn {
            let is = if goes_around {
                Err(why())
            } else {
                self.turn(number)
            };
            self.all[number].turned = is;
        } else {
            let is = if goes_around {
                Err(why())
            } else {
                self.place(kept, number)
            };
            self.all[number].spot = is;
        }
    }

    /// Which one of the order this is.
    pub fn id(&self, number: usize) -> PlacementId {
        self.order.needs[number].0
    }

    /// One more, which needs nothing of the others.
    pub fn add(&mut self, found: Found<'a>) {
        let known = known(self.project, self.scene, self.time, found);
        self.all.push(known);
    }

    /// Calculates all that were added.
    pub fn find_added(&mut self, kept: &mut Kept) {
        for number in 0..self.all.len() {
            for turn in [false, true] {
                self.find(kept, Grain { number, turn }, false);
            }
        }
    }

    /// The number and the id of each that is calculated here.
    pub fn ids(&self) -> impl Iterator<Item = (usize, PlacementId)> {
        let here = self.part.here.iter();
        here.map(|number| (*number, self.id(*number)))
    }

    /// Where each of those is and how it is turned, for whoever keeps that.
    pub fn known(
        &mut self,
    ) -> impl Iterator<Item = (Result<[f64; 3], String>, Result<Turned, String>)> {
        let all = self.all.drain(..);
        all.map(|known| (known.spot.map(|spot| spot.p), known.turned))
    }

    /// Where another one is, or why nobody can say.
    fn spot_of(&self, number: usize) -> Result<[f64; 3], &str> {
        match &self.part.slots[number] {
            Slot::Here(at) => self.all[*at].spot.as_ref().map(|spot| spot.p),
            Slot::Still(is) => is.spot.as_ref().copied(),
            Slot::Moves => return Err(NOT_HERE),
        }
        .map_err(String::as_str)
    }

    /// The same for how it is turned.
    fn turned_of(&self, number: usize) -> Result<&Turned, &str> {
        match &self.part.slots[number] {
            Slot::Here(at) => self.all[*at].turned.as_ref(),
            Slot::Still(is) => is.turned.as_ref(),
            Slot::Moves => return Err(NOT_HERE),
        }
        .map_err(String::as_str)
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
        let turned = number.and_then(|number| self.turned_of(number).ok());
        turned.is_some_and(|turned| turned.sized)
    }

    /// What this one is in, when it goes along with something.
    pub fn along(&self, is: &Placement) -> Result<Option<&Frame>, String> {
        let Some(parent) = &is.parent else {
            return Ok(None);
        };
        let number = self.order.number(parent.placement);
        let why = match number.map(|number| self.turned_of(number)) {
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
            eye: [0.0; 3],
            speed: 0.0,
            on: Vec::new(),
            say: Vec::new(),
        };
        let place = |p| along.map_or(p, |frame| frame.place(p));
        // Where it is in that.
        let mut within = spot.p;
        for step in STEPS {
            match step {
                Step::Stand => spot = self.own_spot(kept, number, is)?,
                Step::Rig => self.on_rig(kept, number, is, &mut spot)?,
                Step::Along => {
                    within = spot.p;
                    (spot.p, spot.eye) = (place(spot.p), place(spot.eye));
                }
                Step::InShot => {
                    if let Some(p) = self.in_shot(kept, number, is, within, &mut spot)? {
                        spot.p = place(p);
                    }
                }
                _ => {}
            }
        }
        Ok(spot)
    }

    /// Where it is in what it goes along with, when that is another place in this shot alone.
    /// `within` is where it would be there.
    fn in_shot(
        &self,
        kept: &mut Kept,
        number: usize,
        is: &Placement,
        within: [f64; 3],
        spot: &mut Spot,
    ) -> Result<Option<[f64; 3]>, String> {
        let known = &self.all[number];
        let (false, Some(motion)) = (known.on_top.is_empty(), known.motion) else {
            return Ok(None);
        };
        let (project, of) = (self.project, (self.scene, is.id));
        let below = || Ok(within);
        let now = self.now(known);
        let lies = places(kept, project, of, &known.on_top, now, &below, None)?;
        spot.say.extend(lies.say);
        if lies.p.is_some() && !kept.inside && !kept.no_speeds {
            let mut at = |now: Now| {
                let (p, stack) = self.lies(kept, is, motion, now)?;
                let p = self.lies_on_rig(known, is, &stack, p, now)?;
                let below = || Ok(p);
                let on_top = that_weigh(&mut on_top(project, motion), now.own, &mut Vec::new());
                let lies = places(kept, project, of, &on_top, now, &below, None)?;
                Ok(lies.p.unwrap_or(p))
            };
            spot.speed = known.speed(self.time, &mut at)?;
        }
        Ok(lies.p)
    }

    /// Where a camera is on what it stands on then, when it is at `lies` without that.
    fn lies_on_rig(
        &self,
        known: &Known,
        is: &Placement,
        stack: &[Laid],
        lies: [f64; 3],
        now: Now,
    ) -> Result<[f64; 3], String> {
        let rig = known.rig.and_then(|_| Stand::of(stack, known.levels));
        let Some(rig) = rig else {
            return Ok(lies);
        };
        let stands = || fixed(&is.at.p, "position").copied();
        let on = rig.place(lies, &stands, now.own)?;
        Ok(on.map_or(lies, |[_, p]| p))
    }

    /// Where it is in what it goes along with.
    fn own_spot(&self, kept: &mut Kept, number: usize, is: &Placement) -> Result<Spot<'a>, String> {
        let (project, of, known) = (self.project, (self.scene, is.id), &self.all[number]);
        let below = || fixed(&is.at.p, "position").copied();
        let now = self.now(known);
        let lies = places(kept, project, of, &known.stack, now, &below, None)?;
        let p = lies.p.map_or_else(below, Ok)?;
        let mut spot = Spot {
            p,
            eye: p,
            speed: lies.speed.map_or(0.0, |speed| known.passes(speed)),
            on: lies.on,
            say: lies.say,
        };
        // Nobody who only looks at where something is asks how fast it is.
        let motion = known.motion.filter(|_| !kept.inside && !kept.no_speeds);
        if let (Some(motion), Some(_), None) = (motion, lies.p, lies.speed) {
            // Several say where it is: how far it comes within a millisecond.
            let mut at = |now| self.lies(kept, is, motion, now).map(|(p, _)| p);
            spot.speed = known.speed(self.time, &mut at)?;
        }
        Ok(spot)
    }

    fn now(&self, known: &Known) -> Now {
        let (scene, own) = (self.time, known.time);
        Now { scene, own }
    }

    /// Where its layers have it at another moment, and what counts then.
    fn lies(
        &self,
        kept: &mut Kept,
        is: &Placement,
        motion: &'a Motion,
        now: Now,
    ) -> Result<([f64; 3], Vec<Laid<'a>>), String> {
        let below = || fixed(&is.at.p, "position").copied();
        let stack = stack(motion, now.own, true, &mut Vec::new());
        let of = (self.scene, is.id);
        let lies = places(kept, self.project, of, &stack, now, &below, None)?;
        Ok((lies.p.map_or_else(below, Ok)?, stack))
    }

    /// Where a camera is on what it stands on.
    fn on_rig(
        &self,
        kept: &mut Kept,
        number: usize,
        is: &Placement,
        spot: &mut Spot,
    ) -> Result<(), String> {
        let stands = || fixed(&is.at.p, "position").copied();
        let known = &self.all[number];
        let (Some(rig), Some(motion)) = (known.rig, known.motion) else {
            return Ok(());
        };
        let Some([eye, p]) = rig.place(spot.p, &stands, known.time)? else {
            return Ok(());
        };
        let asks = !kept.inside && !kept.no_speeds;
        let mut at = |now: Now| {
            let (lies, stack) = self.lies(kept, is, motion, now)?;
            self.lies_on_rig(known, is, &stack, lies, now)
        };
        if asks {
            spot.speed = known.speed(self.time, &mut at)?;
        }
        (spot.eye, spot.p) = (eye, p);
        Ok(())
    }

    /// How it is turned, once it is known where it is and what it looks at.
    fn turn(&self, number: usize) -> Result<Turned, String> {
        let (is, entity) = self.is(number)?;
        let along = self.along(is)?;
        let written = *fixed(&is.at.q, "direction")?;
        let q = written.q();
        let own = Quat(q).to_axes().ok_or("its direction is none")?;
        let known = &self.all[number];
        let spot = known.spot.as_ref().map_err(Clone::clone)?;
        let front = front_of(entity);
        let mut say = [&known.say[..], &spot.say].concat();
        if is.parent.as_ref().is_some_and(|it| it.part.is_some()) {
            say.push("it goes along with the whole of it, and not with the part yet".into());
        }

        // From the first one on that looks at something, where that is counts too.
        let all = known.stack.iter();
        let all = all.map(|laid| {
            let motion = known.motion.filter(|_| laid.at < known.turning);
            motion.map_or(Looks::Still, |all| looks(all, laid.layer))
        });
        let all: Vec<_> = all.collect();
        let first = all.iter().position(|looks| matches!(looks, Looks::At(_)));
        let first = first.unwrap_or(all.len());
        let size = &self.as_keyed(number)?.at.s;
        let sized = size.fixed().is_none() || known.own.as_ref().is_some_and(|own| own.1);
        let sized = sized || self.is_in_sized(is);
        // What does not go along its path does not look there either.
        let goes = known.rig.map_or(1.0, |rig| rig.path());
        let along_it = |n: usize| {
            let laid = &known.stack[n];
            let w = laid.w * goes;
            (w != 0.0).then_some(Laid { w, ..*laid })
        };
        // Its angles say how far it is turned aside, however far it leans.
        let aside = facing::written_aside(&written);
        let keeps_shape =
            has_no_size(entity) || is.parent.as_ref().is_some_and(|it| !it.inherit_scale);
        let bend = along.filter(|_| keeps_shape);
        let bend = bend.and_then(|frame| Some((frame.turn, frame.stretch?)));
        let bend = bend.map(|(turn, by)| times(&swapped(&turn), &times(&by, &turn)));
        // The angles of the layer `n` now. Those of one that adds begin at nothing.
        let angles_of = |laid: &Laid, looks: &Looks| {
            let Looks::Turned(axes) = looks else {
                return None;
            };
            let none = Turn::Angles([0.0; 3], axes.order);
            let more = adds(laid.layer);
            let at = At::Motion(self.scene, is.id);
            let sorted = !self.project.breaks(at, Rule::Times);
            let still = if more { &none } else { &written };
            Some((axes.order, angles_at(axes, still, known.time, sorted)))
        };
        let mut turn = own;
        // Its angles, as long as it is turned just as somebody wrote them down.
        let mut angles = match written {
            Turn::Angles(e, order) => Some((order, e)),
            Turn::Quat(_) => None,
        };
        for step in STEPS {
            match step {
                Step::Stand => {
                    for (n, looks) in all[..first].iter().enumerate() {
                        let said = angles_of(&known.stack[n], looks);
                        if let Some(more) = said.filter(|_| adds(known.stack[n].layer)) {
                            let below = (turn, angles);
                            (turn, angles) = known.stack[n].add_turn(below, more, None);
                            continue;
                        }
                        let is = match looks {
                            Looks::Along(way) if along_it(n).is_some() => {
                                // To the last digit of the file, as long as nothing has turned it.
                                let still = if turn == own {
                                    Some((Quat(q), aside))
                                } else {
                                    Quat::from_axes(turn).map(|q| (q, None))
                                };
                                let still = still.map(|(q, aside)| Still { q, aside, bend });
                                self.on_path(known, spot, n, way, front, still)
                            }
                            Looks::Turned(_) => said.and_then(|(order, e)| order.turn(e).to_axes()),
                            _ => None,
                        };
                        let laid = match looks {
                            Looks::Along(_) => along_it(n),
                            _ => Some(Laid { ..known.stack[n] }),
                        };
                        if let (Some(is), Some(laid)) = (is, laid) {
                            turn = laid.turn(turn, is);
                            angles = said.filter(|_| laid.is_all());
                        }
                    }
                }
                Step::Along => turn = along.map_or(turn, |frame| times(&frame.turn, &turn)),
                Step::Look => {
                    for (n, looks) in all.iter().enumerate().skip(first) {
                        let said = angles_of(&known.stack[n], looks);
                        if let Some(more) = said.filter(|_| adds(known.stack[n].layer)) {
                            let (below, within) = ((turn, angles), along.map(|frame| &frame.turn));
                            (turn, angles) = known.stack[n].add_turn(below, more, within);
                            continue;
                        }
                        let laid = match looks {
                            Looks::Along(_) => along_it(n),
                            _ => Some(Laid { ..known.stack[n] }),
                        };
                        let Some(laid) = laid else { continue };
                        let is = match looks {
                            Looks::Still => None,
                            Looks::Along(way) => {
                                // It only knows its path in what it goes along with.
                                let back = along.map(|frame| swapped(&frame.turn));
                                let still = back.map_or(turn, |back| times(&back, &turn));
                                let still = Quat::from_axes(still);
                                let aside = None;
                                let still = still.map(|q| Still { q, aside, bend });
                                let is = self.on_path(known, spot, n, way, front, still);
                                is.map(|is| along.map_or(is, |frame| times(&frame.turn, &is)))
                            }
                            Looks::Turned(_) => {
                                let is = said.and_then(|(order, e)| order.turn(e).to_axes());
                                is.map(|is| along.map_or(is, |frame| times(&frame.turn, &is)))
                            }
                            Looks::At(at) => {
                                let (to, why) = self.aim(is.id, at);
                                say.extend(why.map(|why| match to {
                                    None => format!("it is turned as it stands: {why}"),
                                    Some(_) => why,
                                }));
                                let way = to.map(|to| subtract(to, spot.eye));
                                let way = way.filter(|way| length(*way) >= SAME).and_then(unit);
                                way.map(|way| facing::turn(front, way, &turn))
                            }
                        };
                        if let Some(is) = is {
                            turn = laid.turn(turn, is);
                            angles = said.filter(|_| laid.is_all());
                        }
                    }
                    turn = known.rig.map_or(turn, |rig| {
                        rig.head(turn, known.time, |n, part| {
                            let (to, why) = self.aim(is.id, part.at.as_ref()?);
                            say.extend(why.map(|why| format!("part {} of its head: {why}", n + 1)));
                            to.map(|to| subtract(to, spot.eye))
                        })
                    });
                }
                Step::Shake => {
                    turn = known.rig.map_or(turn, |rig| {
                        let sized = sized || known.is.as_ref().is_ok_and(|(_, is)| !measured(is));
                        let lens = || match self.what(number, sized) {
                            Ok((all, _)) => all.iter().find_map(|one| match one.what {
                                What::Camera(lens) => Some(lens),
                                _ => None,
                            }),
                            _ => None,
                        };
                        rig.hand(turn, known.time, lens)
                    });
                }
                Step::InShot => {
                    for laid in &known.on_top {
                        let axes = turned_in_shot(laid.layer).map(Looks::Turned);
                        let Some((order, e)) = axes.and_then(|axes| angles_of(laid, &axes)) else {
                            continue;
                        };
                        if adds(laid.layer) {
                            let (below, within) = ((turn, angles), along.map(|frame| &frame.turn));
                            (turn, angles) = laid.add_turn(below, (order, e), within);
                        } else if let Some(is) = order.turn(e).to_axes() {
                            let is = along.map_or(is, |frame| times(&frame.turn, &is));
                            turn = laid.turn(turn, is);
                            angles = laid.is_all().then_some((order, e));
                        }
                    }
                }
                _ => {}
            }
        }
        let turned = Some(turn).filter(|turn| *turn != own);
        let q = turned
            .and_then(Quat::from_axes)
            .map_or(q, |turned| turned.0);

        let (k, s) = (is.at.k, now(size, "size", known.time)?);
        let mut stretch = along.and_then(|frame| frame.stretch);
        if is.parent.as_ref().is_some_and(|it| !it.inherit_scale) {
            stretch = None;
        }
        if k != [0.0; 3] || s != [1.0; 3] {
            // What it does to its own axes, seen from the world.
            let shape = shaped(&turn, k, s, stretch.as_ref());
            stretch = Some(times(&shape, &swapped(&turn)));
        }
        let p = spot.p;
        let frame = Frame { p, turn, stretch };
        Ok(Turned {
            frame,
            q,
            angles,
            sized,
            say,
        })
    }

    /// How it is turned along the path of its layer `n`, or of the next one below that covers and
    /// has one. `still` is how it is turned without that.
    fn on_path(
        &self,
        known: &Known,
        spot: &Spot,
        n: usize,
        way: &Along,
        front: [f64; 3],
        still: Option<Still>,
    ) -> Option<Axes> {
        let covers = |at: &usize| *at == n || known.stack[*at].layer.mode == "over";
        let mut below = (0..=n).rev().filter(covers);
        let on = below.find_map(|at| spot.on[at].as_ref())?;
        let (track, points, t) = on.as_ref()?;
        let calc = &self.project.settings.calc;
        let (_, path, (s, _)) = track.walk(points, calc, *t)?;
        facing::on_path(calc.way("facing"), path, s, way, front, still?)
    }

    /// What is seen of it, and what is not as it should be. `sized` is whether keys can say how
    /// large it is.
    fn what(&self, number: usize, sized: bool) -> Result<(Few<Shown>, Vec<String>), String> {
        let (_, entity) = self.is(number)?;
        let own = self.all[number].own.as_deref().map(|(own, _)| own);
        let (mut all, say) = all_of(entity, own, self.all[number].time)?;
        if all.is_empty() && entity.bodies().next().is_none() {
            all.push(Shown::nothing(self.project.usual.marks().empty.color));
        }
        for one in all.iter_mut() {
            if let What::Camera(lens) = &mut one.what {
                lens.all_across = all_across(self.project);
            }
            // Handles can lead below any lens and any light. What is written down like that stays.
            match &mut one.what {
                _ if !sized => {}
                What::Camera(lens) => *lens = lens.with_some_lens(),
                What::Light(lit, _) => lit.power = from_0(lit.power),
                What::Shape(..) | What::Point(..) => {}
            }
        }
        Ok((all, say))
    }

    /// Where to look for what `at` is about, and what is not as it says, or why it looks nowhere.
    fn aim(&self, own: PlacementId, at: &LookAt) -> (Option<[f64; 3]>, Option<String>) {
        let target = &at.target;
        let say = |why: &str| Some(why.to_string());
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
        match self.spot_of(other) {
            Ok(p) => {
                let part = target.part.as_ref();
                let part = part.map(|_| "it looks at the whole of it, and not at the part yet");
                (Some(p), part.map(String::from))
            }
            Err(why) => (None, say(&format!("what it looks at has no place, {why}"))),
        }
    }

    /// Where that is on which a camera is sharp, and what about it is not as it says.
    fn sharp_on(&self, own: PlacementId, focus: &Focus) -> (Option<[f64; 3]>, Option<String>) {
        let say = |why: String| Some(why);
        let Some(target) = &focus.target else {
            return (None, None);
        };
        if target.placement == Some(own) {
            return (None, say("it cannot be sharp on itself".into()));
        }
        let there = target.placement.and_then(|id| self.order.number(id));
        let Some(other) = there else {
            let gone = target
                .placement
                .map(|_| "what it is sharp on is gone".into());
            let none = || say("it says neither on what nor how far away".into());
            return (
                target.p,
                gone.or_else(|| target.p.map_or_else(none, |_| None)),
            );
        };
        let at = match focus.p {
            Some(p) => self.turned_of(other).map(|is| is.frame.place(p)),
            None => self.spot_of(other),
        };
        match at {
            Ok(p) => {
                let whole = "it is sharp on the whole of it, and not on the part yet";
                (Some(p), target.part.as_ref().map(|_| whole.into()))
            }
            Err(why) => (
                None,
                say(format!("what it is sharp on has no place, {why}")),
            ),
        }
    }

    /// All there is to know about one of them.
    pub fn stands(&self, number: usize) -> Result<Stands, String> {
        let (is, entity) = self.is(number)?;
        let within = self.along(is)?.copied();
        let known = &self.all[number];
        let sized = known.turned.as_ref().is_ok_and(|turned| turned.sized);
        let sized = sized || !measured(entity);
        let (all, what_say) = self.what(number, sized)?;
        let turned = known.turned.as_ref().map_err(Clone::clone)?;
        let spot = known.spot.as_ref().map_err(Clone::clone)?;
        let (p, speed, turn) = (spot.p, spot.speed, &turned.frame.turn);

        let mut say = turned.say.clone();
        say.extend(what_say);
        let laid = known.stack.iter().chain(&known.on_top).rev();
        let mut focus = laid.map(|laid| &laid.layer.focus);
        let focus = focus.find(|focus| !focus.is_empty());

        let keyed = self.as_keyed(number)?;
        let front = front_of(entity);
        let mut facing = apply(turn, front);
        let has_shape = all.iter().any(|one| matches!(one.what, What::Shape(..)));
        let axes = if has_shape {
            let size = now(&keyed.at.s, "size", known.time)?.map(|x| x * entity.scale);
            let inherits = is.parent.as_ref().is_some_and(|it| it.inherit_scale);
            let stretch = within.filter(|_| inherits).and_then(|it| it.stretch);
            let axes = shaped(turn, is.at.k, size, stretch.as_ref());
            let even = size[0] > 0.0 && size == [size[0]; 3];
            if !even || is.at.k != [0.0; 3] || stretch.is_some() {
                // Where its front is in the picture. What is flat there has none.
                facing = unit(apply(&axes, front)).unwrap_or(facing);
            }
            axes
        } else {
            *turn
        };
        let on = Stood {
            at: subtract(p, apply(&axes, entity.pivot)),
            axes,
            turn: *turn,
            q: turned.q,
        };
        let (mut boxes, mut seen) = (Few::default(), Few::default());
        for one in all {
            let (place, axes, q) = one.place(&on);
            let mut what = one.what;
            if let (What::Camera(lens), Some(focus)) = (&mut what, focus) {
                let look = (Camera { place, ..*lens }).axes();
                let look = look.map_or([0.0; 3], |[.., back]| back.map(|x| -x));
                let on = |focus: &Focus| {
                    let (at, why) = self.sharp_on(is.id, focus);
                    let far = at.map(|at| dot(subtract(at, place.at), look));
                    let behind = far.filter(|far| *far <= 0.0);
                    let behind = behind.map(|_| "what it is sharp on is behind it".to_string());
                    (far.map(|far| far.max(0.0)), why.or(behind))
                };
                let mut why = Vec::new();
                let nearest = (Camera {
                    focus_m: Some(0.0),
                    ..*lens
                })
                .sharp_at();
                let nearest = nearest.unwrap_or_default();
                lens.focus_m = rig::focus(focus, known.time, nearest, on, &mut why);
                why.retain(|why| !say.contains(why));
                say.extend(why);
            }
            if let What::Shape(shape, ..) = &what {
                let middle = add(place.at, apply(&axes, shape.middle()));
                let half = [0, 1, 2].map(|i| {
                    let sizes = axes.iter().zip(shape.size);
                    sizes.map(|(axis, size)| (axis[i] * size).abs() / 2.0).sum()
                });
                boxes.push((middle, half));
            }
            let facing = match &what {
                What::Light(..) | What::Camera(..) => apply(&axes, [0.0, 0.0, -1.0]),
                What::Point(..) if one.is_moved => unit(apply(&axes, front)).unwrap_or(facing),
                _ => facing,
            };
            let sizes = place.turn.0.as_flattened();
            if !(place.at.iter().chain(&facing).all(|x| x.is_finite())
                && sizes.iter().all(|x| x.is_finite()))
            {
                return Err("a number in it is too large".into());
            }
            if let What::Camera(lens) = what
                && (Camera { place, ..lens }).axes().is_none()
            {
                return Err("its lens or its sensor has no size".into());
            }
            seen.push(Seen {
                what,
                place,
                q,
                facing,
            });
        }
        let (middle, top) = around(&boxes).unwrap_or((p, p[1]));
        if !p
            .iter()
            .chain(&facing)
            .chain([&speed])
            .all(|x| x.is_finite())
        {
            return Err("a number in it is too large".into());
        }
        Ok(Stands {
            all: seen,
            q: turned.q,
            whereabouts: Whereabouts {
                p,
                middle,
                top,
                facing,
                speed,
                within,
            },
            seen: keyed.show.picture,
            shadow: keyed.show.shadow,
            sized,
            say,
        })
    }
}

/// The middle of the box around all of these, each with its own middle and half its size, and how
/// high that reaches. `None` when there are none.
fn around(all: &Few<([f64; 3], [f64; 3])>) -> Option<([f64; 3], f64)> {
    if let (Some((middle, half)), None) = (all.iter().next(), all.iter().nth(1)) {
        return Some((*middle, middle[1] + half[1]));
    }
    let end = |i: usize, side: f64| {
        let ends = all.iter().map(|(middle, half)| middle[i] + side * half[i]);
        ends.reduce(|a, b| if side < 0.0 { a.min(b) } else { a.max(b) })
    };
    let ends = [0, 1, 2].map(|i| Some([end(i, -1.0)?, end(i, 1.0)?]));
    let [x, y, z] = ends;
    let middle = [x?, y?, z?].map(|[a, b]| (a + b) / 2.0);
    Some((middle, y?[1]))
}

/// Where `motion` has something with what a camera stands on, in what it goes along with. `below`
/// is where that stands without it. `None` when it does not say that.
#[must_use]
pub fn on_rig_at(
    project: &Project,
    id: PlacementId,
    motion: &Motion,
    below: [f64; 3],
    now: Now,
) -> Option<[f64; 3]> {
    let lies = laid_at(project, id, motion, Some(below), now);
    let on = rig_of(project, id, motion, now.own).and_then(|rig| {
        rig.place(lies.unwrap_or(below), &|| Ok(below), now.own)
            .ok()?
    });
    on.map(|[_, p]| p).or(lies)
}

/// Where the dolly of a camera is, in what it goes along with: without its arm, and without what
/// puts it right. When only a part of its layer counts, it is where all of that would have it,
/// because a place in there is written like that. `own_time` is a moment of its own time. `None`
/// when nobody can say.
#[must_use]
pub fn dolly_at(project: &Project, id: PlacementId, own_time: Time) -> Option<[f64; 3]> {
    let (scene, is) = project.placements.get(&id)?;
    let stands = || fixed(&is.at.p, "position").copied();
    let of = (*scene, id);
    let (motion, held) = motion_of(project, of);
    if held.is_some() {
        return None;
    }
    let stack = motion.map_or(Vec::new(), |all| {
        stack(all, own_time, false, &mut Vec::new())
    });
    let kept = &mut Kept::default();
    let now = Now::by(&is.clock, own_time);
    let lies = places(kept, project, of, &stack, now, &stands, None).ok()?;
    let lies = lies.p.map_or_else(stands, Ok).ok()?;
    let Some(rig) = Stand::of(&stack, 1) else {
        return Some(lies);
    };
    let on = rig.whole().place(lies, &stands, own_time).ok()?;
    Some(on.map_or(lies, |[_, p]| p))
}

/// The other way around: where something has to be without what a camera stands on, so that it is
/// at `p` with that, at `own_time`. `moves` is whether it goes there, or else stands there all the
/// time. `None` when what it stands on alone says where it is.
#[must_use]
pub fn under_rig(
    project: &Project,
    id: PlacementId,
    own_time: Time,
    p: [f64; 3],
    moves: bool,
) -> Option<[f64; 3]> {
    let (scene, is) = project.placements.get(&id)?;
    let motion = project.motions.get(&(*scene, id));
    let Some(rig) = motion.and_then(|motion| rig_of(project, id, motion, own_time)) else {
        return Some(p);
    };
    back(p, |lies| {
        let stands = || match moves {
            true => fixed(&is.at.p, "position").copied(),
            false => Ok(lies),
        };
        let on = rig.place(lies, &stands, own_time).ok()?;
        Some(on.map_or(lies, |[_, p]| p))
    })
}

/// What counts of what a camera stands on, whatever is only looked at.
fn rig_of<'a>(
    project: &Project,
    id: PlacementId,
    motion: &'a Motion,
    time: Time,
) -> Option<Stand<'a>> {
    let entity = project
        .entities
        .get(&project.placements.get(&id)?.1.entity)?;
    let stack = stack(motion, time, false, &mut Vec::new());
    Stand::of(&stack, Rig::LEVELS.len()).filter(|_| entity.has_kind("camera"))
}

/// What is written about a placement.
pub(crate) struct Found<'a> {
    pub is: Result<(&'a Placement, &'a Entity), String>,
    pub motion: Option<&'a Motion>,
    /// Why its motion does not count.
    held: Option<String>,
    /// How many levels of what it stands on are looked at, and how many layers can turn it.
    levels: usize,
    turning: usize,
    /// Its own time, when its clock does not say that.
    own: Option<Time>,
    project: &'a Project,
}

impl<'a> Found<'a> {
    pub fn of(project: &'a Project, scene: SceneId, id: PlacementId) -> Self {
        Self::with(project, scene, id, project.placements.get(&id))
    }

    /// The same for whoever goes through all of them and has it already.
    pub fn with(
        project: &'a Project,
        scene: SceneId,
        id: PlacementId,
        is: Option<&'a (SceneId, Placement)>,
    ) -> Self {
        let (is, (motion, held)) = (whole(project, id, is), motion_of(project, (scene, id)));
        let levels = Rig::LEVELS.len();
        Self {
            is,
            motion,
            held,
            levels,
            turning: usize::MAX,
            own: None,
            project,
        }
    }

    /// What lies on top of it in one shot alone.
    pub fn on_top(&self) -> impl Iterator<Item = &'a Layer> {
        let project = self.project;
        let all = self.motion.into_iter();
        let all = all.flat_map(move |motion| on_top(project, motion));
        all.map(|(_, layer)| layer).filter(|layer| layer.on)
    }
}

/// The angles that a layer has in one shot alone.
fn turned_in_shot(layer: &Layer) -> Option<&TurnAxes> {
    let looks = |facing: &Facing| facing.at.is_some() || facing.along.is_some();
    let axes = layer.turning().filter(|_| tells(layer, "facing"));
    axes.filter(|_| !layer.facing.as_ref().is_some_and(looks))
}

/// What of it can be known without the others.
fn known<'a>(
    project: &'a Project,
    scene: SceneId,
    time: Time,
    Found {
        is,
        motion,
        held,
        levels,
        turning,
        own,
        ..
    }: Found<'a>,
) -> Known<'a> {
    let mut say = Vec::from_iter(held);
    let clock = is.as_ref().ok().map(|(is, _)| &is.clock);
    let fast = clock.map_or(1.0, |clock| clock.times_at(time));
    let time = own.unwrap_or_else(|| clock.map_or(time, |clock| clock.own(time)));
    let stack = motion.map_or(Vec::new(), |motion| stack(motion, time, true, &mut say));
    let on_top = motion.map_or(Vec::new(), |motion| {
        that_weigh(&mut on_top(project, motion), time, &mut say)
    });
    for laid in &on_top {
        let Layer { facing, rig, .. } = laid.layer;
        let looks = facing
            .as_ref()
            .is_some_and(|is| is.at.is_some() || is.along.is_some());
        if looks && tells(laid.layer, "facing") {
            say.push("it cannot look at something else in one shot alone yet".into());
        }
        if rig.is_some() {
            say.push("it cannot stand on something else in one shot alone yet".into());
        }
    }
    let mut rig = Stand::of(&stack, levels);
    if let (Some(on), Ok((_, entity))) = (rig, &is) {
        if entity.has_kind("camera") {
            on.say(&mut say);
        } else {
            say.push("only a camera stands on something".into());
            rig = None;
        }
        if stack.iter().filter(|laid| laid.layer.rig.is_some()).count() > 1 {
            say.push("only the uppermost layer says what it stands on".into());
        }
    }
    let own = is.as_ref().ok();
    let own = own.and_then(|is| own_at(project, scene, *is, [&stack, &on_top], time, &mut say));
    Known {
        time,
        fast,
        is,
        motion,
        stack,
        on_top,
        rig,
        levels,
        turning,
        own,
        say,
        spot: Err(String::new()),
        turned: Err(String::new()),
    }
}

/// A placement that can be calculated at all, and its entity.
fn whole<'a>(
    project: &'a Project,
    id: PlacementId,
    is: Option<&'a (SceneId, Placement)>,
) -> Result<(&'a Placement, &'a Entity), String> {
    let (scene, is) = is.ok_or("it is not there")?;
    if let Some(broken) = project.stops(At::Placement(*scene, id)) {
        return Err(broken.say.clone());
    }
    let entity = project.entities.get(&is.entity);
    Ok((is, entity.ok_or("its entity is not there")?))
}

/// Whether only its place and its direction count, because it is nothing but cameras and lights.
#[must_use]
pub fn has_no_size(entity: &Entity) -> bool {
    let mut all = entity.bodies().peekable();
    all.peek().is_some() && all.all(|(_, part)| ["camera", "light"].contains(&&*part.kind))
}

/// Which way it looks before anything turns it.
pub(crate) fn front_of(entity: &Entity) -> [f64; 3] {
    unit(entity.forward).unwrap_or([0.0, 0.0, 1.0])
}
