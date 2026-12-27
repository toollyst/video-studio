use kino_document::{
    At, Body, CameraBody, EntityId, PlacementId, SceneId, Turn, Value, View, range,
};

use super::{entity, placement};
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, tidy};

define! {
    /// Makes a camera that sees what is seen now, and puts it there.
    Command "camera.createFromView" => create_from_view, Edit, Quick,
        ["보는 곳에 카메라 놓기", "Place a camera where you look from"] when ["stage"],
    CreateFromView {
        /// The camera in the scene.
        id: PlacementId = new,
        /// The camera itself.
        new_entity as "newEntity": EntityId = new,
        /// The scene it is put into.
        scene: SceneId,
        /// What it is called.
        name: Called,
        /// From where one looks.
        view: View,
    }
}

fn create_from_view(work: &mut Work, args: CreateFromView) -> Done {
    let CreateFromView {
        id,
        new_entity: new,
        scene,
        name,
        view,
    } = args;
    if let Some((name, _)) = view.unknown.first_key_value() {
        return Err(Refusal::bad(format!("\"{name}\" is not known in \"view\"")));
    }
    if view.across.is_some() || view.cut.is_some() {
        let why = "a view with \"across\" is a plan, and no camera sees like that yet";
        return Err(Refusal::bad(why));
    }
    work.scene(scene)?;
    let body = Body::Camera(CameraBody {
        sensor: view.sensor,
        lens: Value::Fixed(view.lens),
        ..CameraBody::default()
    });
    within(range::body(&body))?;
    let at = At {
        p: Value::Fixed(tidy(view.p)),
        q: Value::Fixed(Turn::Quat(placement::direction(view.q)?.0)),
        ..At::default()
    };
    entity::add(work, new, name.0, "camera".into(), "camera".into(), body)?;
    placement::put(work, id, scene, new, at)
}
