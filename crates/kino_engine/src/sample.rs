//! A small scene to look at while there is nothing else to draw.

use std::f64::consts::PI;

use kino_evaluate::{Daylight, Shines};
use kino_frame::{Behind, Camera, Light, MeshKey, Moment, PaintKey, Place, Surface, Thing};
use kino_math::color::Space;
use kino_math::{FLICKS_PER_SECOND, Mat3, Quat, Time, cos, cross, pow, sin, subtract, unit};
use kino_mesh::{Mesh, ball, block, plane};

/// How long the camera takes for one round.
const ROUND: Time = Time::from_flicks(10 * FLICKS_PER_SECOND);

const FLOOR: MeshKey = MeshKey(1);
const BOX: MeshKey = MeshKey(2);
const BALL: MeshKey = MeshKey(3);

/// The shapes that [`sample`] uses.
#[must_use]
pub fn sample_meshes() -> [(MeshKey, Mesh); 3] {
    [
        (FLOOR, plane([8.0, 8.0])),
        (BOX, block([1.4, 1.4, 1.4])),
        (BALL, ball(0.8, 64, 32)),
    ]
}

/// A box and a ball on a floor in the sun. The camera goes around them.
#[must_use]
pub fn sample(time: Time) -> Moment {
    let turned = Quat::about([0.0, 1.0, 0.0], PI / 6.0).and_then(Quat::to_mat3);
    let thing = |number, mesh, at, turn, color| Thing {
        number,
        mesh,
        place: Place { at, turn },
        surface: Surface {
            base_color: light(color),
            ..Surface::default()
        },
        maps: None,
        paint: PaintKey::default(),
        seen: true,
        shadow: true,
    };
    let round = 2.0 * PI * time.phase(ROUND);
    let eye = [7.0 * sin(round), 2.5, 7.0 * cos(round)];
    let mut moment = Moment {
        things: vec![
            thing(0, FLOOR, [0.0; 3], Mat3::IDENTITY, [0.5, 0.5, 0.5]),
            thing(
                1,
                BOX,
                [-1.2, 0.7, 0.0],
                turned.unwrap_or_default(),
                [0.7, 0.15, 0.1],
            ),
            thing(2, BALL, [1.1, 0.8, 0.3], Mat3::IDENTITY, [0.1, 0.3, 0.7]),
        ],
        camera: Camera {
            place: Place {
                at: eye,
                turn: looking(eye, [0.0, 0.6, 0.0]).unwrap_or_default(),
            },
            ..Camera::default()
        },
        ..Moment::default()
    };
    daylight(&mut moment, Daylight::default(), None);
    moment
}

/// The sky and something behind everything, and a sun when there is none, as much as comes in.
/// They are those of a sky at an hour when there is one.
pub fn daylight(moment: &mut Moment, is: Daylight, shines: Option<Shines>) {
    let much = is.much as f32;
    let sun = |light: &Light| matches!(light, Light::Sun { .. });
    if much <= 0.0 {
        moment.background = Behind::Light([0.0; 3]);
        return;
    }
    let has_sun = moment.lights.iter().any(sun);
    if let Some(Shines { sky, sun, around }) = shines {
        let (lux, color) = sun;
        if !has_sun && lux > 0.0 {
            moment.lights.push(Light::Sun {
                toward: sky.sun,
                lux: lux as f32 * much,
                color,
                shadows: is.shadows,
            });
        }
        let (lux, color) = around;
        let lux = lux as f32 * much;
        moment.lights.push(Light::Around { lux, color });
        moment.background = Behind::Sky(sky, much);
        return;
    }
    if !has_sun {
        moment.lights.push(Light::Sun {
            toward: [0.5, 0.8, 0.6],
            lux: 100_000.0 * much,
            color: [1.0, 1.0, 1.0],
            shadows: is.shadows,
        });
    }
    moment.lights.push(Light::Around {
        lux: 15_000.0 * much,
        color: light([0.8, 0.9, 1.0]),
    });
    // It is a sunny day, whatever the cameras are set to.
    let bright = pow(2.0, Camera::SUNNY - moment.ev) as f32 * much;
    moment.background = Behind::Light(light([0.25, 0.4, 0.6]).map(|x| x * bright));
}

/// From the primaries of sRGB to those that everything is calculated in.
fn light(color: [f64; 3]) -> [f32; 3] {
    Space::Linear.to_acescg(color).map(|x| x as f32)
}

/// How a camera at `from` is turned when it looks at `to`. `None` straight up and down.
fn looking(from: [f64; 3], to: [f64; 3]) -> Option<Mat3> {
    let back = unit(subtract(from, to))?;
    let right = unit(cross([0.0, 1.0, 0.0], back))?;
    let axes = [right, cross(back, right), back];
    Some(Mat3(axes.map(|axis| axis.map(|x| x as f32))))
}
