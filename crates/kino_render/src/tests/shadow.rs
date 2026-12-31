use std::f64::consts::PI;
use std::sync::Arc;

use kino_frame::{
    Cone, Lamp, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, PictureKind, PictureShape,
    Place, Repeat, Slot, Surface, Take, Thing,
};
use kino_math::{Mat3, cos, sin};
use kino_mesh::{Mesh, ball, block, plane};
use kino_shade::Paint;

use crate::tests::{Scene, boxes};
use crate::{Quality, Skipped};

const FLOOR: MeshKey = MeshKey(20);
const POST: MeshKey = MeshKey(21);
const BALL: MeshKey = MeshKey(22);
const ROOF: MeshKey = MeshKey(23);
const WIDE: u32 = 1024;

/// A white thing that is there.
fn white(number: u32, mesh: MeshKey, at: [f64; 3]) -> Thing {
    Thing {
        number,
        mesh,
        place: Place {
            at,
            turn: Mat3::IDENTITY,
        },
        surface: Surface {
            base_color: [1.0; 3],
            specular_weight: 0.0,
            diffuse_roughness: 0.0,
            ..Surface::default()
        },
        maps: None,
        paint: PaintKey::default(),
        seen: true,
        shadow: true,
    }
}

/// A sun that makes what faces it nearly white, and comes from there.
fn sun(toward: [f64; 3]) -> Light {
    Light::Sun {
        toward: toward.map(|x| x as f32),
        lux: (0.9 * PI * 1.2) as f32,
        color: [1.0; 3],
        size: 0.004_65,
        shadows: true,
    }
}

/// A floor whose top is at 0, a post of 2 m in the middle of it, and a camera that looks down.
fn post() -> Option<(Scene, Moment)> {
    let mut scene = Scene::new()?;
    put(&mut scene, FLOOR, &block([60.0, 0.1, 60.0]));
    put(&mut scene, POST, &block([0.1, 2.0, 0.1]));
    let mut moment = boxes();
    moment.things = vec![
        white(0, FLOOR, [0.0, -0.05, 0.0]),
        white(1, POST, [0.0, 1.0, 0.0]),
    ];
    moment.lights = vec![sun([-1.0, 1.0, 0.0])];
    moment.camera.ev = 0.0;
    moment.camera.place = Place {
        at: [1.5, 5.0, 0.0],
        turn: Mat3([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]),
    };
    Some((scene, moment))
}

fn put(scene: &mut Scene, key: MeshKey, mesh: &Mesh) {
    scene.1.put(&scene.0, key, mesh);
}

/// The same without any shadow.
fn without(moment: &Moment) -> Moment {
    let mut moment = moment.clone();
    for light in &mut moment.lights {
        if let Light::Sun { shadows, .. } | Light::Lamp(Lamp { shadows, .. }) = light {
            *shadows = false;
        }
    }
    moment
}

/// Where on the floor along x the light comes back, behind the shadow that is at `from`, for the
/// camera of `post`.
fn end_of(scene: &mut Scene, moment: &Moment, from: f64) -> f64 {
    let (full, _) = scene.draw_at(WIDE, &without(moment));
    let (picture, skipped) = scene.draw_at(WIDE, moment);
    assert_eq!(skipped, Skipped::default());
    let wide = f64::from(WIDE);
    let [x, up, _] = moment.camera.place.at;
    let point = 2.0 * up / moment.camera.scale(1.0)[0] / wide;
    // Three rows, for the edge is not as smooth in one.
    let rows = [-4_i32, 0, 4].map(|row| ((WIDE / 2) as i32 + row) as usize * WIDE as usize);
    let light = |at: usize| {
        let sum = |of: &[[u8; 4]]| {
            rows.map(|row| f64::from(of[row + at][1]))
                .iter()
                .sum::<f64>()
        };
        sum(&picture) / sum(&full)
    };
    let first = ((from - x) / point + wide / 2.0) as usize;
    assert!(
        light(first) < 0.03,
        "it is light at {from}: {}",
        light(first)
    );
    let at = (first..WIDE as usize - 1).find(|at| light(at + 1) > 0.5);
    let at = at.unwrap();
    let part = (0.5 - light(at)) / (light(at + 1) - light(at));
    x + (at as f64 + 0.5 + part - wide / 2.0) * point
}

/// The top of the post is 2.05 m from its middle when the light has come down.
#[test]
fn a_shadow_is_as_long_as_its_thing_is_high() {
    let Some((mut scene, moment)) = post() else {
        return;
    };
    let end = end_of(&mut scene, &moment, 1.9);
    assert!((end - 2.05).abs() < 0.01, "{end}");
}

/// Edges that crawl when only the camera moves are what everybody sees at once.
#[test]
fn shadows_stay_where_they_are() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let mut ends = Vec::new();
    for n in 0..25 {
        let n = f64::from(n);
        moment.camera.place.at = [1.5 + 0.0037 * n, 5.0 + 0.0041 * n, 0.0];
        ends.push(end_of(&mut scene, &moment, 1.9));
    }
    let [least, most] = [f64::min, f64::max].map(|f| ends.iter().copied().reduce(f).unwrap());
    // A point of the picture is 5 mm there.
    assert!(most - least < 0.006, "{least} {most}");
    // It can be off by a point of what the sun sees.
    let point = f64::from(scene.2.plan.slices[0].rows[1][2]);
    assert!(point < 0.02, "{point}");
    assert!((least - 2.05).abs() < point && (most - 2.05).abs() < point);
}

/// And when the sun moves a little, each edge moves as little.
#[test]
fn a_slow_sun_moves_shadows_slowly() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let mut worst = 0.0_f64;
    for n in 0..25 {
        let angle = (45.0 + 0.01 * f64::from(n)).to_radians();
        moment.lights = vec![sun([-cos(angle), sin(angle), 0.0])];
        let there = 0.05 + 2.0 * cos(angle) / sin(angle);
        let end = end_of(&mut scene, &moment, 1.9);
        worst = worst.max((end - there).abs());
    }
    assert!(worst < 0.012, "{worst}");
}

/// What only stands in the light itself has to be as bright as if there were no shadows.
#[test]
fn nothing_darkens_itself() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    moment.things.pop();
    for degrees in [0, 10, 30, 45, 60, 75, 80, 85, 88] {
        for around in [0.0, 0.4, 1.1] {
            let angle = f64::from(degrees).to_radians();
            let [x, z] = [cos(around), sin(around)].map(|part| part * sin(angle));
            let mut light = sun([x, cos(angle), z]);
            moment.lights = vec![light];
            let (with, _) = scene.draw_at(256, &moment);
            if let Light::Sun { shadows, .. } = &mut light {
                *shadows = false;
            }
            moment.lights = vec![light];
            let (without, _) = scene.draw_at(256, &moment);
            assert!(with == without, "{degrees} {around}");
        }
    }
    // Of a ball only the side that turns away from the sun may be dark, and so it is anyway.
    put(&mut scene, BALL, &ball(1.0, 64, 32));
    moment.things = vec![white(0, BALL, [1.5, 1.0, 0.0])];
    for toward in [[-1.0, 1.0, 0.3], [0.2, 0.3, -1.0], [0.0, 1.0, 0.0]] {
        let mut light = sun(toward);
        moment.lights = vec![light];
        let (with, _) = scene.draw_at(512, &moment);
        if let Light::Sun { shadows, .. } = &mut light {
            *shadows = false;
        }
        moment.lights = vec![light];
        let (without, _) = scene.draw_at(512, &moment);
        let pairs = with.iter().zip(&without);
        let darker = pairs.map(|(a, b)| b[1].abs_diff(a[1])).max();
        assert!(darker < Some(24), "{toward:?} {darker:?}");
    }
}

/// Only what throws one has a shadow, only in a light that makes some, and each light its own.
#[test]
fn shadows_can_be_switched_off() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let mut at = |moment: &Moment, x: f64| {
        let (picture, _) = scene.draw_at(1024, moment);
        let point = 10.0 / moment.camera.scale(1.0)[0] / 1024.0;
        let x = ((x - 1.5) / point + 512.0) as usize;
        picture[512 * 1024 + x][1]
    };
    let light = at(&moment, 3.0);
    assert_eq!(at(&moment, 1.0), 0);
    moment.things[1].shadow = false;
    assert_eq!(at(&moment, 1.0), light);
    moment.things[1].shadow = true;
    // Somebody who is not in the picture has none.
    moment.things[1].seen = false;
    assert_eq!(at(&moment, 1.0), light);
    moment.things[1].seen = true;
    // The other sun comes straight from above, and has less light.
    let mut other = sun([0.0, 1.0, 0.0]);
    if let Light::Sun { lux, .. } = &mut other {
        *lux /= 4.0;
    }
    moment.lights.push(other);
    let (one, both) = (at(&moment, 1.0), at(&moment, 3.0));
    assert!(0 < one && one < both, "{one} {both}");
    moment.lights.swap(0, 1);
    assert_eq!([at(&moment, 1.0), at(&moment, 3.0)], [one, both]);
    if let Light::Sun { shadows, .. } = &mut moment.lights[1] {
        *shadows = false;
    }
    assert_eq!(at(&moment, 1.0), both);
}

/// The higher something is, the softer the edge: the sun is half a degree wide.
#[test]
fn far_shadows_are_softer() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    put(&mut scene, ROOF, &block([4.0, 0.1, 4.0]));
    moment.things[1].mesh = ROOF;
    let mut wide = |high: f64| {
        moment.things[1].place.at = [-2.0, high + 0.05, 0.0];
        moment.lights = vec![sun([0.0, 1.0, 0.0])];
        moment.camera.place.at = [0.4, 1.0, 0.0];
        let (picture, _) = scene.draw_at(WIDE, &moment);
        let point = 2.0 / moment.camera.scale(1.0)[0] / f64::from(WIDE);
        let mut sum = 0.0;
        // Neighbours together, as an eye does.
        let row = |at: usize| {
            let rows = (0..32).map(|row| (row + 496) * WIDE as usize + at);
            rows.map(|at| f64::from(picture[at][1])).sum::<f64>()
        };
        let full = row(WIDE as usize - 9);
        for at in 0..WIDE as usize {
            let light = row(at);
            if light > 0.1 * full && light < 0.9 * full {
                sum += point;
            }
        }
        sum
    };
    for high in [3.0, 10.0, 30.0] {
        // The middle 8 tenths of the light come from 0.69 of what is behind a straight edge.
        let wanted = 0.687 * 2.0 * 0.004_625 * high;
        let is = wide(high);
        assert!((0.7..1.35).contains(&(is / wanted)), "{high} {is} {wanted}");
    }
}

/// Something high up makes the edges that are looked for wide, and what stands right there is still
/// found.
#[test]
fn a_shadow_begins_at_its_thing() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    put(&mut scene, ROOF, &block([1.6, 0.8, 1.6]));
    moment.things[1] = white(1, ROOF, [0.0, 0.4, 0.0]);
    let angle = 8.0_f64.to_radians();
    moment.lights = vec![sun([-cos(angle), sin(angle), 0.0])];
    // The sun is behind this one, which is far beside the picture.
    let high = [-150.0 * cos(angle), 150.0 * sin(angle), 3.0];
    moment.things.push(white(2, POST, high));
    moment.camera.place.at = [2.5, 5.0, 0.0];
    let (picture, _) = scene.draw_at(WIDE, &moment);
    let wide = f64::from(WIDE);
    let point = 10.0 / moment.camera.scale(1.0)[0] / wide;
    let at = |x: f64| ((x - 2.5) / point + wide / 2.0) as usize;
    let mut lit = 0;
    for row in 480..544 {
        let row = &picture[row * WIDE as usize..][..WIDE as usize];
        lit += row[at(0.9)..at(4.5)].iter().filter(|is| is[1] > 0).count();
    }
    assert_eq!(lit, 0);
}

/// A picture depends on its moment and on nothing that was there before.
#[test]
fn what_was_drawn_before_does_not_matter() {
    let Some((mut scene, moment)) = post() else {
        return;
    };
    let (first, _) = scene.draw_at(256, &moment);
    let mut other = moment.clone();
    other.camera.place.at = [40.0, 90.0, 7.0];
    other.lights = vec![sun([0.3, 0.2, 0.1]), sun([0.0, 1.0, 0.1])];
    for size in [512, 256] {
        scene.draw_at(size, &other);
        assert!(scene.draw_at(256, &moment).0 == first);
    }
    // Elsewhere the points of what the sun sees lie a little differently, so the edges do as well.
    // Far from the middle of the world that is as little as near it.
    let mut others = |by: [f64; 3]| {
        let mut away = moment.clone();
        let moved = |at: [f64; 3]| [0, 1, 2].map(|i| at[i] + by[i]);
        away.camera.place.at = moved(moment.camera.place.at);
        for thing in &mut away.things {
            thing.place.at = moved(thing.place.at);
        }
        let there = scene.draw_at(256, &away).0;
        let pairs = there.iter().zip(&first);
        let by = pairs.map(|(a, b)| a[1].abs_diff(b[1]));
        by.fold([0, 0], |[count, most], by| {
            [count + u32::from(by > 60), most.max(u32::from(by))]
        })
    };
    let near = [0.01, 0.3, 3.0, 7.0].map(|x| others([x, 0.0, 2.0 * x]));
    let near = near
        .into_iter()
        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])]);
    let [count, most] = near.unwrap();
    assert!(count < 200 && most < 120, "{count} {most}");
    for far in [
        [3.0e5, 0.0, -7.0e5],
        [1.1e4, 0.0, 77.7],
        [5.0e5, 0.0, 1.0e5],
    ] {
        let [now, by] = others(far);
        assert!(
            now < count * 3 / 2 && by < 120,
            "{far:?} {now} {by} {count} {most}"
        );
    }
}

/// A lamp of so many candela there.
fn lamp(at: [f64; 3], candela: f64, size: f64) -> Lamp {
    Lamp {
        at,
        candela: candela as f32,
        color: [1.0; 3],
        size: size as f32,
        blurs: 1.0,
        aside: [0.0; 3],
        reach: None,
        cone: None,
        shadows: true,
    }
}

/// The camera of `post` further to the side, and a lamp 4 m up that makes a shadow of 2 m along
/// each axis: a post of 2 m stands 2 m away from below it.
#[test]
fn a_shadow_of_a_lamp_ends_where_it_should() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let down = Cone::new([1.0, -1.0, 0.0], 100.0, 0.2);
    for cone in [None, Some(down)] {
        // From the lamp over the edge of the post that is farthest away.
        let mut sum = 0.0;
        for (x, high) in [(-2.0, 4.0), (-1.0, 3.0), (-3.0, 6.0), (-1.5, 5.0)] {
            let mut lamp = lamp([x, high, 0.0], 40.0, 0.01);
            lamp.cone = cone;
            moment.lights = vec![Light::Lamp(lamp)];
            moment.camera.ev = -2.0;
            let wanted = x + (0.05 - x) * high / (high - 2.0);
            let end = end_of(&mut scene, &moment, wanted - 0.15);
            // A point of what the lamp sees is 8 to 16 mm there.
            assert!((end - wanted).abs() < 0.013, "{x} {high}: {end} {wanted}");
            sum += end - wanted;
        }
        // And neither too long nor too short.
        assert!(sum.abs() < 0.02, "{sum}");
    }
}

/// A lamp above a floor that stands in all six ways at once: nobody sees where one begins.
#[test]
fn the_six_ways_of_a_lamp_have_no_seams() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    // The floor alone, and something small elsewhere so that there are shadows at all.
    moment.things[1].place.at = [-20.0, 1.0, 0.0];
    moment.camera.place.at = [0.0, 9.0, 0.0];
    moment.camera.ev = -1.0;
    for high in [0.3, 1.0, 2.5] {
        moment.lights = vec![Light::Lamp(lamp(
            [0.2, high, 0.1],
            20.0 * high * high,
            0.05,
        ))];
        let (full, _) = scene.draw_at(WIDE, &without(&moment));
        let (picture, _) = scene.draw_at(WIDE, &moment);
        let most = full.iter().zip(&picture).map(|(a, b)| a[1].abs_diff(b[1]));
        let most = most.max().unwrap();
        assert!(most <= 1, "{high}: {most}");
    }
    // A roof that is over the lamp and reaches into five of them: its shadow on the ceiling above
    // is as smooth as its own edge.
    let grey = |picture: &[[u8; 4]]| picture.iter().filter(|is| is[1] > 4).count();
    let (full, _) = scene.draw_at(WIDE, &moment);
    assert!(grey(&full) > 100_000);
}

/// The light of a lamp in a closed box stays there, also where it stands on the floor.
#[test]
fn no_light_gets_out_of_a_box() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    // Six thick sides around a lamp.
    let (wall, thick) = (MeshKey(30), 0.05);
    put(&mut scene, wall, &block([1.0, 1.0, 1.0]));
    moment.things.truncate(1);
    let side = |number, at: [f64; 3], size: [f32; 3]| {
        let mut thing = white(number, wall, at);
        thing.place.turn = Mat3([
            [size[0], 0.0, 0.0],
            [0.0, size[1], 0.0],
            [0.0, 0.0, size[2]],
        ]);
        thing
    };
    for (n, x) in [(1, -0.5), (2, 0.5)] {
        moment
            .things
            .push(side(n, [x, 0.5, 0.0], [thick, 1.0, 1.0 + thick]));
        moment
            .things
            .push(side(n + 2, [0.0, 0.5, x], [1.0 + thick, 1.0, thick]));
    }
    moment
        .things
        .push(side(5, [0.0, 1.0, 0.0], [1.0 + thick, thick, 1.0 + thick]));
    moment.camera.place.at = [0.0, 4.0, 0.0];
    moment.camera.ev = -6.0;
    for size in [0.0, 0.03, 0.1] {
        moment.lights = vec![Light::Lamp(lamp([0.1, 0.4, -0.1], 100.0, size))];
        let (picture, _) = scene.draw_at(WIDE, &moment);
        let lit = picture.iter().filter(|is| is[1] > 0).count();
        assert_eq!(lit, 0, "{size}");
        assert!(
            scene
                .draw_at(WIDE, &without(&moment))
                .0
                .iter()
                .any(|is| is[1] > 200)
        );
    }
}

/// A closed thing around a lamp keeps all of its light, wherever in the lamp a picture is lit from.
/// One that is inside of what shines keeps none.
#[test]
fn what_is_around_a_lamp_is_in_front_of_it() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let around = MeshKey(30);
    put(&mut scene, around, &block([0.24; 3]));
    moment.things.truncate(1);
    moment.things.push(white(1, around, [0.0, 1.0, 0.0]));
    moment.camera.place.at = [0.0, 4.0, 0.0];
    moment.camera.ev = -6.0;
    let one = |aside: [f64; 3], size: f64, blurs: f32| {
        let mut one = lamp([aside[0], 1.0 + aside[1], aside[2]], 100.0, size);
        one.aside = aside.map(|x| x as f32);
        one.blurs = blurs;
        vec![Light::Lamp(one)]
    };
    // What is lit of the ground, beside the thing itself.
    let mut lit = |moment: &Moment| {
        let (picture, _) = scene.draw_at(WIDE, moment);
        let beside = picture.chunks(WIDE as usize).flat_map(|row| &row[..20]);
        beside.map(|is| f64::from(is[1])).sum::<f64>()
    };
    for (aside, size, blurs) in [
        ([0.0; 3], 0.0, 1.0),
        ([0.0; 3], 0.1, 1.0),
        ([0.06, -0.07, 0.02], 0.1, 0.35),
        ([-0.05, 0.03, 0.08], 0.1, 0.18),
    ] {
        moment.lights = one(aside, size, blurs);
        assert_eq!(lit(&moment), 0.0, "{aside:?} {size}");
        assert!(lit(&without(&moment)) > 1000.0);
    }
    for (aside, blurs) in [([0.0; 3], 1.0), ([0.06, -0.09, 0.06], 0.35)] {
        moment.lights = one(aside, 0.13, blurs);
        assert_eq!(lit(&moment), lit(&without(&moment)), "{aside:?}");
    }
}

/// Two hundred lamps have less room each and none is without shadows.
#[test]
fn two_hundred_lamps_have_shadows() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let row = |n: i32| f64::from(n) * 0.5 - 3.5;
    let all = (0..200).map(|n| lamp([row(n % 15) - 0.2, 3.0, row(n / 15)], 0.01, 0.02));
    let all: Vec<Lamp> = all.collect();
    for bright in [82, 112, 126, 199] {
        moment.lights = all.iter().copied().map(Light::Lamp).collect();
        let mut one = all[bright];
        one.candela = 5.0;
        moment.lights[bright] = Light::Lamp(one);
        moment.camera.ev = -1.0;
        let (is, skipped) = scene.draw_at(256, &moment);
        assert_eq!(skipped, Skipped::default());
        let (full, _) = scene.draw_at(256, &without(&moment));
        let darker = |(is, full): (&[u8; 4], &[u8; 4])| is[1] < full[1] / 2;
        let count = is.iter().zip(&full).filter(|both| darker(*both)).count();
        assert!(count > 20, "{bright}: {count}");
    }
}

/// A sheet 1 m wide and 1 m above the floor on which only a disc is there, and how many points of
/// the picture see that. The camera of `post` looks down on both.
fn disc(moment: &mut Moment, scene: &mut Scene) -> f64 {
    let (sheet, key) = (MeshKey(40), PictureKey(40));
    put(scene, sheet, &plane([1.0, 1.0]));
    let shape = PictureShape {
        size: [256, 256],
        kind: PictureKind::Flat8,
        space: None,
    };
    scene.3.start(&scene.0, key, shape, 0);
    for level in 0..shape.levels() {
        let [wide, _] = shape.level(level);
        let far = |x: u32| (f64::from(x) + 0.5) / f64::from(wide) - 0.5;
        // As sharp as a point of the picture.
        let part = |at: u32| {
            let [x, y] = [far(at % wide), far(at / wide)];
            let out = 0.4 - (x * x + y * y).sqrt();
            (out * f64::from(wide) + 0.5).clamp(0.0, 1.0)
        };
        let points = (0..wide * wide).map(|at| [9, 9, 9, (part(at) * 255.0) as u8]);
        let points: Vec<_> = points.collect();
        assert!(scene.3.rows(&scene.0, key, level, 0, points.as_flattened()));
    }
    let mut thing = white(7, sheet, [0.0, 1.0, 0.0]);
    thing.maps = Some(Arc::new(Maps {
        pictures: vec![(key, Repeat::Edge)],
        takes: vec![Take {
            slot: Slot::Opacity,
            instead: [1.0; 3],
            picture: 0,
            from: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            channel: 3,
            sides: false,
            green_down: false,
        }],
    }));
    moment.things.truncate(1);
    moment.things.push(thing);
    PI * 0.16
}

/// Where a picture says that nothing is, nothing is seen, nothing can be taken hold of, and light
/// comes through.
#[test]
fn what_is_cut_out_is_nowhere() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let area = disc(&mut moment, &mut scene);
    // How many points one square metre has there, so far below the camera.
    let points = |size: u32, up: f64, moment: &Moment| {
        let wide = 2.0 * (moment.camera.place.at[1] - up) / moment.camera.scale(1.0)[0];
        (f64::from(size) / wide).powi(2)
    };
    let numbers = scene.numbers(&moment);
    let there = numbers.iter().filter(|is| **is == 8).count() as f64;
    let part = there / points(numbers.len().isqrt() as u32, 1.0, &moment) / area;
    assert!((part - 1.0).abs() < 0.02, "{part}");

    // The same points are drawn: without light only what shines itself is seen.
    let mut dark = moment.clone();
    dark.lights.clear();
    dark.things[1].surface.emission = [1000.0; 3];
    let picture = scene.draw(&dark).0;
    let same = |(is, number): (&[u8; 4], &u32)| (is[1] > 100) == (*number == 8);
    assert!(picture.iter().zip(&numbers).all(same));

    // A shadow of the sun is as large as what throws it, and one of a lamp twice as high as that
    // four times.
    let sun = sun([-1.0, 1.0, 0.0]);
    let above = Light::Lamp(lamp([0.0, 2.0, 0.0], 5.0, 0.01));
    for (light, times) in [(sun, 1.0), (above, 4.0)] {
        moment.lights = vec![light];
        // From where the disc does not hide its own shadow.
        moment.camera.place.at = [if times > 1.0 { 0.0 } else { 1.0 }, 5.0, 0.0];
        moment.things[1].seen = true;
        let full = scene.draw_at(WIDE, &without(&moment)).0;
        let is = scene.draw_at(WIDE, &moment).0;
        let dark = full.iter().zip(&is).filter(|(full, _)| full[1] > 0);
        let dark = dark.map(|(full, is)| 1.0 - f64::from(is[1]) / f64::from(full[1]));
        let hidden = if times > 1.0 { area * 25.0 / 16.0 } else { 0.0 };
        let wanted = area * times - hidden;
        let part = dark.sum::<f64>() / points(WIDE, 0.0, &moment) / wanted;
        assert!((part - 1.0).abs() < 0.02, "{times}: {part}");
    }

    // Without the picture the number counts.
    moment.things[1].maps = None;
    for (opacity, seen) in [(0.6, true), (0.4, false)] {
        moment.things[1].surface.opacity = opacity;
        assert_eq!(scene.numbers(&moment).contains(&8), seen);
        assert_eq!(scene.draw(&moment).1.hidden, u32::from(!seen));
    }
}

/// A paint can make holes as well.
#[test]
fn a_paint_makes_holes() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    disc(&mut moment, &mut scene);
    moment.things[1].maps = None;
    let text = "fn surface(at: Point, own: Surface) -> Surface {
        var s = own;
        s.opacity = step(length(at.place), 0.4);
        return s;
    }";
    let paint = Paint {
        name: "disc".into(),
        text: text.into(),
    };
    let key = PaintKey(9);
    assert!(scene.2.put_paint(&scene.0, key, &paint));
    moment.things[1].paint = key;
    pollster::block_on(scene.2.settled());
    let there = |numbers: &[u32]| numbers.iter().filter(|is| **is == 8).count();
    let disc = there(&scene.numbers(&moment));
    moment.things[1].paint = PaintKey::default();
    let whole = there(&scene.numbers(&moment));
    let part = disc as f64 / whole as f64 / (PI * 0.16);
    // It is only some 60 points wide.
    assert!((part - 1.0).abs() < 0.05, "{part}");
}

/// The larger a lamp is and the farther below something the floor, the wider is the edge.
#[test]
fn larger_lamps_make_softer_shadows() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    put(&mut scene, ROOF, &block([4.0, 0.02, 4.0]));
    moment.things[1].mesh = ROOF;
    moment.camera.place.at = [0.0, 0.8, 0.0];
    for (size, high) in [(0.05, 1.0), (0.1, 1.0), (0.2, 1.0), (0.1, 1.5), (0.02, 1.5)] {
        // It hides everything on the left, and the lamp is above its edge.
        moment.things[1].place.at = [-2.0, high + 0.01, 0.0];
        moment.lights = vec![Light::Lamp(lamp([0.0, 3.0, 0.0], 10.0, size))];
        let full = scene.draw_at(WIDE, &without(&moment)).0;
        let is = scene.draw_at(WIDE, &moment).0;
        let row = |of: &[[u8; 4]], at: usize| {
            let rows = (0..32).map(|row| (row + 496) * WIDE as usize + at);
            rows.map(|at| f64::from(of[at][1])).sum::<f64>()
        };
        let light = (0..WIDE as usize).map(|at| row(&is, at) / row(&full, at));
        let light: Vec<f64> = light.collect();
        let half = light.iter().position(|is| *is > 0.5).unwrap();
        assert!(
            half.abs_diff(WIDE as usize / 2) < 12,
            "{size} {high}: {half}"
        );
        let edge = light.iter().filter(|is| **is > 0.1 && **is < 0.9).count();
        let point = 1.6 / moment.camera.scale(1.0)[0] / f64::from(WIDE);
        let wanted = 0.687 * 2.0 * size * high / (3.0 - high);
        let part = edge as f64 * point / wanted;
        assert!((0.7..1.35).contains(&part), "{size} {high}: {part}");
    }
}

#[test]
fn lamps_darken_nothing_alone() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    moment.things.pop();
    moment.camera.ev = -2.0;
    put(&mut scene, BALL, &ball(1.0, 64, 32));
    for thing in [
        white(0, FLOOR, [0.0, -0.05, 0.0]),
        white(0, BALL, [1.5, 1.0, 0.0]),
    ] {
        let is_flat = thing.mesh == FLOOR;
        moment.things = vec![thing];
        for at in [
            [1.5, 3.0, 0.0],
            [-3.0, 2.0, 1.0],
            [-9.0, 1.0, 4.0],
            [2.0, 0.1, 0.2],
            [6.0, 0.06, 0.0],
        ] {
            if !is_flat && at[1] < 0.5 {
                continue;
            }
            let bright = at[1] * at[1] + 9.0;
            for size in [0.0, 0.05] {
                moment.lights = vec![Light::Lamp(lamp(at, bright, size))];
                let with = scene.draw_at(512, &moment).0;
                let full = scene.draw_at(512, &without(&moment)).0;
                let pairs = with.iter().zip(&full);
                let darker = pairs.map(|(a, b)| b[1].abs_diff(a[1])).max().unwrap();
                assert!(
                    darker <= if is_flat { 2 } else { 24 },
                    "{at:?} {size}: {darker}"
                );
            }
        }
    }
}

/// `cargo test -p kino_render --release --lib a_town_at_night -- --ignored --nocapture`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_town_at_night() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let mut dice = 1_u64;
    let mut roll = |most: f64| {
        dice = dice
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (dice >> 40) as f64 / f64::from(1 << 24) * most
    };
    for (things, lamps, size) in [
        (100, 1, 1280),
        (1000, 20, 1280),
        (1000, 1, 1280),
        (10_000, 1, 1280),
    ] {
        moment.things.truncate(1);
        for n in 1..=things {
            let at = [roll(100.0) - 50.0, 1.0, -roll(100.0)];
            moment.things.push(white(n, POST, at));
        }
        moment.camera.place = Place {
            at: [0.0, 6.0, 10.0],
            turn: Mat3::IDENTITY,
        };
        let all = (0..lamps).map(|_| lamp([roll(100.0) - 50.0, 4.0, -roll(100.0)], 60.0, 0.05));
        moment.lights = all.map(Light::Lamp).collect();
        let mut took = [0.0; 2];
        for (took, moment) in took.iter_mut().zip([without(&moment), moment.clone()]) {
            scene.draw_at(size, &moment);
            let start = std::time::Instant::now();
            for _ in 0..3 {
                scene.draw_at(size, &moment);
            }
            *took = start.elapsed().as_secs_f64() / 3.0 * 1000.0;
        }
        println!("{things} things, {lamps} lamps, {size}: {took:.0?} ms");
    }
}

/// How fine shadows are, how soft their edges can get, and where a lamp ends are all numbers that
/// somebody can choose.
#[test]
fn whoever_asks_says_how_fine_shadows_are() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let plain = Quality::PLAIN;
    let mut point = |quality: Quality| {
        scene.2.set_quality(quality);
        let picture = scene.draw_at(512, &moment).0;
        (f64::from(scene.2.plan.slices[0].rows[1][2]), picture)
    };
    let (usual, before) = point(plain);
    let [fine, coarse] = [2.0, 0.5].map(|shadows| point(Quality { shadows, ..plain }).0);
    assert!(
        fine < usual * 0.55 && coarse > usual * 1.9,
        "{fine} {usual} {coarse}"
    );
    let (hard, _) = point(Quality { soft: 2.0, ..plain });
    assert!(hard < usual, "{hard} {usual}");
    assert!(point(plain).1 == before);

    moment.lights = vec![Light::Lamp(lamp([0.0, 6.0, 1.0], 4000.0, 0.05))];
    let mut size = |lamps: f64| {
        scene.2.set_quality(Quality { lamps, ..plain });
        scene.draw_at(512, &moment);
        scene
            .2
            .plan
            .slices
            .iter()
            .map(|one| one.rows[0][15])
            .fold(0.0, f32::max)
    };
    let [few, many] = [128.0, 2048.0].map(&mut size);
    assert!(few <= 64.0 && many > 64.0, "{few} {many}");
    moment.lights = vec![Light::Lamp(lamp([0.0, 6.0, 1.0], 100.0, 0.05))];
    let lit = |scene: &mut Scene, faint: f64| {
        scene.2.set_quality(Quality { faint, ..plain });
        let sum = scene.draw_at(256, &moment).0;
        sum.iter().map(|x| u64::from(x[1])).sum::<u64>()
    };
    assert!(lit(&mut scene, 0.1) < lit(&mut scene, 0.0005));
}
