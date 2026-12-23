use kino_document::{Location, LocationId, Place, Scene, SceneId};

use crate::args::Args;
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
        ..Scene::default()
    };
    work.create(Place::Scene(id), &scene)
}
