//! Which picture of which shot a frame of a film is.
//!
//! A shot counts its pictures from its own beginning. So whatever happens to the shots before
//! it, its pictures stay the same.

pub(crate) mod anchors;
pub(crate) mod film_time;
pub(crate) mod in_shot;
pub(crate) mod longer;
pub(crate) mod open_for;
pub(crate) mod parts;
pub(crate) mod sounds;
pub(crate) mod time_map;

use kino_document::{FilmId, Place, PlacementId, Project, SceneId, Shot, ShotId};
use kino_frame::{Behind, Moment};
use kino_math::{FrameRate, Time};

use crate::film::time_map::scene_time;
use crate::kept::Kept;
use crate::look::color::{finish_in, grey, shown};
use crate::scene::SceneMoment;

/// How the frames of a film are spread over its shots.
#[derive(Clone, Debug, PartialEq)]
pub struct FilmFrames {
    /// How many frames there are in a second.
    pub rate: FrameRate,
    /// How long all shots are together.
    pub length: Time,
    /// How many frames all shots have together.
    pub frames: i64,
    /// The shots, one after another. Those that are off are not among them.
    pub shots: Vec<ShotFrames>,
}

/// The frames of one shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotFrames {
    /// Which shot.
    pub shot: ShotId,
    /// Where in the film it begins.
    pub start: Time,
    /// The number of its first frame in the film. The film begins with 0.
    pub first: i64,
    /// How many it has. A shot that is shorter than a frame can have none.
    pub frames: i64,
}

impl FilmFrames {
    /// Every shot begins at the frame that is nearest to where it begins in time.
    ///
    /// # Errors
    /// When there is no such film or it has no frame rate.
    pub fn of(project: &Project, film: FilmId) -> Result<Self, String> {
        let all = project.films.get(&film);
        let [frames, seconds] = all.ok_or_else(|| format!("there is no film {film}"))?.fps;
        let rate = FrameRate::new(frames, seconds);
        let rate = rate.ok_or("a film cannot have 0 frames per second")?;

        let shots = project.shots.iter();
        let shots = shots.filter(|(_, (belongs_to, shot))| *belongs_to == film && !shot.off);
        let mut row: Vec<(&ShotId, &Shot)> = shots.map(|(id, (_, shot))| (id, shot)).collect();
        // They come by id, and equal ones stay that way.
        kino_math::sort_by(&mut row, |a, b| a.1.order.cmp(&b.1.order));
        let mut start = 0_i64;
        let shots = row.into_iter().map(|(id, shot)| {
            let begins = Time::from_flicks(start);
            start = start.saturating_add(shot.length.flicks().max(0));
            let first = rate.nearest_frame(begins);
            ShotFrames {
                shot: *id,
                start: begins,
                first,
                frames: rate.nearest_frame(Time::from_flicks(start)) - first,
            }
        });
        let shots = shots.collect();
        let length = Time::from_flicks(start);
        Ok(Self {
            rate,
            length,
            frames: rate.nearest_frame(length),
            shots,
        })
    }

    /// The shot that frame `n` belongs to, and which of its pictures that is. `None` outside of
    /// the film.
    #[must_use]
    pub fn at(&self, n: i64) -> Option<(&ShotFrames, i64)> {
        if !(0..self.frames).contains(&n) {
            return None;
        }
        // Of shots that begin with the same frame only the last one has any.
        let after = self.shots.partition_point(|shot| shot.first <= n);
        let shot = self.shots.get(after.checked_sub(1)?)?;
        Some((shot, n - shot.first))
    }

    /// The shots that are too short to have a frame.
    pub fn unseen(&self) -> impl Iterator<Item = ShotId> {
        let none = self.shots.iter().filter(|shot| shot.frames == 0);
        none.map(|shot| shot.shot)
    }

    /// Every frame of the film, one after another: its number, its shot, and which picture of
    /// that shot it is.
    pub fn each(&self) -> impl Iterator<Item = (i64, ShotId, i64)> {
        let shots = self.shots.iter();
        shots.flat_map(|shot| (0..shot.frames).map(|k| (shot.first + k, shot.shot, k)))
    }
}

/// The moment of picture `k`, counted from where its shot begins. `shutter` is how far the
/// shutter has come: 0 where the frame begins, 1 where the next one does.
#[must_use]
pub fn time_in_shot(rate: FrameRate, k: i64, shutter: f64) -> Time {
    let start = rate.start_of(k).flicks();
    Time::from_flicks(start.saturating_add(rate.share(shutter).flicks()))
}

/// The pictures of a shot that come nearest to these moments of its scene, from the first one on.
/// One moment can be seen several times, for example when the scene runs back. Where the scene
/// stands still, it is the first picture of that. `count` is how many pictures the shot has.
#[must_use]
pub fn pictures_at(shot: &Shot, rate: FrameRate, count: i64, moments: &[Time]) -> Vec<i64> {
    let mut moments: Vec<i64> = moments.iter().map(|t| t.flicks()).collect();
    moments.sort_unstable();
    let at = |k| scene_time(shot, time_in_shot(rate, k, 0.0)).flicks();
    let mut all = Vec::new();
    let mut from = at(0);
    for k in 0..count {
        let to = at(k + 1);
        // One where it begins was at the end of the picture before.
        let (low, high) = (from.min(to), from.max(to));
        let first = moments.partition_point(|t| *t < low);
        for t in moments[first..].iter().take_while(|t| **t <= high) {
            if *t != from || k == 0 {
                let is_nearer = t.abs_diff(to) < t.abs_diff(from);
                all.push((k + i64::from(is_nearer)).min(count - 1));
            }
        }
        from = to;
    }
    all.sort_unstable();
    all.dedup();
    all
}

/// What a frame of a film shows.
#[derive(Clone, Debug, PartialEq)]
pub struct FilmMoment {
    /// The shot it belongs to.
    pub shot: ShotId,
    /// Which picture of the shot it is.
    pub k: i64,
    /// The moment of the scene.
    pub t: Time,
    /// Whether the scene stands still here: the frame before or after it is the same moment.
    pub still: bool,
    /// Why there is only grey, when that is so.
    pub nothing: Option<String>,
    /// The scene that is seen. `None` when there is only a colour.
    pub scene: Option<SceneId>,
    /// What is to be drawn.
    pub at: SceneMoment,
}

/// The frame `n` of a film. `None` outside of the film, or when `frames` is no longer how the
/// film is. For `shutter` see [`time_in_shot`]: it never reaches into another shot.
#[must_use]
pub fn evaluate_film(
    project: &Project,
    frames: &FilmFrames,
    n: i64,
    shutter: f64,
) -> Option<FilmMoment> {
    Kept::default().evaluate_film(project, frames, n, shutter)
}

/// Picture `k` of a shot, wherever in the film it stands, and also when it is off. `None`
/// without such a shot.
#[must_use]
pub fn evaluate_shot(
    project: &Project,
    id: ShotId,
    rate: FrameRate,
    k: i64,
    shutter: f64,
) -> Option<FilmMoment> {
    Kept::default().evaluate_shot(project, id, rate, k, shutter)
}

impl Kept {
    /// See [`evaluate_film`].
    #[must_use]
    pub fn evaluate_film(
        &mut self,
        project: &Project,
        frames: &FilmFrames,
        n: i64,
        shutter: f64,
    ) -> Option<FilmMoment> {
        let (ShotFrames { shot, .. }, k) = frames.at(n)?;
        self.evaluate_shot(project, *shot, frames.rate, k, shutter)
    }

    /// The same frame as another camera of its scene sees it, with all that is only in this shot.
    /// Without one, or when it is no camera of that scene, the shot has its own.
    #[must_use]
    pub fn evaluate_film_by(
        &mut self,
        project: &Project,
        frames: &FilmFrames,
        n: i64,
        shutter: f64,
        camera: Option<PlacementId>,
    ) -> Option<FilmMoment> {
        let (this, project) = self.all_in(project);
        let mut is = this.evaluate_film(project, frames, n, shutter)?;
        let (_, shot) = project.shots.get(&is.shot)?;
        let places = this.places.clone();
        let meant = |scene, id| places.as_ref().map_or(id, |is| is.meant(scene, id));
        if let (Some(camera), Some(scene)) = (camera, scene_of(project, shot))
            && let camera = meant(scene, camera)
            && is_camera_in(project, scene, camera).is_ok()
        {
            let finish = is.at.moment.finish;
            let at = later(shot, time_in_shot(frames.rate, is.k, shutter));
            is.at = this.evaluate_opened(project, (Some(is.shot), scene), Some(camera).into(), at);
            is.at.moment.finish = finish;
            (is.scene, is.nothing) = (Some(scene), None);
        }
        Some(is)
    }

    /// See [`evaluate_shot`].
    #[must_use]
    pub fn evaluate_shot(
        &mut self,
        project: &Project,
        id: ShotId,
        rate: FrameRate,
        k: i64,
        shutter: f64,
    ) -> Option<FilmMoment> {
        let (this, project) = self.all_in(project);
        let (film, shot) = project.shots.get(&id)?;
        let at = |k| scene_time(shot, time_in_shot(rate, k, shutter));
        let t = at(k);
        let still = [k.saturating_sub(1), k.saturating_add(1)]
            .map(at)
            .contains(&t);
        let (nothing, scene, mut at) =
            match shows(this, project, *film, shot, time_in_shot(rate, k, shutter)) {
                Ok((scene, at)) => (None, scene, at),
                Err(why) => (Some(why), None, only(grey())),
            };
        at.moment.finish = finish_in(project, Some(*film), Some(id));
        Some(FilmMoment {
            shot: id,
            k,
            t,
            still,
            nothing,
            scene,
            at,
        })
    }
}

/// The scene of a shot that shows one, when it is there.
#[must_use]
pub fn scene_of(project: &Project, shot: &Shot) -> Option<SceneId> {
    let scene = shot.scene.filter(|_| shot.kind == "live");
    scene.filter(|scene| project.scenes.contains_key(scene))
}

/// The moment of its scene that a shot shows so much later than `in_shot`.
fn later(shot: &Shot, in_shot: Time) -> impl Fn(Time) -> Time {
    move |by| {
        scene_time(
            shot,
            Time::from_flicks(in_shot.flicks().saturating_add(by.flicks())),
        )
    }
}

/// What a shot shows so long after its beginning, or why it cannot be shown.
fn shows(
    kept: &mut Kept,
    project: &Project,
    film: FilmId,
    shot: &Shot,
    in_shot: Time,
) -> Result<(Option<SceneId>, SceneMoment), String> {
    if let Some(broken) = project.stops(Place::Shot(film, shot.id)) {
        return Err(broken.say.clone());
    }
    match shot.kind.as_str() {
        "live" => {}
        "blank" => return Ok((None, only(shown(shot.content.color.as_ref())?))),
        kind => return Err(format!("shots of the kind \"{kind}\" cannot be shown yet")),
    }
    let camera = shot.camera.ok_or("this shot has no camera")?;
    if shot.scene.is_none() {
        return Err("this shot has no scene".into());
    }
    let scene = scene_of(project, shot).ok_or("the scene of this shot is not there")?;
    is_camera_in(project, scene, camera)?;
    let of = (Some(shot.id), scene);
    let at = kept.evaluate_opened(project, of, Some(camera).into(), later(shot, in_shot));
    Ok((Some(scene), at))
}

/// Whether this is a camera of the scene, or why it is none.
fn is_camera_in(project: &Project, scene: SceneId, camera: PlacementId) -> Result<(), &str> {
    let placement = project.placements.get(&camera);
    let (stands_in, placement) = placement.ok_or("the camera of this shot is not there")?;
    if *stands_in != scene {
        return Err("the camera of this shot is in another scene");
    }
    let entity = project.entities.get(&placement.entity);
    if !entity.is_some_and(|entity| entity.camera().is_some()) {
        return Err("the camera of this shot is not a camera");
    }
    Ok(())
}

/// One colour and nothing else.
fn only(color: [f32; 3]) -> SceneMoment {
    let moment = Moment {
        background: Behind::Screen(color),
        ..Moment::default()
    };
    SceneMoment {
        moment,
        ..SceneMoment::default()
    }
}

#[cfg(test)]
mod tests {
    use kino_commands::run_file;
    use kino_document::{Files, Film, Json, Order, Speed};
    use kino_math::{FLICKS_PER_SECOND, pow};

    use super::*;
    use crate::evaluate_scene;
    use crate::film::time_map::tests::any_shot;
    use crate::tests::{Dice, TWO_SHOTS};

    const RATES: [[u32; 2]; 3] = [[24, 1], [30000, 1001], [60, 1]];

    fn rate([frames, seconds]: [u32; 2]) -> FrameRate {
        FrameRate::new(frames, seconds).unwrap()
    }

    /// The only film of a project, with these shots in this order.
    fn film(fps: [u32; 2], shots: impl IntoIterator<Item = Shot>) -> Project {
        let mut project = Project::default();
        let film = Film {
            fps,
            ..Film::default()
        };
        project.films.insert(film.id, film);
        let mut order = None;
        for (number, mut shot) in shots.into_iter().enumerate() {
            // The ids run the other way, so that only the order counts.
            shot.id = ShotId::new(1_000_000 - number as u64, [0; 10]);
            shot.kind = "live".into();
            order = Order::between(order.as_ref(), None);
            shot.order = order.clone().unwrap();
            project.shots.insert(shot.id, (FilmId::default(), shot));
        }
        project
    }

    fn frames(project: &Project) -> FilmFrames {
        FilmFrames::of(project, FilmId::default()).unwrap()
    }

    /// 1842 shots of 1 to 110 frames at 24 frames per second.
    fn long_film() -> Project {
        let mut dice = Dice(1);
        let shots = (0..1842).map(|_| {
            let length = rate([24, 1]).start_of(1 + dice.below(110) as i64);
            any_shot(&mut dice, length.flicks())
        });
        film([24, 1], shots.collect::<Vec<_>>())
    }

    /// For every shot, how many frames it has and one number made of all its pictures.
    fn pictures(project: &Project) -> Vec<(i64, u64)> {
        let frames = frames(project);
        let mut all = vec![(0, 0xcbf2_9ce4_8422_2325); frames.shots.len()];
        let mut shot = 0;
        for (n, id, k) in frames.each() {
            let is = evaluate_film(project, &frames, n, 0.0).unwrap();
            assert_eq!((is.shot, is.k), (id, k));
            while frames.shots[shot].shot != id {
                shot += 1;
            }
            let (count, sum) = &mut all[shot];
            *count += 1;
            for byte in [k, is.t.flicks()].into_iter().flat_map(i64::to_le_bytes) {
                *sum = (*sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        all
    }

    #[test]
    fn every_moment_of_a_scene_is_found_in_the_shot_that_shows_it() {
        let mut dice = Dice(8);
        for round in 0..2000 {
            let rate = rate(RATES[round % 3]);
            let count = 1 + dice.below(60) as i64;
            let shot = any_shot(&mut dice, rate.start_of(count).flicks());
            let at = |k| scene_time(&shot, time_in_shot(rate, k, 0.0)).flicks();
            let row: Vec<i64> = (0..count).map(at).collect();
            // What a picture shows is found there, where it is seen first.
            let k = dice.below(count as u64) as usize;
            let all = pictures_at(&shot, rate, count, &[Time::from_flicks(row[k])]);
            let seen = |k: usize| row[k] == row[all[0] as usize];
            assert!(seen(k) || all.len() > 1, "{round}: {k} {all:?}");
            let first = |k: usize| row[k - 1] != row[k];
            for n in (0..row.len()).filter(|n| row[*n] == row[k]) {
                let is_there = all.contains(&(n as i64));
                assert_eq!(is_there, n == 0 || first(n), "{round}: {n} {all:?}");
            }
            // Between two pictures it is the nearer one, and what it never comes to is nowhere.
            if k + 1 < row.len() && row[k].abs_diff(row[k + 1]) > 10 {
                let near = row[k] + (row[k + 1] - row[k]) / 4;
                let all = pictures_at(&shot, rate, count, &[Time::from_flicks(near)]);
                assert!(all.contains(&(k as i64)), "{round}: {k} {all:?}");
            }
            let far = Time::from_flicks(i64::MAX / 2);
            assert!(pictures_at(&shot, rate, count, &[far]).is_empty());
        }
    }

    #[test]
    fn a_change_to_one_shot_leaves_the_pictures_of_all_others() {
        let mut project = long_film();
        for fps in [[24, 1], [30, 1]] {
            project.films.values_mut().next().unwrap().fps = fps;
            let before = pictures(&project);
            let fifth = frames(&project).shots[4].shot;
            let shot = &mut project.shots.get_mut(&fifth).unwrap().1;
            let longer = shot.length.flicks() + rate(fps).start_of(7).flicks();
            shot.length = Time::from_flicks(longer);
            shot.time[0].rate = Speed(1, 2 + fps[0]);
            let after = pictures(&project);
            let other = before.iter().zip(&after).enumerate();
            let other: Vec<_> = other.filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
            assert_eq!((before.len(), other), (1842, vec![4]));
            assert_eq!(after[4].0, before[4].0 + 7);
        }
    }

    #[test]
    fn the_frames_of_the_shots_are_those_of_the_film() {
        let mut project = long_film();
        for fps in RATES {
            project.films.values_mut().next().unwrap().fps = fps;
            let all = frames(&project);
            let sum: i64 = all.shots.iter().map(|shot| shot.frames).sum();
            assert_eq!(sum, all.frames);
            assert_eq!(rate(fps).nearest_frame(all.length), all.frames);
            assert!(all.each().map(|(n, ..)| n).eq(0..all.frames));
            assert_eq!((all.at(-1), all.at(all.frames)), (None, None));
            // Never more than one away from its length, counted in fractions.
            let one = i128::from(FLICKS_PER_SECOND) * i128::from(fps[1]);
            for shot in &all.shots {
                let length = project.shots[&shot.shot].1.length.flicks();
                let exact = i128::from(length) * i128::from(fps[0]);
                assert!((i128::from(shot.frames) * one - exact).abs() <= one);
            }
        }
    }

    #[test]
    fn the_first_frame_of_a_shot_is_its_own_at_another_rate_too() {
        let five = Time::from_flicks(5 * FLICKS_PER_SECOND);
        for length in 1..=110 {
            let shot = |length: Time, t: Time| {
                let mut shot = Shot {
                    length,
                    ..Shot::default()
                };
                shot.time[0].t = Some(t);
                shot
            };
            let first = shot(rate([24, 1]).start_of(length), Time::default());
            let second = shot(rate([30, 1]).start_of(30), five);
            let project = film([30, 1], [first, second]);
            let all = frames(&project);
            let at = |n: i64| evaluate_film(&project, &all, n, 0.0).unwrap();
            let [one, two] = all.shots[..] else { panic!() };
            let begins = at(two.first);
            assert_eq!((begins.shot, begins.k, begins.t), (two.shot, 0, five));
            let before = at(two.first - 1);
            assert_eq!((before.shot, before.k), (one.shot, one.frames - 1));
        }
    }

    #[test]
    fn a_shot_can_be_too_short_to_be_seen() {
        let lengths = [10, 1, 1, 1, 10, 0, -5, 10].map(|frames| Shot {
            length: rate([60, 1]).start_of(frames),
            ..Shot::default()
        });
        let all = frames(&film([24, 1], lengths));
        let counts: Vec<_> = all.shots.iter().map(|shot| shot.frames).collect();
        assert_eq!(counts, [4, 0, 1, 0, 4, 0, 0, 4]);
        assert_eq!((all.frames, all.each().count()), (13, 13));
        let unseen: Vec<_> = all.unseen().collect();
        assert_eq!(unseen, [1, 3, 5, 6].map(|i| all.shots[i].shot));
        for n in 0..all.frames {
            assert!(!unseen.contains(&all.at(n).unwrap().0.shot));
        }

        let none = frames(&film([24, 1], []));
        assert_eq!((none.frames, none.at(0)), (0, None));
        let zero = FilmFrames::of(&film([24, 0], []), FilmId::default());
        assert_eq!(zero.unwrap_err(), "a film cannot have 0 frames per second");
        assert!(FilmFrames::of(&Project::default(), FilmId::default()).is_err());
    }

    #[test]
    fn a_shot_that_is_off_is_not_in_the_film() {
        let second = |frames: i64| Shot {
            length: rate([24, 1]).start_of(frames),
            ..Shot::default()
        };
        let mut project = film([24, 1], [5, 7, 9].map(second));
        let before = frames(&project);
        let ids: Vec<ShotId> = before.shots.iter().map(|shot| shot.shot).collect();
        let mut switch = |id: &ShotId, off: bool| {
            project.shots.get_mut(id).unwrap().1.off = off;
            frames(&project)
        };
        let without = switch(&ids[1], true);
        assert_eq!((without.frames, without.length), (14, second(14).length));
        let others = before.each().filter(|(_, id, _)| *id != ids[1]);
        let others = others.map(|(_, id, k)| (id, k));
        assert!(without.each().map(|(_, id, k)| (id, k)).eq(others));
        assert_eq!(switch(&ids[1], false), before);
        let none = ids.iter().map(|id| switch(id, true)).last().unwrap();
        assert_eq!((none.frames, none.shots.len(), none.at(0)), (0, 0, None));
        let still = evaluate_shot(&project, ids[2], none.rate, 4, 0.0).unwrap();
        assert_eq!((still.shot, still.k), (ids[2], 4));
    }

    #[test]
    fn a_shot_shows_its_scene_or_a_color() {
        let files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        let mut project = Project::open(&files).unwrap().0;
        let film = *project.films.keys().next().unwrap();
        let scene = *project.scenes.keys().next().unwrap();
        let camera = project.shots.values().next().unwrap().1.camera.unwrap();
        let ball = *project.placements.keys().nth(2).unwrap();
        // The same camera once more, in a second scene.
        let other_scene = SceneId::new(1, [1; 10]);
        let other_camera = kino_document::PlacementId::new(1, [1; 10]);
        let copy = project.scenes[&scene].clone();
        project.scenes.insert(other_scene, copy);
        let copy = project.placements[&camera].1.clone();
        project.placements.insert(other_camera, (other_scene, copy));

        let look = |change: &dyn Fn(&mut Shot)| {
            let mut project = project.clone();
            let shot = &mut project.shots.values_mut().next().unwrap().1;
            change(shot);
            let frames = FilmFrames::of(&project, film).unwrap();
            evaluate_film(&project, &frames, 30, 0.0).unwrap()
        };
        let live = look(&|_| ());
        let t = Time::from_flicks(30 * FLICKS_PER_SECOND / 24);
        assert_eq!((live.t, live.scene, &live.nothing), (t, Some(scene), &None));
        assert_eq!(live.at, evaluate_scene(&project, scene, Some(camera), t));

        let blank = |content: &'static str| {
            move |shot: &mut Shot| {
                shot.kind = "blank".into();
                shot.content = Json::read(content, 1).unwrap().to().unwrap();
            }
        };
        let unread = "this color cannot be read";
        let half = pow((0.5 + 0.055) / 1.055, 2.4) as f32;
        let grey = [half; 3];
        type Case<'a> = (&'a dyn Fn(&mut Shot), &'a str, [f32; 3]);
        let cases: [Case; 13] = [
            (&|shot| shot.camera = None, "this shot has no camera", grey),
            (&|shot| shot.scene = None, "this shot has no scene", grey),
            (
                &|shot| shot.scene = Some(SceneId::default()),
                "the scene of this shot is not there",
                grey,
            ),
            (
                &|shot| shot.camera = Some(Default::default()),
                "the camera of this shot is not there",
                grey,
            ),
            (
                &|shot| shot.camera = Some(other_camera),
                "the camera of this shot is in another scene",
                grey,
            ),
            (
                &|shot| shot.camera = Some(ball),
                "the camera of this shot is not a camera",
                grey,
            ),
            (
                &|shot| shot.kind = "panels".into(),
                "shots of the kind \"panels\" cannot be shown yet",
                grey,
            ),
            (
                &blank(r#"{"color":{"space":"srgb","v":[0.5,-1,7]}}"#),
                "",
                [half, 0.0, 1.0],
            ),
            (&blank("{}"), "", [0.0; 3]),
            (
                &blank(r#"{"color":{"space":"linear","v":[0.5,0,0],"nits":60}}"#),
                "",
                [0.3, 0.0, 0.0],
            ),
            (
                &blank(r#"{"color":{"space":"lab","v":[0.5,0,0]}}"#),
                unread,
                grey,
            ),
            (&blank(r#"{"color":{"v":[0.5,0,0]}}"#), unread, grey),
            (
                &blank(r#"{"color":{"space":"srgb","v":[0.5,0]}}"#),
                unread,
                grey,
            ),
        ];
        for (change, nothing, color) in cases {
            let is = look(change);
            assert_eq!(is.nothing.as_deref().unwrap_or(""), nothing);
            let Behind::Screen(shown) = is.at.moment.background else {
                panic!("{nothing}")
            };
            let near = shown.iter().zip(color).all(|(a, b)| (a - b).abs() < 1e-6);
            assert!(near && is.scene.is_none(), "{nothing} {shown:?}");
            assert_eq!((is.t, is.at.moment.all().count()), (t, 0));
        }
    }
}
