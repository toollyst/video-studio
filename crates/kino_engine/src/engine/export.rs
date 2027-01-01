//! A film that is made into a file while the project goes on.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use kino_audio::Depth;
use kino_document::{FilmId, Motion, PlacementId, Project, ShotId};
use kino_evaluate::{FilmFrames, FilmMoment, Kept, Parts, SceneMoment, WholeFrame};
use kino_gpu::{GpuError, Picture};
use kino_math::Time;

use super::room::Who;
use super::views::Stack;
use super::{Begun, Engine};
use crate::film::{frames_of, tape_of};
use crate::sounds::SoundFile;

/// What of a film is wanted: all of it, only these shots, and nothing before or after a moment.
/// The frame that is seen at the last one is in it too.
#[derive(Clone, Debug, Default)]
pub struct Part {
    /// The shots, in whatever order. They come in the order of the film.
    pub shots: Option<Vec<ShotId>>,
    /// The first moment and the last one.
    pub ends: [Option<Time>; 2],
}

impl Part {
    fn of(&self, frames: &FilmFrames) -> Result<Parts, String> {
        Parts::between(frames, self.shots.as_deref(), self.ends)
    }
}

/// A film as it was when it was asked for. What is done to the project after that changes the
/// project and not this.
pub struct Export {
    pub(super) project: Arc<Project>,
    /// `[24000, 1001]` is 24000 frames in 1001 seconds.
    pub rate: [u32; 2],
    /// All of its frames.
    pub frames: FilmFrames,
    /// Those that the file has.
    pub parts: Parts,
    /// What they are called, see [`tape_of`].
    pub tape: Vec<i32>,
    /// Whatever anybody chooses later, a file is one from its beginning to its end.
    pub(super) quality: Stack,
    /// Who films all of it, instead of the cameras of its shots.
    camera: Option<PlacementId>,
    not_shown: RefCell<BTreeSet<(String, String)>>,
    /// Its own, because the project of the engine goes another way.
    kept: RefCell<Kept>,
    /// As long as this is there it needs pictures.
    needs: Rc<()>,
}

/// The same project, in which no layer is seen alone. That is only for whoever works on it.
fn with_all_layers(project: &Arc<Project>) -> Arc<Project> {
    let alone = |motion: &Motion| motion.layers().iter().any(|layer| layer.solo);
    let mut own = Arc::clone(project);
    if project.motions.values().any(alone) {
        let motions = Arc::make_mut(&mut own).motions.values_mut();
        let takes = motions.flat_map(|motion| &mut motion.takes);
        for layer in takes.flat_map(|take| &mut take.layers) {
            layer.solo = false;
        }
    }
    own
}

impl Export {
    /// The same seen by this camera, wherever it is in the scene.
    #[must_use]
    pub fn through(mut self, camera: Option<PlacementId>) -> Self {
        self.camera = camera;
        self
    }

    /// What the film is called.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.project.settings.name
    }

    /// The pictures on the surfaces of its frames so far that could not be used: what the file
    /// was called, and why.
    #[must_use]
    pub fn not_shown(&self) -> Vec<(String, String)> {
        self.not_shown.borrow().iter().cloned().collect()
    }

    pub(super) fn who(&self) -> Who {
        Who::Export(Rc::downgrade(&self.needs))
    }

    /// What the frame `n` of the file shows.
    pub(super) fn at(&self, n: i64) -> Option<WholeFrame> {
        let frame = self.parts.at(n)?;
        let mut kept = self.kept.borrow_mut();
        kept.evaluate_frame(&self.project, &self.frames, frame, self.camera)
    }

    pub(super) fn part(&self, frame: &WholeFrame, part: [u32; 2]) -> Option<SceneMoment> {
        let mut kept = self.kept.borrow_mut();
        kept.evaluate_part(&self.project, frame, part)
    }
}

impl Engine {
    /// For whoever only makes pictures of films with it: from now on no layer is seen alone. What
    /// it says about the project is not what its files say any more.
    pub fn see_all_layers(&mut self) {
        self.project = with_all_layers(&self.project);
        self.kept = RefCell::default();
    }

    /// Holds on to a film as it is now, without what is being dragged. This copies nothing: the
    /// project is copied once when it is used for the next time, for as long as this is there.
    ///
    /// # Errors
    /// When there is no such film, its frames cannot be counted, or there is no such part of it.
    pub fn export(&self, id: FilmId, part: &Part) -> Result<Export, String> {
        let (film, frames) = frames_of(&self.project, id).map_err(|refusal| refusal.say)?;
        let parts = part.of(&frames)?;
        self.album.borrow_mut().hold(&self.project);
        let rate = film.fps;
        Ok(Export {
            rate,
            tape: tape_of(&self.project, id, &parts),
            parts,
            frames,
            project: with_all_layers(&self.project),
            quality: self.off.files,
            camera: None,
            not_shown: RefCell::default(),
            kept: RefCell::default(),
            needs: Rc::default(),
        })
    }

    /// All that is heard in a film as it is now, or in a part of it, without what is being dragged.
    /// With `solo` only the tracks that somebody listens to alone, if there are any.
    ///
    /// # Errors
    /// When there is no such film or part of it, or it has no frames.
    pub fn sound(
        &self,
        film: FilmId,
        part: &Part,
        (rate, depth): (u32, Depth),
        solo: bool,
    ) -> Result<SoundFile, String> {
        let (_, frames) = frames_of(&self.project, film).map_err(|refusal| refusal.say)?;
        let parts = part.of(&frames)?;
        SoundFile::made(&self.project, film, Some(&parts), (rate, depth), solo)
    }

    /// Asks for all pictures on the surfaces of the frame `n` of the file, and gives whether they are there.
    /// One that cannot be used is not waited for, and is among [`Export::not_shown`] from then on.
    ///
    /// They are as fine as a picture of this size needs them, and stay so until it is made. When
    /// the card has not enough room for that, this is among them too.
    pub fn is_ready(&mut self, export: &Export, n: i64, size: [u32; 2]) -> bool {
        let Some(frame) = export.at(n) else {
            return true;
        };
        let many = export.quality.pictures;
        // What is seen only for a part of the time comes at an end of it, nearly always.
        let ends = [0, many - 1].map(|part| export.part(&frame, [part, many]));
        let mut is = frame.is;
        self.ready(&mut is.at, is.scene.is_some());
        let who = export.who();
        let is_there = self.pictures_for(&who, &is.at.moment, size).is_some();
        // Both are asked for, also when the first one is not there yet.
        let mut ends_are = true;
        for at in ends.iter().flatten() {
            ends_are &= self.has_pictures(at.all_pictures());
        }
        let is_ready = is_there && self.has_pictures(is.at.all_pictures()) && ends_are;
        if is_ready {
            let album = self.album.borrow();
            let mut not_shown = export.not_shown.borrow_mut();
            // The file is made all the same: somebody may want to see how long everything is.
            if let (Some(why), Some((_, shot))) = (&is.nothing, export.project.shots.get(&is.shot))
            {
                not_shown.insert((format!("shot {}", shot.number), why.clone()));
            }
            not_shown.extend(album.missing(&export.project, &is.at));
            not_shown.extend(album.coarser(&export.project, &who));
        }
        is_ready
    }

    /// Draws at most so `many` more of the pictures that the frame `n` is the mean of, and says
    /// whether it has them all. In between everything else can go on. When something else was drawn
    /// away from the screen meanwhile, it begins again.
    pub fn draw_more(&mut self, export: &Export, n: i64, size: [u32; 2], many: u32) -> bool {
        let who = export.who();
        let is = |one: &Begun| one.n == n && one.size == size && one.who.is(&who);
        let begun = self.begun.take().filter(is);
        let begun = begun.or_else(|| {
            let frame = export.at(n)?;
            Some(self.begin_frame(&who, export.quality, (frame, n), size))
        });
        let Some(mut begun) = begun else {
            return true;
        };
        self.draw_on(&mut begun, &|_, frame, part| export.part(frame, part), many);
        let is_whole = begun.done == export.quality.pictures;
        self.begun = Some(begun);
        is_whole
    }

    /// How much of the frame that is drawn bit by bit is there, from 0 to 1.
    #[must_use]
    pub fn part_drawn(&self) -> f64 {
        let part = |one: &Begun| f64::from(one.done) / f64::from(one.stack.pictures.max(1));
        self.begun.as_ref().map_or(0.0, part)
    }

    /// The frame `n` of the file, as [`Engine::picture_of_film`] makes it. What was drawn of it by
    /// [`Engine::draw_more`] is not drawn again.
    pub fn picture_of_export(
        &mut self,
        export: &Export,
        n: i64,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Result<Option<(Picture, FilmMoment)>, GpuError>> + use<> {
        self.draw_more(export, n, [width, height], u32::MAX);
        let begun = self.begun.take();
        self.bring(begun)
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
            assert!(engine.picture_starts(key, &found.line()).is_some());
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
        let export = engine.export(film(), &Part::default()).unwrap();
        // Somebody leaves before the second one is read.
        assert!(!engine.is_ready(&export, 30, [320, 180]));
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
        assert!(!engine.is_ready(&export, 30, [320, 180]));
        let wanted = read(&mut engine, &files);
        assert!(
            wanted.contains(&hash(1)) && !wanted.contains(&hash(0)),
            "{wanted}"
        );
        assert!(engine.is_ready(&export, 30, [320, 180]));
        assert_eq!(engine.files_for_exports(), "[]\n");
        let away = draw(&mut engine, &export);

        // It is the same as when nobody leaves.
        let project = export.project.to_files();
        engine.open(&project).unwrap();
        let stayed = engine.export(film(), &Part::default()).unwrap();
        assert!(engine.is_ready(&stayed, 30, [320, 180]) && engine.bad_pictures().is_empty());
        assert!(draw(&mut engine, &stayed) == away);
        // Nothing stays longer than it is needed.
        drop((export, stayed));
        engine.open(&other).unwrap();
        engine.open(&project).unwrap();
        let again = engine.export(film(), &Part::default()).unwrap();
        assert!(!engine.is_ready(&again, 30, [320, 180]));
    }

    /// To see a layer alone is only for whoever works on it.
    #[test]
    fn it_has_all_layers_whichever_is_seen_alone() {
        let Some(mut engine) = engine() else {
            return;
        };
        let its = r#""placement":"pl_01kdvdna0ae00800000000000a""#;
        let new = "ly_00000000000000000000000001";
        let run = |engine: &mut Engine, name: &str, args: &str| {
            let said = format!(r#"{{"name":"{name}","by":"pe_me","args":{{{its},{args}}}}}"#);
            let said = engine.run(&said);
            assert!(said.contains("changed"), "{said}");
        };
        run(&mut engine, "layer.add", &format!(r#""layer":"{new}""#));
        let point =
            r#""point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002""#;
        let args = format!(r#""t":705600000,"p":[-2,2,1],"into":"{new}",{point}"#);
        run(&mut engine, "motion.setPointAt", &args);
        let draw = |engine: &mut Engine| {
            let export = engine.export(film(), &Part::default()).unwrap();
            let drawn = engine.picture_of_export(&export, 24, 64, 36);
            let film = pollster::block_on(drawn).unwrap().unwrap().0;
            let seen = engine.picture_of_film(&export.frames, 24, None, 64, 36);
            (film, pollster::block_on(seen).unwrap().unwrap().0)
        };
        let (film_before, seen_before) = draw(&mut engine);
        assert!(film_before == seen_before);
        let args = r#""layer":"ly_01kdvdna0fe00800000000000f","solo":true"#;
        run(&mut engine, "layer.set", args);
        let files = engine.project.to_files();
        let (film, seen) = draw(&mut engine);
        assert!(film == film_before && seen != seen_before);
        assert!(engine.project.to_files() == files);
    }

    #[test]
    fn it_names_the_pictures_that_are_not_in_it() {
        let Some(mut engine) = engine() else {
            return;
        };
        let export = engine.export(film(), &Part::default()).unwrap();
        assert!(engine.is_ready(&export, 30, [320, 180]) && export.not_shown().is_empty());
        let hash = |n: usize| n.to_string().repeat(64);
        let mut run = |name: &str, args: &str| {
            let said = format!(r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#);
            let said = engine.run(&said);
            assert!(said.contains("changed"), "{said}");
        };
        // The last one is on something that stands nowhere.
        let new = "en_01kdvdna09e008000000000009";
        let args =
            format!(r#"{{"id":"{new}","name":"Away","kind":"shape","body":{{"shape":"box"}}}}"#);
        run("entity.create", &args);
        let [ball, crate_] = ["4", "5"].map(|n| format!("en_01kdvdna0{n}e00800000000000{n}"));
        let all = [(ball, "gone.png"), (crate_, ""), (new.into(), "unseen.png")];
        for (n, (entity, name)) in (1..).zip(&all) {
            let map = format!(r#"{{"asset":"{}","name":"{name}"}}"#, hash(n));
            let args = format!(r#"{{"entity":"{entity}","maps":{{"base_color":{map}}}}}"#);
            run("entity.setMaterial", &args);
        }
        let export = engine.export(film(), &Part::default()).unwrap();
        assert!(!engine.is_ready(&export, 30, [320, 180]) && export.not_shown().is_empty());
        let key = |n| {
            let (asset, wanted) = (hash(n), "file-upright".into());
            kino_evaluate::Picture { asset, wanted }.key()
        };
        engine.picture_ends(key(1), Err("its file is missing".into()));
        assert!(!engine.is_ready(&export, 30, [320, 180]) && export.not_shown().is_empty());
        engine.picture_ends(key(2), Err("it is cut off".into()));
        for n in [30, 31] {
            assert!(engine.is_ready(&export, n, [320, 180]));
        }
        let all = [
            ("22222222", "it is cut off"),
            ("gone.png", "its file is missing"),
        ];
        let all = all.map(|(name, why)| (name.to_string(), why.to_string()));
        assert_eq!(export.not_shown(), all);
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
        let export = engine.export(film(), &Part::default()).unwrap();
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
        let after = engine.export(film(), &Part::default()).unwrap();
        assert!(draw(&mut engine, &after) != before);
        drop((export, after));
        assert_eq!(Arc::strong_count(&engine.project), 1);
        assert!(engine.files().contains("[2,1.4,2.2]"));
        assert!(
            engine
                .export(
                    FilmId::parse("fi_01kdvdna01e008000000000009").unwrap(),
                    &Part::default()
                )
                .is_err()
        );
    }
}
