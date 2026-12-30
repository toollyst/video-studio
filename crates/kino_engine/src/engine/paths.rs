//! The ways of things as they are drawn over a picture on screen.

use std::rc::Rc;

use kino_document::{Given, PlacementId, Shadow};
use kino_evaluate::{Frames, Trail, Trails};
use kino_frame::Camera;
use kino_math::{Time, dot, length, subtract};
use kino_render::Stroke;

/// A line goes straight on where it would not go so many points of the picture.
const NEAR: f64 = 3.0;

/// What there is to draw at a moment of a scene, wherever somebody looks from.
#[derive(Default)]
pub struct Paths {
    /// How they look.
    pub usual: Given,
    /// The paths of what is chosen, as somebody changes them.
    pub chosen: Vec<Vec<[f64; 3]>>,
    pub trails: Trails,
    pub marks: Vec<PlacementId>,
    /// From when to when the scene is seen in the shot.
    pub shot: Option<[Time; 2]>,
}

/// Where places of the world are in a picture, in points from its middle.
struct Look<'a> {
    camera: &'a Camera,
    axes: [[f64; 3]; 3],
    scale: [f64; 2],
    half: [f64; 2],
}

impl<'a> Look<'a> {
    fn new(camera: &'a Camera, size: [u32; 2]) -> Option<Self> {
        let [wide, high] = size.map(f64::from);
        let half = [wide, high].map(|x| x / 2.0);
        let scale = camera.scale(wide / high);
        Some(Self {
            camera,
            axes: camera.axes()?,
            scale: [0, 1].map(|i| scale[i] * half[i]),
            half,
        })
    }

    /// `None` for what is behind.
    fn at(&self, place: [f64; 3]) -> Option<[f64; 2]> {
        let far = subtract(place, self.camera.place.at);
        let ahead = match self.camera.flat {
            Some(_) => 1.0,
            None => -dot(self.axes[2], far),
        };
        let is_ahead = self.camera.flat.is_some() || ahead > self.camera.near;
        is_ahead.then(|| [0, 1].map(|i| self.scale[i] * dot(self.axes[i], far) / ahead))
    }

    /// Whether nothing of a line between these two is in the picture.
    fn is_beside(&self, a: [f64; 2], b: [f64; 2]) -> bool {
        (0..2).any(|i| a[i].max(b[i]) < -self.half[i] || a[i].min(b[i]) > self.half[i])
    }
}

fn far([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> f64 {
    length([bx - ax, by - ay, 0.0])
}

impl Paths {
    /// All that is drawn over a picture of this size: what is chosen, and with `all` the others.
    pub fn over(&self, camera: &Camera, size: [u32; 2], all: bool) -> Vec<Stroke> {
        let (Some(look), Some(frames)) = (Look::new(camera, size), self.trails.frames) else {
            return self.lines().collect();
        };
        let paint = &self.usual.marks().paths;
        let mut strokes = Vec::new();
        let trails = |chosen: bool| {
            let is = move |id| self.marks.binary_search(id).is_ok() == chosen;
            let trails = self.trails.all.iter().filter(move |(id, _)| is(id));
            trails.filter_map(|(_, trail)| trail.as_ref())
        };
        if all {
            for trail in trails(false) {
                self.trail(
                    &look,
                    frames,
                    trail,
                    (paint.others, paint.others_wide),
                    &mut strokes,
                );
            }
            for trail in trails(true) {
                shadow(&look, trail, &paint.shadow, &mut strokes);
            }
        }
        // The marks of frames stand on the line that somebody changes.
        let mut on_top = Vec::new();
        for trail in trails(true) {
            self.trail(
                &look,
                frames,
                trail,
                (paint.chosen, paint.chosen_wide),
                &mut on_top,
            );
        }
        let is_dot = |stroke: &Stroke| stroke.ends[0] == stroke.ends[1];
        let (dots, lines): (Vec<_>, Vec<_>) = on_top.into_iter().partition(is_dot);
        strokes.extend(lines);
        strokes.extend(self.lines());
        strokes.extend(dots);
        strokes
    }

    fn lines(&self) -> impl Iterator<Item = Stroke> {
        let paint = &self.usual.marks().paths;
        let pieces = self.chosen.iter().flat_map(|line| line.windows(2));
        pieces.map(|two| Stroke {
            ends: [two[0], two[1]],
            color: colored(paint.chosen, 1.0),
            wide: paint.chosen_line as f32,
        })
    }

    /// A thin line and the marks of its frames, which are as wide as that.
    fn trail(
        &self,
        look: &Look<'_>,
        frames: Frames,
        trail: &Rc<Trail>,
        (color, wide): ([f64; 3], f64),
        to: &mut Vec<Stroke>,
    ) {
        let paint = &self.usual.marks().paths;
        let is_now = |number: usize| {
            let t = frames.time(number);
            self.shot.is_none_or(|[from, to]| from <= t && t < to)
        };
        let covers =
            |is_now: bool| colored(color, if is_now { paint.now } else { paint.elsewhere });
        // As far as it is in the picture, it goes so many points in so many of its frames.
        let (mut long, mut goes) = (0.0, 0);
        let mut was: Option<(usize, Option<[f64; 2]>, bool)> = None;
        for (number, place) in trail.iter().enumerate() {
            let (spot, is) = (look.at(*place), is_now(number));
            let Some((before, start, now)) = was else {
                was = Some((number, spot, is));
                continue;
            };
            let stays = start.zip(spot).is_some_and(|(a, b)| far(a, b) < NEAR);
            if stays && is == now && number + 1 < trail.len() {
                continue;
            }
            was = Some((number, spot, is));
            let is_seen = match (start, spot) {
                (Some(a), Some(b)) => {
                    let is_seen = !look.is_beside(a, b);
                    if is_seen {
                        long += far(a, b);
                        goes += number - before;
                    }
                    is_seen
                }
                (a, b) => a.or(b).is_some(),
            };
            if is_seen && trail[before] != *place {
                to.push(Stroke {
                    ends: [trail[before], *place],
                    color: covers(now),
                    wide: paint.wide as f32,
                });
            }
        }
        let each = long / (goes.max(1) as f64 * frames.step as f64);
        let mut every = paint.every.iter().filter(|every| *every % frames.step == 0);
        let Some(every) = every.find(|every| each * **every as f64 >= paint.apart) else {
            return;
        };
        let mut last: Option<[f64; 2]> = None;
        for (number, place) in trail.iter().enumerate() {
            if (frames.first + number as i64 * frames.step) % every != 0 {
                continue;
            }
            let spot = look.at(*place).filter(|spot| !look.is_beside(*spot, *spot));
            if let Some(spot) = spot.filter(|spot| last.is_none_or(|last| far(last, *spot) > 1.0)) {
                last = Some(spot);
                to.push(Stroke {
                    ends: [*place; 2],
                    color: covers(is_now(number)),
                    wide: wide as f32,
                });
            }
        }
    }
}

/// Where the floor is right below something that is higher.
fn shadow(look: &Look<'_>, trail: &Trail, paint: &Shadow, to: &mut Vec<Stroke>) {
    if trail.iter().all(|[_, y, _]| y.abs() < paint.above) {
        return;
    }
    let mut floor = trail.iter().map(|[x, _, z]| [*x, 0.0, *z]).peekable();
    let Some(mut was) = floor.next() else { return };
    while let Some(place) = floor.next() {
        let spots = look.at(was).zip(look.at(place));
        if floor.peek().is_some() && spots.is_some_and(|(a, b)| far(a, b) < NEAR) {
            continue;
        }
        if spots.is_some_and(|(a, b)| !look.is_beside(a, b)) {
            to.push(Stroke {
                ends: [was, place],
                color: colored(paint.color, paint.cover),
                wide: paint.wide as f32,
            });
        }
        was = place;
    }
}

/// For a card: the color, and how much it covers.
pub(super) fn colored([r, g, b]: [f64; 3], covers: f64) -> [u8; 4] {
    [r, g, b, covers].map(|x| (x * 255.0).round() as u8)
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
