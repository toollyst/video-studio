use kino_document::{Fog, Json, Place, SceneId, Step, Value, range};
use kino_math::Time;

use super::hour::{put, take};
use super::motion::When;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::shape::OrNull;
use crate::work::{Done, Work};

define! {
    /// Puts a fog into a scene, or changes the one that is there: things fade the further away
    /// they are, and what is behind everything fades most. Only what is given changes. A new one
    /// lets one see about 400 meters far, and is half as thick after each 20 meters higher up.
    Command "scene.setFog" => set_fog, Edit, Quick,
        ["안개 바꾸기", "Change the fog"],
    SetFog {
        /// The scene.
        scene: SceneId,
        /// Which part of the light gets lost on each meter. One sees about `3.9 / density` meters
        /// far, and with 0 there is no fog.
        density: Option<f64> => ["0.02"],
        /// Instead of `density` how many meters far one sees, from about 0.4 up, or `null` when
        /// that has no end.
        sight: Option<OrNull<f64>> => ["200"],
        /// Up to how many meters above 0 it is as thick as that.
        height: Option<f64> => ["2"],
        /// After how many meters above that it is half as thick. With `null` it is the same
        /// everywhere.
        falloff: Option<OrNull<f64>> => ["10"],
        /// How many meters in front of the camera it begins.
        start: Option<f64> => ["5"],
        /// How the light of the sun comes from it: with 0 from everywhere, with 1 mostly from where
        /// the sun is.
        sun_glow as "sunGlow": Option<f64> => ["0.8"],
        /// The largest part of anything that it hides, up to 1.
        max: Option<f64> => ["0.9"],
        /// How many times as thick it is for light on its way to a thing as for the eyes. With 1
        /// shadows get paler the thicker it is, and what suns lose comes from all around. What
        /// lamps lose is gone: there is no glow around them yet. With 0 lights lose nothing, and
        /// it only hides what is far away.
        dims: Option<f64> => ["0.5"],
        /// How straight the light of the sun goes on in it: near 1 it is seen only close around the
        /// sun, with 0 it goes everywhere, and below 0 it comes back.
        ahead: Option<f64> => ["0.85"],
        /// Its own color, which is just that in the picture whatever the camera is set to. With
        /// `null` it has the light of the sky and of the suns, and in front of one color things
        /// fade into that. This is the same all the time.
        color: Option<OrNull<Json>> => [r#"{"space":"srgb","v":[0.8,0.85,0.9]}"#],
        /// The moment of the scene at which the numbers are so. Between two such moments they go
        /// evenly from the one to the other. Said for the first time, it is where the shot on
        /// screen begins as it was. Without it they are the same all the time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Takes the fog out of a scene, or only what `scene.setFog` said for one moment. When nothing
    /// else is said about it then, it stays as it was at that moment.
    Command "scene.deleteFog" => delete_fog, Edit, Quick, ["안개 지우기", "Take out the fog"],
    DeleteFog {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene. Without it all of the fog goes.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

/// How much gets lost on each meter when one sees so far.
fn density_for(sight: Option<f64>) -> Done<f64> {
    let Some(sight) = sight else { return Ok(0.0) };
    let least = Fog::SIGHT / 10.0;
    if !(least..f64::INFINITY).contains(&sight) {
        let why = format!("\"sight\" goes from {least} meters up, or is null");
        return Err(Refusal::range(&why));
    }
    Ok(Fog::SIGHT / sight)
}

fn set_fog(work: &mut Work, args: SetFog) -> Done {
    let id = args.scene;
    let is_there = work.scene(id)?.fog.clone();
    let usual = &work.project.usual.fog;
    let mut fog = is_there.unwrap_or_else(|| Fog {
        density: Value::Fixed(usual.density),
        falloff: Some(Value::Fixed(usual.falloff)),
        dims: Value::Fixed(usual.dims),
        ..Fog::default()
    });
    let falloff = args.falloff.as_ref().and_then(|is| is.0);
    let density = match (args.density, &args.sight) {
        (Some(_), Some(_)) => {
            let why = "\"density\" and \"sight\" say the same";
            return Err(Refusal::bad(why).fix("give one of them"));
        }
        (None, Some(sight)) => Some(density_for(sight.0)?),
        (density, None) => density,
    };
    let all = [
        ("density", density),
        ("height", args.height),
        ("falloff", falloff),
        ("start", args.start),
        ("sunGlow", args.sun_glow),
        ("max", args.max),
        ("dims", args.dims),
        ("ahead", args.ahead),
    ];
    for (name, is) in all {
        if let Some(is) = is {
            within(range::fog(name, is))?;
        }
    }
    let is_then = args.t.is_some() || args.film_t.is_some();
    if is_then && all.iter().all(|(_, is)| is.is_none()) {
        let fix = "say a number for this moment, or leave out when";
        let why = "nothing that is said about the fog can change with time";
        return Err(Refusal::bad(why).fix(fix));
    }
    let when = is_then.then(|| When::of(work, args.t, args.film_t));
    let when = when.transpose()?;
    match args.falloff {
        Some(OrNull(None)) => fog.falloff = None,
        Some(OrNull(Some(first))) if fog.falloff.is_none() => {
            fog.falloff = Some(Value::Fixed(first));
        }
        _ => {}
    }
    for (name, is) in fog.values_mut() {
        let to = all.iter().find(|(is, _)| *is == name);
        if let Some(to) = to.and_then(|(_, to)| *to) {
            put(is, when.as_ref(), to)?;
        }
    }
    if let Some(OrNull(color)) = args.color {
        if color.is_some() {
            within(range::sky(color.as_ref()))?;
        }
        fog.color = color;
    }
    work.set(Place::Scene(id), &[Step::Field("fog")], &Some(fog))
}

fn delete_fog(work: &mut Work, args: DeleteFog) -> Done {
    let id = args.scene;
    let fog = work.scene(id)?.fog.clone();
    let Some(mut fog) = fog else {
        return Err(Refusal::unknown("there is no fog in this scene"));
    };
    let to = if args.t.is_some() || args.film_t.is_some() {
        let when = When::of(work, args.t, args.film_t)?;
        if !take(&mut fog.values_mut().map(|(_, is)| is), &when) {
            let why = "nothing is said about the fog at this moment";
            return Err(Refusal::unknown(why));
        }
        Some(fog)
    } else {
        None
    };
    work.set(Place::Scene(id), &[Step::Field("fog")], &to)
}
