use std::f64::consts::PI;

use kino_frame::{Light, MeshKey, Moment, PaintKey, Place, Surface, Thing};
use kino_math::{Mat3, cos, sin};
use kino_mesh::{Mesh, ball, block};

use crate::Skipped;
use crate::tests::{Scene, boxes};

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

/// Where on the floor along x the light comes back, behind the shadow that is at `from`, for the
/// camera of `post`.
fn end_of(scene: &mut Scene, moment: &Moment, from: f64) -> f64 {
    let (picture, skipped) = scene.draw_at(WIDE, moment);
    assert_eq!(skipped, Skipped::default());
    let wide = f64::from(WIDE);
    let [x, up, _] = moment.camera.place.at;
    let point = 2.0 * up / moment.camera.scale(1.0)[0] / wide;
    // Three rows, for the edge is not as smooth in one.
    let rows = [-4_i32, 0, 4].map(|row| ((WIDE / 2) as i32 + row) as usize * WIDE as usize);
    let light = |at: usize| {
        let all = rows.map(|row| f64::from(picture[row + at][1]));
        all.iter().sum::<f64>() / 3.0
    };
    let first = ((from - x) / point + wide / 2.0) as usize;
    assert!(
        light(first) < 5.0,
        "it is light at {from}: {}",
        light(first)
    );
    let full = light(WIDE as usize - 5);
    assert!(full > 100.0);
    let at = (first..WIDE as usize - 1).find(|at| light(at + 1) > full / 2.0);
    let at = at.unwrap();
    let part = (full / 2.0 - light(at)) / (light(at + 1) - light(at));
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
    for n in 0..100 {
        let n = f64::from(n);
        moment.camera.place.at = [1.5 + 0.0037 * n, 5.0 + 0.0041 * n, 0.0];
        ends.push(end_of(&mut scene, &moment, 1.9));
    }
    let [least, most] = [f64::min, f64::max].map(|f| ends.iter().copied().reduce(f).unwrap());
    // A point of the picture is 5 mm there.
    assert!(most - least < 0.006, "{least} {most}");
    assert!((least - 2.05).abs() < 0.01 && (most - 2.05).abs() < 0.01);
}

/// And when the sun moves a little, each edge moves as little.
#[test]
fn a_slow_sun_moves_shadows_slowly() {
    let Some((mut scene, mut moment)) = post() else {
        return;
    };
    let mut worst = 0.0_f64;
    for n in 0..100 {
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
    // Far from the middle of the world it is the same as well.
    let far = [3.0e5, 0.0, -7.0e5];
    let mut away = moment.clone();
    let moved = |at: [f64; 3]| [0, 1, 2].map(|i| at[i] + far[i]);
    away.camera.place.at = moved(moment.camera.place.at);
    for thing in &mut away.things {
        thing.place.at = moved(thing.place.at);
    }
    let there = scene.draw_at(256, &away).0;
    let pairs = there.iter().zip(&first);
    let others = pairs.filter(|(a, b)| a[1].abs_diff(b[1]) > 60).count();
    assert!(others < 40, "{others}");
}
