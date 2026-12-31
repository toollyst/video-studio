//! What a shape is made of.

use kino_commands::{Refusal, bodies, part_of, tidy};
use kino_document::{EntityId, Field, Is, Json, Project};
use kino_evaluate::Shape;
use kino_mesh::Model;

use crate::answer::line;
use crate::outline::{object, or_nothing, text};

/// The answer to `entity.mesh`.
pub fn answer_mesh(project: &Project, id: EntityId, part: Option<&str>) -> Result<Json, Refusal> {
    let entity = project.entities.get(&id);
    let entity = entity.ok_or_else(|| Refusal::unknown(format!("there is no entity {id}")))?;
    let mut all = entity.bodies();
    let found = match part {
        Some(name) => Some(part_of(entity, Some(name))?),
        None => all.find(|(_, part)| part.body.origin().is_some()),
    };
    let shape = found.and_then(|(_, part)| Shape::written(&part.body));
    let shape = shape.ok_or_else(|| Refusal::bad("it has no shape that can be read yet"))?;
    let all = counts(&shape.model()).map(|(name, json)| (name.into(), json));
    Ok(Is::Object(all.into()).into())
}

/// The answer to `entity.bodies`.
///
/// ```json
/// {"all":[{"kind":"light", "shape":"sun",
///          "values":[{"name":"params.power", "is":100000, "keys":true}]}]}
/// ```
pub fn answer_bodies() -> Json {
    let value = |(name, is, keys): (String, Json, bool)| {
        object([("name", text(name)), ("is", is), ("keys", keys.write())])
    };
    let all = bodies().into_iter().map(|(kind, shape, body)| {
        let values = body.values().into_iter().map(value).collect();
        object([
            ("kind", text(kind)),
            ("shape", or_nothing(shape)),
            ("values", Is::List(values).into()),
        ])
    });
    object([("all", Is::List(all.collect()).into())])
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
        assert_eq!(text(Shape::block([0.7, 1.0, 1.0]).model()), block);
        let none = text(Shape::block([0.0; 3]).model());
        assert!(none.starts_with("points: 0\n") && none.ends_with("size: [0,0,0]\n"));
    }
}
