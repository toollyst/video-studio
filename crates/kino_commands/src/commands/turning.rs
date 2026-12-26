use kino_document::{Json, Layer, Place, PlacementId, SceneId, Step, Take, Turn, TurnAxes, Value};
use kino_evaluate::{Turning, angles_of, fit, looks_back};
use kino_math::{AxisOrder, Quat};

use super::placement::{DIRECTION, look_the_other_way, not_fixed};
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Says in which order the three angles of something turn it, and gives it others with which
    /// it is turned as before at every moment. What changes with time gets the keys it needs for
    /// that: at any picture it is a tenth of a degree off at most.
    Command "motion.setRotationOrder" => set_rotation_order, Edit, Quick,
        ["도는 차례", "The order of the three angles"] when ["placement"],
    SetRotationOrder {
        /// What is turned.
        placement: PlacementId,
        /// The outermost axis first. "YXZ" turns around z first and around y last. It is what
        /// USD, Maya and Blender call ZXY.
        order: String where ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"],
    }
}

/// # Errors
/// When there is no such order.
pub fn order_named(name: &str) -> Done<AxisOrder> {
    let names = AxisOrder::ALL.map(|(name, _)| name);
    AxisOrder::named(name).ok_or_else(|| {
        let why = format!("there is no order \"{name}\"");
        Refusal::bad(why).fix(format!("one of {}", names.join(", ")))
    })
}

fn set_rotation_order(work: &mut Work, args: SetRotationOrder) -> Done {
    let (id, order) = (args.placement, order_named(&args.order)?);
    let (scene, is) = work.placement(id)?;
    let scene = *scene;
    let old = *is.at.q.fixed().ok_or_else(not_fixed)?;
    let (e, was) = angles_of(work.project, id, None).ok_or_else(not_fixed)?;
    let new = if was == order {
        Turn::Angles(e, order)
    } else {
        Turn::Angles(order.near(Quat(old.q()), e), order)
    };
    change_angles(work, scene, id, &|axes| {
        let turning = Turning { axes, still: &old };
        let fit = || fit(turning, order, &new, &|q| q).ok_or_else(too_far);
        (axes.order != order).then(fit).transpose()
    })?;
    if looks_back(&old, &new) {
        look_the_other_way(work, scene, id)?;
    }
    if new == old {
        return Ok(());
    }
    work.set(Place::Placement(scene, id), &DIRECTION, &new)
}

/// What is said when an angle is beyond [`TurnAxes::FAR`].
pub fn too_far() -> Refusal {
    Refusal::range("an angle goes beyond a million degrees")
        .fix("each is from -1000000 to 1000000, also over time")
}

/// Whether a layer covers what is below it with angles of its own. Those of one that adds only say
/// how much further it turns: they stay as they are, in their own order.
pub fn covers_with_angles(layer: &Layer) -> bool {
    layer.mode != "add" && layer.turning().is_some()
}

/// The angles of every layer that does so, in all takes.
pub fn angles_in(takes: &mut [Take]) -> impl Iterator<Item = &mut TurnAxes> {
    let layers = takes.iter_mut().flat_map(|take| &mut take.layers);
    let layers = layers.filter(|layer| covers_with_angles(layer));
    layers.filter_map(|layer: &mut Layer| layer.facing.as_mut()?.axes.as_mut())
}

/// Gives all of them others, where `to` has some.
pub fn change_angles(
    work: &mut Work,
    scene: SceneId,
    id: PlacementId,
    to: &dyn Fn(&TurnAxes) -> Done<Option<TurnAxes>>,
) -> Done {
    let Some(motion) = work.project.motions.get(&(scene, id)) else {
        return Ok(());
    };
    let (mut takes, mut changed) = (motion.takes.clone(), false);
    for axes in angles_in(&mut takes) {
        if let Some(new) = to(axes)? {
            (*axes, changed) = (new, true);
        }
    }
    if !changed {
        return Ok(());
    }
    work.set(Place::Motion(scene, id), &[Step::Field("takes")], &takes)
}

/// Makes the direction what it is around one axis now, when its keys go away.
pub fn keep_angle(
    work: &mut Work,
    scene: SceneId,
    id: PlacementId,
    (axis, order): (usize, AxisOrder),
    v: &Json,
) -> Done {
    let is = work.placement(id)?.1.at.q.fixed();
    let mut e = is.ok_or_else(not_fixed)?.angles(order);
    let v: f64 = v.clone().to()?;
    // Between two keys their handles can lead it further. The same turn is nearer.
    let near = v.abs() <= TurnAxes::FAR;
    e[axis] = if near { v } else { v % 360.0 };
    let new = Value::Fixed(Turn::Angles(e, order));
    work.set(Place::Placement(scene, id), &DIRECTION, &new)
}
