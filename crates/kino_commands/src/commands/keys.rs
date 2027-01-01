use kino_document::{
    ANGLES, Change, Channel, Facing, Field, Handle, Is, Json, Key, Keyed, Layer, LayerId, Own,
    PLACES, Place, PlacementId, PointId, Position, SceneId, Step, TakeId, Value, range,
};
use kino_evaluate::{
    Looks, Now, TIME, as_drawn, covered, follows, handles_as_now, is_alone, keys_at, laid_at,
    layers_now, looks, numbers_of, order_of, path_in, place_for, places_at, said, stays, value_for,
};
use kino_math::{AxisOrder, Time};

use super::entity::check_value;
use super::expose::keeps_no_more;
use super::facing::says_nothing_but;
use super::motion::{BRIEF, New, Spot, When, add_layer, no_use, widen};
use super::placement::{POSITION, not_fixed};
use super::turning::keep_angle;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Says what a value is at a moment, and so makes it change with time. Between two such
    /// moments it goes from the one to the other. `place.x`, `place.y` and `place.z` are where
    /// something is along each axis, in meters, when no path says that. `turn.x`, `turn.y` and
    /// `turn.z` are the angles in degrees by which something is turned. They can go around more
    /// than once.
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
        /// `auto` is smooth and never goes too far, `line` is even, `step` waits and jumps, `jump`
        /// jumps at once and waits, and `free` goes where the handles say. It begins with those
        /// that change nothing.
        shape: Option<String> where ["auto", "line", "step", "jump", "free"],
        /// How far from here the handle is on the way in.
        r#in as "in": Option<Json> => ["{\"t\":-235200000,\"v\":[0,0,0]}"],
        /// The same on the way out.
        out: Option<Json> => ["{\"t\":235200000,\"v\":[0,0,0]}"],
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

/// A value that can change, and where its keys are if it has any.
pub struct Row {
    scene: SceneId,
    pub id: PlacementId,
    pub field: String,
    pub keyed: Keyed,
    pub spot: Option<Spot>,
    /// Which one it is, and whether it alone says what moves.
    layer: Option<(LayerId, bool)>,
    /// How many values change in the layer, and which of them this is.
    count: Option<usize>,
    index: Option<usize>,
    pub keys: Vec<Key<Json>>,
    /// Which of the three angles it is, and their order. The keys of those stand with what says
    /// where something looks.
    pub axis: Option<(usize, AxisOrder)>,
    /// Along which of the three axes it says where something is. Those stand with its path.
    pub place: Option<usize>,
}

const XYZ: [&str; 3] = ["x", "y", "z"];

/// Whether it is a value of this sort.
pub fn fits(keyed: Keyed, v: &Json) -> bool {
    match keyed {
        Keyed::Switch => matches!(v.is, Is::Bool(_)),
        _ => numbers_of(keyed, v, false).is_some(),
    }
}

impl Row {
    pub fn of(work: &Work, id: PlacementId, field: String, into: Option<LayerId>) -> Done<Self> {
        let (scene, placement) = work.placement(id)?;
        let own = Own::of(placement, work.entity(placement.entity)?);
        let axis = ANGLES.iter().position(|name| *name == field);
        let place = PLACES.iter().position(|name| *name == field);
        let keyed = axis.or(place).map(|_| Keyed::Number);
        let keyed = keyed.or_else(|| own.keyed(&field));
        let keyed = keyed.ok_or_else(|| {
            let why = format!("\"{field}\" of {id} cannot change with keys");
            Refusal::bad(why).fix(match field.as_str() {
                "at.p" => {
                    "motion.setPointAt says where something is at a moment, and place.x, place.y \
                     and place.z are the same for each axis"
                }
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
        if let Some(axis) = place {
            placement.at.p.fixed().ok_or_else(not_fixed)?;
            let axes = layer.and_then(Layer::going);
            keys = axes.map_or(Ok(Vec::new()), |axes| axes.all()[axis].keys.write().to())?;
            index = (!keys.is_empty()).then_some(axis);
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
            place,
        })
    }

    pub fn at(&self) -> Place {
        Place::Motion(self.scene, self.id)
    }

    /// The key at this moment.
    pub fn key(&self, when: &When) -> Option<usize> {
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
    pub fn way(&self) -> Vec<Step> {
        if let Some(axis) = self.place {
            let to = ["axes", XYZ[axis], "keys"].map(Step::Field);
            return [&self.position()[..], &to].concat();
        }
        if let Some((axis, _)) = self.axis {
            let to = ["axes", XYZ[axis], "keys"].map(Step::Field);
            return [&self.facing()[..], &to].concat();
        }
        let index = Step::At(self.index.unwrap_or_default());
        [self.channels(), vec![index, Step::Field("keys")]].concat()
    }

    /// The way to what says where it is.
    fn position(&self) -> Vec<Step> {
        let layer = self.spot.map_or(Vec::new(), |spot| spot.layer().to_vec());
        [layer, vec![Step::Field("position")]].concat()
    }

    /// The layer that is meant.
    pub fn is<'a>(&self, work: &'a Work) -> Option<&'a Layer> {
        let motion = work.project.motions.get(&(self.scene, self.id))?;
        self.spot?.is(motion)
    }

    /// What the layer says about where it is, with these keys along the one axis.
    fn with_place(&self, work: &Work, axis: usize, keys: Vec<Key<Json>>) -> Done<Position> {
        let position = self.is(work).and_then(|layer| layer.position.clone());
        let mut position = position.unwrap_or_default();
        let axes = position.axes.get_or_insert_default();
        axes.all_mut()[axis].keys = keys.write().to()?;
        if !axes.say_something() {
            position.axes = None;
        }
        Ok(position)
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
    pub fn to(&self, key: usize, name: &'static str) -> Vec<Step> {
        [self.way(), vec![Step::At(key), Step::Field(name)]].concat()
    }

    /// What it is at this moment, whoever says so.
    fn now(&self, work: &Work, t: Time) -> Option<Json> {
        // Layers lay whole directions on each other, so an angle is what this one says.
        let into = self.axis.and(self.layer).map(|(layer, _)| layer);
        let said = said(work.project, self.id, &self.field, t, into, false)?;
        // Of a layer that is covered it is what that says by itself.
        let its = said.covered_by.and_then(|_| said.its.clone());
        Some(its.unwrap_or_else(|| said.value().1))
    }

    /// Whether it is one of those that something can also be without.
    fn is_nothing(&self, work: &Work, t: Time) -> bool {
        self.now(work, t).is_some_and(|is| is.is == Is::Nothing)
    }

    /// What the layer has to say so that it is seen like this.
    fn says(&self, work: &Work, t: Time, v: &Json) -> Done<Json> {
        let Some((layer, _)) = self.layer.filter(|_| self.axis.is_none()) else {
            return Ok(v.clone());
        };
        if covered(work.project, self.id, layer, &self.field, t, false).is_some() {
            return Ok(v.clone());
        }
        if let Some(axis) = self.place {
            let (_, is) = work.placement(self.id)?;
            let now = Now::by(&is.clock, t);
            let still = is.at.p.fixed().copied();
            let motion = work.project.motions.get(&(self.scene, self.id));
            let seen = motion.and_then(|motion| laid_at(work.project, self.id, motion, still, now));
            let mut p = seen.or(still).ok_or_else(not_fixed)?;
            p[axis] = v.clone().to()?;
            let is = place_for(work.project, self.id, layer, now, p);
            return Ok(is.ok_or_else(|| no_use("its place"))?[axis].write());
        }
        let is = value_for(work.project, self.id, layer, &self.field, t, v);
        is.ok_or_else(|| no_use(&format!("\"{}\"", self.field)))
    }

    /// Whether it can be this. It is as for the command that says it for all time, only that
    /// what grows can begin with nothing.
    pub fn check(&self, v: &Json) -> Done {
        if let Some(name) = self.field.strip_prefix("materials.main.base.") {
            if !matches!(v.clone().to(), Ok(Value::<Json>::Fixed(_))) {
                return Err(Refusal::bad("\"v\" should be a value that is fixed"));
            }
            return check_value(name, v);
        }
        if !fits(self.keyed, v) {
            let what = match self.keyed {
                Keyed::Number => "a number".into(),
                Keyed::Numbers(count) => format!("a list of {count} numbers"),
                Keyed::Color => "a color".into(),
                Keyed::Switch => "true or false".into(),
            };
            return Err(Refusal::bad(format!("\"{}\" should be {what}", self.field)));
        }
        within(range::key(&self.field, v))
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

/// When it is about where something is along one axis: nothing else says that already.
pub fn no_path(work: &Work, row: &Row) -> Done {
    let Some(layer) = row.is(work).filter(|_| row.place.is_some()) else {
        return Ok(());
    };
    if !path_in(layer).is_empty() {
        let why = format!("a path says where {} is, and not each axis alone", row.id);
        return Err(Refusal::bad(why).fix("motion.toAxes makes keys for each axis out of it"));
    }
    if follows(layer) {
        let why = format!("{} follows something, which says where it is", row.id);
        return Err(Refusal::bad(why).fix("let it stop following first, or use another layer"));
    }
    Ok(())
}

/// Lets a layer that says where something is along each axis have it at `p` at this moment: the
/// axes along which it is somewhere else get a key, or all that have some when it is there. Along
/// one that has none yet it stands where it is up to the last moment that something else is said
/// of before, or since the shot on screen began, and is there again at the next one.
pub fn here(
    work: &mut Work,
    id: PlacementId,
    (layer, spot): (&Layer, Spot),
    when: &When,
    p: [f64; 3],
) -> Done {
    let (scene, is) = work.placement(id)?;
    let at = Place::Motion(*scene, id);
    let mut still = *is.at.p.fixed().ok_or_else(not_fixed)?;
    if layer.mode == "add" {
        still = [0.0; 3];
    }
    let Some(mut position) = layer.position.clone() else {
        return Ok(());
    };
    let axes = position.axes.get_or_insert_default();
    let was = places_at(axes, still, when.t, false);
    let differs = [0, 1, 2].map(|i| (p[i] - was[i]).abs() > 1e-6);
    let is_there = differs == [false; 3];
    let others = axes.all().into_iter().flat_map(|axis| &axis.keys);
    let mut others: Vec<Time> = others.map(|key| key.t).chain([when.start]).collect();
    others.retain(|t| !when.is(*t));
    let before = others.iter().filter(|t| **t < when.t).max().copied();
    let after = others.iter().filter(|t| **t > when.t).min().copied();
    for (i, axis) in axes.all_mut().into_iter().enumerate() {
        let keys = &mut axis.keys;
        if !differs[i] && (!is_there || keys.is_empty()) {
            continue;
        }
        let far = |key: &Key<f64>| key.t.flicks().abs_diff(when.t.flicks());
        let there = keys.iter().enumerate().filter(|(_, key)| when.is(key.t));
        if let Some((there, _)) = there.min_by_key(|(_, key)| far(key)) {
            keys[there].v = p[i];
            continue;
        }
        when.placed()?;
        let key = |t, v, shape| Key {
            t,
            v,
            shape,
            ..Key::default()
        };
        if keys.is_empty() {
            let still = [before, after].into_iter().flatten();
            keys.extend(still.map(|t| key(t, was[i], "auto".into())));
        }
        let next = keys.iter().take_while(|key| key.t <= when.t).count();
        let shape = next.checked_sub(1).map(|at| keys[at].shape.clone());
        let shape = shape.filter(|is| is != "free").unwrap_or("auto".into());
        keys.insert(next, key(when.t, p[i], shape));
    }
    let path = [&spot.layer()[..], &[Step::Field("position")]].concat();
    work.set(at, &path, &position)?;
    widen(work, at, spot)
}

/// The layer that is meant, and the ids of what is new when something is said for the first time.
#[derive(Clone, Copy)]
pub struct Ids {
    pub into: Option<LayerId>,
    pub take: Option<TakeId>,
    pub layer: Option<LayerId>,
    pub point: Option<PointId>,
    pub start: Option<PointId>,
}

/// Whether the layer into which a hand goes says what this is over time.
pub fn has_keys(work: &Work, id: PlacementId, field: &str, into: Option<LayerId>) -> Done<bool> {
    Row::of(work, id, field.into(), into).map(|row| !row.keys.is_empty())
}

/// Says what a value is at a moment.
pub fn say_value(
    work: &mut Work,
    id: PlacementId,
    field: &str,
    when: &When,
    v: &Json,
    ids: Ids,
) -> Done {
    let row = Row::of(work, id, field.into(), ids.into)?;
    set_key(work, &row, when, Some(v.clone()), (ids.take, ids.layer))
}

/// Keeps a value what it is at a moment, whatever is said about others.
pub fn keep_value(work: &mut Work, id: PlacementId, field: &str, when: &When, ids: Ids) -> Done {
    let row = Row::of(work, id, field.into(), ids.into)?;
    set_key(work, &row, when, None, (ids.take, ids.layer))
}

fn set_value_key(work: &mut Work, args: SetValueKey) -> Done {
    let mut row = Row::of(work, args.of, args.field.clone(), args.into)?;
    no_path(work, &row)?;
    if row.keys.is_empty() && keeps_no_more(work, row.id, &row.field, [args.t, args.film_t])? {
        row = Row::of(work, args.of, args.field, args.into)?;
    }
    let when = When::own(work, row.id, args.t, args.film_t)?;
    if let Some(v) = &args.v {
        row.check(v)?;
    } else if row.key(&when).is_none() && row.keys.is_empty() && row.is_nothing(work, when.t) {
        let why = format!("it has no \"{}\" that could change", row.field);
        return Err(Refusal::bad(why).fix("say with \"v\" what it is at this moment"));
    }
    set_key(work, &row, &when, args.v, (args.take, args.layer))
}

pub fn set_key(
    work: &mut Work,
    row: &Row,
    when: &When,
    v: Option<Json>,
    ids: (Option<TakeId>, Option<LayerId>),
) -> Done {
    let there = row.key(when);
    if there.is_none() {
        when.placed()?;
    }
    let v = match (v, there) {
        (Some(v), Some(key)) => {
            let v = row.says(work, row.keys[key].t, &v)?;
            return work.set(row.at(), &row.to(key, "v"), &v);
        }
        (None, Some(_)) => return Ok(()),
        (Some(v), None) => row.says(work, when.t, &v)?,
        // The layer goes on saying what it says.
        (None, None) if !row.keys.is_empty() => {
            let v = keys_at(&row.keys, row.keyed, when.t, false).unwrap_or_default();
            // As the picture shows it, when nothing else has a say.
            match row.layer {
                Some((_, true)) => as_drawn(&row.field, &v),
                _ => v,
            }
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
    let shape = match (row.keyed, before) {
        (Keyed::Switch, Some("jump")) => "jump",
        (Keyed::Switch, _) => "step",
        (_, before) => before.filter(|is| *is != "free").unwrap_or("auto"),
    };
    let key = Key {
        t: when.t,
        v,
        shape: shape.into(),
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
        } else if let Some(axis) = row.place {
            let position = row.with_place(work, axis, vec![key])?;
            if let Some(spot) = row.spot.filter(|_| row.count.is_some()) {
                work.set(row.at(), &row.position(), &position)?;
                return widen(work, row.at(), spot);
            }
            layer.position = Some(position);
        } else {
            layer.channels.push(Channel {
                field: row.field.clone(),
                keys: vec![key],
                ..Channel::default()
            });
        }
        let Some(count) = row.count else {
            let motion = work.project.motions.get(&(row.scene, row.id));
            let new = New::of(motion);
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
    if let Some(axis) = row.place {
        return forget_place(work, &row, axis, last);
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

/// The same along one axis. It stands there from now on, when no other layer says something.
fn forget_place(work: &mut Work, row: &Row, axis: usize, last: Option<Json>) -> Done {
    let alone = row.layer.is_none_or(|(_, alone)| alone);
    let at = row.at();
    let position = row.with_place(work, axis, Vec::new())?;
    let to = (position != Position::default()).then(|| position.write());
    let path = row.position();
    work.change(Change::Set { at, path, to })?;
    let motion = work.project.motions.get(&(row.scene, row.id));
    if motion.is_some_and(|motion| says_nothing_but(motion, &[])) {
        work.delete(at)?;
    }
    let Some(v) = last.filter(|_| alone) else {
        return Ok(());
    };
    let is = work.placement(row.id)?.1.at.p.fixed();
    let mut p = *is.ok_or_else(not_fixed)?;
    p[axis] = v.to()?;
    work.set(Place::Placement(row.scene, row.id), &POSITION, &p)
}

fn set_key_shape(work: &mut Work, args: SetKeyShape) -> Done {
    let row = Row::of(work, args.of, args.field, args.into)?;
    let when = When::said(work, row.id, [args.t, args.film_t, args.own])?;
    let key = row.needed(work, &when)?;
    if let Some(shape) = &args.shape {
        if row.keyed == Keyed::Switch && !["step", "jump"].contains(&shape.as_str()) {
            let why = format!("there is nothing between on and off for \"{}\"", row.field);
            return Err(Refusal::bad(why).fix("step or jump"));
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
