//! Questions about a project. They change nothing and leave no step to take back.

use kino_commands::others::{FramesOf, WhereIs};
use kino_commands::{Args, History, Refusal};
use kino_document::{Field, Files, Is, Json, Placement, PlacementId, Project, Remark};
use kino_evaluate::whereabouts;
use kino_math::Time;
use kino_session::Play;

use crate::answer::{line, refused};
use crate::engine::play;
use crate::film;
use crate::outline::{object, outline, text};

/// What is not in a picture because it could not be calculated, and why.
pub type LeftOut = Vec<(PlacementId, String)>;

/// What can be asked about besides the project itself.
pub struct Around<'a> {
    pub history: &'a History,
    /// What was found when the project was opened.
    pub remarks: &'a [Remark],
    /// The name of the graphics card and the longest side of a picture.
    pub card: &'a dyn Fn() -> (String, u32),
    pub play: &'a Play,
}

/// Answers a question. Lengths are in metres, `facing` has length 1, `speed` is in metres per
/// second and `t` in flicks.
///
/// ```json
/// {"name":"where", "args":{"placement":"pl_…", "t":1411200000}}
/// {"p":[0,0.7,2], "facing":[0.98,0,-0.2], "speed":5.265}
/// {"refused":{"code":"unknownId", "say":"there is no placement pl_…"}}
///
/// {"name":"film.frames", "args":{"film":"fi_…"}}
/// {"fps":[24,1], "length":1764000000, "frames":60,
///  "shots":[{"shot":"sh_…", "start":0, "first":0, "frames":60}]}
///
/// {"name":"engine.card"}
/// {"name":"…", "side":8192}
/// ```
///
/// `side` is how many points a picture can have on its longer side. The answer to
/// `project.outline` is in `outline.rs`, that to `play.state` in `engine/play.rs`, and
/// `kino_commands::History::ask` has those about what was done.
pub fn ask(project: &Project, around: &Around, question: &str) -> String {
    line(&answer(project, around, question).unwrap_or_else(refused))
}

fn answer(project: &Project, around: &Around, question: &str) -> Result<Json, Refusal> {
    let (name, args) = read(question)?;
    match name.as_str() {
        "where" => answer_where(project, &WhereIs::read(args)?),
        "film.frames" => film::answer_frames(project, FramesOf::read(args)?.film),
        "history.list" | "history.size" => around.history.ask(&name, args),
        "project.outline" => {
            args.end()?;
            Ok(outline(project, around.remarks))
        }
        "play.state" => {
            args.end()?;
            Ok(play::state(around.play, None))
        }
        "engine.card" => {
            args.end()?;
            let (name, side) = (around.card)();
            Ok(object([("name", text(name)), ("side", side.write())]))
        }
        _ => {
            let there = "where, film.frames, history.list, history.size, project.outline, \
                         play.state, engine.card";
            let why = format!("there is no question \"{name}\", only {there}");
            Err(Refusal::bad(why))
        }
    }
}

/// The name in `{"name":"…", "args":{}}`, and what comes with it.
pub fn read(text: &str) -> Result<(String, Args), Refusal> {
    let mut all = Args::new(Json::read(text, 1)?)?;
    let name = all.take("name")?;
    let args = all.raw("args");
    let args = Args::new(args.unwrap_or_else(|| Is::Object(Vec::new()).into()))?;
    all.end()?;
    Ok((name, args))
}

fn answer_where(project: &Project, args: &WhereIs) -> Result<Json, Refusal> {
    let (id, time) = (args.placement, args.t);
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
    let all = project.placements.iter();
    let all = all.filter(|(_, (_, placement))| is_called(project, placement, which));
    let all = all.map(|(id, _)| *id).collect();
    the_only(all, which, "nothing in a scene is called")
}

/// Whether this is its label, or the name of its entity.
pub fn is_called(project: &Project, placement: &Placement, which: &str) -> bool {
    let entity = project.entities.get(&placement.entity);
    placement.label.as_deref() == Some(which) || entity.is_some_and(|it| it.name == which)
}

/// The one that is called `which`. `none` begins what is said when there is none.
pub fn the_only<T: Copy + ToString>(all: Vec<T>, which: &str, none: &str) -> Result<T, String> {
    match all[..] {
        [] => Err(format!("{none} \"{which}\"")),
        [id] => Ok(id),
        _ => {
            let all: Vec<String> = all.iter().map(ToString::to_string).collect();
            let all = all.join(", ");
            Err(format!("several are called \"{which}\": {all}"))
        }
    }
}

/// `[{"placement":"pl_…", "say":"its lens …"}]`
pub fn left_out_rows(all: &LeftOut) -> Json {
    let all = all
        .iter()
        .map(|(id, say)| object([("placement", text(id)), ("say", text(say))]));
    Is::List(all.collect()).into()
}

#[cfg(test)]
mod tests {
    use kino_commands::run_file;
    use kino_document::{Motion, TakeId};
    use kino_session::Drag;

    use super::*;
    use crate::answer::answer;

    fn ask(project: &Project, history: &History, question: &str) -> String {
        let around = Around {
            history,
            remarks: &[],
            card: &|| ("card".into(), 8192),
            play: &Play::default(),
        };
        super::ask(project, &around, question)
    }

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
    fn the_frames_of_a_film_can_be_asked_for() {
        let mut project = two_shots();
        let film = *project.films.keys().next().unwrap();
        let ask_for = |film| format!(r#"{{"name":"film.frames","args":{{"film":"{film}"}}}}"#);
        let expected = concat!(
            r#"{"fps":[24,1],"length":2822400000,"frames":96,"shots":["#,
            r#"{"shot":"sh_01kdvdna0pe00800000000000p","start":0,"first":0,"frames":60},"#,
            r#"{"shot":"sh_01kdvdna0qe00800000000000q","start":1764000000,"first":60,"frames":36}]}"#,
        );
        assert_eq!(
            ask(&project, &History::default(), &ask_for(film)).trim_end(),
            expected
        );
        let said = ask(
            &project,
            &History::default(),
            &ask_for(kino_document::FilmId::default()),
        );
        assert!(
            said.contains(r#""unknownId","say":"there is no film fi_0"#),
            "{said}"
        );
        project.films.values_mut().next().unwrap().fps = [0, 1];
        let said = ask(&project, &History::default(), &ask_for(film));
        assert!(
            said.contains(r#""badValue","say":"a film cannot have 0 frames"#),
            "{said}"
        );
    }

    #[test]
    fn what_is_in_a_project_and_the_card_can_be_asked_for() {
        let project = two_shots();
        let ask = |question: &str| ask(&project, &History::default(), question);
        let outline = ask(r#"{"name":"project.outline"}"#);
        for part in [
            r#"{"name":"Two shots","shotNumbers":"tens","entities":[{"id":"en_01kdvdna04e008000000000004","order":"a0","name":"Floor","kind":"shape","category":"background","body":{"shape":"plane","size":[40,40]},"color":null},"#,
            r#""category":"camera","body":{"lens":50,"sensor":[36,20.25]},"color":null}],"#,
            r#""films":[{"id":"fi_01kdvdna01e008000000000001","order":"a0","name":"Film","size":[1920,1080],"fps":[24,1],"startTimecode":"00:00:00:00"}]"#,
            r#""length":1058400000,"name":"","note":"","off":false}],"placements":["#,
            r#""label":null,"p":[-10,0.7,0],"q":[0,0,0,1],"s":[1,1,1],"moves":true,"pinned":false},"#,
            r#""label":null,"p":[12,2,7],"q":[0,0.5,0,0.8660254037844386],"s":[1,1,1],"moves":false,"pinned":false}],"notices":[]}"#,
        ] {
            assert!(outline.contains(part), "{part} {outline}");
        }
        let card = ask(r#"{"name":"engine.card"}"#);
        assert_eq!(card.trim_end(), r#"{"name":"card","side":8192}"#);
        for name in ["project.outline", "engine.card"] {
            let said = ask(&format!(r#"{{"name":"{name}","args":{{"of":1}}}}"#));
            let expected = r#"{"refused":{"code":"badValue","say":"\"of\" is not known"#;
            assert!(said.starts_with(expected), "{said}");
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
