use kino_document::{
    ANGLES, Change, Channel, Facing, Field, Handle, Is, Json, Key, Keyed, Layer, LayerId, Own,
    Place, PlacementId, SceneId, Step, TakeId, Value, range,
};
use kino_evaluate::{
    Looks, TIME, handles_as_now, is_alone, keys_at, layers_now, looks, numbers_of, order_of, said,
    stays, value_for,
};
use kino_math::{AxisOrder, Time};

use super::entity::check_value;
use super::facing::says_nothing_but;
use super::motion::{BRIEF, New, Spot, When, add_layer, no_use, widen};
use super::placement::not_fixed;
use super::turning::keep_angle;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Says what a value is at a moment, and so makes it change with time. Between two such
    /// moments it goes from the one to the other. `turn.x`, `turn.y` and `turn.z` are the angles
    /// in degrees by which something is turned. They can go around more than once.
    Command "motion.setValueKey" => set_value_key, Edit, Quick,
        ["이 순간의 값", "What a value is at this moment"] when ["placement"],
    SetValueKey {
        /// Whose value it is: something that stands in a scene. Only there it changes.
        of: PlacementId,
        /// The way to the value. `value.overTime` lists all that can change.
        field: String => ["\"at.s\"", "\"body.lens\"", "\"materials.main.base.base_color\""],
        /// The moment of the scene.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The value. Without it what it is then anyway. The layer gets what it needs for that.
        v: Option<Json> => ["[2,2,2]"],
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Takes the moment away at which a value was said, or all of them. Then the value does not
    /// change with time any more. The size, and whether it is seen, stay as they were last.
    Command "motion.deleteKeys" => delete_keys, Edit, Quick,
        ["이 순간의 값 지우기", "Forget a value at this moment"] when ["placement"],
    DeleteKeys {
        /// Whose value it is.
        of: PlacementId,
        /// The way to the value.
        field: String => ["\"at.s\""],
        /// The moment of the scene, as `value.overTime` lists it.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Instead of both the moment of its own time, as `value.overTime` lists it too.
        own: Option<Time>,
        /// Whether all go away, and not only this one. It stays as it is at this moment then.
        all: Option<bool>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says how a value goes on from a moment to the next one.
    Command "motion.setKeyShape" => set_key_shape, Edit, Quick,
        ["다음 값까지 어떻게", "How a value goes on from here"] when ["placement"],
    SetKeyShape {
        /// Whose value it is.
        of: PlacementId,
        /// The way to the value.
        field: String => ["\"at.s\""],
        /// The moment of the scene, as `value.overTime` lists it.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Instead of both the moment of its own time, as `value.overTime` lists it too.
        own: Option<Time>,
        /// `auto` is smooth and never goes too far, `line` is even, `step` waits and jumps, and
        /// `free` goes where the handles say. It begins with those that change nothing.
        shape: Option<String> where ["auto", "line", "step", "free"],
        /// How far from here the handle is on the way in.
        r#in as "in": Option<Json> => ["{\"t\":-235200000,\"v\":[0,0,0]}"],
        /// The same on the way out.
        out: Option<Json> => ["{\"t\":235200000,\"v\":[0,0,0]}"],
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

/// A value that can change, and where its keys are if it has any.
struct Row {
    scene: SceneId,
    id: PlacementId,
    field: String,
    keyed: Keyed,
    spot: Option<Spot>,
    /// Which one it is, and whether it alone says what moves.
    layer: Option<(LayerId, bool)>,
    /// How many values change in the layer, and which of them this is.
    count: Option<usize>,
    index: Option<usize>,
    keys: Vec<Key<Json>>,
    /// Which of the three angles it is, and their order. The keys of those stand with what says
    /// where something looks.
    axis: Option<(usize, AxisOrder)>,
}

impl Row {
    fn of(work: &Work, id: PlacementId, field: String, into: Option<LayerId>) -> Done<Self> {
        let (scene, placement) = work.placement(id)?;
        let own = Own::of(placement, work.entity(placement.entity)?);
        let axis = ANGLES.iter().position(|name| *name == field);
        let keyed = axis.map(|_| Keyed::Number).or_else(|| own.keyed(&field));
        let keyed = keyed.ok_or_else(|| {
            let why = format!("\"{field}\" of {id} cannot change with keys");
            Refusal::bad(why).fix(match field.as_str() {
                "at.p" => "motion.setPointAt says where something is at a moment",
                "at.q" => {
                    "turn.x, turn.y and turn.z are its angles, motion.setFacing says where it looks"
                }
                _ => "value.overTime lists all that can",
            })
        })?;
        let is = own.written(&field).unwrap_or_default();
        if is.get("f").or(is.get("from")).is_some() {
            let why = format!("\"{field}\" is an expression or comes from a rule");
            return Err(Refusal::bad(why).fix("give it a fixed value first"));
        }
        let motion = work.project.motions.get(&(*scene, id));
        let spot = Spot::into(motion, into)?;
        let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
        let all = layer.map_or(&[][..], |layer| &layer.channels);
        // Of two the last one counts, and one without keys never.
        let mut index = all
            .iter()
            .rposition(|one| one.field == field && one.is_about(id) && !one.keys.is_empty());
        let mut keys = index.map_or(Vec::new(), |index| all[index].keys.clone());
        let mut order = AxisOrder::default();
        if let Some(axis) = axis {
            let still = placement.at.q.fixed().ok_or_else(not_fixed)?;
            let axes = layer.and_then(|layer| layer.facing.as_ref()?.axes.as_ref());
            keys = axes.map_or(Ok(Vec::new()), |axes| axes.all()[axis].keys.write().to())?;
            index = (!keys.is_empty()).then_some(axis);
            let turning = layer.and_then(Layer::turning);
            order = turning.map_or_else(|| order_of(still, motion), |axes| axes.order);
        }
        Ok(Self {
            scene: *scene,
            id,
            field,
            keyed,
            spot,
            layer: motion
                .zip(layer)
                .map(|(motion, layer)| (layer.id, is_alone(motion, layer))),
            count: layer.map(|layer| layer.channels.len()),
            index,
            keys,
            axis: axis.map(|axis| (axis, order)),
        })
    }

    fn at(&self) -> Place {
        Place::Motion(self.scene, self.id)
    }

    /// The key at this moment.
    fn key(&self, when: &When) -> Option<usize> {
        let all = self.keys.iter().enumerate();
        let all = all.filter(|(_, key)| when.is(key.t));
        let far = |key: &Key<Json>| key.t.flicks().abs_diff(when.t.flicks());
        Some(all.min_by_key(|(_, key)| far(key))?.0)
    }

    /// The key that is meant: the one that `value.overTime` lists at this moment, also when it
    /// never comes on screen, or else the one that is seen then.
    fn needed(&self, work: &Work, when: &When) -> Done<usize> {
        let clock = &work.placement(self.id)?.1.clock;
        let far = |key: &Key<Json>, t: Time| {
            let listed = clock.seen_at(key.t).unwrap_or(key.t);
            listed.flicks().abs_diff(t.flicks())
        };
        let listed = when.scene.and_then(|t| {
            let all = self.keys.iter().map(|key| far(key, t)).enumerate();
            let all = all.filter(|(_, far)| *far <= BRIEF.unsigned_abs());
            Some(all.min_by_key(|(_, far)| *far)?.0)
        });
        let found = listed.or_else(|| self.key(when));
        let found = found.or_else(|| self.key(&when.in_between()));
        found.ok_or_else(|| {
            let (field, id) = (&self.field, self.id);
            Refusal::unknown(match self.keys.is_empty() {
                true => format!("\"{field}\" of {id} does not change with time"),
                false => format!("nobody said what \"{field}\" of {id} is at this moment"),
            })
        })
    }

    /// The way to the rows of all values that change.
    fn channels(&self) -> Vec<Step> {
        let layer = self.spot.map_or(Vec::new(), |spot| spot.layer().to_vec());
        [layer, vec![Step::Field("channels")]].concat()
    }

    /// The way to its keys.
    fn way(&self) -> Vec<Step> {
        if let Some((axis, _)) = self.axis {
            let to = ["axes", ["x", "y", "z"][axis], "keys"].map(Step::Field);
            return [&self.facing()[..], &to].concat();
        }
        let index = Step::At(self.index.unwrap_or_default());
        [self.channels(), vec![index, Step::Field("keys")]].concat()
    }

    /// The way to what says where it looks.
    fn facing(&self) -> Vec<Step> {
        let layer = self.spot.map_or(Vec::new(), |spot| spot.layer().to_vec());
        [layer, vec![Step::Field("facing")]].concat()
    }

    /// What the layer says about where it looks, with these keys for the one angle.
    fn with_angle(
        &self,
        work: &Work,
        (axis, order): (usize, AxisOrder),
        keys: Vec<Key<Json>>,
    ) -> Done<Facing> {
        let motion = work.project.motions.get(&(self.scene, self.id));
        let layer = motion
            .zip(self.spot)
            .and_then(|(motion, spot)| spot.is(motion));
        let mut facing = layer
            .and_then(|layer| layer.facing.clone())
            .unwrap_or_default();
        let axes = facing.axes.get_or_insert_default();
        axes.all_mut()[axis].keys = keys.write().to()?;
        axes.order = order;
        if !axes.say_something() {
            facing.axes = None;
        }
        Ok(facing)
    }

    /// Whether it is an angle in a layer that adds, and that has none so far and does not say how.
    fn adds_no_turn(&self, work: &Work) -> bool {
        let motion = work.project.motions.get(&(self.scene, self.id));
        let layer = motion.zip(self.spot);
        let layer = layer.and_then(|(motion, spot)| spot.is(motion));
        layer.is_some_and(|is| is.mode == "add" && is.add_by.is_empty() && is.turning().is_none())
    }

    /// The way into one of them.
    fn to(&self, key: usize, name: &'static str) -> Vec<Step> {
        [self.way(), vec![Step::At(key), Step::Field(name)]].concat()
    }

    /// What it is at this moment, whoever says so.
    fn now(&self, work: &Work, t: Time) -> Option<Json> {
        // Layers lay whole directions on each other, so an angle is what this one says.
        let into = self.axis.and(self.layer).map(|(layer, _)| layer);
        said(work.project, self.id, &self.field, t, into, false).map(|said| said.value().1)
    }

    /// What the layer has to say so that it is seen like this.
    fn says(&self, work: &Work, t: Time, v: &Json) -> Done<Json> {
        let Some((layer, _)) = self.layer.filter(|_| self.axis.is_none()) else {
            return Ok(v.clone());
        };
        let is = value_for(work.project, self.id, layer, &self.field, t, v);
        is.ok_or_else(|| no_use(&format!("\"{}\"", self.field)))
    }

    /// Whether it can be this. It is as for the command that says it for all time, only that
    /// what grows can begin with nothing.
    fn check(&self, work: &Work, v: &Json) -> Done {
        if let Some(name) = self.field.strip_prefix("materials.main.base.") {
            if !matches!(v.clone().to(), Ok(Value::<Json>::Fixed(_))) {
                return Err(Refusal::bad("\"v\" should be a value that is fixed"));
            }
            return check_value(name, v);
        }
        let numbers = numbers_of(self.keyed, v, false);
        let fits = match self.keyed {
            Keyed::Switch => matches!(v.is, Is::Bool(_)),
            _ => numbers.is_some(),
        };
        if !fits {
            let what = match self.keyed {
                Keyed::Number => "a number".into(),
                Keyed::Numbers(count) => format!("a list of {count} numbers"),
                Keyed::Color => "a color".into(),
                Keyed::Switch => "true or false".into(),
            };
            return Err(Refusal::bad(format!("\"{}\" should be {what}", self.field)));
        }
        let Some(path) = self.field.strip_prefix("body.") else {
            return Ok(());
        };
        if ["params.size", "params.radius"].contains(&path) {
            let below = numbers.unwrap_or_default().iter().any(|x| *x < 0.0);
            let why = || Refusal::range(format!("\"{}\" has to be 0 or more", self.field));
            return if below { Err(why()) } else { Ok(()) };
        }
        let (_, placement) = work.placement(self.id)?;
        let mut own = Own::of(placement, work.entity(placement.entity)?);
        own.change(&self.field, |_| Some(v.clone()))
            .map_err(Refusal::bad)?;
        // What else is wrong with the body has nothing to do with this value.
        let mut all = range::body(&own.body);
        all.retain(|one| {
            let names = one.path.iter().map(|step| match step {
                Step::Field(name) => name,
                _ => "",
            });
            path.split('.').eq(names)
        });
        within(all)
    }

    /// How far a handle is from the key `at`, which goes to its neighbor at most.
    fn handle(&self, at: usize, name: &str, json: Json) -> Done<Handle<Json>> {
        let handle: Handle<Json> = json.to().map_err(|problem| problem.named(name))?;
        let is_in = name == "in";
        let other = if is_in {
            at.checked_sub(1)
        } else {
            Some(at + 1)
        };
        let other = other.and_then(|at| self.keys.get(at));
        let long = other.map_or(0, |other| {
            other.t.flicks().saturating_sub(self.keys[at].t.flicks())
        });
        let there = if is_in { long..=0 } else { 0..=long };
        if !there.contains(&handle.t.flicks()) {
            let why = "goes back in time or beyond the next moment";
            return Err(Refusal::range(format!("the handle \"{name}\" {why}")));
        }
        if numbers_of(self.keyed, &handle.v, true).is_none() {
            let why = format!("\"v\" of the handle \"{name}\" is another sort of value");
            return Err(Refusal::bad(why));
        }
        Ok(handle)
    }
}

fn set_value_key(work: &mut Work, args: SetValueKey) -> Done {
    let row = Row::of(work, args.of, args.field, args.into)?;
    let when = When::own(work, row.id, args.t, args.film_t)?;
    if let Some(v) = &args.v {
        row.check(work, v)?;
    }
    let there = row.key(&when);
    if there.is_none() {
        when.placed()?;
    }
    let v = match (args.v, there) {
        (Some(v), Some(key)) => {
            let v = row.says(work, row.keys[key].t, &v)?;
            return work.set(row.at(), &row.to(key, "v"), &v);
        }
        (None, Some(_)) => return Ok(()),
        (Some(v), None) => row.says(work, when.t, &v)?,
        // The layer goes on saying what it says.
        (None, None) if !row.keys.is_empty() => {
            keys_at(&row.keys, row.keyed, when.t, false).unwrap_or_default()
        }
        (None, None) => {
            let v = row.now(work, when.t).ok_or_else(|| {
                let why = format!("nobody knows what \"{}\" is at this moment", row.field);
                Refusal::bad(why)
            })?;
            row.says(work, when.t, &v)?
        }
    };
    let after = row.keys.iter().take_while(|key| key.t <= when.t).count();
    let before = after.checked_sub(1).map(|at| row.keys[at].shape.as_str());
    let key = Key {
        t: when.t,
        v,
        shape: before.filter(|is| *is != "free").unwrap_or("auto").into(),
        ..Key::default()
    };
    let (path, index, is) = if row.index.is_some() {
        (row.way(), after, key.write())
    } else {
        let mut layer = Layer::default();
        if let Some(axis) = row.axis {
            let facing = row.with_angle(work, axis, vec![key])?;
            if let Some(spot) = row.spot.filter(|_| row.count.is_some()) {
                if row.adds_no_turn(work) {
                    let by = [&spot.layer()[..], &[Step::Field("addBy")]].concat();
                    work.set(row.at(), &by, &"layer".to_string())?;
                }
                work.set(row.at(), &row.facing(), &facing)?;
                return widen(work, row.at(), spot);
            }
            layer.facing = Some(facing);
        } else {
            layer.channels.push(Channel {
                field: row.field.clone(),
                keys: vec![key],
                ..Channel::default()
            });
        }
        let Some(count) = row.count else {
            let motion = work.project.motions.get(&(row.scene, row.id));
            let (new, ids) = (New::of(motion), (args.take, args.layer));
            return add_layer(work, row.at(), layer, None, [when.t; 2], new, ids);
        };
        (row.channels(), count, layer.channels.remove(0).write())
    };
    let at = row.at();
    work.change(Change::Insert {
        at,
        path,
        index,
        is,
    })?;
    row.spot.map_or(Ok(()), |spot| widen(work, at, spot))
}

fn delete_keys(work: &mut Work, args: DeleteKeys) -> Done {
    let row = Row::of(work, args.of, args.field, args.into)?;
    let when = When::said(work, row.id, [args.t, args.film_t, args.own])?;
    let at = row.at();
    if args.all != Some(true) || row.keys.is_empty() {
        let index = row.needed(work, &when)?;
        if row.keys.len() > 1 {
            let path = row.way();
            return work.change(Change::Remove { at, path, index });
        }
    }
    // What is seen stays. That is not what the key says when the layer counts only in part, and
    // there is nothing to write down when it does not count: then others say it already.
    let last = said(work.project, row.id, &row.field, when.t, None, false);
    let last = last.and_then(|said| said.all[TIME].clone());
    if let Some(axis) = row.axis {
        return forget_angle(work, &row, axis, when.t);
    }
    let (path, index) = (row.channels(), row.index.unwrap_or_default());
    work.change(Change::Remove { at, path, index })?;
    let motion = work.project.motions.get(&(row.scene, row.id));
    if motion.is_some_and(|motion| says_nothing_but(motion, &[])) {
        work.delete(at)?;
    }
    // What only lies on others leaves it to them.
    let alone = row.layer.is_none_or(|(_, alone)| alone);
    let last = last.filter(|v| alone && stays(&row.field, row.keyed, v));
    let Some(last) = last else {
        return Ok(());
    };
    let name = |name: &str| Is::Text(name.into()).into();
    let path: Vec<Json> = row.field.split('.').map(name).collect();
    let at = Place::Placement(row.scene, row.id);
    let change = work.project.change_of(at, &path, Some(last))?;
    work.change(change)
}

/// Takes the last key of an angle away, or all. It stays what it is now, when that is seen and no
/// other layer says something.
fn forget_angle(work: &mut Work, row: &Row, axis: (usize, AxisOrder), t: Time) -> Done {
    let (at, now) = (row.at(), row.now(work, t));
    let motion = work.project.motions.get(&(row.scene, row.id));
    let layer = motion.zip(row.spot);
    let layer = layer.and_then(|(motion, spot)| Some((motion, spot.is(motion)?)));
    let is_seen = layer.is_some_and(|(motion, layer)| {
        let all = layers_now(work.project, row.id, t);
        let counts = all.iter().any(|now| now.layer.id == layer.id && now.counts);
        counts && is_alone(motion, layer) && matches!(looks(motion, layer), Looks::Turned(_))
    });
    let facing = row.with_angle(work, axis, Vec::new())?;
    let to = (facing != Facing::default()).then(|| facing.write());
    let path = row.facing();
    work.change(Change::Set { at, path, to })?;
    let motion = work.project.motions.get(&(row.scene, row.id));
    if motion.is_some_and(|motion| says_nothing_but(motion, &[])) {
        work.delete(at)?;
    }
    match now.filter(|_| is_seen) {
        Some(v) => keep_angle(work, row.scene, row.id, axis, &v),
        None => Ok(()),
    }
}

fn set_key_shape(work: &mut Work, args: SetKeyShape) -> Done {
    let row = Row::of(work, args.of, args.field, args.into)?;
    let when = When::said(work, row.id, [args.t, args.film_t, args.own])?;
    let key = row.needed(work, &when)?;
    if let Some(shape) = &args.shape {
        let fix = "auto, line, step or free";
        if !["auto", "line", "step", "free"].contains(&shape.as_str()) {
            return Err(Refusal::bad(format!("there is no \"{shape}\"")).fix(fix));
        }
        if row.keyed == Keyed::Switch && shape != "step" {
            let why = format!("there is nothing between on and off for \"{}\"", row.field);
            return Err(Refusal::bad(why).fix("step"));
        }
    } else if args.r#in.is_none() && args.out.is_none() {
        return Err(Refusal::bad(
            "\"shape\", \"in\" or \"out\" says what to change",
        ));
    }
    let (into, out) = (args.r#in, args.out);
    let mut handles = [(key, "in", into), (key, "out", out)]
        .into_iter()
        .filter_map(|(at, name, json)| Some((at, name, row.handle(at, name, json?))))
        .map(|(at, name, handle)| Ok((at, name, handle?)))
        .collect::<Done<Vec<_>>>()?;
    if args.shape.as_deref() == Some("free") && row.keys[key].shape != "free" {
        let [out, into] =
            handles_as_now(&row.keys, row.keyed, key).map_or([None, None], |both| both.map(Some));
        let said = handles.iter().any(|(_, name, _)| *name == "out");
        let next = row.keys.get(key + 1);
        if let Some(out) = out.filter(|_| !said && row.keys[key].out.is_none()) {
            handles.push((key, "out", out));
        }
        if let Some(into) = into.filter(|_| next.is_some_and(|next| next.r#in.is_none())) {
            handles.push((key + 1, "in", into));
        }
    }
    if let Some(shape) = &args.shape {
        work.set(row.at(), &row.to(key, "shape"), shape)?;
    }
    for (at, name, handle) in handles {
        work.set(row.at(), &row.to(at, name), &handle)?;
    }
    Ok(())
}
