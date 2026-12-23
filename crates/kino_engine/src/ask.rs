//! Questions about a project. They change nothing and leave no step to take back.

use kino_commands::{Args, History, Refusal};
use kino_document::{Entity, Field, Files, Is, Json, PlacementId, Project};
use kino_evaluate::whereabouts;
use kino_math::Time;

use crate::answer::{line, refused};
use crate::outline::{object, text};

/// What is not in a picture because it could not be calculated, and why.
pub type LeftOut = Vec<(PlacementId, String)>;

/// Answers a question. Lengths are in metres, `facing` has length 1, `speed` is in metres per
/// second and `t` in flicks.
///
/// ```json
/// {"name":"where", "args":{"placement":"pl_…", "t":1411200000}}
/// {"p":[0,0.7,2], "facing":[0.98,0,-0.2], "speed":5.265}
/// {"refused":{"code":"unknownId", "say":"there is no placement pl_…"}}
/// ```
///
/// `kino_commands::History::ask` has those about what was done.
pub fn ask(project: &Project, history: &History, question: &str) -> String {
    line(&answer(project, history, question).unwrap_or_else(refused))
}

fn answer(project: &Project, history: &History, question: &str) -> Result<Json, Refusal> {
    let mut all = Args::new(Json::read(question, 1)?)?;
    let name: String = all.take("name")?;
    let args = all.raw("args");
    let mut args = Args::new(args.unwrap_or_else(|| Is::Object(Vec::new()).into()))?;
    all.end()?;
    match name.as_str() {
        "where" => {}
        "history.list" | "history.size" => return history.ask(&name, args),
        _ => {
            let there = "where, history.list, history.size";
            let why = format!("there is no question \"{name}\", only {there}");
            return Err(Refusal::bad(why));
        }
    }
    let (id, time) = (args.take("placement")?, args.take("t")?);
    args.end()?;
    if !project.placements.contains_key(&id) {
        return Err(Refusal::unknown(format!("there is no placement {id}")));
    }
    let [p, facing, speed] = place(project, id, time).map_err(Refusal::bad)?;
    Ok(object([("p", p), ("facing", facing), ("speed", speed)]))
}

fn place(project: &Project, id: PlacementId, time: Time) -> Result<[Json; 3], String> {
    let is = whereabouts(project, id, time)?;
    Ok([is.p.write(), is.facing.write(), is.speed.write()])
}

/// Where one placement of a project is at these moments, one line of JSON for each. `which` is
/// its id, its label, or the name of its entity. Needs no graphics card.
///
/// # Errors
/// When the project cannot be read, not exactly one placement is called that, or it cannot be
/// calculated.
pub fn where_is(files: &Files, which: &str, times: &[Time]) -> Result<String, String> {
    let project = Project::open(files).map_err(|remark| remark.to_string())?.0;
    let id = find(&project, which)?;
    let lines = times.iter().map(|time| {
        let [p, facing, speed] = place(&project, id, *time)?;
        let t = time.write();
        let fields = [("t", t), ("p", p), ("facing", facing), ("speed", speed)];
        Ok(line(&object(fields)))
    });
    lines.collect()
}

fn find(project: &Project, which: &str) -> Result<PlacementId, String> {
    if let Some(id) = PlacementId::parse(which) {
        let there = project.placements.contains_key(&id);
        return there
            .then_some(id)
            .ok_or_else(|| format!("there is no placement {id}"));
    }
    let name = |entity: &Entity| entity.name == which;
    let all = project.placements.iter().filter(|(_, (_, placement))| {
        placement.label.as_deref() == Some(which)
            || project.entities.get(&placement.entity).is_some_and(name)
    });
    let all: Vec<PlacementId> = all.map(|(id, _)| *id).collect();
    match all[..] {
        [] => Err(format!("nothing in a scene is called \"{which}\"")),
        [id] => Ok(id),
        _ => {
            let all: Vec<String> = all.iter().map(ToString::to_string).collect();
            let all = all.join(", ");
            Err(format!("several are called \"{which}\": {all}"))
        }
    }
}

/// `[{"placement":"pl_…", "say":"its lens …"}]`
#[must_use]
pub fn left_out(all: &LeftOut) -> String {
    let all = all
        .iter()
        .map(|(id, say)| object([("placement", text(id)), ("say", text(say))]));
    line(&Is::List(all.collect()).into())
}

#[cfg(test)]
mod tests {
    use kino_commands::run_file;
    use kino_document::{Motion, TakeId};
    use kino_session::Drag;

    use super::*;
    use crate::answer::answer;

    const TWO_SHOTS: &str = include_str!("../../../tests/commands/two-shots.txt");

    fn two_shots() -> Project {
        let files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        Project::open(&files).unwrap().0
    }

    #[test]
    fn the_path_that_is_changed_is_the_one_that_is_seen() {
        let mut two_shots = two_shots();
        let moving = two_shots.motions.values_mut().next().unwrap();
        let id = moving.placement;
        // Two takes, with two layers made by hand in each and something calculated on top.
        let hand = moving.takes[0].layers[0].clone();
        let mut calculated = hand.clone();
        calculated.from = "rule".into();
        moving.takes[0].layers = vec![hand.clone(), hand, calculated];
        let mut second = moving.takes[0].clone();
        second.id = TakeId::new(1, [1; 10]);
        moving.takes.push(second.clone());

        // The second take is the active one, none is, and one that is not there.
        let gone = TakeId::new(2, [2; 10]);
        for (active, number) in [(Some(second.id), 1), (None, 0), (Some(gone), 0)] {
            let mut project = two_shots.clone();
            let motion =
                |project: &Project| -> Motion { project.motions.values().next().unwrap().clone() };
            project.motions.values_mut().next().unwrap().active = active;
            let before = motion(&project);
            let command = format!(
                r#"{{"name":"motion.setPointAt","by":"pe_me","args":{{"placement":"{id}","t":705600000,"p":[3,4,5],"point":"pt_00000000000000000000000009"}}}}"#
            );
            let said = answer(
                &mut project,
                &mut History::default(),
                &mut Drag::default(),
                &command,
            );
            assert!(said.starts_with(r#"{"changed":[{"#), "{said}");
            let mut after = motion(&project);
            assert_ne!(
                after.takes[number].layers[1],
                before.takes[number].layers[1]
            );
            after.takes[number].layers[1] = before.takes[number].layers[1].clone();
            assert_eq!(after, before);

            let question =
                format!(r#"{{"name":"where","args":{{"placement":"{id}","t":705600000}}}}"#);
            let is = ask(&project, &History::default(), &question);
            assert!(is.starts_with(r#"{"p":[3,4,5],"facing":["#), "{is}");
        }
    }

    #[test]
    fn a_question_that_cannot_be_answered_says_why() {
        let mut project = two_shots();
        let id = *project.placements.keys().nth(1).unwrap();
        let entity = project.placements[&id].1.entity;
        let where_ = |args: &str| format!(r#"{{"name":"where","args":{{{args}}}}}"#);
        let none = PlacementId::default();
        for (question, expected) in [
            ("where?".into(), r#"badValue","say":"expected value"#),
            (
                r#"{"name":"why"}"#.into(),
                r#"badValue","say":"there is no question \"why\""#,
            ),
            (
                r#"{"name":"where"}"#.into(),
                r#"badValue","say":"\"placement\" is missing"#,
            ),
            (
                where_(&format!(r#""placement":"{id}""#)),
                r#"badValue","say":"\"t\" is missing"#,
            ),
            (
                where_(&format!(r#""placement":"{id}","t":0.5"#)),
                r#"badValue","say":"\"t\" should be"#,
            ),
            (
                where_(&format!(r#""placement":"{id}","t":0,"of":1"#)),
                r#"badValue","say":"\"of\" is not known"#,
            ),
            (
                where_(&format!(r#""placement":"{none}","t":0"#)),
                r#"unknownId","say":"there is no placement pl_"#,
            ),
        ] {
            let said = ask(&project, &History::default(), &question);
            let begin = r#"{"refused":{"code":""#.to_string() + expected;
            assert!(said.starts_with(&begin), "{said}");
        }
        project.entities.remove(&entity);
        let said = ask(
            &project,
            &History::default(),
            &where_(&format!(r#""placement":"{id}","t":0"#)),
        );
        let expected = r#"{"refused":{"code":"badValue","say":"its entity is not there"}}"#;
        assert_eq!(said.trim_end(), expected);
    }
}
