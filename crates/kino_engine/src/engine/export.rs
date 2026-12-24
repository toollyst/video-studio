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
        self.album.borrow_mut().hold(&self.project);
        Ok(Export {
            rate: film.fps,
            frames,
            project: Arc::clone(&self.project),
        })
    }

    /// Asks for all pictures on the surfaces of its frame `n`, and gives whether they are there.
    pub fn is_ready(&self, export: &Export, n: i64) -> bool {
        let is = evaluate_film(&export.project, &export.frames, n, 0.0);
        is.is_none_or(|is| self.has_pictures(is.at.pictures.values()))
    }

    /// The frame `n` of it, as [`Engine::picture_of_film`] makes it.
    pub fn picture_of_export(
        &mut self,
        export: &Export,
        n: i64,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Result<Option<(Picture, FilmMoment)>, GpuError>> + use<> {
        let is = evaluate_film(&export.project, &export.frames, n, 0.0);
        self.picture_of_moment(is, width, height)
    }
}

#[cfg(test)]
mod tests {
    use kino_document::{Is, Json};
    use kino_frame::PictureKey;

    use super::*;
    use crate::engine::play::tests::{engine, film};

    /// Reads those of `files` that the engine asks for, like a browser. Gives what it asked for.
    fn read(engine: &mut Engine, files: &[(String, &[u8])]) -> String {
        let wanted = engine.take_wanted();
        let Is::List(all) = Json::read(&wanted, 1).unwrap().is else {
            panic!()
        };
        for one in all {
            let is = |name| match &one.get(name).unwrap().is {
                Is::Text(text) => text.clone(),
                _ => panic!(),
            };
            let Some((_, bytes)) = files.iter().find(|(path, _)| path.contains(&is("asset")))
            else {
                continue;
            };
            let key = PictureKey(u64::from_str_radix(&is("key"), 16).unwrap());
            let (found, levels) = kino_assets::prepare(bytes, "file").unwrap();
            assert!(engine.picture_starts(key, &found.line()));
            for (level, bytes) in (0..).zip(levels) {
                assert!(engine.picture_rows(key, level, 0, &bytes));
            }
            engine.picture_ends(key, Ok(()));
        }
        wanted
    }

    #[test]
    fn its_pictures_stay_when_another_project_is_opened() {
        let Some(mut engine) = engine() else {
            return;
        };
        let bricks = include_bytes!("../../../../tests/pictures/bricks-color.png");
        let wood = include_bytes!("../../../../tests/pictures/wood-color.png");
        let files = [&bricks[..], wood].map(|bytes| {
            let (path, _) = crate::picture_file("a.png", bytes).unwrap();
            (path, bytes)
        });
        let hash = |n: usize| files[n].0.rsplit('/').next().unwrap().replace(".png", "");
        for (entity, n) in [("5", 0), ("6", 1)] {
            let said = engine.run(&format!(
                r#"{{"name":"entity.setMaterial","by":"pe_me","args":{{
                "entity":"en_01kdvdna0{entity}e00800000000000{entity}",
                "maps":{{"base_color":{{"asset":"{}"}}}}}}}}"#,
                hash(n)
            ));
            assert!(said.contains("changed"), "{said}");
        }
        let draw = |engine: &mut Engine, export: &Export| {
            let drawn = engine.picture_of_export(export, 30, 64, 36);
            pollster::block_on(drawn).unwrap().unwrap().0
        };
        let export = engine.export(film()).unwrap();
        // Somebody leaves before the second one is read.
        assert!(!engine.is_ready(&export, 30));
        assert_eq!(read(&mut engine, &files[..1]).matches("asset\"").count(), 2);
        let left = engine.files_for_exports();
        assert!(
            left.contains(&files[1].0) && !left.contains(&files[0].0),
            "{left:?}"
        );
        let other = Project::default().to_files();
        for _ in 0..2 {
            engine.open(&other).unwrap();
        }
        assert!(!engine.is_ready(&export, 30));
        let wanted = read(&mut engine, &files);
        assert!(
            wanted.contains(&hash(1)) && !wanted.contains(&hash(0)),
            "{wanted}"
        );
        assert!(engine.is_ready(&export, 30));
        assert_eq!(engine.files_for_exports(), "[]\n");
        let away = draw(&mut engine, &export);

        // It is the same as when nobody leaves.
        let project = export.project.to_files();
        engine.open(&project).unwrap();
        let stayed = engine.export(film()).unwrap();
        assert!(engine.is_ready(&stayed, 30) && engine.bad_pictures().is_empty());
        assert!(draw(&mut engine, &stayed) == away);
        // Nothing stays longer than it is needed.
        drop((export, stayed));
        engine.open(&other).unwrap();
        engine.open(&project).unwrap();
        let again = engine.export(film()).unwrap();
        assert!(!engine.is_ready(&again, 30));
    }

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
