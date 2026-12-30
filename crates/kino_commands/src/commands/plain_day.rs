//! What a day without an hour is like.

use kino_document::{Place, SceneId, Step};

use crate::about::define;
use crate::args::within;
use crate::work::{Done, Work};

define! {
    /// Changes the light of a scene with a plain day behind it: its sun, the light from all around
    /// and what the sky looks like. Only what is given changes. All colors are light, which is how
    /// much red, green and blue there is of sRGB without a curve.
    Command "scene.setPlainDay" => set_plain_day, Edit, Quick,
        ["보통 낮 바꾸기", "Change the plain day"],
    SetPlainDay {
        /// The scene.
        scene: SceneId,
        /// How much light of its sun is on what faces it, in lux.
        lux: Option<f64> => ["40000"],
        /// The way to its sun: how far to the right, up and back. How long that is does not matter.
        toward: Option<[f64; 3]> => ["[-1,0.3,0.2]"],
        /// How many degrees its sun is wide. The wider, the softer shadows are at their edges.
        size: Option<f64> => ["5"],
        /// The color of its sun.
        color: Option<[f64; 3]> => ["[1,0.6,0.3]"],
        /// How much light comes from all around, in lux.
        around: Option<f64> => ["8000"],
        /// The color of that.
        around_color as "aroundColor": Option<[f64; 3]> => ["[0.6,0.7,1]"],
        /// What the sky looks like, where 1 is white at a full day.
        behind: Option<[f64; 3]> => ["[0.9,0.4,0.2]"],
    }
}

fn set_plain_day(work: &mut Work, args: SetPlainDay) -> Done {
    let id = args.scene;
    let mut day = work.scene(id)?.sky.plain.clone();
    day.lux = args.lux.unwrap_or(day.lux);
    day.toward = args.toward.unwrap_or(day.toward);
    day.size = args.size.unwrap_or(day.size);
    day.color = args.color.unwrap_or(day.color);
    day.around = args.around.unwrap_or(day.around);
    day.around_color = args.around_color.unwrap_or(day.around_color);
    day.behind = args.behind.unwrap_or(day.behind);
    let wrong = day.wrong().into_iter().map(|(_, wrong)| wrong);
    within(wrong.collect())?;
    let at = ["sky", "plain"].map(Step::Field);
    work.set(Place::Scene(id), &at, &day)
}
