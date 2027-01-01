//! A film on its way into a file.

use kino_engine::{Depth, FilmId, Part, Picture, ShotId, Time, sound_paths};
use kino_media::Yuv;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{
    future_to_promise,
    js_sys::{Array, Promise, Uint8Array},
};

use crate::{Engine, wrong};

/// So many samples there are in a second of a file.
pub(super) const RATE: u32 = 48_000;

/// A film as it was at one moment, see `kino_engine::Export`.
#[wasm_bindgen]
pub struct Export(kino_engine::Export);

#[wasm_bindgen]
impl Export {
    /// How many frames the file has.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn frames(&self) -> f64 {
        self.0.parts.frames() as f64
    }

    /// Which frames of the film they are: the first one of every part, and the one after its last.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn parts(&self) -> Vec<f64> {
        let ends = self.0.parts.each().iter();
        ends.flat_map(|part| [part.start as f64, part.end as f64])
            .collect()
    }

    /// What the film is called.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn title(&self) -> String {
        self.0.title().into()
    }

    /// See `kino_engine::tape_of`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn tape(&self) -> Vec<i32> {
        self.0.tape.clone()
    }

    /// `[24000, 1001]` is 24000 frames in 1001 seconds.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn rate(&self) -> Vec<u32> {
        self.0.rate.into()
    }

    /// The first frame of every shot and every part, in the file.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cuts(&self) -> Vec<f64> {
        let all = self.0.parts.cuts(&self.0.frames).into_iter();
        all.map(|frame| frame as f64).collect()
    }

    /// See `kino_engine::Export::not_shown`, each as one text.
    #[wasm_bindgen(js_name = notShown)]
    #[must_use]
    pub fn not_shown(&self) -> Vec<String> {
        let all = self.0.not_shown().into_iter();
        all.map(|(name, why)| format!("{name}: {why}")).collect()
    }
}

/// The shots by their ids, if not all of them are meant, and the first and the last moment.
fn part(shots: Option<Vec<String>>, from: Option<f64>, to: Option<f64>) -> Result<Part, JsError> {
    let id = |text: &String| ShotId::parse(text).ok_or_else(|| wrong(text));
    let shots = shots.map(|shots| shots.iter().map(id).collect());
    Ok(Part {
        shots: shots.transpose()?,
        ends: [from, to].map(|end| end.map(|end| Time::from_flicks(end as i64))),
    })
}

#[wasm_bindgen]
impl Engine {
    /// See `kino_engine::Engine::export`: a film or these shots of it, and nothing before or
    /// after these two moments.
    ///
    /// # Errors
    /// When there is no such film or part of it.
    pub fn export(
        &self,
        film: &str,
        shots: Option<Vec<String>>,
        from: Option<f64>,
        to: Option<f64>,
    ) -> Result<Export, JsError> {
        let id = FilmId::parse(film).ok_or_else(|| wrong(film))?;
        let export = self.engine.export(id, &part(shots, from, to)?);
        Ok(Export(export.map_err(|why| JsError::new(&why))?))
    }

    /// All that is heard in a film or that part of it, for the `Sounds` of the other part, and where each of the
    /// files can be: its hash, and then the paths. It is only to `listen` to here, or for a file.
    ///
    /// # Errors
    /// When there is no such film, or nothing of it.
    #[wasm_bindgen(js_name = soundList, unchecked_return_type = "[list: Uint8Array<ArrayBuffer>, files: string[][]]")]
    pub fn sound_list(
        &self,
        film: &str,
        listen: bool,
        shots: Option<Vec<String>>,
        from: Option<f64>,
        to: Option<f64>,
    ) -> Result<Array, JsError> {
        let id = FilmId::parse(film).ok_or_else(|| wrong(film))?;
        // Every browser plays 16 bits, and not every one more.
        let depth = match listen {
            true => Depth::Sixteen,
            false => Depth::TwentyFour,
        };
        let part = part(shots, from, to)?;
        let sound = self.engine.sound(id, &part, (RATE, depth), listen);
        let sound = sound.map_err(|why| JsError::new(&why))?;
        let files = Array::new();
        for hash in sound.files() {
            let file = Array::of1(&JsValue::from_str(&hash));
            for path in sound_paths(&hash) {
                file.push(&path.into());
            }
            files.push(&file);
        }
        Ok(Array::of2(&Uint8Array::from(&sound.write()[..]), &files))
    }

    /// See `kino_engine::Engine::is_ready`.
    #[wasm_bindgen(js_name = isReady)]
    #[must_use]
    pub fn is_ready(&mut self, export: &Export, n: f64, width: u32, height: u32) -> bool {
        self.engine.is_ready(&export.0, n as i64, [width, height])
    }

    /// See `kino_engine::Engine::draw_more`.
    #[wasm_bindgen(js_name = drawMore)]
    #[must_use]
    pub fn draw_more(&mut self, export: &Export, n: f64, size: &[u32], many: u32) -> bool {
        let &[width, height] = size else {
            return true;
        };
        self.engine
            .draw_more(&export.0, n as i64, [width, height], many)
    }

    /// See `kino_engine::Engine::part_drawn`.
    #[wasm_bindgen(js_name = partDrawn)]
    #[must_use]
    pub fn part_drawn(&self) -> f64 {
        self.engine.part_drawn()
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

/// A frame as a picture of any size, see `kino_engine::Photo`.
#[wasm_bindgen]
pub struct Photo(kino_engine::Photo);

#[wasm_bindgen]
impl Photo {
    /// How many parts there are in a row, and how many rows.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn parts(&self) -> Vec<u32> {
        self.0.parts().into()
    }
}

#[wasm_bindgen]
impl Engine {
    /// See `kino_engine::Engine::photo`. With `open` nothing is behind everything, and with `deep`
    /// every color has 16 bits.
    ///
    /// # Errors
    /// When there is no such frame, or the card cannot draw a part of it.
    pub fn photo(
        &mut self,
        export: &Export,
        n: f64,
        width: u32,
        height: u32,
        open: bool,
        deep: bool,
    ) -> Result<Photo, JsError> {
        let wanted = export.0.wanted([width, height], open, deep);
        let photo = self.engine.photo(&export.0, n as i64, wanted);
        let photo = photo.map_err(|why| JsError::new(&why))?;
        photo
            .map(Photo)
            .ok_or_else(|| JsError::new(&format!("the film has no frame {n}")))
    }

    /// See `kino_engine::Engine::draw_part`.
    #[wasm_bindgen(js_name = drawPart)]
    #[must_use]
    pub fn draw_part(&mut self, export: &Export, photo: &Photo, which: u32, many: u32) -> bool {
        self.engine.draw_part(&export.0, &photo.0, which, many)
    }

    /// See `kino_engine::Engine::part_of_photo`.
    #[wasm_bindgen(
        js_name = partOf,
        unchecked_return_type = "Promise<[width: number, height: number, points: Uint8Array<ArrayBuffer>]>"
    )]
    pub fn part_of(&mut self, export: &Export, photo: &Photo, which: u32) -> Promise {
        let coming = self.engine.part_of_photo(&export.0, &photo.0, which);
        future_to_promise(async move {
            let piece = coming.await.map_err(JsError::from)?;
            let [width, height] = piece.size.map(JsValue::from);
            Ok(Array::of3(&width, &height, &Uint8Array::from(&piece.rgba[..])).into())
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
