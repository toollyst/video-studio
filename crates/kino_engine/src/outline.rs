use kino_document::{Is, Json, Order, Project, Remark};

/// What the lists on the page show. The records stand in their order, and equal ones by id:
///
/// ```json
/// {"name":"", "entities":[{"id":"", "name":"", "kind":"", "category":""}],
///  "scenes":[{"id":"", "name":"", "number":""}],
///  "films":[{"id":"", "name":"", "shots":[{"id":"", "number":"", "kind":"", "length":0}]}],
///  "notices":[{"file":"", "line":1, "say":""}]}
/// ```
pub fn outline(project: &Project, remarks: &[Remark]) -> String {
    let entities = project.entities.iter().map(|(id, entity)| {
        let fields = object([
            ("id", text(id)),
            ("name", text(&entity.name)),
            ("kind", text(&entity.kind)),
            ("category", text(&entity.category)),
        ]);
        (&entity.order, fields)
    });
    let scenes = project.scenes.iter().map(|(id, scene)| {
        let fields = object([
            ("id", text(id)),
            ("name", text(&scene.name)),
            ("number", text(&scene.number)),
        ]);
        (&scene.order, fields)
    });
    let films = project.films.iter().map(|(id, film)| {
        let shots = project.shots.iter().filter(|(_, (film, _))| film == id);
        let shots = shots.map(|(id, (_, shot))| {
            let fields = object([
                ("id", text(id)),
                ("number", text(&shot.number)),
                ("kind", text(&shot.kind)),
                ("length", number(shot.length.flicks())),
            ]);
            (&shot.order, fields)
        });
        let fields = object([
            ("id", text(id)),
            ("name", text(&film.name)),
            ("shots", in_order(shots.collect())),
        ]);
        (&film.order, fields)
    });
    let notices = remarks.iter().map(|remark| {
        object([
            ("file", text(&remark.file)),
            ("line", number(remark.line)),
            ("say", text(&remark.say)),
        ])
    });
    let all = object([
        ("name", text(&project.settings.name)),
        ("entities", in_order(entities.collect())),
        ("scenes", in_order(scenes.collect())),
        ("films", in_order(films.collect())),
        ("notices", Is::List(notices.collect()).into()),
    ]);
    let mut out = String::new();
    all.write_line(&mut out);
    out
}

/// They come by id, and equal ones stay that way.
fn in_order(mut all: Vec<(&Order, Json)>) -> Json {
    all.sort_by_key(|(order, _)| *order);
    Is::List(all.into_iter().map(|(_, one)| one).collect()).into()
}

fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Is::Object(fields.map(|(name, value)| (name.into(), value)).into()).into()
}

fn text(text: impl ToString) -> Json {
    Is::Text(text.to_string()).into()
}

fn number(number: impl ToString) -> Json {
    Is::Number(number.to_string()).into()
}
