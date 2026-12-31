//! What is chosen, as far as the engine has to know it: it draws a line around that, only on
//! screen, and finds out what somebody means who draws a box.

use std::sync::Arc;

use kino_commands::Refusal;
use kino_commands::others::InBox;
use kino_document::{Field, LayerId, PlacementId, Project, SceneId, ShotId};
use kino_evaluate::{Through, scene_time};
use kino_gpu::GpuError;
use kino_math::Time;
use kino_render::{MarkLook, Marked};

use super::onion::rate;
use super::paths::Paths;
use super::room::Who;
use super::{Drawn, Engine, fitting};
use crate::answer::{line, refused};
use crate::ask::read;
use crate::outline::object;
use crate::pick::{Part, Seen, Which};

/// A picture of what is seen where has no more points than that on its longer side.
const LONGEST: u32 = 2048;

/// So many places of ways are looked for in one go, and while a film plays: more would hold up what
/// somebody does.
const MANY: usize = 4000;
const FEW: usize = 1000;

/// What was asked for: the picture and the part of it, whether what is covered counts, and
/// whether what is pinned does.
struct Asked {
    seen: Seen,
    part: Part,
    size: [u32; 2],
    covered: bool,
    pinned: bool,
}

impl Engine {
    /// These are marked on screen from the next picture on, wherever they stand, and their paths
    /// with them: those in this layer, or else as for `motion.path`.
    pub fn mark(&mut self, mut marks: Vec<PlacementId>, layer: Option<LayerId>) {
        kino_math::sort_by(&mut marks, Ord::cmp);
        if (&marks, layer) != (&self.marks.0, self.marks.1) {
            (self.marks, self.still) = ((marks, layer), None);
        }
    }

    /// Whether the ways of all that moves are seen in every picture on screen from the next one
    /// on. Those over a plan are always.
    pub fn show_paths(&mut self, all: bool) {
        if std::mem::replace(&mut self.all_paths, all) != all {
            self.still = None;
        }
    }

    /// What is marked at a moment of a scene, among the things that have these numbers, and the
    /// ways there. That of a camera is among them, which is nowhere to be seen itself. The trails
    /// are only looked for when somebody sees them.
    pub(super) fn marked(
        &mut self,
        numbers: &[PlacementId],
        scene: Option<(SceneId, Time)>,
        shot: Option<ShotId>,
        all: bool,
    ) -> (Vec<u32>, Paths) {
        let (marks, layer) = &self.marks;
        let (Some((scene, time)), true) = (scene, all || !marks.is_empty()) else {
            return Default::default();
        };
        let most = if self.play.playing() { FEW } else { MANY };
        let film = self.film;
        let number = |id| numbers.binary_search(id).ok().map(|at| at as u32);
        let numbers = marks.iter().filter_map(number).collect();
        let project = Arc::make_mut(&mut self.project);
        let paths = self.drag.look(project, |project, _| {
            let mut kept = self.kept.borrow_mut();
            let mut way = |id| kept.trace_in_shot(project, shot, (id, *layer), time);
            let is_here = |id: &&PlacementId| {
                let there = project.placements.get(id);
                there.is_some_and(|(is, _)| *is == scene)
            };
            let ways = marks.iter().filter(is_here).filter_map(|id| way(*id));
            let ways = ways.filter(|trace| trace.line.len() > 1);
            let chosen = ways.map(|trace| trace.line.clone()).collect();
            let shot = shot.and_then(|id| Some(&project.shots.get(&id)?.1));
            let seen = shot.map(|shot| [Time::default(), shot.length].map(|t| scene_time(shot, t)));
            let rate = rate(project, film);
            let (kept, project) = kept.in_shot(project, shot.map(|shot| shot.id));
            let trails = rate.map(|rate| {
                let zero = seen.map_or(Time::default(), |[from, _]| from);
                let wants = |id| all || marks.binary_search(&id).is_ok();
                let of = (scene, rate, zero);
                kept.trails(project, of, &wants, most).clone()
            });
            Paths {
                usual: project.usual.clone(),
                chosen,
                trails: trails.unwrap_or_default(),
                marks: marks.clone(),
                shot: seen,
            }
        });
        (numbers, paths)
    }

    /// How lines around things and what is behind others look.
    pub(super) fn marks_look(&self) -> MarkLook {
        let marks = self.project.usual.marks();
        MarkLook {
            color: marks.around.color.map(|x| x as f32),
            wide: marks.around.wide as f32,
            behind: marks.around.behind as f32,
            edge: marks.ghosts.edge as f32,
        }
    }

    /// The picture of a scene as it is on screen, with a line around what is marked, in ordinary
    /// memory.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub fn picture_on_screen(
        &mut self,
        scene: SceneId,
        through: Through,
        time: Time,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Drawn> + use<> {
        let all = self.moment(scene, through, time);
        let (numbers, paths) = self.marked(&all.numbers, Some((scene, time)), None, self.all_paths);
        let marked = Marked {
            numbers,
            strokes: paths.over(&all.moment.camera, [width, height], self.all_paths),
            ghosts: self.ghosts(&all, (scene, time), None),
            look: self.marks_look(),
        };
        let who = (&Who::Away, self.off.files.how);
        self.picture_with(who, &all.moment, marked, [width, height])
    }

    /// Answers `view.inBox`, for which a picture has to be drawn that nobody sees: the question
    /// and the answer are as those of [`Engine::ask`].
    pub fn in_box(
        &mut self,
        question: &str,
    ) -> impl Future<Output = Result<String, GpuError>> + use<> {
        let kept = &self.kept;
        let asked = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let kept = &mut kept.borrow_mut();
                let mut asked = asked(question, |which| which.at(project, kept))?;
                let [width, height] = asked.size.map(f64::from);
                let (at, part) = (&mut asked.seen.at, &asked.part);
                let mut all = part.points(at, width / height);
                if asked.covered {
                    all.extend(part.covered(kept, at, width / height));
                }
                Ok((asked, all, pinned(project)))
            });
        let coming = asked.map(|(mut asked, all, pinned)| {
            let numbers = (!asked.covered).then(|| {
                self.ready(&mut asked.seen.at, asked.seen.scene.is_some());
                let away = self.away.take().unwrap_or_else(|| self.drawing());
                let scene = &mut self.away.insert(away).scene;
                scene.numbers(
                    &self.gpu,
                    asked.size,
                    &asked.seen.at.moment,
                    &self.meshes,
                    &self.album.borrow().on_card,
                )
            });
            (asked, all, pinned, numbers)
        });
        async move {
            let (asked, mut all, pinned, numbers) = match coming {
                Ok(coming) => coming,
                Err(refusal) => return Ok(line(&refused(refusal))),
            };
            if let Some(numbers) = numbers {
                let picture = numbers.await?;
                let there = &asked.seen.at.numbers;
                let mut seen = vec![false; there.len() + 1];
                let [width, height] = [picture.width, picture.height].map(f64::from);
                let rows = picture
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .chunks(picture.width as usize);
                for (row, y) in rows.zip(0..) {
                    for (number, x) in row.iter().zip(0..) {
                        let middle = [(f64::from(x) + 0.5) / width, (f64::from(y) + 0.5) / height];
                        let number = u32::from_le_bytes(*number) as usize;
                        if number > 0 && !seen[number] && asked.part.has(middle) {
                            seen[number] = true;
                            all.push(there[number - 1]);
                        }
                    }
                }
            }
            kino_math::sort_by(&mut all, Ord::cmp);
            all.dedup();
            all.retain(|id| asked.pinned || pinned.binary_search(id).is_err());
            Ok(line(&object([("placements", all.write())])))
        }
    }
}

fn asked(
    question: &str,
    at: impl FnOnce(Which) -> Result<Seen, Refusal>,
) -> Result<Asked, Refusal> {
    let (_, args) = read(question)?;
    let args = InBox::read(args)?;
    let which = Which {
        film: (args.film, args.n),
        scene: (args.scene, args.t),
        shot: args.shot,
        through: Which::through(args.camera, args.view),
    };
    let size = fitting(args.size, LONGEST);
    Ok(Asked {
        seen: at(which)?,
        part: Part::new(args.r#box),
        size: size.ok_or_else(|| Refusal::bad("\"size\" is not more than 0"))?,
        covered: args.covered.unwrap_or(false),
        pinned: args.pinned.unwrap_or(true),
    })
}

/// Everything that is pinned, in its order.
fn pinned(project: &Project) -> Vec<PlacementId> {
    let all = project.placements.iter();
    let pinned = all.filter(|(_, (_, placement))| placement.pinned);
    pinned.map(|(id, _)| *id).collect()
}
