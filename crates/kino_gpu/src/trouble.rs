use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, OnceLock};

/// What went wrong with a card where nobody was listening for it.
///
/// A card can go away at any time, and `wgpu` ends the whole program when it is used after that.
/// Whoever draws a long film wants to open another one and go on. So all of it comes here first.
#[derive(Clone, Default)]
pub(crate) struct Trouble {
    /// Why the card is gone.
    lost: Arc<OnceLock<String>>,
    /// The first mistake that nobody was listening for.
    mistake: Arc<OnceLock<String>>,
}

impl Trouble {
    /// Listens for mistakes, and gives what is to be told why the card is gone.
    pub(crate) fn listen(&self, device: &wgpu::Device) -> impl Fn(&str) + Send + 'static {
        // A browser writes them into its console, and goes on.
        if cfg!(not(target_family = "wasm")) {
            let mistake = Arc::clone(&self.mistake);
            device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
                _ = mistake.set(error.to_string());
            }));
        }
        let lost = Arc::clone(&self.lost);
        move |why| {
            let why = if why.is_empty() {
                "it gave no reason"
            } else {
                why
            };
            _ = lost.set(why.into());
        }
    }

    pub(crate) fn why_lost(&self) -> Option<String> {
        self.lost.get().cloned()
    }

    /// Asks the card what is finished.
    pub(crate) fn poll(&self, device: &wgpu::Device, how: wgpu::PollType) -> Result<(), String> {
        // `wgpu` panics here when the card goes away while it is asked.
        match catch_unwind(AssertUnwindSafe(|| device.poll(how))) {
            Ok(polled) => polled.map(|_| ()).map_err(|e| e.to_string()),
            Err(panic) => match self.why_lost() {
                Some(why) => Err(why),
                None => resume_unwind(panic),
            },
        }
    }

    /// An error when the card is gone. Then all other mistakes come from that. Without it they
    /// are ours, and nobody should go on with pictures that can be wrong.
    #[allow(clippy::panic)]
    pub(crate) fn nothing_but_lost(&self) -> Result<(), String> {
        if let Some(why) = self.why_lost() {
            return Err(why);
        }
        match self.mistake.get() {
            Some(mistake) => panic!("{mistake}"),
            None => Ok(()),
        }
    }
}
