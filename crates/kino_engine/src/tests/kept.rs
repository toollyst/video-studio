//! What is kept between two pictures never changes one, whatever happens to the project.

use kino_commands::{Envelope, History, run_file};
use kino_document::{
    Change, Field, Files, Parent, Place, PlacementId, Project, Rule, SceneId, Step,
};
use kino_evaluate::{DOWN, FilmFrames, Kept, above, evaluate_film, evaluate_scene};
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_session::Drag;

use crate::tests::here::random::{envelope, some_command};
use crate::tests::here::{Dice, some_place};

/// The two shots, and so many more of the box. Some go along with another one, look at one, or
/// have a path.
fn some_project(dice: &mut Dice, more: usize) -> Project {
    let text = include_str!("../../../../tests/commands/two-shots.txt");
    let files = run_file(&Files::new(), text).unwrap().files;
    let mut project = Project::open(&files).unwrap().0;
    let mut history = History::default();
    let mut run = |project: &mut Project, name: &str, args: &str| {
        let envelope = Envelope::read(&envelope(project, name, args)).unwrap();
        history.run(project, envelope).is_ok()
    };
    let (scene, entity) = {
        let (scene, is) = project.placements.values().nth(1).unwrap();
        (*scene, is.entity)
    };
    for _ in 0..more {
        let (id, p) = (dice.id("pl"), some_place(dice));
        let args = format!(r#"{{"id":{id},"scene":"{scene}","entity":"{entity}","p":{p:?}}}"#);
        assert!(run(&mut project, "placement.drop", &args));
        let all: Vec<PlacementId> = project.placements.keys().copied().collect();
        let other = dice.pick(&all).unwrap();
        // Going along with itself is refused.
        let args = format!(r#"{{"placement":{id},"parent":"{other}"}}"#);
        let along = dice.below(2) == 0 && run(&mut project, "placement.setParent", &args);
        let [take, layer, point, start] = ["tk", "ly", "pt", "pt"].map(|kind| dice.id(kind));
        let ids = format!(r#""take":{take},"layer":{layer}"#);
        if dice.below(2) == 0 {
            let (t, p) = (2 * FLICKS_PER_SECOND, some_place(dice));
            let more = format!(r#""point":{point},"start":{start}"#);
            let args = format!(r#"{{"placement":{id},"t":{t},"p":{p:?},{ids},{more}}}"#);
            assert!(run(&mut project, "motion.setPointAt", &args));
        }
        if !along || dice.below(2) == 0 {
            let args = format!(r#"{{"placement":{id},"kind":"at","target":"{other}",{ids}}}"#);
            run(&mut project, "motion.setFacing", &args);
        }
        // After another one, and then with something else or nothing.
        for (from, more) in [
            ("", ""),
            (r#","fromHere":true,"t":1058400000"#, r#","blend":7056000"#),
        ] {
            if dice.below(12) == 0 {
                let other = dice.pick(&all).unwrap();
                let side = ["", "back", "left"][dice.below(3)];
                let when = ["late", "early", "exact"][dice.below(3)];
                let how = format!(r#""side":"{side}","distance":2,"when":"{when}","soft":0.1"#);
                let args =
                    format!(r#"{{"placement":{id},"target":"{other}",{how},{ids}{from}{more}}}"#);
                run(&mut project, "camera.follow", &args);
            }
        }
        // Around one axis, over what is there or by itself.
        for (axis, v) in [("x", 400.0), ("y", 35.0)] {
            if dice.below(3) == 0 {
                let t = dice.below(4) as i64 * FLICKS_PER_SECOND;
                let key = format!(r#""of":{id},"field":"turn.{axis}","t":{t},"v":{v}"#);
                let args = format!(r#"{{{key},{ids}}}"#);
                run(&mut project, "motion.setValueKey", &args);
            }
        }
        // Half of another turn on top of that, or so much more.
        if dice.below(3) == 0 {
            let half = dice.id("ly");
            let on = format!(r#""placement":{id},"layer":{half}"#);
            let mode = ["over", r#"add","addBy":"layer"#, r#"add","addBy":"axes"#][dice.below(3)];
            let args = format!(r#"{{{on},"mode":"{mode}","take":{take}}}"#);
            assert!(run(&mut project, "layer.add", &args));
            let args = format!(r#"{{{on},"weight":0.5}}"#);
            assert!(run(&mut project, "layer.set", &args));
            for (t, v) in [(0, -50.0), (4 * FLICKS_PER_SECOND, 700.0)] {
                let key = format!(r#""of":{id},"field":"turn.z","t":{t},"v":{v}"#);
                let args = format!(r#"{{{key},"into":{half}}}"#);
                assert!(run(&mut project, "motion.setValueKey", &args));
            }
        }
    }
    project
}

/// Every number to its last bit, with what is kept and with nothing.
fn is_the_same(kept: &mut Kept, project: &Project, dice: &mut Dice, why: &str) {
    for _ in 0..3 {
        let t = Time::from_flicks(dice.below(5000) as i64 * FLICKS_PER_SECOND / 1000);
        let Some(scene) = dice.pick(&project.scenes.keys().copied().collect::<Vec<_>>()) else {
            return;
        };
        let all = project
            .placements
            .iter()
            .filter(|(_, (at, _))| *at == scene);
        let camera = dice.pick(&all.map(|(id, _)| *id).collect::<Vec<_>>());
        let is = kept.evaluate_scene(project, scene, camera, t);
        let new = evaluate_scene(project, scene, camera, t);
        assert_eq!(format!("{is:?}"), format!("{new:?}"), "{why}");
        // That looks at many moments, so it takes long.
        if dice.below(64) == 0 {
            let is = above(kept, project, scene, DOWN, 1.5);
            let new = above(&mut Kept::default(), project, scene, DOWN, 1.5);
            assert_eq!(is, new, "{why}");
        }
        let Some(one) = camera else { continue };
        let is = kept.whereabouts(project, one, t);
        let new = kino_evaluate::whereabouts(project, one, t);
        assert_eq!(format!("{is:?}"), format!("{new:?}"), "{why}");
    }
}

/// Makes a ring that no command would, and takes it away again.
fn in_a_ring(project: &mut Project, dice: &mut Dice, look: &mut dyn FnMut(&Project, &mut Dice)) {
    let all: Vec<_> = project
        .placements
        .iter()
        .map(|(id, (scene, _))| (*scene, *id))
        .collect();
    let Some((scene, id)): Option<(SceneId, PlacementId)> = dice.pick(&all) else {
        return;
    };
    let itself = Parent {
        placement: id,
        ..Parent::default()
    };
    let change = Change::Set {
        at: Place::Placement(scene, id),
        path: vec![Step::Field("parent")],
        to: Some(itself.write()),
    };
    let back = project.apply(change).unwrap();
    look(project, dice);
    project.check();
    assert!(project.broken().iter().any(|one| one.rule == Rule::Cycle));
    look(project, dice);
    project.apply(back).unwrap();
    look(project, dice);
    project.check();
    look(project, dice);
}

#[test]
fn what_is_kept_never_changes_an_answer() {
    let mut dice = Dice(9);
    let (mut kept, mut done, mut rounds) = (Kept::default(), [0; 5], 0);
    while done.iter().sum::<usize>() < 2000 {
        // Without this only little is left at some time.
        let mut project = some_project(&mut dice, 14);
        let (mut history, mut drag, mut other) = (History::default(), Drag::default(), None);
        for _ in 0..100 {
            rounds += 1;
            let what = dice.below(8);
            let mut run = |project: &mut Project, name: &str, args: &str| {
                let envelope = Envelope::read(&envelope(project, name, args)).unwrap();
                drag.run(project, &mut history, envelope, |_, _| ()).is_ok()
            };
            let why = match what {
                0 => {
                    let name = ["history.undo", "history.redo"][dice.below(2)];
                    done[0] += usize::from(run(&mut project, name, "{}"));
                    name.into()
                }
                1 | 2 => {
                    // A hand that holds something: it is seen while that is so.
                    let all: Vec<_> = project.placements.keys().copied().collect();
                    let Some(id) = dice.pick(&all) else { break };
                    run(&mut project, "drag.begin", r#"{"name":"placement.move"}"#);
                    for _ in 0..3 {
                        let p = some_place(&mut dice);
                        let args = format!(r#"{{"args":{{"placement":"{id}","p":{p:?}}}}}"#);
                        run(&mut project, "drag.update", &args);
                    }
                    let seen = std::cell::RefCell::new((&mut kept, &mut dice));
                    drag.look(&mut project, |project, _| {
                        let (kept, dice) = &mut *seen.borrow_mut();
                        is_the_same(kept, project, dice, "held");
                    });
                    let end = ["drag.commit", "drag.cancel"][what - 1];
                    let mut run = |name: &str| {
                        let envelope = Envelope::read(&envelope(&project, name, "{}")).unwrap();
                        drag.run(&mut project, &mut history, envelope, |_, _| ())
                            .is_ok()
                    };
                    done[1] += usize::from(run(end));
                    end.into()
                }
                3 if dice.below(4) == 0 => {
                    in_a_ring(&mut project, &mut dice, &mut |project, dice| {
                        is_the_same(&mut kept, project, dice, "ring");
                    });
                    done[2] += 1;
                    "ring".into()
                }
                4 => {
                    // Two that began as one go their own ways.
                    match other.take() {
                        Some(was) => other = Some(std::mem::replace(&mut project, was)),
                        None => other = Some(project.clone()),
                    }
                    history = History::default();
                    done[3] += 1;
                    "another one".into()
                }
                _ => {
                    let Some((name, args)) = some_command(&project, &mut dice) else {
                        continue;
                    };
                    done[4] += usize::from(run(&mut project, name, &args));
                    format!("{name} {args}")
                }
            };
            is_the_same(&mut kept, &project, &mut dice, &why);
            if let Some(other) = &other {
                is_the_same(&mut kept, other, &mut dice, &why);
            }
        }
    }
    assert!(done.iter().all(|count| *count > 50), "{done:?} of {rounds}");
}

#[test]
fn those_that_look_at_each_other_do_in_any_order_of_pictures() {
    let mut dice = Dice(3);
    let run = |project: &mut Project, name: &str, args: &str| {
        let envelope = Envelope::read(&envelope(project, name, args)).unwrap();
        let done = History::default().run(project, envelope);
        done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
    };
    for count in [2, 4] {
        let text = include_str!("../../../../tests/commands/two-shots.txt");
        let files = run_file(&Files::new(), text).unwrap().files;
        let mut project = Project::open(&files).unwrap().0;
        let all: Vec<PlacementId> = project.placements.keys().copied().collect();
        // The box moves, the first camera is on it, and all look at the next one.
        let args = format!(r#"{{"placement":"{}","parent":"{}"}}"#, all[3], all[1]);
        run(&mut project, "placement.setParent", &args);
        let those = [all[2], all[3], all[4], all[1]];
        for (n, one) in those[..count].iter().enumerate() {
            let next = those[(n + 1) % count];
            let args = format!(
                r#"{{"placement":"{one}","kind":"at","target":"{next}","take":{},"layer":{}}}"#,
                dice.id("tk"),
                dice.id("ly")
            );
            run(&mut project, "motion.setFacing", &args);
        }
        let frames = FilmFrames::of(&project, *project.films.keys().next().unwrap()).unwrap();
        let one = |kept: &mut Kept, n| {
            let is = kept.evaluate_film(&project, &frames, n, 0.0).unwrap();
            assert!(is.at.left_out.is_empty(), "{:?}", is.at.left_out);
            format!("{:?}", is.at)
        };
        let mut kept = Kept::default();
        let row: Vec<String> = (0..60).map(|n| one(&mut kept, n)).collect();
        assert!(row.windows(2).any(|two| two[0] != two[1]));
        for _ in 0..300 {
            let n = dice.below(60);
            assert_eq!(one(&mut kept, n as i64), row[n], "{n}");
            assert_eq!(one(&mut Kept::default(), n as i64), row[n], "{n}");
        }
        let alone = evaluate_film(&project, &frames, 7, 0.0).unwrap();
        assert_eq!(format!("{:?}", alone.at), row[7]);
    }
}
