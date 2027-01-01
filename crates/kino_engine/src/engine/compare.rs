//! What a shot looks like when it is calculated in another way.

use std::sync::Arc;

use kino_commands::others::CompareCalc;
use kino_commands::{Refusal, other_calc};
use kino_document::{Field, Is, OwnCalc, Project, ShotId};
use kino_evaluate::{Kept, SceneMoment};
use kino_frame::{Moment, Ways};
use kino_gpu::GpuError;
use kino_math::FrameRate;
use kino_render::Marked;

use super::room::Who;
use super::{Engine, fitting};
use crate::answer::{line, refused};
use crate::ask::read;
use crate::differ::difference;
use crate::outline::object;

/// One frame of a shot: the size of its film, what is seen, and whether that is a scene.
pub(super) type Frame = ([u32; 2], SceneMoment, bool);

/// The frame `n` of a shot, as it is without what moves while the shutter is open.
pub(super) fn frame_of(
    project: &Project,
    kept: &mut Kept,
    shot: ShotId,
    n: impl FnOnce(i64) -> i64,
) -> Option<Frame> {
    let (film, of) = project.shots.get(&shot)?;
    let film = project.films.get(film)?;
    let rate = FrameRate::new(film.fps[0], film.fps[1])?;
    let n = n(rate.frame_at(of.length));
    let is = kept.evaluate_shot(project, shot, rate, n, 0.0)?;
    Some((film.size, is.at, is.scene.is_some()))
}

/// The size of a picture of a film with this size that is so many points `wide`.
pub(super) fn so_wide(size: [u32; 2], wide: i64, most: u32) -> [u32; 2] {
    let [width, height] = size.map(u64::from);
    let wide = u32::try_from(wide).unwrap_or(1);
    let height = (u64::from(wide) * height + width / 2) / width.max(1);
    let height = u32::try_from(height.max(1)).unwrap_or(u32::MAX);
    fitting([wide, height], most).unwrap_or([1, 1])
}

/// Other numbers for the color, the light, the shadows and the sky, where there are any.
pub type Other = [Option<i64>; 4];

/// The same ways with other numbers for some of them.
pub(super) fn with(mut ways: Ways, [color, light, shadow, sky]: Other) -> Ways {
    let number = |is: Option<i64>, now: &mut u32| {
        *now = is.and_then(|is| is.try_into().ok()).unwrap_or(*now);
    };
    number(color, &mut ways.color);
    number(light, &mut ways.light);
    number(shadow, &mut ways.shadow);
    number(sky, &mut ways.sky);
    ways
}

/// What is compared: a frame by its number, and in which size.
struct Asked {
    frames: Vec<(i64, Frame)>,
    other: Other,
    size: [u32; 2],
    is: i64,
    own: bool,
}

impl Engine {
    /// Answers `shot.compareCalc`, for which every frame is drawn in both ways.
    pub(super) fn compare(
        &mut self,
        question: &str,
    ) -> impl Future<Output = Result<String, GpuError>> + use<> {
        let (kept, most) = (&self.kept, self.gpu.largest_side());
        let project = Arc::make_mut(&mut self.project);
        let asked = (self.drag).look(project, |project, _| {
            asked(question, project, &mut kept.borrow_mut(), most)
        });
        let degree = self.project.usual.work().compare.degree;
        let coming = asked.map(|mut asked| {
            let mut waits = false;
            for (_, (_, at, is_scene)) in &mut asked.frames {
                self.ready(at, *is_scene);
                let is_there = self.pictures_for(&Who::Away, &at.moment, asked.size);
                waits |= is_there.is_none() || !self.has_pictures(at.all_pictures());
            }
            let frames = if waits { Vec::new() } else { asked.frames };
            let pictures = frames.into_iter().map(|(n, (_, mut at, is_scene))| {
                self.ready(&mut at, is_scene);
                let mut draw = |moment: &Moment| {
                    let who = (&Who::Away, self.off.files.how);
                    self.picture_with(who, moment, Marked::default(), asked.size)
                };
                let now = at.moment.finish.ways;
                let other = with(now, asked.other);
                // What is calculated in the same way is the same.
                let ways = [now, other].into_iter().filter(|_| other != now);
                let both = ways.map(|ways| {
                    at.moment.finish.ways = ways;
                    draw(&at.moment)
                });
                (n, both.collect::<Vec<_>>())
            });
            (pictures.collect::<Vec<_>>(), waits, asked.is, asked.own)
        });
        async move {
            let (pictures, waits, is, own) = match coming {
                Ok(coming) => coming,
                Err(refusal) => return Ok(line(&refused(refusal))),
            };
            let (mut all, mut most) = (Vec::new(), 0.0_f64);
            for (n, coming) in pictures {
                let mut both = Vec::new();
                for one in coming {
                    both.push(one.await?.0);
                }
                let far = match &*both {
                    [one, other] => difference(one, other, degree),
                    _ => 0.0,
                };
                most = most.max(far);
                all.push(object([("n", n.write()), ("far", far.write())]));
            }
            Ok(line(&object([
                ("is", is.write()),
                ("own", own.write()),
                ("far", most.write()),
                ("frames", Is::List(all).into()),
                ("waits", waits.write()),
            ])))
        }
    }
}

fn asked(question: &str, project: &Project, kept: &mut Kept, most: u32) -> Result<Asked, Refusal> {
    let (_, args) = read(question)?;
    let CompareCalc { shot: id, name, to } = CompareCalc::read(args)?;
    other_calc(project, &name, to)?;
    let other = OwnCalc::default().with(&name, Some(to)).ok_or_else(|| {
        let why = format!("\"{name}\" moves things, and is not only about pictures");
        Refusal::bad(why).fix("ask project.tryCalc, which says how far")
    })?;
    let there = project.shots.get(&id);
    let (film, shot) = there.ok_or_else(|| Refusal::unknown(format!("there is no shot {id}")))?;
    let rate = (project.films.get(film)).and_then(|film| FrameRate::new(film.fps[0], film.fps[1]));
    let rate = rate.ok_or_else(|| Refusal::bad("the film has no frame rate"))?;
    let last = (rate.frame_at(shot.length) - 1).max(0);
    let mut all = vec![0, (last + 1) / 2, last];
    all.dedup();
    let mut size = [1, 1];
    let frames = all.into_iter().filter_map(|n| {
        let frame = frame_of(project, kept, id, |_| n)?;
        size = so_wide(frame.0, project.usual.work().compare.wide, most);
        Some((n, frame))
    });
    let frames = frames.collect();
    let own = shot.calc.all().into_iter().find(|(own, _)| *own == name);
    let own = own.and_then(|(_, is)| is);
    Ok(Asked {
        frames,
        other: other.all().map(|(_, is)| is),
        size,
        is: project.settings.calc.in_shot(&shot.calc).way(&name),
        own: own.is_some(),
    })
}
