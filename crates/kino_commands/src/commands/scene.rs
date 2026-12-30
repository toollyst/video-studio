use kino_document::{Is, Json, Location, LocationId, Place, Scene, SceneId, Sky, Step, range};

use crate::about::define;
use crate::args::within;
use crate::commands::shot::spoken;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, at_the_end, there};

define! {
    /// Makes a scene. It is somewhere, so it also needs a location: one that is there, or a new
    /// one.
    Command "scene.create" => create, Edit, Quick, ["씬 만들기", "Make a scene"],
    Create {
        /// The new scene.
        id: SceneId = new,
        /// What it is called.
        name: Called,
        /// Where it is. Not together with `newLocation`.
        location: Option<LocationId>,
        /// A location that is made with it.
        new_location as "newLocation": Option<LocationId> = new,
        /// What the new location is called. Without it like the scene.
        location_name as "locationName": Option<Called>,
        /// What is behind everything.
        sky: Option<Json> => [
            r#"{"kind":"day"}"#,
            r#"{"kind":"color","color":{"space":"srgb","v":[0,0,0.2]}}"#,
        ],
    }

    /// Gives a scene another number. Its shots keep theirs.
    Command "scene.setNumber" => set_number, Edit, Quick,
        ["씬 번호 바꾸기", "Change the number of a scene"],
    SetNumber {
        /// The scene.
        scene: SceneId,
        /// One line. Digits alone get zeros in front: 12 is 012.
        number: String,
    }

    /// Changes what is behind everything in a scene. What shines there stays.
    Command "scene.setSky" => set_sky, Edit, Quick, ["하늘 바꾸기", "Change the sky"],
    SetSky {
        /// The scene.
        scene: SceneId,
        /// A day, the sky at an hour, one color, or the photo that the scene had. `scene.setHour`
        /// says which hour, and `scene.setSkyPhoto` which photo.
        sky: Json => [
            r#"{"kind":"color","color":{"space":"srgb","v":[0,0,0.2]}}"#,
            r#"{"kind":"day"}"#,
            r#"{"kind":"hour"}"#,
        ],
    }
}

fn create(work: &mut Work, args: Create) -> Done {
    let (id, name) = (args.id, args.name.some()?);
    let place = args.location_name.map(Called::some).transpose()?;
    let location = match (args.location, args.new_location) {
        (Some(old), None) => {
            there(work.project.locations.get(&old), "location", old)?;
            old
        }
        (None, Some(id)) => {
            let all = work.project.locations.values();
            let location = Location {
                id,
                name: place.unwrap_or_else(|| name.clone()),
                order: at_the_end(all.map(|location| &location.order))?,
                ..Location::default()
            };
            work.create(Place::Location(id), &location)?;
            id
        }
        _ => {
            let why = "a scene needs either \"location\" or \"newLocation\"";
            return Err(Refusal::bad(why));
        }
    };
    let all = work.project.scenes.values();
    let numbers = all.clone().filter_map(|scene| scene.number.parse().ok());
    let number: u32 = numbers.max().unwrap_or(0);
    let sky = match args.sky {
        Some(sky) => match known_sky(sky)? {
            Sky { kind, .. } if kind.as_deref() == Some("photo") => {
                let why = "a new scene has no photo of a sky yet";
                return Err(Refusal::bad(why).fix("scene.setSkyPhoto gives it one"));
            }
            sky if sky.kind.as_deref() == Some("hour") => Sky {
                world: work.project.usual.world().cloned(),
                ..sky
            },
            sky => sky,
        },
        None => Sky::default(),
    };
    let scene = Scene {
        id,
        name,
        number: format!("{:03}", number.saturating_add(1)),
        order: at_the_end(all.map(|scene| &scene.order))?,
        location,
        exposure_auto: sky.kind.as_deref() == Some("hour"),
        sky,
        ..Scene::default()
    };
    work.create(Place::Scene(id), &scene)
}

fn set_number(work: &mut Work, SetNumber { scene: id, number }: SetNumber) -> Done {
    let mut number = spoken(&number)?;
    work.scene(id)?;
    if number.bytes().all(|digit| digit.is_ascii_digit()) {
        number = format!("{number:0>3}");
    }
    work.set(Place::Scene(id), &[Step::Field("number")], &number)
}

fn set_sky(work: &mut Work, SetSky { scene: id, sky }: SetSky) -> Done {
    let Sky { kind, color, .. } = known_sky(sky)?;
    let old = work.scene(id)?.sky.clone();
    if kind.as_deref() == Some("photo") && old.photo.is_none() {
        let why = "this scene has no photo of a sky yet";
        return Err(Refusal::bad(why).fix("scene.setSkyPhoto says which one"));
    }
    let sky = Sky { kind, color, ..old };
    put_sky(work, id, &sky)
}

/// Gives a scene another sky. The first one with an hour is as bright as it needs to be from then
/// on, as long as nobody said how bright the scene is: otherwise its night would be black.
pub fn put_sky(work: &mut Work, id: SceneId, sky: &Sky) -> Done {
    let scene = work.scene(id)?;
    let is_hour = |sky: &Sky| sky.kind.as_deref() == Some("hour");
    let first = scene.exposure.is_none() && !is_hour(&scene.sky) && is_hour(sky);
    let mut sky = sky.clone();
    if is_hour(&sky) && sky.world.is_none() {
        sky.world = work.project.usual.world().cloned();
    }
    if first && !scene.exposure_auto {
        work.set(Place::Scene(id), &[Step::Field("exposureAuto")], &true)?;
    }
    super::sky::put_changed(work, id, &sky)
}

pub fn is_kind_of_sky(kind: Option<&str>) -> Done {
    if let Some("day" | "hour" | "photo" | "color") = kind {
        return Ok(());
    }
    let why = kind.map_or("\"sky\" should say its \"kind\"".into(), |kind| {
        format!("there is no sky of the \"kind\" \"{kind}\"")
    });
    Err(Refusal::bad(why).fix("the kinds are day, hour, photo and color"))
}

/// A sky of which this version knows everything.
fn known_sky(sky: Json) -> Done<Sky> {
    let Is::Object(all) = &sky.is else {
        return Err(Refusal::bad("\"sky\" should be a group in { }"));
    };
    let kind = sky.get("kind").and_then(|kind| kind.is.text());
    is_kind_of_sky(kind)?;
    let has_color = kind == Some("color");
    if all.len() != 1 + usize::from(has_color) {
        return Err(Refusal::bad("something in this \"sky\" is not known"));
    }
    if has_color {
        within(range::sky(sky.get("color")))?;
    }
    Ok(sky.to()?)
}
