//! What a light sends, from what is written about it.

use std::f64::consts::PI;

use kino_document::{Body, Color, Tone, Value};
use kino_frame::{Cone, Lamp, Light};
use kino_math::Time;
use kino_math::color::warm;

use crate::scene::{What, now};

/// A light without where it is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lit {
    /// In lux for a sun, and in lumens or candela for a lamp.
    pub power: f64,
    color: [f64; 3],
    /// Whether things throw a shadow in it.
    shadows: bool,
    /// How much of the sky a sun takes up, in degrees.
    wide: f64,
    lamp: Option<Bulb>,
}

#[derive(Clone, Copy, Debug)]
struct Bulb {
    /// Whether the power is all that it sends.
    lumen: bool,
    size: f64,
    reach: Option<f64>,
    /// How many degrees wide it shines, and which part of that is soft.
    cone: Option<[f64; 2]>,
}

/// What of these is a light at `time`, and what is not as it should be.
pub(crate) fn lit(body: &Body, time: Time) -> Result<What, String> {
    let one = |value: &Value<f64>, name: &str| now(value, name, time);
    let (power, temperature, size, reach, cone) = match body {
        Body::Sun(is) => (&is.params.power, &is.params.temperature, None, &None, None),
        Body::Bulb(is) => {
            let is = &is.params;
            (&is.power, &is.temperature, Some(&is.size), &is.reach, None)
        }
        Body::Spot(is) => {
            let is = &is.params;
            let cone = Some([one(&is.cone, "cone")?, one(&is.soft, "soft edge")?]);
            (&is.power, &is.temperature, Some(&is.size), &is.reach, cone)
        }
        _ => return Err("it is not a light".into()),
    };
    let tone = body.tone().map(|is| now(is, "color", time)).transpose()?;
    let (color, mut why) = tone.as_ref().map_or(([1.0; 3], None), shines);
    let unit = body.unit().unwrap_or("lumen");
    if !Body::UNITS.contains(&unit) {
        why = Some(format!("\"{unit}\" is not known here, so it is lumens"));
    }
    let bulb = |size: &Value<f64>| {
        Ok::<_, String>(Bulb {
            lumen: unit != "candela",
            size: one(size, "size")?.max(0.0),
            reach: reach.as_ref().map(|is| one(is, "reach")).transpose()?,
            cone,
        })
    };
    let temperature = one(temperature, "temperature")?;
    let by = match temperature {
        6500.0 => [1.0; 3],
        _ => warm(temperature.max(1.0)),
    };
    let lit = Lit {
        power: one(power, "brightness")?,
        color: [0, 1, 2].map(|i| color[i] * by[i]),
        shadows: match body {
            Body::Sun(is) => is.params.shadows,
            Body::Bulb(is) => is.params.shadows,
            Body::Spot(is) => is.params.shadows,
            _ => true,
        },
        wide: match body {
            Body::Sun(is) => one(&is.params.size, "size")?.clamp(0.0, 90.0),
            _ => 0.0,
        },
        lamp: size.map(bulb).transpose()?,
    };
    Ok(What::Light(lit, why))
}

/// How much light goes through something of this color.
fn shines(Tone(json): &Tone) -> ([f64; 3], Option<String>) {
    match Color::of(json) {
        // What no screen can show is a little below 0 in the primaries of others.
        Some(is) => (is.space.to_acescg(is.v).map(|x| x.max(0.0)), None),
        None => {
            let why = "its color is not known here, so it is white";
            ([1.0; 3], Some(why.into()))
        }
    }
}

impl Lit {
    /// The same light where it stands.
    pub fn at(&self, at: [f64; 3], facing: [f64; 3]) -> Light {
        let color = self.color.map(|x| x as f32);
        let power = self.power.clamp(-1e18, 1e18);
        let Some(bulb) = self.lamp else {
            return Light::Sun {
                toward: facing.map(|x| -x as f32),
                lux: power as f32,
                color,
                size: Light::half(self.wide),
                shadows: self.shadows,
            };
        };
        let toward = facing.map(|x| x as f32);
        let cone = bulb.cone.map(|[cone, soft]| Cone::new(toward, cone, soft));
        let spread = cone.map_or(1.0 / (4.0 * PI), |cone| cone.candela());
        let candela = if bulb.lumen { power * spread } else { power };
        Light::Lamp(Lamp {
            at,
            candela: candela as f32,
            color,
            size: bulb.size as f32,
            blurs: 1.0,
            aside: [0.0; 3],
            reach: bulb.reach.map(|x| x as f32),
            cone,
            shadows: self.shadows,
        })
    }
}
