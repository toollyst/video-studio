//! The sounds of a film for those outside: what is heard when, and all of it as one file.

use std::collections::BTreeMap;
use std::ops::Range;

use kino_audio::{
    AacWriter, Depth, FlacWriter, Format, Mixer, PACKET, Rate, Sound, aac_description, wav_head,
    write_samples,
};
use kino_commands::Refusal;
use kino_document::{Field, FilmId, Is, Json, Project, Value};
use kino_evaluate::{Parts, Ring, heard_of, sounds_of};
use kino_frame::{Heard, Joined, Sounding};
use kino_math::{FLICKS_PER_SECOND, Time, pow};
use kino_store::sum;

use crate::answer::line;
use crate::outline::{object, or_nothing, text};

/// So many seconds are mixed at once. Only the files that are heard in these are needed.
const PIECE: i64 = 10;

/// How a file is called that somebody can only listen to.
fn path_of(hash: &str, ending: &str) -> String {
    let folder = hash.get(..2).unwrap_or_default();
    format!("assets/{folder}/{hash}.{ending}")
}

/// Every place where the sound with this hash can be: a project does not say of what sort it is.
#[must_use]
pub fn sound_paths(hash: &str) -> [String; Format::ALL.len()] {
    Format::ALL.map(|format| path_of(hash, format.ending()))
}

/// Where to look for it, for whoever reads that.
#[must_use]
pub(crate) fn sound_place(hash: &str) -> String {
    path_of(hash, "*")
}

/// The answer to `sound.add`: what this file is, and where in a project it has to be kept.
/// `length` is in flicks, and so is `silence`, which is how long nobody hears anything at its
/// beginning: not louder than `quiet`, in dB below the loudest there is. `bits` is 0 in a file that has no numbers of its own.
///
/// ```json
/// {"asset":"9f86…", "name":"door.wav", "format":"wav", "length":705600000, "silence":0,
///  "rate":48000, "channels":2, "bits":24, "float":false}
/// ```
///
/// # Errors
/// When it is no sound that can be used.
pub fn sound_file(name: &str, bytes: &[u8], quiet: f64) -> Result<(String, String), Refusal> {
    let sound = Sound::of(bytes).map_err(|why| Refusal::bad(format!("{name}: {why}")))?;
    let quiet = pow(10.0, quiet / 20.0) as f32;
    let long = |frames| time_of(frames, sound.rate).write();
    let hash = sum(bytes);
    let is = object([
        ("asset", text(&hash)),
        ("name", text(name)),
        ("format", text(sound.format.ending())),
        ("length", long(sound.frames)),
        ("silence", long(sound.silence(bytes, quiet))),
        ("rate", i64::from(sound.rate).write()),
        ("channels", (sound.channels as i64).write()),
        ("bits", i64::from(sound.bits).write()),
        ("float", sound.float.write()),
    ]);
    Ok((path_of(&hash, sound.format.ending()), line(&is)))
}

fn time_of(frames: i64, rate: u32) -> Time {
    let flicks = i128::from(frames) * i128::from(FLICKS_PER_SECOND) / i128::from(rate);
    Time::from_flicks(i64::try_from(flicks).unwrap_or(i64::MAX))
}

/// One time that a sound is heard.
fn time(ring: &Ring) -> Json {
    object([
        ("start", ring.start.write()),
        ("end", ring.end.write()),
        ("late", ring.late.write()),
        ("shot", or_nothing(ring.shot)),
    ])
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
        let gain = match sound.gain {
            Value::Fixed(gain) => Some(gain),
            _ => None,
        };
        object([
            ("sound", text(sound.id)),
            ("track", text(sound.track)),
            ("name", text(&sound.name)),
            ("kind", text(&sound.kind)),
            ("asset", or_nothing(sound.asset.as_ref())),
            ("shot", or_nothing(one.shot)),
            ("start", one.start().write()),
            ("end", one.end().write()),
            (
                "times",
                Is::List(one.rings.iter().map(time).collect()).into(),
            ),
            ("from", sound.from.write()),
            ("len", sound.len.write()),
            ("to", text(&sound.anchor.to)),
            ("of", or_nothing(sound.anchor.of.as_ref())),
            ("at", sound.anchor.offset.write()),
            ("gain", gain.write()),
            ("fadeIn", sound.fade_in.write()),
            ("fadeOut", sound.fade_out.write()),
            ("faded", sound.faded.write()),
            ("onShotEnd", text(&sound.on_shot_end)),
            ("heard", one.heard.write()),
            ("say", one.say.write()),
        ])
    });
    Ok(object([
        ("tracks", Is::List(tracks).into()),
        ("sounds", Is::List(sounds.collect()).into()),
    ]))
}

/// A list for somebody with another memory: numbers with 8 bytes, and texts after their length.
struct Out(Vec<u8>);

impl Out {
    fn all<const N: usize>(&mut self, all: [i64; N]) {
        for one in all {
            self.0.extend(one.to_le_bytes());
        }
    }

    fn count(&mut self, count: usize) {
        self.all([count as i64]);
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.0.extend(text.as_bytes());
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn number(&mut self) -> Option<i64> {
        let (number, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(i64::from_le_bytes(*number))
    }

    fn all<const N: usize>(&mut self) -> Option<[i64; N]> {
        let mut all = [0; N];
        for one in &mut all {
            *one = self.number()?;
        }
        Some(all)
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::try_from(self.number()?).ok()?;
        let (text, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }
}

/// So that it is the very same number again.
fn real(x: f32) -> i64 {
    i64::from(x.to_bits())
}

fn unreal(bits: i64) -> f32 {
    f32::from_bits(bits as u32)
}

/// A file of sounds, or why it cannot be used.
type Opened = Result<(Sound, Vec<u8>), String>;

/// The files that are mixed, by their hashes.
#[derive(Default)]
pub(crate) struct Files {
    pub(crate) all: BTreeMap<String, Opened>,
    /// For every number of samples in a second that a file has and the film has not.
    rates: Vec<Rate>,
}

impl Files {
    /// Takes the file with this hash for a film with so many samples in a second. `false` when it
    /// cannot be used.
    pub(crate) fn put(&mut self, hash: &str, bytes: Result<Vec<u8>, String>, rate: u32) -> bool {
        let opened = bytes.and_then(|bytes| Ok((Sound::of(&bytes)?, bytes)));
        if let Ok((sound, _)) = &opened {
            let has = sound.rate;
            if has != rate && !self.rates.iter().any(|one| one.from == has) {
                self.rates.push(Rate::new(has, rate));
            }
        }
        let is_right = opened.is_ok();
        self.all.insert(hash.into(), opened);
        is_right
    }

    /// Adds nothing to it: `to` becomes what is heard from the moment `first` on.
    pub(crate) fn mix(&self, heard: &Heard, first: i64, to: &mut [[f32; 2]]) {
        let find = |hash: &str| {
            let (sound, bytes) = self.all.get(hash)?.as_ref().ok()?;
            let rate = self.rates.iter().find(|one| one.from == sound.rate);
            Some((sound, &bytes[..], rate))
        };
        let part = first..first.saturating_add(to.len() as i64);
        Mixer::new(heard, part, &find).mix(first, to);
    }
}

/// What somebody read of a file, or why it is not used: one with another hash is another file.
pub(crate) fn checked(hash: &str, bytes: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let bytes = bytes.ok_or_else(|| format!("its file {} is missing", sound_place(hash)))?;
    match sum(&bytes) == hash {
        true => Ok(bytes),
        false => Err("what is in its file is not what it was".into()),
    }
}

/// The hashes of the files of which something is heard in this part.
pub(crate) fn near(heard: &Heard, part: &Range<i64>) -> std::collections::BTreeSet<String> {
    let near = heard.sounds.iter().filter(|one| {
        let end = one.len.map(|len| one.start.saturating_add(len));
        one.start < part.end && end.is_none_or(|end| part.start < end)
    });
    kino_math::set(near.map(|one| one.file.clone()))
}

/// Makes one file out of all sounds of a film, one piece after another: ask what is
/// [`needed`](Self::needed), [`give`](Self::give) all of it, and take the [`next`](Self::next)
/// piece, until there is none.
pub struct SoundFile {
    pub(crate) heard: Heard,
    /// The name of every sound, and what is wrong with it.
    names: Vec<(String, Vec<String>)>,
    /// What is left of the film, in samples: the part that comes next is the first one.
    left: Vec<Range<i64>>,
    /// How many samples there are in all.
    total: u64,
    depth: Depth,
    /// Makes it smaller, unless it becomes a WAV file.
    flac: Option<FlacWriter>,
    files: Files,
    /// How many samples were too loud for the file.
    pub loud: usize,
    /// How many sounds were heard.
    pub sounds: usize,
}

impl SoundFile {
    /// All of a film, or these parts of it one after another. Each begins and ends with its
    /// pictures, however many there are.
    ///
    /// # Errors
    /// When there is no such film or part of it.
    pub fn new(
        project: &Project,
        film: FilmId,
        parts: Option<&Parts>,
        rate: u32,
        depth: Depth,
    ) -> Result<Self, String> {
        Self::made(project, film, parts, (rate, depth), false)
    }

    /// The same for somebody who works on it: when some tracks are listened to alone, only these
    /// are heard.
    ///
    /// # Errors
    /// The same.
    pub fn made(
        project: &Project,
        film: FilmId,
        parts: Option<&Parts>,
        (rate, depth): (u32, Depth),
        solo: bool,
    ) -> Result<Self, String> {
        let all = sounds_of(project, film, solo)?;
        let mut heard = heard_of(project, film, rate, &all)?;
        let mut left = match parts {
            Some(parts) => parts.samples(rate),
            None => std::iter::once(0..heard.length).collect(),
        };
        left.retain(|part| !part.is_empty());
        if left.is_empty() {
            return Err("the film is too short to be heard".into());
        }
        let is_near = |start: i64, len: Option<i64>| {
            left.iter().any(|part| {
                start < part.end && len.is_none_or(|len| part.start < start.saturating_add(len))
            })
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
            total: in_all(&left),
            left,
            depth,
            flac: None,
            files: Files::default(),
            loud: 0,
        })
    }

    /// Makes it a FLAC file, which is smaller than a WAV file and has the very same samples.
    /// `None` when these have a point.
    #[must_use]
    pub fn flac(mut self) -> Option<Self> {
        self.flac = Some(FlacWriter::new(self.heard.rate, self.depth, self.total)?);
        Some(self)
    }

    /// The hashes of all files that are heard in it.
    #[must_use]
    pub fn files(&self) -> Vec<String> {
        let all = kino_math::set(self.heard.sounds.iter().map(|one| &one.file));
        all.into_iter().cloned().collect()
    }

    /// All of it before the first piece, for somebody with another memory. Only the same version
    /// can [`read`](Self::read) it.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let mut to = Out(Vec::new());
        let heard = &self.heard;
        to.all([i64::from(heard.rate), heard.length, self.depth as i64]);
        to.count(self.left.len());
        for part in &self.left {
            to.all([part.start, part.end]);
        }
        to.count(heard.buses.len());
        for bus in &heard.buses {
            to.all([bus.to as i64, real(bus.gain)]);
        }
        to.count(heard.sounds.len());
        for one in &heard.sounds {
            to.text(&one.file);
            to.all([one.number as i64, one.start, one.from]);
            // No length is below 0.
            to.all([one.len.unwrap_or(-1)]);
            to.all(one.fades);
            to.all(one.faded);
            to.all(one.soft);
            to.all([one.bus as i64]);
            to.count(one.gain.len());
            for (at, gain) in &one.gain {
                to.all([*at, real(*gain)]);
            }
        }
        to.count(self.names.len());
        for (name, say) in &self.names {
            to.text(name);
            to.count(say.len());
            say.iter().for_each(|say| to.text(say));
        }
        to.0
    }

    /// What was [written](Self::write), or `None` when it is something else.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let from = &mut In(bytes);
        let [rate, length, depth] = from.all()?;
        let mut left = Vec::new();
        for _ in 0..from.number()? {
            let [first, end] = from.all()?;
            left.push(first..end);
        }
        let depths = [Depth::Sixteen, Depth::TwentyFour, Depth::Float];
        let mut heard = Heard {
            rate: u32::try_from(rate).ok()?,
            length,
            ..Heard::default()
        };
        for _ in 0..from.number()? {
            let [to, gain] = from.all()?;
            heard.buses.push(Joined {
                to: to as usize,
                gain: unreal(gain),
            });
        }
        for _ in 0..from.number()? {
            let file = from.text()?;
            let [number, start, begins, len] = from.all()?;
            let (fades, faded, soft) = (from.all()?, from.all()?, from.all()?);
            let [bus] = from.all()?;
            let mut one = Sounding {
                number: number as usize,
                file,
                start,
                from: begins,
                len: (len >= 0).then_some(len),
                gain: Vec::new(),
                fades,
                faded,
                soft,
                bus: bus as usize,
            };
            for _ in 0..from.number()? {
                let [at, gain] = from.all()?;
                one.gain.push((at, unreal(gain)));
            }
            heard.sounds.push(one);
        }
        let mut names = Vec::new();
        for _ in 0..from.number()? {
            let (name, mut say) = (from.text()?, Vec::new());
            for _ in 0..from.number()? {
                say.push(from.text()?);
            }
            names.push((name, say));
        }
        Some(Self {
            sounds: heard.sounds.len(),
            names,
            heard,
            total: in_all(&left),
            left,
            flac: None,
            depth: depths.into_iter().find(|one| *one as i64 == depth)?,
            files: Files::default(),
            loud: 0,
        })
    }

    /// How many samples are left.
    #[must_use]
    pub fn left(&self) -> i64 {
        in_all(&self.left).cast_signed()
    }

    /// How many pieces that is.
    #[must_use]
    pub fn pieces(&self) -> i64 {
        let piece = PIECE * i64::from(self.heard.rate);
        let pieces = |part: &Range<i64>| (part.end - part.start + piece - 1) / piece;
        self.left.iter().map(pieces).sum()
    }

    /// What stands at the beginning of the file. It always has as many bytes, but only after the
    /// last piece it says all there is to say.
    #[must_use]
    pub fn head(&self) -> Vec<u8> {
        match &self.flac {
            Some(flac) => flac.head(),
            None => wav_head(self.total, self.heard.rate, self.depth),
        }
    }

    fn piece(&self) -> Range<i64> {
        let Some(part) = self.left.first() else {
            return 0..0;
        };
        let end = part.start + PIECE * i64::from(self.heard.rate);
        part.start..end.min(part.end)
    }

    /// The hashes of the files without which the next piece cannot be made. Those that are not
    /// heard any more are forgotten, so that a long film never needs all of them at once.
    pub fn needed(&mut self) -> Vec<String> {
        let near = near(&self.heard, &self.piece());
        self.files.all.retain(|hash, _| near.contains(hash));
        let needed = near.into_iter();
        needed
            .filter(|hash| !self.files.all.contains_key(hash))
            .collect()
    }

    /// The file with this hash, or `None` when there is none. One that has another one is not
    /// heard.
    pub fn give(&mut self, hash: &str, bytes: Option<Vec<u8>>) {
        self.put(hash, checked(hash, bytes));
    }

    /// The same without a look at what the file is called.
    pub(crate) fn put(&mut self, hash: &str, bytes: Result<Vec<u8>, String>) {
        self.files.put(hash, bytes, self.heard.rate);
        if let Some(Err(why)) = self.files.all.get(hash) {
            for one in self.heard.sounds.iter().filter(|one| one.file == hash) {
                let say = &mut self.names[one.number].1;
                if !say.contains(why) {
                    say.push(why.clone());
                    self.sounds -= 1;
                }
            }
        }
    }

    /// Adds the next piece to `to`. `false` when there is none any more.
    pub fn next(&mut self, to: &mut Vec<u8>) -> bool {
        let samples = self.samples();
        match &mut self.flac {
            Some(flac) => {
                to.extend(flac.add(&samples).concat());
                if self.left.is_empty() {
                    to.extend(flac.finish().concat());
                }
                self.loud = flac.loud;
            }
            None => self.loud += write_samples(samples.as_flattened(), self.depth, to),
        }
        !samples.is_empty()
    }

    /// The samples of the next piece.
    fn samples(&mut self) -> Vec<[f32; 2]> {
        let piece = self.piece();
        if piece.is_empty() {
            return Vec::new();
        }
        let mut samples = vec![[0.0; 2]; (piece.end - piece.start) as usize];
        self.files.mix(&self.heard, piece.start, &mut samples);
        if let Some(part) = self.left.first_mut() {
            part.start = piece.end;
            if part.is_empty() {
                self.left.remove(0);
            }
        }
        samples
    }

    /// Every sound that is not as it should be, and why.
    pub fn remarks(&self) -> impl Iterator<Item = String> {
        let wrong = self.names.iter().filter(|(_, say)| !say.is_empty());
        wrong.map(|(name, say)| format!("the sound {name}: {}", say.join(", ")))
    }
}

/// How many moments these parts have.
fn in_all(parts: &[Range<i64>]) -> u64 {
    let all: i64 = parts.iter().map(|part| part.end - part.start).sum();
    all.unsigned_abs()
}

/// What the sounds of a film with pictures become.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Packing {
    /// Which every player knows, with so many times as much noise as nobody hears. The less of
    /// it, the larger is the file.
    Aac(f64),
    /// Without any loss, but larger, and not every program knows it.
    Flac,
}

impl Packing {
    /// `flac`, or how much noise is in an AAC.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "flac" => Some(Self::Flac),
            noise => noise.parse().ok().map(Self::Aac),
        }
    }
}

enum Packer {
    Aac(Option<Box<AacWriter>>),
    Flac(Box<FlacWriter>),
}

/// The same sounds for a film with pictures, as packets.
pub struct FilmSound {
    /// What is mixed. It says which files it needs for the next piece, and gets them.
    pub file: SoundFile,
    to: Packer,
    /// How many moments are heard.
    pub samples: u64,
    /// How many moments are in a packet.
    pub packet: u32,
    /// How many moments come before the first one that is heard.
    pub before: u32,
    /// Whether they are FLAC and not AAC.
    pub is_flac: bool,
    /// What a player has to know before the first one.
    pub description: Vec<u8>,
}

impl FilmSound {
    /// `None` when nobody can pack so many samples in a second.
    #[must_use]
    pub fn new(file: SoundFile, packing: Packing) -> Option<Self> {
        let rate = file.heard.rate;
        let (to, packet, before, description) = match packing {
            Packing::Aac(noise) => {
                let to = Packer::Aac(Some(Box::new(AacWriter::new(rate, noise)?)));
                // The first packet is only there for the second one.
                let packet = PACKET as u32;
                (to, packet, packet, aac_description(rate)?.to_vec())
            }
            Packing::Flac => {
                let to = FlacWriter::new(rate, file.depth, file.total)?;
                let info = to.info().to_vec();
                (Packer::Flac(Box::new(to)), FlacWriter::PACKET, 0, info)
            }
        };
        Some(Self {
            to,
            samples: file.total,
            packet,
            before,
            is_flac: packing == Packing::Flac,
            description,
            file,
        })
    }

    /// How many samples are in a second.
    #[must_use]
    pub fn rate(&self) -> u32 {
        self.file.heard.rate
    }

    /// The packets of the next piece. `None` when there is none any more.
    pub fn packets(&mut self) -> Option<Vec<Vec<u8>>> {
        let mut samples = self.file.samples();
        let to = match &mut self.to {
            Packer::Aac(to) => to,
            Packer::Flac(to) => {
                let mut packets = to.add(&samples);
                if self.file.left.is_empty() {
                    packets.extend(to.finish());
                }
                self.file.loud = to.loud;
                return (!samples.is_empty()).then_some(packets);
            }
        };
        to.as_ref()?;
        // Whoever plays it cuts off what is too loud. Then it is better to know.
        for x in samples.as_flattened_mut() {
            if x.abs() > 1.0 {
                *x = x.clamp(-1.0, 1.0);
                self.file.loud += 1;
            }
        }
        let mut packets = to.as_mut()?.add(&samples);
        if self.file.left.is_empty()
            && let Some(to) = to.take()
        {
            packets.extend(to.finish());
        }
        Some(packets)
    }
}
