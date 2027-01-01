//! The engine as the browser sees it. Only translates; decides nothing.
#![cfg(target_arch = "wasm32")]

mod film;

use kino_engine::{
    FilmId, LayerId, Onion, PictureKey, PlacementId, Refusal, SceneId, Small, Through, Time, Write,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{
    future_to_promise,
    js_sys::{Array, JsString, Promise, Uint8Array},
};

/// A graphics card that is open.
#[wasm_bindgen]
pub struct Card(kino_engine::Gpu);

/// The engine, drawing on any number of canvases.
#[wasm_bindgen]
pub struct Engine {
    engine: kino_engine::Engine,
    has_sample: bool,
}

#[wasm_bindgen]
impl Engine {
    /// Opens the graphics card.
    ///
    /// # Errors
    /// When there is no usable card.
    pub async fn start() -> Result<Engine, JsError> {
        std::panic::set_hook(Box::new(|info| error(&info.to_string())));
        // Another engine in the same program may have said so before.
        _ = kino_engine::COMPOSE.set(|text| JsString::from(text).normalize("NFC").into());
        Ok(Engine {
            engine: kino_engine::Engine::start().await?,
            has_sample: false,
        })
    }

    /// See `kino_engine::Engine::add_view`.
    ///
    /// # Errors
    /// When it is refused.
    #[wasm_bindgen(js_name = addView)]
    pub fn add_view(
        &mut self,
        view: &str,
        canvas: web_sys::OffscreenCanvas,
    ) -> Result<(), JsError> {
        let target = kino_engine::wgpu::SurfaceTarget::OffscreenCanvas(canvas);
        self.engine.add_view(view, target).map_err(said)
    }

    /// See `kino_engine::Engine::finished`.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    #[must_use]
    pub fn finished(&self) -> Promise {
        let finished = self.engine.finished();
        future_to_promise(async move {
            finished.await;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// See `kino_engine::Engine::set_views`.
    ///
    /// # Errors
    /// When it is refused.
    #[wasm_bindgen(js_name = setViews)]
    pub fn set_views(&mut self, changes: &str) -> Result<(), JsError> {
        self.engine.set_views(changes).map_err(said)
    }

    /// See `kino_engine::Engine::drop_view`.
    #[wasm_bindgen(js_name = dropView)]
    pub fn drop_view(&mut self, id: &str) {
        self.engine.drop_view(id);
    }

    /// Opens a graphics card for [`Engine::take_card`]. The engine can be used meanwhile.
    ///
    /// # Errors
    /// When there is none that can be used.
    #[wasm_bindgen(js_name = openCard)]
    pub async fn open_card() -> Result<Card, JsError> {
        Ok(Card(kino_engine::Gpu::open().await?))
    }

    /// See `kino_engine::Engine::take_card`.
    #[wasm_bindgen(js_name = takeCard)]
    pub fn take_card(&mut self, card: Card) {
        self.engine.take_card(card.0);
    }

    /// Settles with the reason when the graphics card is gone. Ask only once for each.
    #[wasm_bindgen(js_name = cardLost, unchecked_return_type = "Promise<string>")]
    #[must_use]
    pub fn card_lost(&self) -> Promise {
        let lost = self.engine.card_lost();
        future_to_promise(async move { Ok(lost.await.into()) })
    }

    /// See `kino_engine::Engine::settled`.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn settled(&mut self) -> Promise {
        let settled = self.engine.settled();
        future_to_promise(async move {
            settled.await;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// Opens a project. Keeps the old one when that fails.
    ///
    /// # Errors
    /// When this version cannot read it.
    pub fn open(&mut self, files: &Files) -> Result<(), JsError> {
        Ok(self.engine.open(&files.0)?)
    }

    /// See `kino_engine::Engine::touched`.
    #[must_use]
    pub fn touched(&self) -> bool {
        self.engine.touched()
    }

    /// Opens a folder to save in it, see `kino_engine::Engine::open_to_save`.
    ///
    /// # Errors
    /// When it is no project this version can read. The old one stays open.
    #[wasm_bindgen(js_name = openToSave)]
    pub fn open_to_save(&mut self, files: Files, take: bool, lose: bool) -> Result<bool, JsError> {
        Ok(self.engine.open_to_save(files.0, take, lose)?)
    }

    /// See `kino_engine::Engine::take_over`.
    ///
    /// # Errors
    /// When it is no project this version can read. The old one stays open.
    #[wasm_bindgen(js_name = takeOver)]
    pub fn take_over(&mut self, files: Files) -> Result<(), JsError> {
        Ok(self.engine.take_over(files.0)?)
    }

    /// See `kino_engine::Engine::set_read_only`. Without anything to `say` it is over.
    #[wasm_bindgen(js_name = setReadOnly)]
    pub fn set_read_only(&mut self, say: Option<String>, fix: Option<String>) {
        self.engine
            .set_read_only(say.map(|say| (say, fix.unwrap_or_default())));
    }

    /// See `kino_engine::Engine::tick`.
    pub fn tick(&mut self, now: Option<f64>) {
        self.engine.tick(now.map(|now| now as u64));
    }

    /// What has to be done to the real folder, each `[what, path]` and then the bytes or the
    /// path it goes to. See `kino_engine::Engine::take_writes`.
    #[wasm_bindgen(
        js_name = takeWrites,
        unchecked_return_type = "[what: string, path: string, rest?: Uint8Array | string][]"
    )]
    pub fn take_writes(&mut self) -> Array {
        let bytes = |bytes: Vec<u8>| Uint8Array::from(&bytes[..]).into();
        let writes = self.engine.take_writes().into_iter();
        let writes = writes.map(|write| {
            let (what, path, rest): (_, _, JsValue) = match write {
                Write::Append { path, bytes: is } => ("append", path, bytes(is)),
                Write::Write { path, bytes: is } => ("write", path, bytes(is)),
                Write::Rename { from, to } => ("rename", from, to.into()),
                Write::Remove { path } => ("remove", path, JsValue::UNDEFINED),
                Write::Sync { path } => ("sync", path, JsValue::UNDEFINED),
            };
            Array::of3(&what.into(), &path.into(), &rest)
        });
        writes.collect()
    }

    /// See `kino_engine::Engine::run`.
    pub fn run(&mut self, command: &str) -> String {
        self.engine.run(command)
    }

    /// See `kino_engine::Engine::ask`.
    pub fn ask(&mut self, question: &str) -> String {
        self.engine.ask(question)
    }

    /// See `kino_engine::Engine::ask_drawn`.
    #[wasm_bindgen(js_name = askDrawn, unchecked_return_type = "Promise<string>")]
    pub fn ask_drawn(&mut self, question: &str) -> Promise {
        let said = self.engine.ask_drawn(question);
        future_to_promise(async move { Ok(said.await.map_err(JsError::from)?.into()) })
    }

    /// See `kino_engine::Engine::mark` and `show_paths`. There is a space between two of them.
    /// `count` and `every` are for `show_onion`, and 0 when there is none.
    pub fn mark(
        &mut self,
        placements: &str,
        layer: Option<String>,
        paths: bool,
        count: u32,
        every: u32,
    ) {
        let all = placements.split(' ').filter_map(PlacementId::parse);
        let layer = layer.as_deref().and_then(LayerId::parse);
        self.engine.mark(all.collect(), layer);
        self.engine.show_paths(paths);
        self.engine.show_onion(Some(Onion { count, every }));
    }

    /// After how many milliseconds in which nothing was done the files are written.
    #[wasm_bindgen(js_name = restsAfter)]
    pub fn rests_after(&self) -> f64 {
        self.engine.rests_after() * 1000.0
    }

    /// See `kino_engine::Engine::set_quality`.
    ///
    /// # Errors
    /// When no card can do that.
    #[wasm_bindgen(js_name = setQuality)]
    pub fn set_quality(&mut self, quality: &str) -> Result<(), JsError> {
        let set = self.engine.set_quality(quality);
        set.map_err(|why| JsError::new(&why))
    }

    /// See `kino_engine::Engine::new_project` and `kino_engine::files_as_text`.
    ///
    /// # Errors
    /// When something in the commands is wrong.
    #[wasm_bindgen(js_name = newProject)]
    pub fn new_project(
        &self,
        name: &str,
        seed: &str,
        commands: &str,
        with: &str,
    ) -> Result<String, JsError> {
        let files = self.engine.new_project(name, seed, commands, with);
        Ok(kino_engine::files_as_text(&files.map_err(said)?))
    }

    /// See `kino_engine::Engine::set_usual`.
    ///
    /// # Errors
    /// What is wrong with it.
    #[wasm_bindgen(js_name = setUsual)]
    pub fn set_usual(
        &mut self,
        new: &str,
        marks: &str,
        worlds: &str,
        work: &str,
    ) -> Result<(), JsError> {
        self.engine
            .set_usual(new, marks, worlds, work)
            .map_err(|why| JsError::new(&why))
    }

    /// See `kino_engine::Engine::show_better`.
    #[wasm_bindgen(js_name = showBetter)]
    pub fn show_better(&mut self) {
        self.engine.show_better();
    }

    /// See `kino_engine::Engine::files`.
    #[must_use]
    pub fn files(&self) -> String {
        self.engine.files()
    }

    /// See `kino_engine::Engine::choose_film`.
    ///
    /// # Errors
    /// When a text is not an id.
    #[wasm_bindgen(js_name = chooseFilm)]
    pub fn choose_film(&mut self, film: Option<String>) -> Result<(), JsError> {
        let read = |film: String| FilmId::parse(&film).ok_or_else(|| wrong(&film));
        self.engine.choose_film(film.map(read).transpose()?);
        Ok(())
    }

    /// Shows a scene at `flicks` as `camera` sees it, or from `view` when there is one, which is
    /// JSON: see `kino_engine::view`. Gives what that is, see `kino_engine::Engine::show_scene`.
    ///
    /// # Errors
    /// When a text is not an id or a view.
    #[wasm_bindgen(js_name = showScene)]
    pub fn show_scene(
        &mut self,
        scene: &str,
        camera: Option<String>,
        flicks: f64,
        view: Option<String>,
    ) -> Result<String, JsError> {
        let scene = SceneId::parse(scene).ok_or_else(|| wrong(scene))?;
        let through = match (view, camera) {
            (Some(view), _) => {
                let view = kino_engine::view(&view);
                Through::View(view.map_err(said)?)
            }
            (None, Some(id)) => {
                Through::Camera(Some(PlacementId::parse(&id).ok_or_else(|| wrong(&id))?))
            }
            (None, None) => Through::Camera(None),
        };
        let time = Time::from_flicks(flicks as i64);
        Ok(self.engine.show_scene(scene, through, time))
    }

    /// Shows the frame `n` of a film, as another camera sees it when there is one. Gives what that is, see `kino_engine::Engine::show_film`.
    ///
    /// # Errors
    /// When a text is not an id.
    #[wasm_bindgen(js_name = showFilm)]
    pub fn show_film(
        &mut self,
        film: &str,
        n: f64,
        camera: Option<String>,
    ) -> Result<String, JsError> {
        let film = FilmId::parse(film).ok_or_else(|| wrong(film))?;
        let camera = camera.map(|id| PlacementId::parse(&id).ok_or_else(|| wrong(&id)));
        Ok(self.engine.show_film(film, n as i64, camera.transpose()?))
    }

    /// See `kino_engine::Engine::play`.
    pub fn play(&mut self, command: &str) -> String {
        self.engine.play(command)
    }

    /// See `kino_engine::Engine::heard`. The device counts seconds.
    pub fn heard(&mut self, device: Option<f64>, now: f64) {
        self.engine
            .heard(device.map(|s| time(s * 1000.0)), time(now));
    }

    /// See `kino_engine::Engine::begin_at`.
    #[wasm_bindgen(js_name = beginAt)]
    pub fn begin_at(&mut self, device: f64) {
        self.engine.begin_at(time(device * 1000.0));
    }

    /// See `kino_engine::Engine::course`.
    pub fn course(&mut self) -> String {
        self.engine.course(film::RATE)
    }

    /// See `kino_engine::Engine::show_soon`.
    #[wasm_bindgen(js_name = showSoon)]
    pub fn show_soon(&mut self) {
        self.engine.show_soon();
    }

    /// See `kino_engine::Engine::rehearsed`. The clock counts milliseconds.
    pub fn rehearsed(&mut self, now: f64) -> bool {
        self.engine.rehearsed(time(now))
    }

    /// See `kino_engine::Engine::play_on`. The clock counts milliseconds.
    #[wasm_bindgen(js_name = playOn)]
    pub fn play_on(&mut self, now: f64) -> Option<String> {
        self.engine.play_on(time(now))
    }

    /// A small picture of a shot or an entity: its fingerprint, width, height and points. Nothing
    /// when the fingerprint is still the one that is `known`. The engine can be called while this
    /// is on its way. `of` is JSON: see `kino_engine::Small`.
    ///
    /// # Errors
    /// When `of` is neither. What it gives fails when the card does.
    #[wasm_bindgen(
        js_name = smallPicture,
        unchecked_return_type = "Promise<[print: string, width: number, height: number, points: Uint8Array<ArrayBuffer>] | undefined>"
    )]
    pub fn small_picture(&mut self, of: String, known: Option<String>) -> Result<Promise, JsError> {
        let of = Small::read(&of).map_err(said)?;
        // As a text, because a number in JavaScript has not enough digits.
        let known = known.and_then(|known| known.parse().ok());
        let drawn = self.engine.small_picture(of, known);
        Ok(future_to_promise(async move {
            let drawn = drawn.await.map_err(JsError::from)?;
            Ok(drawn.map_or(JsValue::UNDEFINED, |(print, picture)| {
                let points = Uint8Array::from(&picture.rgba[..]);
                let (width, height) = (picture.width.into(), picture.height.into());
                Array::of4(&print.to_string().into(), &width, &height, &points).into()
            }))
        }))
    }

    /// See `kino_engine::Engine::take_wanted`.
    #[wasm_bindgen(js_name = takeWanted)]
    pub fn take_wanted(&mut self) -> String {
        self.engine.take_wanted()
    }

    /// See `kino_engine::Engine::files_for_exports`.
    #[wasm_bindgen(js_name = filesForExports)]
    #[must_use]
    pub fn files_for_exports(&self) -> String {
        self.engine.files_for_exports()
    }

    /// See `kino_engine::Engine::picture_starts`. `key` is as `takeWanted` says it.
    #[wasm_bindgen(js_name = pictureStarts)]
    pub fn picture_starts(&mut self, key: &str, line: &str) -> Option<Vec<u32>> {
        let levels = self.engine.picture_starts(picture_key(key), line);
        levels.map(Vec::from)
    }

    /// See `kino_engine::Engine::picture_stops`.
    #[wasm_bindgen(js_name = pictureStops)]
    pub fn picture_stops(&mut self, key: &str) {
        self.engine.picture_stops(picture_key(key));
    }

    /// See `kino_engine::Engine::picture_rows`.
    #[wasm_bindgen(js_name = pictureRows)]
    pub fn picture_rows(&mut self, key: &str, level: u32, first: u32, bytes: &[u8]) -> bool {
        self.engine
            .picture_rows(picture_key(key), level, first, bytes)
    }

    /// See `kino_engine::Engine::picture_ends`. `why` is why it cannot be used.
    #[wasm_bindgen(js_name = pictureEnds)]
    pub fn picture_ends(&mut self, key: &str, why: Option<String>) {
        let end = why.map_or(Ok(()), Err);
        self.engine.picture_ends(picture_key(key), end);
    }

    /// See `kino_engine::Engine::picture_is_wrong`.
    #[wasm_bindgen(js_name = pictureIsWrong)]
    pub fn picture_is_wrong(&mut self, key: &str, path: &str, sum: &str) -> Option<String> {
        self.engine.picture_is_wrong(picture_key(key), path, sum)
    }

    /// See `kino_engine::Engine::look_over`.
    #[wasm_bindgen(js_name = lookOver)]
    pub fn look_over(&mut self) -> String {
        self.engine.look_over()
    }

    /// See `kino_engine::Engine::looked_at`. `why` is why nobody can read it.
    #[wasm_bindgen(js_name = lookedAt)]
    pub fn looked_at(
        &mut self,
        asset: &str,
        path: Option<String>,
        sum: Option<String>,
        why: &str,
    ) -> bool {
        let sum = sum.as_deref().ok_or(why);
        self.engine.looked_at(asset, path.as_deref(), sum)
    }

    /// See `kino_engine::Engine::picture_came`.
    #[wasm_bindgen(js_name = pictureCame)]
    pub fn picture_came(&mut self, asset: &str) {
        self.engine.picture_came(asset);
    }

    /// Shows the picture at `flicks`. A JavaScript number counts them exactly for 147 days.
    pub fn show(&mut self, flicks: f64) {
        self.engine.show(Time::from_flicks(flicks as i64));
    }

    /// Shows the sample scene at `flicks`.
    #[wasm_bindgen(js_name = showSample)]
    pub fn show_sample(&mut self, flicks: f64) {
        if !self.has_sample {
            for (key, mesh) in kino_engine::sample_meshes() {
                self.engine.put_mesh(key, &mesh);
            }
            self.has_sample = true;
        }
        let moment = kino_engine::sample(Time::from_flicks(flicks as i64));
        self.engine.show_frame(&moment);
    }
}

fn time(milliseconds: f64) -> Time {
    let flicks = milliseconds * kino_engine::FLICKS_PER_SECOND as f64 / 1000.0;
    Time::from_flicks(flicks.round() as i64)
}

fn picture_key(key: &str) -> PictureKey {
    PictureKey(u64::from_str_radix(key, 16).unwrap_or_default())
}

fn said(refusal: Refusal) -> JsError {
    JsError::new(&refusal.say)
}

fn wrong(id: &str) -> JsError {
    JsError::new(&format!("\"{id}\" is not the id of what is shown"))
}

/// The files of a project.
#[wasm_bindgen]
#[derive(Default)]
pub struct Files(kino_engine::Files);

#[wasm_bindgen]
impl Files {
    /// No files yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Files {
        Files::default()
    }

    /// Adds one. `path` is the place inside the folder of the project.
    pub fn add(&mut self, path: String, bytes: Vec<u8>) {
        self.0.insert(path, bytes);
    }
}

/// See `kino_engine::same_everywhere`. Only tests ask, so visitors do not download it.
///
/// # Errors
/// When `files` is not a project, or a command is refused.
#[cfg(feature = "checks")]
#[wasm_bindgen(js_name = sameEverywhere)]
pub fn same_everywhere(
    files: &Files,
    commands: &str,
    pictures: &Files,
    sounds: &Files,
) -> Result<String, JsError> {
    Ok(kino_engine::same_everywhere(
        &files.0,
        commands,
        &pictures.0,
        &sounds.0,
    )?)
}

/// How many flicks a second has.
#[wasm_bindgen(js_name = flicksPerSecond)]
#[must_use]
pub fn flicks_per_second() -> f64 {
    kino_engine::FLICKS_PER_SECOND as f64
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn error(message: &str);
}
