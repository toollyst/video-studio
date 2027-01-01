//! What is different in one shot alone.
//!
//! Such a shot is calculated from a copy of its scene, and all that follows from that is kept
//! apart. So whatever is in it, no other shot of the same moment can change.

use std::rc::Rc;

use kino_document::{Override, Place, PlacementId, Places, Project, SceneId, Shot, ShotId};
use kino_math::Time;

use crate::kept::Kept;
use crate::look::color::finish_in;
use crate::look::exposed::exposed;
use crate::scene::{SceneMoment, Through};

/// The scene of a shot that has layers of its own.
pub(crate) struct InShot {
    shot: ShotId,
    scene: SceneId,
    /// The number of the project when it was made from that.
    number: u64,
    /// What was different.
    lines: Vec<Override>,
    is: Project,
    kept: Kept,
    /// Which of that is left out, and why.
    say: Vec<(PlacementId, String)>,
}

/// What it is about. Whoever reads of nothing hears of it, too.
fn on(line: &Override) -> PlacementId {
    let on = line.on.as_ref().and_then(|on| on.placement);
    on.unwrap_or_default()
}

impl InShot {
    fn new(project: &Project, shot: &Shot, scene: SceneId, places: Option<Rc<Places>>) -> Self {
        let mut new = Self {
            shot: shot.id,
            scene,
            number: project.number(),
            lines: Vec::new(),
            is: project.for_shot(scene),
            kept: Kept::in_places(places),
            say: Vec::new(),
        };
        new.differs(project, shot);
        new
    }

    /// What is different now, instead of what was.
    fn differs(&mut self, project: &Project, shot: &Shot) {
        let mut again: Vec<_> = self.lines.iter().map(on).collect();
        self.lines = shot.layers_of_its_own().cloned().collect();
        again.extend(self.lines.iter().map(on));
        for (n, id) in again.iter().enumerate() {
            if !again[..n].contains(id) {
                self.lay(project, *id);
            }
        }
    }

    /// Makes this one what it is in the project, with all layers on top that are about it.
    fn lay(&mut self, project: &Project, id: PlacementId) {
        self.is.take_from(project, self.scene, id);
        self.say.retain(|(of, _)| *of != id);
        for line in self.lines.iter().filter(|line| on(line) == id) {
            let layer = line.layer();
            let layer = layer.and_then(|layer| self.is.lay_on_top(self.scene, id, layer));
            if let Err(why) = layer {
                let why = format!("what is different in this shot is left out: {why}");
                self.say.push((id, why));
            }
        }
        kino_math::sort_by(&mut self.say, |(a, _), (b, _)| a.cmp(b));
    }

    fn has(&self, project: &Project, id: PlacementId) -> bool {
        let is = project.placements.get(&id);
        is.is_some_and(|(scene, _)| *scene == self.scene)
    }

    /// Makes it what it is in this project now. Whoever moves something changes a record all the
    /// time, and only that is taken from there again. `false` when all of it has to be.
    fn catch_up(&mut self, project: &Project, shot: &Shot) -> bool {
        let number = project.number();
        if number == self.number {
            return true;
        }
        let Some(since) = project.since(self.number) else {
            return false;
        };
        let mut last = None;
        for at in since {
            match at {
                // A layer can be about what is there no more, or is there now.
                Some(Place::Placement(_, id))
                    if self.has(project, id) != self.has(&self.is, id) =>
                {
                    return false;
                }
                Some(Place::Placement(scene, id) | Place::Motion(scene, id)) => {
                    // Whoever moves something says so again and again.
                    if scene == self.scene && last.replace(id) != Some(id) {
                        self.lay(project, id);
                    }
                }
                Some(Place::Shot(_, id)) if id != self.shot => {}
                Some(Place::Shot(..)) => self.differs(project, shot),
                Some(Place::Film(_) | Place::Row(..) | Place::Location(_) | Place::Data(_)) => {}
                None => self.is.set_broken(project.broken().clone()),
                Some(Place::Entity(id)) if self.is.take_entity(project, id) => {
                    self.differs(project, shot);
                }
                Some(_) => return false,
            }
        }
        self.number = number;
        true
    }
}

impl Kept {
    /// What counts in this shot: the project as it sees that, and what is kept of it. Without a
    /// shot, and when nothing is different there, it is the project itself.
    pub fn in_shot<'a>(
        &'a mut self,
        project: &'a Project,
        shot: Option<ShotId>,
    ) -> (&'a mut Self, &'a Project) {
        let (this, project) = self.all_in(project);
        match this.shot_of(project, shot) {
            true => match &mut this.shot {
                Some(own) => (&mut own.kept, &own.is),
                None => unreachable!("it was made just now"),
            },
            false => (this, project),
        }
    }

    /// Whether there is something of its own in this shot. That is there then.
    fn shot_of(&mut self, project: &Project, shot: Option<ShotId>) -> bool {
        let shot = shot.and_then(|id| Some(&project.shots.get(&id)?.1));
        let some = shot.filter(|shot| shot.layers_of_its_own().next().is_some());
        let Some((shot, scene)) = some.and_then(|shot| Some((shot, shot.scene?))) else {
            return false;
        };
        let is = self.shot.as_mut().is_some_and(|own| {
            (own.shot, own.scene) == (shot.id, scene) && own.catch_up(project, shot)
        });
        if !is {
            self.shot = Some(Box::new(InShot::new(
                project,
                shot,
                scene,
                self.places.clone(),
            )));
        }
        true
    }

    /// The same as [`Kept::evaluate_scene`], as this shot sees it.
    pub fn evaluate_in_shot(
        &mut self,
        project: &Project,
        shot: Option<ShotId>,
        (scene, time): (SceneId, Time),
        through: impl Into<Through>,
    ) -> SceneMoment {
        let later = |by: Time| Time::from_flicks(time.flicks().saturating_add(by.flicks()));
        let (this, project) = self.all_in(project);
        let through = this.meant(scene, through.into());
        this.evaluate_opened(project, (shot, scene), through, later)
    }

    /// The same with what moves while the shutter is open. `at` is the moment of the scene that
    /// is shown so much later.
    pub(crate) fn evaluate_opened(
        &mut self,
        project: &Project,
        (shot, scene): (Option<ShotId>, SceneId),
        through: Through,
        at: impl Fn(Time) -> Time,
    ) -> SceneMoment {
        let time = at(Time::default());
        let mut all = self.evaluate_as_seen(project, shot, (scene, time), through.clone());
        if all.camera.is_some() {
            // Only here is it known which film it is.
            let camera = all.moment.camera;
            all.moment.camera = exposed(project, shot, all.moment.ev, camera);
            self.open(project, (shot, scene, &through), &mut all, at);
        }
        all
    }

    pub(crate) fn evaluate_as_seen(
        &mut self,
        project: &Project,
        shot: Option<ShotId>,
        (scene, time): (SceneId, Time),
        through: Through,
    ) -> SceneMoment {
        if !self.shot_of(project, shot) {
            let mut all = self.evaluate_scene(project, scene, through, time);
            if shot.is_some() {
                all.moment.finish = finish_in(project, None, shot);
            }
            return all;
        }
        let Some(own) = &mut self.shot else {
            unreachable!("it was made just now");
        };
        own.kept.no_light = self.no_light;
        let mut all = own.kept.evaluate_scene(&own.is, scene, through, time);
        // Its copy has no film.
        all.moment.finish = finish_in(project, None, shot);
        let outer = |id| self.places.as_ref().map_or(id, |is| is.outer(id));
        let say = own.say.iter().map(|(id, why)| (outer(*id), why.clone()));
        all.left_out.extend(say);
        all
    }
}
