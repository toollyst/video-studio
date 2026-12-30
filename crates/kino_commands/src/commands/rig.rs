//! What a camera stands on: a dolly, an arm, a head, the hand that holds it, and what puts that
//! right.

use kino_document::{
    Change, During, Field, Is, Json, Layer, LayerId, Place, PlacementId, Rig, RigPart, SceneId,
    Step, TakeId, Usual,
};
use kino_evaluate::{RIG_KINDS, RigKind, dolly_at, rig_shown};
use kino_math::Time;

use super::facing::says_nothing_but;
use super::motion::{New, Spot, When, add_layer};
use super::pace::MOMENT;
use crate::about::define;
use crate::args::missing;
use crate::envelope::Refusal;
use crate::work::{Done, Work, there, tidy};

define! {
    /// Says what one level under a camera does, or turns that level on and off. Only what is said
    /// changes. A level with nothing yet gets a part that is always so.
    Command "camera.setRig" => set_rig, Edit, Quick,
        ["카메라 층 고치기", "What a camera stands on"] when ["placement"],
    SetRig {
        /// The camera.
        placement: PlacementId,
        /// `base` is a dolly, `arm` a crane, `head` a tripod head, `hand` the hand that holds it,
        /// and `fix` puts the picture right at the end.
        level: String where ["base", "arm", "head", "hand", "fix"],
        /// Whether the level does anything.
        on: Option<bool>,
        /// Which part of the level, from 0. Not needed when there is only one.
        span: Option<i64> => ["0"],
        /// What the part does: `path` or `stay` for the base, `arm`, `look` or `turn` for the
        /// head, `shake`, and `add` for the last one. What did not shake before does it as is
        /// usual, where nothing else is said.
        kind: Option<String> where ["path", "stay", "arm", "look", "turn", "shake", "add"],
        /// The moment of the scene at which it begins.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Instead of both the moment of its own time at which it begins on screen. That is where
        /// `camera.explain` says that it begins, or 705600 before its end when that time runs back.
        own: Option<Time>,
        /// How long it goes on. Without it as long as before, and what had no end still has none.
        len: Option<Time>,
        /// `true` takes its end away, and without `t` also its beginning.
        always: Option<bool>,
        /// How long it takes to change over to it, and away from it.
        blend: Option<Time>,
        /// Its numbers by their names, in meters and degrees: `length raise swing` of an arm, `pan
        /// tilt roll` of a head and at the end, `size roll speed` of a hand. `null` takes one away.
        values: Option<Json> => ["{\"length\":2,\"raise\":30}", "{\"pan\":10}"],
        /// Where it stays, or how much further it goes at the end, in meters. What begins to stay
        /// without this does so where the dolly is when the part begins.
        p: Option<[f64; 3]>,
        /// The moment of the scene at which the dolly is where it stays, for a part that is
        /// always so and says no `p`.
        now: Option<Time>,
        /// Instead of `now` the moment of the film, as the shot on screen shows it.
        film_now as "nowT": Option<Time>,
        /// What a `look` looks at.
        target: Option<PlacementId>,
        /// Another number is another hand.
        seed: Option<i64>,
        /// The layer that says so. Without it the uppermost that has a rig, or was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }

    /// Lets a level under a camera do something else from a moment on. What it did before goes on
    /// until this has come in.
    Command "camera.addSpan" => add_span, Edit, Quick,
        ["카메라 층에 구간 더하기", "Let a camera do something else from here"]
        when ["placement", "here"],
    AddSpan {
        /// The camera.
        placement: PlacementId,
        /// As for `camera.setRig`.
        level: String where ["base", "arm", "head", "hand", "fix"],
        /// What it does: the first of the level without it, and `look` with a `target`.
        kind: Option<String> where ["path", "stay", "arm", "look", "turn", "shake", "add"],
        /// The moment of the scene at which it begins.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// How long it goes on. Without it there is no end, or no beginning where its own time runs
        /// back, and only a later one covers it.
        len: Option<Time>,
        /// How long it takes to change over. Without it as long as the one before still goes on,
        /// or as long as is usual (`rig/blend`) when that has no end.
        blend: Option<Time> => ["352800000"],
        /// As for `camera.setRig`.
        values: Option<Json> => ["{\"length\":2,\"raise\":30}", "{\"pan\":10}"],
        /// As for `camera.setRig`.
        p: Option<[f64; 3]>,
        /// What a `look` looks at.
        target: Option<PlacementId>,
        /// Another number is another hand.
        seed: Option<i64>,
        /// As for `camera.setRig`.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }

    /// Takes a part of a level under a camera away.
    Command "camera.deleteSpan" => delete_span, Delete, Quick,
        ["카메라 층의 구간 지우기", "Take a part under a camera away"] when ["placement"],
    DeleteSpan {
        /// The camera.
        placement: PlacementId,
        /// As for `camera.setRig`.
        level: String where ["base", "arm", "head", "hand", "fix"],
        /// Which part of the level, from 0.
        span: i64 => ["0"],
        /// As for `camera.setRig`.
        into: Option<LayerId>,
    }

    /// Lets a camera shake as if a hand held it. Only what is said changes. It is as large in the
    /// picture with every lens.
    Command "camera.setShake" => set_shake, Edit, Quick,
        ["손으로 든 느낌", "Hold a camera in the hand"] when ["placement"],
    SetShake {
        /// The camera.
        placement: PlacementId,
        /// How far the picture goes from side to side, as a part of its width. At
        /// first what is usual (`shake/size`).
        size: Option<f64> => ["0.01"],
        /// How far it leans from side to side, in degrees. At first what is usual
        /// (`shake/roll`).
        roll: Option<f64> => ["0.3"],
        /// How many times as fast.
        speed: Option<f64> => ["1.5"],
        /// How it goes: how fast each of the movements in it is, as how many random numbers there
        /// are in a second, and how much of it that is beside the others. A truck on a bad road has
        /// more of the fast ones. `[]` is a hand again.
        waves: Option<Vec<[f64; 2]>> => ["[[0.4,1],[6,0.3]]"],
        /// Another number is another hand.
        seed: Option<i64>,
        /// Which part of the level `hand`, from 0. Without it the first that shakes.
        span: Option<i64>,
        /// As for `camera.setRig`.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }
}

/// The rig that is meant, and where it is written.
struct On {
    scene: SceneId,
    id: PlacementId,
    level: &'static str,
    spot: Option<Spot>,
    rig: Rig,
    new: (Option<TakeId>, Option<LayerId>),
}

impl On {
    fn of(
        work: &Work,
        (id, level): (PlacementId, &str),
        into: Option<LayerId>,
        new: (Option<TakeId>, Option<LayerId>),
    ) -> Done<Self> {
        let scene = work.placement(id)?.0;
        work.camera(scene, id)?;
        let level = Rig::LEVELS.into_iter().find(|name| *name == level);
        let level = level
            .ok_or_else(|| Refusal::bad("there is no such level").fix(Rig::LEVELS.join(", ")))?;
        let motion = work.project.motions.get(&(scene, id));
        let shown = motion.and_then(|motion| rig_shown(motion, into));
        let spot = Spot::into(motion, into.or(shown.map(|layer| layer.id)))?;
        let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
        let rig = layer
            .and_then(|layer| layer.rig.clone())
            .unwrap_or_default();
        let spot = spot.filter(|_| layer.is_some());
        Ok(Self {
            scene,
            id,
            level,
            spot,
            rig,
            new,
        })
    }

    /// Two cameras do not shake alike. Whoever wants that says the same number for both.
    fn own_seed(&self) -> i64 {
        let id = self.new.1.map_or(self.id.to_string(), |id| id.to_string());
        id.bytes().fold(0, |sum: i64, byte| {
            (sum * 31 + i64::from(byte)) % 0x7fff_ffff
        })
    }

    fn parts(&self) -> &[RigPart] {
        let mut all = self.rig.levels();
        all.find(|(name, _)| *name == self.level)
            .map_or(&[], |(_, all)| all)
    }

    fn parts_mut(&mut self) -> &mut Vec<RigPart> {
        match self.level {
            "base" => &mut self.rig.base,
            "arm" => &mut self.rig.arm,
            "head" => &mut self.rig.head,
            "hand" => &mut self.rig.hand,
            _ => &mut self.rig.fix,
        }
    }

    fn at(&self, span: i64) -> Done<usize> {
        let at = usize::try_from(span)
            .ok()
            .filter(|at| *at < self.parts().len());
        there(at, "part", span)
    }

    /// Writes only what is different, so that whatever else changes there can still be taken back.
    fn write(self, work: &mut Work) -> Done {
        let at = Place::Motion(self.scene, self.id);
        let motion = work.project.motions.get(&(self.scene, self.id));
        let Some(spot) = self.spot else {
            if self.rig == Rig::default() {
                return Ok(());
            }
            let layer = Layer {
                rig: Some(self.rig),
                ..Layer::default()
            };
            let new = New::of(motion);
            return add_layer(work, at, layer, None, [Time::default(); 2], new, self.new);
        };
        let layer = motion.and_then(|motion| spot.is(motion));
        let path = [&spot.layer()[..], &[Step::Field("rig")]].concat();
        if self.rig == Rig::default() {
            return match motion {
                Some(motion) if says_nothing_but(motion, &["rig"]) => work.delete(at),
                _ => work.change(Change::Set { at, path, to: None }),
            };
        }
        let Some(was) = layer.and_then(|layer| layer.rig.clone()) else {
            return work.set(at, &path, &self.rig);
        };
        if was.off != self.rig.off {
            work.set(
                at,
                &[&path[..], &[Step::Field("off")]].concat(),
                &self.rig.off,
            )?;
        }
        for ((level, was), (_, now)) in was.levels().zip(self.rig.levels()) {
            let path = [&path[..], &[Step::Field(level)]].concat();
            let first = was.iter().zip(now).position(|(was, now)| was != now);
            let index = first.unwrap_or(was.len().min(now.len()));
            if now.len() < was.len() {
                work.change(Change::Remove { at, path, index })?;
                continue;
            }
            // One that lets the one before it go on for longer changes that too.
            let old = was.iter().enumerate();
            let is_new = now.len() > was.len();
            let mut inserted = is_new.then(|| {
                (0..now.len()).rfind(|at| was.iter().skip(*at).eq(now.iter().skip(at + 1)))
            });
            let inserted = inserted.take().flatten();
            for (n, was) in old {
                let now = &now[n + usize::from(inserted.is_some_and(|at| at <= n))];
                differs(work, at, &[&path[..], &[Step::At(n)]].concat(), was, now)?;
            }
            if let Some(index) = inserted {
                let is = now[index].write();
                work.change(Change::Insert {
                    at,
                    path,
                    index,
                    is,
                })?;
            }
        }
        Ok(())
    }
}

/// Writes the fields of a part that are different.
fn differs(work: &mut Work, at: Place, to: &[Step], was: &RigPart, now: &RigPart) -> Done {
    let fields = |part: &RigPart| -> [(&'static str, Json); 8] {
        // Each is named, so that a new one cannot be forgotten here.
        let RigPart {
            range,
            kind,
            blend,
            p,
            at,
            values,
            seed,
            waves,
            set: _,
            unknown: _,
        } = part;
        [
            ("range", range.write()),
            ("kind", kind.write()),
            ("blend", blend.write()),
            ("p", p.write()),
            ("at", at.write()),
            ("values", values.write()),
            ("seed", seed.write()),
            ("waves", waves.write()),
        ]
    };
    for ((name, was), (_, now)) in fields(was).into_iter().zip(fields(now)) {
        if was != now {
            let path = [to, &[Step::Field(name)]].concat();
            let to = Some(now).filter(|now| now.is != Is::Nothing);
            work.change(Change::Set { at, path, to })?;
        }
    }
    Ok(())
}

/// What a command says about a part.
#[derive(Default)]
struct Says {
    kind: Option<String>,
    /// From when on in its own time.
    t: Option<Time>,
    /// Whether that is when it begins on screen and its time runs back. Then it is its end.
    back: bool,
    len: Option<Time>,
    always: Option<bool>,
    blend: Option<Time>,
    values: Vec<(String, Option<f64>)>,
    p: Option<[f64; 3]>,
    now: Option<Time>,
    target: Option<PlacementId>,
    seed: Option<i64>,
    waves: Option<Vec<[f64; 2]>>,
}

impl Says {
    /// The numbers by their names, and `null` for one that goes away.
    fn numbers(values: Option<Json>) -> Done<Vec<(String, Option<f64>)>> {
        let why = || Refusal::bad("\"values\" has a number for each name");
        let Some(values) = values else {
            return Ok(Vec::new());
        };
        let Is::Object(all) = values.is else {
            return Err(why());
        };
        let all = all.into_iter().map(|(name, is)| match is.is {
            Is::Nothing => Ok((name, None)),
            Is::Number(_) => Ok((name, Some(is.to::<f64>()?))),
            _ => Err(why()),
        });
        all.collect()
    }

    fn is_empty(&self) -> bool {
        let times = [self.t, self.len, self.blend];
        self.kind.is_none()
            && times.iter().all(Option::is_none)
            && self.always.is_none()
            && self.values.is_empty()
            && self.p.is_none()
            && self.target.is_none()
            && self.seed.is_none()
    }

    /// What a part of this level does when nobody says it.
    fn usual(&self, level: &str) -> &'static str {
        match level {
            "base" if self.p.is_some() => "stay",
            "head" if self.target.is_some() => "look",
            _ => RIG_KINDS
                .iter()
                .find(|kind| kind.level == level)
                .map_or("", |kind| kind.name),
        }
    }

    /// From when until when it is so, if it was so for this long before.
    fn range(&self, was: Option<During>) -> Done<Option<During>> {
        let always = self.always == Some(true);
        match (always, self.t, self.len) {
            (true, _, Some(_)) => Err(Refusal::bad("what is always so has no \"len\"")),
            (true, None, None) => Ok(None),
            (false, None, None) => Ok(was),
            (_, t, len) => {
                // One that never begins keeps its end when only its length is said.
                let never = was.filter(During::never_begins);
                let back = self.back || t.is_none() && never.is_some();
                let from = t.or(was.map(begin)).unwrap_or_default();
                // What begins at a moment is there then, also when that is its end.
                let more = if back { MOMENT } else { 0 };
                let end = Time::from_flicks(from.flicks().saturating_add(more));
                // Nor is it there any more at its other end, as nothing is at its end.
                let less = more - i64::from(back);
                let long = |was: During| {
                    let long = was.end?.flicks().saturating_sub(was.from.flicks());
                    Some(long.saturating_sub(less))
                };
                let was = was.filter(|_| !always && never.is_none()).and_then(long);
                let Some(len) = len.map(Time::flicks).or(was) else {
                    return Ok(Some(match back {
                        true => During {
                            from: During::NO_BEGINNING,
                            end: Some(end),
                        },
                        false => During { from, end: None },
                    }));
                };
                let other = if back {
                    let last = end.flicks().saturating_sub(less);
                    last.checked_sub(len)
                } else {
                    from.flicks().checked_add(len)
                };
                let other = other.filter(|_| len > 0).map(Time::from_flicks);
                let other =
                    other.ok_or_else(|| Refusal::range("\"len\" is longer than no time"))?;
                let (from, end) = if back { (other, end) } else { (from, other) };
                Ok(Some(During {
                    from,
                    end: Some(end),
                }))
            }
        }
    }

    fn put(self, work: &Work, on: &On, part: &mut RigPart) -> Done {
        part.range = self.range(part.range)?;
        let stayed = part.kind == "stay" && part.p.is_some();
        let was = std::mem::take(&mut part.kind);
        let usual = || Some(was.clone()).filter(|was| !was.is_empty());
        let usual = usual().unwrap_or_else(|| self.usual(on.level).into());
        part.kind = self.kind.unwrap_or(usual);
        let kind = known(on.level, &part.kind)?;
        // One that nobody said anything about shakes as is usual, and not not at all.
        if kind.name == "shake" && was != kind.name {
            let usual = &work.project.usual.shake;
            for (name, is) in [("size", usual.size), ("roll", usual.roll)] {
                part.values.insert(name.into(), is);
            }
            part.waves = waves_of(usual.waves.clone());
            part.seed = on.own_seed();
        }
        for (name, is) in self.values {
            let Some((name, _)) = kind.values.iter().find(|(known, _)| *known == name) else {
                return Err(unread(kind, &name));
            };
            let Some(is) = is else {
                part.values.remove(*name);
                continue;
            };
            let fine = match (kind.name, *name) {
                ("shake", "speed") => is > 0.0,
                ("shake", "size") => is >= 0.0,
                _ => true,
            };
            if !(fine && is.is_finite()) {
                return Err(Refusal::range(format!("\"{name}\" cannot be {is}")));
            }
            part.values.insert((*name).into(), is);
        }
        let said = [
            ("p", self.p.is_some()),
            ("at", self.target.is_some()),
            ("seed", self.seed.is_some()),
        ];
        if let Some((name, _)) = said
            .iter()
            .find(|(name, is)| *is && !kind.reads.contains(name))
        {
            return Err(unread(kind, if *name == "at" { "target" } else { name }));
        }
        if let Some(waves) = self.waves {
            if let Some(is) = (waves.iter().flatten()).find(|x| !(x.is_finite() && **x > 0.0)) {
                return Err(Refusal::range(format!("\"waves\" cannot have {is}"))
                    .fix("write pairs of numbers above 0, such as [[0.4,1],[6,0.3]]"));
            }
            part.waves = waves_of(waves);
        }
        // It stays where it is by then, and not where it stood some other time.
        let here = || {
            let from = self.t.or(part.range.map(begin));
            dolly_at(work.project, on.id, from.or(self.now).unwrap_or_default())
        };
        let begins = kind.name == "stay" && !stayed;
        if begins {
            part.p = None;
        }
        if let Some(p) = self.p.or_else(|| begins.then(here).flatten()) {
            if p.iter().any(|x| !x.is_finite()) {
                return Err(Refusal::range("\"p\" is endlessly far away"));
            }
            part.p = Some(tidy(p));
        }
        if let Some(target) = self.target {
            if target == on.id {
                return Err(Refusal::bad("it cannot look at itself"));
            }
            if work.placement(target)?.0 != on.scene {
                return Err(Refusal::bad(format!("{target} stands in another scene")));
            }
            let mut at = part.at.take().unwrap_or_default();
            at.target = kino_document::Target {
                placement: Some(target),
                ..Default::default()
            };
            part.at = Some(at);
        }
        part.seed = self.seed.unwrap_or(part.seed);
        for (name, there) in [("p", part.p.is_some()), ("at", part.at.is_some())] {
            let needed = ["stay", "look"].contains(&kind.name) && kind.reads.contains(&name);
            if needed && !there {
                return Err(missing(if name == "at" { "target" } else { name }));
            }
        }
        if let Some(blend) = self.blend {
            if blend < Time::default() {
                return Err(Refusal::range("\"blend\" is no less than no time"));
            }
            part.blend = blend;
        }
        Ok(())
    }
}

/// A hand is what it is where nothing is said.
fn waves_of(waves: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let is_hand = waves == RigPart::HAND;
    if is_hand { Vec::new() } else { waves }
}

/// The moment of its own time at which it begins. What never does so begins on screen at its end,
/// because that time runs back.
fn begin(is: During) -> Time {
    let end = is.end.filter(|_| is.never_begins());
    end.map_or(is.from, |end| {
        Time::from_flicks(end.flicks().saturating_sub(MOMENT))
    })
}

fn known(level: &str, name: &str) -> Done<&'static RigKind> {
    let of_level = || RIG_KINDS.iter().filter(|kind| kind.level == level);
    of_level().find(|kind| kind.name == name).ok_or_else(|| {
        let names: Vec<_> = of_level().map(|kind| kind.name).collect();
        Refusal::bad(format!("no {level} does \"{name}\"")).fix(names.join(" or "))
    })
}

fn unread(kind: &RigKind, name: &str) -> Refusal {
    let names = kind
        .values
        .iter()
        .map(|(name, _)| *name)
        .chain(kind.reads.iter().copied());
    let names: Vec<_> = names.collect();
    Refusal::bad(format!("\"{}\" does not read \"{name}\"", kind.name))
        .fix(format!("it reads {}", names.join(", ")))
}

fn set_rig(work: &mut Work, args: SetRig) -> Done {
    let mut on = On::of(
        work,
        (args.placement, &args.level),
        args.into,
        (args.take, args.layer),
    )?;
    if let Some(is_on) = args.on {
        on.rig.off.retain(|off| off != on.level);
        if !is_on {
            on.rig.off.push(on.level.into());
        }
    }
    let when = [args.t, args.film_t, args.own];
    let (t, back) = match when {
        [None, None, None] => (None, false),
        _ => begins(work, on.id, when)?,
    };
    let now = if args.now.or(args.film_now).is_some() {
        Some(When::own(work, on.id, args.now, args.film_now)?.t)
    } else {
        None
    };
    let says = Says {
        waves: None,
        kind: args.kind,
        t,
        back,
        len: args.len,
        always: args.always,
        blend: args.blend,
        values: Says::numbers(args.values)?,
        p: args.p,
        now,
        target: args.target,
        seed: args.seed,
    };
    let span = args.span.map(|span| on.at(span)).transpose()?;
    if says.is_empty() {
        return on.write(work);
    }
    let span = match (span, on.parts().len()) {
        (Some(span), _) => span,
        (None, 0 | 1) => 0,
        (None, count) => {
            let why = format!("this level has {count} parts");
            return Err(Refusal::bad(why).fix("say in \"span\" which one, from 0"));
        }
    };
    change(work, on, span, says)
}

/// The moment of its own time at which a part begins on screen, and whether that is its end,
/// because that time runs back.
pub fn begins(work: &Work, id: PlacementId, all: [Option<Time>; 3]) -> Done<(Option<Time>, bool)> {
    let when = When::said(work, id, all)?;
    when.placed()?;
    let back = work.placement(id)?.1.clock.runs_back();
    Ok((Some(when.t), back))
}

/// Changes a part that is there, or makes the first one, which is always so.
fn change(work: &mut Work, mut on: On, span: usize, says: Says) -> Done {
    let mut part = on.parts().get(span).cloned().unwrap_or_default();
    says.put(work, &on, &mut part)?;
    match on.parts_mut().get_mut(span) {
        Some(there) => *there = part,
        None => on.parts_mut().push(part),
    }
    on.write(work)
}

fn add_span(work: &mut Work, args: AddSpan) -> Done {
    let mut on = On::of(
        work,
        (args.placement, &args.level),
        args.into,
        (args.take, args.layer),
    )?;
    let (t, back) = begins(work, on.id, [args.t, args.film_t, None])?;
    let says = Says {
        waves: None,
        kind: args.kind,
        t,
        back,
        len: args.len,
        always: None,
        blend: args.blend,
        values: Says::numbers(args.values)?,
        p: args.p,
        now: None,
        target: args.target,
        seed: args.seed,
    };
    let mut part = RigPart::default();
    says.put(work, &on, &mut part)?;
    let range = part.range.unwrap_or_default();
    let t = range.from;
    // What comes later on screen lies above. When its time runs back, it comes at its end.
    let last = range.end.filter(|_| back);
    let begins = |is: &During| match last {
        Some(last) => is.end.is_none_or(|end| end >= last),
        None => is.from <= t,
    };
    let usual = Usual::time(work.project.usual.rig.blend);
    let below = |part: &RigPart| part.range.as_ref().is_none_or(begins);
    let index = on.parts().iter().rposition(below).map_or(0, |at| at + 1);
    let before = on.parts_mut()[..index].iter_mut().rev();
    let mut before = before.filter_map(|part| part.range.as_mut());
    if let Some(last) = last {
        if args.blend.is_none() && before.any(|is| is.from < last && begins(is)) {
            part.blend = usual;
        }
    } else if let Some(before) = before.find(|is| is.end.is_none_or(|end| end >= t)) {
        let until = part.range.and_then(|range| range.end);
        match (args.blend, &mut before.end) {
            (Some(blend), Some(end)) => {
                let far = t.flicks().saturating_add(blend.flicks());
                *end = (*end).max(Time::from_flicks(far));
            }
            (Some(_), None) => {}
            (None, Some(end)) => {
                let end = until.map_or(*end, |until| until.min(*end));
                part.blend = Time::from_flicks(end.flicks() - t.flicks());
            }
            (None, None) => part.blend = usual,
        }
    }
    on.parts_mut().insert(index, part);
    on.write(work)
}

fn delete_span(work: &mut Work, args: DeleteSpan) -> Done {
    let mut on = On::of(work, (args.placement, &args.level), args.into, (None, None))?;
    let at = on.at(args.span)?;
    on.parts_mut().remove(at);
    on.write(work)
}

fn set_shake(work: &mut Work, args: SetShake) -> Done {
    let on = On::of(
        work,
        (args.placement, "hand"),
        args.into,
        (args.take, args.layer),
    )?;
    let span = args.span.map(|span| on.at(span)).transpose()?;
    let found = span.or_else(|| on.parts().iter().position(|part| part.kind == "shake"));
    let values = [
        ("size", args.size),
        ("roll", args.roll),
        ("speed", args.speed),
    ];
    let says = Says {
        values: values
            .into_iter()
            .filter(|(_, is)| is.is_some())
            .map(|(n, is)| (n.into(), is))
            .collect(),
        seed: args.seed,
        waves: args.waves,
        ..Says::default()
    };
    let span = found.unwrap_or(on.parts().len());
    change(work, on, span, says)
}
