//! Where in a film something is that goes along with a shot, a moment of a scene or a marker.

use std::cell::RefCell;
use std::collections::BTreeMap;

use kino_document::{Anchor, FilmId, Home, Lost, MarkerId, Project, Row, RowId, SceneId, ShotId};
use kino_math::Time;

use crate::film::FilmFrames;
use crate::film::film_time::Shows;

/// Where something is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The moment of a scene, when it goes along with one.
    pub scene: Option<(SceneId, Time)>,
    /// The moments of the film at which that is seen, from the first one on: none, one, or
    /// several, when several shots show the same moment.
    pub film: Vec<Time>,
    /// The shot that it goes along with.
    pub shot: Option<ShotId>,
    /// Whether that with which it goes along is gone.
    pub lost: bool,
    /// Why there is no moment, for people.
    pub say: Option<String>,
}

/// Finds any number of moments in the same film.
pub struct Anchors<'a> {
    project: &'a Project,
    film: FilmId,
    frames: &'a FilmFrames,
    shows: RefCell<BTreeMap<SceneId, Shows<'a>>>,
}

impl<'a> Anchors<'a> {
    /// Nothing is looked for yet.
    #[must_use]
    pub fn of(project: &'a Project, film: FilmId, frames: &'a FilmFrames) -> Self {
        Self {
            project,
            film,
            frames,
            shows: RefCell::default(),
        }
    }

    /// The moments of the film at which one of a scene is seen.
    fn seen(&self, scene: SceneId, t: Time) -> Vec<Time> {
        let mut shows = self.shows.borrow_mut();
        let shows = shows
            .entry(scene)
            .or_insert_with(|| Shows::of(self.project, self.frames, scene));
        shows.at(t).iter().map(|shown| shown.from).collect()
    }

    /// Where something is that is attached like this. `own` is the film that it is written in.
    #[must_use]
    pub fn at(&self, anchor: &Anchor, own: FilmId) -> Found {
        let not = |say: String| Found {
            say: Some(say),
            ..Found::default()
        };
        let gone = |say: String| Found {
            lost: true,
            ..not(say)
        };
        let root = match self.project.root(anchor) {
            Ok(root) => root,
            Err(Lost(why)) => return gone(why),
        };
        let home = root.home.unwrap_or(Home::Film(own));
        let of = root.of.as_deref();
        match root.to.as_str() {
            "film" if home == Home::Film(self.film) => Found {
                film: vec![root.offset],
                ..Found::default()
            },
            "film" => not("it goes along with another film".into()),
            to @ ("shot" | "map") => {
                let shot = of.and_then(ShotId::parse);
                let is = shot.and_then(|shot| Some((shot, self.project.shots.get(&shot)?)));
                let Some((shot, (_, is))) = is else {
                    return gone("the shot that it was attached to is not there any more".into());
                };
                let mut found = Found {
                    shot: Some(shot),
                    ..Found::default()
                };
                let skip = if to == "map" { is.skip.flicks() } else { 0 };
                let later = root.offset.flicks().saturating_sub(skip);
                let Some(here) = self.frames.shots.iter().find(|one| one.shot == shot) else {
                    found.say = Some("its shot is not in the film now".into());
                    return found;
                };
                let first = self.frames.rate.start_of(here.first).flicks();
                let end = self.frames.rate.start_of(here.first + here.frames).flicks();
                let at = first.saturating_add(later);
                if (first..end).contains(&at) {
                    found.film.push(Time::from_flicks(at));
                } else {
                    found.say = Some("it is in a part of its shot that is cut off".into());
                }
                found
            }
            "scene" => {
                let scene = of.and_then(SceneId::parse);
                let there = scene.filter(|id| self.project.scenes.contains_key(id));
                let Some(scene) = there else {
                    return gone("the scene that it was attached to is not there any more".into());
                };
                let film = self.seen(scene, root.offset);
                let say = film
                    .is_empty()
                    .then(|| "no shot shows this moment of its scene".into());
                let scene = Some((scene, root.offset));
                Found {
                    scene,
                    film,
                    say,
                    ..Found::default()
                }
            }
            to => not(format!("it cannot be attached to \"{to}\" yet")),
        }
    }

    /// The same for a marker.
    #[must_use]
    pub fn marker(&self, id: MarkerId) -> Option<Found> {
        match self.project.rows.get(&RowId::Marker(id))? {
            (Home::Film(own), Row::Marker(marker)) => Some(self.at(&marker.anchor, *own)),
            _ => None,
        }
    }
}
