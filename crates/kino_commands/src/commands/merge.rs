//! Two layers become one, one that adds becomes one that covers, or a path becomes keys for each
//! axis, and all is seen as before.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use kino_document::{
    Axes, Early, Facing, Field, Is, Json, Key, Keyed, Keys, Layer, LayerId, Motion, Own, Pace,
    Place, PlacementId, Point, Position, Project, Rule, Turn, TurnAxes, Value,
};
use kino_evaluate::{
    About, Fit, Four, Goes, Looks, Off, Sight, Times, Which, adds, bake_axes, bake_keys, bake_path,
    bake_turn, end_of, is_read, just_within, mapped, mapped_axes, mapped_path, new_point, order_of,
    path_in, reach, tells,
};
use kino_math::{AxisOrder, FLICKS_PER_SECOND, Quat, Time};

use super::layer::One;
use super::motion::Spot;
use crate::about::define;
use crate::envelope::{Code, Refusal};
use crate::others::TryAs;
use crate::work::{Done, Work};

define! {
    /// Makes one layer of this one and the next one below it, which keeps its id and its name. All
    /// is seen as before at every picture. What cannot be written as it was gets the points and
    /// keys that it needs for that, and the answer says how much it is off at most.
    Command "layer.mergeDown" => merge_down, Edit, Long,
        ["겹을 아래와 합치기", "Merge a layer with the one below"] when ["placement"],
    MergeDown {
        /// What moves.
        placement: PlacementId,
        /// The upper one of the two. It goes away.
        layer: LayerId,
    }

    /// Lets a layer add that covered what is below it, or the other way around, and changes what is
    /// in it so that all is seen as before. `layer.set` with a `mode` changes only what it means.
    Command "layer.convert" => convert, Edit, Long,
        ["겹의 뜻 바꾸기", "Let a layer add or cover and look the same"] when ["placement"],
    Convert {
        /// What moves.
        placement: PlacementId,
        /// The layer.
        layer: LayerId,
        /// Whether it says how much more, or covers what is below it.
        mode: String where ["add", "over"],
        /// How the angles of one that adds are added: all three as one turn in its own axes, or
        /// each to the same one below. Without it `layer`.
        add_by as "addBy": Option<String> where ["layer", "axes"],
    }

    /// Makes keys for each axis out of a path, so that something can go up and down in another way
    /// than to the side. All is seen as before at every picture. What looks where the path goes
    /// gets keys for its angles, too.
    Command "motion.toAxes" => to_axes, Edit, Long,
        ["축마다 따로", "Move along each axis alone"] when ["placement", "moves"],
    ToAxes {
        /// What moves.
        placement: PlacementId,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Makes a path out of the keys for each axis, with as many points as that needs. All is seen
    /// as before at every picture.
    Command "motion.toPath" => to_path, Edit, Long,
        ["다시 동선으로", "Move along a path"] when ["placement", "moves"],
    ToPath {
        /// What moves.
        placement: PlacementId,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

fn bad(why: impl Into<String>) -> Refusal {
    Refusal::bad(why)
}

/// Whether nothing is left of what is below it.
fn covers(layer: &Layer) -> bool {
    !adds(layer) && layer.weight.fixed() == Some(&1.0)
}

/// The keys in it for this field.
fn row<'a>(layer: &'a Layer, field: &str) -> &'a [Key<Json>] {
    let mut all = layer.channels.iter().rev();
    let found = all.find(|one| one.field == field && !one.keys.is_empty());
    let found = found.filter(|_| tells(layer, field));
    found.map_or(&[], |one| &one.keys)
}

fn path(layer: &Layer) -> &[Point] {
    if tells(layer, "position") {
        path_in(layer)
    } else {
        &[]
    }
}

/// Its keys for each axis, when no path says where it is.
fn going(layer: &Layer) -> Option<&Axes> {
    layer.going().filter(|_| tells(layer, "position"))
}

fn path_of(layer: &Layer) -> Option<&kino_document::Path> {
    layer.position.as_ref()?.path.as_ref()
}

/// Its angles, when it has any and does not look at something. With a path to look along they do
/// not count either, but only what covers does that.
fn angles(layer: &Layer) -> Option<&TurnAxes> {
    let axes = layer.turning().filter(|_| tells(layer, "facing"))?;
    (adds(layer) || matches!(Looks::of(layer), Looks::Turned(_))).then_some(axes)
}

fn turns(layer: &Layer) -> bool {
    tells(layer, "facing") && Looks::of(layer) != Looks::Still
}

/// Whether it looks at something or where its path goes.
fn follows(layer: &Layer) -> bool {
    turns(layer) && !adds(layer) && !matches!(Looks::of(layer), Looks::Turned(_))
}

/// Whether how it is turned comes from anything else, too: an axis without keys is as it stands.
fn leans(layer: &Layer) -> bool {
    let some = |axes: &TurnAxes| axes.all().iter().any(|axis| axis.keys.is_empty());
    follows(layer) || !adds(layer) && angles(layer).is_some_and(some)
}

/// Whether it looks at something, which can move whenever it wants.
fn looks_at(layer: &Layer) -> bool {
    follows(layer) && !matches!(Looks::of(layer), Looks::Along(_))
}

fn says(layer: &Layer, about: About) -> bool {
    match about {
        About::Place => !path(layer).is_empty() || going(layer).is_some(),
        About::Field(field, _) => !row(layer, field).is_empty(),
    }
}

/// Whether what it says about that changes with time.
fn varies(layer: &Layer, about: About) -> bool {
    match about {
        About::Place if let Some(axes) = going(layer) => {
            !axes.all().iter().all(|axis| are_still(&axis.keys))
        }
        About::Place => {
            let all = path(layer);
            let same = |point: &Point| point.p == all[0].p;
            let free = |point: &Point| point.shape == "free";
            !all.iter().all(same) || all.len() > 1 && all.iter().any(free)
        }
        About::Field(field, _) => !are_still(row(layer, field)),
    }
}

fn are_still<T: PartialEq>(keys: &[Key<T>]) -> bool {
    let handles = |key: &Key<T>| key.r#in.is_some() || key.out.is_some();
    keys.len() < 2 || keys.iter().all(|key| key.v == keys[0].v && !handles(key))
}

/// The moments at which something is written in a layer, also how much of it counts.
fn moments(layer: &Layer, about: Option<About>) -> Vec<i64> {
    let mut all = Vec::new();
    if let Value::Keys(keys) = &layer.weight {
        all.extend(keys.keys.iter().map(|key| key.t.flicks()));
    }
    if matches!(about, None | Some(About::Place)) {
        for point in path(layer) {
            all.extend(point.t.map(Time::flicks));
            all.extend(point.leaves().map(Time::flicks));
        }
        all.extend(placed_at(layer));
        // While it follows something it has no path to look along.
        for span in layer.position.iter().flat_map(|is| &is.spans) {
            let (from, blend) = (span.range.from.flicks(), span.blend.flicks());
            if !span.range.never_begins() {
                all.extend([from, from.saturating_add(blend)]);
            }
            all.extend(span.range.end.map(Time::flicks));
        }
    }
    for one in &layer.channels {
        if about.is_none_or(|about| matches!(about, About::Field(is, _) if is == one.field)) {
            all.extend(one.keys.iter().map(|key| key.t.flicks()));
        }
    }
    if about.is_none() {
        all.extend(turned_at(layer));
        let early = path_of(layer).and_then(kino_document::Path::early_at);
        all.extend(early.map(Time::flicks));
    }
    all
}

/// The moments at which it has keys for where it is along an axis.
fn placed_at(layer: &Layer) -> impl Iterator<Item = i64> {
    let axes = going(layer).into_iter();
    axes.flat_map(|axes| axes.moments().map(Time::flicks).collect::<Vec<_>>())
}

/// The moments at which its angles have keys.
fn turned_at(layer: &Layer) -> Vec<i64> {
    let mut all = Vec::new();
    for axis in layer.turning().iter().flat_map(|axes| axes.all()) {
        all.extend(axis.keys.iter().map(|key| key.t.flicks()));
    }
    all
}

/// A layer with nothing in it that is not seen, and what that was.
///
/// # Errors
/// When something in it is not calculated yet.
fn seen(project: &Project, id: PlacementId, layer: &Layer) -> Done<(Layer, Vec<String>)> {
    let name = &layer.name;
    let no = |what: &str| {
        Err(bad(format!(
            "{what} of the layer \"{name}\" is not calculated"
        )))
    };
    let (mut is, mut gone) = (layer.clone(), Vec::new());
    if kino_evaluate::follows(layer) {
        let who = match &**name {
            "" => project
                .placements
                .get(&id)
                .map_or_else(String::new, |(scene, _)| {
                    project.call(Place::Placement(*scene, id))
                }),
            name => format!("the layer \"{name}\""),
        };
        let why = format!("{who} follows something, which no path can say");
        return Err(bad(why).fix("let it stop following first, or keep the layer"));
    }
    // Whatever else can say where it is or how it is turned.
    let place = layer.position.clone().map(|is| Position {
        path: None,
        // Keys beside a path say nothing, and nobody would know when they are gone.
        axes: is
            .axes
            .filter(|axes| going(layer).is_none() && *axes != Axes::default()),
        ..is
    });
    if place.is_some_and(|is| is.write() != Position::default().write()) {
        return no("\"position\"");
    }
    let facing = layer.facing.clone().map(|is| Facing {
        along: None,
        at: None,
        axes: None,
        ..is
    });
    if facing.is_some_and(|is| is.write() != Facing::default().write()) {
        return no("\"facing\"");
    }
    if layer.from != "hand" {
        return no("what is not made by hand");
    }
    if !layer.mask.is_empty() {
        return no("what is only about some parts");
    }
    if !["add", "over"].contains(&layer.mode.as_str()) {
        return no(&format!("the mode \"{}\"", layer.mode));
    }
    if !matches!(layer.weight, Value::Fixed(_) | Value::Keys(_)) {
        return no("the weight");
    }
    if adds(layer) && turns(layer) {
        if !matches!(Looks::of(layer), Looks::Turned(_)) {
            return no("where to look, which only what covers can say,");
        }
        if !["layer", "axes"].contains(&layer.add_by.as_str()) {
            return no("how the turns add");
        }
    }
    let entity = &project.placements[&id].1;
    let own = project
        .entities
        .get(&entity.entity)
        .map(|is| Own::of(entity, is));
    for one in layer.channels.iter().filter(|one| !one.keys.is_empty()) {
        let known = own
            .as_ref()
            .is_some_and(|own| own.keyed(&one.field).is_some());
        if !known || !one.is_about(id) {
            return no(&format!("\"{}\"", one.field));
        }
    }
    let mut lose = |field: &str, was: bool| {
        if was {
            gone.push(field.into());
        }
    };
    lose(
        "position",
        !tells(layer, "position") && is.position.take().is_some(),
    );
    lose(
        "facing",
        !tells(layer, "facing") && is.facing.take().is_some(),
    );
    lose("rig", !tells(layer, "rig") && is.rig.take().is_some());
    let mut n = 0;
    is.channels.retain(|one| {
        n += 1;
        let later = layer.channels[n..].iter();
        let later = later.filter(|other| !other.keys.is_empty());
        let counts = tells(layer, &one.field) && later.clone().all(|is| is.field != one.field);
        if !counts && !one.keys.is_empty() {
            gone.push(one.field.clone());
        }
        counts && !one.keys.is_empty()
    });
    is.position = is
        .position
        .filter(|is| is.path.is_some() || is.axes.is_some());
    is.fields = Vec::new();
    Ok((is, gone))
}

fn is_empty(layer: &Layer) -> bool {
    let has = !says(layer, About::Place) && !turns(layer) && layer.channels.is_empty();
    has && layer.rig.is_none() && layer.focus.is_empty()
}

/// What a layer became, or is to become.
struct Plan {
    layer: Layer,
    exact: bool,
    froze: Vec<String>,
}

/// How often one value is looked at while it is written anew before that is given up: so often, and
/// so often more for each moment.
const LOOKS: usize = 2_000;
const LOOKS_EACH: usize = 60;
/// Room for two keys, so that something can wait and jump.
const ROOM: i64 = FLICKS_PER_SECOND / 500;

/// How something moves, before and after its layers change.
struct Job<'a> {
    id: PlacementId,
    was: &'a Project,
    sight: Sight<'a>,
    layers: &'a [Layer],
    times: &'a Times,
    /// How far away what goes along with it is.
    reach: [f64; 2],
    /// How much closer than usual it has to come, and whether nothing is taken over as it is.
    tight: f64,
    anew: bool,
    /// Whether something had to be written anew, but these were not all moments.
    lacks: Cell<bool>,
    /// Whether something goes around too often for that.
    spins: Cell<bool>,
    /// How often a value can still be looked at. Stays 0 when that was too little for one.
    left: Cell<usize>,
    /// The largest number that this value comes from.
    large: Cell<f64>,
    /// Whether nobody can say what something was that had to be written down.
    blind: Cell<bool>,
}

/// One value that is to be written down: what it is `at` a moment, also when the layer in
/// `instead` says something else.
struct Want<'a> {
    about: About<'a>,
    at: &'a dyn Fn(i64, Option<(usize, Four)>) -> Four,
    /// The only layer whose keys make it change, when there is only one and it goes along with
    /// them.
    one: Option<usize>,
    /// The layers it comes from.
    of: std::ops::Range<usize>,
    /// Whether what it is without any layer is a part of it, too.
    own: bool,
    /// Whether what is made of it adds.
    adds: bool,
}

enum Made {
    Path(Vec<Point>),
    Axes(Axes),
    Keys(Vec<Key<Json>>),
}

impl Job<'_> {
    fn known<T>(&self, is: Option<T>, or: T) -> T {
        self.blind.set(self.blind.get() || is.is_none());
        is.unwrap_or(or)
    }

    /// `lasts` is whether what comes of it makes a scene as long as it is.
    fn fit(&self, mut starts: Vec<i64>, lasts: bool) -> Fit<'_> {
        let (all, mut can) = (&self.times.own, [i64::MIN, i64::MAX]);
        if lasts {
            can = self.times.can;
        }
        starts.push(starts.iter().copied().min().unwrap_or(all[0]));
        for t in &mut starts {
            *t = (*t).clamp(can[0], can[1]);
        }
        kino_math::sort_by(&mut starts, |a, b| a.cmp(b));
        starts.dedup_by(|a, b| *a - *b < FLICKS_PER_SECOND / 1000);
        let first = all.partition_point(|t| *t < can[0]);
        let mut seen = &all[first..all.partition_point(|t| *t <= can[1]).max(first)];
        if !self.times.are_all && starts.len() > 1 {
            // Nothing of it is used.
            self.lacks.set(true);
            starts.truncate(1);
            seen = &[];
        }
        self.large.set(0.0);
        if self.left.get() > 0 {
            self.left.set(LOOKS + LOOKS_EACH * seen.len());
        }
        Fit {
            starts,
            seen,
            can,
            tight: self.tight,
            reach: self.reach,
            instead: RefCell::default(),
            left: &self.left,
            large: &self.large,
        }
    }

    /// Those of some layers whose keys make this value change, down to one that covers the rest.
    /// `None` when they count more or less with time.
    fn varying(&self, of: std::ops::Range<usize>, about: About) -> Option<Vec<usize>> {
        let mut all = Vec::new();
        let layers = self.layers[of.clone()].iter().zip(of).rev();
        for (layer, at) in layers.filter(|(layer, _)| layer.on && says(layer, about)) {
            layer.weight.fixed()?;
            if varies(layer, about) {
                all.push(at);
            }
            if covers(layer) {
                break;
            }
        }
        Some(all)
    }

    /// Whether all can be read that a value comes from. What cannot would be written down as
    /// something else.
    fn is_known(&self, want: &Want) -> Done {
        let About::Field(field, keyed) = want.about else {
            for layer in self.layers[want.of.clone()].iter().rev().filter(|is| is.on) {
                if kino_evaluate::follows(layer) && !adds(layer) {
                    // Where that is can change at any time, and later.
                    let why = format!("the layer \"{}\" below follows something", layer.name);
                    return Err(bad(why).fix("let it stop following first"));
                }
                if says(layer, want.about) && covers(layer) {
                    break;
                }
            }
            return Ok(());
        };
        let counts = |layer: &&Layer| {
            let is_known = ["add", "over"].contains(&layer.mode.as_str());
            let some = layer.weight.fixed() != Some(&0.0);
            layer.on && layer.from == "hand" && layer.mask.is_empty() && is_known && some
        };
        let mut below = false;
        for layer in self.layers[want.of.clone()].iter().rev().filter(counts) {
            let row = row(layer, field);
            if !row.iter().all(|key| is_read(keyed, key)) {
                return Err(has(layer, &unread(field)));
            }
            if below && !row.is_empty() && covers(layer) {
                return Ok(());
            }
            below = true;
        }
        let is = &self.was.placements[&self.id].1;
        let entity = self.was.entities.get(&is.entity).filter(|_| want.own);
        let own = entity.and_then(|entity| Own::of(is, entity).written(field));
        let is_known = own.is_none_or(|own| {
            let keys = match own.get("keys") {
                Some(_) => own.clone().to::<Keys<Json>>().unwrap_or_default().keys,
                None => vec![Key {
                    v: own,
                    ..Key::default()
                }],
            };
            !keys.is_empty() && keys.iter().all(|key| is_read(keyed, key))
        });
        if is_known {
            return Ok(());
        }
        Err(bad(format!(
            "\"{field}\" cannot be calculated without its layers"
        )))
    }

    /// Writes a value down, and says whether that is just how it was.
    fn write(&self, want: &Want) -> Done<(Made, bool)> {
        self.is_known(want)?;
        let Want { about, at, .. } = want;
        if let Some(k) = want.one.filter(|_| !self.anew) {
            let from = &self.layers[k];
            let t = self.times.own[0];
            let none = at(t, Some((k, [0.0; 4])));
            let all = at(t, Some((k, [1.0; 4])));
            let much = [0, 1, 2, 3].map(|i| all[i] - none[i]);
            match about {
                About::Place if let Some(axes) = going(from).filter(|_| much[0] != 0.0) => {
                    let still = [adds(from), want.adds].map(|adds| self.stands(adds));
                    let [x, y, z, _] = none;
                    let axes = mapped_axes(axes, still, [x, y, z], much[0]);
                    return Ok((Made::Axes(axes), true));
                }
                About::Place if much[0] != 0.0 => {
                    let [x, y, z, _] = none;
                    let points = mapped_path(path(from), [x, y, z], much[0]);
                    return Ok((Made::Path(points), true));
                }
                About::Field(field, keyed) if *keyed != Keyed::Switch => {
                    let adds = [adds(from), want.adds];
                    let keys = mapped(row(from, field), *keyed, adds, [none, much]);
                    if let Some(keys) = keys {
                        return Ok((Made::Keys(keys), true));
                    }
                }
                _ => {}
            }
        }
        let mut starts = Vec::new();
        for layer in &self.layers[want.of.clone()] {
            starts.extend(moments(layer, Some(*about)));
        }
        let is = |t| at(t, None);
        let made = match about {
            About::Place => {
                let fit = self.fit(starts, true);
                let id = self.layers[want.of.end - 1].id;
                let at = |t| {
                    let [x, y, z, _] = is(t);
                    [x, y, z]
                };
                // Keys for each axis stay that, but whatever comes from a path becomes one.
                let mut all = self.layers[want.of.clone()].iter();
                if all.all(|layer| path(layer).is_empty()) {
                    let axes = bake_axes(&fit, self.stands(want.adds), &at);
                    return Ok((Made::Axes(axes), false));
                }
                Made::Path(bake_path(&fit, &self.was.settings.calc, id, &at))
            }
            About::Field(_, keyed) => {
                let fit = self.fit(starts, false);
                Made::Keys(bake_keys(&fit, *keyed, want.adds, &is))
            }
        };
        Ok((made, false))
    }

    /// Where something is along an axis without keys.
    fn stands(&self, adds: bool) -> [f64; 3] {
        let p = self.was.placements[&self.id].1.at.p.fixed().copied();
        p.filter(|_| !adds).unwrap_or_default()
    }

    /// The angles that turn it as `is` does.
    fn turn(
        &self,
        of: std::ops::Range<usize>,
        order: AxisOrder,
        adds: bool,
        was: &dyn Fn(i64) -> [f64; 3],
        is: &dyn Fn(i64, [f64; 3]) -> Quat,
    ) -> TurnAxes {
        let mut starts = Vec::new();
        for layer in &self.layers[of.clone()] {
            starts.extend(moments(layer, Some(About::Place)));
            starts.extend(turned_at(layer));
        }
        if self.layers[of.clone()].iter().any(follows) {
            // Before and after its path it can look elsewhere than at its ends.
            let own = &self.times.own;
            let [mut first, mut last] = [own[0], own[own.len() - 1]];
            // It always looks there then, unless that is at something which goes on moving. What
            // is seen can be days away from that.
            if !self.layers[of].iter().any(looks_at)
                && let (Some(from), Some(to)) = (starts.iter().min(), starts.iter().max())
            {
                let [from, to] = [from.saturating_sub(ROOM), to.saturating_add(ROOM)];
                let before = own.partition_point(|t| *t <= from).checked_sub(1);
                first = before.map_or(first, |at| own[at]);
                let after = own.partition_point(|t| *t < to);
                last = own.get(after).copied().unwrap_or(last);
            }
            starts.extend([first, last]);
        }
        let axes = bake_turn(&self.fit(starts, true), order, adds, was, is);
        self.spins.set(self.spins.get() || axes.is_none());
        axes.unwrap_or_default()
    }

    /// The angles with which the lowest `count` layers turn it, for a layer that covers. One above
    /// that adds to angles reads them where nobody has written any, and goes on doing so.
    fn covering(&self, count: usize, of: &[&Layer], hint: &dyn Fn(i64) -> [f64; 3]) -> TurnAxes {
        let is = |t: i64| self.sight.turn(count, t);
        let above = self.layers[count..].iter();
        let above = above.filter(|layer| layer.on && adds(layer) && layer.add_by == "axes");
        let above = above.filter_map(angles).next().map(|axes| axes.order);
        let first = of.iter().find_map(|layer| angles(layer));
        let mut order = first.map_or_else(|| self.order(), |axes| axes.order);
        let has = |order: AxisOrder| {
            let [from, to] = self.times.can;
            let all = self.times.own.iter().filter(|t| (from..=to).contains(*t));
            let is_so = |t: &i64| matches!(is(*t), Some((_, Some((is, _)))) if is == order);
            let mut all = all.peekable();
            all.peek().is_some() && all.all(is_so)
        };
        let mut written = has(order);
        if let Some(other) = above.filter(|other| !written || *other != order) {
            if has(other) {
                (order, written) = (other, true);
            } else if order == other {
                let mut all = AxisOrder::ALL.into_iter().map(|(_, is)| is);
                order = all.find(|is| *is != other).unwrap_or(order);
            }
        }
        let whole = |t| self.known(is(t).map(|(q, _)| q), Quat([0.0, 0.0, 0.0, 1.0]));
        let said = |t| is(t).and_then(|(_, e)| Some(e?.1)).unwrap_or_default();
        if written {
            return self.turn(0..count, order, false, &said, &|_, e| order.turn(e));
        }
        let hint = |t| if above.is_some() { [0.0; 3] } else { hint(t) };
        self.turn(0..count, order, false, &hint, &|t, _| whole(t))
    }

    /// The order of the angles of how it stands.
    fn order(&self) -> AxisOrder {
        let (scene, is) = &self.was.placements[&self.id];
        let motion = self.was.motions.get(&(*scene, self.id));
        let usual = Turn::default();
        order_of(is.at.q.fixed().unwrap_or(&usual), motion)
    }

    fn put(plan: &mut Plan, about: About, (made, exact): (Made, bool)) {
        plan.exact &= exact;
        match (made, about) {
            (Made::Path(points), _) => {
                let mut position = plan.layer.position.take().unwrap_or_default();
                position.path.get_or_insert_default().points = points;
                position.axes = None;
                plan.layer.position = Some(position);
            }
            (Made::Axes(axes), _) => {
                let mut position = plan.layer.position.take().unwrap_or_default();
                (position.path, position.axes) = (None, Some(axes));
                plan.layer.position = Some(position);
            }
            (Made::Keys(mut keys), About::Field(field, keyed)) => {
                for key in &mut keys {
                    key.v = just_within(field, keyed, std::mem::take(&mut key.v));
                }
                let all = &mut plan.layer.channels;
                all.retain(|one| one.field != field);
                all.push(kino_document::Channel {
                    field: field.into(),
                    keys,
                    ..Default::default()
                });
            }
            (Made::Keys(_), About::Place) => {}
        }
    }

    fn put_turn(plan: &mut Plan, axes: TurnAxes) {
        plan.layer.facing = Some(kino_document::Facing {
            axes: Some(axes),
            ..Default::default()
        });
    }

    /// The layers `n` and `n + 1` as one.
    fn merged(&self, n: usize) -> Done<Plan> {
        let (low, up) = (&self.layers[n], &self.layers[n + 1]);
        let fields = fields(self.was, self.id, &self.layers[n..n + 2]);
        let abouts = || {
            fields
                .iter()
                .map(|(field, keyed)| About::Field(field, *keyed))
        };
        let both = |about| says(low, about) && says(up, about);
        let apart = !both(About::Place) && !abouts().any(both) && !(turns(low) && turns(up));
        let alike = low.mode == up.mode && low.weight.write() == up.weight.write();
        // Whose path the direction of one of them follows has to be there as it is.
        let track = |of: usize| {
            let mut below = (0..=of).rev();
            let has = |at: &usize| {
                let layer = &self.layers[*at];
                (*at == of || !adds(layer)) && layer.on && !path(layer).is_empty()
            };
            below.find(has)
        };
        let keeps_way = |of: usize, path_of: Option<Option<usize>>| {
            let along = matches!(Looks::of(&self.layers[of]), Looks::Along(_));
            !along
                || match (path_of, track(of)) {
                    // There is none, so it is that of one below.
                    (None, on) => on.is_none_or(|on| on < n),
                    (Some(from), on) => from.is_some() && from == on,
                }
        };
        let mut plan = Plan {
            layer: Layer {
                id: low.id,
                name: low.name.clone(),
                mode: up.mode.clone(),
                ..Layer::default()
            },
            exact: true,
            froze: Vec::new(),
        };
        let path_of = [n, n + 1]
            .into_iter()
            .find(|at| !path(&self.layers[*at]).is_empty());
        let turning = [n, n + 1].into_iter().rfind(|at| turns(&self.layers[*at]));
        let united = alike
            && apart
            && !self.anew
            && turning.is_none_or(|of| keeps_way(of, path_of.map(Some)));
        if united {
            plan.layer.weight.clone_from(&low.weight);
        } else if !(adds(low) && adds(up)) {
            plan.layer.mode = "over".into();
        }
        let new = plan.layer.clone();
        let same =
            |layer: &Layer| layer.mode == new.mode && layer.weight.write() == new.weight.write();
        // Whatever a camera stands on and where it is sharp goes over as it is.
        let rig = [up, low].into_iter().find(|layer| layer.rig.is_some());
        if let Some(from) = rig {
            if from.weight.write() != new.weight.write() {
                return Err(bad("its camera parts count only in part"));
            }
            plan.layer.rig.clone_from(&from.rig);
        }
        let focus = [n + 1, n]
            .into_iter()
            .find(|at| !self.layers[*at].focus.is_empty());
        if let Some(at) = focus {
            let from = &self.layers[at];
            let never = |t: &i64| self.sight.weight(at, *t) == 0.0;
            if from.weight.write() != new.weight.write() && self.times.own.iter().any(never) {
                return Err(bad("where it is sharp does not count all the time")
                    .fix("give its layer a weight that is never 0"));
            }
            plan.layer.focus.clone_from(&from.focus);
        }
        let adding = adds(&new);
        let which = Which {
            from: if adding { n } else { 0 },
            to: n + 2,
            alone: adding,
        };
        // Whether something below these two is seen, which the new one covers.
        let shines = |says: &dyn Fn(&Layer) -> bool| {
            !adding
                && ![up, low]
                    .into_iter()
                    .any(|layer| says(layer) && covers(layer))
        };
        let mut kept_path = None;
        for about in [About::Place].into_iter().chain(abouts()) {
            let who = [n + 1, n]
                .into_iter()
                .find(|at| says(&self.layers[*at], about));
            let Some(mut who) = who else { continue };
            let top = &self.layers[who];
            let mut whole = same(top) && (covers(top) || who == n || !says(low, about));
            let mut which = which;
            if let About::Field(_, Keyed::Switch) = about {
                // One that does not count enough lets be seen what is below it.
                (which.from, which.alone) = (0, false);
                let w = |at: usize| self.layers[at].weight.fixed().copied();
                let all = [n + 1, n]
                    .into_iter()
                    .filter(|at| says(&self.layers[*at], about));
                if !united && all.clone().all(|at| w(at).is_some()) {
                    let Some(seen) = all.into_iter().find(|at| w(*at) >= Some(0.5)) else {
                        continue;
                    };
                    (who, whole) = (seen, true);
                }
            }
            if whole && !(self.anew && about == About::Place) {
                let from = &self.layers[who];
                match about {
                    About::Place => {
                        plan.layer.position.clone_from(&from.position);
                        kept_path = Some(who);
                    }
                    About::Field(field, _) => {
                        let mut rows = from.channels.iter().rev();
                        plan.layer
                            .channels
                            .extend(rows.find(|one| one.field == field).cloned());
                    }
                }
                continue;
            }
            let one = self.varying(which.from..which.to, about);
            let one = one.filter(|all| all.len() < 2 && self.is_plain(about));
            let one = one.map(|all| all.first().copied().unwrap_or(who));
            let want = Want {
                about,
                at: &|t, instead| self.known(self.sight.says(which, about, t, instead), [0.0; 4]),
                one,
                of: which.from..which.to,
                own: !which.alone,
                adds: adding,
            };
            Self::put(&mut plan, about, self.write(&want)?);
            // An axis without keys is where it stands, and one with keys is not any more.
            let open = |layer: &Layer| {
                let axes = going(layer).filter(|_| about == About::Place && !adds(layer));
                axes.map_or([false; 3], |axes| {
                    axes.all().map(|axis| axis.keys.is_empty())
                })
            };
            let mut were = self.layers[which.from..which.to].iter().map(open);
            let is = open(&plan.layer);
            let less = were.any(|was| (0..3).any(|i| was[i] && !is[i]));
            if shines(&|layer| says(layer, about)) || which.alone != adding || less {
                plan.froze.push(name(about).into());
            }
        }
        if let Some(of) = turning {
            let top = &self.layers[of];
            let path_of = plan.layer.position.as_ref().map(|_| kept_path);
            let whole = same(top) && (covers(top) || of == n || !turns(low));
            if whole && !self.anew && keeps_way(of, path_of) {
                plan.layer.facing.clone_from(&top.facing);
                plan.layer.add_by.clone_from(&top.add_by);
            } else if adding {
                plan.layer.add_by.clone_from(&top.add_by);
                let (axes, exact) = self.sum(n)?;
                plan.exact &= exact;
                Self::put_turn(&mut plan, axes);
            } else {
                plan.exact = false;
                Self::put_turn(&mut plan, self.covering(n + 2, &[low, up], &|_| [0.0; 3]));
                let is_seen = !(turns(up) && covers(up));
                if shines(&turns) || leans(low) && is_seen || leans(up) {
                    plan.froze.push("facing".into());
                }
            }
        }
        Ok(plan)
    }

    /// Whether what is written in the thing itself has no keys, as in older files.
    fn is_plain(&self, about: About) -> bool {
        let About::Field(field, _) = about else {
            return true;
        };
        let is = &self.was.placements[&self.id].1;
        let entity = self.was.entities.get(&is.entity);
        let own = entity.and_then(|entity| Own::of(is, entity).written(field));
        own.is_none_or(|own| own.get("keys").is_none())
    }

    /// The angles of the layers `n` and `n + 1`, which both add, as those of one, and whether
    /// they are just theirs.
    fn sum(&self, n: usize) -> Done<(TurnAxes, bool)> {
        let all = [n, n + 1].map(|at| (at, angles(&self.layers[at])));
        let all: Vec<(usize, &TurnAxes)> = all
            .into_iter()
            .filter_map(|(at, axes)| Some((at, axes?)))
            .collect();
        let first = all[0];
        let by_axes = self.layers[first.0].add_by == "axes";
        if let [(a, one), (b, two)] = all[..] {
            let fix = "convert one of them first";
            if self.layers[a].add_by != self.layers[b].add_by {
                return Err(bad("the turns of the two layers add in different ways").fix(fix));
            }
            if by_axes && one.order != two.order {
                let why = "the angles of the two layers are in different orders";
                return Err(bad(why).fix("give them the same order first"));
            }
        }
        let order = first.1.order;
        let none = Turn::Angles([0.0; 3], order);
        let at = |axes: &TurnAxes, t: i64| {
            let still = Turn::Angles([0.0; 3], axes.order);
            kino_evaluate::angles_at(axes, &still, Time::from_flicks(t), false)
        };
        // Around one axis alone it is the same whichever way they add.
        let silent = |axes: &TurnAxes, i: usize| {
            let keys = &axes.all()[i].keys;
            keys.iter().all(|key| key.v == 0.0) && are_still(keys)
        };
        let around = |i: usize| all.iter().any(|(_, axes)| !silent(axes, i));
        let numbers = by_axes || (0..3).filter(|i| around(*i)).count() < 2;
        let sum = |t: i64| {
            let mut e = none.angles(order);
            for (k, axes) in &all {
                let (w, more) = (self.sight.weight(*k, t), at(axes, t));
                e = [0, 1, 2].map(|i| e[i] + w * more[i]);
            }
            e
        };
        let fixed = |k: &usize| self.layers[*k].weight.fixed().copied();
        if numbers && !self.anew && all.iter().all(|(k, _)| fixed(k).is_some()) {
            let mut new = TurnAxes {
                order,
                ..TurnAxes::default()
            };
            let mut done = true;
            for (i, axis) in new.all_mut().into_iter().enumerate() {
                let keys = all.iter().map(|(k, axes)| (k, &axes.all()[i].keys));
                let has: Vec<_> = keys.filter(|(_, keys)| !keys.is_empty()).collect();
                // Its keys stay where they are, and the other one says how much more it is.
                let moves = has
                    .iter()
                    .position(|(_, keys)| !are_still(keys))
                    .unwrap_or(0);
                let (mut more, mut much, mut row) = (0.0, 1.0, Vec::new());
                for (n, (k, keys)) in has.into_iter().enumerate() {
                    let w = fixed(k).unwrap_or(1.0);
                    if n == moves {
                        much = w;
                        let json = |key: &Key<f64>| key.write().to().unwrap_or_default();
                        row = keys.iter().map(json).collect();
                    } else {
                        done &= are_still(keys);
                        more += w * keys[0].v;
                    }
                }
                let row = mapped(&row, Keyed::Number, [true; 2], [[more; 4], [much; 4]]);
                axis.keys = row
                    .and_then(|row| row.write().to().ok())
                    .unwrap_or_default();
            }
            if done {
                return Ok((new, true));
            }
        }
        let is = |t: i64, e: [f64; 3]| {
            if numbers {
                return order.turn(e);
            }
            let one = |(k, axes): &(usize, &TurnAxes)| {
                axes.order.part(at(axes, t), self.sight.weight(*k, t))
            };
            all[1..]
                .iter()
                .fold(one(&all[0]), |below, more| below * one(more))
        };
        let same = all.iter().all(|(_, axes)| axes.order == order);
        let was = |t| if same { sum(t) } else { [0.0; 3] };
        Ok((self.turn(n..n + 2, order, true, &was, &is), false))
    }

    /// The layer `n` when it adds or covers instead. `full` has all of it counting.
    fn converted(&self, n: usize, full: &Sight, new: &Layer) -> Done<Plan> {
        let (old, adding) = (&self.layers[n], adds(new));
        let mut plan = Plan {
            layer: new.clone(),
            exact: true,
            froze: Vec::new(),
        };
        let which = |to| Which {
            from: 0,
            to,
            alone: false,
        };
        let fields = fields(self.was, self.id, &self.layers[n..=n]);
        let all = fields
            .iter()
            .map(|(field, keyed)| About::Field(field, *keyed));
        for about in [About::Place].into_iter().chain(all) {
            if !says(old, about) || matches!(about, About::Field(_, Keyed::Switch)) {
                continue;
            }
            let times = about == About::Field("at.s", Keyed::Numbers(3));
            let below = |t| self.known(full.says(which(n), about, t, None), [0.0; 4]);
            let none = |t: &i64| below(*t)[..3].contains(&0.0);
            if adding && times && self.times.own.iter().any(none) {
                return Err(bad("what is below has no size at some moment"));
            }
            let at = |t: i64, instead: Option<(usize, Four)>| {
                let x = self.known(full.says(which(n + 1), about, t, instead), [0.0; 4]);
                let b = if adding { below(t) } else { [0.0; 4] };
                let all = x.iter().chain(&b).map(|x| x.abs());
                self.large.set(all.fold(self.large.get(), f64::max));
                [0, 1, 2, 3].map(|i| match adding && times {
                    true if i < 3 => x[i] / b[i],
                    _ => x[i] - b[i],
                })
            };
            let below = self.varying(0..n, about).filter(|all| all.is_empty());
            let want = Want {
                about,
                at: &at,
                one: below.filter(|_| self.is_plain(about)).map(|_| n),
                of: 0..n + 1,
                own: true,
                adds: adding,
            };
            Self::put(&mut plan, about, self.write(&want)?);
            if !adding {
                plan.froze.push(name(about).into());
            }
        }
        if !turns(old) {
            return Ok(plan);
        }
        plan.exact = false;
        let unit = Quat([0.0, 0.0, 0.0, 1.0]);
        let q = |sight: &Sight, count: usize, t| {
            let is = sight.turn(count, t).map(|(q, _)| q);
            self.known(is, unit)
        };
        let written = |count: usize, order: AxisOrder, t| {
            let (_, e) = full.turn(count, t)?;
            e.filter(|(is, _)| *is == order).map(|(_, e)| e)
        };
        let order = angles(old).map_or_else(|| self.order(), |axes| axes.order);
        let below = |t| written(n, order, t).unwrap_or_else(|| order.read(q(full, n, t)));
        let whole = old.weight.fixed() == Some(&1.0);
        let axes = if !adding {
            plan.froze.push("facing".into());
            let more = |t: i64| {
                let still = Turn::Angles([0.0; 3], order);
                let (b, axes) = (below(t), angles(old));
                let time = Time::from_flicks(t);
                let e = axes.map(|axes| kino_evaluate::angles_at(axes, &still, time, false));
                [0, 1, 2].map(|i| b[i] + e.unwrap_or_default()[i])
            };
            if whole {
                self.covering(n + 1, &[old], &more)
            } else {
                let is = |t: i64, _: [f64; 3]| {
                    let (b, w) = (q(full, n, t), self.sight.weight(n, t));
                    if old.add_by == "layer" || w.abs() < 1e-3 {
                        return q(full, n + 1, t);
                    }
                    b * (b.back() * q(&self.sight, n + 1, t)).times(1.0 / w)
                };
                self.turn(0..n + 1, order, false, &more, &is)
            }
        } else if new.add_by == "axes" {
            let e = |t: i64| {
                let (b, w) = (below(t), self.sight.weight(n, t));
                let x = written(n + 1, order, t).filter(|_| whole);
                let part = if w.abs() < 1e-3 { full } else { &self.sight };
                let x = x.unwrap_or_else(|| order.near(q(part, n + 1, t), b));
                let w = if w.abs() < 1e-3 { 1.0 } else { w };
                [0, 1, 2].map(|i| (x[i] - b[i]) / w)
            };
            self.turn(0..n + 1, order, true, &e, &|_, e| order.turn(e))
        } else {
            let is = |t: i64, _: [f64; 3]| q(full, n, t).back() * q(full, n + 1, t);
            let start = nearer_way(order, is(self.times.own[0], [0.0; 3]));
            let hint = |t: i64| match written(n + 1, order, t).filter(|_| whole) {
                Some(x) => {
                    let b = below(t);
                    [0, 1, 2].map(|i| x[i] - b[i])
                }
                None if whole => [0.0; 3],
                None => start,
            };
            self.turn(0..n + 1, order, true, &hint, &is)
        };
        if follows(old) && !plan.froze.iter().any(|is| is == "facing") {
            plan.froze.push("facing".into());
        }
        Self::put_turn(&mut plan, axes);
        Ok(plan)
    }
}

impl Job<'_> {
    /// The layer `n` with keys for each axis instead of a path, or the other way around. `full` is
    /// what is seen when all of it counts.
    fn written_anew(&self, n: usize, full: &Sight, per_axis: bool) -> Done<Plan> {
        let old = &self.layers[n];
        let mut plan = Plan {
            layer: old.clone(),
            exact: true,
            froze: Vec::new(),
        };
        let (still, calc) = (self.stands(adds(old)), &self.was.settings.calc);
        let goes = Goes::of(old, still, calc).ok_or_else(|| bad("it goes nowhere"))?;
        let at = |t| {
            let p = goes.at(t);
            let largest = p.iter().fold(self.large.get(), |most, x| most.max(x.abs()));
            self.large.set(largest);
            p
        };
        let fit = self.fit(moments(old, Some(About::Place)), true);
        let made = match per_axis {
            true => Made::Axes(bake_axes(&fit, still, &at)),
            false => Made::Path(bake_path(&fit, calc, old.id, &at)),
        };
        Self::put(&mut plan, About::Place, (made, false));
        let looks = |at: usize| {
            let layer = &self.layers[at];
            (at == n || !adds(layer)) && layer.on && !path(layer).is_empty()
        };
        let along = |facing: &Facing| facing.at.is_none() && facing.along.is_some();
        if !old.facing.as_ref().is_some_and(along) {
            return Ok(plan);
        }
        if per_axis && follows(old) {
            // It looked where a path goes that is gone then.
            let unit = Quat([0.0, 0.0, 0.0, 1.0]);
            let q = |t| self.known(full.turn(n + 1, t).map(|(q, _)| q), unit);
            let begins = self.order().near(q(self.times.own[0]), [0.0; 3]);
            let axes = self.turn(0..n + 1, self.order(), false, &|_| begins, &|t, _| q(t));
            Self::put_turn(&mut plan, axes);
            plan.froze.push("facing".into());
        } else if !per_axis && !(0..=n).any(looks) {
            // There was no path to look along up to now, so it goes on not doing so.
            plan.layer.facing = plan.layer.facing.map(|facing| Facing {
                along: None,
                ..facing
            });
            let is_some = |facing: &Facing| facing.write() != Facing::default().write();
            plan.layer.facing = plan.layer.facing.filter(is_some);
        }
        Ok(plan)
    }
}

/// Angles near which those of a turn are that go the nearer way around as one, so that a part of
/// them is a part of that.
fn nearer_way(order: AxisOrder, q: Quat) -> [f64; 3] {
    let part = |e| order.part(order.near(q, e), 0.3);
    let should = q.times(0.3);
    let same = |e: &[f64; 3]| {
        let is = part(*e).0;
        let same: f64 = (0..4).map(|i| is[i] * should.0[i]).sum();
        same.abs() > 1.0 - 1e-9
    };
    let turns = [0, 1, 2].into_iter().flat_map(|i| {
        [360.0, -360.0].map(|by| {
            let mut e = order.near(q, [0.0; 3]);
            e[i] += by;
            e
        })
    });
    let mut all = std::iter::once([0.0; 3]).chain(turns);
    all.find(same).unwrap_or_default()
}

fn name<'a>(about: About<'a>) -> &'a str {
    match about {
        About::Place => "position",
        About::Field(field, _) => field,
    }
}

/// The fields that have keys in one of these layers, and what sort of value each is.
fn fields(project: &Project, id: PlacementId, layers: &[Layer]) -> Vec<(String, Keyed)> {
    let is = &project.placements[&id].1;
    let Some(entity) = project.entities.get(&is.entity) else {
        return Vec::new();
    };
    let own = Own::of(is, entity);
    let mut all: Vec<(String, Keyed)> = Vec::new();
    for one in layers.iter().flat_map(|layer| &layer.channels) {
        let has = !one.keys.is_empty() && all.iter().all(|(field, _)| *field != one.field);
        if let Some(keyed) = own.keyed(&one.field).filter(|_| has) {
            all.push((one.field.clone(), keyed));
        }
    }
    all
}

/// What a command is about, once it is known that it can be calculated and changed.
fn begin(work: &Work, id: PlacementId, layer: LayerId) -> Done<One> {
    let one = One::of(work, id, layer)?;
    let Place::Motion(scene, _) = one.at else {
        return Err(bad("it does not move"));
    };
    if work.placement(id)?.1.pinned {
        let why = "it is pinned";
        let at = Some(id);
        return Err(Refusal {
            at,
            ..Refusal::new(Code::Pinned, why)
        });
    }
    let project = &*work.project;
    let place = Place::Placement(scene, id);
    let broken = [one.at, place].map(|at| project.stops(at));
    if let Some(broken) = broken.into_iter().flatten().next() {
        return Err(bad(broken.say.clone()).fix(broken.fix.clone()));
    }
    if project.breaks(one.at, Rule::Times) {
        return Err(bad("some of its keys come before those that they follow"));
    }
    Ok(one)
}

fn is_free(layer: &Layer) -> Done {
    if !layer.locked {
        return Ok(());
    }
    let why = format!("the layer \"{}\" is locked", layer.name);
    Err(Refusal::new(Code::Locked, why).fix("let it go first, with \"locked\": false"))
}

/// The same project with other layers.
fn with(project: &Project, one: &One, layers: &[Layer]) -> Done<Project> {
    let mut other = project.clone();
    let mut trial = Work::new(&mut other, None);
    trial.set(one.at, &one.layers, &layers.to_vec())?;
    trial.check()?;
    drop(trial);
    Ok(other)
}

fn layers_of(project: &Project, at: Place) -> Vec<Layer> {
    let motion = match at {
        Place::Motion(scene, id) => project.motions.get(&(scene, id)),
        _ => None,
    };
    motion.map_or(Vec::new(), |motion: &Motion| motion.layers().to_vec())
}

fn merge_down(work: &mut Work, args: MergeDown) -> Done {
    let one = begin(work, args.placement, args.layer)?;
    let all = layers_of(work.project, one.at);
    let Some(n) = one.index.checked_sub(1) else {
        return Err(bad("there is no layer below it"));
    };
    is_free(&all[n])?;
    is_free(&all[n + 1])?;
    let id = args.placement;
    let ((low, mut gone), (up, more)) = (
        seen(work.project, id, &all[n])?,
        seen(work.project, id, &all[n + 1])?,
    );
    let hidden = |layer: &Layer| !layer.on || layer.weight.fixed() == Some(&0.0) || is_empty(layer);
    let solo = all[n].solo || all[n + 1].solo;
    // Whatever nobody asks cannot make a difference.
    let is_out = |layer: &Layer| !layer.on || is_empty(layer);
    let sure = is_out(&low) || is_out(&up);
    let mut plan = None;
    if hidden(&low) || hidden(&up) {
        let (kept, lost) = match (hidden(&low), hidden(&up)) {
            (true, false) => (up.clone(), &low),
            _ => (low.clone(), &up),
        };
        gone.extend(more);
        if !is_empty(lost) {
            gone = vec![lost.name.clone()];
        }
        plan = Some(Layer {
            id: low.id,
            name: low.name.clone(),
            ..if hidden(&kept) { all[n].clone() } else { kept }
        });
    } else {
        gone.extend(more);
    }
    let mut was = all.clone();
    (was[n], was[n + 1]) = (low, up);
    settle(
        work,
        &one,
        (id, n..n + 2),
        (was, all, gone),
        (solo, sure),
        &|job| match &plan {
            Some(layer) => Ok(Plan {
                layer: layer.clone(),
                exact: true,
                froze: Vec::new(),
            }),
            None => job.merged(n),
        },
    )
}

fn convert(work: &mut Work, args: Convert) -> Done {
    let one = begin(work, args.placement, args.layer)?;
    is_free(&one.is)?;
    if one.is.mode == args.mode {
        let other = args.add_by.filter(|by| *by != one.is.add_by);
        return match other {
            Some(_) => Err(bad("it is that already").fix("\"addBy\" alone changes with layer.set")),
            None => Ok(()),
        };
    }
    let (id, n) = (args.placement, one.index);
    seen(work.project, id, &one.is)?;
    let all = layers_of(work.project, one.at);
    let mut was = all.clone();
    was[n].on = true;
    let mut full = was.clone();
    full.iter_mut().for_each(|layer| layer.solo = false);
    full[n].weight = Value::Fixed(1.0);
    let full = with(work.project, &one, &full)?;
    let full = Sight::of(&full, id).ok_or_else(|| bad("it does not move"))?;
    let mut new = was[n].clone();
    new.mode = args.mode;
    if turns(&new) {
        let by = args.add_by.unwrap_or_else(|| "layer".into());
        new.add_by = if adds(&new) { by } else { String::new() };
    } else if let Some(by) = args.add_by {
        new.add_by = by;
    }
    let solo = one.is.solo;
    settle(
        work,
        &one,
        (id, n..n + 1),
        (was, all, Vec::new()),
        (solo, false),
        &|job| job.converted(n, &full, &new),
    )
}

fn to_axes(work: &mut Work, args: ToAxes) -> Done {
    write_anew(work, args.placement, args.into, true)
}

fn to_path(work: &mut Work, args: ToPath) -> Done {
    write_anew(work, args.placement, args.into, false)
}

/// The answer to `motion.tryAs`: what `baked` says of the command that would do it.
///
/// # Errors
/// When it cannot be done, or is like that already.
pub fn try_as(project: &Project, args: TryAs) -> Done<Json> {
    let per_axis = match args.r#as.as_str() {
        "axes" => true,
        "path" => false,
        other => return Err(bad(format!("there is no \"{other}\"")).fix("axes or path")),
    };
    let mut other = project.clone();
    let mut work = Work::new(&mut other, None);
    write_anew(&mut work, args.placement, args.into, per_axis)?;
    work.baked
        .pop()
        .ok_or_else(|| bad("it moves like that already"))
}

/// Changes how a layer says where something is, and nothing else.
fn write_anew(work: &mut Work, id: PlacementId, into: Option<LayerId>, per_axis: bool) -> Done {
    let scene = work.placement(id)?.0;
    let motion = work.project.motions.get(&(scene, id));
    let spot = Spot::into(motion, into)?;
    let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
    let layer = layer.ok_or_else(|| bad(format!("nothing moves {id}")))?.id;
    let one = begin(work, id, layer)?;
    is_free(&one.is)?;
    if per_axis && one.is.going().is_some() {
        return Ok(());
    }
    seen(work.project, id, &one.is)?;
    let has = match per_axis {
        true => !path(&one.is).is_empty(),
        false => going(&one.is).is_some(),
    };
    if !has {
        return match per_axis {
            false if !path(&one.is).is_empty() => Ok(()),
            true => Err(bad("this layer has no path").fix(
                "motion.setValueKey with place.x, \
                 place.y or place.z begins with keys for one axis",
            )),
            false => Err(bad("this layer has no keys for where it is along an axis")),
        };
    }
    let n = one.index;
    let all = layers_of(work.project, one.at);
    let mut was = all.clone();
    was[n].on = true;
    let mut full = was.clone();
    full.iter_mut().for_each(|layer| layer.solo = false);
    full[n].weight = Value::Fixed(1.0);
    let full = with(work.project, &one, &full)?;
    let full = Sight::of(&full, id).ok_or_else(|| bad("it does not move"))?;
    let solo = one.is.solo;
    settle(
        work,
        &one,
        (id, n..n + 1),
        (was, all, Vec::new()),
        (solo, false),
        &|job| job.written_anew(n, &full, per_axis),
    )
}

/// The names of the points of some layers that have one.
fn named(layers: &[Layer]) -> Vec<&String> {
    let paths = layers.iter().filter_map(path_of);
    let points = paths.flat_map(|path| &path.points);
    points.filter_map(|point| point.name.as_ref()).collect()
}

fn has(layer: &Layer, what: &str) -> Refusal {
    let why = format!("the layer \"{}\" has {what}", layer.name);
    bad(why).fix("take it away first, or keep the layer")
}

fn unread(field: &str) -> String {
    format!("a value of \"{field}\" that cannot be read")
}

/// All in a layer that nobody here calculates, knows or can read: what to say of it, and what
/// stands there.
fn strange(own: &Own, layer: &Layer) -> Vec<(String, Json)> {
    let idle = |(name, is): (String, Json)| (format!("\"{name}\", which is not calculated"), is);
    let mut all: Vec<_> = kino_document::idle(&mut layer.clone())
        .into_iter()
        .map(idle)
        .collect();
    let mut word = |is: &str, known: &[&str]| {
        if !known.contains(&is) {
            let say = format!("the word \"{is}\", which is not known here");
            all.push((say, Json::default()));
        }
    };
    if let Some(Early::Word(is)) = path_of(layer).and_then(|path| path.early.as_ref()) {
        word(is, &[Early::START, Early::ALWAYS]);
    }
    for point in path_of(layer).into_iter().flat_map(|path| &path.points) {
        word(&point.shape, &["auto", "corner", "free"]);
        for pace in [&point.arrive, &point.leave] {
            if let Pace::Word(is) = pace {
                word(is, &["auto", "even", "slow"]);
            }
        }
    }
    let ways = &["auto", "line", "step", "jump", "free"];
    let values = layer.focus.iter().filter_map(|is| is.distance.as_ref());
    let values = values.chain([&layer.weight]).filter_map(|is| match is {
        Value::Keys(keys) => Some(keys),
        _ => None,
    });
    let axes = layer.turning().into_iter().flat_map(|axes| axes.all());
    let axes = axes.chain(layer.going().into_iter().flat_map(|axes| axes.all()));
    for key in values.chain(axes).flat_map(|is| &is.keys) {
        word(&key.shape, ways);
    }
    for key in layer.channels.iter().flat_map(|one| &one.keys) {
        word(&key.shape, ways);
    }
    for one in &layer.channels {
        let Some(keyed) = own.keyed(&one.field) else {
            continue;
        };
        for key in &one.keys {
            if !is_read(keyed, key) {
                all.push((unread(&one.field), key.write()));
            }
            let handles = [&key.r#in, &key.out].into_iter().flatten();
            for v in handles.map(|handle| &handle.v).chain([&key.v]) {
                if let (Keyed::Color, Is::Object(parts)) = (keyed, &v.is) {
                    let is_new = |name: &str| !["space", "v", "nits"].contains(&name);
                    let parts = parts.iter().filter(|(name, _)| is_new(name));
                    all.extend(parts.cloned().map(idle));
                }
            }
        }
    }
    all
}

/// Whether all that is strange in some layers is in the new one as it was.
fn keeps(own: &Own, was: &[Layer], new: &Layer) -> Done {
    let mut there = strange(own, new);
    for layer in was {
        for one in strange(own, layer) {
            let Some(at) = there.iter().position(|is| *is == one) else {
                return Err(has(layer, &one.0));
            };
            there.swap_remove(at);
        }
    }
    Ok(())
}

/// Puts what `make` plans in the place of some layers, once all is seen as before with it. When
/// that is `sure` nobody has to look.
fn settle(
    work: &mut Work,
    one: &One,
    (id, places): (PlacementId, std::ops::Range<usize>),
    (mut was, all, mut gone): (Vec<Layer>, Vec<Layer>, Vec<String>),
    (solo, sure): (bool, bool),
    make: &dyn Fn(&Job) -> Done<Plan>,
) -> Done {
    was.iter_mut().for_each(|layer| layer.solo = false);
    let before = with(work.project, one, &was)?;
    let scene = work.placement(id)?.0;
    // Its end counts what is not seen, too, but not what is off.
    let mut counted = all.clone();
    for (layer, was) in counted.iter_mut().zip(&was) {
        layer.on = was.on;
    }
    let whole = with(work.project, one, &counted)?;
    let end = end_of(&whole, scene);
    let still = || bad("it does not move");
    let mut keys: BTreeSet<i64> = BTreeSet::new();
    for layer in &was {
        keys.extend(moments(layer, None));
    }
    let looks = was.iter().any(|layer| layer.on && looks_at(layer));
    let times = |all| {
        Times::of(&whole, id, &keys, looks, all).ok_or_else(|| {
            let fix = "take away what comes long after the rest, or do it in parts";
            bad("it moves for too long to be written anew").fix(fix)
        })
    };
    // What only goes over as it is needs no more, however long the scene is.
    let mut there = times(false)?;
    let fields = fields(&before, id, &was);
    let is = &before.placements[&id].1;
    let entity = before.entities.get(&is.entity).ok_or_else(still)?;
    let own = Own::of(is, entity);
    let reach = if sure { [0.0; 2] } else { reach(&before, id) };
    let (mut tight, mut anew, mut tries) = (1.0, false, 0);
    let mut worst = Off::default();
    while tries < 4 {
        let job = Job {
            id,
            was: &before,
            sight: Sight::of(&before, id).ok_or_else(still)?,
            layers: &was,
            times: &there,
            reach,
            tight,
            anew,
            lacks: Cell::default(),
            spins: Cell::default(),
            left: Cell::new(LOOKS),
            large: Cell::default(),
            blind: Cell::default(),
        };
        let plan = make(&job);
        if job.lacks.get() {
            there = times(true)?;
            continue;
        }
        if job.spins.get() {
            return Err(bad("it goes around too fast to be written anew"));
        }
        if job.left.get() == 0 {
            return Err(bad("it moves too far or too wildly to be written anew"));
        }
        let mut plan = plan?;
        if job.blind.get() {
            return Err(bad("what is below it cannot be calculated"));
        }
        keeps(&own, &all[places.clone()], &plan.layer)?;
        tries += 1;
        let mut layers = was.clone();
        put_one(&mut layers, &places, &plan.layer);
        let mut now = with(work.project, one, &layers)?;
        if end_of(&now, scene) != end {
            let clock = &work.placement(id)?.1.clock;
            let last = clock.own_between(end);
            if lasts(&mut plan.layer, last, clock.runs_back()) {
                layers[places.start] = plan.layer.clone();
                now = with(work.project, one, &layers)?;
            }
            if end_of(&now, scene) != end {
                let [is, was] = [end_of(&now, scene), end].map(seconds);
                let why = format!("the scene would end at {is} s, not at {was} s");
                return Err(bad(why).fix("give the scene a length of its own"));
            }
        }
        let mut off = Off::default();
        if !sure {
            off = Off::of([&before, &now], &there, &fields, reach).ok_or_else(still)?;
        }
        if let Some(why) = off.unseen.take().filter(|_| !plan.exact) {
            // Nobody can look whether it is as before, or make something of it.
            return Err(bad(why));
        }
        let much = off.much;
        if much > 1.0 {
            worst = off;
            if plan.exact && anew {
                break;
            }
            (tight, anew) = match plan.exact || much.is_infinite() && !anew {
                true => (tight, true),
                false => ((tight / (much * 2.0)).max(1e-3), anew),
            };
            continue;
        }
        let left = named(std::slice::from_ref(&plan.layer));
        let points = named(&all[places.clone()]).into_iter();
        let points = points.filter(|name| !left.contains(name));
        gone.extend(points.map(|name| format!("the point \"{name}\"")));
        let bound = |layers: &[Layer]| layers.iter().map(|is| is.bound().len()).sum::<usize>();
        if bound(std::slice::from_ref(&plan.layer)) < bound(&all[places.clone()]) {
            gone.push("what went along with a marker".into());
        }
        // Points and angles there would make it longer.
        let after = off.gone.iter();
        gone.extend(after.map(|what| format!("{what} after {} s", seconds(end))));
        let mut new = all;
        plan.layer.solo = solo;
        plan.layer.on = new[places.start].on || places.len() == 2 && plan.layer.on;
        let most = [("m", off.far), ("degrees", off.turn), ("value", off.value)];
        let most = most.map(|(name, is)| (name.to_string(), is.write()));
        let baked = [
            ("layer", plan.layer.id.write()),
            ("exact", plan.exact.write()),
            ("keys", count(&plan.layer).write()),
            ("most", Is::Object(most.into()).into()),
            ("froze", plan.froze.write()),
            ("dropped", gone.write()),
        ];
        put_one(&mut new, &places, &plan.layer);
        work.set(one.at, &one.layers, &new)?;
        let baked = baked.map(|(name, is)| (name.to_string(), is));
        work.baked.push(Is::Object(baked.into()).into());
        return Ok(());
    }
    let mut why = worst.say;
    if worst.after {
        why += ", when its scene is over";
        return Err(bad(why).fix("give the scene a length of its own"));
    }
    let mut above = was[places.end..].iter().filter(|layer| layer.on);
    let mut others = above.clone();
    if others.any(|layer| adds(layer) && layer.add_by == "axes" && turns(layer)) {
        why += ", because a layer above adds to its angles";
    } else if above.any(|layer| matches!(Looks::of(layer), Looks::Along(_))) {
        why += ", because a layer above looks where its path goes";
    }
    Err(bad(why))
}

/// Puts one layer in the place of one or two.
fn put_one(layers: &mut Vec<Layer>, places: &std::ops::Range<usize>, one: &Layer) {
    layers[places.start] = one.clone();
    if places.len() == 2 {
        layers.remove(places.start + 1);
    }
}

fn seconds(t: Time) -> f64 {
    let t = t.flicks() as f64 / FLICKS_PER_SECOND as f64;
    (t * 1000.0).round() / 1000.0
}

/// How many points and keys a layer has.
fn count(layer: &Layer) -> i64 {
    let points = path_of(layer).map_or(0, |path| path.points.len());
    let weights = match &layer.weight {
        Value::Keys(Keys { keys, .. }) => keys.len(),
        _ => 0,
    };
    let rows = layer.channels.iter().map(|one| one.keys.len());
    let turned = turned_at(layer).len() + placed_at(layer).count();
    (points + turned + weights + rows.sum::<usize>()) as i64
}

/// Whether two moments are too close to each other for a key at each.
fn is_close(a: Time, b: Time) -> bool {
    (a.flicks() - b.flicks()).abs() < FLICKS_PER_SECOND / 1000
}

/// Lets something in a layer last until `t` of its own time, or begin then when that runs back,
/// so that nothing is seen of it. Whether it can.
fn lasts(layer: &mut Layer, t: Time, back: bool) -> bool {
    let id = layer.id;
    let adds = adds(layer);
    let path = layer.position.as_mut().and_then(|is| is.path.as_mut());
    if let Some(path) = path.filter(|path| path.points.iter().any(|point| point.t.is_some())) {
        let points = &mut path.points;
        let timed = |point: &Point| point.t.is_some();
        let at = if back {
            points.iter().position(timed)
        } else {
            points.iter().rposition(timed)
        };
        let Some(at) = at else { return false };
        if points[at].t.is_some_and(|is| is_close(is, t)) {
            points[at].t = Some(t);
            return true;
        }
        let used = |n: &usize| points.iter().all(|point| point.id != new_point(id, *n));
        let new = Point {
            id: new_point(id, (0..).find(used).unwrap_or_default()),
            p: points[at].p,
            t: Some(t),
            shape: points[at].shape.clone(),
            arrive: Pace::default(),
            leave: Pace::default(),
            ..Point::default()
        };
        if !back {
            // It stands there anyway.
            points[at].stay = Time::default();
        }
        points.insert(if back { at } else { at + 1 }, new);
        return true;
    }
    let axes = layer.position.as_mut().and_then(|is| is.axes.as_mut());
    let turns = layer.facing.as_mut().and_then(|is| is.axes.as_mut());
    let axes = axes.into_iter().flat_map(Axes::all_mut);
    let mut axes = axes.chain(turns.into_iter().flat_map(TurnAxes::all_mut));
    let axis = axes.find(|axis| !axis.keys.is_empty());
    drop(axes);
    if let Some(axis) = axis {
        let at = if back { 0 } else { axis.keys.len() - 1 };
        if is_close(axis.keys[at].t, t) {
            axis.keys[at].t = t;
            return true;
        }
        let new = Key {
            t,
            v: axis.keys[at].v,
            shape: "step".into(),
            ..Key::default()
        };
        if back {
            axis.keys.insert(0, new);
        } else {
            axis.keys[at].shape = "step".into();
            axis.keys.push(new);
        }
        return true;
    }
    if adds {
        let point = Point {
            id: new_point(id, 0),
            t: Some(t),
            ..Point::default()
        };
        let mut position = Position::default();
        position.path.get_or_insert_default().points = vec![point];
        layer.position = Some(position);
    }
    adds
}
