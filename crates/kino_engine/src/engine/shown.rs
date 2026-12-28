//! What the camera sees in a shot, which takes pictures that nobody gets.

use std::sync::Arc;

use kino_commands::Refusal;
use kino_commands::others::ShotSeen;
use kino_document::{Field, PlacementId, Project};
use kino_evaluate::{Kept, SceneMoment};
use kino_gpu::{GpuError, Picture};
use kino_math::FrameRate;

use super::{Engine, fitting};
use crate::answer::{line, refused};
use crate::ask::read;
use crate::outline::object;

/// So many frames are drawn in one go.
const GO: usize = 4;
/// And no more than so many are looked at, however many of them look like the one before.
const SAME: usize = 100;
/// The longer side of a picture has no more points than the first of these, and without a size
/// as many as the second.
const LONGEST: [u32; 2] = [2048, 960];

/// The frames that have to be drawn, and what is known without that.
struct Looked {
    size: [u32; 2],
    moments: Vec<SceneMoment>,
    next: Option<i64>,
    frames: i64,
}

impl Engine {
    /// Answers those questions for which pictures have to be drawn that nobody sees, `view.inBox`
    /// and `shot.seen`. The question and the answer are as those of [`Engine::ask`].
    pub fn ask_drawn(
        &mut self,
        question: &str,
    ) -> impl Future<Output = Result<String, GpuError>> + use<> {
        let is_shot = read(question).is_ok_and(|(name, _)| name == "shot.seen");
        let shot = is_shot.then(|| self.seen_in_shot(question));
        let other = (!is_shot).then(|| self.in_box(question));
        async move {
            match (shot, other) {
                (Some(shot), _) => shot.await,
                (_, Some(other)) => other.await,
                (None, None) => Ok(String::new()),
            }
        }
    }

    fn seen_in_shot(
        &mut self,
        question: &str,
    ) -> impl Future<Output = Result<String, GpuError>> + use<> {
        let kept = &self.kept;
        let project = Arc::make_mut(&mut self.project);
        let looked = (self.drag).look(project, |project, _| {
            looked(question, project, &mut kept.borrow_mut())
        });
        let coming = looked.map(|mut looked| {
            let mut pictures = Vec::new();
            for at in &mut looked.moments {
                self.ready(at, true);
                let away = self.away.take().unwrap_or_else(|| self.drawing());
                let scene = &mut self.away.insert(away).scene;
                pictures.push(scene.numbers(&self.gpu, looked.size, &at.moment, &self.meshes));
            }
            (looked, pictures)
        });
        async move {
            let (looked, pictures) = match coming {
                Ok(coming) => coming,
                Err(refusal) => return Ok(line(&refused(refusal))),
            };
            let mut all: Vec<PlacementId> = Vec::new();
            for (at, picture) in looked.moments.iter().zip(pictures) {
                all.extend(those_in(&picture.await?, &at.numbers));
            }
            kino_math::sort_by(&mut all, Ord::cmp);
            all.dedup();
            Ok(line(&object([
                ("placements", all.write()),
                ("next", looked.next.write()),
                ("frames", looked.frames.write()),
            ])))
        }
    }
}

/// What has a point in a picture of numbers.
fn those_in(picture: &Picture, there: &[PlacementId]) -> Vec<PlacementId> {
    let mut seen = vec![false; there.len() + 1];
    for number in picture.rgba.as_chunks::<4>().0 {
        if let Some(seen) = seen.get_mut(u32::from_le_bytes(*number) as usize) {
            *seen = true;
        }
    }
    let seen = there.iter().zip(&seen[1..]).filter(|(_, seen)| **seen);
    seen.map(|(id, _)| *id).collect()
}

fn looked(question: &str, project: &Project, kept: &mut Kept) -> Result<Looked, Refusal> {
    let (_, args) = read(question)?;
    let args = ShotSeen::read(args)?;
    let id = args.shot;
    let shot = project.shots.get(&id);
    let there = shot.and_then(|(film, shot)| Some((project.films.get(film)?, shot)));
    let (film, shot) = there.ok_or_else(|| Refusal::unknown(format!("there is no shot {id}")))?;
    let rate = FrameRate::new(film.fps[0], film.fps[1]);
    let rate = rate.ok_or_else(|| Refusal::bad("the film has no frame rate"))?;
    let size = match args.size {
        Some(size) => fitting(size, LONGEST[0]),
        None => fitting(film.size.map(|side| side.saturating_mul(16)), LONGEST[1]),
    };
    let size = size.ok_or_else(|| Refusal::bad("\"size\" is not more than 0"))?;
    let frames = rate.frame_at(shot.length).max(1);
    let mut n = args.n.unwrap_or_default();
    if !(0..frames).contains(&n) {
        return Err(Refusal::bad(format!("the shot has no frame {n}")));
    }
    let mut looked = Looked {
        size,
        moments: Vec::new(),
        next: None,
        frames,
    };
    let every = args.every.unwrap_or(1);
    if every < 1 {
        return Err(Refusal::bad("\"every\" is 1 or more"));
    }
    let mut at = |n: i64| {
        let is = kept.evaluate_shot(project, id, rate, n, 0.0)?;
        is.scene.map(|_| is.at)
    };
    let before = if n >= every { at(n - every) } else { None };
    for _ in 0..SAME {
        // There is nothing to see in a shot without a scene.
        let Some(now) = at(n) else { return Ok(looked) };
        // As long as it looks like the one before, everything in it is known.
        let last = looked.moments.last().or(before.as_ref());
        if last.is_none_or(|last| last.moment != now.moment) {
            looked.moments.push(now);
        }
        n += every;
        if n >= frames {
            return Ok(looked);
        }
        if looked.moments.len() == GO {
            break;
        }
    }
    looked.next = Some(n);
    Ok(looked)
}
