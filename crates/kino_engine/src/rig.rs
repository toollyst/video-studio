//! What each level under a camera does at a moment.

use std::cell::RefCell;

use kino_commands::Refusal;
use kino_commands::others::ExplainRig;
use kino_document::{Field, FilmId, Is, Json, PlacementId, Project, RigPart};
use kino_evaluate::{FilmFrames, Kept, LevelNow, scene_time, time_in_shot};
use kino_frame::Camera;
use kino_math::Time;

use crate::ask::there;
use crate::outline::{object, or_nothing, text};

/// Answers `camera.explain`. The places are those of the picture, because the same is asked for
/// them.
pub fn explain_rig(
    project: &Project,
    kept: &RefCell<Kept>,
    args: ExplainRig,
) -> Result<Json, Refusal> {
    let (id, t) = match (args.placement, args.t, args.film, args.film_t) {
        (Some(id), Some(t), None, None) => (id, t),
        (None, None, Some(film), Some(t)) => in_film(project, film, t)?,
        _ => {
            return Err(Refusal::bad(
                "either \"placement\" and \"t\", or \"film\" and \"T\"",
            ));
        }
    };
    there(project, id)?;
    let now = kept
        .borrow_mut()
        .rig_now(project, (id, args.into), t)
        .map_err(Refusal::bad)?;
    let Camera {
        focal_mm: lens,
        focus_m,
        ..
    } = now.camera;
    let rig = now
        .layer
        .as_ref()
        .and_then(|layer| layer.rig.clone())
        .unwrap_or_default();
    let levels = now.levels.iter().zip(rig.levels());
    let levels = levels.map(|(now, (_, parts))| level(now, parts));
    Ok(object([
        ("placement", text(id)),
        ("t", t.write()),
        (
            "layer",
            or_nothing(now.layer.as_ref().map(|layer| layer.id.to_string())),
        ),
        ("decides", or_nothing(now.decides)),
        ("lens", lens.write()),
        ("focus", focus_m.write()),
        ("levels", Is::List(levels.collect()).into()),
    ]))
}

fn level(now: &LevelNow, parts: &[RigPart]) -> Json {
    let spans = parts.iter().zip(&now.weights).enumerate();
    let spans = spans.map(|(n, (part, weight))| {
        let waves = match part.kind.as_str() {
            "shake" => part.hand().to_vec(),
            _ => Vec::new(),
        };
        let target = part.at.as_ref().and_then(|at| at.target.placement);
        object([
            ("span", (n as i64).write()),
            ("kind", part.kind.write()),
            ("range", part.range.write()),
            ("blend", part.blend.write()),
            ("weight", weight.write()),
            ("target", or_nothing(target.map(|id| id.to_string()))),
            ("p", part.p.write()),
            ("values", part.values.write()),
            ("seed", part.seed.write()),
            ("waves", waves.write()),
        ])
    });
    let [pan, tilt, roll] = now.turn;
    object([
        ("level", text(now.level)),
        ("on", now.on.write()),
        ("counts", now.counts.write()),
        ("why", or_nothing(now.why.clone())),
        ("p", now.p.write()),
        ("pan", pan.write()),
        ("tilt", tilt.write()),
        ("roll", roll.write()),
        ("spans", Is::List(spans.collect()).into()),
    ])
}

/// The camera that a film shows at this moment, and the moment of its scene.
fn in_film(project: &Project, film: FilmId, t: Time) -> Result<(PlacementId, Time), Refusal> {
    if !project.films.contains_key(&film) {
        return Err(Refusal::unknown(format!("there is no film {film}")));
    }
    let frames = FilmFrames::of(project, film).map_err(Refusal::bad)?;
    let shown = frames.at(frames.rate.frame_at(t));
    let (shown, k) = shown.ok_or_else(|| Refusal::range("the film is not that long"))?;
    let shot = &project.shots[&shown.shot].1;
    let camera = shot
        .camera
        .ok_or_else(|| Refusal::bad("no camera takes this shot"))?;
    Ok((camera, scene_time(shot, time_in_shot(frames.rate, k, 0.0))))
}
