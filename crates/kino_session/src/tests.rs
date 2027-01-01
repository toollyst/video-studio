use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use kino_commands::{About, Code, Envelope, History, Kind, Refusal, Shape, about, names, run_file};
use kino_document::{Files, Place, Project, RowId};
use kino_math::FLICKS_PER_SECOND;

use crate::Drag;

// The tests here need only a part of it.
#[allow(dead_code)]
#[path = "../../kino_commands/src/tests/random.rs"]
pub mod random;
use random::{Dice, envelope, some_args};

const TWO_SHOTS: &str = include_str!("../../../tests/commands/two-shots.txt");

thread_local! {
    /// How often a command was run just to look at what it does.
    pub static RAN: Cell<usize> = const { Cell::new(0) };
}

struct World {
    project: Project,
    history: History,
    drag: Drag,
}

impl World {
    fn new() -> Self {
        let files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        Self {
            project: Project::open(&files).unwrap().0,
            history: History::default(),
            drag: Drag::default(),
        }
    }

    fn run(&mut self, name: &str, args: &str) -> Result<BTreeSet<Place>, Refusal> {
        let text = envelope(&self.project, name, args);
        let envelope = Envelope::read(&text)?;
        self.drag
            .run(&mut self.project, &mut self.history, envelope, |_, all| {
                all.clone()
            })
    }

    fn steps(&self) -> (usize, usize) {
        (self.history.done().len(), self.history.undone().len())
    }
}

/// These write a motion anew and look whether it would be the same, which takes long, and minutes
/// when the motion lasts for hours.
const ANEW: [&str; 4] = [
    "layer.convert",
    "layer.mergeDown",
    "motion.toAxes",
    "motion.toPath",
];

/// How long the longest motion is, in flicks.
fn lasts(project: &Project) -> i64 {
    let takes = project.motions.values().flat_map(|motion| &motion.takes);
    let long = takes.map(|take| (take.range[1].flicks()).saturating_sub(take.range[0].flicks()));
    long.max().unwrap_or(0)
}

#[test]
fn everything_can_be_taken_back_and_done_again() {
    everything_and_back(11);
}

/// The same with other commands in another order, at the same time as the first one.
#[test]
fn everything_else_can_be_taken_back_and_done_again() {
    everything_and_back(15);
}

/// And twice more: four short ones are done sooner than one that is as long.
#[test]
fn everything_in_a_third_order_can_be_taken_back_and_done_again() {
    everything_and_back(13);
}

#[test]
fn everything_in_a_fourth_order_can_be_taken_back_and_done_again() {
    everything_and_back(14);
}

/// So many rounds there are for each command.
const ROUNDS: usize = 200;

fn everything_and_back(seed: u64) {
    let mut world = World::new();
    let first = world.project.to_files();
    let mut dice = Dice(seed);
    let mut done = [0; 7];
    let mut commands: BTreeMap<&str, usize> = BTreeMap::new();
    let all: Vec<&About> = about().filter(|one| one.kind == Kind::Command).collect();
    // Each has as many rounds, however many commands there are.
    for round in 0..all.len() * ROUNDS {
        if round % ROUNDS == 0 {
            let again = Project::open(&world.project.to_files()).unwrap().0;
            assert!(again == world.project, "{round}");
        }
        let of = dice.pick(&all).unwrap();
        let name = of.name;
        // They have a third of the rounds.
        let anew = ANEW.contains(&name);
        if anew && (dice.below(3) > 0 || lasts(&world.project) > 120 * FLICKS_PER_SECOND) {
            continue;
        }
        let mut motions = world.project.motions.values();
        let mut rows = world.project.rows.keys();
        let first: &[&str] = match name {
            // There are hardly ever two on each other.
            "layer.mergeDown" if motions.all(|is| is.layers().len() < 2) => &["layer.add"; 2],
            // Hours that change with time are gone as soon as one says them without a moment.
            "scene.deleteHour" => &["scene.setHour"; 3],
            // Nor is there any sound.
            _ if name.ends_with("Clip") && rows.all(|id| !matches!(id, RowId::Sound(_))) => {
                &["audio.addTrack", "audio.addClip", "audio.addClip"]
            }
            // Nor anything that is made of others.
            "placement.ungroup" | "placement.setInside" => &["entity.groupFrom"],
            _ => &[],
        };
        for first in first {
            let add = all.iter().find(|one| one.name == *first).unwrap();
            let more = some_args(add, &world.project, &mut dice, 0);
            _ = more.map(|more| world.run(add.name, &more));
        }
        let Some(args) = some_args(of, &world.project, &mut dice, 0) else {
            // It needs something that was deleted.
            _ = world.run("history.undo", "{}");
            continue;
        };
        let what = dice.below(16).saturating_sub(9);
        let ok = match what {
            // Something is dragged to and fro.
            1 | 2 => {
                let begin = format!(r#"{{"name":"{name}"}}"#);
                world.run("drag.begin", &begin).unwrap();
                let before = world.steps().0;
                let mut updates = 0;
                for _ in 0..1 + dice.below(5) {
                    let other = some_args(of, &world.project, &mut dice, 0);
                    let args = other.unwrap_or_else(|| args.clone());
                    let update = format!(r#"{{"args":{args}}}"#);
                    updates += usize::from(world.run("drag.update", &update).is_ok());
                }
                let end = ["drag.commit", "drag.cancel"][what - 1];
                world.run(end, "{}").unwrap();
                let more = world.steps().0 - before;
                assert!(more <= 1 && (what == 1 || more == 0));
                updates > 0
            }
            3 => world.run("history.undo", "{}").is_ok(),
            4 => world.run("history.redo", "{}").is_ok(),
            5 => {
                let all: Vec<_> = world.history.done().chain(world.history.undone()).collect();
                let near = world.steps().0.saturating_sub(dice.below(10));
                let step = all.get(near).map_or(0, |entry| entry.step);
                let args = format!(r#"{{"step":{step}}}"#);
                world.run("history.goTo", &args).is_ok()
            }
            6 => {
                let ids: Vec<_> = world.project.placements.keys().collect();
                let id = dice.pick(&ids).map(ToString::to_string);
                let id = id.unwrap_or_default();
                let args = format!(r#"{{"records":["{id}"]}}"#);
                world.run("history.undoThis", &args).is_ok()
            }
            _ => {
                // What does not go together is refused, so it is thrown again.
                let (mut ok, mut last) = (world.run(name, &args).is_ok(), args);
                for _ in 0..if anew { 3 } else { 30 } {
                    let again = some_args(of, &world.project, &mut dice, 0);
                    // The same again is refused again.
                    let Some(args) = again.filter(|again| !ok && *again != last) else {
                        break;
                    };
                    (ok, last) = (world.run(name, &args).is_ok(), args);
                }
                *commands.entry(name).or_default() += usize::from(ok);
                ok
            }
        };
        done[what] += usize::from(ok);
    }
    assert!(done.iter().all(|count| *count > 20), "{done:?}");
    assert_eq!(commands.len(), all.len());
    let enough = |name| if ANEW.contains(name) { 2 } else { 8 };
    let often = commands.iter().all(|(name, count)| *count > enough(name));
    assert!(often, "{commands:?}");
    while world.steps().1 > 0 {
        world.run("history.redo", "{}").unwrap();
    }
    let (last, (steps, _)) = (world.project.to_files(), world.steps());
    for _ in 0..steps {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == first);
    for _ in 0..steps {
        world.run("history.redo", "{}").unwrap();
    }
    assert!(world.project.to_files() == last);
}

#[test]
fn a_drag_is_one_step_or_none() {
    let mut world = World::new();
    let id = *world.project.placements.keys().nth(1).unwrap();
    let to = |x: f64| format!(r#"{{"placement":"{id}","p":[{x},0,0]}}"#);
    world.run("placement.move", &to(-1.0)).unwrap();
    world.run("placement.move", &to(-2.0)).unwrap();
    world.run("history.undo", "{}").unwrap();
    let (before, steps) = (world.project.to_files(), world.steps());
    assert_eq!(steps, (1, 1));
    let seen = |world: &mut World| {
        let World { project, drag, .. } = world;
        drag.look(project, |project, _| {
            project.placements[&id].1.at.p.fixed().unwrap()[0]
        })
    };
    let begin = r#"{"name":"placement.move"}"#;
    let drag = |world: &mut World| {
        world.run("drag.begin", begin).unwrap();
        for n in 1..=500 {
            let x = f64::from(n) / 8.0;
            let update = format!(r#"{{"args":{}}}"#, to(x));
            let places = world.run("drag.update", &update).unwrap();
            assert_eq!(places.len(), 2, "itself and its path");
            assert_eq!(seen(world), x);
            assert!(world.project.to_files() == before);
            assert_eq!(world.steps(), steps);
        }
    };

    drag(&mut world);
    // What cannot be done leaves what was shown before.
    let wrong = world.run("drag.update", r#"{"args":{"p":[1,2,3]}}"#);
    assert_eq!(wrong.unwrap_err().code, Code::BadValue);
    assert_eq!(seen(&mut world), 62.5);
    assert_eq!(world.run("drag.cancel", "{}").unwrap().len(), 2);
    assert_eq!(seen(&mut world), -1.0);
    assert!(world.project.to_files() == before);
    assert_eq!(world.steps(), steps);
    assert_eq!(world.run("drag.cancel", "{}"), Ok(BTreeSet::new()));

    // Let go without having moved, or where it was.
    world.run("drag.begin", begin).unwrap();
    assert_eq!(world.run("drag.commit", "{}"), Ok(BTreeSet::new()));
    world.run("drag.begin", begin).unwrap();
    for x in [5.0, -1.0] {
        let update = format!(r#"{{"args":{}}}"#, to(x));
        world.run("drag.update", &update).unwrap();
    }
    world.run("drag.commit", "{}").unwrap();
    assert!(world.project.to_files() == before);
    assert_eq!(world.steps(), steps);

    // It goes away while it is held. The commit is refused, and then the page hears about it.
    world.run("drag.begin", begin).unwrap();
    let update = format!(r#"{{"args":{}}}"#, to(3.0));
    world.run("drag.update", &update).unwrap();
    world.project.placements.remove(&id);
    let without = world.project.to_files();
    let refusal = world.run("drag.commit", "{}").unwrap_err();
    assert_eq!(refusal.code, Code::UnknownId);
    assert!(world.project.to_files() == without);
    assert_eq!(world.steps(), steps);
    assert_eq!(world.run("drag.cancel", "{}").unwrap().len(), 2);
    for (name, args) in [("drag.commit", "{}"), ("drag.update", r#"{"args":{}}"#)] {
        assert_eq!(world.run(name, args).unwrap_err().code, Code::BadValue);
    }
    for name in ["placement.fly", "history.undo", "drag.begin"] {
        let begin = world.run("drag.begin", &format!(r#"{{"name":"{name}"}}"#));
        assert_eq!(begin.unwrap_err().code, Code::BadValue);
    }

    // One step is one look, however much is in it.
    let many = format!(r#"{{"name":"placement.move","args":{}}},"#, to(1.0)).repeat(1000);
    let many = many.trim_end_matches(',');
    world.run("drag.begin", r#"{"name":"batch"}"#).unwrap();
    RAN.set(0);
    let update = format!(r#"{{"args":{{"name":"Move","commands":[{many}]}}}}"#);
    assert!(world.run("drag.update", &update).is_err(), "it is gone");
    world.project = Project::open(&before).unwrap().0;
    assert_eq!(world.run("drag.update", &update).unwrap().len(), 2);
    assert_eq!(RAN.get(), 2);
    assert_eq!(world.run("drag.cancel", "{}").unwrap().len(), 2);

    // The same as the last place in one command.
    drag(&mut world);
    world.run("drag.commit", "{}").unwrap();
    assert_eq!(world.steps(), (steps.0 + 1, 0));
    let mut other = World::new();
    other.run("placement.move", &to(-1.0)).unwrap();
    other.run("placement.move", &to(62.5)).unwrap();
    assert!(world.project.to_files() == other.project.to_files());
}
