//! What a shape is made of.

use kino_commands::{Refusal, tidy};
use kino_document::{Body, Entity, EntityId, Field, Is, Json, Project};
use kino_evaluate::Shape;
use kino_mesh::{Mesh, Model};

use crate::answer::line;

/// A shape that has only numbers in the project.
pub fn model(shape: Shape) -> Model {
    match shape {
        Shape::Block(size) => Model::block(size.map(|x| x as f32)),
        Shape::Ball(radius) => Model::ball(radius as f32, 64, 32),
        Shape::Plane(size) => Model::plane(size.map(|x| x as f32)),
    }
}

/// What is drawn of it. A block that is flat in one direction is still seen, like a photo.
pub fn drawn(shape: Shape) -> Mesh {
    let shape = match shape {
        Shape::Block(size) => Shape::Block(size.map(|x| x.max(1e-9))),
        other => other,
    };
    model(shape).draw(0).mesh
}

/// The answer to `entity.mesh`.
pub fn answer_mesh(project: &Project, id: EntityId) -> Result<Json, Refusal> {
    let entity = project.entities.get(&id);
    let entity = entity.ok_or_else(|| Refusal::unknown(format!("there is no entity {id}")))?;
    let shape = shape_of(entity);
    let shape = shape.ok_or_else(|| Refusal::bad("it has no shape that can be read yet"))?;
    let all = counts(&model(shape)).map(|(name, json)| (name.into(), json));
    Ok(Is::Object(all.into()).into())
}

fn shape_of(entity: &Entity) -> Option<Shape> {
    Some(match &entity.body {
        Body::Box(body) => Shape::Block(*body.params.size.fixed()?),
        Body::Ball(body) => Shape::Ball(*body.params.radius.fixed()?),
        Body::Plane(body) => Shape::Plane(*body.params.size.fixed()?),
        _ => return None,
    })
}

fn number(count: usize) -> Json {
    (count as i64).write()
}

fn counts(model: &Model) -> [(&'static str, Json); 6] {
    let [least, most] = model.bounds().unwrap_or_default();
    let size = [0, 1, 2].map(|i| f64::from(most[i]) - f64::from(least[i]));
    [
        ("points", number(model.points.len())),
        ("faces", number(model.sizes.len())),
        ("triangles", number(model.triangles())),
        ("parts", number(model.parts.len())),
        ("uvs", number(model.uvs.len())),
        ("size", tidy(size).write()),
    ]
}

/// How much there is in a shape: a text for people, or one line of JSON for programs, which has
/// the same names as the answer to `entity.mesh`.
#[must_use]
pub fn mesh_info(model: &Model, json: bool) -> String {
    let [points, faces, triangles, parts, uvs, size] = counts(model);
    let all = [
        points,
        faces,
        triangles,
        parts,
        ("groups", number(model.groups.len())),
        uvs,
        ("colors", number(model.colors.len())),
        ("bones", number(model.bones.names.len())),
        ("expressions", number(model.moved.len())),
        size,
    ];
    if json {
        let all = all.map(|(name, json)| (name.into(), json));
        return line(&Is::Object(all.into()).into());
    }
    let one = |(name, json): &(&str, Json)| format!("{name}: {}", line(json));
    all.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use kino_document::{DataId, Piece, Place};
    use kino_mesh::pieces;
    use kino_session::Drag;
    use kino_store::{Memory, Parts, Store};

    use super::*;
    use crate::answer::answer;

    #[test]
    fn a_shape_is_kept_in_pieces_and_one_step_moves_a_point_and_back() {
        // Also a list that is longer than a piece, and one that begins in the middle of nowhere.
        let mut model = Model::ball(2.0, 200, 150);
        model.part = vec![1; model.sizes.len()];
        model.parts = vec!["ball".into()];
        let before = model.write().unwrap();
        let cuts = pieces(&before).unwrap();
        assert!(cuts.len() > 3, "{cuts:?}");
        let corners = cuts[0].end + 12 * model.points.len() + 4 * model.sizes.len();
        assert!(cuts.iter().any(|cut| cut.start == corners), "{cuts:?}");

        let empty = Project::default();
        let (mut store, found) = Store::open(Memory::default(), &empty).unwrap();
        let (mut project, mut history) = (found.project, found.history);
        let mut drag = Drag::default();
        let mut run = |project: &mut Project, name: &str, args: String| {
            let command = format!(r#"{{"name":"{name}","args":{args},"by":"pe_me"}}"#);
            let said = answer(project, &mut history, &mut drag, &command);
            assert!(said.starts_with(r#"{"changed""#), "{said}");
        };
        let id = DataId::new(1, [1; 10]);
        let mut put = |file: &[u8]| {
            let parts: Vec<&[u8]> = cuts.iter().map(|cut| &file[cut.clone()]).collect();
            store.put_parts(4, 4, &parts).unwrap()
        };
        let first = put(&before);
        let json = |pieces: &[Piece]| line(&pieces.to_vec().write());
        let parts = json(&first);
        let args = format!(
            r#"{{"id":"{id}","name":"Ball","mime":"application/x-kinomesh","item":4,"word":4,"parts":{parts}}}"#
        );
        run(&mut project, "data.create", args);

        model.points[77] = [9.0, 8.0, -0.0];
        let after = model.write().unwrap();
        let second = put(&after);
        let both = first.iter().zip(&second).enumerate();
        let other: Vec<_> = both.filter(|(_, (a, b))| a != b).collect();
        let [(at, (from, to))] = other[..] else {
            panic!("{other:?}")
        };
        let [from, to] = [from, to].map(|piece| line(&piece.write()));
        let args =
            format!(r#"{{"data":"{id}","swaps":[{{"index":{at},"from":{from},"to":{to}}}]}}"#);
        run(&mut project, "data.swap", args);
        let mut read = |project: &Project| {
            let (mut file, mut parts) = (Vec::new(), Parts::default());
            for piece in &project.data[&id].parts {
                file.extend_from_slice(&parts.get(store.disk(), piece).unwrap());
            }
            file
        };
        assert!(read(&project) == after);
        run(&mut project, "history.undo", "{}".into());
        assert!(read(&project) == before);
        assert!(project.place(&id.to_string()) == Some(Place::Data(id)));
    }

    #[test]
    fn a_shape_says_what_it_is_made_of() {
        let text = |model| mesh_info(&model, false);
        let block = "points: 8\nfaces: 6\ntriangles: 12\nparts: 0\ngroups: 0\nuvs: 1\ncolors: 0\n\
                     bones: 0\nexpressions: 0\nsize: [0.7,1,1]\n";
        assert_eq!(text(model(Shape::Block([0.7, 1.0, 1.0]))), block);
        let none = text(model(Shape::Ball(0.0)));
        assert!(none.starts_with("points: 0\n") && none.ends_with("size: [0,0,0]\n"));
    }
}
