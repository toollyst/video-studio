//! What is left out of a picture, because nobody would see it there, is missed by nobody.

use std::sync::Arc;

use kino_frame::{Flat, Light, MeshKey, Moment, Thing};
use kino_math::{Mat3, Quat};
use kino_mesh::{ball, block};

use crate::Quality;
use crate::by_hand::Dice;
use crate::tests::{Scene, boxes};

fn turned(dice: &mut Dice) -> Mat3 {
    let around = [0; 3].map(|_| dice.between(-1.0, 1.0));
    let turn = Quat::about(around, dice.between(-180.0, 180.0));
    turn.and_then(Quat::to_mat3).unwrap_or_default()
}

/// Forty things of any size all around the middle, some of them long, thin or mirrored.
fn things(dice: &mut Dice, moment: &mut Moment) {
    let like = moment.things[0].clone();
    let all = (0..40).map(|number| {
        let mut one: Thing = like.clone();
        one.number = number;
        one.mesh = MeshKey(if dice.between(0.0, 1.0) < 0.5 { 1 } else { 2 });
        one.place.at = [0; 3].map(|_| dice.between(-12.0, 12.0));
        one.surface.base_color = [0; 3].map(|_| dice.between(0.05, 0.9) as f32);
        one.shadow = dice.between(0.0, 1.0) < 0.8;
        let mut turn = turned(dice);
        for column in &mut turn.0 {
            let large = dice.between(-2.0, 2.0).exp2() as f32;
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
    scene.1.put(&scene.0, MeshKey(2), &ball(0.5, 16, 8));
    scene.1.put(&scene.0, MeshKey(3), &block([0.0, 1.0, 1.0]));
    let (mut dice, mut unseen, mut all) = (Dice(83), 0, 0);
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
        scene.2.set_quality(Quality { samples, ways: 0 });
        for look in 0..20 {
            let camera = &mut moment.camera;
            camera.place.at = [0; 3].map(|_| dice.between(-9.0, 9.0));
            camera.place.turn = turned(&mut dice);
            camera.flat = (look % 10 == 9).then(|| Flat {
                toward: [0.0, 1.0, 0.0],
                first: 40.0,
                last: -40.0,
                across: 12.0,
            });
            scene.2.set_nth(look % 3);
            scene.2.leaves_out = false;
            let whole = scene.draw(&moment);
            assert_eq!(scene.2.report().unseen, 0);
            let before = scene.2.report().triangles;
            scene.2.leaves_out = true;
            assert!(scene.draw(&moment) == whole, "{world} {look}");
            let report = scene.2.report();
            assert!(report.triangles <= before);
            unseen += report.unseen;
            all += report.moving + report.still;
        }
    }
    // A camera sees less than half of what is all around it.
    assert!(unseen * 2 > all, "{unseen} of {all}");
}
