use std::collections::{BTreeMap, BTreeSet};

use kino_document::{
    Field, Json, Motion, Override, Place, Placement, PlacementId, Project, SeedId, Step, Take,
    Value,
};
use kino_evaluate::{Kept, in_order};
use kino_math::{Time, add};

use super::line_up::Here;
use super::motion::{Rounding, carried, goes};
use super::set::{find_ids, put_ids};
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end, between, tidy};

/// So many at once are more than any scene needs, and fewer than what no computer can hold.
pub const MOST: i64 = 10_000;

define! {
    /// Puts these into their scene once more, or several times, with how they move, what is
    /// different only of them, also in one shot alone, and all that goes along with them. What
    /// they look at or follow among themselves is the new one then, and anything else is the same
    /// as before. The new ones are not pinned.
    Command "placement.duplicate" => duplicate, Edit, Quick,
        ["씬에서 복제", "Duplicate in the scene"] when ["placement", "here"],
    DuplicatePlacements {
        /// What there is once more then, all in one scene.
        placements: Vec<PlacementId>,
        /// How far away the new ones are in the world, in meters, at every moment. Without it
        /// they are right beside each other along x.
        by: Option<[f64; 3]> => ["[2,0,0]"],
        /// How often, from 1 to 10000. Each time it is as much further away. Without it once.
        times: Option<i64> => ["2"],
        /// The moment of the scene at which it is so far away. It only makes a difference when it
        /// goes along with something that turns, or for how far these reach. Without one the
        /// beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The ids of all that is new come from this.
        seed: SeedId = new,
    }
}

/// Something that is copied, as it is written down.
struct Source {
    is: Json,
    motion: Option<Json>,
    /// How far away the next one stands, as seen from what it goes along with. Nothing when it
    /// only goes along.
    way: Option<[f64; 3]>,
}

/// What is different of some of these in one shot.
struct InShot {
    at: Place,
    changes: Vec<Override>,
    /// With the number of the source each of them is about.
    its: Vec<(usize, Json)>,
}

fn duplicate(work: &mut Work, args: DuplicatePlacements) -> Done {
    let times = args.times.unwrap_or(1);
    if !(1..=MOST).contains(&times) {
        let why = format!("{times} more of them cannot be made at once");
        return Err(Refusal::range(why).fix(format!("\"times\" is from 1 to {MOST}")));
    }
    let these = &args.placements;
    let Some(here) = Here::of(work, these, args.t, args.film_t)? else {
        return Ok(());
    };
    let scene = here.scene;
    let by = match args.by {
        Some(by) => by,
        None => [wide(&here, work.project, these), 0.0, 0.0],
    };

    let project = &*work.project;
    let chosen: BTreeSet<PlacementId> = these.iter().copied().collect();
    // Each comes after what it goes along with.
    let mut all: Vec<PlacementId> = Vec::new();
    let mut taken = BTreeSet::new();
    let mut leads = BTreeSet::new();
    for id in in_order(project, scene) {
        let parent = project.placements[&id].1.parent.as_ref();
        let goes_along = parent.is_some_and(|parent| taken.contains(&parent.placement));
        if goes_along || chosen.contains(&id) {
            taken.insert(id);
            all.push(id);
        }
        if !goes_along && chosen.contains(&id) {
            leads.insert(id);
        }
    }
    let mut left = Vec::new();
    let mut kept = Kept::default();
    let (kept, seen) = kept.in_shot(project, here.shot);
    let sources = all.iter().enumerate().map(|(number, id)| {
        let motion = project.motions.get(&(scene, *id));
        let way = leads.contains(id).then(|| {
            // What follows one of these goes along with that, and is as far away as that is.
            let outside = motion.is_some_and(|motion| follows_others(motion, &taken));
            let free = match outside {
                true => here.free((kept, seen), *id),
                false => Ok(()),
            };
            if let Err(why) = free {
                left.push((number, why));
            }
            here.further((kept, seen), project, *id, by).map(|to| {
                let p = project.placements[id].1.at.p.fixed();
                let p = p.copied().unwrap_or_default();
                [0, 1, 2].map(|i| to[i] - p[i])
            })
        });
        let way = match way {
            Some(Err(why)) => {
                left.push((number, why));
                None
            }
            Some(Ok(way)) => Some(way),
            None => None,
        };
        Source {
            is: project.placements[id].1.write(),
            motion: motion.map(Field::write),
            way,
        }
    });
    let sources: Vec<Source> = sources.collect();
    let mut shots: Vec<InShot> = Vec::new();
    for (id, (film, shot)) in &project.shots {
        let its = shot.changes.iter().filter(|one| one.is_layer());
        let its = its.filter_map(|one| {
            let on = one.on.as_ref()?.placement?;
            let number = all.iter().position(|id| *id == on)?;
            Some((number, one.write()))
        });
        let its: Vec<_> = its.collect();
        if !its.is_empty() {
            shots.push(InShot {
                at: Place::Shot(*film, *id),
                changes: shot.changes.clone(),
                its,
            });
        }
    }

    let here = project.placements.values().filter(|(at, _)| *at == scene);
    let mut order = at_the_end(here.map(|(_, one)| &one.order))?;
    let mut count = 0;
    for time in 1..=times {
        let mut ids = BTreeMap::new();
        let mut find = |json: &Json| {
            find_ids(Some(json), &mut |id| {
                count += 1;
                ids.insert(id.to_string(), args.seed.nth(count, &id[..2]));
            });
        };
        for source in &sources {
            find(&source.is);
            source.motion.iter().for_each(&mut find);
        }
        shots
            .iter()
            .flat_map(|shot| &shot.its)
            .for_each(|(_, one)| find(one));
        let new = |json: &Json| {
            let mut json = json.clone();
            put_ids(&mut json, &ids);
            json
        };
        let ways = sources.iter().map(|source| {
            let way = source.way?;
            Some(way.map(|x| x * time as f64))
        });
        let ways: Vec<_> = ways.collect();
        for (number, (source, way)) in sources.iter().zip(&ways).enumerate() {
            let mut one: Placement = new(&source.is).to()?;
            one.order = order.clone();
            order = between(Some(&order), None)?;
            one.pinned = false;
            let mut motion: Option<Motion> = source
                .motion
                .as_ref()
                .map(|motion| new(motion).to())
                .transpose()?;
            if let (Some(way), Value::Fixed(p)) = (way, &mut one.at.p) {
                let was = *p;
                *p = tidy(add(was, *way));
                if goes(motion.as_ref(), false)
                    && let Some(motion) = &mut motion
                {
                    shift(&mut motion.takes, *way, was)?;
                }
            }
            let id = one.id;
            work.create(Place::Placement(scene, id), &one)?;
            if let Some(motion) = motion {
                work.create(Place::Motion(scene, id), &motion)?;
            }
            for (_, why) in left.iter().filter(|(of, _)| *of == number) {
                work.left(id, "path", why.clone());
            }
        }
        for shot in &mut shots {
            for (number, one) in &shot.its {
                let mut one: Override = new(one).to()?;
                if let Some(way) = ways[*number] {
                    in_shot(&mut one, way)?;
                }
                shot.changes.push(one);
            }
        }
    }
    for shot in shots {
        work.set(shot.at, &[Step::Field("changes")], &shot.changes)?;
    }
    Ok(())
}

/// How wide all of these are together along x. What has no width is a meter away.
fn wide(here: &Here, project: &Project, these: &[PlacementId]) -> f64 {
    let all = here.boxes(project, these);
    let all = all.into_iter().filter_map(|(_, is)| is.ok());
    let all = all.map(|[least, most]| [least[0], most[0]]);
    let all = all.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
    all.map(|[from, to]| to - from)
        .filter(|far| *far > 1e-6)
        .unwrap_or(1.0)
}

/// Whether something goes after another thing that is not one of these.
fn follows_others(motion: &Motion, these: &BTreeSet<PlacementId>) -> bool {
    let layers = motion.takes.iter().flat_map(|take| &take.layers);
    let mut targets = layers
        .filter_map(|layer| layer.position.as_ref())
        .flat_map(|is| {
            let spans = is.spans.iter().filter_map(|span| span.follow.as_ref());
            is.follow.iter().chain(spans)
        })
        .filter_map(|follow| follow.target.placement);
    targets.any(|target| !these.contains(&target))
}

/// All places in these go so much further.
fn shift(takes: &mut [Take], way: [f64; 3], stands: [f64; 3]) -> Done {
    let to = |p| add(p, way);
    let rounding = Rounding {
        round: tidy,
        same: 1e-5,
        longer: 1.0,
        shifts: true,
        stands: [stands, to(stands)],
    };
    carried(takes, &to, &rounding)
}

/// The same with a layer that something has in one shot alone.
fn in_shot(one: &mut Override, way: [f64; 3]) -> Done {
    let Some(value) = &one.value else {
        return Ok(());
    };
    // One that this version cannot read does nothing either.
    let Ok(layer) = value.clone().to() else {
        return Ok(());
    };
    let mut takes = [Take {
        layers: vec![layer],
        ..Take::default()
    }];
    shift(&mut takes, way, [0.0; 3])?;
    one.value = Some(takes[0].layers[0].write());
    Ok(())
}
