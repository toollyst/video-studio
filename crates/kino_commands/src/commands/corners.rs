use kino_document::{Place, SceneId, Step, range};
use kino_math::Time;

use super::hour::{put, take};
use super::motion::When;
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Changes how much darker it is where little of the light from all around arrives, as in
    /// corners and where things touch. Only what is given changes.
    Command "scene.setCorners" => set_corners, Edit, Quick,
        ["구석의 어둠 바꾸기", "Change how dark corners are"],
    SetCorners {
        /// The scene.
        scene: SceneId,
        /// How many meters away something can be and still take light. For a street that is more
        /// than for a hand. At first 0.5.
        reach: Option<f64> => ["1.5"],
        /// With 1 as much light is missing as is taken, with 0 none, and with more, up to 10, it
        /// looks drawn.
        amount: Option<f64> => ["0.5"],
        /// The moment of the scene at which it is so. Between two such moments it goes evenly from
        /// the one to the other. Said for the first time, it is where the shot on screen begins as
        /// it was. Without it it is the same all the time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Makes corners as dark as in a new scene, or takes out only what `scene.setCorners` said for
    /// one moment. When nothing else is said about it then, it stays as it was at that moment.
    Command "scene.resetCorners" => reset_corners, Edit, Quick,
        ["구석의 어둠 처음대로", "Make corners as dark as at first"],
    ResetCorners {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene. Without it all that is said about it goes.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

fn set_corners(work: &mut Work, args: SetCorners) -> Done {
    let id = args.scene;
    let mut corners = work.scene(id)?.corners.clone();
    let all = [("reach", args.reach), ("amount", args.amount)];
    for (name, is) in all {
        if let Some(is) = is {
            within(range::corners(name, is))?;
        }
    }
    let is_then = args.t.is_some() || args.film_t.is_some();
    if is_then && all.iter().all(|(_, is)| is.is_none()) {
        let fix = "say a number for this moment, or leave out when";
        return Err(Refusal::bad("no number is given for this moment").fix(fix));
    }
    let when = is_then.then(|| When::of(work, args.t, args.film_t));
    let when = when.transpose()?;
    for ((_, is), (_, to)) in corners.values_mut().zip(all) {
        if let Some(to) = to {
            put(is, when.as_ref(), to)?;
        }
    }
    work.set(Place::Scene(id), &[Step::Field("corners")], &corners)
}

fn reset_corners(work: &mut Work, args: ResetCorners) -> Done {
    let id = args.scene;
    let mut corners = work.scene(id)?.corners.clone();
    if args.t.is_some() || args.film_t.is_some() {
        let when = When::of(work, args.t, args.film_t)?;
        if !take(&mut corners.values_mut().map(|(_, is)| is), &when) {
            let why = "nothing is said about the corners at this moment";
            return Err(Refusal::unknown(why));
        }
    } else {
        corners = kino_document::Corners::default();
    }
    work.set(Place::Scene(id), &[Step::Field("corners")], &corners)
}
