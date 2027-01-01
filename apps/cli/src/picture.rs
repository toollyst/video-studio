//! `kino picture` and `kino pictures`

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kino_engine::{
    Engine, Field, Files, FilmFrames, FilmId, FilmMoment, Folder, Pace, Part, Parts, Picture,
    PlacementId, Project, ShotId, Time, Timecode, camera_of_shot, first_film, frame_of,
    placement_name, seconds, timecode_of,
};
use kino_media::{PhotoFormat, PhotoWriter};

use crate::args::{Args, Look, cannot_be, time};
use crate::new_file::NewFile;
use crate::{Stop, defaults, film_is_wrong, open, print};

pub fn picture(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(
        args,
        &[
            "--at",
            "--frame",
            "--size",
            "--samples",
            "--ways",
            "--stack",
            "--look",
            "--camera",
            "--what",
            "--bits",
            "--quality",
            "-o",
        ],
        &["--transparent", "--report"],
    )?;
    let (at, frame) = (args.text("--at"), args.frame("--frame")?);
    if at.is_some() == frame.is_some() {
        let (which, fix) = match at {
            Some(_) => ("both", "leave one of them out"),
            None => ("not", "add --at 2.5s, --at 7:05 or --frame 60"),
        };
        let what = format!("--at and --frame are {which} given");
        let why = "one of them says which frame it is";
        return Err(Stop::unable(what, why, fix));
    }
    let (size, look) = (args.size("--size")?, args.look()?);
    let (to, end) = args.one_file(&[".png", ".jpg", ".jpeg"])?;
    let asked = Asked::read(&args, end != ".png")?;

    let film = Film::open(&args.project)?;
    let n = match at {
        Some(at) => film.moment(&at)?,
        None => film.frame(frame.unwrap_or_default())?,
    };
    let camera = args.text("--camera");
    let camera = camera.map(|which| film.camera(n, &which)).transpose()?;
    let what = args.text("--what");
    if let Some(what) = &what
        && (what != "plan" || camera.is_some())
    {
        let why = match camera {
            Some(_) => "a camera films, and a plan is seen from above",
            None => "the one thing that can be shown instead of what is filmed is a plan",
        };
        let fix = "add --what plan, or leave one of them out";
        return Err(Stop::unable(format!("--what is \"{what}\""), why, fix));
    }
    if what.is_some() && (asked.is_open || asked.is_deep) {
        let why = "a plan is on paper, and has the 8 bits of a screen";
        let fix = "leave --transparent and --bits out, or --what";
        return Err(Stop::unable("this plan cannot be made", why, fix));
    }
    has_place(&to)?;

    let mut studio = Studio::new(&film, (size, look), camera)?;
    studio.is_plan = what.is_some();
    studio.draw(n, &to, asked)?;
    let (name, all) = (film.names.write(n), film.frames.frames);
    let said = format!("frame {n} ({name}) of {all}: {}\n", to.display());
    print(&said, "the answer")?;
    studio.report(&args, 0)
}

pub fn pictures(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(
        args,
        &[
            "--shots",
            "--from",
            "--to",
            "--size",
            "--samples",
            "--ways",
            "--stack",
            "--look",
            "--bits",
            "-o",
        ],
        &["--transparent", "--again", "--progress", "--report"],
    )?;
    let ends = args.range()?;
    let (size, look) = (args.size("--size")?, args.look()?);
    let asked = Asked::read(&args, false)?;
    let folder = args.to("pictures")?;

    let film = Film::open(&args.project)?;
    let parts = film.parts(&args, ends)?;
    fs::create_dir_all(&folder).map_err(|e| no_place(&folder, &e.to_string()))?;

    let mut studio = Studio::new(&film, (size, look), None)?;
    let mut kept = 0;
    let mut progress = Progress::new(&args, parts.frames().unsigned_abs());
    for n in parts.each().iter().cloned().flatten() {
        let path = folder.join(format!("film-{n:06}.png"));
        let draws = args.has("--again") || !path.exists();
        if draws {
            studio.draw(n, &path, asked)?;
        } else {
            kept += 1;
        }
        progress.done(draws);
    }
    let mut said = format!("drawn: {}, already there: {kept}", studio.drawn);
    if kept > 0 {
        said += " (--again draws them again)";
    }
    print(&(said + "\n"), "the answer")?;
    studio.report(&args, kept)
}

/// What kind of file somebody wants.
#[derive(Clone, Copy)]
struct Asked {
    is_jpeg: bool,
    is_open: bool,
    is_deep: bool,
    quality: Option<u32>,
}

impl Asked {
    fn read(args: &Args, is_jpeg: bool) -> Result<Self, Stop> {
        let why = "a color has 8 or 16 bits in a PNG";
        let is_deep = args.one_of("--bits", &[(8, false), (16, true)], why)?;
        let read = |text: &str| text.parse().ok().filter(|n| (1..=100).contains(n));
        let why = "it goes from 1, for the smallest file, to 100, for the best one";
        let quality = args.value("--quality", read, why, "90")?;
        let is_open = args.has("--transparent");
        let is_deep = is_deep.unwrap_or(false);
        let wrong = match (is_jpeg, is_open, is_deep, quality) {
            (true, true, _, _) => Some("nothing can be transparent in a JPG"),
            (true, _, true, _) => Some("a JPG has 8 bits for a color"),
            (false, _, _, Some(_)) => Some("nothing gets lost in a PNG, so it has no --quality"),
            _ => None,
        };
        if let Some(why) = wrong {
            let (what, fix) = match is_jpeg {
                true => ("a JPG", "give the file a name that ends with .png"),
                false => ("a PNG", "give the file a name that ends with .jpg"),
            };
            let what = format!("{what} like that cannot be made");
            return Err(Stop::unable(what, why, fix));
        }
        Ok(Self {
            is_jpeg,
            is_open,
            is_deep,
            quality,
        })
    }

    fn format(self, usual: u32) -> PhotoFormat {
        let Self {
            is_open, is_deep, ..
        } = self;
        match self.is_jpeg {
            true => PhotoFormat::Jpeg {
                quality: self.quality.unwrap_or(usual),
            },
            false => PhotoFormat::Png { is_deep, is_open },
        }
    }
}

/// Says after every frame how far it is, when somebody wants to know.
pub struct Progress {
    says: bool,
    all: u64,
    done: u64,
    pace: Pace,
    since: Instant,
}

impl Progress {
    pub fn new(args: &Args, all: u64) -> Self {
        Self {
            says: args.has("--progress"),
            all,
            done: 0,
            pace: Pace::default(),
            since: now(),
        }
    }

    /// One more is done. What was there already says nothing about how long the others take.
    pub fn done(&mut self, counts: bool) {
        let since = std::mem::replace(&mut self.since, now());
        if counts {
            let took = self.since.duration_since(since);
            self.pace.took(took.as_secs_f64() * 1000.0);
        }
        self.done += 1;
        if self.says {
            let left = self.pace.left((self.all - self.done) as f64);
            let left = left.map_or("measuring".into(), |left| format!("{left:.1} s left"));
            eprintln!("{} of {}, {left}", self.done, self.all);
        }
    }
}

/// Only to say how long something takes. No picture depends on it.
#[allow(clippy::disallowed_methods)]
fn now() -> Instant {
    Instant::now()
}

/// Whether a file can be there: its folder is, and no other folder has its name.
pub fn has_place(to: &Path) -> Result<(), Stop> {
    if to.is_dir() {
        let what = format!("{} cannot be written", to.display());
        let fix = "put the name of a file behind -o";
        return Err(Stop::unable(what, "it is a folder", fix));
    }
    let folder = to.parent().filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.unwrap_or(Path::new("."));
    if folder.is_dir() {
        return Ok(());
    }
    Err(no_place(folder, "there is no such folder"))
}

pub fn no_place(folder: &Path, why: &str) -> Stop {
    let what = format!("nothing can be put into {}", folder.display());
    let fix = "make that folder, or give another place behind -o";
    Stop::unable(what, why, fix)
}

/// The film that is on screen: the first one of a project.
pub struct Film {
    pub folder: PathBuf,
    files: Files,
    pub project: Project,
    pub id: FilmId,
    pub size: [u32; 2],
    /// Frames in seconds: `[24000, 1001]`.
    pub rate: [u32; 2],
    pub frames: FilmFrames,
    /// What the frames are called.
    names: Timecode,
}

impl Film {
    pub fn open(folder: &Path) -> Result<Self, Stop> {
        let (files, project) = open(folder)?;
        let id = first_film(&project).ok_or_else(|| {
            let what = "there is no film in this project";
            if let Some(held) = project.held.first() {
                let why = format!("{}, line {}: {}", held.file, held.line, held.say);
                return Stop::wrong(what, why, "see what is wrong with: kino check");
            }
            let why = "a picture is one frame of a film";
            Stop::wrong(what, why, "make a film with a shot in it")
        })?;
        let frames = FilmFrames::of(&project, id).map_err(film_is_wrong)?;
        let names = timecode_of(&project, id).map_err(|why| film_is_wrong(why.say))?;
        let (size, rate) = (project.films[&id].size, project.films[&id].fps);
        Ok(Self {
            folder: folder.into(),
            files,
            project,
            id,
            size,
            rate,
            frames,
            names,
        })
    }

    /// The frame that is on screen at a moment, or that has this name.
    fn moment(&self, text: &str) -> Result<i64, Stop> {
        let n = match time(text).filter(|at| *at >= Time::default()) {
            Some(at) => frame_of(&self.frames, at),
            None => {
                let read = self.names.read(text, Time::default());
                let read = read.map_err(|why| cannot_be("--at", text, &why.say, &why.fix))?;
                self.frames.at(read.frame).map(|_| read.frame)
            }
        };
        n.ok_or_else(|| self.has_no(&format!("moment {text}")))
    }

    fn frame(&self, n: i64) -> Result<i64, Stop> {
        let there = self.frames.at(n).map(|_| n);
        there.ok_or_else(|| self.has_no(&format!("frame {n}")))
    }

    /// What is wanted of the film: only some shots, and nothing before the first or after the last
    /// of these two frames. All of it when nothing is said.
    pub fn parts(&self, args: &Args, [from, to]: [Option<i64>; 2]) -> Result<Parts, Stop> {
        let from = self.frame(from.unwrap_or(0))?;
        let end = self.frame(to.unwrap_or(self.frames.frames - 1))? + 1;
        let shots = args.text("--shots");
        let shots = shots.map(|shots| self.shots(&shots)).transpose()?;
        Parts::of(&self.frames, shots.as_deref(), from..end).map_err(|why| {
            let fix = "give other frames to --from and --to, or other shots";
            Stop::wrong("nothing of the film is left", why, fix)
        })
    }

    /// The shots with these numbers or ids.
    pub fn shots(&self, text: &str) -> Result<Vec<ShotId>, Stop> {
        let mut found = Vec::new();
        let there: Vec<_> = self.frames.shots.iter().map(|shot| shot.shot).collect();
        let number = |id: &ShotId| &self.project.shots[id].1.number;
        for which in text.split(',').map(str::trim) {
            let before = found.len();
            let is_meant = |id: &ShotId| number(id) == which || ShotId::parse(which) == Some(*id);
            found.extend(there.iter().copied().filter(is_meant));
            if found.len() == before {
                let all: Vec<_> = there.iter().map(|id| number(id).as_str()).collect();
                let what = format!("the film has no shot \"{which}\"");
                let why = format!("its shots are {}", all.join(", "));
                let fix = "give some of these numbers, with a comma between two of them";
                return Err(Stop::wrong(what, why, fix));
            }
        }
        Ok(found)
    }

    fn has_no(&self, what: &str) -> Stop {
        let what = format!("the film has no {what}");
        let (frames, length) = (self.frames.frames, seconds(self.frames.length));
        let why = format!("it has {frames} frames and is {length} s long");
        let fix = match frames {
            0 => "turn a shot on or give it a longer shot".into(),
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

/// Draws frames of a film. Opens the graphics card for the first one.
pub struct Studio<'a> {
    film: &'a Film,
    size: [u32; 2],
    look: Look,
    camera: Option<PlacementId>,
    /// How good a JPG is when nobody says it.
    jpeg: u32,
    /// Whether the scene is seen from above, instead of what is filmed.
    is_plan: bool,
    engine: Option<Engine>,
    /// When the first card was opened.
    since: Option<Instant>,
    /// From then until the last file was there.
    took: Duration,
    drawn: i64,
    said: BTreeSet<String>,
}

impl<'a> Studio<'a> {
    pub fn new(
        film: &'a Film,
        (size, look): (Option<[u32; 2]>, Look),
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
            look,
            camera,
            jpeg: defaults::usual()?.work().photo.jpeg as u32,
            is_plan: false,
            engine: None,
            since: None,
            took: Duration::ZERO,
            drawn: 0,
            said: BTreeSet::new(),
        })
    }

    /// Draws a frame into a file.
    fn draw(&mut self, n: i64, to: &Path, asked: Asked) -> Result<(), Stop> {
        let format = asked.format(self.jpeg);
        if self.is_plan {
            let picture = self.picture(n)?;
            write(to, &picture, format).map_err(|why| not_written(to, &why))?;
        } else {
            self.photo(n, to, (asked, format))?;
        }
        self.took = self.since.map_or(self.took, |since| since.elapsed());
        self.drawn += 1;
        Ok(())
    }

    /// Draws a frame of any size, part by part, and writes each row of parts as soon as it is there.
    fn photo(
        &mut self,
        n: i64,
        to: &Path,
        (asked, format): (Asked, PhotoFormat),
    ) -> Result<(), Stop> {
        self.since.get_or_insert_with(now);
        let (film, size, camera) = (self.film, self.size, self.camera);
        let drawn = drawn(
            &mut self.engine,
            || start(film, None, &self.look),
            |engine| {
                let export = engine.export(film.id, &Part::default())?.through(camera);
                let wanted = export.wanted(size, asked.is_open, asked.is_deep);
                let Some(photo) = engine.photo(&export, n, wanted)? else {
                    return Ok(Ok(None));
                };
                // What is not because of the card is not tried again.
                let (new, mut file) = match begin(to, size, format) {
                    Ok(begun) => begun,
                    Err(why) => return Ok(Err(why)),
                };
                let [across, down] = photo.parts();
                for row in 0..down {
                    let mut pieces = Vec::new();
                    for which in (0..across).map(|column| row * across + column) {
                        let piece = engine.part_of_photo(&export, &photo, which);
                        let piece = pollster::block_on(piece).map_err(|e| e.to_string())?;
                        pieces.push((piece.size[0], piece.rgba));
                    }
                    if let Err(why) = file.beside(&pieces) {
                        return Ok(Err(why));
                    }
                }
                Ok(end(new, file).map(|()| Some(photo.shows().clone())))
            },
            Engine::lost_card,
            |why| {
                eprintln!("the graphics card stopped at frame {n}, so it was opened again: {why}");
            },
        )?;
        let is = drawn.map_err(|why| not_drawn(n, why))?;
        let is = is.map_err(|why| not_written(to, &why))?;
        let is = is.ok_or_else(|| self.film.has_no(&format!("frame {n}")))?;
        self.say_what_is_missing(is);
        Ok(())
    }

    /// Draws a frame, and says what is not in it if nobody has heard it yet.
    pub fn picture(&mut self, n: i64) -> Result<Picture, Stop> {
        self.since.get_or_insert_with(now);
        let (film, size, camera, is_plan) = (self.film, self.size, self.camera, self.is_plan);
        let drawn = drawn(
            &mut self.engine,
            || start(film, Some(size), &self.look),
            |engine| {
                let [width, height] = size;
                let frames = &film.frames;
                let picture = if is_plan {
                    pollster::block_on(engine.plan_of_film(frames, n, None, (width, height)))
                } else {
                    pollster::block_on(engine.picture_of_film(frames, n, camera, width, height))
                };
                picture.map_err(|e| e.to_string())
            },
            Engine::lost_card,
            |why| {
                eprintln!("the graphics card stopped at frame {n}, so it was opened again: {why}");
            },
        )?;
        let drawn = drawn.map_err(|why| not_drawn(n, why))?;
        let (picture, is) = drawn.ok_or_else(|| self.film.has_no(&format!("frame {n}")))?;
        self.say_what_is_missing(is);
        Ok(picture)
    }

    fn say_what_is_missing(&mut self, is: FilmMoment) {
        let project = &self.film.project;
        let shot = &project.shots[&is.shot].1.number;
        let nothing = is.nothing.map(|why| (format!("shot {shot}"), why));
        let bad = self.engine.iter().flat_map(Engine::bad_pictures);
        let left_out = is.at.left_out.into_iter();
        let left_out = left_out.map(|(id, why)| (placement_name(project, id), why));
        for (name, why) in nothing.into_iter().chain(left_out).chain(bad) {
            let note = format!("not as it should be: {name}: {why}");
            if self.said.insert(note.clone()) {
                eprintln!("{note}");
            }
        }
    }

    fn report(&self, args: &Args, kept: i64) -> Result<(), Stop> {
        if !args.has("--report") {
            return Ok(());
        }
        let card = self.engine.as_ref().map(Engine::card_name);
        let mut name = String::new();
        card.write().write_line(&mut name);
        let (name, drawn, took) = (name.trim_end(), self.drawn, self.took.as_secs_f64());
        let cost = self.engine.as_ref().map(Engine::cost);
        let last = cost.as_deref().map_or("null", str::trim_end);
        let said = format!(
            "{{\"card\":{name},\"drawn\":{drawn},\"kept\":{kept},\"seconds\":{took:.3},\"last\":{last}}}\n"
        );
        print(&said, "the report")
    }
}

/// Draws one frame with the card that is open. A card can stop at any time: then this opens
/// another one and draws the same frame again, but only once. A frame that makes every card stop
/// would never end. The inner error is why the frame could not be drawn.
fn drawn<E, T>(
    engine: &mut Option<E>,
    mut open: impl FnMut() -> Result<E, Stop>,
    mut draw: impl FnMut(&mut E) -> Result<T, String>,
    lost: impl Fn(&E) -> Option<String>,
    mut say: impl FnMut(&str),
) -> Result<Result<T, String>, Stop> {
    let mut again = false;
    loop {
        let one = match &mut *engine {
            Some(one) => one,
            none => none.insert(open()?),
        };
        let why = match draw(one) {
            Ok(is) => return Ok(Ok(is)),
            Err(why) => why,
        };
        let Some(lost) = lost(one).filter(|_| !again) else {
            return Ok(Err(why));
        };
        *engine = None;
        *engine = Some(open()?);
        say(&lost);
        again = true;
    }
}

/// Opens the card. `whole` is how large a picture is that is drawn in one piece.
pub fn start(film: &Film, whole: Option<[u32; 2]>, look: &Look) -> Result<Engine, Stop> {
    let mut engine = pollster::block_on(Engine::start()).map_err(|e| {
        let fix = "install the driver of the graphics card, or use a computer that has one";
        Stop::unable("there is no graphics card to draw with", e.to_string(), fix)
    })?;
    let (most, [width, height]) = (engine.largest_side(), whole.unwrap_or_default());
    if width.max(height) > most {
        let what = format!("a picture of {width}x{height} is too large");
        let why = format!("the graphics card draws up to {most} points on a side");
        return Err(Stop::unable(what, why, "use a smaller --size"));
    }
    engine.take_usual(defaults::usual()?);
    engine.read_pictures_from(Folder::new(&film.folder));
    engine.open(&film.files).map_err(|remark| {
        let fix = "correct this line, or take an older copy of the file";
        Stop::wrong("the project cannot be read", remark.to_string(), fix)
    })?;
    engine.see_all_layers();
    let set = engine.set_quality(&look.with(!engine.is_software())?);
    set.map_err(|why| Stop::unable("the pictures cannot be made like that", why, "leave it out"))?;
    Ok(engine)
}

fn not_drawn(n: i64, why: String) -> Stop {
    let what = format!("frame {n} could not be drawn");
    Stop::unable(what, why, "try again, or use a smaller --size")
}

pub fn not_written(to: &Path, why: &str) -> Stop {
    let what = format!("{} cannot be written", to.display());
    let fix = "make room, close the program that has it open, or give another place";
    Stop::unable(what, why, fix)
}

/// A whole picture as a PNG with the 8 bits of a screen.
pub fn write_png(to: &Path, picture: &Picture) -> Result<(), String> {
    let (is_deep, is_open) = (false, false);
    write(to, picture, PhotoFormat::Png { is_deep, is_open })
}

type Writer = PhotoWriter<BufWriter<File>>;

fn begin(to: &Path, size: [u32; 2], format: PhotoFormat) -> Result<(NewFile, Writer), String> {
    let (new, file) = NewFile::create(to)?;
    Ok((new, PhotoWriter::new(BufWriter::new(file), size, format)?))
}

fn end(new: NewFile, file: Writer) -> Result<(), String> {
    let file = file.finish()?.into_inner().map_err(|e| e.to_string())?;
    new.commit(file)
}

fn write(to: &Path, picture: &Picture, format: PhotoFormat) -> Result<(), String> {
    let (new, mut file) = begin(to, [picture.width, picture.height], format)?;
    for row in picture.rgba.chunks_exact(4 * picture.width as usize) {
        file.row(row)?;
    }
    end(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws ten frames with cards that stop at the frames in `stops`, each as often as it is
    /// there. `gone` is whether the card is gone when it fails. Gives the frames that were
    /// drawn, how many cards that took and how often it was said.
    fn film(stops: &[i64], gone: bool) -> (Result<Vec<i64>, String>, i32, usize) {
        let (mut stops, mut opened, mut said) = (stops.to_vec(), 0, 0);
        let mut card = None;
        let mut frame = |n| {
            let open = || {
                opened += 1;
                Ok(())
            };
            let draw = |(): &mut ()| match stops.iter().position(|stop| *stop == n) {
                Some(at) => Err(format!("{} stopped", stops.remove(at))),
                None => Ok(n),
            };
            let lost = |(): &()| gone.then(|| "gone".into());
            drawn(&mut card, open, draw, lost, |_| said += 1).unwrap_or_else(|_| unreachable!())
        };
        let all = (0..10).map(&mut frame).collect();
        (all, opened, said)
    }

    #[test]
    fn a_film_goes_on_with_the_same_frame_when_the_card_stops() {
        let all: Vec<i64> = (0..10).collect();
        assert_eq!(film(&[], true), (Ok(all.clone()), 1, 0));
        assert_eq!(film(&[3], true), (Ok(all.clone()), 2, 1));
        assert_eq!(film(&all, true), (Ok(all.clone()), 11, 10));
        assert_eq!(film(&[3, 3], true), (Err("3 stopped".into()), 2, 1));
        // What is not because of the card would only fail once more.
        assert_eq!(film(&[3], false), (Err("3 stopped".into()), 1, 0));
    }
}
