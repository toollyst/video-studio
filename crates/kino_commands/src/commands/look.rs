use kino_document::{
    At, Body, EntityId, Json, Place, Placement, PlacementId, SceneId, Step, Turn, Value,
};
use kino_math::{cos, sin};

use super::entity::{add, known};
use super::placement::put;
use crate::about::define;
use crate::work::{Done, Work};

define! {
    /// Gives a scene the sky of an hour and one light from far away, such as for a night as films
    /// have it: a real one is nearly black. Suns that stand in the scene are not shown any more.
    /// All of it is made of what can also be changed by itself: the hour, the exposure and a light.
    /// When that light is there already, no other one is made.
    Command "scene.applyLook" => apply_look, Edit, Quick,
        ["하늘과 빛 한 번에 바꾸기", "Give a scene another light"],
    ApplyLook {
        /// The scene.
        scene: SceneId,
        /// What the light is called.
        name: String => ["\"Moonlight\""],
        /// How many degrees above the ground it comes from.
        up: f64 => ["40"],
        /// How many degrees it comes from the right of whoever looks along -z, or from the left when
        /// that is less than 0.
        aside: f64 => ["-70"],
        /// How bright it makes what it falls on straight, in lux.
        power: f64 => ["1"],
        /// Its color: red, green and blue in sRGB.
        color: [f64; 3] => ["[0.62,0.8,1]"],
        /// Whether it is the moon of that sky.
        moon: Option<bool>,
        /// Which hour it is, from 0 to 24.
        hour: f64 => ["23"],
        /// How hazy the air is.
        haze: f64 => ["1"],
        /// The exposure of the scene. Without it that follows the light.
        exposure: Option<f64>,
        /// The new light, when there is none.
        entity: EntityId = new,
        /// The new light in the scene.
        placement: PlacementId = new,
    }
}

fn apply_look(work: &mut Work, args: ApplyLook) -> Done {
    let ApplyLook {
        scene: id,
        name,
        up,
        aside,
        power,
        color: [r, g, b],
        moon,
        hour,
        haze,
        exposure,
        entity,
        placement,
    } = args;
    let moon = moon == Some(true);
    let mut sky = work.scene(id)?.sky.clone();
    let has = |is: &Placement, what: &dyn Fn(&Body) -> bool| {
        let entity = work.project.entities.get(&is.entity);
        entity.is_some_and(|is| is.bodies().any(|(_, part)| what(&part.body)))
    };
    let is_sun = |body: &Body| matches!(body, Body::Sun(_));
    let suns = work
        .project
        .placements
        .values()
        .filter(|(stands_in, is)| *stands_in == id && is.show.picture && has(is, &is_sun));
    let suns: Vec<PlacementId> = suns.map(|(_, is)| is.id).collect();
    let color = format!(r#"{{"space":"srgb","v":[{r},{g},{b}]}}"#);
    let body = format!(r#"{{"shape":"sun","params":{{"power":{power},"color":{color}}}}}"#);
    let (light, body) = (
        || "light".to_owned(),
        known("light", Json::read(&body, 1)?)?,
    );
    // The moon of the sky stays the moon, whatever somebody made of it. Another light has to be
    // as it was made here, or nobody knows what it is for.
    let there = work.project.placements.values().filter(|(stands_in, is)| {
        let is_moon = moon && sky.moon == Some(is.id);
        *stands_in == id && (has(is, &|its| *its == body) || is_moon && has(is, &is_sun))
    });
    let there = there.map(|(_, is)| (sky.moon != Some(is.id), is.id)).min();
    let there = there.map(|(_, light)| light);
    let suns = suns.into_iter().filter(|sun| Some(*sun) != there);
    let shines = there.map(|light| (light, true));
    for (light, is) in suns.map(|sun| (sun, false)).chain(shines) {
        let show = [Step::Field("show"), Step::Field("picture")];
        work.set(Place::Placement(id, light), &show, &is)?;
    }
    if let Some(light) = there.filter(|_| !moon) {
        let turn = [Step::Field("at"), Step::Field("q")];
        work.set(Place::Placement(id, light), &turn, &lying(up, aside).q)?;
    }
    if there.is_none() {
        add(work, entity, name, light(), light(), body)?;
        put(work, placement, id, entity, lying(up, aside))?;
    }

    sky.kind = Some("hour".into());
    sky.time = Value::Fixed(hour * 3600.0);
    sky.haze = Value::Fixed(haze);
    sky.clouds = None;
    sky.moon = moon.then_some(there.unwrap_or(placement));
    super::scene::put_sky(work, id, &sky)?;
    let at = Place::Scene(id);
    work.set(at, &[Step::Field("exposureAuto")], &exposure.is_none())?;
    match exposure {
        Some(_) => work.set(at, &[Step::Field("exposure")], &exposure),
        None => Ok(()),
    }
}

/// How a light lies that comes from so many degrees above the ground and from the side.
fn lying(up: f64, aside: f64) -> At {
    let [turned, down] = [aside, -up].map(|x: f64| (x / 2.0).to_radians());
    At {
        p: Value::Fixed([0.0, 10.0, 0.0]),
        q: Value::Fixed(Turn::Quat([
            cos(turned) * sin(down),
            sin(turned) * cos(down),
            -sin(turned) * sin(down),
            cos(turned) * cos(down),
        ])),
        ..At::default()
    }
}
