use std::time::Instant;

use kino_document::{Field, Place};
use kino_math::FrameRate;

use super::*;
use crate::tests::still::{apply, json, put, some_change};
use crate::tests::{BOX, Dice, World};

const RATE: FrameRate = FrameRate::new(24, 1).unwrap();

/// Whatever somebody does to a scene, each place of a trail is where the thing is when only that
/// moment is asked for, and nothing is left out that goes anywhere.
#[test]
fn every_place_is_where_it_is_at_that_moment() {
    let (mut dice, mut kept) = (Dice(56), Kept::default());
    let mut goes = 0;
    for _ in 0..12 {
        let World(mut project) = World::new();
        let scene = *project.scenes.keys().next().unwrap();
        for _ in 0..40 {
            let (_, all) = some_change(&project, scene, &mut dice);
            apply(&mut project, all);
            let now = Time::from_flicks(dice.below(1 << 32) as i64);

            // Only some at a time.
            let trails = loop {
                let trails = kept.trails(&project, (scene, RATE, now), &|_| true, 300);
                if trails.waiting == 0 {
                    break trails.clone();
                }
            };
            let frames = trails.frames.unwrap();
            let start = |id| Kept::default().whereabouts(&project, id, frames.time(0));
            for _ in 0..8 {
                let number = dice.below(frames.count as u64) as usize;
                for id in project.placements.keys() {
                    let is = Kept::default().whereabouts(&project, *id, frames.time(number));
                    let Ok(is) = is else { continue };
                    let trail = trails.all.iter().find(|(one, _)| one == id);
                    match trail.and_then(|(_, trail)| trail.as_ref()) {
                        Some(trail) => {
                            assert_eq!(trail[number], is.middle, "{id}");
                            goes += 1;
                        }
                        None => {
                            let far = start(*id).map(|was| length(subtract(was.middle, is.middle)));
                            assert!(far.is_err() || far.is_ok_and(|far| far <= STILL), "{id}");
                        }
                    }
                }
            }
        }
    }
    assert!(goes > 1000, "{goes}");
}

/// A hundred boxes that go somewhere, nine of them in the first one, and two things that are always
/// calculated.
fn hundred() -> World {
    let mut world = World::new();
    let points = [
        ([0.0; 3], Some(0.0)),
        ([5.0, 0.0, 2.0], Some(20.0)),
        ([9.0, 1.0, 0.0], Some(41.6)),
    ];
    world.moves(BOX, &points, None);
    let (id, scene) = (world.id(BOX), world.scene());
    let (is, motion) = (
        world.0.placements[&id].1.clone(),
        world.0.motions[&(scene, id)].clone(),
    );
    for n in 0..99 {
        let mut one = is.clone();
        one.id = PlacementId::new(n, [5; 10]);
        one.parent = (n % 10 == 9).then(|| json(&format!(r#"{{"placement":"{id}"}}"#)));
        world.0.motions.insert((scene, one.id), motion.clone());
        world.0.placements.insert(one.id, (scene, one));
    }
    world
}

#[test]
fn only_what_changed_is_looked_at_again() {
    let World(mut project) = hundred();
    let (scene, mut kept) = (*project.scenes.keys().next().unwrap(), Kept::default());
    let made = |kept: &mut Kept, project: &Project| {
        kept.trails_made = 0;
        let of = (scene, RATE, Time::default());
        let trails = kept.trails(project, of, &|_| true, usize::MAX);
        let frames = trails.frames.unwrap();
        assert_eq!((frames.first, frames.count, trails.waiting), (0, 999, 0));
        kept.trails_made
    };
    assert_eq!([(); 2].map(|()| made(&mut kept, &project)), [102, 0]);
    let mut nudge = |id: PlacementId| {
        let mut is = project.placements[&id].1.clone();
        is.at.k = [1.0, 0.0, 0.0];
        let at = Place::Placement(scene, id);
        let all = put(&project, at, Some(is.write()));
        apply(&mut project, all);
        made(&mut kept, &project)
    };
    assert_eq!(nudge(PlacementId::new(3, [5; 10])), 1);
    // Nine others are in the first one.
    let first = World::new().id(BOX);
    assert_eq!(nudge(first), 10);
}

/// `cargo test --release -p kino_evaluate a_hundred_trails -- --ignored --nocapture`
#[test]
#[ignore = "only says something without debug checks"]
#[allow(clippy::disallowed_methods)]
fn a_hundred_trails() {
    let World(project) = hundred();
    let (scene, mut kept) = (*project.scenes.keys().next().unwrap(), Kept::default());
    for _ in 0..2 {
        let start = Instant::now();
        let of = (scene, RATE, Time::default());
        let trails = kept.trails(&project, of, &|_| true, usize::MAX);
        let (all, frames) = (trails.all.len(), trails.frames.unwrap());
        println!(
            "{all} trails of {} places: {:?}",
            frames.count,
            start.elapsed()
        );
    }
}
