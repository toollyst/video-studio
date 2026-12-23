use kino_commands::{Envelope, History, Refusal};
use kino_document::{Is, Json, Project};

use crate::outline::{object, row, text};

/// Runs a command and says what is different now, as rows of the outline, or why not. A row is
/// `null` when the record is gone.
///
/// ```json
/// {"changed":[{"list":"entities", "id":"en_…", "row":{}}], "undo":true, "redo":false}
/// {"refused":{"code":"unknownId", "say":"there is no entity en_…", "fix":"…"}}
/// ```
pub fn answer(project: &mut Project, history: &mut History, command: &str) -> String {
    let done = Envelope::read(command).and_then(|envelope| history.run(project, envelope));
    let answer = match done {
        Ok(places) => {
            let mut rows: Vec<(&str, String, Option<Json>)> = Vec::new();
            for place in places {
                let new = row(project, place);
                // A placement and its motion are one row.
                if !rows.iter().any(|row| (row.0, &row.1) == (new.0, &new.1)) {
                    rows.push(new);
                }
            }
            let changed = rows.into_iter().map(|(list, id, row)| {
                object([
                    ("list", text(list)),
                    ("id", text(id)),
                    ("row", row.unwrap_or_else(|| Is::Nothing.into())),
                ])
            });
            object([
                ("changed", Is::List(changed.collect()).into()),
                ("undo", Is::Bool(!history.done().is_empty()).into()),
                ("redo", Is::Bool(!history.undone().is_empty()).into()),
            ])
        }
        Err(refusal) => refused(refusal),
    };
    line(&answer)
}

/// Why a command was not done or a question not answered.
pub fn refused(refusal: Refusal) -> Json {
    let mut why = vec![
        ("code".into(), text(refusal.code.as_str())),
        ("say".into(), text(refusal.say)),
    ];
    why.extend(refusal.fix.map(|fix| ("fix".into(), text(fix))));
    object([("refused", Is::Object(why).into())])
}

pub fn line(answer: &Json) -> String {
    let mut out = String::new();
    answer.write_line(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use kino_commands::run_file;
    use kino_document::{Entity, EntityId, Files};

    use super::*;
    use crate::outline::outline;

    fn read(text: &str) -> Vec<(String, Json)> {
        fields(Json::read(text, 1).unwrap())
    }

    fn fields(json: Json) -> Vec<(String, Json)> {
        match json.is {
            Is::Object(all) => all,
            _ => panic!("{json:?}"),
        }
    }

    fn field(json: &Json, name: &str) -> String {
        let Is::Object(all) = &json.is else { panic!() };
        let found = all.iter().find(|(is, _)| is == name);
        found.unwrap().1.is.text().unwrap().into()
    }

    /// Does to an outline what the page does to its copy.
    fn put_in(outline: &mut [(String, Json)], answer: &str) {
        let answer = read(answer);
        assert_eq!(answer[0].0, "changed", "{answer:?}");
        let Is::List(changed) = &answer[0].1.is else {
            panic!()
        };
        for one in changed {
            let (list, id) = (field(one, "list"), field(one, "id"));
            let row = fields(one.clone()).pop().unwrap().1;
            if list == "project" {
                outline[0].1 = fields(row).pop().unwrap().1;
                continue;
            }
            let rows = outline.iter_mut().find(|(name, _)| *name == list);
            let Is::List(rows) = &mut rows.unwrap().1.is else {
                panic!()
            };
            rows.retain(|row| field(row, "id") != id);
            if row.is != Is::Nothing {
                rows.push(row);
            }
            rows.sort_by_cached_key(|row| (field(row, "order"), field(row, "id")));
        }
    }

    #[test]
    fn what_changed_is_enough_to_keep_a_copy_up_to_date() {
        let text = include_str!("../../../tests/commands/two-shots.txt");
        let files = run_file(&Files::new(), text).unwrap().files;
        let mut project = Project::open(&files).unwrap().0;
        let (scene, film) = (
            *project.scenes.keys().next().unwrap(),
            *project.films.keys().next().unwrap(),
        );
        let mut history = History::default();
        let mut copy = read(&outline(&project, &[]));
        for n in 0..1000_u64 {
            // Any number will do, as long as it jumps around.
            let dice = n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
            let id = &EntityId::new(n + 1, [9; 10]).to_string()[2..];
            let entity = project.entities.keys().nth(dice as usize % 5).unwrap();
            let shot = project.shots.keys().nth(dice as usize % 2).unwrap();
            let placements = project.placements.len().max(1);
            let placement = project.placements.keys().nth(dice as usize % placements);
            let placement = placement.map(ToString::to_string).unwrap_or_default();
            let (name, args) = match dice % 11 {
                0 => ("project.rename", format!(r#""name":"{n}""#)),
                1 => ("film.create", format!(r#""id":"fi{id}","name":"{n}""#)),
                2 => (
                    "entity.rename",
                    format!(r#""entity":"{entity}","name":"{n}""#),
                ),
                3 => (
                    "scene.create",
                    format!(r#""id":"sc{id}","name":"{n}","newLocation":"lo{id}""#),
                ),
                4 | 5 => (
                    "placement.drop",
                    format!(r#""id":"pl{id}","scene":"{scene}","entity":"{entity}""#),
                ),
                6 => (
                    "motion.setPointAt",
                    format!(
                        r#""placement":"{placement}","t":{n}000000,"p":[1,2,{n}],"take":"tk{id}","layer":"ly{id}","point":"pt{id}","start":"pt_00000000000000000000000001""#
                    ),
                ),
                7 => ("placement.delete", format!(r#""placement":"{placement}""#)),
                8 => (
                    "shot.add",
                    format!(
                        r#""id":"sh{id}","film":"{film}","scene":"{scene}","length":{n}00000000,"after":"{shot}""#
                    ),
                ),
                9 => ("history.undo", String::new()),
                _ => ("history.redo", String::new()),
            };
            let command = format!(r#"{{"name":"{name}","args":{{{args}}},"by":"pe_me"}}"#);
            let said = answer(&mut project, &mut history, &command);
            if said.starts_with(r#"{"refused""#) {
                assert!(n == 0 || name == "motion.setPointAt", "{command}{said}");
                continue;
            }
            put_in(&mut copy, &said);
            assert!(copy == read(&outline(&project, &[])), "{command}{said}");
        }
        assert!(project.placements.len() > 20 && project.shots.len() > 20);

        let entity: Entity = project.entities.values().next().unwrap().clone();
        let command = format!(
            r#"{{"name":"entity.rename","args":{{"entity":"{}","name":"\""}},"by":"pe_me"}}"#,
            entity.id
        );
        assert_eq!(
            answer(&mut project, &mut history, &command),
            format!(
                "{{\"changed\":[{{\"list\":\"entities\",\"id\":\"{0}\",\"row\":{{\"id\":\"{0}\",\"order\":\"a0\",\"name\":\"\\\"\",\"kind\":\"shape\",\"category\":\"background\"}}}}],\"undo\":true,\"redo\":false}}\n",
                entity.id
            )
        );
        assert_eq!(
            answer(
                &mut project,
                &mut history,
                r#"{"name":"history.jump","by":"pe_me"}"#
            )
            .split(r#","fix":"#)
            .next(),
            Some(r#"{"refused":{"code":"badValue","say":"there is no command \"history.jump\"""#)
        );
    }
}
