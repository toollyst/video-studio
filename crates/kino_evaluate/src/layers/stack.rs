//! What lies on what when several layers move one thing.
//!
//! From below: each changes what is there by its weight. `over` goes from there to what it says,
//! and `add` says how much more.

use kino_document::{
    Along, Channel, Clock, Is, Json, Keyed, Keys, Layer, LayerId, Motion, Own, Place, PlacementId,
    Project, Rule, SceneId, Turn,
};
use kino_math::{AxisOrder, Quat, Time};

use crate::frame::{swapped, times};
use crate::kept::Kept;
use crate::layers::keys::{amount_at, keys_at, lay, solved};
use crate::layers::place::places_at;
use crate::layers::{motion_of, written_at};
use crate::way::facing::{Axes, Looks};
use crate::way::follow::{self, follows, heard};
use crate::way::{Track, points_of};

/// A moment of the scene, and which one that is in the own time of something. What is written about
/// how that moves is in its own time, and where others are at that moment is not.
#[derive(Clone, Copy, Debug)]
#[allow(missing_docs)]
pub struct Now {
    pub scene: Time,
    pub own: Time,
}

impl Now {
    /// At `scene`.
    #[must_use]
    pub fn of(clock: &Clock, scene: Time) -> Self {
        let own = clock.own(scene);
        Self { scene, own }
    }

    /// When it comes to its own moment `own`.
    #[must_use]
    pub fn by(clock: &Clock, own: Time) -> Self {
        let scene = clock.seen_at(own).unwrap_or(own);
        Self { scene, own }
    }
}

/// A layer that counts at a moment.
pub(crate) struct Laid<'a> {
    /// Its number in the take.
    pub at: usize,
    pub layer: &'a Layer,
    /// How much of it counts, never 0.
    pub w: f64,
}

/// Three angles that somebody wrote down, and their order.
pub type Angles = Option<(AxisOrder, [f64; 3])>;

/// Whether the layer adds to what is below it, and does not replace that.
#[must_use]
pub fn adds(layer: &Layer) -> bool {
    layer.mode == "add"
}

/// Whether a layer is about this field: `position`, `facing` or one that has keys.
#[must_use]
pub fn tells(layer: &Layer, field: &str) -> bool {
    layer.fields.is_empty() || layer.fields.iter().any(|one| one == field)
}

/// What a layer says about where it looks, whatever its motion is. One that adds only says how
/// much further it turns.
pub(crate) fn asks(layer: &Layer) -> Looks<'_> {
    match adds(layer) {
        _ if !tells(layer, "facing") => Looks::Still,
        true if adds_no_turn(layer).is_some() => Looks::Still,
        true => layer.turning().map_or(Looks::Still, Looks::Turned),
        false => Looks::of(layer),
    }
}

/// Why nothing is turned by what a layer that adds says about where it looks.
fn adds_no_turn(layer: &Layer) -> Option<String> {
    match layer.add_by.as_str() {
        _ if layer.turning().is_none() => Some(NOT_WHERE.into()),
        "" => Some("nobody said how its turns add".into()),
        "layer" | "axes" => None,
        by => Some(format!(
            "its turns add as \"{by}\", which is not known here"
        )),
    }
}

const NOT_WHERE: &str = "only what covers can say where to look";

/// The same, once it is known whether there is a path to look along. Without one its angles
/// count. One that has not begun yet is there.
#[must_use]
pub fn looks<'a>(motion: &Motion, layer: &'a Layer) -> Looks<'a> {
    let turned = layer.turning().filter(|_| !leads(motion, layer));
    match (asks(layer), turned) {
        (Looks::Along(_), Some(axes)) => Looks::Turned(axes),
        (looks, _) => looks,
    }
}

/// Whether this layer, or one below it that covers, has a path with a moment.
fn leads(motion: &Motion, layer: &Layer) -> bool {
    let end = motion.layers().iter().position(|one| one.id == layer.id);
    let below = motion.layers().iter().take(end.map_or(0, |end| end + 1));
    let mut below = below.filter(|one| one.on && one.mask.is_empty() && one.from == "hand");
    below.any(|one| {
        let counts = one.id == layer.id || !adds(one);
        let points = points_of(one);
        counts && tells(one, "position") && points.iter().any(|point| point.t.is_some())
    })
}

/// The order of the three angles of something: that of its direction, or of its keys, or the
/// usual one.
#[must_use]
pub fn order_of(is: &Turn, motion: Option<&Motion>) -> AxisOrder {
    if let Turn::Angles(_, order) = is {
        return *order;
    }
    let layers = motion.map_or(&[][..], Motion::layers);
    let axes = layers.iter().find_map(Layer::turning);
    axes.map_or(AxisOrder::default(), |axes| axes.order)
}

/// Why what the keys of a layer say about an angle is not what is seen at `time`, or not only
/// that. `None` when it is.
#[must_use]
pub fn angle_hidden(
    project: &Project,
    id: PlacementId,
    layer: &Layer,
    time: Time,
) -> Option<String> {
    let motion = project.motions.get(&(project.placements.get(&id)?.0, id))?;
    let all = layers_now(project, id, time);
    let at = all.iter().position(|now| now.layer.id == layer.id)?;
    let covers = |now: &LayerNow| now.counts && asks(now.layer) != Looks::Still;
    let hidden = match looks(motion, layer) {
        _ if !all[at].counts => all[at].why.as_deref(),
        Looks::At(_) => Some("it looks at something"),
        Looks::Along(_) => Some("it looks where its path goes"),
        Looks::Still => all[at].why.as_deref(),
        Looks::Turned(_) if all[at + 1..].iter().any(covers) => Some("a layer above turns it"),
        Looks::Turned(_) if adds(layer) => Some("it adds to how it is turned below"),
        Looks::Turned(_) if all[at].weight != Some(1.0) => Some("its layer counts only in part"),
        Looks::Turned(_) => None,
    };
    hidden.map(String::from)
}

/// The layers of a take that look where a path goes and lean like the placement on it, and which
/// they are. What lies on one that looks at something leans like that instead.
pub fn that_lean(layers: &[Layer]) -> impl Iterator<Item = (usize, &Along)> {
    let aims = |layer: &Layer| {
        let counts = layer.on && layer.from == "hand" && layer.weight.fixed() != Some(&0.0);
        counts && matches!(asks(layer), Looks::At(_))
    };
    let below = layers.iter().take_while(move |layer| !aims(layer));
    below.enumerate().filter_map(|(at, layer)| {
        let along = layer.facing.as_ref()?.along.as_ref()?;
        (!adds(layer)).then_some((at, along))
    })
}

impl Laid<'_> {
    /// Whether nothing is left of what is below it.
    pub fn is_all(&self) -> bool {
        self.w == 1.0 && !adds(self.layer)
    }

    fn lay(&self, below: f64, is: f64) -> f64 {
        match adds(self.layer) {
            true => below + self.w * is,
            false => below + self.w * (is - below),
        }
    }

    /// From how it is turned below so much of the way to how the layer turns it, around one axis.
    pub fn turn(&self, below: Axes, is: Axes) -> Axes {
        if self.is_all() {
            return is;
        }
        let [Some(b), Some(x)] = [below, is].map(Quat::from_axes) else {
            return below;
        };
        let turned = b * (b.back() * x).times(self.w);
        turned.to_axes().unwrap_or(below)
    }

    /// So much of the angles `more` on top of how it is turned below, and the angles that this
    /// has then. `written` are those that it has below. `within` is how that is turned in which
    /// both are, when the turn is not as seen from there.
    pub fn add_turn(
        &self,
        (below, written): (Axes, Angles),
        (order, more): (AxisOrder, [f64; 3]),
        within: Option<&Axes>,
    ) -> (Axes, Angles) {
        if more == [0.0; 3] {
            return (below, written);
        }
        if self.layer.add_by == "layer" {
            let more = order.part(more, self.w).to_axes();
            return (more.map_or(below, |more| times(&below, &more)), None);
        }
        let read = || {
            let own = within.map_or(below, |within| times(&swapped(within), &below));
            Some(order.read(Quat::from_axes(own)?))
        };
        let from = written.filter(|(is, _)| *is == order).map(|(_, e)| e);
        let Some(from) = from.or_else(read) else {
            return (below, written);
        };
        let e = [0, 1, 2].map(|i| from[i] + self.w * more[i]);
        let Some(own) = order.turn(e).to_axes() else {
            return (below, written);
        };
        let turn = within.map_or(own, |within| times(within, &own));
        (turn, Some((order, e)))
    }
}

/// How much of a layer counts at `time`. It does not depend on the other layers. `None` when
/// that is nothing, because somebody wants it so.
///
/// # Errors
/// Why it cannot be calculated.
fn weight(layer: &Layer, time: Time) -> Result<Option<f64>, String> {
    if !layer.on {
        return Ok(None);
    }
    if !layer.mask.is_empty() {
        return Err("it is about some parts only, which is not calculated yet".into());
    }
    if !["over", "add"].contains(&layer.mode.as_str()) {
        let mode = &layer.mode;
        return Err(format!(
            "it lies on what is below as \"{mode}\", which is not known here"
        ));
    }
    let w = amount_at(&layer.weight, time).filter(|w| w.is_finite());
    let w = w.ok_or("its weight cannot be calculated yet")?;
    Ok(Some(w).filter(|w| *w != 0.0))
}

fn by_hand(motion: &Motion) -> impl Iterator<Item = (usize, &Layer)> + Clone {
    let all = motion.layers().iter().enumerate();
    all.filter(|(_, layer)| layer.from == "hand")
}

/// Whether nothing else that is made by hand moves what this layer moves, and it covers what is
/// below. When what it says goes away, that is written below it, and otherwise left to the others.
#[must_use]
pub fn is_alone(motion: &Motion, layer: &Layer) -> bool {
    let mut others = by_hand(motion).filter(|(_, one)| one.id != layer.id);
    layer.mode == "over" && others.next().is_none()
}

/// The layers that are calculated at some moment, whatever they weigh.
pub fn that_count(motion: &Motion) -> impl Iterator<Item = &Layer> + Clone {
    let all = by_hand(motion).map(|(_, layer)| layer);
    all.filter(|layer| layer.on && layer.mask.is_empty())
}

/// Those that lie on top of all others in one shot alone.
pub(crate) fn on_top<'a>(
    project: &Project,
    motion: &'a Motion,
) -> impl Iterator<Item = (usize, &'a Layer)> + Clone {
    let all = motion.layers().iter().enumerate();
    let all = all.filter(|(_, layer)| layer.is_of_shot());
    all.take(if project.is_for_shot() { usize::MAX } else { 0 })
}

/// Those that count at `time`, from below. `solo` is whether only the ones are seen that say so,
/// when there are any. What cannot be calculated is noted in `say`.
pub(crate) fn stack<'a>(
    motion: &'a Motion,
    time: Time,
    solo: bool,
    say: &mut Vec<String>,
) -> Vec<Laid<'a>> {
    let solo = solo && by_hand(motion).any(|(_, layer)| layer.on && layer.solo);
    let all = by_hand(motion).filter(|(_, layer)| !solo || layer.solo);
    that_weigh(&mut { all }, time, say)
}

pub(crate) fn that_weigh<'a>(
    all: &mut dyn Iterator<Item = (usize, &'a Layer)>,
    time: Time,
    say: &mut Vec<String>,
) -> Vec<Laid<'a>> {
    let all = all.filter_map(|(at, layer)| match weight(layer, time) {
        Ok(w) => Some(Laid { at, layer, w: w? }),
        Err(why) => {
            say.push(format!("its layer \"{}\" does nothing: {why}", layer.name));
            None
        }
    });
    all.collect()
}

/// Where on the path of a layer something looks along it: its measured path, its points, and at
/// which moment. `None` when its way does not count yet, or it leads nowhere.
pub(crate) type On<'a> = Option<(std::rc::Rc<Track>, &'a [kino_document::Point], Time)>;

/// Where the layers have something, in what it goes along with.
#[derive(Default)]
pub(crate) struct Lies<'a> {
    /// `None` when none of them says that.
    pub p: Option<[f64; 3]>,
    /// How fast it is, when one layer alone says where it is.
    pub speed: Option<f64>,
    /// Of every layer that says where it is, by its place among the layers.
    pub on: Vec<Option<On<'a>>>,
    /// What does nothing of what they follow, or not all it says.
    pub say: Vec<String>,
}

/// Which layer says something else than its file: its number, and what.
pub(crate) type Instead<T> = Option<(usize, T)>;

/// Lays one path on the other. `below` is where it is without any.
pub(crate) fn places<'a>(
    kept: &mut Kept,
    project: &Project,
    of: (SceneId, PlacementId),
    stack: &[Laid<'a>],
    now: Now,
    below: &dyn Fn() -> Result<[f64; 3], String>,
    instead: Instead<[f64; 3]>,
) -> Result<Lies<'a>, String> {
    let look = |kept: &mut Kept| lay_all(kept, project, of, stack, now, below, instead);
    if stack.iter().any(|laid| follows(laid.layer)) {
        return kept.until_known(project, look);
    }
    look(kept)
}

fn lay_all<'a>(
    kept: &mut Kept,
    project: &Project,
    of: (SceneId, PlacementId),
    stack: &[Laid<'a>],
    Now { scene, own }: Now,
    below: &dyn Fn() -> Result<[f64; 3], String>,
    instead: Instead<[f64; 3]>,
) -> Result<Lies<'a>, String> {
    let mut all = Lies::default();
    let mut many = 0;
    for laid in stack {
        let points = tells(laid.layer, "position").then(|| points_of(laid.layer));
        let points = points.unwrap_or_default();
        let other = instead.filter(|(at, _)| *at == laid.at).map(|(_, p)| p);
        let mut on = None;
        let mut says = other;
        let position = laid.layer.position.as_ref();
        let position = position.filter(|_| other.is_none() && tells(laid.layer, "position"));
        let mut heard = position.map_or(Vec::new(), |position| heard(position, own));
        if adds(laid.layer) && !heard.is_empty() {
            all.say
                .push("only a layer that covers can follow something".into());
            heard.clear();
        }
        let covered = heard.first().is_some_and(|first| first.w == 1.0);
        if !points.is_empty() && other.is_none() && !covered {
            let track = kept.track(project, of, laid.at, points);
            // A path without any moment does not move anything.
            if let Some((_, path, (s, speed))) = track.walk(points, &project.settings.calc, own) {
                says = Some(path.place(s));
                let alone = !adds(laid.layer) && laid.layer.weight.fixed() == Some(&1.0);
                all.speed = alone.then_some(speed);
                // Before the path begins it is still turned as it stands, if nobody says otherwise.
                let early = position.and_then(|is| is.path.as_ref()?.early.as_ref());
                let goes = track.looked_at(points, &project.settings.calc, early, own);
                on = Some(goes.map(|t| (std::rc::Rc::clone(&track), points, t)));
            }
        }
        let going = laid
            .layer
            .going()
            .filter(|_| position.is_some() && !covered);
        if let Some(axes) = going {
            // What adds begins at nothing, however it stands.
            let has_all = adds(laid.layer) || axes.all().iter().all(|axis| !axis.keys.is_empty());
            let still = if has_all { [0.0; 3] } else { below()? };
            let sorted = !project.breaks(Place::Motion(of.0, of.1), Rule::Times);
            says = Some(places_at(axes, still, own, sorted));
        }
        if !heard.is_empty() {
            (all.speed, on) = (None, None);
            let before = || match (says, all.p) {
                (None, None) => below(),
                (is, under) => Ok(is.or(under).unwrap_or_default()),
            };
            let lies = follow::lies(kept, project, of, &heard, scene, before, &mut all.say);
            let name = &laid.layer.name;
            let no = |why| {
                all.say
                    .push(format!("its layer \"{name}\" goes nowhere: {why}"))
            };
            says = lies.map_err(no).ok();
            let facing = laid.layer.facing.as_ref();
            if facing.is_some_and(|facing| facing.at.is_none() && facing.along.is_some()) {
                let why = "it follows something and has no path then to look along";
                all.say.push(why.into());
            }
        }
        all.on.push(on);
        let Some(is) = says else { continue };
        many += 1;
        all.p = Some(if laid.is_all() {
            is
        } else {
            let below = all.p.map_or_else(below, Ok)?;
            [0, 1, 2].map(|i| laid.lay(below[i], is[i]))
        });
    }
    all.speed = all.speed.filter(|_| many == 1);
    Ok(all)
}

/// The keys of a layer for this field. Of two rows for one field the later counts, and one
/// without keys says nothing.
pub(crate) fn row<'a>(layer: &'a Layer, id: PlacementId, field: &str) -> Option<&'a Channel> {
    let mut all = layer.channels.iter().rev();
    let found = all.find(|one| one.field == field && one.is_about(id) && !one.keys.is_empty());
    found.filter(|_| tells(layer, field))
}

/// What the layers make of a field. `below` is what it is without any. `None` when none of them
/// says anything, or when what is below cannot be calculated.
pub(crate) fn value(
    project: &Project,
    (scene, id): (SceneId, PlacementId),
    stack: &[Laid],
    (field, keyed): (&str, Keyed),
    time: Time,
    below: &dyn Fn() -> Option<Json>,
    instead: Option<(usize, &Json)>,
) -> Option<Json> {
    let sorted = !project.breaks(Place::Motion(scene, id), Rule::Times);
    let mut now = None;
    for laid in stack {
        let is = match instead.filter(|(at, _)| *at == laid.at) {
            Some((_, is)) => Some(is.clone()),
            None => {
                row(laid.layer, id, field).and_then(|row| keys_at(&row.keys, keyed, time, sorted))
            }
        };
        let Some(is) = is else { continue };
        now = if laid.is_all() || keyed == Keyed::Switch && laid.w >= 0.5 {
            Some(is)
        } else if keyed == Keyed::Switch {
            now
        } else {
            let below = now.or_else(below)?;
            Some(lay(
                keyed,
                field == "at.s",
                &below,
                &is,
                adds(laid.layer),
                laid.w,
            )?)
        };
    }
    now
}

/// The layer that covers all that `layer` says about something: `position`, `facing`, `rig`, or a
/// field that keys can change. It is the uppermost that does, among those that count now. `None`
/// when what is said there is seen, at least in part, or would be if it counted. `solo` is as for
/// [`said`](crate::said): what is written does not depend on which ones are seen alone.
#[must_use]
pub fn covered<'a>(
    project: &'a Project,
    id: PlacementId,
    layer: LayerId,
    what: &str,
    own_time: Time,
    solo: bool,
) -> Option<&'a Layer> {
    let (scene, placement) = project.placements.get(&id)?;
    let motion = motion_of(project, (*scene, id)).0?;
    let stack = stack(motion, own_time, solo, &mut Vec::new());
    let at = stack.iter().position(|laid| laid.layer.id == layer)?;
    let of_axis = [("place.", "position"), ("turn.", "facing")];
    let of_axis = of_axis.iter().find(|(begin, _)| what.starts_with(begin));
    let what = of_axis.map_or(what, |(_, whole)| whole);
    let is_switch = || {
        let entity = project.entities.get(&placement.entity);
        let own = entity.map(|entity| Own::of(placement, entity));
        own.and_then(|own| own.keyed(what)) == Some(Keyed::Switch)
    };
    let covers = |laid: &&Laid| match what {
        "position" => laid.is_all() && says_where(laid.layer),
        "facing" => laid.is_all() && asks(laid.layer) != Looks::Still,
        // One camera stands on one rig.
        "rig" => laid.layer.rig.is_some(),
        field if row(laid.layer, id, field).is_some() => {
            laid.is_all() || laid.w >= 0.5 && is_switch()
        }
        _ => false,
    };
    let above = stack[at + 1..].iter().rev().find(covers);
    above.map(|laid| laid.layer)
}

/// Whether a layer that covers says where something is.
fn says_where(layer: &Layer) -> bool {
    let goes = || {
        let mut points = points_of(layer).iter();
        points.any(|point| point.t.is_some()) || layer.going().is_some() || follows(layer)
    };
    tells(layer, "position") && goes()
}

/// The layer that decides in the end which way something looks, whatever is above it adds to that.
/// `None` when nobody says that, and it looks as it was placed.
#[must_use]
pub fn that_faces(project: &Project, id: PlacementId, own_time: Time) -> Option<&Layer> {
    let motion = motion_of(project, (project.placements.get(&id)?.0, id)).0?;
    let stack = stack(motion, own_time, true, &mut Vec::new());
    let mut all = stack.iter().rev().filter(|laid| !adds(laid.layer));
    let found = all.find(|laid| asks(laid.layer) != Looks::Still);
    found.map(|laid| laid.layer)
}

/// How much a layer moves what is seen, and what is seen when it says nothing: whatever that is,
/// it is `none + much * x` for every number `x` of the layer.
fn undo(v: f64, none: f64, all: f64) -> Option<f64> {
    Some((v - none) / (all - none)).filter(|x| x.is_finite())
}

/// The layers that count whatever is only looked at, and the place of one of them among these.
fn with<'a>(motion: &'a Motion, into: LayerId, time: Time) -> Option<(Vec<Laid<'a>>, usize)> {
    let stack = stack(motion, time, false, &mut Vec::new());
    let n = stack.iter().position(|laid| laid.layer.id == into)?;
    Some((stack, n))
}

/// What a layer has to say so that something is at `p` in what it goes along with. `None` when that
/// is up to others.
#[must_use]
pub fn place_for(
    project: &Project,
    id: PlacementId,
    into: LayerId,
    now: Now,
    p: [f64; 3],
) -> Option<[f64; 3]> {
    let (scene, is) = project.placements.get(&id)?;
    let of = (*scene, id);
    let (stack, n) = with(project.motions.get(&of)?, into, now.own)?;
    if !tells(stack[n].layer, "position") {
        return None;
    }
    let below = || is.at.p.fixed().copied().ok_or_else(String::new);
    back(p, |x| {
        let instead = Some((stack[n].at, x));
        let kept = &mut Kept::default();
        places(kept, project, of, &stack, now, &below, instead)
            .ok()?
            .p
    })
}

/// Which place is `seen` at `p`. `None` when every place is seen at the same one.
pub(crate) fn back(p: [f64; 3], seen: impl Fn([f64; 3]) -> Option<[f64; 3]>) -> Option<[f64; 3]> {
    let (none, all) = (seen([0.0; 3])?, seen([1.0; 3])?);
    if (none, all) == ([0.0; 3], [1.0; 3]) {
        return Some(p);
    }
    let x = [0, 1, 2].map(|i| undo(p[i], none[i], all[i]));
    Some([x[0]?, x[1]?, x[2]?])
}

/// The same for the value of a field: what the keys of a layer have to be then.
#[must_use]
pub fn value_for(
    project: &Project,
    id: PlacementId,
    into: LayerId,
    field: &str,
    own_time: Time,
    v: &Json,
) -> Option<Json> {
    let (scene, placement) = project.placements.get(&id)?;
    let own = Own::of(placement, project.entities.get(&placement.entity)?);
    let keyed = own.keyed(field)?;
    let of = (*scene, id);
    let (stack, n) = with(project.motions.get(&of)?, into, own_time)?;
    if !tells(stack[n].layer, field) {
        return None;
    }
    // Nothing that it says is seen. So nobody can mean what is seen.
    if covered(project, id, into, field, own_time, false).is_some() {
        return Some(v.clone());
    }
    let above = stack[n + 1..].iter();
    let is_last = above
        .filter(|laid| row(laid.layer, id, field).is_some())
        .count()
        == 0;
    if keyed == Keyed::Switch || is_last && stack[n].is_all() {
        return Some(v.clone());
    }
    let below = || written_at(&own, field, keyed, own_time);
    let seen = |x: &Json| {
        let instead = Some((stack[n].at, x));
        value(
            project,
            of,
            &stack,
            (field, keyed),
            own_time,
            &below,
            instead,
        )
    };
    solved(keyed, v, &seen, undo)
}

/// Where `motion` has something in what it goes along with, whatever is only looked at. `below` is
/// where that stands without it. `None` when it does not say that.
#[must_use]
pub fn laid_at(
    project: &Project,
    id: PlacementId,
    motion: &Motion,
    below: Option<[f64; 3]>,
    now: Now,
) -> Option<[f64; 3]> {
    let of = (project.placements.get(&id)?.0, id);
    let stack = stack(motion, now.own, false, &mut Vec::new());
    let below = || below.ok_or_else(String::new);
    let kept = &mut Kept::default();
    places(kept, project, of, &stack, now, &below, None).ok()?.p
}

/// What there is to know of a layer at a moment.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct LayerNow<'a> {
    pub layer: &'a Layer,
    /// How much of it counts by itself, when that can be calculated.
    pub weight: Option<f64>,
    /// What it says something about: `position`, `facing`, `rig` and the fields that have keys.
    pub has: Vec<&'a str>,
    /// Whether it is in the picture.
    pub counts: bool,
    /// Why it is not, or not all of it.
    pub why: Option<String>,
}

/// All layers of the take of a placement that counts, from below, at a moment of its own time.
#[must_use]
pub fn layers_now(project: &Project, id: PlacementId, own_time: Time) -> Vec<LayerNow<'_>> {
    let Some((scene, _)) = project.placements.get(&id) else {
        return Vec::new();
    };
    let held = motion_of(project, (*scene, id)).1;
    let Some(motion) = project.motions.get(&(*scene, id)) else {
        return Vec::new();
    };
    let solo = by_hand(motion).any(|(_, layer)| layer.on && layer.solo);
    let all = motion.layers().iter();
    all.map(|layer| now(layer, id, own_time, solo, held.as_deref()))
        .collect()
}

fn now<'a>(
    layer: &'a Layer,
    id: PlacementId,
    time: Time,
    solo: bool,
    held: Option<&str>,
) -> LayerNow<'a> {
    let mut has = Vec::new();
    let mut why = None;
    let mut part = |field: &'a str, not: Option<&str>| {
        has.push(field);
        let other = (!tells(layer, field)).then(|| format!("{field} is not one of its fields"));
        let not = not.map(|not| format!("{field} does nothing: {not}"));
        why = why.take().or(other).or(not);
    };
    let points = points_of(layer);
    if !points.is_empty() {
        let none = points.iter().all(|point| point.t.is_none());
        let none = none && !follows(layer);
        let none = none && layer.going().is_none();
        part("position", none.then_some("no point has a moment"));
    } else if layer.going().is_some() {
        part("position", None);
    } else if follows(layer) {
        let not = "only what covers can follow something";
        part("position", adds(layer).then_some(not));
    }
    if Looks::of(layer) != Looks::Still {
        let not = adds(layer).then(|| adds_no_turn(layer)).flatten();
        part("facing", not.as_deref());
    }
    if layer.rig.is_some() {
        part("rig", None);
    }
    for one in layer.channels.iter().filter(|one| !one.keys.is_empty()) {
        let not = "it is about a part of it, which is not calculated yet";
        part(&one.field, (!one.is_about(id)).then_some(not));
    }
    // Its angles add, and the rest does not.
    let of_facing = layer.facing.as_ref();
    let looks = of_facing.is_some_and(|facing| facing.at.is_some() || facing.along.is_some());
    let why = why.or((adds(layer) && looks).then(|| NOT_WHERE.into()));
    let w = weight(layer, time);
    let not = match &w {
        _ if layer.from != "hand" => Some("it is not made by hand, which is not calculated yet"),
        _ if held.is_some() => held,
        Err(why) => Some(why.as_str()),
        Ok(None) if !layer.on => Some("it is off"),
        Ok(_) if solo && !layer.solo => Some("only others are seen"),
        Ok(None) => Some("it has no weight now"),
        Ok(Some(_)) => None,
    };
    let counts = not.is_none();
    LayerNow {
        layer,
        weight: amount_at(&layer.weight, time),
        has,
        counts,
        why: not.map(String::from).or(why),
    }
}

/// What a field says without any layer, with the keys that an older file can have there.
pub(crate) fn plain(is: Json, keyed: Keyed, time: Time) -> Json {
    let changes = ["keys", "f", "from"];
    if changes.iter().all(|name| is.get(name).is_none()) {
        return is;
    }
    let keys = is.to::<Keys<Json>>().ok();
    let is = keys.and_then(|is| keys_at(&is.keys, keyed, time, false));
    is.unwrap_or_else(|| Is::Nothing.into())
}
