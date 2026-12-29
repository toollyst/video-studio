//! What a lens sees, for people who think in angles and for those who think in millimetres.

use kino_commands::Refusal;
use kino_commands::others::LensOf;
use kino_document::{Field, Json, Project};
use kino_evaluate::all_across;
use kino_frame::Camera;

use crate::outline::object;

const SIDES: [&str; 3] = ["across", "up", "corner"];

/// The answer to `camera.lens`.
pub fn answer_lens(project: &Project, args: LensOf) -> Result<Json, Refusal> {
    let most = 1e6;
    let long = |name: &str, x: f64| match x > 0.0 && x < most {
        true => Ok(x),
        false => Err(Refusal::range(format!("\"{name}\" has to be more than 0"))),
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
