//! Who says what a value is, and which of them counts.

pub(crate) mod bake;
pub(crate) mod drawn;
pub(crate) mod fit;
pub(crate) mod keys;
pub(crate) mod place;
pub(crate) mod same;
pub(crate) mod stack;

use kino_document::{
    ANGLES, Channel, Entity, Field, Json, Key, Keyed, Layer, LayerId, Motion, Own, PLACES, Place,
    Placement, PlacementId, Project, Rule, SceneId, Turn,
};
use kino_math::{AxisOrder, Quat, Time};

use crate::kept::Kept;
use crate::layers::bake::path_in;
use crate::layers::drawn::as_drawn;
use crate::layers::fit::angles_at;
use crate::layers::keys::{keys_at, numbers_of};
use crate::layers::place::places_at;
use crate::layers::stack::{
    Laid, Now, adds, angle_hidden, covered, is_alone, order_of, places, plain, row, stack,
    that_count, that_lean, value,
};
use crate::way::facing::read_on_path;
use crate::way::follow::follows;
use crate::way::{goes_somewhere, layer_of};

/// All that can say what a value is, the one that counts first: only this moment, only this shot,
/// keys, only this scene, the placement, a version of the entity, and the entity itself.
pub const LAYERS: [&str; 7] = [
    "moment",
    "shot",
    "time",
    "scene",
    "placement",
    "variant",
    "entity",
];
/// The number of the keys among them, and of what is written about a placement and an entity.
pub const TIME: usize = 2;
const SHOT: usize = 1;
const PLACEMENT: usize = 4;
const ENTITY: usize = 6;

/// Which of them counts, and what it says.
pub fn wins<T>(all: [Option<T>; 7]) -> Option<(usize, T)> {
    let mut all = all.into_iter().enumerate();
    all.find_map(|(layer, says)| Some((layer, says?)))
}

/// How a placement moves, and why that does not count if it does not.
pub(crate) fn motion_of(
    project: &Project,
    (scene, id): (SceneId, PlacementId),
) -> (Option<&Motion>, Option<String>) {
    let held = project.stops(Place::Motion(scene, id));
    let held = held.map(|broken| broken.say.clone());
    let motion = project.motions.get(&(scene, id));
    (motion.filter(|_| held.is_none()), held)
}

/// What a field is without its layers.
pub(crate) fn written_at(own: &Own, field: &str, keyed: Keyed, time: Time) -> Option<Json> {
    let is = own.written(field).map(|is| plain(is, keyed, time));
    is.or_else(|| own.usual(field))
}

/// A placement as its keys make it at `time`, and whether its size comes from keys. Notes in `say`
/// which keys do nothing. `None` when it has none, because most have none and a copy takes time.
/// The second stack is what lies on top in one shot alone.
pub(crate) fn own_at<'a>(
    project: &Project,
    scene: SceneId,
    (placement, entity): (&'a Placement, &'a Entity),
    [stack, on_top]: [&[Laid]; 2],
    time: Time,
    say: &mut Vec<String>,
) -> Option<Box<(Own<'a>, bool)>> {
    let is_about = |one: &&Channel| !one.keys.is_empty() && one.is_about(placement.id);
    let rows = stack.iter().chain(on_top);
    let rows = rows.flat_map(|laid| &laid.layer.channels);
    let mut fields: Vec<&str> = Vec::new();
    for one in rows.filter(is_about) {
        let field = one.field.as_str();
        // However many layers say something about it.
        if !fields.contains(&field) {
            fields.push(field);
        }
    }
    if fields.is_empty() {
        return None;
    }
    let (as_written, mut sized) = (Own::of(placement, entity), false);
    let mut own = as_written.clone();
    for field in fields {
        let at = (scene, placement.id);
        let done = own.change(field, |keyed| {
            let below = || written_at(&as_written, field, keyed, time);
            // Whatever else is written is in the copy already.
            let mut all = [const { None }; 7];
            all[TIME] = value(project, at, stack, (field, keyed), time, &below, None);
            if !on_top.is_empty() {
                let below = || all[TIME].clone().or_else(below);
                all[SHOT] = value(project, at, on_top, (field, keyed), time, &below, None);
            }
            wins(all).map(|(_, says)| says)
        });
        sized |= field == "at.s" || field.starts_with("body.");
        if let Err(why) = done {
            say.push(format!("its keys for \"{field}\" do nothing: {why}"));
        }
    }
    Some(Box::new((own, sized)))
}

/// What is known of a field of a placement at a moment.
#[derive(Clone, Debug)]
pub struct Said {
    /// What sort of value it is.
    pub keyed: Keyed,
    /// What each of [`LAYERS`] says that is calculated so far. A value that is an expression or
    /// comes from a rule is nothing yet.
    pub all: [Option<Json>; 7],
    /// What it is when none of them says anything.
    pub usual: Json,
    /// The keys in the layer that was asked for, when it has any, and what the others make of the
    /// value without them.
    pub channel: Option<Channel>,
    without: Option<Json>,
    /// What the keys of that layer say by themselves.
    pub its: Option<Json>,
    /// The layer above it that covers all of that.
    pub covered_by: Option<LayerId>,
    /// Whether that layer alone moves it: see [`is_alone`].
    pub alone: bool,
    /// Whether any layer that is on has keys for it.
    pub has_keys: bool,
    /// Why this is not what is seen, or not all of it.
    pub say: Option<String>,
}

impl Said {
    /// Who says what it is, and what that is.
    #[must_use]
    pub fn value(&self) -> (&'static str, Json) {
        let says = wins(self.all.each_ref().map(Option::as_ref));
        says.map_or_else(
            || ("usual", self.usual.clone()),
            |(layer, is)| (LAYERS[layer], is.clone()),
        )
    }

    /// The same as if it had no keys: what it is when they go away.
    #[must_use]
    pub fn without_keys(&self) -> Self {
        let mut other = self.clone();
        (other.all[TIME], other.channel) = (other.without.take(), None);
        (other.its, other.covered_by) = (None, None);
        other
    }
}

/// Whether a value goes on being what it is at this moment when its keys go away. What belongs to
/// the placement does. That of an entity would change wherever it stands, and goes back. What has
/// no size would never be seen again.
#[must_use]
pub fn stays(field: &str, keyed: Keyed, now: &Json) -> bool {
    let sizes = numbers_of(keyed, now, false).unwrap_or_default();
    is_here(field) && sizes.iter().filter(|x| **x == 0.0).count() < 2
}

/// As a file has it.
fn line(json: &Json) -> String {
    let mut line = String::new();
    json.write_line(&mut line);
    line.trim_end().into()
}

/// Whether it is written with the placement, and not with the entity.
fn is_here(field: &str) -> bool {
    !field.starts_with("body.") && !field.starts_with("materials.")
}

/// Who says what a field of a placement is at a moment of its own time. The keys are those of the
/// layer `into`, or else of the uppermost that was made by hand. `solo` is whether only those are
/// seen that say so. `None` when keys cannot change it.
#[must_use]
pub fn said(
    project: &Project,
    id: PlacementId,
    field: &str,
    own_time: Time,
    into: Option<LayerId>,
    solo: bool,
) -> Option<Said> {
    if let Some(axis) = ANGLES.iter().position(|name| *name == field) {
        return said_angle(project, id, axis, own_time, (into, solo));
    }
    if let Some(axis) = PLACES.iter().position(|name| *name == field) {
        return said_place(project, id, axis, own_time, (into, solo));
    }
    let (scene, placement) = project.placements.get(&id)?;
    let own = Own::of(placement, project.entities.get(&placement.entity)?);
    let keyed = own.keyed(field)?;
    let of = (*scene, id);
    let motion = motion_of(project, of).0;
    let mut stack = motion.map_or(Vec::new(), |is| stack(is, own_time, solo, &mut Vec::new()));
    let below = || written_at(&own, field, keyed, own_time);
    let laid = |stack: &[Laid]| value(project, of, stack, (field, keyed), own_time, &below, None);
    let layer = motion.and_then(|motion| layer_of(motion, into));
    let channel = layer.and_then(|layer| row(layer, id, field)).cloned();
    let sorted = !project.breaks(Place::Motion(*scene, id), Rule::Times);
    let its = channel.as_ref();
    let its = its.and_then(|channel| keys_at(&channel.keys, keyed, own_time, sorted));
    let covered_by = covering(project, (id, field), layer, &channel, (own_time, solo));
    // Keys can lead beyond what a picture can use, and nothing else can without being told.
    let mut say = None;
    let mut drawn = |is: Json| {
        let drawn = as_drawn(field, &is);
        if drawn != is && say.is_none() {
            let why = format!("its keys say {}, and the picture uses", line(&is));
            say = Some(format!("{why} {}", line(&drawn)));
        }
        drawn
    };
    let mut all = [const { None }; 7];
    all[TIME] = laid(&stack).map(&mut drawn);
    all[if is_here(field) { PLACEMENT } else { ENTITY }] = own.written(field).map(|written| {
        let has_keys = written.get("keys").is_some();
        let is = plain(written, keyed, own_time);
        if has_keys { drawn(is) } else { is }
    });
    stack.retain(|laid| layer.is_none_or(|layer| laid.layer.id != layer.id));
    Some(Said {
        keyed,
        all,
        usual: own.usual(field)?,
        its,
        covered_by,
        channel,
        without: laid(&stack).map(|is| as_drawn(field, &is)),
        alone: motion
            .zip(layer)
            .is_none_or(|(motion, layer)| is_alone(motion, layer)),
        has_keys: motion
            .is_some_and(|motion| that_count(motion).any(|one| row(one, id, field).is_some())),
        say,
    })
}

/// The layer that covers what this one says, when it has any keys for that.
fn covering(
    project: &Project,
    (id, field): (PlacementId, &str),
    layer: Option<&Layer>,
    channel: &Option<Channel>,
    (own_time, solo): (Time, bool),
) -> Option<LayerId> {
    let layer = layer.filter(|_| channel.is_some())?;
    covered(project, id, layer.id, field, own_time, solo).map(|above| above.id)
}

/// The three angles of something as it stands, and their order. When nobody wrote them down and
/// it looks where its path goes, they are those with which it goes on doing so. `None` when its
/// direction changes with time or is calculated. `order` is another one than it has.
#[must_use]
pub fn angles_of(
    project: &Project,
    id: PlacementId,
    order: Option<AxisOrder>,
) -> Option<([f64; 3], AxisOrder)> {
    let (scene, placement) = project.placements.get(&id)?;
    let is = placement.at.q.fixed()?;
    let motion = project.motions.get(&(*scene, id));
    let order = order.unwrap_or_else(|| order_of(is, motion));
    let leans =
        |motion: &&Motion| goes_somewhere(motion) && that_lean(motion.layers()).next().is_some();
    Some(match is {
        Turn::Quat(q) if motion.as_ref().is_some_and(leans) => {
            (read_on_path(order, Quat(*q)), order)
        }
        _ => (is.angles(order), order),
    })
}

/// The same as [`said`] for one of the three angles. Its keys stand somewhere else, and layers
/// lay whole directions on each other. So it is what the one layer says.
fn said_angle(
    project: &Project,
    id: PlacementId,
    axis: usize,
    time: Time,
    (into, solo): (Option<LayerId>, bool),
) -> Option<Said> {
    let motion = motion_of(project, (project.placements.get(&id)?.0, id)).0;
    let layer = motion.and_then(|motion| layer_of(motion, into));
    let is = project.placements[&id].1.at.q.fixed()?;
    let turning = layer.and_then(Layer::turning);
    let still = match turning {
        Some(axes) => is.angles(axes.order),
        None => angles_of(project, id, None)?.0,
    };
    let keys = turning.map(|axes| (axes, axes.all()[axis]));
    let keys = keys.filter(|(_, axis)| !axis.keys.is_empty());
    let mut all = [const { None }; 7];
    // What adds begins at nothing, however it stands.
    all[PLACEMENT] = (!layer.is_some_and(adds)).then(|| still[axis].write());
    all[TIME] = keys.map(|(axes, _)| angles_at(axes, is, time, false)[axis].write());
    let has = |layer: &Layer| {
        let axes = layer.turning();
        axes.is_some_and(|axes| !axes.all()[axis].keys.is_empty())
    };
    let channel = keys.map(|(_, axis_keys)| Channel {
        field: ANGLES[axis].into(),
        keys: axis_keys.keys.write().to().unwrap_or_default(),
        ..Channel::default()
    });
    Some(Said {
        keyed: Keyed::Number,
        its: all[TIME].clone(),
        all,
        usual: 0.0.write(),
        covered_by: covering(project, (id, ANGLES[axis]), layer, &channel, (time, solo)),
        channel,
        without: None,
        alone: motion
            .zip(layer)
            .is_none_or(|(motion, layer)| is_alone(motion, layer)),
        has_keys: motion.is_some_and(|motion| that_count(motion).any(has)),
        say: layer
            .filter(|_| keys.is_some())
            .and_then(|layer| angle_hidden(project, id, layer, time)),
    })
}

/// The same as [`said`] for where something is along one axis. Its keys stand with its path, and
/// layers lay places on each other like any number.
fn said_place(
    project: &Project,
    id: PlacementId,
    axis: usize,
    time: Time,
    (into, solo): (Option<LayerId>, bool),
) -> Option<Said> {
    let (scene, placement) = project.placements.get(&id)?;
    let of = (*scene, id);
    let still = *placement.at.p.fixed()?;
    let motion = motion_of(project, of).0;
    let mut stack = motion.map_or(Vec::new(), |is| stack(is, time, solo, &mut Vec::new()));
    let now = Now::by(&placement.clock, time);
    let laid = |stack: &[Laid]| {
        let kept = &mut Kept::default();
        let lies = places(kept, project, of, stack, now, &|| Ok(still), None);
        Some(lies.ok()?.p?[axis].write())
    };
    let layer = motion.and_then(|motion| layer_of(motion, into));
    let keys = |layer: &Layer| layer.going().map(|axes| axes.all()[axis].keys.write());
    let keys = layer.and_then(keys).and_then(|keys| keys.to().ok());
    let keys = keys.filter(|keys: &Vec<Key<Json>>| !keys.is_empty());
    let mut all = [const { None }; 7];
    all[TIME] = laid(&stack);
    all[PLACEMENT] = Some(still[axis].write());
    stack.retain(|laid| layer.is_none_or(|layer| laid.layer.id != layer.id));
    let has = |layer: &Layer| {
        layer
            .going()
            .is_some_and(|axes| !axes.all()[axis].keys.is_empty())
    };
    let sorted = !project.breaks(Place::Motion(*scene, id), Rule::Times);
    let its = layer.and_then(Layer::going).filter(|_| keys.is_some());
    let its = its.map(|axes| places_at(axes, [0.0; 3], time, sorted)[axis].write());
    let channel = keys.map(|keys| Channel {
        field: PLACES[axis].into(),
        keys,
        ..Channel::default()
    });
    Some(Said {
        keyed: Keyed::Number,
        all,
        usual: 0.0.write(),
        its,
        covered_by: covering(project, (id, PLACES[axis]), layer, &channel, (time, solo)),
        channel,
        without: laid(&stack),
        alone: motion
            .zip(layer)
            .is_none_or(|(motion, layer)| is_alone(motion, layer)),
        has_keys: motion.is_some_and(|motion| that_count(motion).any(has)),
        say: layer.and_then(|layer| {
            if follows(layer) {
                return Some("it follows something, which says where it is".into());
            }
            let path = !path_in(layer).is_empty();
            path.then(|| "a path says where it is, and not each axis alone".into())
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_that_says_something_wins() {
        // Written down once more, so that nobody changes the order without noticing.
        let order = "moment shot time scene placement variant entity";
        for there in 0..128_u32 {
            let mut all = [None; 7];
            for (n, name) in order.split(' ').enumerate() {
                all[n] = (there & (1 << n) != 0).then_some(name);
            }
            let first = order
                .split(' ')
                .enumerate()
                .find(|(n, _)| there & (1 << n) != 0);
            assert_eq!(wins(all), first);
            assert!(first.is_none_or(|(n, name)| LAYERS[n] == name));
        }
        assert_eq!(
            (LAYERS[TIME], LAYERS[PLACEMENT], LAYERS[ENTITY]),
            ("time", "placement", "entity")
        );
    }
}
