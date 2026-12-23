//! A film that is made into a file while the project goes on.

use std::sync::Arc;

use kino_document::{FilmId, Project};
use kino_evaluate::{FilmFrames, FilmMoment, evaluate_film};
use kino_gpu::{GpuError, Picture};

use super::Engine;
use crate::film::frames_of;

/// A film as it was when it was asked for. What is done to the project after that changes the
/// project and not this.
pub struct Export {
    project: Arc<Project>,
    /// `[24000, 1001]` is 24000 frames in 1001 seconds.
    pub rate: [u32; 2],
    /// Its frames.
    pub frames: FilmFrames,
}

impl Engine {
    /// Holds on to a film as it is now, without what is being dragged. This copies nothing: the
    /// project is copied once when it is used for the next time, for as long as this is there.
    ///
    /// # Errors
    /// When there is no such film, or its frames cannot be counted.
    pub fn export(&self, film: FilmId) -> Result<Export, String> {
        let (film, frames) = frames_of(&self.project, film).map_err(|refusal| refusal.say)?;
        Ok(Export {
            rate: film.fps,
            frames,
            project: Arc::clone(&self.project),
        })
    }

    /// The frame `n` of it, as [`Engine::picture_of_film`] makes it.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture_of_export(
        &mut self,
        export: &Export,
        n: i64,
        width: u32,
        height: u32,
    ) -> Result<Option<(Picture, FilmMoment)>, GpuError> {
        let is = evaluate_film(&export.project, &export.frames, n, 0.0);
        self.picture_of_moment(is, width, height).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::play::tests::{engine, film};

    #[test]
    fn it_stays_what_it_was_when_it_began() {
        let Some(mut engine) = engine() else {
            return;
        };
        let draw = |engine: &mut Engine, export: &Export| {
            let drawn = engine.picture_of_export(export, 30, 64, 36);
            pollster::block_on(drawn).unwrap().unwrap().0
        };
        let export = engine.export(film()).unwrap();
        assert!(Arc::ptr_eq(&engine.project, &export.project));
        let before = draw(&mut engine, &export);

        for n in 1..=100 {
            let size = format!(r#"[2,1.4,{}]"#, 4.2 - f64::from(n) / 50.0);
            let command = format!(
                r#"{{"name":"entity.setBody", "by":"pe_me",
                "args":{{"entity":"en_01kdvdna05e008000000000005","body":{{"params":{{"size":{size}}}}}}}}}"#
            );
            let said = engine.run(&command);
            assert!(said.contains("changed"), "{said}");
        }
        assert_eq!(engine.history.at(), 100);
        assert!(draw(&mut engine, &export) == before);
        // There were never more than two of them.
        assert_eq!(Arc::strong_count(&export.project), 1);
        let after = engine.export(film()).unwrap();
        assert!(draw(&mut engine, &after) != before);
        drop((export, after));
        assert_eq!(Arc::strong_count(&engine.project), 1);
        assert!(engine.files().contains("[2,1.4,2.2]"));
        assert!(
            engine
                .export(FilmId::parse("fi_01kdvdna01e008000000000009").unwrap())
                .is_err()
        );
    }
}
