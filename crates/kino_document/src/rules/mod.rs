//! What has to be true in every project, one rule in each file. A project that breaks one can
//! still be opened. Only what cannot be calculated because of that stops.

mod anchor;
mod asset;
mod cycle;
mod first;
mod locked_cut;
mod locked_layer;
mod locked_track;
mod numbers;
mod numbers_once;
mod pinned;
pub mod range;
mod released;
mod shot;
mod slots;
mod sun;
#[cfg(test)]
mod tests;
mod there;
mod times;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

pub use asset::look as wrong_asset;
use kino_math::Time;

use crate::change::{Place, Step};
use crate::field::Field;
use crate::files::{Files, Project};
use crate::has::owner;
use crate::id::{EntityId, FilmId, LocationId, PlacementId, SceneId};
use crate::json::{Is, Json, read};
use crate::records::{Entity, Layer, Motion, Placement};
use crate::scene_records::{Home, Rig, RigPart, Row};

/// No length goes further than this, in metres: as far as light comes in a year, and with room for
/// everything around a sun. Beyond the thousandfold of it a graphics card cannot square it.
pub const FAR: f64 = 1e16;

/// Whether a length is beyond that.
pub(crate) fn is_beyond(x: f64) -> bool {
    x.is_nan() || x.abs() > FAR
}

/// Whether any number in it is.
pub(crate) fn has_beyond(json: &Json) -> bool {
    match &json.is {
        Is::Number(text) => text.parse().is_ok_and(is_beyond),
        Is::List(all) => all.iter().any(has_beyond),
        Is::Object(all) => all.iter().any(|(_, one)| has_beyond(one)),
        _ => false,
    }
}

/// A rule, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum Rule {
    /// A file, or a line of one, cannot be read.
    Read,
    There,
    Cycle,
    Pinned,
    Times,
    First,
    Numbers,
    Sun,
    Shot,
    Asset,
    LockedCut,
    NumbersOnce,
    Anchor,
    Released,
    Slots,
    Range,
    LockedLayer,
    LockedTrack,
}

impl Rule {
    /// `V-01` to `V-17`, or `read`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        const ALL: [&str; 18] = [
            "read", "V-01", "V-02", "V-03", "V-04", "V-05", "V-06", "V-07", "V-08", "V-09", "V-10",
            "V-11", "V-12", "V-13", "V-14", "V-15", "V-16", "V-17",
        ];
        ALL[self as usize]
    }
}

/// Where a rule is broken.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    /// Which one.
    pub rule: Rule,
    /// The record in which it is written.
    pub at: Place,
    /// The way to the field.
    pub path: Vec<Step>,
    /// Who and how, for people.
    pub say: String,
    /// What to do about it.
    pub fix: String,
    /// Who else it is about: for a cycle those on the way around, in turn, and for a number one
    /// that has it too.
    pub with: Vec<Place>,
    /// For a cycle everything that is tangled up in it.
    pub knot: Vec<Place>,
    /// Whether the record, or the whole knot, is not calculated because of this.
    pub stops: bool,
    /// One of [`range::LIMITS`] for `V-15`, and nothing for all others.
    pub name: &'static str,
    /// The numbers that are wrong, also only for `V-15`.
    pub bad: Vec<String>,
}

/// What cannot be read. It is written back as it came.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Held {
    pub file: String,
    /// The line when the project was opened. It is no part of what is compared.
    pub line: u32,
    /// Whether it is all of the file, and not a line of it.
    pub whole: bool,
    /// Whether another record has its id.
    pub twin: bool,
    pub id: Option<String>,
    pub bytes: Vec<u8>,
    pub say: String,
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        let is = |held: &Self| (held.whole, held.twin, held.file.clone(), held.say.clone());
        is(self) == is(other) && (&self.id, &self.bytes) == (&other.id, &other.bytes)
    }
}

/// A record, and how it was before.
pub type Was = (Place, Option<Json>);

impl Broken {
    /// Something that is wrong and stops nothing.
    pub fn new(
        rule: Rule,
        at: Place,
        path: Vec<Step>,
        say: String,
        fix: impl Into<String>,
    ) -> Self {
        let (with, knot, stops, fix) = (Vec::new(), Vec::new(), false, fix.into());
        Self {
            rule,
            at,
            path,
            say,
            fix,
            with,
            knot,
            stops,
            name: "",
            bad: Vec::new(),
        }
    }

    fn stops(self, stops: bool) -> Self {
        Self { stops, ..self }
    }

    /// Whether it is about others that need each other, and not only about its own record.
    #[must_use]
    pub fn goes_around(&self) -> bool {
        matches!(self.rule, Rule::Cycle | Rule::Anchor) && !self.with.is_empty()
    }
}

/// The line of each of these, in the files that the project was opened from.
#[must_use]
pub fn lines_of(broken: &[Broken], files: &Files) -> Vec<u32> {
    let mut last = (String::new(), BTreeMap::new());
    let mut line = |one: &Broken| {
        let path = one.at.file();
        if last.0 != path {
            last = (path.clone(), records_of(&path, files.get(&path)));
        }
        let key = if path.ends_with("l") {
            one.at.id()
        } else {
            String::new()
        };
        let Some(mut json) = last.1.get(&key) else {
            return 1;
        };
        let first = json.line;
        for step in &one.path {
            let inside = match (step, &json.is) {
                (Step::At(at), Is::List(all)) => all.get(*at),
                (Step::At(_), _) => None,
                (step, _) => json.get(step.name()),
            };
            let Some(inside) = inside else { return first };
            json = inside;
        }
        json.line
    };
    broken.iter().map(&mut line).collect()
}

/// Everything that is broken in a project, by the record and then by the rule.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Breaks {
    all: Vec<Broken>,
    /// In which of them a record is tangled up, so that a project with very many can be drawn.
    knots: Index,
}

/// Which of many a record is in, found without going through all of them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Index(Vec<(Place, usize)>);

impl Index {
    fn of<'a>(all: impl Iterator<Item = impl IntoIterator<Item = &'a Place>>) -> Self {
        let each = all.enumerate();
        let mut each: Vec<_> = each
            .flat_map(|(i, one)| one.into_iter().map(move |at| (*at, i)))
            .collect();
        kino_math::sort_by(&mut each, Ord::cmp);
        Self(each)
    }

    fn get(&self, at: Place) -> impl Iterator<Item = usize> {
        let from = self.0.partition_point(|(is, _)| *is < at);
        let own = self.0[from..].iter().take_while(move |(is, _)| *is == at);
        own.map(|(_, i)| *i)
    }
}

impl Breaks {
    pub(crate) fn of(mut all: Vec<Broken>) -> Self {
        kino_math::sort_by(&mut all, |a, b| {
            let more = |one: &Broken| (one.path.clone(), one.say.clone());
            let first = (a.at, a.rule).cmp(&(b.at, b.rule));
            first.then_with(|| more(a).cmp(&more(b)))
        });
        let knots = Index::of(all.iter().map(|one| &one.knot));
        Self { all, knots }
    }

    /// Those in which a record is tangled up.
    pub fn knots(&self, at: Place) -> impl Iterator<Item = &Broken> {
        self.knots.get(at).map(|i| &self.all[i])
    }
}

impl Deref for Breaks {
    type Target = [Broken];
    fn deref(&self) -> &[Broken] {
        &self.all
    }
}

/// The rules that only need one record and what it points at. Without `parts` nothing is looked
/// for in what the parts of an entity go along with, because there can be very many.
fn alone(project: &Project, at: Place, parts: bool, out: &mut Vec<Broken>) {
    there::look(project, at, parts, out);
    cycle::inside(project, at, parts, out);
    times::look(project, at, out);
    first::look(project, at, out);
    numbers::look(project, at, out);
    sun::look(project, at, out);
    shot::look(project, at, out);
    released::look(project, at, out);
    slots::look(project, at, out);
    range::look(project, at, out);
}

impl Project {
    /// Looks at everything, and keeps what is broken for [`Project::broken`].
    pub fn check(&mut self) {
        let mut out = Vec::new();
        for at in [Place::Project].into_iter().chain(self.pointing()) {
            alone(self, at, true, &mut out);
        }
        for id in self.locations.keys() {
            alone(self, Place::Location(*id), true, &mut out);
        }
        for id in self.data.keys() {
            alone(self, Place::Data(*id), true, &mut out);
        }
        numbers_once::look(self, None, &mut out);
        numbers_once::stories(self, &mut out);
        cycle::look(self, None, &mut out);
        anchor::look(self, None, &mut out);
        self.set_broken(Breaks::of(out));
    }

    /// Why a layer of what moves something cannot be calculated as it is.
    pub(crate) fn wrong_in_layer(&self, at: Place, take: usize, n: usize) -> Option<String> {
        let mut all = Vec::new();
        alone(self, at, false, &mut all);
        let own = way(&[], "takes.#.layers.#", &[take, n]);
        let mut all = all.into_iter().filter(|one| one.path.starts_with(&own));
        let wrong = all.find(|one| one.stops || one.rule == Rule::Times);
        wrong.map(|one| one.say)
    }

    /// What the rules need to know later of a record that is about to change. The long ones are
    /// not written for that: of data only that it is there, of how something moves the locked
    /// layers too, and of an entity or a location its releases.
    #[must_use]
    pub fn was(&self, at: &Place) -> Option<Json> {
        let releases = match at {
            Place::Motion(..) | Place::WithinMotion(..) => {
                return motion(self, *at).map(locked_layer::kept);
            }
            Place::Code(..) | Place::Data(_) => {
                return self.has(*at).then(|| Is::Object(Vec::new()).into());
            }
            Place::Entity(id) => {
                let entity = self.entities.get(id)?;
                let scenes = entity.scenes().map(|(_, id)| id).collect::<Vec<_>>();
                let releases = ("releases".into(), entity.releases.write());
                let scenes = ("scenes".into(), scenes.write());
                return Some(Is::Object(vec![releases, scenes]).into());
            }
            Place::Location(id) => &self.locations.get(id)?.releases,
            _ => return self.record(at),
        };
        Some(Is::Object(vec![("releases".into(), releases.write())]).into())
    }

    /// The same after some records have changed, by looking only at what that can touch. Of the
    /// entities `in_parts` every change [is in a part](Change::is_in_a_part). Gives back what
    /// must not have changed.
    pub fn check_changed(&mut self, changed: &[Was], in_parts: &BTreeSet<Place>) -> Vec<Broken> {
        if changed.iter().any(|was| self.holds_others(was)) {
            // What points at something that is in others can be far away from those.
            self.check();
            return self.never(changed);
        }
        let mut near = near(self, changed);
        // Whoever has the file that they are in misses it, or does not any more.
        near.extend(changed.iter().filter_map(|(at, _)| Some(owner(*at)?.0)));
        let mut fine = in_parts.clone();
        fine.retain(|at| self.broken.iter().all(|one| one.at != *at));
        let mut all = self.broken.all.clone();
        all.retain(|one| {
            one.rule == Rule::NumbersOnce || one.goes_around() || !near.contains(&one.at)
        });
        for at in &near {
            alone(self, *at, !fine.contains(at), &mut all);
        }
        numbers_once::again(self, changed, &mut all);
        cycle::look(self, Some((changed, &near)), &mut all);
        anchor::look(self, Some((changed, &near)), &mut all);
        self.set_broken(Breaks::of(all));
        self.never(changed)
    }

    /// Whether it is different now what there is in a scene because of what is in others.
    fn holds_others(&self, (at, was): &Was) -> bool {
        match at {
            Place::Entity(id) => {
                let was = was.as_ref().and_then(|was| was.get("scenes")?.is.list());
                let was = was.into_iter().flatten().filter_map(|one| one.is.text());
                let is = self.entities.get(id).into_iter().flat_map(Entity::scenes);
                let is: Vec<_> = is.map(|(_, id)| id.to_string()).collect();
                !was.eq(is.iter().map(String::as_str))
            }
            Place::Placement(_, id) => {
                let was = was.as_ref().and_then(|was| was.get("entity")?.is.text());
                let was = was.and_then(EntityId::parse);
                let is = self.placements.get(id).map(|(_, is)| is.entity);
                was != is && [was, is].into_iter().flatten().any(|id| self.is_group(id))
            }
            _ => false,
        }
    }

    /// What must not have changed.
    fn never(&self, changed: &[Was]) -> Vec<Broken> {
        let mut never = Vec::new();
        pinned::look(self, changed, &mut never);
        locked_cut::look(self, changed, &mut never);
        locked_layer::look(self, changed, &mut never);
        locked_track::look(self, changed, &mut never);
        numbers_once::given_back(self, changed, &mut never);
        released::changed(self, changed, &mut never);
        never
    }

    /// Whether this record breaks this rule.
    #[must_use]
    pub fn breaks(&self, at: Place, rule: Rule) -> bool {
        let found = self
            .broken
            .binary_search_by_key(&(at, rule), |one| (one.at, one.rule));
        found.is_ok()
    }

    /// Why this is not calculated, if it is not.
    #[must_use]
    pub fn stops(&self, at: Place) -> Option<&Broken> {
        let from = self.broken.partition_point(|one| one.at < at);
        let mut own = self.broken[from..].iter().take_while(|one| one.at == at);
        // Where a cycle is written is not always what goes around.
        let own = own.find(|one| one.stops && one.knot.is_empty());
        own.or_else(|| self.broken.knots(at).find(|one| one.stops))
    }

    /// What people call it.
    fn name(&self, at: Place) -> String {
        let of = |is: &Placement| {
            let name = self.entities.get(&is.entity).map(|is| is.name.clone());
            is.label.clone().or(name)
        };
        let name = match at {
            _ if let Some(is) = placed(self, at) => of(is),
            Place::Shot(_, id) => self.shots.get(&id).map(|(_, shot)| shot.number.clone()),
            _ => {
                let json = self.record(&at);
                json.and_then(|json| Some(json.get("name")?.is.text()?.to_string()))
            }
        };
        let name = name.filter(|name| !name.is_empty());
        name.map_or_else(|| at.id(), |name| format!("\"{name}\""))
    }

    /// That and its id.
    #[must_use]
    pub fn call(&self, at: Place) -> String {
        let (name, id) = (self.name(at), at.id());
        if name == id {
            at.what()
        } else {
            format!("{name} ({id})")
        }
    }
}

/// Every record of a file, by its id when there can be more than one.
fn records_of(path: &str, bytes: Option<&Vec<u8>>) -> BTreeMap<String, Json> {
    let text = String::from_utf8_lossy(bytes.map_or(&[][..], Vec::as_slice));
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if !path.ends_with('l') {
        let json = read(text, 1).ok();
        return kino_math::map(json.map(|json| (String::new(), json)));
    }
    let mut all = BTreeMap::new();
    for (line, number) in text.split('\n').zip(1..) {
        if let Ok(json) = read(line, number)
            && let Some(id) = json.get("id").and_then(|id| id.is.text())
            && !all.contains_key(id)
        {
            all.insert(id.to_string(), json);
        }
    }
    all
}

/// Whether something is broken because it points at one of these, which were not there before.
/// Without such a one nothing points at them, and nobody has to go through everything to know it.
fn is_awaited(project: &Project, new: &BTreeSet<Place>) -> bool {
    let mut is = false;
    for one in project.broken.iter().filter(|one| one.rule == Rule::There) {
        project.links(one.at, &mut |_, _, to| is |= new.contains(&to));
    }
    is
}

/// The records that changed, and those that point at one that came, went away or became
/// something else.
fn near(project: &Project, changed: &[Was]) -> BTreeSet<Place> {
    let mut near: BTreeSet<Place> = BTreeSet::new();
    let mut entities: BTreeSet<EntityId> = BTreeSet::new();
    let mut locations: BTreeSet<LocationId> = BTreeSet::new();
    let mut scenes: BTreeSet<SceneId> = BTreeSet::new();
    let mut films: BTreeSet<FilmId> = BTreeSet::new();
    // A shot only needs that its film is there.
    let mut came: BTreeSet<FilmId> = BTreeSet::new();
    let mut placed: BTreeSet<PlacementId> = BTreeSet::new();
    // These may only have another name.
    let mut named: BTreeSet<PlacementId> = BTreeSet::new();
    let mut story = false;
    // Nobody has to say that the shot of a pin waits for one of these.
    let mut pins = false;
    let is_new = |(at, before): &&Was| before.is_none() && project.has(*at);
    let new = kino_math::set(changed.iter().filter(is_new).map(|(at, _)| *at));
    let awaited = !new.is_empty() && is_awaited(project, &new);
    for (at, before) in changed {
        // Also when it is gone, because its motion may still be there.
        near.insert(*at);
        let stays = before.is_some() && project.has(*at);
        let is_alone = !awaited && new.contains(at);
        match *at {
            Place::Entity(_) | Place::Location(_) if is_alone => pins = true,
            Place::Placement(_, id) if is_alone => {
                pins = true;
                named.insert(id);
            }
            _ if is_alone => {}
            Place::Entity(id) => _ = entities.insert(id),
            Place::Location(id) => _ = locations.insert(id),
            Place::Film(id) => {
                films.insert(id);
                if !stays {
                    came.insert(id);
                }
            }
            Place::Scene(id) if !stays => _ = scenes.insert(id),
            Place::Placement(_, id) | Place::Within(_, id) => {
                named.insert(id);
                let is = project
                    .placements
                    .get(&id)
                    .map(|(_, is)| is.entity.to_string());
                let was = before.as_ref().and_then(|was| was.get("entity"));
                if !stays || was.and_then(|was| was.is.text()) != is.as_deref() {
                    placed.insert(id);
                }
            }
            Place::Row(Home::Project, _) if !stays => story = true,
            _ => {}
        }
    }
    let some = |all: &BTreeSet<EntityId>, id| !all.is_empty() && all.contains(&id);
    let along = placed.clone();
    if !(entities.is_empty() && scenes.is_empty() && along.is_empty()) {
        let parent = |is: &Placement| {
            let parent = is.parent.as_ref().filter(|_| !along.is_empty());
            parent.is_some_and(|parent| along.contains(&parent.placement))
        };
        for (id, (scene, is)) in &project.placements {
            let entity = some(&entities, is.entity);
            if entity {
                placed.insert(*id);
            }
            if entity || parent(is) || (!scenes.is_empty() && scenes.contains(scene)) {
                near.insert(Place::Placement(*scene, *id));
            }
        }
        for (id, (group, is)) in &project.within {
            if some(&entities, is.entity) || some(&entities, *group) || parent(is) {
                near.insert(Place::Within(*group, *id));
            }
        }
    }
    let any = |a: bool, b: bool, c: bool| !(a && b && c);
    if pins
        || any(placed.is_empty(), scenes.is_empty(), came.is_empty())
        || any(entities.is_empty(), locations.is_empty(), true)
    {
        for (id, (film, shot)) in &project.shots {
            let content = &shot.content;
            let pinned = !shot.pins.is_empty()
                && (pins || any(entities.is_empty(), locations.is_empty(), placed.is_empty()));
            let points = shot.camera.is_some_and(|id| placed.contains(&id))
                || shot.scene.is_some_and(|id| scenes.contains(&id))
                || content.entity.is_some_and(|id| entities.contains(&id))
                || content.film.is_some_and(|id| came.contains(&id));
            if points || pinned || came.contains(film) {
                near.insert(Place::Shot(*film, *id));
            }
        }
    }
    for (id, scene) in &project.scenes {
        let known = |sun| placed.contains(&sun) || named.contains(&sun);
        let sun = scene.sky.sun.is_some_and(known);
        if sun || locations.contains(&scene.location) {
            near.insert(Place::Scene(*id));
        }
    }
    if story || any(entities.is_empty(), scenes.is_empty(), films.is_empty()) {
        for (id, (home, row)) in &project.rows {
            let points = match (home, row) {
                (Home::Scene(id), _) => scenes.contains(id),
                (Home::Film(id), _) => films.contains(id),
                (Home::Project, Row::Continuity(is)) => story || entities.contains(&is.entity),
                _ => false,
            };
            if points {
                near.insert(Place::Row(*home, *id));
            }
        }
    }
    if !entities.is_empty() {
        for (id, entity) in &project.entities {
            let mut wearing = entity.wearing.iter();
            if wearing.any(|one| entities.contains(&one.entity)) {
                near.insert(Place::Entity(*id));
            }
        }
    }
    for (id, film) in &project.films {
        if film
            .based_on
            .as_ref()
            .is_some_and(|is| films.contains(&is.film))
        {
            near.insert(Place::Film(*id));
        }
    }
    let motions: Vec<Place> = near.iter().map(|at| moves(*at)).collect();
    near.extend(motions.into_iter().filter(|at| project.has(*at)));
    near
}

/// The placement that this is about, in a scene or in a group, also when it is about its motion.
fn placed(project: &Project, at: Place) -> Option<&Placement> {
    match at {
        Place::Placement(_, id) | Place::Motion(_, id) => Some(&project.placements.get(&id)?.1),
        Place::Within(_, id) | Place::WithinMotion(_, id) => Some(&project.within.get(&id)?.1),
        _ => None,
    }
}

fn motion(project: &Project, at: Place) -> Option<&Motion> {
    match at {
        Place::Motion(scene, id) => project.motions.get(&(scene, id)),
        Place::WithinMotion(group, id) => project.within_motions.get(&(group, id)),
        _ => None,
    }
}

/// Where it is written how a placement moves.
fn moves(at: Place) -> Place {
    match at {
        Place::Placement(scene, id) => Place::Motion(scene, id),
        Place::Within(group, id) => Place::WithinMotion(group, id),
        _ => at,
    }
}

/// The other way around: what it is that moves.
fn stands(at: Place) -> Place {
    match at {
        Place::Motion(scene, id) => Place::Placement(scene, id),
        Place::WithinMotion(group, id) => Place::Within(group, id),
        _ => at,
    }
}

/// Every layer of every take, with the number of the take and the way to the layer.
fn layers(motion: &Motion) -> impl Iterator<Item = (usize, Vec<Step>, &Layer)> {
    motion.takes.iter().enumerate().flat_map(|(take, is)| {
        let way = move |i| way(&[], "takes.#.layers.#", &[take, i]);
        let layers = is.layers.iter().enumerate();
        layers.map(move |(i, layer)| (take, way(i), layer))
    })
}

/// Every part of what a camera stands on, with the name of its level and its number there.
fn rigged(layer: &Layer) -> impl Iterator<Item = (&'static str, usize, &RigPart)> {
    let levels = layer.rig.iter().flat_map(Rig::levels);
    levels.flat_map(|(level, all)| all.iter().enumerate().map(move |(n, one)| (level, n, one)))
}

/// A way that goes on from `to`: every `#` in `names` is the next number of `at`.
fn way(to: &[Step], names: &'static str, at: &[usize]) -> Vec<Step> {
    let mut at = at.iter();
    let steps = names.split('.').map(|name| match name {
        "#" => Step::At(at.next().copied().unwrap_or_default()),
        _ => field(name),
    });
    to.iter().cloned().chain(steps).collect()
}

/// `1.200s`
fn seconds(time: Time) -> String {
    let all = time.flicks() / MOMENT;
    let sign = if all < 0 { "-" } else { "" };
    format!("{sign}{}.{:03}s", all.abs() / 1000, all.abs() % 1000)
}

/// A millisecond, in flicks. Moments on a path are at least so far apart.
const MOMENT: i64 = 705_600;

pub(crate) fn field(name: &'static str) -> Step {
    Step::Field(name)
}

/// The value of a field before, when it was written.
fn was<'a>(before: Option<&'a Json>, name: &str) -> Option<&'a Json> {
    before?.get(name)
}
