//! How things stand at the moments before and after, faintly over a picture on screen.

use std::sync::Arc;

use kino_document::{Ghosts, PlacementId, Project, SceneId, ShotId};
use kino_evaluate::SceneMoment;
use kino_frame::{MeshKey, Place, Thing};
use kino_math::{FrameRate, Time};
use kino_render::Ghost;

use super::Engine;
use super::paths::colored;

/// Which moments are seen with the one that is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Onion {
    /// So many before it, and as many after it.
    pub count: u32,
    /// So many frames are from one to the next.
    pub every: u32,
}

/// Nobody is inside of more things than that, unless they are inside of each other.
const DEEP: usize = 1000;

impl Onion {
    /// Each with its color, the nearest ones first, and how many frames before or after it is.
    fn all(self, look: &Ghosts) -> impl Iterator<Item = ([u8; 4], i64)> + use<> {
        let count = self.count;
        let [nearest, last] = [look.nearest, look.last];
        let ways = [(look.before, -1), (look.after, 1)];
        (0..count).flat_map(move |n| {
            let part = f64::from(n) / f64::from((count - 1).max(1));
            let covers = nearest + (last - nearest) * part;
            ways.map(|(color, way)| {
                let far = i64::from(n + 1) * i64::from(self.every);
                (colored(color, covers), way * far)
            })
        })
    }
}

impl Engine {
    /// From the next picture on screen on, what is marked is also seen as it stands at the moments
    /// before and after, or everything that moves when nothing is marked.
    pub fn show_onion(&mut self, onion: Option<Onion>) {
        let onion = onion.filter(|onion| onion.count > 0 && onion.every > 0);
        if std::mem::replace(&mut self.onion, onion) != onion {
            self.still = None;
        }
    }

    /// Those of a moment, with everything on the card that they need. What stands as it does at
    /// another one of them that is nearer is not there twice. A film that plays has none.
    pub(super) fn ghosts(
        &mut self,
        now: &SceneMoment,
        (scene, time): (SceneId, Time),
        shot: Option<ShotId>,
    ) -> Vec<Ghost> {
        let Some(onion) = self.onion.filter(|_| !self.play.playing()) else {
            return Vec::new();
        };
        let film = self.film;
        let marks = &self.marks.0;
        let project = Arc::make_mut(&mut self.project);
        let all: Vec<_> = self.drag.look(project, |project, _| {
            let Some(rate) = rate(project, film) else {
                return Vec::new();
            };
            let mut kept = self.kept.borrow_mut();
            let (kept, project) = kept.in_shot(project, shot);
            let is_marked = |thing: &Thing| {
                let id = now.numbers.get(thing.number as usize);
                marks.is_empty() || id.is_some_and(|id| is_in(project, *id, marks))
            };
            let things = now.moment.things.iter().filter(|thing| is_marked(thing));
            // They are in the order of their numbers.
            let mut seen: Vec<(u32, Vec<(MeshKey, Place)>)> = things
                .map(|thing| (thing.number, vec![(thing.mesh, thing.place)]))
                .collect();
            if seen.is_empty() {
                return Vec::new();
            }
            let all = onion
                .all(&project.usual.marks().ghosts)
                .map(|(color, frames)| {
                    let far = rate.start_of(frames.abs()).flicks() * frames.signum();
                    let time = Time::from_flicks(time.flicks().saturating_add(far));
                    let mut then =
                        kept.unlit(|kept| kept.evaluate_scene(project, scene, None, time));
                    let is_new = |thing: &Thing| {
                        let is = (thing.mesh, thing.place);
                        let at = seen.binary_search_by_key(&thing.number, |(number, _)| *number);
                        at.is_ok_and(|at| {
                            let all = &mut seen[at].1;
                            !all.contains(&is) && {
                                all.push(is);
                                true
                            }
                        })
                    };
                    let mut things = std::mem::take(&mut then.moment.things);
                    things.retain(is_new);
                    (then, Ghost { things, color })
                });
            all.collect()
        });
        let ghosts = all.into_iter().map(|(then, ghost)| {
            for (key, shape) in then.all_shapes() {
                self.meshes.need(&self.gpu, *key, || shape.drawn().mesh);
            }
            ghost
        });
        ghosts.collect()
    }
}

/// Whether it is one of these, which are in their order, or inside of one.
fn is_in(project: &Project, id: PlacementId, these: &[PlacementId]) -> bool {
    let up = |id: &PlacementId| {
        let (_, is) = project.placements.get(id)?;
        is.parent.as_ref().map(|parent| parent.placement)
    };
    let mut all = std::iter::successors(Some(id), up).take(DEEP);
    all.any(|id| these.binary_search(&id).is_ok())
}

/// How many frames in a second the film has that somebody chose, or else the first one.
pub(super) fn rate(project: &Project, film: Option<kino_document::FilmId>) -> Option<FrameRate> {
    let film = film.and_then(|film| project.films.get(&film));
    let film = film.or_else(|| project.films.get(&kino_evaluate::first_film(project)?))?;
    FrameRate::new(film.fps[0], film.fps[1])
}
