//! A film on its way into a file.

use kino_engine::{FilmId, Picture};
use kino_media::{Codec, Color, Mp4Writer, Parts, Piece, Track, Yuv, look_again};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{
    future_to_promise,
    js_sys::{Array, Promise, Uint8Array},
};

use crate::{Engine, wrong};

/// A film as it was at one moment, see `kino_engine::Export`.
#[wasm_bindgen]
pub struct Export(kino_engine::Export);

#[wasm_bindgen]
impl Export {
    /// How many frames it has.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn frames(&self) -> f64 {
        self.0.frames.frames as f64
    }

    /// `[24000, 1001]` is 24000 frames in 1001 seconds.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn rate(&self) -> Vec<u32> {
        self.0.rate.into()
    }

    /// The first frame of every shot that has any.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cuts(&self) -> Vec<f64> {
        let shots = self.0.frames.shots.iter();
        let seen = shots.filter(|shot| shot.frames > 0);
        seen.map(|shot| shot.first as f64).collect()
    }
}

#[wasm_bindgen]
impl Engine {
    /// See `kino_engine::Engine::export`.
    ///
    /// # Errors
    /// When there is no such film.
    pub fn export(&self, film: &str) -> Result<Export, JsError> {
        let id = FilmId::parse(film).ok_or_else(|| wrong(film))?;
        let export = self.engine.export(id);
        Ok(Export(export.map_err(|why| JsError::new(&why))?))
    }

    /// See `kino_engine::Engine::is_ready`.
    #[wasm_bindgen(js_name = isReady)]
    #[must_use]
    pub fn is_ready(&self, export: &Export, n: f64) -> bool {
        self.engine.is_ready(&export.0, n as i64)
    }

    /// A frame of it. The engine can be called while this is on its way. It fails when the card
    /// does, or when there is no such frame.
    #[wasm_bindgen(js_name = pictureOf, unchecked_return_type = "Promise<Drawn>")]
    pub fn picture_of(&mut self, export: &Export, n: f64, width: u32, height: u32) -> Promise {
        let drawn = self
            .engine
            .picture_of_export(&export.0, n as i64, width, height);
        future_to_promise(async move {
            let none = || JsError::new(&format!("the film has no frame {n}"));
            let (picture, _) = drawn.await.map_err(JsError::from)?.ok_or_else(none)?;
            Ok(Drawn {
                picture,
                yuv: Yuv::default(),
            }
            .into())
        })
    }
}

/// A frame that the card is done with. To turn all of it at once would hold up everything else.
#[wasm_bindgen]
pub struct Drawn {
    picture: Picture,
    yuv: Yuv,
}

#[wasm_bindgen]
impl Drawn {
    /// Turns so many more rows into what an encoder wants, called I420, and says whether these
    /// were the last ones. The number has to be even, and so do both sides of the picture.
    pub fn turn(&mut self, rows: usize) -> bool {
        let (width, rgba) = (self.picture.width as usize, &self.picture.rgba);
        let from = 4 * self.yuv.y.len();
        let to = rgba.len().min(from + 4 * width * rows);
        self.yuv.add(width, &rgba[from..to]);
        to == rgba.len()
    }

    /// The bytes as they are now: I420 when it was turned, and otherwise red, green, blue and
    /// opacity.
    #[wasm_bindgen(unchecked_return_type = "Uint8Array<ArrayBuffer>")]
    #[must_use]
    pub fn take(&self) -> Uint8Array {
        let Yuv { y, cb, cr } = &self.yuv;
        if y.is_empty() {
            return Uint8Array::from(&self.picture.rgba[..]);
        }
        let all = Uint8Array::new_with_length((y.len() + cb.len() + cr.len()) as u32);
        let mut at = 0;
        for part in [y, cb, cr] {
            let end = at + part.len() as u32;
            all.subarray(at, end).copy_from(part);
            at = end;
        }
        all
    }
}

/// How long the rest of some work takes, see `kino_engine::Pace`.
#[wasm_bindgen]
#[derive(Default)]
pub struct Pace(kino_engine::Pace);

#[wasm_bindgen]
impl Pace {
    /// Nothing is done yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Pace {
        Pace::default()
    }

    /// One more piece is done. It took so many milliseconds.
    pub fn took(&mut self, ms: f64) {
        self.0.took(ms);
    }

    /// How many seconds so many more pieces take. Nothing until a few are done.
    #[must_use]
    pub fn left(&self, pieces: f64) -> Option<f64> {
        self.0.left(pieces)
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
    /// The codec is `H.264`, `VP9` or `AV1`, and `level` only counts for VP9.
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
        };
        let frames = frames as u64;
        let mut mp4 = Mp4Writer::new(Parts::default(), track, frames).map_err(failed)?;
        mp4.to().begin();
        Ok(Video {
            mp4: Some(mp4),
            track,
            frames,
            codec,
            description: Vec::new(),
        })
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

fn failed(why: String) -> JsError {
    JsError::new(&why)
}

fn over() -> JsError {
    JsError::new("this film has ended")
}
