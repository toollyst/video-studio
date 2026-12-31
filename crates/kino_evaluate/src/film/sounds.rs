//! What is heard in a film: when every sound begins and ends, and which ones cannot be heard yet.

use std::collections::BTreeMap;

use kino_document::{
    Audio, BusId, FilmId, Home, Is, Keys, Map, Project, Row, ShotId, Sound, Track, Value,
};
use kino_frame::{Heard, Joined, Sounding};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::film::{FilmFrames, ShotFrames};
use crate::layers::keys::amount_at;

const NO_TIME: Time = Time::from_flicks(0);
/// Quieter than this, in dB, is silent.
const SILENT: f64 = -200.0;

/// One of the sounds of a film.
#[derive(Clone, Debug, PartialEq)]
pub struct FilmSound<'a> {
    /// What is written about it.
    pub sound: &'a Sound,
    /// The shot that it goes along with.
    pub shot: Option<ShotId>,
    /// Where in the film it begins. `None` when nobody can say it yet.
    pub start: Option<Time>,
    /// Where it ends. `None` when that is where its file ends.
    pub end: Option<Time>,
    /// Whether its track is on.
    pub on: bool,
    /// Whether it is heard.
    pub heard: bool,
    /// What is not as it should be, for people.
    pub say: Vec<String>,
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

/// Where in the film something begins that is attached to `sound.anchor`, and the end of the shot
/// that this is.
fn begin<'a>(
    project: &Project,
    frames: &'a FilmFrames,
    shot: &dyn Fn(ShotId) -> Option<&'a ShotFrames>,
    sound: &Sound,
) -> Result<(Time, Option<Time>), String> {
    let anchor = &sound.anchor;
    let offset = anchor.offset.flicks();
    let shift = match anchor.to.as_str() {
        "film" => return Ok((anchor.offset, None)),
        "shot" => 0,
        "map" => 1,
        to => return Err(format!("it cannot be attached to \"{to}\" yet")),
    };
    let id = anchor.of.as_deref().and_then(ShotId::parse);
    let is = id.and_then(shot).filter(|_| !anchor.lost);
    let is = is.ok_or("the shot that it was attached to is not in the film")?;
    // Where the first picture of the shot is, so that what is seen is what is heard.
    let first = frames.rate.start_of(is.first).flicks();
    let end = frames.rate.start_of(is.first + is.frames);
    // What is cut off at the beginning of a shot counts for the time of its picture.
    let skip = project
        .shots
        .get(&is.shot)
        .map_or(0, |(_, shot)| shot.skip.flicks());
    let start = first.saturating_add(offset).saturating_sub(shift * skip);
    Ok((Time::from_flicks(start), Some(end)))
}

/// The moment of the film in which a sound begins.
///
/// # Errors
/// When nobody can say it yet, and why.
pub fn begins(project: &Project, film: FilmId, sound: &Sound) -> Result<Time, String> {
    let frames = FilmFrames::of(project, film)?;
    let shot = |id| frames.shots.iter().find(|shot| shot.shot == id);
    Ok(begin(project, &frames, &shot, sound)?.0)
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
    let shots = frames.shots.iter().enumerate();
    let shots = kino_math::map(shots.map(|(at, shot)| (shot.shot, at)));
    let shot = |id| shots.get(&id).map(|at| &frames.shots[*at]);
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
            start: None,
            end: None,
            on: on(sound.track).unwrap_or(true),
            heard: false,
            say: Vec::new(),
        };
        match begin(project, &frames, &shot, sound) {
            Ok((start, shot_end)) => {
                let of = sound.anchor.of.as_deref().filter(|_| shot_end.is_some());
                one.shot = of.and_then(ShotId::parse);
                let len = sound
                    .len
                    .map(|len| start.flicks().saturating_add(len.flicks().max(0)));
                let cut = shot_end.filter(|_| sound.on_shot_end == "cut");
                let end = [len, cut.map(Time::flicks)].into_iter().flatten().min();
                one.start = Some(start);
                one.end = end.map(Time::from_flicks);
            }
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
        one.heard = one.on && is_file && one.start.is_some();
        one
    });
    Ok(all.collect())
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
    let sounds = all.iter().enumerate().filter_map(|(number, one)| {
        let (sound, start) = (one.sound, sample_at(one.start?, rate));
        let file = sound.asset.as_ref().filter(|_| one.heard)?;
        let end = one.end.map(|end| sample_at(end, rate));
        let from = sample_at(sound.from, rate);
        // What is before the film and after it is not heard.
        let first = from.saturating_sub(start.min(0));
        let last = end.unwrap_or(length).min(length);
        let last = from.saturating_add(last.saturating_sub(start));
        Some(Sounding {
            number,
            file: file.clone(),
            start,
            from,
            len: end.map(|end| (end - start).max(0)),
            gain: gains(&sound.gain, rate, first, last),
            fades: [sound.fade_in, sound.fade_out].map(|len| sample_at(len, rate).max(0)),
            faded: sound.faded.map(|len| sample_at(len, rate).max(0)),
            bus: bus(sound.track).unwrap_or(0),
        })
    });
    Ok(Heard {
        rate,
        length,
        buses,
        sounds: sounds.collect(),
    })
}
