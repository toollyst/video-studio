//! What is left out of a picture, because nobody would see it there, is missed by nobody.

use std::sync::Arc;

use kino_frame::{Cone, Flat, Lamp, Light, MeshKey, Moment, Thing};
use kino_gpu::{Picture, wgpu};
use kino_math::{Mat3, Quat};
use kino_mesh::{ball, block};

use crate::by_hand::Dice;
use crate::tests::{Scene, boxes};
use crate::{Quality, Report, ScenePass};

fn turned(dice: &mut Dice) -> Mat3 {
    let around = [0; 3].map(|_| dice.between(-1.0, 1.0));
    let turn = Quat::about(around, dice.between(-180.0, 180.0));
    turn.and_then(Quat::to_mat3).unwrap_or_default()
}

/// Forty things of any size all around the middle, some of them long, thin or mirrored. A few are
/// so large that much is hidden behind them.
fn things(dice: &mut Dice, moment: &mut Moment) {
    let like = moment.things[0].clone();
    let all = (0..40).map(|number| {
        let mut one: Thing = like.clone();
        one.number = number;
        let large = if number < 4 { 8.0 } else { 1.0 };
        let is_box = number < 4 || dice.between(0.0, 1.0) < 0.5;
        one.mesh = MeshKey(if is_box { 1 } else { 2 });
        one.place.at = [0; 3].map(|_| dice.between(-12.0, 12.0));
        one.surface.base_color = [0; 3].map(|_| dice.between(0.05, 0.9) as f32);
        one.shadow = dice.between(0.0, 1.0) < 0.8;
        let mut turn = turned(dice);
        for column in &mut turn.0 {
            let large = large * dice.between(-2.0, 2.0).exp2() as f32;
            let large = if dice.between(0.0, 1.0) < 0.1 {
                -large
            } else {
                large
            };
            *column = column.map(|x| x * large);
        }
        one.place.turn = turn;
        one
    });
    let (still, moving) = all.partition(|one| one.number % 3 > 0);
    (moment.still, moment.things) = (Arc::new(still), moving);
}

#[test]
fn a_picture_is_the_same_without_what_it_does_not_show() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.1.put(&scene.0, MeshKey(2), &ball(0.5, 64, 32));
    scene.1.put(&scene.0, MeshKey(3), &block([0.0, 1.0, 1.0]));
    let (mut dice, mut differs) = (Dice(83), Vec::new());
    let (mut unseen, mut hidden, mut all) = (0, 0, 0);
    for world in 0..50 {
        let mut moment = boxes();
        things(&mut dice, &mut moment);
        for light in &mut moment.lights {
            if let Light::Sun { shadows, .. } = light {
                *shadows = world % 5 == 0;
            }
        }
        // Some look at the same moment several times, each time from a little beside.
        let samples = if world % 4 == 1 { 4 } else { 1 };
        scene.2.set_quality(Quality {
            samples,
            ..Quality::default()
        });
        for look in 0..20 {
            let camera = &mut moment.camera;
            camera.place.at = [0; 3].map(|_| dice.between(-9.0, 9.0));
            camera.place.turn = turned(&mut dice);
            camera.flat = (look % 10 == 9).then(|| Flat {
                // The second one looks straight at it.
                toward: match look {
                    9 => [0.0, 1.0, 0.0],
                    _ => camera.place.turn.columns()[2],
                },
                first: 40.0,
                last: -40.0,
                across: 12.0,
            });
            // Every third looks past what is straight ahead.
            let aside = if look % 3 == 2 { 1.0 } else { 0.0 };
            camera.shift = [0; 2].map(|_| dice.between(-1.0, 1.0) * aside);
            scene.2.set_nth(look % 3);
            scene.2.leaves_out = false;
            let whole = scene.draw(&moment);
            assert_eq!(scene.2.report().unseen, 0);
            let before = scene.2.report().triangles;
            scene.2.leaves_out = true;
            scene.2.hides_from = 0;
            differs.extend(differ(&scene.draw(&moment).0, &whole.0).map(|by| (world, look, by)));
            let report = told(&scene);
            hidden += report.hidden;
            assert!(report.triangles <= before);
            unseen += report.unseen;
            all += report.moving + report.still;
        }
    }
    assert_eq!(differs, []);
    // A camera sees less than half of what is all around it.
    assert!(unseen * 2 > all, "{unseen} of {all}");
    assert!(hidden * 50 > all, "{hidden} of {all}");
}

/// How many points differ, and how much at most.
fn differ(a: &[[u8; 4]], b: &[[u8; 4]]) -> Option<(usize, u8)> {
    let by = |(a, b): (&[u8; 4], &[u8; 4])| {
        let by = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
        by.max().filter(|by| *by > 0)
    };
    let all: Vec<u8> = a.iter().zip(b).filter_map(by).collect();
    all.iter().max().map(|most| (all.len(), *most))
}

/// What the last picture took, when the card has told all of it.
fn told(scene: &Scene) -> Report {
    scene
        .0
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    scene.2.report()
}

/// Bricks with thin gaps between them, and very much behind them.
#[test]
fn what_is_behind_a_wall_is_not_drawn() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.1.put(&scene.0, MeshKey(2), &ball(0.2, 16, 8));
    scene.1.put(&scene.0, MeshKey(4), &block([0.999; 3]));
    let mut moment = boxes();
    let like = moment.things[0].clone();
    let one = |number: u32, mesh: u64, at: [f64; 3]| {
        let mut one = like.clone();
        (one.number, one.mesh, one.place.at) = (number, MeshKey(mesh), at);
        one
    };
    let mut dice = Dice(7);
    let mut still = Vec::new();
    for number in 0..5000 {
        let [x, y] = [0; 2].map(|_| dice.between(-3.0, 3.0));
        still.push(one(number, 2, [x, y, dice.between(-30.0, -8.0)]));
    }
    for number in 0..400 {
        let [x, y] = [number % 20, number / 20].map(|x| f64::from(x) - 9.5);
        still.push(one(5000 + number, 4, [x, y, -5.0]));
    }
    moment.camera.place.at = [0.0; 3];
    moment.camera.place.turn = Mat3::default();
    (moment.things, moment.still) = (Vec::new(), Arc::new(still));
    for samples in [1, 4] {
        scene.2.set_quality(Quality {
            samples,
            ..Quality::default()
        });
        scene.2.leaves_out = false;
        let whole = scene.draw(&moment);
        let before = told(&scene).triangles;
        scene.2.leaves_out = true;
        assert_eq!(differ(&scene.draw(&moment).0, &whole.0), None);
        let now = told(&scene);
        assert!(now.hidden >= 5000, "{now:?}");
        assert!(now.triangles * 10 < before, "{now:?} of {before}");
    }
}

/// A floor with many boxes on it that stand still, a few that move, a sun, and two lamps.
fn street() -> Option<(Scene, Moment)> {
    let mut scene = Scene::new()?;
    scene.1.put(&scene.0, MeshKey(2), &block([80.0, 0.2, 80.0]));
    let mut moment = boxes();
    let like = moment.things[0].clone();
    let mut dice = Dice(5);
    let at = |number: u32, mesh: u64, at: [f64; 3]| {
        let mut one = like.clone();
        (one.number, one.mesh, one.place.at) = (number, MeshKey(mesh), at);
        one
    };
    let mut still = vec![at(0, 2, [0.0, -1.1, 0.0])];
    for number in 1..200 {
        let [x, z] = [0; 2].map(|_| dice.between(-20.0, 20.0));
        still.push(at(number, 1, [x, -0.65, z]));
    }
    moment.things = (200..203)
        .map(|number| at(number, 1, [f64::from(number) - 201.0, 0.3, -4.0]))
        .collect();
    moment.still = Arc::new(still);
    for (x, cone) in [(-3.0, None), (3.0, Some([0.0, -1.0, 0.0]))] {
        moment.lights.push(Light::Lamp(Lamp {
            at: [x, 2.5, -6.0],
            candela: 4000.0,
            shadows: true,
            cone: cone.map(|toward| Cone {
                toward,
                cos: [0.8, 0.7],
            }),
            color: [1.0; 3],
            size: 0.05,
            blurs: 1.0,
            aside: [0.0; 3],
            reach: None,
        }));
    }
    Some((scene, moment))
}

/// The same with everything new, as if nothing was drawn before.
fn afresh(scene: &Scene, moment: &Moment) -> Vec<[u8; 4]> {
    let Scene(gpu, meshes, _, pictures) = scene;
    let mut pass = ScenePass::new(gpu, Picture::FORMAT);
    let picture = gpu.picture(128, 128, |view| {
        pass.draw(gpu, view, moment, meshes, pictures);
    });
    let picture = pollster::block_on(picture).unwrap();
    picture.rgba.as_chunks::<4>().0.to_vec()
}

/// While a camera only turns, what stands still is drawn for a light when another part of the
/// world is looked at, and never without that.
#[test]
fn shadows_of_what_stands_still_are_kept() {
    let Some((mut scene, mut moment)) = street() else {
        return;
    };
    let mut before = Vec::new();
    let (mut drawn, mut slices) = (0, 0);
    for n in 0..100 {
        let turn = Quat::about([0.0, 1.0, 0.0], f64::from(n) * 0.003);
        moment.camera.place.turn = turn.and_then(Quat::to_mat3).unwrap();
        moment.things[0].place.at[1] = f64::from(n % 10) * 0.05;
        let (picture, _) = scene.draw(&moment);
        let now = scene.2.plan.printed();
        let new = now
            .iter()
            .filter(|one| one.1 != 0 && !before.contains(*one));
        let report = scene.2.report();
        if n > 0 {
            assert_eq!(report.shadows, new.count() as u64, "{n}");
            drawn += report.shadows;
            slices += now.len();
        }
        if n % 10 == 7 {
            assert!(picture == afresh(&scene, &moment), "{n}");
        }
        before = now;
    }
    assert!(
        slices > 500 && drawn * 10 < slices as u64,
        "{drawn} {slices}"
    );
}

/// Whatever happened before, a shadow is where its thing is now. That is so for pictures in any
/// order as well.
#[test]
fn no_shadow_is_from_before() {
    let Some((mut scene, moment)) = street() else {
        return;
    };
    let mut dice = Dice(31);
    let mut moments = Vec::new();
    for step in 0..24 {
        let mut now = moment.clone();
        let mut still = now.still.to_vec();
        let mut whole = || dice.between(0.0, 1.0);
        for one in &mut still[1..4] {
            one.place.at = [whole() * 6.0 - 3.0, whole() * 2.0, -3.0 - whole() * 4.0];
        }
        if step % 4 == 1 {
            still.remove(2);
        }
        if step % 4 == 2 {
            still[3].shadow = false;
        }
        now.still = Arc::new(still);
        for one in &mut now.things {
            one.place.at[1] = whole();
        }
        if step % 6 == 5 {
            now.things.clear();
        }
        if step % 5 == 4 {
            now.lights.remove(1);
        }
        now.camera.place.at = [whole() * 3.0, whole(), whole() * 2.0];
        moments.push(now);
    }
    let wanted: Vec<_> = moments.iter().map(|one| afresh(&scene, one)).collect();
    for _ in 0..80 {
        let at = (dice.between(0.0, 24.0) as usize).min(23);
        assert!(scene.draw(&moments[at]).0 == wanted[at], "{at}");
    }
}
