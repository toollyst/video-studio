//! What a lens sees, for people who think in angles and for those who think in millimetres.

use kino_commands::Refusal;
use kino_commands::others::{ExposureOf, FocusOf, LensOf};
use kino_document::{Field, Is, Json, Project, Value};
use kino_evaluate::{all_across, ev_at, exposed_at, focus_shown, focus_weights};
use kino_frame::Camera;

use crate::outline::{object, or_nothing};

const SIDES: [&str; 3] = ["across", "up", "corner"];

/// The answer to `camera.lens`.
pub fn answer_lens(project: &Project, args: LensOf) -> Result<Json, Refusal> {
    let long = |name: &str, x: f64| match (0.001..=1e6).contains(&x) {
        true => Ok(x),
        false => {
            let why = format!("\"{name}\" goes from 0.001 to 1000000");
            Err(Refusal::range(why))
        }
    };
    let aspect = long("aspect", args.aspect)?;
    for side in args.sensor {
        long("sensor", side)?;
    }
    let camera = Camera {
        sensor_mm: args.sensor,
        all_across: all_across(project),
        ..Camera::default()
    };
    let mm = match (args.lens, args.angle) {
        (Some(lens), None) => long("lens", lens)?,
        (None, Some(angle)) => {
            if !(angle > 0.0 && angle < 180.0) {
                let why = "a lens sees more than 0 and less than 180 degrees";
                return Err(Refusal::range(why));
            }
            let side = args.side.as_deref().unwrap_or(SIDES[0]);
            let Some(n) = SIDES.iter().position(|is| *is == side) else {
                let why = format!("no side is called \"{side}\", only across, up and corner");
                return Err(Refusal::bad(why));
            };
            camera.lens_for(aspect, n, angle.to_radians())
        }
        _ => {
            return Err(Refusal::bad(
                "either \"lens\" or \"angle\", and not both of them",
            ));
        }
    };
    let camera = Camera {
        focal_mm: mm,
        ..camera
    };
    Ok(object([
        ("lens", mm.write()),
        ("used", camera.used_mm(aspect).write()),
        ("angles", camera.angles(aspect).map(f64::to_degrees).write()),
    ]))
}

/// The answer to `camera.exposure`.
pub fn answer_exposure(project: &Project, args: &ExposureOf) -> Result<Json, Refusal> {
    let ExposureOf {
        camera: id,
        t,
        shot,
    } = *args;
    let there = project.placements.get(&id);
    let (scene, _) =
        there.ok_or_else(|| Refusal::unknown(format!("there is no placement {id}")))?;
    let camera = exposed_at(project, (*scene, shot), id, t);
    let camera = camera.map_err(Refusal::bad)?;
    let is = camera.exposure;
    // With what is kept the filter is what is between them.
    let ev100 = camera.ev + is.brighter - is.filter;
    Ok(object([
        ("aperture", is.aperture.write()),
        ("shutter", is.shutter.write()),
        ("iso", is.iso.write()),
        ("filter", is.filter.write()),
        ("brighter", is.brighter.write()),
        ("motionBlur", is.motion_blur.write()),
        ("opens", is.opens.write()),
        ("keep", is.keep.write()),
        ("ev100", ev100.write()),
        ("scene", ev_at(project, *scene, t).write()),
        ("ev", camera.ev.write()),
    ]))
}

/// The answer to `camera.focus`.
pub fn answer_focus(project: &Project, args: &FocusOf) -> Result<Json, Refusal> {
    let (id, t) = (args.camera, args.t);
    let there = project.placements.get(&id);
    let (scene, is) =
        there.ok_or_else(|| Refusal::unknown(format!("there is no placement {id}")))?;
    let camera = exposed_at(project, (*scene, args.shot), id, t).map_err(Refusal::bad)?;
    let limit = camera.limit_mm(project.usual.focus.points);
    let sharp = camera.sharp(limit);
    let both = args.between.map(|[one, two]| {
        let is = camera.sharp_between(one.min(two), one.max(two), limit);
        is.ok_or_else(|| {
            Refusal::range(
                "\"between\" has two distances that are not the same, farther away than the lens \
                 is long",
            )
        })
    });
    let both = both.transpose()?.map(|[distance, aperture]| {
        object([
            ("distance", distance.write()),
            ("aperture", aperture.write()),
        ])
    });
    let motion = project.motions.get(&(*scene, id));
    let layer = motion.and_then(|motion| focus_shown(motion, args.into));
    let all = layer.map_or(&[][..], |layer| &layer.focus);
    let spans = all.iter().zip(focus_weights(all, is.clock.own(t)));
    let spans = spans.enumerate().map(|(n, (part, weight))| {
        let target = part.target.as_ref().and_then(|target| target.placement);
        let far = part.distance.as_ref().and_then(Value::fixed).copied();
        object([
            ("span", (n as i64).write()),
            ("range", part.range.write()),
            ("blend", part.blend.write()),
            ("weight", weight.write()),
            ("target", or_nothing(target.map(|id| id.to_string()))),
            ("p", part.p.write()),
            ("distance", far.write()),
        ])
    });
    let spans = Is::List(spans.collect()).into();
    let endless = |x: f64| Some(x).filter(|x| x.is_finite());
    Ok(object([
        ("distance", sharp.and_then(|is| endless(is.at)).write()),
        ("near", sharp.map(|is| is.near).write()),
        ("far", sharp.and_then(|is| endless(is.far)).write()),
        ("limit", limit.write()),
        ("both", both.unwrap_or_else(|| Is::Nothing.into())),
        ("layer", or_nothing(layer.map(|layer| layer.id.to_string()))),
        ("spans", spans),
    ]))
}
