//! Who says what a value is, and which of them counts.

use kino_document::{
    Channel, Entity, Is, Json, Keyed, Keys, Layer, Own, Place, Placement, PlacementId, Project,
    Rule, SceneId,
};
use kino_math::Time;

use crate::keys::{keys_at, numbers_of};
use crate::way::{by_hand, is_whole};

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
const PLACEMENT: usize = 4;
const ENTITY: usize = 6;

/// Which of them counts, and what it says.
pub fn wins<T>(all: [Option<T>; 7]) -> Option<(usize, T)> {
    let mut all = all.into_iter().enumerate();
    all.find_map(|(layer, says)| Some((layer, says?)))
}

/// What was made by hand to move a placement, and why it does not count if it does not.
pub(crate) fn hand(
    project: &Project,
    scene: SceneId,
    id: PlacementId,
) -> (Option<&Layer>, Option<String>) {
    let held = project.stops(Place::Motion(scene, id));
    let held = held.map(|broken| broken.say.clone());
    let motion = project.motions.get(&(scene, id));
    let layer = motion.filter(|_| held.is_none()).and_then(by_hand);
    (layer.map(|(layer, _)| layer), held)
}

/// What the keys of this field say. Of two rows for one field the later counts.
fn by_keys(
    project: &Project,
    at: (SceneId, PlacementId),
    channels: &[Channel],
    (field, keyed): (&str, Keyed),
    time: Time,
) -> Option<Json> {
    let mut all = channels.iter().rev();
    let found = all.find(|one| one.field == field && one.is_about(at.1) && !one.keys.is_empty());
    let sorted = !project.breaks(Place::Motion(at.0, at.1), Rule::Times);
    keys_at(&found?.keys, keyed, time, sorted)
}

/// A placement as its keys make it at `time`, and whether its size comes from keys. Notes in `say`
/// which keys do nothing. `None` when it has none, because most have none and a copy takes time.
pub(crate) fn own_at<'a>(
    project: &Project,
    scene: SceneId,
    (placement, entity): (&'a Placement, &'a Entity),
    layer: Option<&Layer>,
    time: Time,
    say: &mut Vec<String>,
) -> Option<Box<(Own<'a>, bool)>> {
    // Without any key a row says nothing.
    let has_keys = |one: &&Channel| !one.keys.is_empty();
    let layer = layer.filter(|layer| layer.channels.iter().any(|one| has_keys(&one)))?;
    if is_whole(layer).is_err() {
        say.push("its keys are added to another motion, which is not calculated yet".into());
        return None;
    }
    let (mut own, mut sized) = (Own::of(placement, entity), false);
    for channel in layer
        .channels
        .iter()
        .filter(has_keys)
        .filter(|one| one.is_about(placement.id))
    {
        let field = channel.field.as_str();
        let at = (scene, placement.id);
        let done = own.change(field, |keyed| {
            let keys = by_keys(project, at, &layer.channels, (field, keyed), time);
            // Whatever else is written is in the copy already.
            let mut all = [const { None }; 7];
            all[TIME] = keys;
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
    /// The keys, when it has any.
    pub channel: Option<Channel>,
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
        (other.all[TIME], other.channel) = (None, None);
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

/// Whether it is written with the placement, and not with the entity.
fn is_here(field: &str) -> bool {
    !field.starts_with("body.") && !field.starts_with("materials.")
}

/// Who says what a field of a placement is at `time`. `None` when keys cannot change it.
#[must_use]
pub fn said(project: &Project, id: PlacementId, field: &str, time: Time) -> Option<Said> {
    let (scene, placement) = project.placements.get(&id)?;
    let own = Own::of(placement, project.entities.get(&placement.entity)?);
    let keyed = own.keyed(field)?;
    let layer = hand(project, *scene, id)
        .0
        .filter(|layer| is_whole(layer).is_ok());
    let channels = layer.map_or(&[][..], |layer| &layer.channels);
    let mut all = [const { None }; 7];
    all[TIME] = by_keys(project, (*scene, id), channels, (field, keyed), time);
    all[if is_here(field) { PLACEMENT } else { ENTITY }] = own.written(field).map(|is| {
        let changes = ["keys", "f", "from"]
            .iter()
            .any(|name| is.get(name).is_some());
        if !changes {
            return is;
        }
        let keys = is.to::<Keys<Json>>().ok();
        let is = keys.and_then(|is| keys_at(&is.keys, keyed, time, false));
        is.unwrap_or_else(|| Is::Nothing.into())
    });
    let mut rows = channels.iter().rev();
    let channel = rows.find(|one| one.field == field && one.is_about(id) && !one.keys.is_empty());
    Some(Said {
        keyed,
        all,
        usual: own.usual(field)?,
        channel: channel.cloned(),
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
