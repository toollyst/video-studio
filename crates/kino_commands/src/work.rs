use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;

use kino_document::{
    Breaks, Broken, Change, Entity, EntityId, Field, Film, FilmId, Json, Motion, Order, Place,
    Placement, PlacementId, Project, Rule, Scene, SceneId, Shot, ShotId, Step, Was,
};

use crate::envelope::{Code, Refusal};

pub type Done<T = ()> = Result<T, Refusal>;

/// Something that a command did not do, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// Whose it is.
    pub placement: PlacementId,
    /// `target`, `value`, `camera`, `focus`, `path`, `parent`, `ground`, `turn`, `keys` or
    /// `marker`.
    pub what: &'static str,
    /// For people.
    pub why: String,
}

/// A project while one command changes it.
pub struct Work<'a> {
    pub project: &'a mut Project,
    /// The shot that was on screen.
    pub seen: Option<ShotId>,
    /// What its layers became that were made into others, one after another.
    pub baked: Vec<Json>,
    back: Vec<Change>,
    /// The same work once more, from the first change to the last.
    forth: Vec<Change>,
    /// The records it changed, each as it was before: of what moves something and of entities
    /// only what the rules look at.
    changed: Vec<Was>,
    /// All of those that say what a camera does, when somebody wants to know.
    pub cameras: Option<Vec<Was>>,
    /// Those of them in which only values of parts are different.
    in_parts: BTreeSet<Place>,
    /// What was broken before.
    broken: Breaks,
    left: Vec<Left>,
    /// The shots that begin with it, and are no part or copy of another one.
    pub fresh: Vec<ShotId>,
}

/// What became of the work of one command.
pub struct Worked {
    /// What takes it back, to be made from the last change to the first.
    pub back: Vec<Change>,
    pub forth: Vec<Change>,
    /// The records it changed.
    pub touched: Vec<Place>,
    /// What it left as it was.
    pub left: Vec<Left>,
    /// See [`Work::baked`].
    pub baked: Vec<Json>,
}

impl<'a> Work<'a> {
    pub fn new(project: &'a mut Project, seen: Option<ShotId>) -> Self {
        let (back, forth, changed) = (Vec::new(), Vec::new(), Vec::new());
        let broken = project.broken().clone();
        Self {
            project,
            seen,
            baked: Vec::new(),
            back,
            forth,
            changed,
            cameras: None,
            in_parts: BTreeSet::new(),
            broken,
            left: Vec::new(),
            fresh: Vec::new(),
        }
    }

    /// Work that failed, or that broke a rule, is taken back right here.
    pub fn end(mut self, done: Done) -> Done<Worked> {
        let done = done.and_then(|()| crate::commands::marker::settle(&mut self));
        let done = done.and_then(|()| self.say_files());
        if let Err(refusal) = done.and_then(|()| self.check()) {
            self.take_back();
            return Err(refusal);
        }
        Ok(self.worked())
    }

    /// The same for what only leads to where the project was before, which is always fine.
    pub fn end_anyway(mut self, done: Done) -> Done<Worked> {
        if let Err(refusal) = done.and_then(|()| self.say_files()) {
            self.take_back();
            return Err(refusal);
        }
        self.project.check_changed(&self.changed, &self.in_parts);
        Ok(self.worked())
    }

    /// Lets the records say which files belong to them now.
    fn say_files(&mut self) -> Done {
        let changed = self.changed.iter().map(|(at, was)| (*at, was.is_some()));
        let changed: Vec<_> = changed.collect();
        let mut say = self.project.say_files(&changed).into_iter();
        say.try_for_each(|change| self.change(change))
    }

    fn worked(self) -> Worked {
        Worked {
            baked: self.baked,
            back: self.back,
            forth: self.forth,
            touched: self.changed.into_iter().map(|(at, _)| at).collect(),
            left: self.left,
        }
    }

    pub fn take_back(mut self) {
        self.begin_again();
    }

    /// Leaves the project as it was before all of this work.
    pub fn begin_again(&mut self) {
        for change in std::mem::take(&mut self.back).into_iter().rev() {
            // What was there a moment ago always fits.
            let fits = self.project.apply(change);
            debug_assert!(fits.is_ok(), "{fits:?}");
        }
        self.project.set_broken(self.broken.clone());
        (self.forth, self.changed) = (Vec::new(), Vec::new());
        (self.in_parts, self.left) = (BTreeSet::new(), Vec::new());
        self.cameras.iter_mut().for_each(Vec::clear);
        self.baked.clear();
        self.fresh.clear();
    }

    /// The records that are different now, each as it was before.
    pub fn before(&self) -> &[Was] {
        &self.changed
    }

    /// Looks at everything that the work can have broken. What was broken before does not
    /// matter, so that a damaged project can be repaired one step after another.
    pub fn check(&mut self) -> Done {
        if self.changed.is_empty() {
            return Ok(());
        }
        let never = self.project.check_changed(&self.changed, &self.in_parts);
        let never = never.into_iter().next();
        let had = |one: &Broken| self.had(one);
        let new = || new(&self.broken, self.project.broken(), &had).cloned();
        let new = never.or_else(new);
        new.map_or(Ok(()), |one| Err(refused(one)))
    }

    /// Whether what is wrong is a key that was there before, in the same layer. It can have been
    /// right for as much of it as was seen until then.
    fn had(&self, one: &Broken) -> bool {
        let [
            _,
            Step::At(take),
            _,
            Step::At(layer),
            Step::Field("channels"),
            Step::At(row),
            _,
            Step::At(key),
            ..,
        ] = one.path[..]
        else {
            return false;
        };
        let mut before = self.project.clone();
        for change in self.back.iter().rev() {
            if before.apply(change.clone()).is_err() {
                return false;
            }
        }
        let motion = |project: &Project| project.record(&one.at)?.to::<Motion>().ok();
        let Some((now, was)) = motion(self.project).zip(motion(&before)) else {
            return false;
        };
        let layer = &now.takes[take].layers[layer];
        let row = &layer.channels[row];
        let layers = was.takes.iter().flat_map(|take| &take.layers);
        let rows = layers.filter(|is| is.id == layer.id);
        let rows = rows.flat_map(|is| &is.channels);
        let mut keys = rows.filter(|is| is.field == row.field && is.on == row.on);
        keys.any(|is| {
            let (is, key) = (&is.keys, &row.keys[key]);
            is.iter().any(|is| is.t == key.t && is.v == key.v)
        })
    }

    /// Notes what the command leaves as it is, once.
    pub fn left(&mut self, placement: PlacementId, what: &'static str, why: impl Into<String>) {
        let why = why.into();
        let one = Left {
            placement,
            what,
            why,
        };
        if !self.left.contains(&one) {
            self.left.push(one);
        }
    }

    pub fn touched(&self) -> Vec<Place> {
        self.changed.iter().map(|(at, _)| *at).collect()
    }

    /// Whether this command lets a shot that was there before end at another moment of its own
    /// time. When shots came or went, that is not what it was about.
    pub fn ends_elsewhere(&self, film: FilmId, now: &Shot) -> bool {
        let here = |at: &Place| matches!(at, Place::Shot(is, _) if *is == film);
        let there =
            |at: &Place| matches!(at, Place::Shot(_, id) if self.project.shots.contains_key(id));
        let mut shots = self.changed.iter().filter(|(at, _)| here(at));
        if shots.any(|(at, before)| before.is_none() || !there(at)) {
            return false;
        }
        let end = |shot: &Shot| shot.skip.flicks().saturating_add(shot.length.flicks());
        let is = |(at, _): &&Was| *at == Place::Shot(film, now.id);
        let before = self.changed.iter().find(is);
        let before = before.and_then(|(_, before)| before.clone()?.to::<Shot>().ok());
        before.is_some_and(|before| end(&before) != end(now))
    }

    pub fn change(&mut self, change: Change) -> Done {
        let at = change.at();
        let is_first = self.changed.iter().all(|(is, _)| *is != at);
        let before = is_first.then(|| self.project.was(&at));
        if let Some(cameras) = self.cameras.as_mut().filter(|_| is_first)
            && of_a_camera(self.project, at)
        {
            cameras.push((at, self.project.record(&at)));
        }
        let (back, differs) = self.project.change(&change)?;
        if differs {
            if !change.is_in_a_part() {
                self.in_parts.remove(&at);
            } else if is_first {
                self.in_parts.insert(at);
            }
            self.back.push(back);
            self.forth.push(change);
            self.changed.extend(before.map(|before| (at, before)));
        }
        Ok(())
    }

    /// Does what a step needs to be taken back, or done again.
    pub fn go_the_other_way(&mut self, changes: &[Change]) -> Done {
        let mut changes = changes.iter().rev().cloned();
        changes.try_for_each(|change| self.change(change))
    }

    pub fn create(&mut self, at: Place, record: &dyn Field) -> Done {
        let is = record.write();
        self.change(Change::Create { at, is })
    }

    pub fn set(&mut self, at: Place, path: &[Step], to: &dyn Field) -> Done {
        let (path, to) = (path.into(), Some(to.write()));
        self.change(Change::Set { at, path, to })
    }

    pub fn delete(&mut self, at: Place) -> Done {
        self.change(Change::Delete { at })
    }

    /// Takes a value out, which makes it the usual one.
    pub fn clear(&mut self, at: Place, field: &'static str) -> Done {
        self.clear_at(at, vec![Step::Field(field)])
    }

    /// The same for what is further in.
    pub fn clear_at(&mut self, at: Place, path: Vec<Step>) -> Done {
        self.change(Change::Set { at, path, to: None })
    }

    pub fn entity(&self, id: EntityId) -> Done<&Entity> {
        there(self.project.entities.get(&id), "entity", id)
    }
    pub fn scene(&self, id: SceneId) -> Done<&Scene> {
        there(self.project.scenes.get(&id), "scene", id)
    }
    pub fn film(&self, id: FilmId) -> Done<&Film> {
        there(self.project.films.get(&id), "film", id)
    }
    pub fn shot(&self, id: ShotId) -> Done<&(FilmId, Shot)> {
        there(self.project.shots.get(&id), "shot", id)
    }
    pub fn placement(&self, id: PlacementId) -> Done<&(SceneId, Placement)> {
        there(self.project.placements.get(&id), "placement", id)
    }

    /// The camera a shot is taken with has to stand in the scene of the shot.
    pub fn camera(&self, scene: SceneId, id: PlacementId) -> Done {
        let (stands_in, placement) = self.placement(id)?;
        let entity = self.project.entities.get(&placement.entity);
        if *stands_in != scene {
            Err(Refusal::bad(format!("{id} stands in another scene")))
        } else if entity.is_none_or(|entity| entity.camera().is_none()) {
            Err(Refusal::bad(format!("{id} is not a camera")))
        } else {
            Ok(())
        }
    }
}

/// The first that is broken now and was not before. The number of a point or an edit moves when
/// one before it goes, so it only counts how often a record breaks a rule. A knot that got
/// smaller is the old one, whatever is said about it.
fn new<'a>(before: &Breaks, now: &'a Breaks, had: &dyn Fn(&Broken) -> bool) -> Option<&'a Broken> {
    let old = |one: &Broken| {
        let first = one.knot.iter().take(1).flat_map(|at| before.knots(*at));
        let mut same = first.filter(|old| old.rule == one.rule);
        same.any(|old| one.knot.iter().all(|at| old.knot.binary_search(at).is_ok()))
    };
    // Both are in turn, so that going along them once is enough, however many there are.
    let key = |one: &Broken| (one.at, one.rule);
    let mut was = before.iter().filter(|one| !one.goes_around()).peekable();
    let one = now.iter().find(|one| {
        if one.rule == Rule::Range {
            return false;
        }
        if one.goes_around() {
            return !old(one);
        }
        while was.next_if(|was| key(was) < key(one)).is_some() {}
        was.next_if(|was| key(was) == key(one)).is_none()
    });
    let Some(one) = one else {
        return new_number(before, now, had);
    };
    let mut same = now.iter().filter(|other| key(other) == key(one));
    same.find(|one| !before.contains(one)).or(Some(one))
}

/// The same for numbers that nothing can have. There it counts which ones they are, so that one
/// that was wrong can neither become another one nor hide it. `had` knows what was there and
/// nobody looked at.
fn new_number<'a>(
    before: &Breaks,
    now: &'a Breaks,
    had: &dyn Fn(&Broken) -> bool,
) -> Option<&'a Broken> {
    fn numbers(one: &Broken) -> impl Iterator<Item = (Place, &str, &str)> {
        one.bad.iter().map(|bad| (one.at, one.name, &**bad))
    }
    let mut was = BTreeMap::new();
    for one in before.iter().flat_map(numbers) {
        *was.entry(one).or_insert(0_usize) += 1;
    }
    let mut is_old = |one| match was.get_mut(&one) {
        Some(count) if *count > 0 => {
            *count -= 1;
            true
        }
        _ => false,
    };
    now.iter()
        .find(|one| !numbers(one).all(&mut is_old) && !had(one))
}

/// Whether this says where a camera is, how it moves or what it sees.
fn of_a_camera(project: &Project, at: Place) -> bool {
    let entity = match at {
        Place::Entity(id) => Some(id),
        Place::Placement(_, id) | Place::Motion(_, id) => {
            project.placements.get(&id).map(|(_, one)| one.entity)
        }
        _ => None,
    };
    let entity = entity.and_then(|id| project.entities.get(&id));
    entity.is_some_and(|entity| entity.camera().is_some())
}

fn refused(one: Broken) -> Refusal {
    let code = match one.rule {
        // Nothing that a command made can be so.
        Rule::Read | Rule::Asset => Code::BadValue,
        Rule::There => Code::UnknownId,
        Rule::Cycle => Code::Cycle,
        Rule::Pinned => Code::Pinned,
        Rule::Times => Code::TimeOrder,
        Rule::First => Code::NoFirstTime,
        Rule::Numbers => Code::BadNumber,
        Rule::Sun => Code::NotTheSun,
        Rule::Shot => Code::BadShot,
        Rule::LockedCut | Rule::LockedLayer | Rule::LockedTrack => Code::Locked,
        Rule::NumbersOnce => Code::NumberTaken,
        Rule::Anchor => Code::AnchorCycle,
        Rule::Released => Code::Released,
        Rule::Slots => Code::WrongSlot,
        Rule::Range => Code::OutOfRange,
    };
    let at = match one.at {
        Place::Placement(_, id) | Place::Within(_, id) if code == Code::Pinned => Some(id),
        _ => None,
    };
    let refusal = Refusal::new(code, one.say).fix(one.fix);
    Refusal { at, ..refusal }
}

pub fn there<T>(found: Option<T>, what: &str, id: impl Display) -> Done<T> {
    found.ok_or_else(|| Refusal::unknown(format!("there is no {what} {id}")))
}

/// A place between two others in their row. `None` stands for an end.
pub fn between(a: Option<&Order>, b: Option<&Order>) -> Done<Order> {
    Order::between(a, b).ok_or_else(|| Refusal::range("there is no room left at this place"))
}

/// The place after all of these.
pub fn at_the_end<'a>(all: impl Iterator<Item = &'a Order>) -> Done<Order> {
    between(all.max(), None)
}

/// Lengths are whole micrometers, so that adding up does not leave traces. Very far away a
/// number cannot hold that many digits and stays as it is.
pub fn tidy(p: [f64; 3]) -> [f64; 3] {
    p.map(|x| {
        if x.abs() < 1e9 {
            (x * 1e6).round() / 1e6
        } else {
            x
        }
    })
}
