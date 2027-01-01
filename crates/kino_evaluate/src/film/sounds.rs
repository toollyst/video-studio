//! What is heard in a film: when every sound begins and ends, and which ones cannot be heard yet.

use std::cell::RefCell;
use std::collections::BTreeMap;

use kino_document::{
    Audio, BusId, FilmId, Home, Is, Keys, Lost, Map, Project, Row, SceneId, ShotId, Sound, Track,
    Value,
};
use kino_frame::{Heard, Joined, Sounding};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::film::film_time::Shows;
use crate::film::time_map::scene_time;
use crate::film::{FilmFrames, scene_of};
use crate::layers::keys::amount_at;

const NO_TIME: Time = Time::from_flicks(0);
/// How many thousandths of a second it takes to begin in the middle of a sound, or to end there,
/// so that nobody hears a click. Whoever wants to hear it go gives it a fade.
const SOFT: i64 = 5;
/// Quieter than this, in dB, is silent.
const SILENT: f64 = -200.0;

/// One of the sounds of a film.
#[derive(Clone, Debug, PartialEq)]
pub struct FilmSound<'a> {
    /// What is written about it.
    pub sound: &'a Sound,
    /// The shot that it goes along with.
    pub shot: Option<ShotId>,
    /// Every time that it is heard, from the first one on. None when nobody can say it yet. What
    /// goes along with a scene is heard whenever its moment is seen.
    pub rings: Vec<Ring>,
    /// Whether its track is on.
    pub on: bool,
    /// Whether it is heard.
    pub heard: bool,
    /// What is not as it should be, for people.
    pub say: Vec<String>,
}

impl FilmSound<'_> {
    /// Where in the film it begins for the first time.
    #[must_use]
    pub fn start(&self) -> Option<Time> {
        self.rings.first().map(|ring| ring.start)
    }

    /// Where that ends. `None` when that is where its file ends.
    #[must_use]
    pub fn end(&self) -> Option<Time> {
        self.rings.first()?.end
    }
}

/// One time that a sound is heard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ring {
    /// The shot in which it begins, or with which it goes along.
    pub shot: Option<ShotId>,
    /// Where in the film it begins.
    pub start: Time,
    /// Where it ends. `None` when that is where its file ends.
    pub end: Option<Time>,
    /// How much of the sound was over by then, because its scene is only seen from there on.
    pub late: Time,
    /// Whether it begins in the middle, or ends before it is over, only because of the pictures.
    pub soft: [bool; 2],
}

/// The number of the sample that is nearest to a moment.
#[must_use]
pub fn sample_at(time: Time, rate: u32) -> i64 {
    let second = i128::from(FLICKS_PER_SECOND);
    let all = i128::from(time.flicks()) * i128::from(rate);
    // Every time that there is has room for its samples, because a second has more flicks.
    (all + second / 2).div_euclid(second) as i64
}

/// Louder than this, in dB, is nothing, so that all sums stay numbers.
const LOUDEST: f64 = 100.0;
/// How loud a sound is that changes is calculated once for so many samples.
const STEP: i64 = 480;

/// So many times as loud, or as quiet, as this in dB says.
fn times(gain: &Value<f64>, time: Time) -> f32 {
    let db = amount_at(gain, time).unwrap_or(0.0);
    if db > SILENT {
        kino_math::pow(10.0, db.min(LOUDEST) / 20.0) as f32
    } else {
        0.0
    }
}

/// How loud a sound is at samples of its file, of which only those between `first` and `last`
/// are heard.
fn gains(gain: &Value<f64>, rate: u32, first: i64, last: i64) -> Vec<(i64, f32)> {
    let at = |sample: i64| {
        let flicks = i128::from(sample) * i128::from(FLICKS_PER_SECOND) / i128::from(rate);
        (sample, times(gain, Time::from_flicks(flicks as i64)))
    };
    let Value::Keys(Keys { keys, .. }) = gain else {
        return vec![at(0)];
    };
    let ends = [keys.first(), keys.last()];
    let ends = ends.map(|key| sample_at(key.map_or(NO_TIME, |key| key.t), rate));
    let [from, to] = ends.map(|at| at.clamp(first, last.max(first)));
    let steps = from.div_euclid(STEP)..=to.div_euclid(STEP) + 1;
    steps.map(|step| at(step * STEP)).collect()
}

/// The buses with the one that is heard in the end first, and each of the others after the one it
/// goes into. And where each of them stands then.
fn buses_of(audio: &Audio) -> (Vec<Joined>, BTreeMap<BusId, usize>) {
    let master = audio.buses.iter().find(|bus| bus.kind == "master");
    let gain = master.map_or(1.0, |bus| times(&bus.gain, NO_TIME));
    let mut buses = vec![Joined { to: 0, gain }];
    let mut places = kino_math::map(master.iter().map(|bus| (bus.id, 0)));
    let mut left: Vec<_> = audio.buses.iter().collect();
    left.retain(|bus| !places.contains_key(&bus.id));
    while !left.is_empty() {
        let ready = left.iter().position(|bus| {
            let goes = bus.to.filter(|to| left.iter().any(|one| one.id == *to));
            goes.is_none()
        });
        // Those that only go into each other are heard all the same.
        let bus = left.remove(ready.unwrap_or(0));
        let to = bus.to.and_then(|to| places.get(&to)).copied();
        places.insert(bus.id, buses.len());
        buses.push(Joined {
            to: to.unwrap_or(0),
            gain: times(&bus.gain, NO_TIME),
        });
    }
    (buses, places)
}

/// A shot that shows a scene, and what comes after it.
struct Stay {
    shot: ShotId,
    /// Which one of the film it is.
    number: usize,
    /// When it begins and ends in the film.
    ends: [i64; 2],
    /// The moment of the scene with which it begins.
    begins: i64,
    /// Whether its scene goes backwards there. What is heard never does.
    is_back: bool,
    /// When the film goes on to another scene, and the end of the shot after that.
    leaves: [i64; 2],
}

/// What a film shows of a scene: all shots of it, and where a moment is seen.
struct Visits<'a> {
    stays: Vec<Stay>,
    shows: Shows<'a>,
}

/// Finds out when the sounds of a film are heard.
struct Hearing<'a> {
    project: &'a Project,
    film: FilmId,
    frames: &'a FilmFrames,
    /// Where in the list of the film each shot is.
    shots: BTreeMap<ShotId, usize>,
    visits: RefCell<BTreeMap<SceneId, Visits<'a>>>,
}

impl<'a> Hearing<'a> {
    fn of(project: &'a Project, film: FilmId, frames: &'a FilmFrames) -> Self {
        let shots = frames.shots.iter().enumerate();
        Self {
            project,
            film,
            frames,
            shots: kino_math::map(shots.map(|(at, shot)| (shot.shot, at))),
            visits: RefCell::default(),
        }
    }

    /// When a shot begins and ends in the film. After the last one nothing comes.
    fn ends(&self, number: usize) -> [i64; 2] {
        let all = &self.frames.shots;
        let is = &all[number.min(all.len() - 1)];
        [is.first, is.first + is.frames].map(|at| self.frames.rate.start_of(at).flicks())
    }

    fn visits(&self, scene: SceneId) -> Visits<'a> {
        let shots = self.frames.shots.iter().enumerate();
        let soon = self.frames.rate.start_of(1);
        let stays = shots.filter_map(|(number, is)| {
            let (_, shot) = self.project.shots.get(&is.shot)?;
            let is_here = scene_of(self.project, shot) == Some(scene) && is.frames > 0;
            is_here.then(|| Stay {
                shot: is.shot,
                number,
                ends: self.ends(number),
                begins: scene_time(shot, NO_TIME).flicks(),
                is_back: scene_time(shot, soon) < scene_time(shot, NO_TIME),
                leaves: [0; 2],
            })
        });
        let mut stays: Vec<Stay> = stays.collect();
        let mut leaves = [0; 2];
        for n in (0..stays.len()).rev() {
            let number = stays[n].number;
            if stays
                .get(n + 1)
                .is_none_or(|next| next.number != number + 1)
            {
                leaves = [stays[n].ends[1], self.ends(number + 1)[1]];
            }
            stays[n].leaves = leaves;
        }
        Visits {
            stays,
            shows: Shows::of(self.project, self.frames, scene),
        }
    }

    /// A sound that goes along with a shot, `later` after its first picture.
    fn with_shot(&self, sound: &Sound, id: ShotId, later: i64, is_map: bool) -> Option<Ring> {
        let number = *self.shots.get(&id)?;
        let [first, end] = self.ends(number);
        // What is cut off at the beginning of a shot counts for the time of its picture.
        let skip = self.project.shots.get(&id).filter(|_| is_map);
        let skip = skip.map_or(0, |(_, shot)| shot.skip.flicks());
        // Where the first picture of the shot is, so that what is seen is what is heard.
        let start = first.saturating_add(later).saturating_sub(skip);
        let next = self.ends(number + 1)[1];
        Some(Ring::from(sound, id, start, 0, [end, next]))
    }

    /// A sound that goes along with the moment `t` of a scene. It begins wherever that is seen.
    /// When the next shot shows it once more it is the same sound, as long as that goes on. And
    /// when a shot begins in the middle of it, the middle is what is heard, unless that shot goes
    /// back to where the sound begins: then it is heard from there on.
    fn in_scene(&self, sound: &Sound, scene: SceneId, t: Time) -> Vec<Ring> {
        let mut visits = self.visits.borrow_mut();
        let visits = visits.entry(scene).or_insert_with(|| self.visits(scene));
        let shown = visits.shows.at(t);
        let mut rings: Vec<Ring> = Vec::new();
        // In which shot its moment was seen last, and whether what is heard began there.
        let mut seen: Option<usize> = None;
        let mut from_its_moment = false;
        for stay in &visits.stays {
            let Stay {
                shot, ends, leaves, ..
            } = *stay;
            let mut its = shown.iter().filter(|shown| shown.shot == shot).peekable();
            let is_first = its.peek().is_some_and(|is| is.from.flicks() <= ends[0]);
            let over = stay.begins.saturating_sub(t.flicks());
            let is_to_come = stay.is_back && its.peek().is_some();
            let goes_on = |rings: &[Ring], at: i64| {
                let last = rings.last();
                last.is_some_and(|ring| ring.end.is_none_or(|end| end.flicks() > at))
            };
            let is_in = over > 0 && !is_to_come && sound.len.is_none_or(|len| over < len.flicks());
            if is_in && !is_first && !goes_on(&rings, ends[0]) {
                rings.push(Ring::from(sound, shot, ends[0], over, leaves));
                from_its_moment = false;
            }
            for shown in its {
                let at = shown.from.flicks();
                let goes_on = goes_on(&rings, at);
                let again = seen.is_some_and(|seen| seen + 1 == stay.number);
                seen = Some(stay.number);
                if goes_on && from_its_moment && again {
                    continue;
                }
                // What is seen now is what is heard, and not a part of it from before.
                if let Some(last) = rings.last_mut().filter(|_| goes_on && !from_its_moment) {
                    (last.end, last.soft[1]) = (Some(shown.from), true);
                }
                rings.push(Ring::from(sound, shot, at, 0, leaves));
                from_its_moment = true;
            }
        }
        rings
    }

    /// Every time that a sound is heard, from the first one on, and the shot that it goes along
    /// with.
    fn all(&self, sound: &Sound) -> Result<(Vec<Ring>, Option<ShotId>), String> {
        let root = self.project.root(&sound.anchor);
        let root = root.map_err(|Lost(why)| why)?;
        let home = root.home.unwrap_or(Home::Film(self.film));
        let (of, later) = (root.of.as_deref(), root.offset);
        let gone = |what: &str| format!("the {what} that it was attached to is not in the film");
        match root.to.as_str() {
            "film" if home == Home::Film(self.film) => {
                let end = sound
                    .len
                    .map(|len| later.flicks().saturating_add(len.flicks().max(0)));
                let ring = Ring {
                    start: later,
                    end: end.map(Time::from_flicks),
                    ..Ring::default()
                };
                Ok((vec![ring], None))
            }
            "film" => Err("it goes along with a marker of another film".into()),
            to @ ("shot" | "map") => {
                let id = of.and_then(ShotId::parse);
                let ring = id.and_then(|id| self.with_shot(sound, id, later.flicks(), to == "map"));
                Ok((vec![ring.ok_or_else(|| gone("shot"))?], id))
            }
            "scene" => {
                let scene = of.and_then(SceneId::parse);
                let scene = scene.filter(|id| self.project.scenes.contains_key(id));
                let rings = self.in_scene(sound, scene.ok_or_else(|| gone("scene"))?, later);
                match rings.is_empty() {
                    true => Err("no shot shows its moment of the scene".into()),
                    false => Ok((rings, None)),
                }
            }
            to => Err(format!("it cannot be attached to \"{to}\" yet")),
        }
    }
}

impl Ring {
    /// Begins at `start`, `late` in the middle of it, while this shot is seen. `ends` are the end
    /// of what it goes along with, and of the shot after that.
    fn from(sound: &Sound, shot: ShotId, start: i64, late: i64, ends: [i64; 2]) -> Self {
        let len = sound
            .len
            .map(|len| len.flicks().max(0).saturating_sub(late));
        let own = len.map(|len| start.saturating_add(len));
        let cut = match sound.on_shot_end.as_str() {
            "cut" => Some(ends[0]),
            "next" => Some(ends[1]),
            _ => None,
        };
        let is_cut = cut.is_some_and(|cut| own.is_none_or(|own| cut < own));
        let end = [own, cut].into_iter().flatten().min();
        Self {
            shot: Some(shot),
            start: Time::from_flicks(start),
            end: end.map(Time::from_flicks),
            late: Time::from_flicks(late),
            soft: [late > 0, is_cut],
        }
    }
}

/// The first time that a sound is heard in a film.
///
/// # Errors
/// When nobody can say it yet, and why.
pub fn begins(project: &Project, film: FilmId, sound: &Sound) -> Result<Ring, String> {
    let frames = FilmFrames::of(project, film)?;
    let (rings, _) = Hearing::of(project, film, &frames).all(sound)?;
    rings
        .into_iter()
        .next()
        .ok_or_else(|| "it is never heard".into())
}

/// Where a sound ends because its shot does, and another one goes on with the same file there,
/// nobody has to hear a cut.
fn go_on(all: &mut [FilmSound]) {
    let place = |sound: &Sound, ring: &Ring| {
        let from = sound.from.flicks().saturating_add(ring.late.flicks());
        from.saturating_sub(ring.start.flicks())
    };
    let mut begins = Vec::new();
    for one in all.iter().filter(|one| one.heard) {
        for ring in &one.rings {
            begins.push((one.sound.asset.as_ref(), ring.start, place(one.sound, ring)));
        }
    }
    let begins = kino_math::set(begins);
    for one in all {
        for ring in &mut one.rings {
            let next = ring
                .end
                .map(|end| (one.sound.asset.as_ref(), end, place(one.sound, ring)));
            ring.soft[1] &= next.is_none_or(|next| !begins.contains(&next));
        }
    }
}

/// Every sound that is written for a film, in the order of the ids. When `solo`, and somebody
/// listens to some tracks alone, only what is on these is heard.
///
/// # Errors
/// When there is no such film or it has no frame rate.
pub fn sounds_of(
    project: &Project,
    film: FilmId,
    solo: bool,
) -> Result<Vec<FilmSound<'_>>, String> {
    let frames = FilmFrames::of(project, film)?;
    let hearing = Hearing::of(project, film, &frames);
    let tracks = project.films.get(&film).map(|film| &film.audio.tracks);
    let tracks = tracks.ok_or_else(|| format!("there is no film {film}"))?;
    let alone = solo && tracks.iter().any(|track| track.solo && track.on);
    let is_on = |track: &Track| track.on && (track.solo || !alone);
    let on = |id| tracks.iter().find(|track| track.id == id).map(is_on);

    let sounds = project.rows.values().filter_map(|(home, row)| match row {
        Row::Sound(sound) if *home == Home::Film(film) => Some(&**sound),
        _ => None,
    });
    let all = sounds.map(|sound| {
        let mut one = FilmSound {
            sound,
            shot: None,
            rings: Vec::new(),
            on: on(sound.track).unwrap_or(true),
            heard: false,
            say: Vec::new(),
        };
        match hearing.all(sound) {
            Ok((rings, shot)) => (one.rings, one.shot) = (rings, shot),
            Err(why) => one.say.push(why),
        }
        let is_file = sound.asset.as_ref().is_some_and(|file| Map::is_asset(file));
        match &sound.asset {
            None => one.say.push("it has no file".into()),
            Some(name) if !is_file => {
                one.say.push(format!("no file can be called \"{name}\""));
            }
            Some(_) => {}
        }
        if [&sound.fx, &sound.sends]
            .iter()
            .any(|is| is.is != Is::List(Vec::new()))
        {
            one.say.push("its effects are not heard yet".into());
        }
        one.heard = one.on && is_file && !one.rings.is_empty();
        one
    });
    let mut all: Vec<_> = all.collect();
    go_on(&mut all);
    Ok(all)
}

/// What has to be mixed for a film with so many samples in a second. The numbers in it are those
/// of `all`, which is what [`sounds_of`] gave.
///
/// # Errors
/// When there is no such film or it has no frame rate.
pub fn heard_of(
    project: &Project,
    film: FilmId,
    rate: u32,
    all: &[FilmSound],
) -> Result<Heard, String> {
    let frames = FilmFrames::of(project, film)?;
    let audio = project.films.get(&film).map(|film| &film.audio);
    let audio = audio.ok_or_else(|| format!("there is no film {film}"))?;
    let (buses, places) = buses_of(audio);
    let bus = |id| {
        let track = audio.tracks.iter().find(|track| track.id == id)?;
        places.get(&track.bus?).copied()
    };
    let length = sample_at(frames.rate.start_of(frames.frames), rate);
    let soft = SOFT * i64::from(rate) / 1000;
    let mut sounds = Vec::new();
    for (number, one) in all.iter().enumerate() {
        let sound = one.sound;
        let Some(file) = sound.asset.as_ref().filter(|_| one.heard) else {
            continue;
        };
        for ring in &one.rings {
            let start = sample_at(ring.start, rate);
            let end = ring.end.map(|end| sample_at(end, rate));
            let late = sample_at(ring.late, rate);
            let from = sample_at(sound.from, rate).saturating_add(late);
            // What is before the film and after it is not heard.
            let first = from.saturating_sub(start.min(0));
            let last = end.unwrap_or(length).min(length);
            let last = from.saturating_add(last.saturating_sub(start));
            let [comes, goes] = sound.faded.map(|len| sample_at(len, rate).max(0));
            sounds.push(Sounding {
                number,
                file: file.clone(),
                start,
                from,
                len: end.map(|end| (end - start).max(0)),
                gain: gains(&sound.gain, rate, first, last),
                fades: [sound.fade_in, sound.fade_out].map(|len| sample_at(len, rate).max(0)),
                faded: [comes.saturating_add(late), goes],
                soft: ring.soft.map(|is| if is { soft } else { 0 }),
                bus: bus(sound.track).unwrap_or(0),
            });
        }
    }
    Ok(Heard {
        rate,
        length,
        buses,
        sounds,
    })
}
