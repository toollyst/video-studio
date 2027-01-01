//! What the camera sees in a shot, which takes pictures that nobody gets.

use std::sync::Arc;

use kino_commands::others::{Meter, ShotSeen};
use kino_commands::{Code, Refusal};
use kino_document::{Field, Json, PlacementId, Project};
use kino_evaluate::{Kept, SceneMoment};
use kino_finish::METER;
use kino_gpu::{GpuError, Picture};
use kino_math::{FrameRate, log2};
use kino_render::Marked;

use super::room::Who;
use super::{Engine, fitting};
use crate::answer::{line, refused};
use crate::ask::read;
use crate::outline::object;
use crate::pick::{Part, Seen, Which};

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
        let gone = self.lost_card().map(|_| {
            let say = "the graphics card is gone for a moment, and the answer needs a picture";
            Refusal::new(Code::NoCard, say).fix("ask again when it is back")
        });
        let name = read(question).map(|(name, _)| name).unwrap_or_default();
        let name = if gone.is_some() { "" } else { &*name };
        let shot = (name == "shot.seen").then(|| self.seen_in_shot(question));
        let meter = (name == "view.meter").then(|| self.meter(question));
        let compared = (name == "shot.compareCalc").then(|| self.compare(question));
        let no = [
            shot.is_none(),
            meter.is_none(),
            compared.is_none(),
            gone.is_none(),
        ];
        let no = no == [true; 4];
        let other = no.then(|| self.in_box(question));
        async move {
            match (shot, meter, compared, other) {
                (Some(shot), ..) => shot.await,
                (_, Some(meter), ..) => meter.await,
                (_, _, Some(compared), _) => compared.await,
                (.., Some(other)) => other.await,
                (None, None, None, None) => {
                    Ok(gone.map_or_else(String::new, |gone| line(&refused(gone))))
                }
            }
        }
    }

    /// Answers `view.meter`, for which the light and the picture that is made of it are drawn.
    fn meter(&mut self, question: &str) -> impl Future<Output = Result<String, GpuError>> + use<> {
        let kept = &self.kept;
        let project = Arc::make_mut(&mut self.project);
        let looked = (self.drag).look(project, |project, _| {
            metered(question, project, &mut kept.borrow_mut())
        });
        let coming = looked.map(|(mut seen, part, [width, height])| {
            self.ready(&mut seen.at, seen.scene.is_some());
            // What the film looks like, however little is done for the screen.
            let (who, bare) = ((&Who::Away, self.off.files.how), Marked::default());
            let picture = self.picture_with(who, &seen.at.moment, bare, [width, height]);
            let away = self.away.take().unwrap_or_else(|| self.drawing());
            let drawing = self.away.insert(away);
            let light = self.gpu.picture_of(METER, [width, height], &mut |view| {
                let pictures = &self.album.borrow().on_card;
                let bare = (&seen.at.moment, Marked::default(), None);
                drawing.draw(&self.gpu, view, bare, &self.meshes, pictures);
            });
            (part, picture, light)
        });
        async move {
            let (part, picture, light) = match coming {
                Ok(coming) => coming,
                Err(refusal) => return Ok(line(&refused(refusal))),
            };
            let (light, (picture, _)) = (light.await?, picture.await?);
            Ok(line(&how_bright(&light, &picture, &part)))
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
                pictures.push(scene.numbers(
                    &self.gpu,
                    looked.size,
                    &at.moment,
                    &self.meshes,
                    &self.album.borrow().on_card,
                ));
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

/// What is measured: the moment, the part of its picture, and how large that is.
type Metered = (Seen, Part, [u32; 2]);

fn metered(question: &str, project: &Project, kept: &mut Kept) -> Result<Metered, Refusal> {
    let (_, args) = read(question)?;
    let args = Meter::read(args)?;
    let which = Which {
        film: (args.film, args.n),
        scene: (args.scene, args.t),
        shot: args.shot,
        through: Which::through(args.camera, args.view),
    };
    let size = fitting(args.size, LONGEST[0]);
    let size = size.ok_or_else(|| Refusal::bad("\"size\" is not more than 0"))?;
    let part = Part::new(args.r#box.unwrap_or([0.0, 0.0, 1.0, 1.0]));
    Ok((which.at(project, kept)?, part, size))
}

/// The number that these 16 bits are, which is not below 0.
fn half(bits: u16) -> f64 {
    let (power, rest) = (i32::from(bits >> 10 & 31), f64::from(bits & 1023));
    match power {
        0 => rest / f64::from(1 << 24),
        _ => (1024.0 + rest) * f64::powi(2.0, power - 25),
    }
}

/// The answer to `view.meter`. `light` has how much there is in each point, and in how much of it.
fn how_bright(light: &Picture, picture: &Picture, part: &Part) -> Json {
    let [width, height] = [picture.width, picture.height].map(f64::from);
    let (mut all, mut lit, mut over, mut sum) = (0.0, 0.0, 0.0, 0.0);
    let light = light.rgba.as_chunks::<4>().0.iter();
    let points = light.zip(picture.rgba.as_chunks::<4>().0);
    for ((light, color), at) in points.zip(0..) {
        let (x, y) = (at % picture.width, at / picture.width);
        let middle = [(f64::from(x) + 0.5) / width, (f64::from(y) + 0.5) / height];
        if !part.has(middle) {
            continue;
        }
        all += 1.0;
        let [a, b, c, d] = *light;
        let [light, much] = [[a, b], [c, d]].map(|two| half(u16::from_le_bytes(two)));
        (lit, sum) = (lit + much, sum + light * much);
        let [r, g, b, _] = *color;
        if r.min(g).min(b) >= 254 {
            over += much;
        }
    }
    let average = (lit > 0.0).then(|| sum / lit);
    let stops = average.filter(|x| *x > 0.0).map(|x| log2(x / 0.18));
    let of = |some: f64| if all > 0.0 { some / all } else { 0.0 };
    object([
        ("average", average.write()),
        ("stops", stops.write()),
        ("over", of(over).write()),
        ("lit", of(lit).write()),
    ])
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
