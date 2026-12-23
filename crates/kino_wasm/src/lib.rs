//! The engine as the browser sees it. Only translates; decides nothing.
#![cfg(target_arch = "wasm32")]

use kino_engine::Time;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{future_to_promise, js_sys::Promise};

/// The engine, drawing on one canvas.
#[wasm_bindgen]
pub struct Engine(kino_engine::Engine);

#[wasm_bindgen]
impl Engine {
    /// Opens the graphics card for `canvas`.
    ///
    /// # Errors
    /// When there is no usable card.
    pub async fn start(canvas: web_sys::OffscreenCanvas) -> Result<Engine, JsError> {
        std::panic::set_hook(Box::new(|info| error(&info.to_string())));
        let (width, height) = (canvas.width(), canvas.height());
        let target = kino_engine::wgpu::SurfaceTarget::OffscreenCanvas(canvas);
        Ok(Engine(
            kino_engine::Engine::on_screen(target, width, height).await?,
        ))
    }

    /// Settles with the reason when the graphics card is gone. Ask only once.
    #[wasm_bindgen(js_name = cardLost, unchecked_return_type = "Promise<string>")]
    #[must_use]
    pub fn card_lost(&self) -> Promise {
        let lost = self.0.card_lost();
        future_to_promise(async move { Ok(lost.await.into()) })
    }

    /// Opens the text of a project file.
    ///
    /// # Errors
    /// When this version cannot read it.
    pub fn open(&mut self, text: &str) -> Result<(), JsError> {
        Ok(self.0.open(text)?)
    }

    /// The name of the open project.
    #[wasm_bindgen(getter, js_name = projectName)]
    #[must_use]
    pub fn project_name(&self) -> String {
        self.0.project().name.clone()
    }

    /// Shows the picture at `flicks`. A JavaScript number counts them exactly for 147 days.
    ///
    /// # Errors
    /// When the screen is gone.
    pub fn show(&mut self, flicks: f64) -> Result<(), JsError> {
        Ok(self.0.show(Time::from_flicks(flicks as i64))?)
    }
}

/// See `kino_engine::same_everywhere`.
#[wasm_bindgen(js_name = sameEverywhere)]
#[must_use]
pub fn same_everywhere() -> String {
    kino_engine::same_everywhere()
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
