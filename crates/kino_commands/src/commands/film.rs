use kino_document::range::{self, RANGES};
use kino_document::{Film, FilmId, Output, Place, Step};
use kino_math::{FrameRate, Timecode};

use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, at_the_end};

define! {
    /// Gives the project another name.
    Command "project.rename" => rename_project, Edit, Quick,
        ["프로젝트 이름 바꾸기", "Rename the project"],
    RenameProject {
        /// What it is called from now on.
        name: Called,
    }

    /// Says how shots are numbered from now on. Those that are there keep their numbers.
    Command "project.setShotNumbers" => set_shot_numbers, Edit, Quick,
        ["샷 번호 매기는 법", "Choose how shots are numbered"],
    SetShotNumbers {
        /// `tens` is 012-0030, `letters` is 12A.
        style: String where ["tens", "letters"],
    }

    /// Makes a film without any shot.
    Command "film.create" => create, Edit, Quick, ["영화 만들기", "Make a film"],
    Create {
        /// The new film.
        id: FilmId = new,
        /// What it is called.
        name: Called,
    }

    /// Changes the size, the frame rate or the first timecode of a film. Only what is given
    /// changes.
    Command "film.setFormat" => set_format, Edit, Quick,
        ["영화 규격 바꾸기", "Change the format of a film"],
    SetFormat {
        /// The film.
        film: FilmId,
        /// How many points a picture has, across and down.
        size: Option<[u32; 2]> => ["[1920,1080]"],
        /// The ratio of the sides. The size becomes the one with this ratio.
        aspect: Option<[u32; 2]>,
        /// So many frames in so many seconds.
        fps: Option<[u32; 2]> => ["[24,1]", "[25,1]", "[30000,1001]"],
        /// What the first frame is called: hours, minutes, seconds, frames. With `;` before the
        /// frames, 29.97 and 59.94 are counted with drop frame. When only the rate changes, it
        /// becomes one that there is.
        start_timecode as "startTimecode": Option<String> => ["\"01:00:00:00\""],
    }

    /// Changes how the light of a film becomes colors, and what is done to it before that. Only
    /// what is given changes.
    Command "film.setGrade" => set_grade, Edit, Quick,
        ["영화의 색 바꾸기", "Change the colors of a film"],
    SetGrade {
        /// The film.
        film: FilmId,
        /// The way from light to the colors of a screen.
        transform: Option<String> where ["aces2", "agx", "plain"],
        /// In stops: 1 is twice the light. From -20 to 20.
        bright: Option<f64> => ["1"],
        /// How far bright and dark are from each other, from 0 to 10. 1 is as it is.
        contrast: Option<f64> => ["1.2"],
        /// In kelvin, from 1000 to 15000. More is warmer, and 6500 is as it is.
        temperature: Option<f64> => ["5000"],
        /// Above 0 more magenta, below 0 more green, from -150 to 150.
        tint: Option<f64> => ["10"],
        /// Whether colors that are too strong for the screen are pulled in.
        compress: Option<bool>,
    }
}

fn rename_project(work: &mut Work, RenameProject { name }: RenameProject) -> Done {
    work.set(Place::Project, &[Step::Field("name")], &name.some()?)
}

fn set_shot_numbers(work: &mut Work, SetShotNumbers { style }: SetShotNumbers) -> Done {
    if style != "tens" && style != "letters" {
        let why = format!("shots cannot be numbered in \"{style}\"");
        return Err(Refusal::bad(why).fix("tens is 012-0030, letters is 12A"));
    }
    work.set(Place::Project, &[Step::Field("shotNumbers")], &style)
}

fn create(work: &mut Work, Create { id, name }: Create) -> Done {
    let film = Film {
        id,
        name: name.some()?,
        order: at_the_end(work.project.films.values().map(|film| &film.order))?,
        output: Output::newest("aces2"),
        ..Film::default()
    };
    work.create(Place::Film(id), &film)
}

fn set_format(work: &mut Work, args: SetFormat) -> Done {
    let id = args.film;
    let film = work.film(id)?;
    let (size, fps, start) = (film.size, film.fps, film.start_timecode.clone());
    let size = match args.aspect {
        Some(aspect) => Some(framed(args.size.unwrap_or(size), aspect)?),
        None => args.size,
    };
    if let Some(size) = size {
        work.set(Place::Film(id), &[Step::Field("size")], &size)?;
    }
    if let Some(fps) = args.fps {
        work.set(Place::Film(id), &[Step::Field("fps")], &fps)?;
    }
    let is_now = args.fps.unwrap_or(fps);
    let [before, after] = [fps, is_now].map(|[frames, seconds]| FrameRate::new(frames, seconds));
    // A start that nobody speaks of goes along when the new rate has no such frame.
    let moved = || Timecode::moved(&start, before?, after?);
    if let Some(start) = args.start_timecode.or_else(moved) {
        within(range::timecode(&start, is_now))?;
        work.set(Place::Film(id), &[Step::Field("startTimecode")], &start)?;
    }
    Ok(())
}

fn set_grade(work: &mut Work, args: SetGrade) -> Done {
    let id = args.film;
    work.film(id)?;
    if let Some(name) = args.transform {
        if !Output::KNOWN.iter().any(|(is, _)| *is == name) {
            let why = format!("there is no color transform \"{name}\"");
            return Err(Refusal::bad(why).fix("they are aces2, agx and plain"));
        }
        let output = Output::newest(&name);
        work.set(Place::Film(id), &[Step::Field("output")], &output)?;
    }
    let numbers = [args.bright, args.contrast, args.temperature, args.tint];
    for (at, ((name, ..), is)) in RANGES.into_iter().zip(numbers).enumerate() {
        let Some(is) = is else {
            continue;
        };
        within(range::grade(at, is))?;
        let at = [Step::Field("grade"), Step::Field(name)];
        work.set(Place::Film(id), &at, &is)?;
    }
    if let Some(compress) = args.compress {
        let at = [Step::Field("grade"), Step::Field("compress")];
        work.set(Place::Film(id), &at, &compress)?;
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
