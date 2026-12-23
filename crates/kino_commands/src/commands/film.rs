use kino_document::{Film, FilmId, Place, Step};

use crate::args::Args;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end};

pub fn rename_project(work: &mut Work, args: &mut Args) -> Done {
    let name: String = args.take("name")?;
    work.set(Place::Project, &[Step::Field("name")], &name)
}

pub fn create(work: &mut Work, args: &mut Args) -> Done {
    let id: FilmId = args.take("id")?;
    let film = Film {
        id,
        name: args.take("name")?,
        order: at_the_end(work.project.films.values().map(|film| &film.order))?,
        ..Film::default()
    };
    work.create(Place::Film(id), &film)
}

pub fn set_format(work: &mut Work, args: &mut Args) -> Done {
    let id = args.take("film")?;
    work.film(id)?;
    if let Some(size) = args.maybe::<[u32; 2]>("size")? {
        work.set(Place::Film(id), &[Step::Field("size")], &size)?;
    }
    if let Some(fps) = args.maybe::<[u32; 2]>("fps")? {
        work.set(Place::Film(id), &[Step::Field("fps")], &fps)?;
    }
    if let Some(start) = args.maybe::<String>("startTimecode")? {
        let form = start.replace(|c: char| c.is_ascii_digit(), "0");
        if form != "00:00:00:00" && form != "00:00:00;00" {
            let why = format!("\"startTimecode\" should not be \"{start}\"");
            return Err(Refusal::bad(why).fix("hours, minutes, seconds, frames: 01:00:00:00"));
        }
        work.set(Place::Film(id), &[Step::Field("startTimecode")], &start)?;
    }
    Ok(())
}
