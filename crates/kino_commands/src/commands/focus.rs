//! On what a camera is sharp, and how that goes over from one thing to the next.

use kino_document::{
    Change, During, Field, Focus, Is, Layer, LayerId, Place, PlacementId, SceneId, Step, TakeId,
    Target, Usual, Value,
};
use kino_evaluate::focus_shown;
use kino_math::Time;

use super::facing::says_nothing_but;
use super::motion::{New, Spot, add_layer};
use super::pace::MOMENT;
use super::rig::begins;
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work, there, tidy};

define! {
    /// Says on what a camera is sharp, from a moment on or always. What is nearer and what is
    /// farther away is blurred then as its lens and its aperture do that. As long as nobody says
    /// it, all is sharp.
    Command "camera.setFocus" => set_focus, Edit, Quick,
        ["초점 맞추기", "Focus a camera"] when ["aimed"],
    SetFocus {
        /// The camera in the scene.
        camera: PlacementId,
        /// What it is sharp on, wherever that goes.
        target: Option<PlacementId>,
        /// At which point of the target, in its own axes, as `view.pick` says it. Without it on
        /// where it stands.
        p: Option<[f64; 3]> => ["[0,1.6,0]"],
        /// Instead of a target how far away, in meters along the way that the camera looks.
        distance: Option<f64> => ["3"],
        /// The moment of the scene from which on it is so. Without one it is always so, as long as
        /// nothing else is said.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// How long it takes to go over from what was sharp before. Without it as long as is usual
        /// (`focus/blend`).
        blend: Option<Time> => ["564480000"],
        /// Which part is changed, from 0, as `camera.focus` counts them. Without it the one that
        /// begins at this moment, or a new one.
        span: Option<i64> => ["0"],
        /// The layer that says so. Without it the uppermost that was made by hand and says it.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }

    /// Takes away on what a camera is sharp. Without `span` all is sharp again.
    Command "camera.deleteFocus" => delete_focus, Delete, Quick,
        ["초점 지우기", "Take the focus of a camera away"] when ["aimed"],
    DeleteFocus {
        /// The camera in the scene.
        camera: PlacementId,
        /// Which part, from 0. The one before goes on then.
        span: Option<i64> => ["0"],
        /// As for `camera.setFocus`.
        into: Option<LayerId>,
    }
}

/// The parts that are meant, and where they are written.
struct On {
    scene: SceneId,
    id: PlacementId,
    spot: Option<Spot>,
    is: Vec<Focus>,
}

impl On {
    fn of(work: &Work, id: PlacementId, into: Option<LayerId>) -> Done<Self> {
        let scene = work.placement(id)?.0;
        work.camera(scene, id)?;
        let motion = work.project.motions.get(&(scene, id));
        let shown = motion.and_then(|motion| focus_shown(motion, into));
        let spot = Spot::into(motion, into.or(shown.map(|layer| layer.id)))?;
        let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
        let is = layer.map_or_else(Vec::new, |layer| layer.focus.clone());
        let spot = spot.filter(|_| layer.is_some());
        Ok(Self {
            scene,
            id,
            spot,
            is,
        })
    }

    fn at(&self, span: i64) -> Done<usize> {
        let at = usize::try_from(span).ok();
        there(at.filter(|at| *at < self.is.len()), "part", span)
    }

    fn way(&self, more: &[Step]) -> Vec<Step> {
        let layer = self.spot.map_or_else(Vec::new, |spot| spot.layer().into());
        [&layer[..], &[Step::Field("focus")], more].concat()
    }

    /// Puts a new part there, before the one that has this number now.
    fn add(self, work: &mut Work, index: usize, part: Focus, new: Ids) -> Done {
        let at = Place::Motion(self.scene, self.id);
        if self.spot.is_none() {
            let layer = Layer {
                focus: vec![part],
                ..Layer::default()
            };
            let named = New::of(work.project.motions.get(&(self.scene, self.id)));
            return add_layer(work, at, layer, None, [Time::default(); 2], named, new);
        }
        if self.is.is_empty() {
            return work.set(at, &self.way(&[]), &vec![part]);
        }
        work.change(Change::Insert {
            at,
            path: self.way(&[]),
            index,
            is: part.write(),
        })
    }

    /// Writes only what is different, so that whatever else changes there can still be taken back.
    fn change(&self, work: &mut Work, n: usize, now: &Focus) -> Done {
        let at = Place::Motion(self.scene, self.id);
        let was = &self.is[n];
        let fields = |part: &Focus| {
            [
                ("range", part.range.write()),
                ("blend", part.blend.write()),
                ("target", part.target.write()),
                ("p", part.p.write()),
                ("distance", part.distance.write()),
            ]
        };
        for ((name, was), (_, now)) in fields(was).into_iter().zip(fields(now)) {
            if was != now {
                let path = self.way(&[Step::At(n), Step::Field(name)]);
                let to = Some(now).filter(|now| now.is != Is::Nothing);
                work.change(Change::Set { at, path, to })?;
            }
        }
        Ok(())
    }
}

type Ids = (Option<TakeId>, Option<LayerId>);

/// What it is sharp on, as it is written. Whatever is not said stays.
fn say(work: &Work, on: &On, args: &SetFocus, part: &mut Focus) -> Done {
    let limits = args.p.iter().flatten().any(|x| !x.is_finite());
    if limits {
        return Err(Refusal::range("\"p\" is endlessly far away"));
    }
    match (args.target, args.distance) {
        (Some(_), Some(_)) => {
            let why = "it is sharp on a target or at a distance, and not both";
            return Err(Refusal::bad(why).fix("leave out \"target\" or \"distance\""));
        }
        (Some(target), None) => {
            if target == on.id {
                return Err(Refusal::bad("it cannot be sharp on itself"));
            }
            if work.placement(target)?.0 != on.scene {
                return Err(Refusal::bad(format!("{target} stands in another scene")));
            }
            part.target = Some(Target {
                placement: Some(target),
                ..Target::default()
            });
            (part.p, part.distance) = (args.p.map(tidy), None);
        }
        (None, Some(far)) => {
            if args.p.is_some() {
                return Err(Refusal::bad("only a target has a point \"p\""));
            }
            if !(far.is_finite() && far > 0.0) {
                return Err(Refusal::range(format!("\"distance\" cannot be {far}"))
                    .fix("write more than 0 meters"));
            }
            (part.target, part.p) = (None, None);
            part.distance = Some(Value::Fixed(far));
        }
        (None, None) if part.target.is_none() && args.p.is_some() => {
            return Err(Refusal::bad("only a target has a point \"p\""));
        }
        (None, None) => part.p = args.p.map(tidy).or(part.p),
    }
    if part.target.is_none() && part.distance.is_none() {
        let why = "nobody said on what it is to be sharp";
        return Err(Refusal::bad(why).fix("add \"target\" or \"distance\""));
    }
    if let Some(blend) = args.blend {
        if blend < Time::default() {
            return Err(Refusal::range("\"blend\" is no less than no time"));
        }
        part.blend = blend;
    }
    Ok(())
}

fn set_focus(work: &mut Work, args: SetFocus) -> Done {
    let on = On::of(work, args.camera, args.into)?;
    let range = match (args.t, args.film_t) {
        (None, None) => None,
        (t, film_t) => {
            let (t, back) = begins(work, on.id, [t, film_t, None])?;
            let t = t.unwrap_or_default();
            // When its time runs back, it begins on screen at its end.
            Some(match back {
                true => During {
                    from: During::NO_BEGINNING,
                    end: Some(Time::from_flicks(t.flicks().saturating_add(MOMENT))),
                },
                false => During { from: t, end: None },
            })
        }
    };
    let same = |range: During| {
        let mut all = on.is.iter();
        all.position(|part| match range.never_begins() {
            true => part.range.end == range.end,
            false => part.range.from == range.from,
        })
    };
    let span = match (args.span, range, on.is.len()) {
        (Some(span), ..) => Some(on.at(span)?),
        (None, Some(range), _) => same(range),
        (None, None, 0) => None,
        (None, None, 1) => Some(0),
        (None, None, count) => {
            let why = format!("it is sharp on {count} things one after another");
            let fix = "say from when on in \"t\", or in \"span\" which one, from 0";
            return Err(Refusal::bad(why).fix(fix));
        }
    };
    if let Some(n) = span {
        let mut part = on.is[n].clone();
        say(work, &on, &args, &mut part)?;
        if let Some(range) = range.filter(|_| args.span.is_some()) {
            part.range = During {
                end: range.end.or(part.range.end.filter(|end| *end > range.from)),
                ..range
            };
        }
        return on.change(work, n, &part);
    }
    let mut part = Focus {
        range: range.unwrap_or_default(),
        ..Focus::default()
    };
    say(work, &on, &args, &mut part)?;
    // What comes later on screen lies above. When its time runs back, it comes at its end.
    let (from, last) = (part.range.from, part.range.end);
    let index = on.is.iter().rposition(|is| match last {
        Some(last) => is.range.end.is_none_or(|end| end >= last),
        None => is.range.from <= from,
    });
    let index = index.map_or(0, |at| at + 1);
    if args.blend.is_none() && index > 0 {
        part.blend = Usual::time(work.project.usual.focus.blend);
    }
    on.add(work, index, part, (args.take, args.layer))
}

fn delete_focus(work: &mut Work, args: DeleteFocus) -> Done {
    let on = On::of(work, args.camera, args.into)?;
    let at = Place::Motion(on.scene, on.id);
    let index = args.span.map(|span| on.at(span)).transpose()?;
    if let Some(index) = index.filter(|_| on.is.len() > 1) {
        let path = on.way(&[]);
        return work.change(Change::Remove { at, path, index });
    }
    if on.is.is_empty() {
        return Ok(());
    }
    match work.project.motions.get(&(on.scene, on.id)) {
        Some(motion) if says_nothing_but(motion, &["focus"]) => work.delete(at),
        _ => work.change(Change::Set {
            at,
            path: on.way(&[]),
            to: None,
        }),
    }
}
