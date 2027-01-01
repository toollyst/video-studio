//! What only films with pictures or videos of them need. A page gets it when it is asked for the
//! first time. It has its own memory and sees nothing of the engine: whoever uses both carries
//! the bytes from one to the other. Only translates; decides nothing.
#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

use kino_engine::{FilmSound, LiveSounds, Packing, SoundFile};
use kino_media::{
    Codec, Color, Mp4Writer, Parts, PhotoFormat, PhotoWriter, Piece, SoundTrack, Tape, Track,
    look_again,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::js_sys::{Array, Float32Array, Uint8Array};

/// What a file is that somebody brings along, see `kino_engine::picture_file`: where it has to be
/// kept, and the answer.
///
/// # Errors
/// When it is no picture that can be used.
#[wasm_bindgen(js_name = pictureFile, unchecked_return_type = "[path: string, answer: string]")]
pub fn picture_file(name: &str, bytes: &[u8]) -> Result<Array, JsError> {
    let (path, answer) =
        kino_engine::picture_file(name, bytes).map_err(|refusal| JsError::new(&refusal.say))?;
    Ok(Array::of2(&path.into(), &answer.into()))
}

/// The same for a sound, see `kino_engine::sound_file`.
///
/// # Errors
/// When it is no sound that can be used.
#[wasm_bindgen(js_name = soundFile, unchecked_return_type = "[path: string, answer: string]")]
pub fn sound_file(name: &str, bytes: &[u8], quiet: f64) -> Result<Array, JsError> {
    let (path, answer) = kino_engine::sound_file(name, bytes, quiet)
        .map_err(|refusal| JsError::new(&refusal.say))?;
    Ok(Array::of2(&path.into(), &answer.into()))
}

/// All sounds of a film as a WAV or FLAC file, see `kino_engine::SoundFile`, or as packets for a `Video`.
#[wasm_bindgen]
pub struct Sounds(Made);

enum Made {
    Alone(SoundFile),
    Packed(FilmSound),
}

impl Sounds {
    fn file(&self) -> &SoundFile {
        match &self.0 {
            Made::Alone(file) => file,
            Made::Packed(sound) => &sound.file,
        }
    }

    fn file_mut(&mut self) -> &mut SoundFile {
        match &mut self.0 {
            Made::Alone(file) => file,
            Made::Packed(sound) => &mut sound.file,
        }
    }
}

#[wasm_bindgen]
impl Sounds {
    /// `list` is what the engine said. It goes into a file that ends with `.wav` or `.flac`, or
    /// into a `Video` as the `kino_engine::Packing` with this name.
    ///
    /// # Errors
    /// When it is none.
    #[wasm_bindgen(constructor)]
    pub fn new(list: &[u8], into: &str) -> Result<Sounds, JsError> {
        let is = SoundFile::read(list).and_then(|file| {
            Some(match into {
                ".wav" => Made::Alone(file),
                ".flac" => Made::Alone(file.flac()?),
                name => Made::Packed(FilmSound::new(file, Packing::named(name)?)?),
            })
        });
        let none = || JsError::new("this is no list of sounds");
        Ok(Self(is.ok_or_else(none)?))
    }

    /// What stands at the beginning of the file. It has to be asked for after the last piece. In
    /// front of packets there is nothing.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array<ArrayBuffer>")]
    #[must_use]
    pub fn head(&self) -> Uint8Array {
        let head = match &self.0 {
            Made::Alone(file) => file.head(),
            Made::Packed(_) => Vec::new(),
        };
        Uint8Array::from(&head[..])
    }

    /// How many pieces are left.
    #[must_use]
    pub fn pieces(&self) -> f64 {
        self.file().pieces() as f64
    }

    /// The hashes of the files that have to be given before the next piece.
    pub fn needed(&mut self) -> Vec<String> {
        self.file_mut().needed()
    }

    /// The file with this hash, or nothing when there is none.
    pub fn give(&mut self, hash: &str, bytes: Option<Vec<u8>>) {
        self.file_mut().give(hash, bytes);
    }

    /// The next piece of the file, or its packets, each of them after how long it is.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array<ArrayBuffer>")]
    pub fn next(&mut self) -> Uint8Array {
        let mut to = Vec::new();
        match &mut self.0 {
            Made::Alone(file) => {
                file.next(&mut to);
            }
            Made::Packed(sound) => {
                for packet in sound.packets().unwrap_or_default() {
                    to.extend((packet.len() as u16).to_le_bytes());
                    to.extend(packet);
                }
            }
        }
        Uint8Array::from(&to[..])
    }

    /// Whether every sound is as it should be.
    #[must_use]
    pub fn whole(&self) -> bool {
        self.file().remarks().next().is_none()
    }

    /// What is in the file, and what is not as it should be.
    #[must_use]
    pub fn said(&self) -> String {
        let file = self.file();
        let many = if file.sounds == 1 { "" } else { "s" };
        let mut all = vec![format!("{} sound{many}", file.sounds)];
        if file.loud > 0 {
            let loud = file.loud;
            all.push(format!("{loud} samples are too loud and were cut off"));
        }
        all.extend(file.remarks());
        all.join("; ")
    }
}

/// What is heard while a film plays, see `kino_engine::LiveSounds`.
#[wasm_bindgen]
pub struct Live(LiveSounds);

#[wasm_bindgen]
impl Live {
    /// `list` is what the engine said, and the files may have so many bytes together.
    ///
    /// # Errors
    /// When it is no list.
    #[wasm_bindgen(constructor)]
    pub fn new(list: &[u8], room: usize) -> Result<Live, JsError> {
        let live = LiveSounds::new(list, room);
        Ok(Self(live.ok_or_else(|| {
            JsError::new("this is no list of sounds")
        })?))
    }

    /// The film as it is now.
    pub fn set(&mut self, list: &[u8]) {
        self.0.set(list);
    }

    /// The hashes of the files that have to be given before the samples between these are mixed.
    pub fn needed(&mut self, from: f64, to: f64) -> Vec<String> {
        self.0.needed(from, to)
    }

    /// The file with this hash, or nothing when there is none.
    pub fn give(&mut self, hash: &str, bytes: Option<Vec<u8>>) {
        self.0.give(hash, bytes);
    }

    /// So many samples from `first` on, each `step` after the one before, left and right beside
    /// each other.
    #[wasm_bindgen(unchecked_return_type = "Float32Array<ArrayBuffer>")]
    pub fn mix(&mut self, first: f64, step: f64, many: usize) -> Float32Array {
        let mut to = vec![[0.0; 2]; many];
        self.0.mix(first, step, &mut to);
        Float32Array::from(to.as_flattened())
    }
}

/// A picture that is made ready, one level after another.
#[wasm_bindgen]
pub struct Levels(kino_engine::FoundPicture, kino_engine::Levels);

#[wasm_bindgen]
impl Levels {
    /// See `kino_engine::prepare`.
    ///
    /// # Errors
    /// When it cannot be read.
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8], wanted: &str) -> Result<Levels, JsError> {
        let all = kino_engine::prepare(bytes, wanted);
        let (found, levels) = all.map_err(failed)?;
        Ok(Self(found, levels))
    }

    /// See `kino_engine::FoundPicture::line`.
    #[must_use]
    pub fn line(&self) -> String {
        self.0.line()
    }

    /// The next one, the largest first.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array<ArrayBuffer> | undefined")]
    pub fn next(&mut self) -> JsValue {
        let level = self.1.next();
        level.map_or(JsValue::UNDEFINED, |level| {
            Uint8Array::from(&level[..]).into()
        })
    }
}

/// The SHA-256 of a file, as a project calls it.
#[wasm_bindgen(js_name = pictureSum)]
#[must_use]
pub fn picture_sum(bytes: &[u8]) -> String {
    kino_engine::sum(bytes)
}

/// The same for a file that comes in pieces, so that it can be as large as it wants.
#[wasm_bindgen]
#[derive(Default)]
pub struct Sum(kino_engine::Sum);

#[wasm_bindgen]
impl Sum {
    #[must_use]
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// This comes next.
    pub fn add(&mut self, bytes: &[u8]) {
        self.0.add(bytes);
    }

    /// That was all of it.
    #[must_use]
    pub fn finish(self) -> String {
        self.0.finish()
    }
}

/// How many bytes of a film are given away at a time.
const PART: usize = 16_000_000;

/// An MP4 file that is given away while it is written, see `kino_media::Parts`.
#[wasm_bindgen]
pub struct Video {
    mp4: Option<Mp4Writer<Parts>>,
    track: Track,
    frames: u64,
    codec: Codec,
    description: Vec<u8>,
}

#[wasm_bindgen]
impl Video {
    /// The codec is `H.264`, `VP9` or `AV1`, and `level` only counts for VP9. `sounds` is what
    /// the engine said is heard, if anything is, and `packing` what it goes in as. `tape` is what
    /// the frames are called.
    ///
    /// # Errors
    /// When it is another one, or the film is too large.
    #[wasm_bindgen(constructor)]
    pub fn new(
        codec: &str,
        level: u8,
        width: u32,
        height: u32,
        rate: &[u32],
        frames: f64,
        sounds: Option<Vec<u8>>,
        packing: &str,
        tape: &[i32],
        title: String,
    ) -> Result<Video, JsError> {
        let codec = match codec {
            "H.264" => Codec::H264,
            "VP9" => Codec::Vp9 { level },
            "AV1" => Codec::Av1,
            _ => return Err(JsError::new(&format!("nobody knows {codec} here"))),
        };
        let &[a, b] = rate else {
            return Err(JsError::new("a rate has two numbers"));
        };
        let track = Track {
            width,
            height,
            rate: (a, b),
            codec: codec.boxes(),
            color: Color::SRGB,
            sound: sounds
                .and_then(|list| FilmSound::new(SoundFile::read(&list)?, Packing::named(packing)?))
                .map(|sound| SoundTrack {
                    rate: sound.rate(),
                    channels: 2,
                    packet: sound.packet,
                    before: sound.before,
                    samples: sound.samples,
                    is_flac: sound.is_flac,
                    description: sound.description,
                }),
            tape: Tape::read(tape),
            title,
        };
        let frames = frames as u64;
        let mut mp4 = Mp4Writer::new(Parts::default(), track.clone(), frames).map_err(failed)?;
        mp4.to().begin();
        Ok(Video {
            mp4: Some(mp4),
            track,
            frames,
            codec,
            description: Vec::new(),
        })
    }

    /// Whether more of its sound has to come before the picture that is made as this one.
    #[wasm_bindgen(js_name = needsSound)]
    #[must_use]
    pub fn needs_sound(&self, number: f64) -> bool {
        let mp4 = self.mp4.as_ref();
        mp4.is_some_and(|mp4| mp4.needs_sound(number as u64))
    }

    /// The next packets of its sound, as `Sounds` gives them.
    ///
    /// # Errors
    /// When there are too many.
    pub fn sound(&mut self, packets: &[u8]) -> Result<(), JsError> {
        let mut rest = packets;
        let packets = std::iter::from_fn(|| {
            let (size, after) = rest.split_first_chunk()?;
            let (packet, after) = after.split_at_checked(u16::from_le_bytes(*size).into())?;
            rest = after;
            Some(packet.to_vec())
        });
        let packets: Vec<_> = packets.collect();
        let mp4 = self.mp4.as_mut().ok_or_else(over)?;
        mp4.sound(packets).map_err(failed)
    }

    /// The next piece, which is the picture `number`. The first one comes with the description
    /// of the encoder, if it gives any. Now and then this gives the next part of the file.
    ///
    /// # Errors
    /// When there are too many, or this one is not as it should be.
    pub fn piece(
        &mut self,
        number: f64,
        key: bool,
        data: &[u8],
        description: Option<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>, JsError> {
        if self.description.is_empty() {
            let theirs = description.unwrap_or_default();
            let ours = self.codec.description(data, &theirs);
            self.description = ours.map_err(failed)?;
        }
        let mp4 = self.mp4.as_mut().ok_or_else(over)?;
        let piece = Piece {
            number: number as u64,
            key,
            data: self.codec.stored(data).to_vec(),
        };
        mp4.piece(&piece).map_err(failed)?;
        let parts = mp4.to();
        Ok((parts.ready() >= PART).then(|| parts.take()))
    }

    /// Ends the film and looks at it again. The file is the head, all parts and the rest. How
    /// many frames and seconds it has is what the file says.
    ///
    /// # Errors
    /// When pictures are missing, or the file did not become what it should be.
    #[wasm_bindgen(
        unchecked_return_type = "[head: Uint8Array<ArrayBuffer>, rest: Uint8Array<ArrayBuffer>, frames: number, seconds: number]"
    )]
    pub fn finish(&mut self) -> Result<Array, JsError> {
        let mp4 = self.mp4.take().ok_or_else(over)?;
        let mut parts = mp4.finish(&self.description).map_err(failed)?;
        let is = look_again(&mut parts, &self.track, self.frames).map_err(failed)?;
        let (head, rest) = parts.finish();
        let seconds = is.duration as f64 / f64::from(is.timescale);
        let (head, rest) = (Uint8Array::from(&head[..]), Uint8Array::from(&rest[..]));
        let (frames, seconds) = ((is.frames as f64).into(), seconds.into());
        Ok(Array::of4(&head, &rest, &frames, &seconds))
    }
}

/// What was written and is not given away yet.
#[derive(Clone, Default)]
struct Written(Rc<RefCell<Vec<u8>>>);

impl Written {
    fn take(&self) -> Uint8Array {
        Uint8Array::from(&self.0.take()[..])
    }
}

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A PNG or a JPG that is given away while it is written, see `kino_media::PhotoWriter`.
#[wasm_bindgen]
pub struct PhotoFile {
    file: PhotoWriter<Written>,
    written: Written,
    row: usize,
}

#[wasm_bindgen]
impl PhotoFile {
    /// With a `quality` from 1 to 100 it is a JPG, and otherwise a PNG, which can have an opacity
    /// or 16 bits for a color.
    ///
    /// # Errors
    /// When there is no such file of this size.
    #[wasm_bindgen(constructor)]
    pub fn new(
        width: u32,
        height: u32,
        open: bool,
        deep: bool,
        quality: Option<u32>,
    ) -> Result<PhotoFile, JsError> {
        let format = match quality {
            Some(quality) => PhotoFormat::Jpeg { quality },
            None => PhotoFormat::Png {
                is_open: open,
                is_deep: deep,
            },
        };
        let written = Written::default();
        let file = PhotoWriter::new(written.clone(), [width, height], format).map_err(failed)?;
        Ok(PhotoFile {
            file,
            written,
            row: format.bytes_per_point() * width as usize,
        })
    }

    /// The next rows, and the next part of the file.
    ///
    /// # Errors
    /// When there are too many.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array<ArrayBuffer>")]
    pub fn rows(&mut self, points: &[u8]) -> Result<Uint8Array, JsError> {
        for row in points.chunks(self.row) {
            self.file.row(row).map_err(failed)?;
        }
        Ok(self.written.take())
    }

    /// The last part of the file.
    ///
    /// # Errors
    /// When rows are missing.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array<ArrayBuffer>")]
    pub fn finish(self) -> Result<Uint8Array, JsError> {
        Ok(self.file.finish().map_err(failed)?.take())
    }
}

fn failed(why: String) -> JsError {
    JsError::new(&why)
}

fn over() -> JsError {
    JsError::new("this film has ended")
}
