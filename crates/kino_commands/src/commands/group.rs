//! Several things become one that can stand anywhere, and the other way around.

use std::collections::{BTreeMap, BTreeSet};

use kino_document::{
    At, ChangeId, Clock, Entity, EntityId, Field, GroupBody, Is, Json, Motion, Override, Parent,
    Place, Placement, PlacementId, Project, Scene, SceneId, SeedId, Sky, Step, Target, Unfolded,
    Value,
};
use kino_evaluate::{Kept, apply, in_order, undone};
use kino_math::{Time, subtract};

use super::entity;
use super::gap::look_somewhere;
use super::line_up::Here;
use super::parent::{SetParent, set_parent};
use super::placement::{self, take_out};
use super::set::{find_ids, put_ids};
use crate::about::define;
use crate::envelope::{Code, Refusal};
use crate::names::Called;
use crate::shape::OrNull;
use crate::work::{Done, Work, at_the_end, between, tidy};

const OVERRIDES: Step = Step::Field("overrides");

define! {
    /// Makes one entity of these, with all that goes along with them. They stand in a scene of
    /// its own from then on, and the entity stands where they stood, so that nothing looks
    /// different. It can be put anywhere and as often as one likes, and what is changed in that
    /// scene changes everywhere. It stands on the ground in the middle of them.
    Command "entity.groupFrom" => group, Edit, Quick,
        ["하나로 묶기", "Make one of these"] when ["placement", "here"],
    GroupFrom {
        /// The new entity.
        id: EntityId = new,
        /// What becomes one, all in one scene.
        placements: Vec<PlacementId>,
        /// What it is called.
        name: Called,
        /// The new scene in which they stand from now on.
        inside: SceneId = new,
        /// What stands where they stood.
        placement: PlacementId = new,
        /// Where that stands in the world, in meters. Without it where the ground is in the
        /// middle of them.
        p: Option<[f64; 3]>,
        /// The moment of the scene at which they stand as they did. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Lets something in this one be different only here. Everywhere else it stays as it is.
    Command "placement.setInside" => set_inside, Edit, Quick,
        ["이 하나만 다르게", "Change only this one"] when ["placement", "group"],
    SetInside {
        /// The one that is different.
        placement: PlacementId,
        /// What in it, as it stands in the scene of that. When it is in others there, all of
        /// those come before it, from the outermost on.
        inside: Vec<PlacementId>,
        /// Which field of that placement.
        field: String where ["show.picture", "show.shadow", "at.p", "at.q", "at.s", "label"],
        /// What it is here. `null` makes it the same as everywhere.
        value: Option<Json> => ["false", "[0,1,0]", "null"],
        /// Its id comes from this.
        seed: SeedId = new,
    }

    /// Lets everything that is in this one stand in its scene by itself, where it is. What moves
    /// as a whole goes on doing that: then something empty stays, and all of it goes along with
    /// that. So it is too when the whole leans or is uneven or mirrored, and something in it looks
    /// where its path goes or at something. When it stands nowhere else, the entity and its scene
    /// are gone.
    Command "placement.ungroup" => ungroup, Edit, Quick,
        ["묶음 풀기", "Take apart"] when ["placement", "group"],
    Ungroup {
        /// What is taken apart.
        placement: PlacementId,
        /// The moment of the scene at which all stands as it did. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The ids of all that is new come from this.
        seed: SeedId = new,
    }
}

/// All of these in the order of what goes along with what, and those that lead the others.
fn with_all(
    project: &Project,
    scene: SceneId,
    these: &[PlacementId],
) -> (Vec<PlacementId>, Vec<PlacementId>) {
    let (mut all, mut leads) = (Vec::new(), Vec::new());
    let mut taken = BTreeSet::new();
    for id in in_order(project, scene) {
        let parent = project.placements[&id].1.parent.as_ref();
        let goes_along = parent.is_some_and(|parent| taken.contains(&parent.placement));
        if goes_along || these.contains(&id) {
            taken.insert(id);
            all.push(id);
            leads.extend((!goes_along).then_some(id));
        }
    }
    (all, leads)
}

fn group(work: &mut Work, args: GroupFrom) -> Done {
    let name = args.name.some()?;
    let Some(here) = Here::of(work, &args.placements, args.t, args.film_t)? else {
        return Err(Refusal::bad(
            "nothing is chosen, so there is nothing to make one of",
        ));
    };
    let Here { scene, t, .. } = here;
    let (all, leads) = with_all(work.project, scene, &args.placements);
    for id in &all {
        if work.placement(*id)?.1.pinned {
            let why = format!(
                "{} is pinned",
                work.project.call(Place::Placement(scene, *id))
            );
            return Err(pinned(why));
        }
    }

    // What all of them go along with takes the new one along.
    let parents = leads
        .iter()
        .map(|id| work.project.placements[id].1.parent.clone());
    let mut parents: Vec<Option<Parent>> = parents.collect();
    parents.dedup();
    let parent = match &parents[..] {
        [one] => one.clone(),
        _ => None,
    };
    let middle = match args.p {
        Some(p) => p,
        None => on_the_ground(&here, work.project, &leads),
    };
    let p = match &parent {
        Some(parent) => {
            let frame = Kept::default().frame_at(work.project, parent.placement, t);
            let frame = frame.map_err(Refusal::bad)?;
            let back = undone(&frame.axes());
            let back =
                back.ok_or_else(|| Refusal::bad("what they go along with has no size then"))?;
            apply(&back, subtract(middle, frame.p))
        }
        None => middle,
    };

    let Scene { sky, location, .. } = work.scene(scene)?.clone();
    let inside = Scene {
        id: args.inside,
        name: name.clone(),
        order: at_the_end(work.project.scenes.values().map(|scene| &scene.order))?,
        location,
        sky: Sky {
            sun: None,
            moon: None,
            ..sky
        },
        ..Scene::default()
    };
    work.create(Place::Scene(args.inside), &inside)?;
    let body = kino_document::Body::Group(GroupBody {
        scene: args.inside,
        ..GroupBody::default()
    });
    let (kind, category) = ("group".to_string(), "prop".to_string());
    entity::add(work, args.id, name, kind, category, body)?;
    let at = At {
        p: Value::Fixed(tidy(p)),
        ..At::default()
    };
    placement::put(work, args.placement, scene, args.id, at)?;
    if let Some(parent) = parent {
        let to = Place::Placement(scene, args.placement);
        work.set(to, &[Step::Field("parent")], &parent)?;
    }
    let with = |one: &Option<Parent>| one.as_ref().map(|one| one.placement);
    let goes_with_it = with(&work.placement(args.placement)?.1.parent);
    for id in &leads {
        let was = with(&work.placement(*id)?.1.parent);
        goes_with(work, *id, Some(args.placement), t)?;
        if was.is_some() && was != goes_with_it {
            let why = "it goes along with the new one now, and not any more with what it did, because the others do not go along with that";
            work.left(*id, "parent", why);
        }
    }
    for id in all {
        let one = Placement {
            parent: work
                .placement(id)?
                .1
                .parent
                .clone()
                .filter(|_| !leads.contains(&id)),
            ..work.placement(id)?.1.clone()
        };
        let motion = work.project.motions.get(&(scene, id)).cloned();
        stand(work, (args.inside, id), &one, motion, Some(scene))?;
    }
    Ok(())
}

/// Puts something there, and takes it out of where it stood.
fn stand(
    work: &mut Work,
    (scene, id): (SceneId, PlacementId),
    is: &Placement,
    motion: Option<Motion>,
    was: Option<SceneId>,
) -> Done {
    if let Some(was) = was {
        if work.project.motions.contains_key(&(was, id)) {
            work.delete(Place::Motion(was, id))?;
        }
        work.delete(Place::Placement(was, id))?;
    }
    work.create(Place::Placement(scene, id), is)?;
    match motion {
        Some(motion) => work.create(Place::Motion(scene, id), &motion),
        None => Ok(()),
    }
}

/// It goes along with that, or with nothing, and stays where it is at `t`.
fn goes_with(work: &mut Work, id: PlacementId, with: Option<PlacementId>, t: Time) -> Done {
    let args = SetParent {
        placement: id,
        parent: Some(OrNull(with)),
        part: None,
        inherit_scale: with.map(|_| true),
        t: Some(t),
        film_t: None,
    };
    set_parent(work, args)
}

/// In the middle of all of these, as high as the lowest of them reaches.
fn on_the_ground(here: &Here, project: &Project, these: &[PlacementId]) -> [f64; 3] {
    let all = here.boxes(project, these).into_iter();
    let all = all.filter_map(|(_, is)| is.ok());
    let all = all.reduce(|a, b| {
        let of = |i: usize| [a[0][i].min(b[0][i]), a[1][i].max(b[1][i])];
        let [x, y, z] = [0, 1, 2].map(of);
        [[x[0], y[0], z[0]], [x[1], y[1], z[1]]]
    });
    all.map_or([0.0; 3], |[least, most]| {
        let middle = |i: usize| (least[i] + most[i]) / 2.0;
        [middle(0), least[1], middle(2)]
    })
}

/// The scene that is in an entity which is nothing else.
fn in_it(entity: &Entity) -> Done<SceneId> {
    let mut scenes = entity.scenes();
    match (scenes.next(), entity.parts.len()) {
        (Some((_, scene)), 1) => Ok(scene),
        (None, _) => Err(Refusal::bad(format!(
            "\"{}\" is not made of others",
            entity.name
        ))),
        _ => {
            let why = format!("\"{}\" has other parts too", entity.name);
            Err(Refusal::bad(why).fix("entity.detach takes them out"))
        }
    }
}

fn pinned(why: String) -> Refusal {
    Refusal::new(Code::Pinned, why).fix("it stays like that until somebody lets it go")
}

/// Whether nobody else has this scene: no other entity, no other placement and no shot.
fn is_only(project: &Project, id: PlacementId, entity: EntityId, inside: SceneId) -> bool {
    let has = |one: &Entity| one.scenes().any(|(_, scene)| scene == inside);
    let mut entities = project.entities.values();
    let mut stands = project.placements.iter();
    let mut shots = project.shots.values();
    !(entities.any(|one| one.id != entity && has(one))
        || stands.any(|(one, (_, is))| *one != id && is.entity == entity)
        || shots.any(|(_, shot)| shot.scene == Some(inside)))
}

fn ungroup(work: &mut Work, args: Ungroup) -> Done {
    let id = args.placement;
    let Some(Here { scene, t, .. }) = Here::of(work, &[id], args.t, args.film_t)? else {
        return Ok(());
    };
    let is = work.placement(id)?.1.clone();
    let of = work.entity(is.entity)?.clone();
    let inside = in_it(&of)?;
    let at = Place::Placement(scene, id);
    if is.pinned {
        let why = format!("{} is pinned", work.project.call(at));
        return Err(pinned(why));
    }
    let is_only = is_only(work.project, id, is.entity, inside);
    // Of several each gets new ones, and then those in there stay as they are.
    let mut inner = work.project.placements.iter().filter(|_| is_only);
    if let Some((one, _)) = inner.find(|(_, (of, one))| *of == inside && one.pinned) {
        let at = Place::Placement(inside, *one);
        let why = format!("{} in it is pinned", work.project.call(at));
        return Err(pinned(why));
    }
    let base = &*work.project;
    let unfolded = Unfolded::of(base);
    let (all, _) = with_all(base, inside, &in_order(base, inside));
    let looks = |one: &PlacementId| {
        let motion = unfolded.project().motions.get(&(scene, id.inside(*one)));
        motion.is_some_and(|motion| look_somewhere(&motion.takes))
    };
    let stays = base.motions.contains_key(&(scene, id))
        || !is.clock.is_usual()
        || (leans(&is.at) && all.iter().any(looks));
    // From what each is called in there to what it is called from now on.
    let (mut ids, mut count, mut moved) = (BTreeMap::new(), 0, BTreeMap::new());
    let mut next = |kind: &str| {
        count += 1;
        args.seed.nth(count, kind)
    };
    for (one, (_, _)) in &unfolded.project().placements {
        if let Some(from) = unfolded
            .places()
            .inside(*one)
            .filter(|from| from.outer == id)
        {
            let new = match from.within == id && !is_only {
                true => next("pl"),
                false => from.is.to_string(),
            };
            if from.within == id && !is_only {
                moved.insert(from.is.to_string(), new.clone());
            }
            ids.insert(one.to_string(), new);
        }
    }
    let mut out = Vec::new();
    for from in &all {
        let one = id.inside(*from);
        let Some((_, is)) = unfolded.project().placements.get(&one) else {
            return Err(Refusal::bad(format!("\"{}\" is in itself", of.name)));
        };
        let motion = unfolded.project().motions.get(&(scene, one));
        let [mut is, mut motion] = [Some(is.write()), motion.map(Field::write)];
        if !is_only {
            let own = one.to_string();
            let mut born = BTreeMap::new();
            for json in [&is, &motion] {
                find_ids(json.as_ref(), &mut |id| {
                    if id != own {
                        born.insert(id.to_string(), next(&id[..2]));
                    }
                });
            }
            for json in [&mut is, &mut motion].into_iter().flatten() {
                put_ids(json, &born);
            }
        }
        for json in [&mut is, &mut motion].into_iter().flatten() {
            put_ids(json, &ids);
        }
        let Some(is) = is else { continue };
        let (is, motion): (Placement, Option<Motion>) =
            (is.to()?, motion.map(Json::to).transpose()?);
        let clock = &base.placements[from].1.clock;
        let waits = |clock: &Clock| !clock.hold.is_empty() || !clock.step.is_empty();
        out.push((is, motion, stays && waits(clock)));
    }
    let pointing = if is_only {
        Vec::new()
    } else {
        pointing_there(&unfolded, base, (scene, id), &moved)?
    };

    if is_only {
        for one in &all {
            if work.project.motions.contains_key(&(inside, *one)) {
                work.delete(Place::Motion(inside, *one))?;
            }
            work.delete(Place::Placement(inside, *one))?;
        }
    }
    if stays {
        let empty: EntityId = EntityId::parse(&next("en")).unwrap_or_default();
        let new = Entity {
            id: empty,
            name: of.name.clone(),
            order: between(work.project.end(None), None)?,
            category: of.category.clone(),
            ..Entity::default()
        };
        work.create(Place::Entity(empty), &new)?;
        work.set(at, &[Step::Field("entity")], &empty)?;
        if !is.overrides.is_empty() {
            work.set(at, &[OVERRIDES], &Vec::<Override>::new())?;
        }
    }
    let here = work
        .project
        .placements
        .values()
        .filter(|(at, _)| *at == scene);
    let mut order = at_the_end(here.map(|(_, one)| &one.order))?;
    let mut leads = Vec::new();
    for (mut one, motion, waits) in out {
        one.order = order.clone();
        order = between(Some(&order), None)?;
        if one.parent.as_ref().is_some_and(|with| with.placement == id) {
            leads.push(one.id);
        }
        stand(work, (scene, one.id), &one, motion, None)?;
        if waits {
            let why = "it waits with what it was in now, and not by itself too";
            work.left(one.id, "path", why);
        }
    }
    for (at, field, to) in pointing {
        work.set(at, &[field], &to)?;
    }
    if !stays {
        let with = is.parent.as_ref().map(|parent| parent.placement);
        for one in leads {
            goes_with(work, one, with, t)?;
        }
        take_out(work, &[id], Some(t), None)?;
    }
    if is_only {
        work.delete(Place::Entity(is.entity))?;
        work.delete(Place::Scene(inside))?;
    }
    Ok(())
}

/// Whether what looks somewhere does so in another way in there: when it is not upright, or its
/// sizes are not all the same, or below 0.
fn leans(at: &At) -> bool {
    let q: [f64; 4] = at.q.fixed().map_or([0.0, 0.0, 0.0, 1.0], |q| q.q());
    let [x, y, z] = at.s.fixed().copied().unwrap_or([1.0; 3]);
    let is_upright = q[0].abs().max(q[2].abs()) < 1e-9;
    !is_upright || x.min(y).min(z) <= 0.0 || x.max(y).max(z) - x.min(y).min(z) > 1e-9 * x
}

/// What is to be said anew of all that meant something in this one, because that is another one
/// now.
fn pointing_there(
    unfolded: &Unfolded,
    project: &Project,
    (scene, id): (SceneId, PlacementId),
    moved: &BTreeMap<String, String>,
) -> Done<Vec<(Place, Step, Json)>> {
    let meant = moved.iter().filter(|(was, _)| {
        let was = PlacementId::parse(was);
        was.is_some_and(|was| unfolded.places().meant(scene, was) == id.inside(was))
    });
    let meant: BTreeMap<String, String> =
        meant.map(|(was, is)| (was.clone(), is.clone())).collect();
    let mut all = Vec::new();
    let mut look = |at: Place, field: &'static str, was: Json| {
        let mut is = was.clone();
        put_ids(&mut is, &meant);
        if is != was {
            all.push((at, Step::Field(field), is));
        }
    };
    if meant.is_empty() {
        return Ok(all);
    }
    for ((of, one), motion) in &project.motions {
        if *of == scene {
            look(Place::Motion(scene, *one), "takes", motion.takes.write());
        }
    }
    for (one, (of, is)) in &project.placements {
        if let Some(parent) = is.parent.as_ref().filter(|_| *of == scene) {
            look(Place::Placement(scene, *one), "parent", parent.write());
        }
    }
    for (one, (film, shot)) in &project.shots {
        if shot.scene == Some(scene) {
            let at = Place::Shot(*film, *one);
            look(at, "camera", shot.camera.write());
            look(at, "changes", shot.changes.write());
        }
    }
    if let Some(is) = project.scenes.get(&scene) {
        look(Place::Scene(scene), "sky", is.sky.write());
    }
    Ok(all)
}

fn set_inside(work: &mut Work, args: SetInside) -> Done {
    let (scene, is) = work.placement(args.placement)?;
    let at = Place::Placement(*scene, args.placement);
    let mut all = is.overrides.clone();
    let mut entity = is.entity;
    let mut found = None;
    for id in &args.inside {
        let of = work.entity(entity)?;
        let (stands, one) = work.placement(*id)?;
        if !of.scenes().any(|(_, scene)| scene == *stands) {
            let why = format!("{id} is not in \"{}\"", of.name);
            return Err(Refusal::unknown(why));
        }
        entity = one.entity;
        found = Some(one);
    }
    let Some(found) = found else {
        return Err(Refusal::bad(
            "\"inside\" should say what of it is different",
        ));
    };
    let is_this = |one: &Override| {
        let on = one.on.as_ref();
        one.field == args.field && on.is_some_and(|on| on.inside == args.inside)
    };
    let was = all.iter().position(is_this);
    match args.value.filter(|value| !matches!(value.is, Is::Nothing)) {
        None => {
            if let Some(was) = was {
                all.remove(was);
            }
        }
        Some(value) => {
            fits(work, found, &args.field, &value)?;
            let id = args.seed.nth(1, "ch");
            let new = Override {
                id: ChangeId::parse(&id).unwrap_or_default(),
                on: Some(Target {
                    inside: args.inside,
                    ..Target::default()
                }),
                field: args.field,
                how: "value".into(),
                value: Some(value),
                ..Override::default()
            };
            match was {
                Some(was) => all[was].value = new.value,
                None => all.push(new),
            }
        }
    }
    work.set(at, &[OVERRIDES], &all)
}

/// Whether a placement could be like that.
fn fits(work: &Work, one: &Placement, field: &str, value: &Json) -> Done {
    let mut json = one.write();
    kino_document::put_in(&mut json, field, value.clone());
    let new: Placement = json.to().map_err(|problem| {
        Refusal::from(problem).fix(format!("\"{field}\" is written as in a placement"))
    })?;
    work.entity(new.entity)?;
    if let Some(s) = new.at.s.fixed().filter(|_| field == "at.s") {
        placement::size(*s)?;
    }
    if let Some(q) = new.at.q.fixed().filter(|_| field == "at.q") {
        placement::direction(q.q())?;
    }
    Ok(())
}
