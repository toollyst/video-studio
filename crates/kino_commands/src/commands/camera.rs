use kino_document::{At, Body, CameraBody, PlacementId, SceneId, Turn, Value, View};

use super::{entity, placement};
use crate::args::Args;
use crate::envelope::Refusal;
use crate::work::{Done, Work, tidy};

/// Makes a camera that sees what is seen now, and puts it there.
pub fn create_from_view(work: &mut Work, args: &mut Args) -> Done {
    let (id, new): (PlacementId, _) = (args.take("id")?, args.take("newEntity")?);
    let (scene, name): (SceneId, String) = (args.take("scene")?, args.take("name")?);
    let view: View = args.take("view")?;
    if let Some((name, _)) = view.unknown.first_key_value() {
        return Err(Refusal::bad(format!("\"{name}\" is not known in \"view\"")));
    }
    work.scene(scene)?;
    let body = Body::Camera(CameraBody {
        sensor: view.sensor,
        lens: Value::Fixed(view.lens),
        ..CameraBody::default()
    });
    entity::has_size(&body)?;
    let at = At {
        p: Value::Fixed(tidy(view.p)),
        q: Value::Fixed(Turn(placement::direction(view.q)?.0)),
        ..At::default()
    };
    entity::add(work, new, name, "camera".into(), "camera".into(), body)?;
    placement::put(work, id, scene, new, at)
}
