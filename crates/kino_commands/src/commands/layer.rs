//! What lies on what when several layers move one thing.

use kino_document::{
    Change, Field, Json, Key, Keyed, Keys, Layer, LayerId, Own, Place, PlacementId, Step, TakeId,
    Value,
};
use kino_evaluate::cut;
use kino_math::Time;

use super::motion::{BRIEF, New, When, add_layer, place_among};
use crate::about::define;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, there};

define! {
    /// Lays an empty layer on what moves something. What is changed in it changes what is seen, and
    /// nothing below it. As long as it is empty, all stays as it is.
    Command "layer.add" => add, Edit, Quick,
        ["겹 얹기", "Lay a new layer on this motion"] when ["placement"],
    Add {
        /// What moves.
        placement: PlacementId,
        /// The new layer.
        layer: LayerId = new,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Whether it says how much more, or covers what is below it. Without it `add`.
        mode: Option<String> where ["add", "over"],
        /// How the angles of one that adds are added: all three as one turn in its own axes, or
        /// each to the same one below. Without it `layer`.
        add_by as "addBy": Option<String> where ["layer", "axes"],
        /// What it is called.
        name: Option<Called>,
        /// How many layers are below it. Without it all are.
        index: Option<i64>,
    }

    /// Says how a layer counts. Only what is said changes.
    Command "layer.set" => set, Edit, Quick,
        ["겹 고치기", "How a layer counts"] when ["placement"],
    SetLayer {
        /// What moves.
        placement: PlacementId,
        /// The layer.
        layer: LayerId,
        /// What it is called.
        name: Option<Called>,
        /// Whether it counts at all.
        on: Option<bool>,
        /// Whether only this one is seen, and others that say so too. A film that is made has all.
        solo: Option<bool>,
        /// Whether nobody can change it. Nothing else can be said together with that.
        locked: Option<bool>,
        /// Which values it is about: `position`, `facing` and any that has keys. None is all.
        fields: Option<Vec<String>> => ["[\"position\"]"],
        /// Whether it says how much more, or covers what is below it. What is in it stays, and so
        /// means something else then.
        mode: Option<String> where ["add", "over"],
        /// How the angles of one that adds are added: all three as one turn in its own axes, or
        /// each to the same one below. One that begins to add gets `layer`.
        add_by as "addBy": Option<String> where ["layer", "axes"],
        /// How much of it counts: 1 is all, and 0 is nothing.
        weight: Option<f64> => ["0.5"],
        /// Only with `weight`: the moment of the scene at which it is this much. Without a moment
        /// it always is.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Puts a layer between two others, or below or on top of all.
    Command "layer.reorder" => reorder, Edit, Quick,
        ["겹 차례 바꾸기", "Lay a layer somewhere else"] when ["placement"],
    Reorder {
        /// What moves.
        placement: PlacementId,
        /// The layer.
        layer: LayerId,
        /// How many of the others are below it.
        index: i64,
    }

    /// Takes a layer away. What is below it is seen again as it was.
    Command "layer.delete" => delete, Delete, Quick,
        ["겹 지우기", "Take a layer away"] when ["placement"],
    Remove {
        /// What moves.
        placement: PlacementId,
        /// The layer.
        layer: LayerId,
    }

    /// Lets a layer go away gently, so that it does nothing from a moment on, or nothing until then.
    Command "layer.fade" => fade, Edit, Quick,
        ["겹이 스며들어 사라지기", "Let a layer have no effect from here"] when ["placement"],
    Fade {
        /// What moves.
        placement: PlacementId,
        /// The layer.
        layer: LayerId,
        /// The moment of the scene from which on, or up to which, it does nothing.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// How long it takes until then, or from then on. It does not begin before the scene does.
        len: Time => ["352800000"],
        /// Whether it does nothing after the moment, or before it. Without it `after`.
        side: Option<String> where ["after", "before"],
    }
}

/// A layer of the take that counts, whoever made it.
pub struct One {
    pub at: Place,
    /// The way to all layers of the take, and how many there are.
    pub layers: Vec<Step>,
    count: usize,
    /// Which of them it is.
    pub index: usize,
    pub is: Layer,
}

impl One {
    pub fn of(work: &Work, id: PlacementId, layer: LayerId) -> Done<Self> {
        let scene = work.placement(id)?.0;
        let motion = work.project.motions.get(&(scene, id));
        let found = motion.and_then(|motion| {
            let all = motion.layers();
            let index = all.iter().position(|one| one.id == layer)?;
            Some((motion.hand_layer().0?, all, index))
        });
        let (take, all, index) = there(found, "layer", layer)?;
        let [takes, layers] = ["takes", "layers"].map(Step::Field);
        Ok(Self {
            at: Place::Motion(scene, id),
            layers: vec![takes, Step::At(take), layers],
            count: all.len(),
            index,
            is: all[index].clone(),
        })
    }

    fn put(&self, work: &mut Work, name: &'static str, to: &dyn Field) -> Done {
        let own = [Step::At(self.index), Step::Field(name)];
        work.set(self.at, &[&self.layers[..], &own].concat(), to)
    }

    /// The keys of its weight, or none when that does not change.
    fn weights(&self) -> Done<(Vec<Key<Json>>, f64)> {
        match &self.is.weight {
            Value::Fixed(w) => Ok((Vec::new(), *w)),
            Value::Keys(Keys { keys, .. }) => Ok((keys.write().to()?, 0.0)),
            _ => {
                let why = "the weight of this layer is an expression or comes from a rule";
                Err(Refusal::bad(why).fix("give it a fixed weight first"))
            }
        }
    }

    fn weigh(&self, work: &mut Work, keys: Vec<Key<Json>>) -> Done {
        let keys = Keys {
            keys,
            ..Keys::default()
        };
        self.put(work, "weight", &Value::Keys(keys))
    }
}

/// Whether a layer can be about all of these: where something is, how it is turned, and what has
/// keys. What it is about already is allowed too.
fn can_be_about(work: &Work, id: PlacementId, is: &Layer, fields: &[String]) -> Done {
    let placement = &work.placement(id)?.1;
    let own = Own::of(placement, work.entity(placement.entity)?);
    let there = is.channels.iter().map(|row| &row.field).chain(&is.fields);
    let there: Vec<_> = there.collect();
    let wrong = |field: &&String| {
        let can = ["position", "facing"].contains(&field.as_str()) || there.contains(field);
        !can && own.keyed(field).is_none()
    };
    let Some(field) = fields.iter().find(wrong) else {
        return Ok(());
    };
    let why = format!("a layer cannot be about \"{field}\" here");
    Err(Refusal::bad(why).fix("position, facing or a value that can have keys"))
}

fn add(work: &mut Work, args: Add) -> Done {
    let id = args.placement;
    let mode = args.mode.unwrap_or_else(|| "add".into());
    let usual = if mode == "add" { "layer" } else { "" };
    let at = Place::Motion(work.placement(id)?.0, id);
    let layer = Layer {
        mode,
        add_by: args.add_by.unwrap_or_else(|| usual.into()),
        name: args.name.map(|name| name.0).unwrap_or_default(),
        ..Layer::default()
    };
    let new = match at {
        Place::Motion(scene, id) => New::of(work.project.motions.get(&(scene, id))),
        _ => New::of(None),
    };
    let ids = (args.take, Some(args.layer));
    add_layer(work, at, layer, args.index, [Time::default(); 2], new, ids)
}

fn set(work: &mut Work, args: SetLayer) -> Done {
    let one = One::of(work, args.placement, args.layer)?;
    let mut by = args.add_by;
    if let Some(mode) = &args.mode {
        one.put(work, "mode", mode)?;
        let begins = mode == "add" && one.is.mode != "add" && one.is.add_by.is_empty();
        by = by.or(begins.then(|| "layer".into()));
    }
    if let Some(by) = &by {
        one.put(work, "addBy", by)?;
    }
    if let Some(name) = &args.name {
        one.put(work, "name", &name.0)?;
    }
    if let Some(fields) = &args.fields {
        can_be_about(work, args.placement, &one.is, fields)?;
        one.put(work, "fields", fields)?;
    }
    for (name, to) in [
        ("on", args.on),
        ("solo", args.solo),
        ("locked", args.locked),
    ] {
        if let Some(to) = to {
            one.put(work, name, &to)?;
        }
    }
    let is_then = args.t.is_some() || args.film_t.is_some();
    let Some(w) = args.weight else {
        let why = || Refusal::bad("\"t\" says when the \"weight\" is so much");
        return if is_then { Err(why()) } else { Ok(()) };
    };
    if !w.is_finite() {
        return Err(Refusal::range("\"weight\" has to be a number"));
    }
    if !is_then {
        return one.put(work, "weight", &w);
    }
    let when = When::own(work, args.placement, args.t, args.film_t)?;
    let (mut keys, was) = one.weights()?;
    let key = |t, w: f64| Key {
        t,
        v: w.write(),
        ..Key::default()
    };
    let begins = work.placement(args.placement)?.1.clock.own(Time::default());
    if keys.is_empty() && !when.is(begins) {
        keys.push(key(begins, was));
    }
    let far = |key: &Key<_>| key.t.flicks().abs_diff(when.t.flicks());
    let near = keys.iter_mut().filter(|key| when.is(key.t));
    if let Some(there) = near.min_by_key(|key| far(key)) {
        there.v = w.write();
    } else {
        when.placed()?;
        let after = keys.partition_point(|key| key.t <= when.t);
        let mut new = key(when.t, w);
        if let Some(before) = after.checked_sub(1).map(|at| &keys[at].shape)
            && before != "free"
        {
            new.shape.clone_from(before);
        }
        keys.insert(after, new);
    }
    one.weigh(work, keys)
}

fn reorder(work: &mut Work, args: Reorder) -> Done {
    let one = One::of(work, args.placement, args.layer)?;
    let to = place_among(args.index, one.count - 1)?;
    work.change(Change::Move {
        at: one.at,
        path: one.layers,
        from: one.index,
        to,
    })
}

fn delete(work: &mut Work, args: Remove) -> Done {
    let one = One::of(work, args.placement, args.layer)?;
    let Place::Motion(scene, id) = one.at else {
        return Ok(());
    };
    let takes = work.project.motions[&(scene, id)].takes.iter();
    if takes.map(|take| take.layers.len()).sum::<usize>() == 1 {
        return work.delete(one.at);
    }
    let (at, path, index) = (one.at, one.layers, one.index);
    work.change(Change::Remove { at, path, index })
}

fn fade(work: &mut Work, args: Fade) -> Done {
    let one = One::of(work, args.placement, args.layer)?;
    let when = When::own(work, args.placement, args.t, args.film_t)?;
    when.placed()?;
    let t = when.t;
    let before = args.side.as_deref() == Some("before");
    if args.len.flicks() <= BRIEF {
        return Err(Refusal::range("\"len\" is at least a millisecond"));
    }
    let clock = &work.placement(args.placement)?.1.clock;
    let (begins, back) = (clock.own(Time::default()), clock.runs_back());
    let far = |by: i64| Time::from_flicks(t.flicks().saturating_add(by));
    let len = args.len.flicks();
    // What comes after is what comes before in a time that runs back. Nobody sees anything before
    // the scene begins.
    let other = match (before, back) {
        (true, false) => far(len),
        (true, true) => far(-len),
        (false, false) => far(-len).max(begins),
        (false, true) => far(len).min(begins),
    };
    let before = before != back;
    let (mut keys, fixed) = one.weights()?;
    if keys.is_empty() {
        keys.push(Key {
            t: other,
            v: fixed.write(),
            ..Key::default()
        });
    }
    let nothing = Key {
        t,
        v: 0.0.write(),
        shape: "line".into(),
        ..Key::default()
    };
    // From here on, or up to here, all stays as it is.
    let near = BRIEF.unsigned_abs();
    let at = cut(&mut keys, Keyed::Number, other, near);
    // At the beginning of the scene there is no time to go away in.
    let stays = usize::from(keys[at].t.flicks().abs_diff(t.flicks()) > near);
    if before {
        keys.drain(..at + 1 - stays);
        keys.insert(0, nothing);
    } else {
        (keys[at].shape, keys[at].out) = ("line".into(), None);
        keys.truncate(at + stays);
        keys.push(nothing);
    }
    one.weigh(work, keys)
}
