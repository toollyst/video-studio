//! What stands in a scene that is in an entity stands wherever that is put.
//!
//! Nobody else has to know about it: this is the same project once more, in which each of them has
//! a placement of its own there. It goes along with what it is in, and its id follows from both.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::change::Place;
use crate::field::Field;
use crate::files::Project;
use crate::id::{EntityId, PlacementId, SceneId};
use crate::json::{Is, Json};
use crate::marks::Marks;
use crate::records::{Entity, Motion, Parent, Placement};
use crate::scene_records::Override;

/// So many can be in each other.
pub const DEEP: usize = 32;

/// Where something comes from that stands in something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inside {
    /// What really stands in the scene and has it in it.
    pub outer: PlacementId,
    /// What it is right in. That can be one that stands in something else too.
    pub within: PlacementId,
    /// Its record.
    pub is: PlacementId,
}

/// A project in which that is done.
#[derive(Debug)]
pub struct Unfolded {
    /// The number of the project that it was made of.
    of: u64,
    project: Project,
    places: Rc<Places>,
    /// The other way around.
    copies: BTreeMap<PlacementId, Vec<PlacementId>>,
    /// What is not seen because there is no end to it.
    pub left_out: Vec<(PlacementId, String)>,
}

/// What stands in others, and who is meant by whom.
#[derive(Debug, Default)]
pub struct Places {
    inside: BTreeMap<PlacementId, Inside>,
    ways: Ways,
}

impl Places {
    /// Where this one comes from, when it only stands in another.
    #[must_use]
    pub fn inside(&self, id: PlacementId) -> Option<Inside> {
        self.inside.get(&id).copied()
    }

    /// What really stands in the scene: this one, or what has it in it.
    #[must_use]
    pub fn outer(&self, id: PlacementId) -> PlacementId {
        self.inside(id).map_or(id, |is| is.outer)
    }

    /// Who is meant by this id in that scene.
    #[must_use]
    pub fn meant(&self, scene: SceneId, id: PlacementId) -> PlacementId {
        self.ways.to(scene, id).unwrap_or(id)
    }
}

/// How to get to something that a scene only has in others: what it is in, from the outermost on.
/// Of several ways it is the one through what is there longest.
#[derive(Debug, Default)]
struct Ways(BTreeMap<SceneId, BTreeMap<PlacementId, Vec<PlacementId>>>);

impl PlacementId {
    /// The id of `is` in this one.
    #[must_use]
    pub fn inside(self, is: Self) -> Self {
        const ODD: u128 = 0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835;
        let mut mixed = 0;
        for one in [self.bits(), is.bits()] {
            mixed = (mixed ^ one).wrapping_mul(ODD);
            mixed ^= mixed >> 59;
        }
        Self::made_of(is.bits() >> 80, mixed)
    }
}

impl Project {
    /// Whether an entity has a scene in it.
    #[must_use]
    pub fn has_groups(&self) -> bool {
        if self.is_unfolded {
            return false;
        }
        let mut all = self.entities.values();
        all.any(|entity| entity.scenes().next().is_some())
    }

    /// The record here is the same as there from now on, or gone.
    fn take(&mut self, at: Place, from: &Self) {
        /// The same of one table.
        macro_rules! same {
            ($table:ident, $key:expr) => {
                match from.$table.get(&$key) {
                    Some(is) => _ = self.$table.insert($key, is.clone()),
                    None => _ = self.$table.remove(&$key),
                }
            };
        }
        match at {
            Place::Project => self.settings = from.settings.clone(),
            Place::Entity(id) => same!(entities, id),
            Place::Location(id) => same!(locations, id),
            Place::Scene(id) => same!(scenes, id),
            Place::Placement(_, id) => same!(placements, id),
            Place::Motion(scene, id) => same!(motions, (scene, id)),
            Place::Film(id) => same!(films, id),
            Place::Shot(_, id) => same!(shots, id),
            Place::Row(_, id) => same!(rows, id),
            Place::Code(entity, id) => same!(codes, (entity, id)),
            Place::Within(_, id) => same!(within, id),
            Place::WithinMotion(group, id) => same!(within_motions, (group, id)),
            Place::Data(id) => same!(data, id),
        }
    }

    /// Whether the motion of it is about others too.
    fn points_elsewhere(&self, of: (SceneId, PlacementId)) -> bool {
        let motion = self.motions.get(&of).into_iter();
        let mut layers = motion
            .flat_map(|is| &is.takes)
            .flat_map(|take| &take.layers);
        layers.any(|layer| {
            let looks = layer.facing.as_ref();
            let goes = layer.position.as_ref();
            looks.is_some_and(|is| is.at.is_some() || !is.spans.is_empty())
                || goes.is_some_and(|is| is.follow.is_some() || !is.spans.is_empty())
                || layer.rig.is_some()
                || !layer.focus.is_empty()
        })
    }

    /// Whether something stands in others that are in this scene, or what is in this scene stands
    /// in others in that of this one.
    pub(crate) fn stands_within(&self, scene: SceneId, id: PlacementId) -> bool {
        let Some((at, _)) = self.placements.get(&id) else {
            return false;
        };
        let reaches = |from: SceneId, to: SceneId| {
            let (mut open, mut seen) = (vec![from], BTreeSet::new());
            while let Some(scene) = open.pop() {
                let all = self.placements.values().filter(|(at, _)| *at == scene);
                let entities = all.filter_map(|(_, is)| self.entities.get(&is.entity));
                for (_, inner) in entities.flat_map(Entity::scenes) {
                    if inner == to {
                        return true;
                    }
                    if seen.insert(inner) {
                        open.push(inner);
                    }
                }
            }
            false
        };
        reaches(scene, *at) || reaches(*at, scene)
    }

    pub(crate) fn is_group(&self, entity: EntityId) -> bool {
        let entity = self.entities.get(&entity);
        entity.is_some_and(|entity| entity.scenes().next().is_some())
    }
}

impl Unfolded {
    /// Of this project as it is now.
    #[must_use]
    pub fn of(base: &Project) -> Self {
        let mut all = Self {
            of: base.number(),
            project: base.clone(),
            places: Rc::default(),
            copies: BTreeMap::new(),
            left_out: Vec::new(),
        };
        // It is another project, whoever knows numbers of that one knows nothing about it.
        all.project.marks = Marks::default();
        all.project.is_unfolded = true;
        let members = Members::of(base);
        let mut places = Places::default();
        for scene in base.scenes.keys() {
            places.ways.look(base, &members, *scene, 0);
        }
        for (id, (scene, is)) in &base.placements {
            if base.is_group(is.entity) {
                let path = vec![*scene];
                all.put_in(
                    base,
                    (&members, &mut places),
                    (*scene, *id),
                    (*id, is.clone()),
                    path,
                );
            }
        }
        all.places = Rc::new(places);
        for (id, (scene, _)) in &base.placements {
            all.point_right(Place::Placement(*scene, *id));
        }
        for (scene, id) in base.motions.keys() {
            all.point_right(Place::Motion(*scene, *id));
        }
        for (id, (film, _)) in &base.shots {
            all.point_right(Place::Shot(*film, *id));
        }
        for id in base.scenes.keys() {
            all.point_right(Place::Scene(*id));
        }
        all.break_too(base);
        all
    }

    /// The same as `base`, with everything in its place.
    #[must_use]
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// What stands in others there. It is the same `Rc` as long as that is.
    #[must_use]
    pub fn places(&self) -> &Rc<Places> {
        &self.places
    }

    /// Does what was done to the project since. What only changed how something is does not take
    /// longer because there are many others.
    pub fn catch_up(&mut self, base: &Project) {
        if self.of == base.number() {
            return;
        }
        let Some(since) = base.since(self.of) else {
            *self = Self::of(base);
            return;
        };
        let since: BTreeSet<Option<Place>> = since.collect();
        if since.iter().flatten().any(|at| self.is_new(base, *at)) {
            *self = Self::of(base);
            return;
        }
        for at in since.iter().flatten() {
            self.project.take(*at, base);
            self.point_right(*at);
            self.project.marks.add(Some(*at));
            if let Place::Placement(_, id) | Place::Motion(_, id) = at {
                for copy in self.copies.get(id).cloned().unwrap_or_default() {
                    self.copy_again(base, copy, matches!(at, Place::Motion(..)));
                }
            }
        }
        if since.contains(&None) {
            self.break_too(base);
            self.project.marks.add(None);
        }
        self.of = base.number();
    }

    /// Whether more than what this record says is different after a change of it.
    fn is_new(&self, base: &Project, at: Place) -> bool {
        let scenes = |project: &Project, id| {
            let entity = project.entities.get(&id);
            let all = entity.map(|entity| kino_math::set(entity.scenes().map(|(_, id)| id)));
            all.unwrap_or_default()
        };
        match at {
            Place::Entity(id) => scenes(base, id) != scenes(&self.project, id),
            Place::Placement(scene, id) => {
                let [was, is] = [&self.project, base].map(|all| all.placements.get(&id));
                let of_group = |is: Option<&(SceneId, Placement)>| {
                    is.is_some_and(|(_, is)| base.is_group(is.entity))
                };
                let mut all = base.entities.values().flat_map(|one| one.scenes());
                of_group(was)
                    || of_group(is)
                    || was.is_some() != is.is_some() && all.any(|(_, in_it)| in_it == scene)
            }
            _ => false,
        }
    }

    /// Puts all that is in this one into `scene`.
    fn put_in(
        &mut self,
        base: &Project,
        (members, places): (&Members, &mut Places),
        (scene, outer): (SceneId, PlacementId),
        (within, group): (PlacementId, Placement),
        path: Vec<SceneId>,
    ) {
        let Some(entity) = base.entities.get(&group.entity) else {
            return;
        };
        for (_, inner) in entity.scenes() {
            if path.contains(&inner) || path.len() > DEEP {
                let why = match path.contains(&inner) {
                    true => "it is in itself".into(),
                    false => format!("only {DEEP} can be in each other"),
                };
                self.left_out.push((outer, why));
                continue;
            }
            for is in members.in_scene(inner) {
                let id = within.inside(*is);
                let here = Inside {
                    outer,
                    within,
                    is: *is,
                };
                places.inside.insert(id, here);
                self.copies.entry(*is).or_default().push(id);
                let one = places
                    .ways
                    .copied(base, inner, &base.placements[is].1, (within, &group));
                if base.is_group(one.entity) {
                    let mut path = path.clone();
                    path.push(inner);
                    self.put_in(
                        base,
                        (members, places),
                        (scene, outer),
                        (id, one.clone()),
                        path,
                    );
                }
                self.project.placements.insert(id, (scene, one));
                if let Some(motion) = places.ways.moved(base, (inner, *is), within) {
                    self.project.motions.insert((scene, id), motion);
                }
            }
        }
    }

    fn copy_again(&mut self, base: &Project, copy: PlacementId, moves: bool) {
        let places = Rc::clone(&self.places);
        let Some(Inside { within, is, .. }) = places.inside(copy) else {
            return;
        };
        let (Some((inner, one)), Some((scene, group))) = (
            base.placements.get(&is),
            self.project.placements.get(&within),
        ) else {
            return;
        };
        let scene = *scene;
        let at = if moves {
            match places.ways.moved(base, (*inner, is), within) {
                Some(motion) => self.project.motions.insert((scene, copy), motion),
                None => _ = self.project.motions.remove(&(scene, copy)),
            }
            Place::Motion(scene, copy)
        } else {
            let one = places.ways.copied(base, *inner, one, (within, group));
            self.project.placements.insert(copy, (scene, one));
            Place::Placement(scene, copy)
        };
        self.project.marks.add(Some(at));
    }

    /// Whatever it points at that only stands in others is meant as it stands there.
    fn point_right(&mut self, at: Place) {
        let Self {
            places, project, ..
        } = self;
        let ways = &places.ways;
        match at {
            Place::Placement(scene, id) => {
                let Some((_, is)) = project.placements.get(&id) else {
                    return;
                };
                if let Some(parent) = is.parent.as_ref().map(|is| is.placement)
                    && let Some(to) = ways.to(scene, parent)
                    && let Some((_, is)) = project.placements.get_mut(&id)
                    && let Some(parent) = &mut is.parent
                {
                    parent.placement = to;
                }
            }
            Place::Motion(scene, id) => {
                let pointing = project.points_elsewhere((scene, id));
                let Some(motion) = project.motions.get(&(scene, id)).filter(|_| pointing) else {
                    return;
                };
                let mut json = motion.write();
                if renamed(&mut json, &|id| ways.to(scene, id))
                    && let Ok(motion) = json.to()
                {
                    project.motions.insert((scene, id), motion);
                }
            }
            Place::Shot(_, id) => {
                let Some((_, shot)) = project.shots.get_mut(&id) else {
                    return;
                };
                let Some(scene) = shot.scene else { return };
                if let Some(to) = shot.camera.and_then(|id| ways.to(scene, id)) {
                    shot.camera = Some(to);
                }
                for change in &mut shot.changes {
                    let mut json = change.write();
                    if renamed(&mut json, &|id| ways.to(scene, id))
                        && let Ok(is) = json.to()
                    {
                        *change = is;
                    }
                }
            }
            Place::Scene(id) => {
                if let Some(scene) = project.scenes.get_mut(&id) {
                    for light in [&mut scene.sky.sun, &mut scene.sky.moon] {
                        if let Some(to) = light.and_then(|light| ways.to(id, light)) {
                            *light = Some(to);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// What is not calculated of something is not calculated wherever it is.
    fn break_too(&mut self, base: &Project) {
        let mut all = base.broken().to_vec();
        for one in base.broken().iter() {
            let (Place::Placement(_, id) | Place::Motion(_, id)) = one.at else {
                continue;
            };
            for copy in self.copies.get(&id).into_iter().flatten() {
                let Some((scene, _)) = self.project.placements.get(copy) else {
                    continue;
                };
                let at = match one.at {
                    Place::Motion(..) => Place::Motion(*scene, *copy),
                    _ => Place::Placement(*scene, *copy),
                };
                let (with, knot) = (Vec::new(), Vec::new());
                all.push(crate::rules::Broken {
                    at,
                    with,
                    knot,
                    ..one.clone()
                });
            }
        }
        self.project.broken = crate::rules::Breaks::of(all);
    }
}

/// What stands in each scene.
struct Members(BTreeMap<SceneId, Vec<PlacementId>>);

impl Members {
    fn of(project: &Project) -> Self {
        let mut all: BTreeMap<SceneId, Vec<PlacementId>> = BTreeMap::new();
        for (id, (scene, _)) in &project.placements {
            all.entry(*scene).or_default().push(*id);
        }
        Self(all)
    }

    fn in_scene(&self, scene: SceneId) -> &[PlacementId] {
        self.0.get(&scene).map_or(&[], Vec::as_slice)
    }
}

impl Ways {
    /// Finds those of this scene, and of all that are in it.
    fn look(&mut self, project: &Project, members: &Members, scene: SceneId, deep: usize) {
        if self.0.contains_key(&scene) || deep > DEEP {
            return;
        }
        // Whoever comes here again on a way around finds nothing.
        self.0.insert(scene, BTreeMap::new());
        let mut all: BTreeMap<PlacementId, Vec<PlacementId>> = BTreeMap::new();
        for group in members.in_scene(scene) {
            let entity = project.entities.get(&project.placements[group].1.entity);
            for (_, inner) in entity.into_iter().flat_map(Entity::scenes) {
                self.look(project, members, inner, deep + 1);
                for is in members.in_scene(inner) {
                    all.entry(*is).or_insert_with(|| vec![*group]);
                }
                for (is, way) in &self.0[&inner] {
                    let more = || [*group].into_iter().chain(way.iter().copied()).collect();
                    all.entry(*is).or_insert_with(more);
                }
            }
        }
        self.0.insert(scene, all);
    }

    /// The id of the one that is meant by this id in a scene, when it only stands in others there.
    fn to(&self, scene: SceneId, id: PlacementId) -> Option<PlacementId> {
        let way = self.0.get(&scene)?.get(&id)?;
        let mut way = way.iter().chain([&id]).copied();
        let first = way.next()?;
        Some(way.fold(first, PlacementId::inside))
    }

    /// The same for what stands in `scene` itself too, in the one that it is in.
    fn to_in(
        &self,
        project: &Project,
        scene: SceneId,
        within: PlacementId,
    ) -> impl Fn(PlacementId) -> Option<PlacementId> {
        move |id| {
            if project
                .placements
                .get(&id)
                .is_some_and(|(at, _)| *at == scene)
            {
                return Some(within.inside(id));
            }
            let way = self.0.get(&scene)?.get(&id)?;
            Some(
                way.iter()
                    .chain([&id])
                    .fold(within, |id, is| id.inside(*is)),
            )
        }
    }

    /// A placement as it stands in another one.
    fn copied(
        &self,
        project: &Project,
        scene: SceneId,
        is: &Placement,
        (within, group): (PlacementId, &Placement),
    ) -> Placement {
        let mut one = is.clone();
        let about = |change: &&Override| {
            let on = change.on.as_ref();
            on.is_some_and(|on| on.inside.first() == Some(&is.id))
        };
        let mut deeper = Vec::new();
        for change in group.overrides.iter().filter(about) {
            let mut change = change.clone();
            let on = change.on.get_or_insert_default();
            on.inside.remove(0);
            if !on.inside.is_empty() {
                deeper.push(change);
            } else if let Some(value) = change.value.filter(|_| change.how == "value") {
                let mut json = one.write();
                put_in(&mut json, &change.field, value);
                // What cannot be read stays as it is for all of them.
                one = json.to().unwrap_or(one);
            }
        }
        one.id = within.inside(is.id);
        let to = self.to_in(project, scene, within);
        one.parent = Some(match one.parent {
            Some(parent) => Parent {
                placement: to(parent.placement).unwrap_or(parent.placement),
                ..parent
            },
            None => Parent {
                placement: within,
                ..Parent::default()
            },
        });
        one.overrides.extend(deeper);
        one.clock = one.clock.within(&group.clock);
        one.show.picture &= group.show.picture;
        one.show.shadow &= group.show.shadow;
        one
    }

    /// How something moves that stands in another one: whom it looks at in there is there too.
    fn moved(
        &self,
        project: &Project,
        of: (SceneId, PlacementId),
        within: PlacementId,
    ) -> Option<Motion> {
        let motion = project.motions.get(&of)?;
        if !project.points_elsewhere(of) {
            return Some(Motion {
                placement: within.inside(of.1),
                ..motion.clone()
            });
        }
        let mut json = motion.write();
        let to = self.to_in(project, of.0, within);
        renamed(&mut json, &to);
        json.to().ok()
    }
}

/// Writes a value into a record as it is written down, at a field such as `at.p`.
pub fn put_in(json: &mut Json, field: &str, value: Json) {
    let mut at = json;
    let mut names = field.split('.').peekable();
    while let Some(name) = names.next() {
        let Is::Object(all) = &mut at.is else { return };
        let found = all.iter().position(|(is, _)| is == name);
        let number = found.unwrap_or_else(|| {
            all.push((name.into(), Is::Object(Vec::new()).into()));
            all.len() - 1
        });
        if names.peek().is_none() {
            all[number].1 = value;
            return;
        }
        at = &mut all[number].1;
    }
}

/// Writes another id for each one that gets one. Of what is in others only the last one stays,
/// because that id says already which one it is. Whether there was any.
fn renamed(json: &mut Json, to: &dyn Fn(PlacementId) -> Option<PlacementId>) -> bool {
    match &mut json.is {
        Is::Text(text) => {
            let id = PlacementId::parse(text).and_then(to);
            id.map(|id| *text = id.to_string()).is_some()
        }
        Is::List(all) => {
            let all = all.iter_mut().map(|one| renamed(one, to));
            all.fold(false, |some, one| some | one)
        }
        Is::Object(all) => {
            let inside = all
                .iter_mut()
                .find(|(name, one)| name == "inside" && one.is.list().is_some());
            let inside =
                inside.map(|(_, one)| std::mem::replace(&mut one.is, Is::List(Vec::new())));
            let ids = inside.iter().filter_map(Is::list).flatten();
            let ids = ids.filter_map(|one| PlacementId::parse(one.is.text()?));
            let ids: Vec<_> = ids.collect();
            let mut some = false;
            for (name, one) in all {
                let id = one
                    .is
                    .text()
                    .filter(|_| name == "placement" && !ids.is_empty());
                if let Some(id) = id.and_then(PlacementId::parse) {
                    let to = ids
                        .iter()
                        .fold(to(id).unwrap_or(id), |id, is| id.inside(*is));
                    (one.is, some) = (Is::Text(to.to_string()), true);
                } else {
                    some |= renamed(one, to);
                }
            }
            some
        }
        _ => false,
    }
}
