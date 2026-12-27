//! The sounds of a film for those outside: what is heard when, and all of it as one file.

use std::collections::BTreeMap;
use std::ops::Range;

use kino_audio::{Depth, Mixer, Wav, wav_head, write_samples};
use kino_commands::Refusal;
use kino_document::{Field, FilmId, Is, Json, Project};
use kino_evaluate::{heard_of, sample_at, sounds_of};
use kino_frame::Heard;
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_store::sum;

use crate::answer::line;
use crate::outline::{object, or_nothing, text};

/// So many seconds are mixed at once. Only the files that are heard in these are needed.
const PIECE: i64 = 10;

/// How a file is called that somebody can only listen to.
fn path_of(hash: &str) -> String {
    let folder = hash.get(..2).unwrap_or_default();
    format!("assets/{folder}/{hash}.wav")
}

/// Every place where the sound with this hash can be: a project does not say of what sort it is.
#[must_use]
pub fn sound_paths(hash: &str) -> [String; 1] {
    [path_of(hash)]
}

/// The answer to `sound.add`: what this file is, and where in a project it has to be kept.
/// `length` is in flicks.
///
/// ```json
/// {"asset":"9f86…", "name":"door.wav", "length":705600000, "rate":48000, "channels":2,
///  "bits":24, "float":false}
/// ```
///
/// # Errors
/// When it is no sound that can be used.
pub fn sound_file(name: &str, bytes: &[u8]) -> Result<(String, String), Refusal> {
    let wav = Wav::of(bytes).map_err(|why| Refusal::bad(format!("{name}: {why}")))?;
    let hash = sum(bytes);
    let is = object([
        ("asset", text(&hash)),
        ("name", text(name)),
        ("length", length_of(&wav).write()),
        ("rate", i64::from(wav.rate).write()),
        ("channels", (wav.channels as i64).write()),
        ("bits", i64::from(wav.bits).write()),
        ("float", wav.float.write()),
    ]);
    Ok((path_of(&hash), line(&is)))
}

fn length_of(wav: &Wav) -> Time {
    let flicks = i128::from(wav.frames) * i128::from(FLICKS_PER_SECOND) / i128::from(wav.rate);
    Time::from_flicks(i64::try_from(flicks).unwrap_or(i64::MAX))
}

/// The answer to `film.sounds`, see `ask.rs`.
pub fn answer_sounds(project: &Project, id: FilmId) -> Result<Json, Refusal> {
    // What is only heard while somebody works does not matter here.
    let all = sounds_of(project, id, true).map_err(Refusal::bad)?;
    let audio = project.films.get(&id).map(|film| &film.audio);
    let mut tracks: Vec<_> = audio.iter().flat_map(|audio| &audio.tracks).collect();
    kino_math::sort_by(&mut tracks, |a, b| (&a.order, a.id).cmp(&(&b.order, b.id)));
    let alone = tracks.iter().any(|track| track.solo && track.on);
    let tracks = tracks.iter().map(|track| {
        let mut buses = audio.iter().flat_map(|audio| &audio.buses);
        let bus = buses.find(|bus| Some(bus.id) == track.bus);
        object([
            ("track", text(track.id)),
            ("name", text(&track.name)),
            ("bus", or_nothing(bus.map(|bus| &bus.kind))),
            ("on", track.on.write()),
            ("solo", track.solo.write()),
            ("locked", track.locked.write()),
            ("heard", (track.on && (track.solo || !alone)).write()),
        ])
    });
    let tracks: Vec<Json> = tracks.collect();
    let sounds = all.iter().map(|one| {
        let sound = one.sound;
        object([
            ("sound", text(sound.id)),
            ("track", text(sound.track)),
            ("name", text(&sound.name)),
            ("kind", text(&sound.kind)),
            ("asset", or_nothing(sound.asset.as_ref())),
            ("shot", or_nothing(one.shot)),
            ("start", one.start.write()),
            ("end", one.end.write()),
            ("from", sound.from.write()),
            ("heard", one.heard.write()),
            ("say", one.say.write()),
        ])
    });
    Ok(object([
        ("tracks", Is::List(tracks).into()),
        ("sounds", Is::List(sounds.collect()).into()),
    ]))
}

/// A file of sounds, or why it cannot be used.
type Opened = Result<(Wav, Vec<u8>), String>;

/// Makes one file out of all sounds of a film, one piece after another: ask what is
/// [`needed`](Self::needed), [`give`](Self::give) all of it, and take the [`next`](Self::next)
/// piece, until there is none.
pub struct SoundFile {
    heard: Heard,
    /// The name of every sound, and what is wrong with it.
    names: Vec<(String, Vec<String>)>,
    /// What is left of the film, in samples.
    left: Range<i64>,
    depth: Depth,
    files: BTreeMap<String, Opened>,
    /// How many samples were too loud for the file.
    pub loud: usize,
    /// How many sounds were heard.
    pub sounds: usize,
}

impl SoundFile {
    /// All of a film, or the part between two moments of it.
    ///
    /// # Errors
    /// When there is no such film or part of it.
    pub fn new(
        project: &Project,
        film: FilmId,
        [from, to]: [Option<Time>; 2],
        rate: u32,
        depth: Depth,
    ) -> Result<Self, String> {
        let all = sounds_of(project, film, false)?;
        let mut heard = heard_of(project, film, rate, &all)?;
        let sample = |time: Option<Time>| time.map(|time| sample_at(time, rate));
        let from = sample(from).unwrap_or(0).max(0);
        let to = sample(to).unwrap_or(heard.length).min(heard.length);
        if from >= to {
            return Err("there is nothing of the film between these two moments".into());
        }
        let is_near = |start: i64, len: Option<i64>| {
            start < to && len.is_none_or(|len| from < start.saturating_add(len))
        };
        heard.sounds.retain(|one| is_near(one.start, one.len));
        let near = kino_math::set(heard.sounds.iter().map(|one| one.number));
        let names = all.into_iter().enumerate().map(|(n, one)| {
            let id = one.sound.id.to_string();
            let name = match &one.sound.name[..] {
                "" => id,
                name => format!("\"{name}\" ({id})"),
            };
            // What is off, and what is elsewhere in the film, is so because somebody wants it.
            let say = near.contains(&n) || (one.on && !one.heard);
            (name, if say { one.say } else { Vec::new() })
        });
        Ok(Self {
            sounds: heard.sounds.len(),
            names: names.collect(),
            heard,
            left: from..to,
            depth,
            files: BTreeMap::new(),
            loud: 0,
        })
    }

    /// How many samples are left.
    #[must_use]
    pub fn left(&self) -> i64 {
        self.left.end - self.left.start
    }

    /// What stands at the beginning of the file. It has to be asked for before any piece.
    #[must_use]
    pub fn head(&self) -> Vec<u8> {
        let samples = u64::try_from(self.left()).unwrap_or_default();
        wav_head(samples, self.heard.rate, self.depth)
    }

    fn piece(&self) -> Range<i64> {
        let end = self.left.start + PIECE * i64::from(self.heard.rate);
        self.left.start..end.min(self.left.end)
    }

    /// The hashes of the files without which the next piece cannot be made. Those that are not
    /// heard any more are forgotten, so that a long film never needs all of them at once.
    pub fn needed(&mut self) -> Vec<String> {
        let piece = self.piece();
        let near = self.heard.sounds.iter().filter(|one| {
            let end = one.len.map(|len| one.start.saturating_add(len));
            one.start < piece.end && end.is_none_or(|end| piece.start < end)
        });
        let near = kino_math::set(near.map(|one| &one.file));
        self.files.retain(|hash, _| near.contains(hash));
        let needed = near
            .into_iter()
            .filter(|hash| !self.files.contains_key(*hash));
        needed.cloned().collect()
    }

    /// The file with this hash, or `None` when there is none.
    pub fn give(&mut self, hash: &str, bytes: Option<Vec<u8>>) {
        let rate = self.heard.rate;
        let opened = bytes.ok_or_else(|| format!("its file {} is missing", path_of(hash)));
        let opened = opened.and_then(|bytes| {
            let wav = Wav::of(&bytes)?;
            if wav.rate != rate {
                return Err(format!(
                    "its file has {} samples in a second, and only {rate} can be used yet",
                    wav.rate
                ));
            }
            Ok((wav, bytes))
        });
        if let Err(why) = &opened {
            for one in self.heard.sounds.iter().filter(|one| one.file == hash) {
                let say = &mut self.names[one.number].1;
                if !say.contains(why) {
                    say.push(why.clone());
                    self.sounds -= 1;
                }
            }
        }
        self.files.insert(hash.into(), opened);
    }

    /// Adds the next piece to `to`. `false` when there is none any more.
    pub fn next(&mut self, to: &mut Vec<u8>) -> bool {
        let piece = self.piece();
        if piece.is_empty() {
            return false;
        }
        let mut samples = vec![[0.0; 2]; (piece.end - piece.start) as usize];
        let find = |hash: &str| {
            let (wav, bytes) = self.files.get(hash)?.as_ref().ok()?;
            Some((wav, &bytes[..]))
        };
        Mixer::new(&self.heard, piece.clone(), &find).mix(piece.start, &mut samples);
        self.loud += write_samples(samples.as_flattened(), self.depth, to);
        self.left.start = piece.end;
        true
    }

    /// Every sound that is not as it should be, and why.
    pub fn remarks(&self) -> impl Iterator<Item = String> {
        let wrong = self.names.iter().filter(|(_, say)| !say.is_empty());
        wrong.map(|(name, say)| format!("the sound {name}: {}", say.join(", ")))
    }
}
