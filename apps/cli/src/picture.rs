//! `kino picture` and `kino pictures`

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kino_engine::{
    Engine, Field, Files, FilmFrames, Picture, PlacementId, Project, camera_of_shot, first_film,
    frame_of, placement_name, seconds,
};
use kino_media::PngWriter;

use crate::args::Args;
use crate::{Stop, film_is_wrong, open, print};

pub fn picture(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(
        args,
        &["--at", "--frame", "--size", "--camera", "-o"],
        &["--report"],
    )?;
    let (at, frame) = (args.time("--at")?, args.frame("--frame")?);
    if at.is_some() == frame.is_some() {
        let (which, fix) = match at {
            Some(_) => ("both", "leave one of them out"),
            None => ("not", "add --at 2.5s or --frame 60"),
        };
        let what = format!("--at and --frame are {which} given");
        let why = "one of them says which frame it is";
        return Err(Stop::unable(what, why, fix));
    }
    let size = args.size("--size")?;
    let to = args.to("a.png")?;
    if !to.to_string_lossy().to_lowercase().ends_with(".png") {
        let what = format!("the picture cannot be called \"{}\"", to.display());
        let fix = "give it a name that ends with .png";
        return Err(Stop::unable(what, "it is written as PNG", fix));
    }

    let film = Film::open(&args.project)?;
    let n = match at {
        Some(at) => frame_of(&film.frames, at).ok_or_else(|| {
            let at = args.text("--at").unwrap_or_default();
            film.has_no(&format!("moment {at}"))
        })?,
        None => film.frame(frame.unwrap_or_default())?,
    };
    let camera = args.text("--camera");
    let camera = camera.map(|which| film.camera(n, &which)).transpose()?;
    let folder = to.parent().filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.unwrap_or(Path::new("."));
    if !folder.is_dir() {
        return Err(no_place(folder, "there is no such folder"));
    }

    let mut studio = Studio::new(&film, size, camera)?;
    studio.draw(n, &to)?;
    let said = format!("frame {n} of {}: {}\n", film.frames.frames, to.display());
    print(&said, "the answer")?;
    studio.report(&args, 0)
}

pub fn pictures(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(
        args,
        &["--from", "--to", "--size", "-o"],
        &["--again", "--report"],
    )?;
    let (from, to) = (args.frame("--from")?, args.frame("--to")?);
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        let what = format!("--from {from} comes after --to {to}");
        let why = "the pictures go from the first number to the second";
        return Err(Stop::unable(what, why, "give the smaller number to --from"));
    }
    let size = args.size("--size")?;
    let folder = args.to("pictures")?;

    let film = Film::open(&args.project)?;
    let from = film.frame(from.unwrap_or(0))?;
    let to = film.frame(to.unwrap_or(film.frames.frames - 1))?;
    fs::create_dir_all(&folder).map_err(|e| no_place(&folder, &e.to_string()))?;

    let mut studio = Studio::new(&film, size, None)?;
    let mut kept = 0;
    for n in from..=to {
        let path = folder.join(format!("film-{n:06}.png"));
        if !args.has("--again") && path.exists() {
            kept += 1;
        } else {
            studio.draw(n, &path)?;
        }
    }
    let mut said = format!("drawn: {}, already there: {kept}", studio.drawn);
    if kept > 0 {
        said += " (--again draws them again)";
    }
    print(&(said + "\n"), "the answer")?;
    studio.report(&args, kept)
}

fn no_place(folder: &Path, why: &str) -> Stop {
    let what = format!("nothing can be put into {}", folder.display());
    let fix = "make that folder, or give another place behind -o";
    Stop::unable(what, why, fix)
}

/// The film that is on screen: the first one of a project.
struct Film {
    files: Files,
    project: Project,
    size: [u32; 2],
    frames: FilmFrames,
}

impl Film {
    fn open(folder: &Path) -> Result<Self, Stop> {
        let (files, project) = open(folder)?;
        let id = first_film(&project).ok_or_else(|| {
            let what = "there is no film in this project";
            let why = "a picture is one frame of a film";
            Stop::wrong(what, why, "make a film with a shot in it")
        })?;
        let frames = FilmFrames::of(&project, id).map_err(film_is_wrong)?;
        let size = project.films[&id].size;
        Ok(Self {
            files,
            project,
            size,
            frames,
        })
    }

    fn frame(&self, n: i64) -> Result<i64, Stop> {
        let there = self.frames.at(n).map(|_| n);
        there.ok_or_else(|| self.has_no(&format!("frame {n}")))
    }

    fn has_no(&self, what: &str) -> Stop {
        let what = format!("the film has no {what}");
        let (frames, length) = (self.frames.frames, seconds(self.frames.length));
        let why = format!("it has {frames} frames and is {length} s long");
        let fix = match frames {
            0 => "give it a longer shot".into(),
            _ => format!("take a frame from 0 to {}", frames - 1),
        };
        Stop::wrong(what, why, fix)
    }

    /// The camera called `which` in the scene that frame `n` shows.
    fn camera(&self, n: i64, which: &str) -> Result<PlacementId, Stop> {
        let shot = self.frames.at(n).map(|(shot, _)| shot.shot);
        let shot = shot.ok_or_else(|| self.has_no(&format!("frame {n}")))?;
        camera_of_shot(&self.project, shot, which).map_err(|(what, why)| {
            let fix = "give another name or the id of the placement, or leave --camera out";
            Stop::wrong(what, why, fix)
        })
    }
}

/// Draws frames of a film into files. Opens the graphics card for the first one.
struct Studio<'a> {
    film: &'a Film,
    size: [u32; 2],
    camera: Option<PlacementId>,
    engine: Option<(Engine, Instant)>,
    /// Since the card is open, until the last file was there.
    took: Duration,
    drawn: i64,
    said: BTreeSet<String>,
}

impl<'a> Studio<'a> {
    fn new(
        film: &'a Film,
        size: Option<[u32; 2]>,
        camera: Option<PlacementId>,
    ) -> Result<Self, Stop> {
        let size = size.unwrap_or(film.size);
        if size.contains(&0) {
            let why = format!("its size is {}x{}", size[0], size[1]);
            let fix = "add --size 1920x1080";
            return Err(Stop::wrong("the film has no size", why, fix));
        }
        Ok(Self {
            film,
            size,
            camera,
            engine: None,
            took: Duration::ZERO,
            drawn: 0,
            said: BTreeSet::new(),
        })
    }

    fn draw(&mut self, n: i64, to: &Path) -> Result<(), Stop> {
        let (engine, since) = match &mut self.engine {
            Some(open) => open,
            none => none.insert(start(self.film, self.size)?),
        };
        let [width, height] = self.size;
        let drawn = engine.picture_of_film(&self.film.frames, n, self.camera, width, height);
        let drawn = pollster::block_on(drawn).map_err(|e| {
            let what = format!("frame {n} could not be drawn");
            Stop::unable(what, e.to_string(), "try again, or use a smaller --size")
        })?;
        let (picture, is) = drawn.ok_or_else(|| self.film.has_no(&format!("frame {n}")))?;
        write(to, &picture).map_err(|why| {
            let what = format!("{} cannot be written", to.display());
            let fix = "make room, close the program that has it open, or give another place";
            Stop::unable(what, why, fix)
        })?;
        self.took = since.elapsed();
        self.drawn += 1;

        let project = &self.film.project;
        let shot = &project.shots[&is.shot].1.number;
        let nothing = is.nothing.map(|why| (format!("shot {shot}"), why));
        let left_out = is.at.left_out.into_iter();
        let left_out = left_out.map(|(id, why)| (placement_name(project, id), why));
        for (name, why) in nothing.into_iter().chain(left_out) {
            let note = format!("not shown: {name}: {why}");
            if self.said.insert(note.clone()) {
                eprintln!("{note}");
            }
        }
        Ok(())
    }

    fn report(&self, args: &Args, kept: i64) -> Result<(), Stop> {
        if !args.has("--report") {
            return Ok(());
        }
        let card = self.engine.as_ref().map(|(engine, _)| engine.card_name());
        let mut name = String::new();
        card.write().write_line(&mut name);
        let (name, drawn, took) = (name.trim_end(), self.drawn, self.took.as_secs_f64());
        let said = format!(
            "{{\"card\":{name},\"drawn\":{drawn},\"kept\":{kept},\"seconds\":{took:.3}}}\n"
        );
        print(&said, "the report")
    }
}

fn start(film: &Film, size: [u32; 2]) -> Result<(Engine, Instant), Stop> {
    // Only to say how long it took. No picture depends on it.
    #[allow(clippy::disallowed_methods)]
    let since = Instant::now();
    let mut engine = pollster::block_on(Engine::without_screen()).map_err(|e| {
        let fix = "install the driver of the graphics card, or use a computer that has one";
        Stop::unable("there is no graphics card to draw with", e.to_string(), fix)
    })?;
    let (most, [width, height]) = (engine.largest_side(), size);
    if width.max(height) > most {
        let what = format!("a picture of {width}x{height} is too large");
        let why = format!("the graphics card draws up to {most} points on a side");
        return Err(Stop::unable(what, why, "use a smaller --size"));
    }
    engine.open(&film.files).map_err(|remark| {
        let fix = "correct this line, or take an older copy of the file";
        Stop::wrong("the project cannot be read", remark.to_string(), fix)
    })?;
    Ok((engine, since))
}

/// First next to its place, and there under its name when it is whole. Whoever finds a picture
/// finds all of it, even when this program was stopped on the way.
fn write(to: &Path, picture: &Picture) -> Result<(), String> {
    let mut beside = to.as_os_str().to_owned();
    // Two programs may draw into the same folder.
    beside.push(format!(".{}.new", std::process::id()));
    let beside = PathBuf::from(beside);
    let moved = || fs::rename(&beside, to).map_err(|e| e.to_string());
    let written = fill(&beside, picture).and_then(|()| moved());
    if written.is_err() {
        // What is wrong is said already.
        let _ = fs::remove_file(&beside);
    }
    written
}

fn fill(path: &Path, picture: &Picture) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut png = PngWriter::new(BufWriter::new(file), picture.width, picture.height)?;
    for row in picture.rgba.chunks_exact(4 * picture.width as usize) {
        png.row(row)?;
    }
    let file = png.finish()?.into_inner().map_err(|e| e.to_string())?;
    // Without this, a computer that loses its power can leave an empty file under the name.
    file.sync_all().map_err(|e| e.to_string())
}
