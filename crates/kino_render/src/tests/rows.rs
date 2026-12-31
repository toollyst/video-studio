use std::sync::Arc;

use kino_frame::{Light, MeshKey, Moment, Thing};
use kino_gpu::{Picture, wgpu};
use kino_math::{Mat3, cos, sin};
use kino_mesh::{ball, block};

use crate::tests::{Scene, boxes};
use crate::{Report, ScenePass, Skipped};

/// Things in rows on the ground before a camera that looks a little down, all standing still.
fn field(count: u32) -> Option<(Scene, Moment)> {
    let mut scene = Scene::new()?;
    let meshes = &mut scene.1;
    meshes.put(&scene.0, MeshKey(2), &ball(0.35, 12, 8));
    for n in 3..44_u64 {
        let side = 0.3 + n as f32 * 0.01;
        meshes.put(&scene.0, MeshKey(n), &block([side; 3]));
    }
    let mut moment = boxes();
    let one = moment.things.remove(0);
    let wide = kino_math::sqrt(f64::from(count) / 2.0).ceil();
    let all = (0..count).map(|n| {
        let mut one = one.clone();
        one.number = n;
        one.mesh = MeshKey(u64::from(n % 41) + 3);
        let (across, deep) = (f64::from(n) % wide, (f64::from(n) / wide).floor());
        one.place.at = [(across - wide / 2.0) * 0.9, -1.0, -3.0 - deep * 0.9];
        one.surface.base_color = [0.2 + (n % 7) as f32 * 0.1, 0.5, 0.3];
        one
    });
    moment.still = Arc::new(all.collect());
    moment.things = Vec::new();
    Some((scene, moment))
}

/// The same without any shadow.
fn without(mut moment: Moment) -> Moment {
    for light in &mut moment.lights {
        if let Light::Sun { shadows, .. } = light {
            *shadows = false;
        }
    }
    moment
}

fn report(scene: &mut Scene, moment: &Moment) -> Report {
    scene.draw(moment);
    scene.2.report()
}

/// The same scene with everything that is new, as if nothing was drawn before.
fn afresh(scene: &Scene, moment: &Moment) -> (Vec<[u8; 4]>, Skipped) {
    let Scene(gpu, meshes, _, pictures) = scene;
    let mut pass = ScenePass::new(gpu, Picture::FORMAT);
    let mut skipped = Skipped::default();
    let picture = gpu.picture(128, 128, |view: &wgpu::TextureView| {
        skipped = pass.draw(gpu, view, moment, meshes, pictures);
    });
    let picture = pollster::block_on(picture).unwrap();
    (picture.rgba.as_chunks::<4>().0.to_vec(), skipped)
}

/// How many points differ by more than so much.
fn differ(a: &[[u8; 4]], b: &[[u8; 4]], more: u8) -> usize {
    let far = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > more);
    a.iter().zip(b).filter(|both| far(*both)).count()
}

/// Only where the zones are goes to the card again, and a shape is drawn once however often it
/// stands there.
#[test]
fn what_stands_still_goes_to_the_card_once() {
    let Some((mut scene, moment)) = field(10_000) else {
        return;
    };
    // To find out what is hidden takes more, but that is another matter.
    scene.2.hides_from = u64::MAX;
    let mut moment = without(moment);
    let mut none = moment.clone();
    none.still = Arc::default();
    none.things = vec![moment.still[0].clone()];
    none.things[0].place.at = [0.0, 0.0, -5.0];
    let first = report(&mut scene, &moment);
    assert!(first.uploaded > 10_000 * 176, "{first:?}");
    assert_eq!((first.moving, first.still), (0, 10_000));
    assert!(first.draws <= 41, "{first:?}");
    // The nearest ones at both sides are not in the picture.
    assert!(first.unseen > 1000 && first.unseen < 5000, "{first:?}");
    assert_eq!(first.triangles, (10_000 - first.unseen) * 12);

    let mut other = Scene::new().unwrap();
    other.1.put(&other.0, MeshKey(3), &block([0.33; 3]));
    let base = report(&mut other, &none).uploaded;
    let mut zones: Vec<_> = (moment.still.iter())
        .map(|one| one.place.at.map(|x| (x / 64.0).round() as i64))
        .collect();
    zones.sort_unstable();
    zones.dedup();
    for n in 1..4 {
        moment.camera.place.at[0] = f64::from(n) * 0.1;
        let next = report(&mut scene, &moment);
        // The one of the other needs a row, a zone and a place in the order. Which ones are drawn
        // is another one here, and that is four bytes for each.
        let usual = base - 176 - 4 + zones.len() as u64 * 16;
        assert!(next.uploaded >= usual && next.uploaded <= usual + 40_000);
        assert_eq!(report(&mut scene, &moment).uploaded, usual);
    }
}

#[test]
fn only_the_one_that_changed_goes_there_again() {
    let Some((mut scene, moment)) = field(10_000) else {
        return;
    };
    let mut moment = without(moment);
    scene.draw(&moment);
    let usual = report(&mut scene, &moment).uploaded;
    let mut last = 0;
    for step in 0..6 {
        let mut all = moment.still.to_vec();
        match step {
            0 => all[5000].place.at[1] += 0.3,
            1 => all[20].surface.base_color = [1.0, 0.0, 0.0],
            // It moves from here on, and stands again.
            2 => moment.things.push(all.remove(300)),
            3 => all.insert(300, moment.things.remove(0)),
            4 => _ = all.remove(9000),
            _ => {}
        }
        moment.still = Arc::new(all);
        let is = report(&mut scene, &moment);
        // When there is one more or less, the order goes there as well: four bytes for each.
        let order = if (2..5).contains(&step) { 40_000 } else { 0 };
        assert!(
            is.uploaded <= usual + order + 1000,
            "{step}: {is:?} {usual}"
        );
        last = is.still;
    }
    assert_eq!(last, 9_999);
}

/// However things are split into those that stand and those that may move, however often that
/// changes, and whatever was there before, the picture is the one that a new pass draws.
#[test]
fn what_is_kept_is_as_good_as_new() {
    let Some((mut scene, mut moment)) = field(60) else {
        return;
    };
    let mut dice = 7_u64;
    let mut roll = |most: usize| {
        dice = dice
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (dice >> 33) as usize % most
    };
    let mut others = Vec::new();
    for step in 0..60 {
        let mut still = moment.still.to_vec();
        for _ in 0..roll(4) {
            let to: &mut Vec<Thing> = if roll(3) == 0 {
                &mut moment.things
            } else {
                &mut still
            };
            if to.is_empty() {
                continue;
            }
            let at = roll(to.len());
            match roll(5) {
                0 => to[at].place.at[0] += 0.4,
                1 => {
                    let angle = roll(6) as f64;
                    let [s, c] = [sin(angle) as f32, cos(angle) as f32];
                    to[at].place.turn = Mat3([[c, 0.0, -s], [0.0, 1.5, 0.0], [s, 0.0, c]]);
                }
                2 => to[at].seen = !to[at].seen,
                3 => to[at].mesh = MeshKey(2 + roll(20) as u64),
                _ => {
                    let one = to.remove(at);
                    let from_still = still.len() + moment.things.len();
                    let other = if from_still % 2 == 0 {
                        &mut still
                    } else {
                        &mut moment.things
                    };
                    other.push(one);
                    other.sort_by_key(|one| one.number);
                }
            }
        }
        if step % 20 == 19 {
            // Now and then it is elsewhere, or another scene is drawn in between.
            for one in &mut still {
                one.place.at[2] -= 70.0 * f64::from(step % 3 - 1);
            }
            others.push(moment.clone());
            for other in &others {
                assert_eq!(scene.draw(other), afresh(&scene, other));
            }
        }
        moment.still = Arc::new(still);
        moment.camera.place.at[1] = roll(10) as f64 * 0.1;
        let is = scene.draw(&moment);
        // To begin anew takes long on some cards.
        if step % 3 == 0 {
            assert_eq!(is, afresh(&scene, &moment), "{step}");
        }

        let mut all = moment.clone();
        all.things = moment.all().cloned().collect();
        all.still = Arc::default();
        let (moves, skipped) = scene.draw(&all);
        let (split, also) = scene.draw(&moment);
        assert_eq!(skipped, also);
        assert!(
            differ(&moves, &split, 1) <= 6,
            "{step}: {}",
            differ(&moves, &split, 1)
        );
    }
}

/// As a camera goes slowly past, 500 km away looks like here. The points of what a sun sees lie
/// another way there, so this is without shadows.
#[test]
fn far_away_nothing_shakes() {
    let Some((mut scene, moment)) = field(200) else {
        return;
    };
    let moment = without(moment);
    let far = [500_000.0, 120.0, -312_500.0];
    let mut there = moment.clone();
    let moved = moment.still.iter().cloned().map(|mut one| {
        for (x, more) in one.place.at.iter_mut().zip(far) {
            *x += more;
        }
        one
    });
    there.still = Arc::new(moved.collect());
    let mut here = moment;
    for n in 0..10 {
        let at = [f64::from(n) * 0.0013, 0.0, 0.0];
        here.camera.place.at = at;
        there.camera.place.at = [0, 1, 2].map(|i| at[i] + far[i]);
        let (a, b) = (scene.draw(&here).0, scene.draw(&there).0);
        // Some points at edges can go to either side. With numbers that are only as exact as those
        // of a card there are up to hundreds.
        assert!(differ(&a, &b, 1) <= 40, "{n}: {}", differ(&a, &b, 1));
    }
}
