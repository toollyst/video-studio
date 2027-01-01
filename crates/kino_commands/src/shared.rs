//! One camera that several shots are taken with. None of them changes before somebody said so.

use kino_document::{Body, Entity, FilmId, Is, Json, Order, PartAt, Place, PlacementId, ShotId};

use crate::commands::camera::fork;
use crate::commands::{put_ids, run};
use crate::envelope::{Code, Envelope, Refusal, Scope};
use crate::work::{Done, Work};

/// What a command would change without having asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shared {
    /// The cameras.
    pub cameras: Vec<PlacementId>,
    /// Every shot that is taken with one of them, those of one film in their order.
    pub shots: Vec<ShotId>,
    /// Whether the shot on screen could get a camera of its own for it.
    pub own: bool,
}

/// What a placement says about where a camera is and what it sees.
const PLACED: [&str; 7] = [
    "entity",
    "at",
    "parent",
    "release",
    "was",
    "clock",
    "overrides",
];

/// Whether both look the same, whatever they are called and whether somebody locked them.
fn looks_same(a: Option<&Json>, b: Option<&Json>) -> bool {
    let says = |all: &[(String, Json)]| -> Vec<usize> {
        let said = |at: &usize| !["name", "locked", "note"].contains(&&*all[*at].0);
        (0..all.len()).filter(said).collect()
    };
    let (Some(a), Some(b)) = (a, b) else {
        return a.is_none() && b.is_none();
    };
    match (&a.is, &b.is) {
        (Is::List(a), Is::List(b)) => {
            let same = |(a, b)| looks_same(Some(a), Some(b));
            a.len() == b.len() && a.iter().zip(b).all(same)
        }
        (Is::Object(a), Is::Object(b)) => {
            let (of_a, of_b) = (says(a), says(b));
            let same = |(i, j): (&usize, &usize)| {
                a[*i].0 == b[*j].0 && looks_same(Some(&a[*i].1), Some(&b[*j].1))
            };
            of_a.len() == of_b.len() && of_a.iter().zip(&of_b).all(same)
        }
        (a, b) => a == b,
    }
}

/// The cameras that are not where they were, do not see what they saw or are gone, although the
/// scene is still there.
fn changed(work: &Work) -> Vec<PlacementId> {
    let project = &*work.project;
    let mut all = Vec::new();
    for (at, before) in work.cameras.iter().flatten() {
        let Some(before) = before else {
            // Something that moves now and did not before.
            if let Place::Motion(_, id) = at {
                all.push(*id);
            }
            continue;
        };
        let now = || project.record(at);
        match at {
            Place::Motion(_, id) if !looks_same(Some(before), now().as_ref()) => all.push(*id),
            Place::Placement(scene, id) => {
                let now = now();
                let field = |name| {
                    let now = now.as_ref().and_then(|now| now.get(name));
                    looks_same(before.get(name), now)
                };
                let differs = now.is_none() || !PLACED.into_iter().all(field);
                if differs && project.scenes.contains_key(scene) {
                    all.push(*id);
                }
            }
            Place::Entity(id) => {
                let before = before.clone().to::<Entity>().ok();
                let before = before.as_ref().map(films);
                let now = project.entities.get(id).map(films);
                if now.is_some_and(|now| before.is_none_or(|before| before != now)) {
                    let its = project.placements.iter();
                    let its = its.filter(|(_, (_, one))| one.entity == *id);
                    all.extend(its.map(|(id, _)| *id));
                }
            }
            _ => {}
        }
    }
    all.retain(|id| {
        // One that this command made belongs to nobody else yet.
        let new = |(at, before): &(Place, Option<Json>)| {
            before.is_none() && matches!(at, Place::Placement(_, one) if one == id)
        };
        !work.before().iter().any(new)
    });
    kino_math::set(all).into_iter().collect()
}

/// What says how an entity films: its cameras, and where they are in it. A lamp or a shape beside
/// them is seen by all, but nobody looks through that.
fn films(entity: &Entity) -> Vec<(PartAt, bool, Option<Body>)> {
    let cameras = entity.bodies().filter(|(_, part)| part.kind == "camera");
    let mut all = Vec::new();
    for (_, camera) in cameras {
        all.push((camera.at.clone(), camera.on, Some(camera.body.clone())));
        let mut next = camera.parent.as_ref();
        // Who goes along with itself is told so by a rule.
        for _ in 0..entity.parts.len() {
            let Some(part) = next.and_then(|name| entity.parts.get(name)) else {
                break;
            };
            all.push((part.at.clone(), part.on, None));
            next = part.parent.as_ref();
        }
    }
    all
}

/// What the work did to cameras that also others look through than who asked for it.
fn shared(work: &Work) -> Option<Shared> {
    let mut cameras = changed(work);
    if cameras.is_empty() {
        return None;
    }
    let project = &*work.project;
    let mut shots: Vec<(FilmId, &Order, ShotId, PlacementId, bool)> = Vec::new();
    for (id, (film, shot)) in &project.shots {
        let was = work
            .before()
            .iter()
            .find(|(at, _)| at == &Place::Shot(*film, *id));
        let was = match was {
            // A shot that was not there before is as it should be.
            Some((_, None)) => continue,
            Some((_, Some(was))) => {
                let camera = was.get("camera").and_then(|camera| camera.is.text());
                camera.and_then(PlacementId::parse)
            }
            None => shot.camera,
        };
        // One that lost its camera was taken with it until now.
        let camera = shot.camera.or(was);
        if let Some(camera) = camera.filter(|camera| cameras.contains(camera)) {
            shots.push((*film, &shot.order, *id, camera, shot.camera.is_some()));
        }
    }
    let seen = |id: ShotId| work.seen == Some(id);
    cameras.retain(|camera| {
        let its = || shots.iter().filter(|one| one.3 == *camera);
        // Whoever changes a camera of a shot that is not on screen meant that one, when it is the
        // only one.
        its().count() > 1
    });
    shots.retain(|one| cameras.contains(&one.3));
    if shots.is_empty() {
        return None;
    }
    let own = shots.iter().any(|one| seen(one.2) && one.4);
    kino_math::sort_by(&mut shots, |a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    let shots = shots.into_iter().map(|one| one.2).collect();
    Some(Shared {
        cameras,
        shots,
        own,
    })
}

/// Why it is not done.
fn refused(work: &Work, shared: Shared) -> Refusal {
    let project = &*work.project;
    let numbers = shared.shots.iter().take(5);
    let numbers = numbers.filter_map(|id| Some(&*project.shots.get(id)?.1.number));
    let numbers: Vec<&str> = numbers.collect();
    let more = shared.shots.len().saturating_sub(numbers.len());
    let more = match more {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let name = |id: &PlacementId| {
        let entity = project.placements.get(id)?.1.entity;
        Some(project.entities.get(&entity)?.name.clone())
    };
    let camera = match &shared.cameras[..] {
        [one] => name(one).map_or("the same camera".into(), |name| format!("\"{name}\"")),
        _ => "the same cameras".into(),
    };
    let numbers = numbers.join(", ");
    let say = format!("the shots {numbers}{more} are all taken with {camera}");
    let fix = match shared.own {
        true => {
            "say \"scope\":\"all\" for all of them, or \"thisShot\" with a \"seed\" for the one on screen"
        }
        false => "say \"scope\":\"all\" for all of them",
    };
    let refusal = Refusal::new(Code::SharedCamera, say).fix(fix);
    Refusal {
        shared: Some(Box::new(shared)),
        ..refusal
    }
}

/// Runs a command. When it changes a camera that several shots are taken with, it says so instead,
/// unless the envelope says how far it goes.
pub fn run_asked(work: &mut Work, envelope: &Envelope) -> Done {
    let did = |work: &mut Work, args: &Json| run(work, &envelope.name, args.clone());
    work.cameras = Some(Vec::new());
    did(work, &envelope.args)?;
    // Nothing is left to choose when the camera was meant, or the time of all that is in the scene.
    let all = ["camera.forkForShot", "scene.insertTime", "scene.removeTime"];
    if envelope.scope == Some(Scope::All) || all.contains(&&*envelope.name) {
        return Ok(());
    }
    let Some(shared) = shared(work) else {
        return Ok(());
    };
    // Nobody is asked about what cannot be done anyway.
    work.check()?;
    let (Some(Scope::ThisShot), Some(shot)) = (envelope.scope, work.seen) else {
        return Err(refused(work, shared));
    };
    if !shared.own {
        let why = "the shot on screen is not taken with that camera";
        return Err(Refusal::bad(why).fix("say \"scope\":\"all\""));
    }
    let seed = envelope
        .seed
        .ok_or_else(|| Refusal::bad("a camera for this shot alone needs a \"seed\""))?;
    work.begin_again();
    let ids = fork(work, shot, seed)?;
    let mut args = envelope.args.clone();
    put_ids(&mut args, &ids);
    did(work, &args)?;
    match self::shared(work) {
        None => Ok(()),
        Some(_) => {
            let why = "it also changes cameras that the shot on screen is not taken with";
            Err(Refusal::bad(why).fix("change them one after another"))
        }
    }
}
