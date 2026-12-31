use std::collections::BTreeSet;

use kino_commands::{Envelope, History, Left, Refusal, Shared, calc_differs, looking_at};
use kino_document::{EntityId, Field, Files, FilmId, Is, Json, Place, PlacementId, Project};
use kino_evaluate::FilmFrames;
use kino_session::Drag;

use crate::legs::Paced;
use crate::outline::{object, row, text};
use crate::problems::count;
use crate::rows::shown_in;

/// Runs a command and says what is different now, as rows of the outline, or why not. A row is
/// `null` when the record is gone. While something is being dragged, the rows are as it looks.
///
/// ```json
/// {"changed":[{"list":"entities", "id":"en_…", "row":{}}], "undo":true, "redo":false, "problems":0}
/// {"refused":{"code":"unknownId", "say":"there is no entity en_…", "fix":"…"}}
/// ```
///
/// `film.setFormat` also says how many frames the film and its shots had and have. `shots` are
/// those with another number, and `unseen` all that have none now:
///
/// ```json
/// {"changed":[], "undo":true, "redo":false, "problems":0,
///  "frames":{"before":96, "after":120, "shots":[{"shot":"sh_…", "before":60, "after":75}],
///            "unseen":[]}}
/// ```
///
/// A command about when something is where on its path also says what is slower because of it than
/// somebody said, if there is anything:
///
/// ```json
/// {"changed":[], "undo":true, "redo":false, "problems":0,
///  "less":[{"point":"pt_…", "what":"arrive", "asked":60, "is":41.25}]}
/// ```
///
/// One about a moment that a shot shows says which shots of the film show it, when there are
/// others that do: `"shownIn":["sh_…", "sh_…"]`.
///
/// One that makes layers into others says what became of them, as `"baked":[{"layer":"ly_…", …}]`.
///
/// `placement.delete` and `entity.delete` say what looked at it, as `"targetGone":["pl_…"]`, and `scene.applySet`
/// which formulas the set was made with otherwise, as `"calcDiffers":["facing"]`. What a command
/// on a whole motion left as it was is in `left`:
///
/// ```json
/// {"left":[{"placement":"pl_…", "what":"value", "why":"it has no \"body.lens\""}]}
/// ```
pub fn answer(
    project: &mut Project,
    history: &mut History,
    drag: &mut Drag,
    command: &str,
) -> String {
    let done = Envelope::read(command).and_then(|envelope| {
        let film = film_of(&envelope);
        let frames_of = |project: &Project| FilmFrames::of(project, film?).ok();
        let before = frames_of(project);
        let paced = Paced::of(project, &envelope);
        let said = (envelope.seen_shot.is_some()).then(|| envelope.clone());
        let (mut looked, calc) = aside(project, &envelope);
        let (changed, others) = drag.run(project, history, envelope, changed)?;
        let mut all = vec![
            ("changed".into(), changed),
            ("undo".into(), Is::Bool(history.done().len() > 0).into()),
            ("redo".into(), Is::Bool(history.undone().len() > 0).into()),
            ("problems".into(), (count(project) as i64).write()),
        ];
        if others > 0 {
            all.push(("others".into(), (others as i64).write()));
        }
        if let (Some(before), Some(after)) = (before, frames_of(project)) {
            all.push(("frames".into(), frames(&before, &after)));
        }
        let less = paced.and_then(|paced| paced.less(project));
        all.extend(less.map(|less| ("less".into(), less)));
        let shown_in = said.and_then(|command| shown_in(project, &command));
        all.extend(shown_in.map(|all| ("shownIn".into(), all)));
        let baked = history.take_baked();
        if !baked.is_empty() {
            all.push(("baked".into(), Is::List(baked).into()));
        }
        looked.retain(|id| project.placements.contains_key(id));
        if !looked.is_empty() {
            let looked = looked.into_iter().map(text).collect();
            all.push(("targetGone".into(), Is::List(looked).into()));
        }
        if !calc.is_empty() {
            let calc = calc.into_iter().map(text).collect();
            all.push(("calcDiffers".into(), Is::List(calc).into()));
        }
        let left = history.take_left();
        if !left.is_empty() {
            let left = left.into_iter().map(|one| {
                let Left {
                    placement,
                    what,
                    why,
                } = one;
                object([
                    ("placement", text(placement)),
                    ("what", text(what)),
                    ("why", text(why)),
                ])
            });
            all.push(("left".into(), Is::List(left.collect()).into()));
        }
        Ok(Is::Object(all).into())
    });
    line(&done.unwrap_or_else(refused))
}

/// What a command does that one may not think of, before it is done: who looks at what goes away,
/// and the formulas with which a set was made otherwise.
fn aside(project: &Project, envelope: &Envelope) -> (Vec<PlacementId>, Vec<&'static str>) {
    let mut all = (Vec::new(), Vec::new());
    let mut look = |name: &str, args: &Json| {
        let id = |what| args.get(what).and_then(|id| id.is.text());
        match name {
            "placement.delete" => {
                let id = id("placement").and_then(PlacementId::parse);
                all.0.append(&mut looking_at(project, id.as_slice()));
            }
            "entity.delete" => {
                let id = id("entity").and_then(EntityId::parse);
                let these = project.placements.iter();
                let these = these.filter(|(_, (_, one))| Some(one.entity) == id);
                let these: Vec<_> = these.map(|(id, _)| *id).collect();
                all.0.append(&mut looking_at(project, &these));
            }
            "scene.applySet" => {
                let set = args.get("set");
                all.1
                    .extend(set.into_iter().flat_map(|set| calc_differs(project, set)));
            }
            _ => {}
        }
    };
    look(&envelope.name, &envelope.args);
    if let Some(Is::List(many)) = envelope.args.get("commands").map(|commands| &commands.is) {
        for one in many {
            let name = one.get("name").and_then(|name| name.is.text());
            if let (Some(name), Some(args)) = (name, one.get("args")) {
                look(name, args);
            }
        }
    }
    all
}

/// The film that gets another format.
fn film_of(envelope: &Envelope) -> Option<FilmId> {
    let film = envelope.args.get("film")?.is.text();
    FilmId::parse(film.filter(|_| envelope.name == "film.setFormat")?)
}

/// Both are the same shots in the same order.
fn frames(before: &FilmFrames, after: &FilmFrames) -> Json {
    let both = before.shots.iter().zip(&after.shots);
    let other = both.filter(|(before, after)| before.frames != after.frames);
    let shots = other.map(|(before, after)| {
        object([
            ("shot", text(after.shot)),
            ("before", before.frames.write()),
            ("after", after.frames.write()),
        ])
    });
    object([
        ("before", before.frames.write()),
        ("after", after.frames.write()),
        ("shots", Is::List(shots.collect()).into()),
        (
            "unseen",
            Is::List(after.unseen().map(text).collect()).into(),
        ),
    ])
}

/// The rows of the outline that are different, and how many records without a row are.
fn changed(project: &Project, places: &BTreeSet<Place>) -> (Json, usize) {
    // A placement and its motion are one row.
    let twice = |place: &&Place| match **place {
        Place::Motion(scene, id) => places.contains(&Place::Placement(scene, id)),
        _ => false,
    };
    let places = places.iter().filter(|place| !twice(place));
    let mut others = 0;
    let rows = places.filter_map(|place| {
        let Some((list, id, row)) = row(project, *place) else {
            others += 1;
            return None;
        };
        Some(object([
            ("list", text(list)),
            ("id", text(id)),
            ("row", row.unwrap_or_else(|| Is::Nothing.into())),
        ]))
    });
    let rows = Is::List(rows.collect()).into();
    (rows, others)
}

/// Why a command was not done or a question not answered.
pub fn refused(refusal: Refusal) -> Json {
    let mut why = vec![
        ("code".into(), text(refusal.code.as_str())),
        ("say".into(), text(refusal.say)),
    ];
    why.extend(refusal.fix.map(|fix| ("fix".into(), text(fix))));
    why.extend(refusal.at.map(|at| ("at".into(), text(at))));
    why.extend(refusal.shared.map(|shared| {
        let Shared {
            cameras,
            shots,
            own,
        } = *shared;
        let shared = object([
            ("cameras", cameras.write()),
            ("shots", shots.write()),
            ("own", own.write()),
        ]);
        ("shared".into(), shared)
    }));
    object([("refused", Is::Object(why).into())])
}

/// The files of a project as one text: `[{"path":"project.json", "text":"…"}]`.
#[must_use]
pub fn files_as_text(files: &Files) -> String {
    let all = files.iter().map(|(path, bytes)| {
        let inside = String::from_utf8_lossy(bytes);
        object([("path", text(path)), ("text", text(inside))])
    });
    line(&Is::List(all.collect()).into())
}

pub fn line(answer: &Json) -> String {
    let mut out = String::new();
    answer.write_line(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use kino_commands::run_file;
    use kino_document::{Entity, EntityId};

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
        let problems = answer.iter().find(|(name, _)| name == "problems").unwrap();
        let own = outline.iter_mut().find(|(name, _)| name == "problems");
        own.unwrap().1 = problems.1.clone();
        for one in changed {
            let (list, id) = (field(one, "list"), field(one, "id"));
            let row = fields(one.clone()).pop().unwrap().1;
            if list == "project" {
                for (at, one) in fields(row).into_iter().enumerate() {
                    outline[at] = one;
                }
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
    fn another_frame_rate_says_what_becomes_of_the_shots() {
        let two = include_str!("../../../tests/commands/two-shots.txt");
        // And a film of sixty frames a second, in which three shots have only one.
        let shot = |frames| {
            let length = frames * 11_760_000;
            format!("shot.add {{\"film\":\"$fast\",\"scene\":\"$set\",\"length\":{length}}}\n")
        };
        let shots = [10, 1, 1, 1].map(shot).concat();
        let fast = "fast = film.create {\"name\":\"Fast\"}\nfilm.setFormat {\"film\":\"$fast\",\"fps\":[60,1]}\n";
        let files = run_file(&Files::new(), &format!("{two}{fast}{shots}")).unwrap();
        let mut project = Project::open(&files.files).unwrap().0;
        let films: Vec<FilmId> = project.films.keys().copied().collect();
        let (mut history, mut drag) = (History::default(), Drag::default());
        let mut run = |project: &mut Project, name: &str, args: &str| {
            let command = format!(r#"{{"name":"{name}","args":{{{args}}},"by":"pe_me"}}"#);
            Json::read(&answer(project, &mut history, &mut drag, &command), 1).unwrap()
        };
        let args = |film: FilmId, fps: &str| format!(r#""film":"{film}","fps":[{fps}]"#);

        let said = run(&mut project, "film.setFormat", &args(films[0], "30,1"));
        assert_eq!(
            line(said.get("frames").unwrap()).trim_end(),
            r#"{"before":96,"after":120,"shots":[{"shot":"sh_01kdvdna0pe00800000000000p","before":60,"after":75},{"shot":"sh_01kdvdna0qe00800000000000q","before":36,"after":45}],"unseen":[]}"#
        );
        // Asked again, nothing is another number any more.
        let again = run(&mut project, "film.setFormat", &args(films[0], "30,1"));
        let none = r#"{"before":120,"after":120,"shots":[],"unseen":[]}"#;
        assert_eq!(line(again.get("frames").unwrap()).trim_end(), none);

        let said = run(&mut project, "film.setFormat", &args(films[1], "24,1"));
        let all = FilmFrames::of(&project, films[1]).unwrap();
        let unseen: Vec<Json> = all.unseen().map(text).collect();
        assert!(!unseen.is_empty());
        assert_eq!(
            said.get("frames").unwrap().get("unseen").unwrap().is,
            Is::List(unseen)
        );
        for shot in &all.shots {
            let exact = project.shots[&shot.shot].1.length.seconds() * 24.0;
            assert!((shot.frames as f64 - exact).abs() <= 1.0);
        }

        // Nobody waits for it elsewhere.
        assert!(
            run(&mut project, "history.undo", "")
                .get("frames")
                .is_none()
        );
        let inside = format!(
            r#""name":"b","commands":[{{"name":"film.setFormat","args":{{{}}}}}]"#,
            args(films[0], "24,1")
        );
        let said = run(&mut project, "batch", &inside);
        assert!(said.get("changed").is_some() && said.get("frames").is_none());
        let gone = run(
            &mut project,
            "film.setFormat",
            &args(FilmId::default(), "24,1"),
        );
        assert!(gone.get("refused").is_some());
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
        let (mut history, mut drag, mut held) = (History::default(), Drag::default(), false);
        let mut copy = read(&line(&outline(&project, &[])));
        let mut done: BTreeMap<String, usize> = BTreeMap::new();
        for n in 0..2000_u64 {
            // Any number will do, as long as it jumps around.
            let dice = n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
            let id = &EntityId::new(n + 1, [9; 10]).to_string()[2..];
            let entity = project.entities.keys().nth(dice as usize % 5).unwrap();
            let shot = project.shots.keys().nth(dice as usize % 2).unwrap();
            let placements = project.placements.len().max(1);
            let placement = project.placements.keys().nth(dice as usize % placements);
            let placement = placement.map(ToString::to_string).unwrap_or_default();
            let (name, args) = match dice % 14 {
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
                9 => (
                    "placement.move",
                    format!(r#""placement":"{placement}","p":[{n},0,0]"#),
                ),
                10 => ("history.undo", String::new()),
                11 => ("history.redo", String::new()),
                12 => {
                    let all = history.done().chain(history.undone());
                    let step = all.rev().map(|entry| entry.step).nth(dice as usize % 20);
                    ("history.goTo", format!(r#""step":{}"#, step.unwrap_or(0)))
                }
                _ => (
                    "history.undoThis",
                    format!(r#""records":["{entity}","{placement}"]"#),
                ),
            };
            let commands = match (dice / 14) % 8 {
                0 | 1 if !name.starts_with("history.") => vec![
                    ("drag.begin", format!(r#""name":"{name}""#)),
                    ("drag.update", format!(r#""args":{{{args}}}"#)),
                ],
                2 if held => vec![("drag.commit", String::new())],
                3 if held => vec![("drag.cancel", String::new())],
                _ => vec![(name, args)],
            };
            for (name, args) in commands {
                held = held && !["drag.commit", "drag.cancel"].contains(&name);
                held |= name == "drag.update";
                let command = format!(r#"{{"name":"{name}","args":{{{args}}},"by":"pe_me"}}"#);
                let mut said = answer(&mut project, &mut history, &mut drag, &command);
                if said.starts_with(r#"{"refused""#) {
                    if name != "drag.commit" {
                        continue;
                    }
                    let cancel = r#"{"name":"drag.cancel","by":"pe_me"}"#;
                    said = answer(&mut project, &mut history, &mut drag, cancel);
                }
                put_in(&mut copy, &said);
                let looks = drag.look(&mut project, |project, _| line(&outline(project, &[])));
                assert!(copy == read(&looks), "{command}{said}");
                *done.entry(name.into()).or_default() += 1;
            }
        }
        assert!(
            done.len() == 17 && done.values().all(|n| *n > 20),
            "{done:?}"
        );
        assert!(project.placements.len() > 20 && project.shots.len() > 20);

        drag = Drag::default();
        let entity: Entity = project.entities.values().next().unwrap().clone();
        let command = format!(
            r#"{{"name":"entity.rename","args":{{"entity":"{}","name":"\""}},"by":"pe_me"}}"#,
            entity.id
        );
        assert_eq!(
            answer(&mut project, &mut history, &mut drag, &command),
            format!(
                "{{\"changed\":[{{\"list\":\"entities\",\"id\":\"{0}\",\"row\":{{\"id\":\"{0}\",\"order\":\"a0\",\"name\":\"\\\"\",\"kind\":\"shape\",\"category\":\"background\",\"cruise\":null,\"speed\":1,\"color\":null,\"camera\":null,\"parts\":[{{\"part\":\"main\",\"name\":\"\",\"kind\":\"shape\",\"on\":true,\"parent\":null,\"p\":[0,0,0],\"q\":[0,0,0,1],\"turn\":{{\"e\":[0,0,0],\"order\":\"YXZ\"}},\"s\":[1,1,1],\"material\":\"main\",\"body\":{{\"shape\":\"plane\",\"size\":[40,40],\"origin\":\"middle\"}},\"color\":null}}]}}}}],\"undo\":true,\"redo\":false,\"problems\":0}}\n",
                entity.id
            )
        );
        assert_eq!(
            answer(
                &mut project,
                &mut history,
                &mut drag,
                r#"{"name":"history.jump","by":"pe_me"}"#
            )
            .split(r#","fix":"#)
            .next(),
            Some(r#"{"refused":{"code":"badValue","say":"there is no command \"history.jump\"""#)
        );
    }
}
