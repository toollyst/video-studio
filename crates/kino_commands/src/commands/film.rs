use kino_document::{Film, FilmId, Place, Step};

use crate::args::Args;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end};

pub fn rename_project(work: &mut Work, args: &mut Args) -> Done {
    let name: String = args.take("name")?;
    work.set(Place::Project, &[Step::Field("name")], &name)
}

/// How shots are called from now on. Those that are there keep their numbers.
pub fn set_shot_numbers(work: &mut Work, args: &mut Args) -> Done {
    let style: String = args.take("style")?;
    if style != "tens" && style != "letters" {
        let why = format!("shots cannot be numbered in \"{style}\"");
        return Err(Refusal::bad(why).fix("tens is 012-0030, letters is 12A"));
    }
    work.set(Place::Project, &[Step::Field("shotNumbers")], &style)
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
    let old = work.film(id)?.size;
    let (size, aspect) = (args.maybe("size")?, args.maybe("aspect")?);
    let size = match aspect {
        Some(aspect) => Some(framed(size.unwrap_or(old), aspect)?),
        None => size,
    };
    if let Some(size) = size {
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

/// The size with this ratio that fills the smallest box of 16 to 9 around `size`, so that one
/// ratio after another never makes the picture smaller. A ratio that is higher than wide turns
/// the box. Both sides are even, because video files keep colors in pairs of points.
fn framed(size: [u32; 2], aspect: [u32; 2]) -> Done<[u32; 2]> {
    let [short, long] = [size[0].min(size[1]), size[0].max(size[1])].map(u128::from);
    let [low, high] = [aspect[0].min(aspect[1]), aspect[0].max(aspect[1])].map(u128::from);
    // The box is `whole / 9` long and `whole / 16` high.
    let whole = (long * 9).max(short * 16);
    let sides = if high * 9 >= low * 16 {
        [even(whole, 9), even(whole * low, 9 * high)]
    } else {
        [even(whole * high, 16 * low), even(whole, 16)]
    };
    let [Ok(long), Ok(short)] = sides.map(u32::try_from) else {
        return Err(Refusal::range("no picture can be that large"));
    };
    Ok(if aspect[0] < aspect[1] {
        [short, long]
    } else {
        [long, short]
    })
}

/// The even number nearest to `a / b`, and at least 2.
fn even(a: u128, b: u128) -> u128 {
    ((a + b) / (2 * b)).max(1) * 2
}
