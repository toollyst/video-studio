use kino_document::{At, Body, EntityId, Json, Place, PlacementId, SceneId, Step, Turn, Value};
use kino_math::{cos, sin};

use super::entity::{add, known};
use super::placement::put;
use crate::about::define;
use crate::work::{Done, Work};

define! {
    /// Makes a night of a scene, as films have it. A real one is nearly black, so there are two
    /// ways. For a `night` the sky is that of 11 pm, a blue light brighter than any moon falls in
    /// from the side, and the exposure follows the light. With `dayForNight` it is a clear day in
    /// blue light, and too dark for a day. Suns that stand in the scene are not shown any more.
    /// All of it is made of what can also be changed by itself: the hour, the exposure and a light.
    /// When that light is there already, no other one is made.
    Command "scene.applyLook" => apply_look, Edit, Quick,
        ["영화의 밤으로 바꾸기", "Make a night of a scene"],
    ApplyLook {
        /// The scene.
        scene: SceneId,
        /// Which of them.
        look: String where ["night", "dayForNight"],
        /// The new light, when there is none.
        entity: EntityId = new,
        /// The new light in the scene.
        placement: PlacementId = new,
    }
}

/// From the left of what a camera sees that is not turned, and a little from where the camera is.
const TURNED: f64 = -70.0;

fn apply_look(work: &mut Work, args: ApplyLook) -> Done {
    let ApplyLook {
        scene: id,
        look,
        entity,
        placement,
    } = args;
    let is_night = look == "night";
    let mut sky = work.scene(id)?.sky.clone();
    let suns = work.project.placements.values().filter(|(stands_in, is)| {
        let body = work.project.entities.get(&is.entity).map(|is| &is.body);
        *stands_in == id && is.show.picture && matches!(body, Some(Body::Sun(_)))
    });
    let suns: Vec<PlacementId> = suns.map(|(_, is)| is.id).collect();
    // A moon gives a quarter of a lux at most, and nobody could see what it is in color.
    let (name, high, power, color) = match is_night {
        true => ("Moonlight", 40.0, 1.0, [0.62, 0.8, 1.0]),
        false => ("Day for night", 35.0, 40_000.0, [0.5, 0.72, 1.0]),
    };
    let [r, g, b] = color;
    let color = format!(r#"{{"space":"srgb","v":[{r},{g},{b}]}}"#);
    let body = format!(r#"{{"shape":"sun","params":{{"power":{power},"color":{color}}}}}"#);
    let (light, body) = (
        || "light".to_owned(),
        known("light", Json::read(&body, 1)?)?,
    );
    // The moon of the sky stays the moon, whatever somebody made of it. Another light has to be
    // as it was made here, or nobody knows what it is for.
    let there = work.project.placements.values().filter(|(stands_in, is)| {
        let is_moon = is_night && sky.moon == Some(is.id);
        let its = work.project.entities.get(&is.entity).map(|is| &is.body);
        *stands_in == id && (its == Some(&body) || is_moon && matches!(its, Some(Body::Sun(_))))
    });
    let there = there.map(|(_, is)| (sky.moon != Some(is.id), is.id)).min();
    let there = there.map(|(_, light)| light);
    let suns = suns.into_iter().filter(|sun| Some(*sun) != there);
    let shines = there.map(|light| (light, true));
    for (light, is) in suns.map(|sun| (sun, false)).chain(shines) {
        let show = [Step::Field("show"), Step::Field("picture")];
        work.set(Place::Placement(id, light), &show, &is)?;
    }
    if there.is_none() {
        add(work, entity, name.into(), light(), light(), body)?;
        put(work, placement, id, entity, lying(high))?;
    }

    let (hour, haze) = if is_night { (23.0, 1.0) } else { (15.0, 0.3) };
    sky.kind = Some("hour".into());
    sky.time = Value::Fixed(hour * 3600.0);
    sky.haze = Value::Fixed(haze);
    sky.clouds = None;
    sky.moon = is_night.then_some(there.unwrap_or(placement));
    let at = Place::Scene(id);
    work.set(at, &[Step::Field("sky")], &sky)?;
    work.set(at, &[Step::Field("exposureAuto")], &is_night)?;
    if is_night {
        return Ok(());
    }
    // For this light 13.6 would be right.
    work.set(at, &[Step::Field("exposure")], &Some(15.5))
}

/// How a light lies that comes from the side, so many degrees above the ground.
fn lying(high: f64) -> At {
    let [turned, down] = [TURNED, -high].map(|x: f64| (x / 2.0).to_radians());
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
