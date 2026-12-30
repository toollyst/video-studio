//! A small scene to look at while there is nothing else to draw.

use std::f64::consts::PI;

use kino_assets::Sun;
use kino_document::PlainDay;
use kino_evaluate::{Daylight, PhotoSky, Shines};
use kino_frame::{
    Behind, Camera, Light, MeshKey, Moment, PaintKey, Photo, PictureKey, Place, Surface, Thing,
};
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
    daylight(
        &mut moment,
        Daylight::default(),
        false,
        SkyIs::Day(&PlainDay::default()),
    );
    moment
}

/// The tangent of half of so many degrees, as a sun has it.
fn wide(degrees: f64) -> f32 {
    let half = (degrees / 2.0).to_radians();
    (sin(half) / cos(half)) as f32
}

/// Which sky a scene has.
pub enum SkyIs<'a> {
    /// That of a day without an hour.
    Day(&'a PlainDay),
    /// That of an hour.
    Hour(Shines),
    /// A photo, and the sun that was found in it.
    Photo(&'a PhotoSky, Option<Sun>),
}

/// How much light of a sun falls on a level floor, in lux.
fn on_floor(light: &Light) -> f32 {
    match light {
        Light::Sun { toward, lux, .. } => {
            let high = unit(toward.map(f64::from)).map_or(0.0, |way| way[1]);
            lux * high.max(0.0) as f32
        }
        _ => 0.0,
    }
}

/// The sky and something behind everything, and a sun when there is none, as much as comes in. With
/// `moon` the one that is there is no sun, and only shines when it is brighter than that.
pub fn daylight(moment: &mut Moment, is: Daylight, moon: bool, sky: SkyIs<'_>) {
    let is_sun = |light: &Light| matches!(light, Light::Sun { .. });
    let much = is.much as f32;
    if much <= 0.0 {
        moment.background = Behind::Light([0.0; 3]);
        return;
    }
    let has_sun = !moon && moment.lights.iter().any(is_sun);
    let shine = |moment: &mut Moment, suns: Vec<Light>| {
        let most = suns.iter().map(on_floor).fold(0.0, f32::max);
        if suns.is_empty() || moon && moment.lights.iter().any(|moon| on_floor(moon) >= most) {
            return;
        }
        moment.lights.retain(|light| !(moon && is_sun(light)));
        moment.lights.extend(suns);
    };
    let day = match sky {
        SkyIs::Day(day) => day,
        SkyIs::Hour(shines) => {
            let Shines {
                sky, around, suns, ..
            } = shines;
            if !has_sun {
                let all = suns.into_iter().map(|sun| Light::Sun {
                    toward: sun.toward,
                    lux: sun.lux as f32 * much,
                    color: sun.color,
                    size: sun.size,
                    shadows: is.shadows && sun.shadows,
                });
                shine(moment, all.collect());
            }
            let (lux, color) = around;
            let lux = lux as f32 * much;
            moment.lights.push(Light::Around { lux, color });
            moment.background = Behind::Sky(sky, much);
            return;
        }
        SkyIs::Photo(photo, found) => {
            let one = |picture: PictureKey| Photo {
                picture,
                turn: photo.turn,
                lux: photo.lux as f32 * much,
            };
            let light = one(photo.light.key());
            if let Some(is_there) = found.filter(|_| photo.sun && !has_sun) {
                let (bright, color) = is_there.split();
                let toward = light.in_world(is_there.toward.map(f64::from));
                let one = Light::Sun {
                    toward: toward.map(|x| x as f32),
                    lux: bright * light.lux,
                    color,
                    size: wide(photo.size),
                    shadows: is.shadows,
                };
                shine(moment, vec![one]);
            }
            moment.lights.push(Light::Photo(light));
            let seen = photo.seen.as_ref().unwrap_or(&photo.light);
            moment.background = Behind::Photo(one(seen.key()));
            return;
        }
    };
    if !has_sun {
        let one = Light::Sun {
            toward: day.toward.map(|x| x as f32),
            lux: day.lux as f32 * much,
            color: light(day.color),
            size: wide(day.size),
            shadows: is.shadows,
        };
        shine(moment, vec![one]);
    }
    moment.lights.push(Light::Around {
        lux: day.around as f32 * much,
        color: light(day.around_color),
    });
    // It is a sunny day, whatever the cameras are set to.
    let bright = pow(2.0, Camera::SUNNY - moment.ev) as f32 * much;
    moment.background = Behind::Light(light(day.behind).map(|x| x * bright));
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
