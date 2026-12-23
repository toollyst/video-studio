use kino_document::{Is, Json, Location, LocationId, Place, Scene, SceneId, Step, srgb};

use crate::args::Args;
use crate::commands::shot::spoken;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end, there};

pub fn create(work: &mut Work, args: &mut Args) -> Done {
    let id: SceneId = args.take("id")?;
    let name: String = args.take("name")?;
    let old: Option<LocationId> = args.maybe("location")?;
    let location = match (old, args.maybe("newLocation")?) {
        (Some(old), None) => {
            there(work.project.locations.get(&old), "location", old)?;
            old
        }
        (None, Some(id)) => {
            let all = work.project.locations.values();
            let location = Location {
                id,
                name: args.maybe("locationName")?.unwrap_or_else(|| name.clone()),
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
    let scene = Scene {
        id,
        name,
        number: format!("{:03}", number.saturating_add(1)),
        order: at_the_end(all.map(|scene| &scene.order))?,
        location,
        sky: match args.raw("sky") {
            Some(sky) => known_sky(sky)?,
            None => Scene::default().sky,
        },
        ..Scene::default()
    };
    work.create(Place::Scene(id), &scene)
}

/// The shots of the scene keep their numbers.
pub fn set_number(work: &mut Work, args: &mut Args) -> Done {
    let id: SceneId = args.take("scene")?;
    let mut number = spoken(args)?;
    work.scene(id)?;
    if number.bytes().all(|digit| digit.is_ascii_digit()) {
        number = format!("{number:0>3}");
    }
    work.set(Place::Scene(id), &[Step::Field("number")], &number)
}

/// A sky of which this version knows everything.
fn known_sky(sky: Json) -> Done<Json> {
    let Is::Object(all) = &sky.is else {
        return Err(Refusal::bad("\"sky\" should be a group in { }"));
    };
    let color = match sky.get("kind").and_then(|kind| kind.is.text()) {
        Some("day") => None,
        Some("color") => Some(sky.get("color").and_then(srgb)),
        _ => {
            let why = "\"sky\" should say its \"kind\"";
            return Err(Refusal::bad(why).fix("the kinds are day and color"));
        }
    };
    let there = 1 + usize::from(color.is_some());
    match color {
        _ if all.len() != there => Err(Refusal::bad("something in this \"sky\" is not known")),
        Some(None) => {
            let why = "\"color\" cannot be read";
            Err(Refusal::bad(why).fix(r#"{"space":"srgb","v":[0,0.5,1]}"#))
        }
        Some(Some(v)) if v.iter().any(|x| !(0.0..=1.0).contains(x)) => Err(Refusal::range(
            "each number of a \"color\" goes from 0 to 1",
        )),
        _ => Ok(sky),
    }
}
