//! "In this second, here": what a hand does to a project, and what it leaves alone.

use std::cell::RefCell;

use kino_commands::{About, History, Shape, about, names, run_file};
use kino_document::{Files, Is, Json, Motion, PlacementId, Point, PointId, Project, Span, Speed};
use kino_evaluate::{
    FilmFrames, FilmMoment, evaluate_film, evaluate_scene, passes_at, scene_time, way_of,
    whereabouts,
};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};
use kino_session::{Drag, Play};

use crate::answer::{answer, line};
use crate::ask::{Around, ask};
use crate::outline::outline;

const SECOND: i64 = FLICKS_PER_SECOND;
/// By their place among the placements.
const FLOOR: usize = 0;
pub const BOX: usize = 1;
pub const BALL: usize = 2;
pub const CAMERA: usize = 3;
const OTHER: usize = 4;

// The tests here need only a part of it.
#[allow(dead_code)]
#[path = "../../../kino_commands/src/tests/random.rs"]
pub mod random;
pub use random::Dice;

pub fn between(dice: &mut Dice, from: f64, to: f64) -> f64 {
    from + (to - from) * dice.below(1 << 30) as f64 / f64::from(1 << 30)
}

pub fn some_place(dice: &mut Dice) -> [f64; 3] {
    [0; 3].map(|_| between(dice, -9.0, 9.0))
}

/// The points of the first path there is.
pub fn points_of(project: &mut Project) -> &mut Vec<Point> {
    let motion = project.motions.values_mut().next().unwrap();
    let position = motion.takes[0].layers[0].position.as_mut().unwrap();
    &mut position.path.as_mut().unwrap().points
}

pub struct World {
    pub project: Project,
    pub history: History,
    drag: Drag,
}

impl World {
    /// Two shots of one scene. The first one shows it up to 2.5 seconds, and the second one is
    /// on screen when something is done.
    pub fn new() -> Self {
        let text = include_str!("../../../../tests/commands/two-shots.txt");
        let files = run_file(&Files::new(), text).unwrap().files;
        Self {
            project: Project::open(&files).unwrap().0,
            history: History::default(),
            drag: Drag::default(),
        }
    }
    pub fn id(&self, number: usize) -> PlacementId {
        *self.project.placements.keys().nth(number).unwrap()
    }
    /// What the second shot shows of the scene.
    fn runs(&mut self, spans: &[(i64, Speed, Option<i64>)], skip: i64) {
        let span = |(u, rate, t): &(i64, Speed, Option<i64>)| Span {
            u: Time::from_flicks(*u),
            rate: *rate,
            t: t.map(Time::from_flicks),
            ..Span::default()
        };
        let shot = &mut self.project.shots.values_mut().nth(1).unwrap().1;
        shot.time = spans.iter().map(span).collect();
        shot.skip = Time::from_flicks(skip);
    }
    fn frames(&self) -> FilmFrames {
        FilmFrames::of(&self.project, *self.project.films.keys().next().unwrap()).unwrap()
    }
    fn film(&self, n: i64) -> FilmMoment {
        evaluate_film(&self.project, &self.frames(), n, 0.0).unwrap()
    }
    /// When picture `k` of the second shot is, or somewhere in between.
    fn when(&self, k: f64) -> Time {
        let rate = self.frames().rate;
        let in_shot = rate.start_of(0).flicks() + rate.share(k).flicks();
        let shot = self.project.shots.values().nth(1).unwrap();
        scene_time(&shot.1, Time::from_flicks(in_shot))
    }
    /// Gives it a path of these moments in flicks, and places.
    pub fn path(&mut self, number: usize, points: &[(Option<i64>, [f64; 3])]) {
        let id = self.id(number);
        let scene = self.project.placements[&id].0;
        self.project.motions.remove(&(scene, id));
        self.project.placements.get_mut(&id).unwrap().1.moves = !points.is_empty();
        if points.is_empty() {
            return;
        }
        let points = points.iter().enumerate().map(|(at, (t, p))| {
            let t = t.map_or("null".into(), |t| t.to_string());
            format!(r#"{{"id":"pt_{at:026}","p":{p:?},"t":{t}}}"#)
        });
        let points = points.collect::<Vec<_>>().join(",");
        let along = ["", r#","facing":{"along":{}}"#][usize::from(number != CAMERA)];
        let zero = "0".repeat(26);
        let motion = format!(
            r#"{{"placement":"{id}","takes":[{{"id":"tk_{zero}","range":[0,0],"layers":[{{"id":"ly_{zero}","position":{{"path":{{"points":[{points}]}}}}{along}}}]}}]}}"#
        );
        let motion = Json::read(&motion, 1).unwrap().to().unwrap();
        self.project.motions.insert((scene, id), motion);
    }
    pub fn points(&self, number: usize) -> Vec<Point> {
        let id = self.id(number);
        let scene = self.project.placements[&id].0;
        let path = |motion: &Motion| {
            let position = motion.takes[0].layers[0].position.as_ref()?;
            Some(position.path.as_ref()?.points.clone())
        };
        let motion = self.project.motions.get(&(scene, id));
        motion.and_then(path).unwrap_or_default()
    }
    pub fn run(&mut self, name: &str, args: &str) -> Json {
        self.run_in(Some(1), name, args)
    }
    /// With this shot on screen.
    pub fn run_in(&mut self, shot: Option<usize>, name: &str, args: &str) -> Json {
        let shot = shot.and_then(|at| self.project.shots.keys().nth(at));
        let seen = shot.map_or(String::new(), |shot| format!(r#","seenShot":"{shot}""#));
        let text = format!(r#"{{"name":"{name}","args":{args},"by":"pe_me"{seen}}}"#);
        let Self {
            project,
            history,
            drag,
        } = self;
        Json::read(&answer(project, history, drag, &text), 1).unwrap()
    }
    /// It says no with this code, and changes nothing.
    fn refused(&mut self, shot: Option<usize>, name: &str, args: &str, code: &str) {
        let before = self.project.to_files();
        let said = self.run_in(shot, name, args);
        let why = said.get("refused").and_then(|why| why.get("code"));
        assert_eq!(why.unwrap().is.text(), Some(code), "{args}");
        assert!(self.project.to_files() == before);
    }
    /// "Now it is here", in picture `k` of the second shot. New ids come from `seed`.
    fn here(&mut self, number: usize, k: i64, p: [f64; 3], seed: usize) {
        let args = self.at(number, k, p, seed);
        let said = self.run("motion.setPointAt", &args);
        assert!(said.get("changed").is_some(), "{}", line(&said));
    }
    fn at(&self, number: usize, k: i64, p: [f64; 3], seed: usize) -> String {
        let frames = self.frames();
        let t = frames.rate.start_of(frames.shots[1].first + k).flicks();
        let id = |kind| format!("{kind}{seed:025}");
        let [take, layer, point, start] = ["tk_1", "ly_1", "pt_1", "pt_2"].map(id);
        let ids =
            format!(r#""take":"{take}","layer":"{layer}","point":"{point}","start":"{start}""#);
        let id = self.id(number);
        format!(r#"{{"placement":"{id}","T":{t},"p":{p:?},{ids}}}"#)
    }
    pub fn ask(&mut self, name: &str, args: &str) -> Json {
        let [said] = self.told([(name, args.into())]);
        Json::read(&said, 1).unwrap()
    }
    /// The answers to some questions, as the texts that they are.
    fn told<const N: usize>(&mut self, all: [(&str, String); N]) -> [String; N] {
        let around = Around {
            history: &History::default(),
            remarks: &[],
            lines: &crate::problems::Lines::default(),
            wrong: &|_| Vec::new(),
            card: &|| (String::new(), 1, false),
            play: &Play::default(),
            views: &|_| Is::Nothing.into(),
            passes: &Vec::new,
            picture: &|_| crate::engine::pictures::State::default(),
            kept: &RefCell::default(),
        };
        let all = all.map(|(name, args)| format!(r#"{{"name":"{name}","args":{args}}}"#));
        self.drag.look(&mut self.project, |project, _| {
            all.each_ref().map(|one| ask(project, &around, one))
        })
    }
    /// What the editor goes by to choose a command.
    fn moves(&self) -> Vec<bool> {
        let outline = outline(&self.project, &[]);
        let Some(Is::List(rows)) = outline.get("placements").map(|rows| &rows.is) else {
            panic!("{}", line(&outline))
        };
        let moves = rows
            .iter()
            .map(|row| row.get("moves").unwrap().is == Is::Bool(true));
        moves.collect()
    }
    pub fn place(&self, number: usize, t: Time) -> [f64; 3] {
        whereabouts(&self.project, self.id(number), t).unwrap().p
    }
}

/// Every number with its last bit.
fn bits(is: &impl std::fmt::Debug) -> String {
    format!("{is:?}")
}

/// One of four ways to stand still when the second shot begins at `s`. The last one is to rest
/// up to `until`.
fn standing(world: &mut World, dice: &mut Dice, number: usize, way: usize, [s, until]: [i64; 2]) {
    let step = |dice: &mut Dice| SECOND / 10 + dice.below(SECOND as usize) as i64;
    let mut points = Vec::new();
    let mut t = s - 4 * SECOND - dice.below(SECOND as usize) as i64;
    let last = some_place(dice);
    if way > 1 {
        for p in [some_place(dice), some_place(dice), last] {
            points.extend([(Some(t), p), (None, some_place(dice))]);
            t += step(dice);
        }
        // Nothing may bend what comes after the last one.
        points.pop();
    }
    if way == 3 {
        points.push((Some(until), last));
    }
    if way % 2 == 1 {
        t = s.max(until) + SECOND + step(dice);
        for _ in 0..3 {
            points.push((Some(t), some_place(dice)));
            t += step(dice);
        }
    }
    world.path(number, &points);
}

#[test]
fn what_stood_when_the_shot_began_stood_there_and_no_shot_before_looks_different() {
    let mut dice = Dice(1);
    let speeds = [Speed(1, 1), Speed(1, 3), Speed(-1, 1), Speed(1, 1)];
    for round in 0..1000 {
        let mut world = World::new();
        let begins = 5 * SECOND / 2 + dice.below(SECOND as usize) as i64;
        let skip = i64::from(round % 4 == 3) * dice.below(SECOND as usize) as i64;
        world.runs(&[(0, speeds[round % 4], Some(begins))], skip);
        let s = world.when(0.0);
        let number = [BOX, CAMERA][round / 16 % 2];
        let (mut k, way) = (1 + dice.below(35) as i64, round / 4 % 4);
        let backwards = round % 4 == 2;
        let until = match backwards {
            true => s.flicks() + SECOND / 2,
            // Then the end of the rest is what is moved.
            false => world.when(k as f64).flicks(),
        };
        standing(&mut world, &mut dice, number, way, [s.flicks(), until]);
        let films = |world: &World| (0..60).map(|n| bits(&world.film(n))).collect::<Vec<_>>();
        let before = (world.place(number, s), films(&world));
        // The end of a path that is seen backwards may be moved itself, and then it stood there.
        while (backwards || way != 3)
            && world.points(number).iter().any(|point| {
                let far = |t: Time| t.flicks().abs_diff(world.when(k as f64).flicks());
                point.t.is_some_and(|t| far(t) < SECOND as u64 / 40)
            })
        {
            k += 1;
        }
        for seed in 0..4 {
            let to = some_place(&mut dice);
            world.here(number, k, to, seed);
            assert_eq!(bits(&world.place(number, s)), bits(&before.0), "{round}");
            let there = world.place(number, world.when(k as f64));
            assert!(
                length(subtract(there, to)) < 1e-5,
                "{round} {there:?} {to:?}"
            );
        }
        // Backwards the second shot shows a part of what the first one does.
        assert!(backwards || films(&world) == before.1, "{round}");
    }
}

/// The shot begins before the own time of the box does, and its path then too.
#[test]
fn a_path_from_before_its_own_time_turns_nothing_in_the_shot_before() {
    let mut world = World::new();
    world.path(BOX, &[(Some(20 * SECOND), [3.0, 0.0, 0.0])]);
    let (id, shift) = (world.id(BOX), 5 * SECOND);
    let clock = format!(r#"{{"placement":"{id}","shift":{shift}}}"#);
    assert!(world.run("clock.set", &clock).get("changed").is_some());
    let films = |world: &World| (0..60).map(|n| bits(&world.film(n))).collect::<Vec<_>>();
    let before = films(&world);
    world.here(BOX, 30, [6.0, 0.0, 0.0], 0);
    assert!(world.points(BOX)[0].t < Some(Time::default()));
    assert!(films(&world) == before);
}

#[test]
fn what_is_less_than_half_a_frame_away_is_the_same_point() {
    for fps in [[24, 1], [30000, 1001]] {
        for speed in [Speed(1, 1), Speed(1, 3), Speed(4, 1)] {
            for (off, more) in [(-0.6, 1), (-0.4, 0), (0.0, 0), (0.4, 0), (0.6, 1)] {
                let mut world = World::new();
                world.project.films.values_mut().next().unwrap().fps = fps;
                world.runs(&[(0, speed, Some(5 * SECOND / 2))], 0);
                let [s, t] = [0.0, 20.0 + off].map(|k| Some(world.when(k).flicks()));
                let end = Some(world.when(40.0).flicks());
                world.path(BOX, &[(s, [0.0; 3]), (t, [1.0; 3]), (end, [9.0; 3])]);
                let before = world.points(BOX);
                world.here(BOX, 20, [2.0, 3.0, 4.0], 0);
                let mut after = world.points(BOX);
                assert_eq!(after.len(), before.len() + more, "{fps:?} {speed:?} {off}");
                if more == 0 {
                    assert_eq!(after[1].p, [2.0, 3.0, 4.0]);
                    after[1].p = before[1].p;
                    assert_eq!(after, before);
                }
            }
        }
    }
}

#[test]
fn while_the_scene_stands_still_there_is_one_point() {
    let mut world = World::new();
    let spans = [
        (0, Speed(1, 1), Some(5 * SECOND / 2)),
        (SECOND / 2, Speed(0, 1), None),
    ];
    world.runs(&spans, 0);
    let first = world.frames().shots[1].first;
    let still = [5, 11, 12, 20, 35].map(|k| world.film(first + k).still);
    assert_eq!(still, [false, false, true, true, true]);
    world.here(BALL, 14, [1.0; 3], 0);
    let before = world.points(BALL);
    world.here(BALL, 30, [2.0; 3], 1);
    let after = world.points(BALL);
    assert_eq!((before.len(), after.len()), (2, 2));
    assert_eq!((after[1].id, after[1].p), (before[1].id, [2.0; 3]));
}

/// Moves all five by the same way: what `moves` in picture `k`, and all of the path otherwise.
fn together(world: &World, moves: &[bool], k: i64, by: [f64; 3]) -> String {
    let one = |number: usize| {
        let to = |from: [f64; 3]| [0, 1, 2].map(|i| from[i] + by[i]);
        let id = world.id(number);
        if !moves[number] {
            let at = world.project.placements[&id].1.at.p.fixed().unwrap();
            let args = format!(r#"{{"placement":"{id}","p":{:?}}}"#, to(*at));
            return format!(r#"{{"name":"placement.move","args":{args}}}"#);
        }
        let now = world.place(number, world.when(k as f64));
        let args = world.at(number, k, to(now), number);
        format!(r#"{{"name":"motion.setPointAt","args":{args}}}"#)
    };
    let all = [FLOOR, BOX, BALL, CAMERA, OTHER].map(one).join(",");
    format!(r#"{{"name":"Move","commands":[{all}]}}"#)
}

#[test]
fn several_go_the_same_way_in_one_step_and_are_seen_before_it_is_done() {
    let mut world = World::new();
    world.path(
        BALL,
        &[(Some(SECOND), [1.0; 3]), (Some(5 * SECOND), [2.0; 3])],
    );
    let all: Vec<String> = (0..5).map(|n| format!("\"{}\"", world.id(n))).collect();
    let (k, by) = (13, [1.25, -0.5, 3.0]);
    let t = world.when(k as f64);
    let ids = all.join(",");
    let where_ = format!(r#"{{"placements":[{ids}],"t":{}}}"#, t.flicks());
    let paths = format!(r#"{{"placements":[{ids}]}}"#);
    let look = |world: &mut World| {
        let n = world.frames().shots[1].first + k;
        let picture = world.drag.look(&mut world.project, |project, _| {
            let film = *project.films.keys().next().unwrap();
            let frames = FilmFrames::of(project, film).unwrap();
            (
                bits(&evaluate_film(project, &frames, n, 0.0)),
                line(&outline(project, &[])),
            )
        });
        (
            picture,
            world.ask("where", &where_),
            world.ask("motion.path", &paths),
        )
    };
    for whole in [false, true] {
        let (files, first) = (world.project.to_files(), look(&mut world));
        let from = [0, 1, 2, 3, 4].map(|number| world.place(number, t));
        let steps = world.history.done().len();
        let moves = if whole { vec![false; 5] } else { world.moves() };
        let update = format!(r#"{{"args":{}}}"#, together(&world, &moves, k, by));
        for end in ["drag.cancel", "drag.commit"] {
            world.run("drag.begin", r#"{"name":"batch"}"#);
            assert!(world.run("drag.update", &update).get("changed").is_some());
            let seen = look(&mut world);
            assert!(seen != first && world.project.to_files() == files);
            world.run(end, "{}");
            let expected = if end == "drag.commit" { &seen } else { &first };
            assert!(look(&mut world) == *expected, "{end}");
        }
        for (number, from) in from.into_iter().enumerate() {
            let way = subtract(world.place(number, t), from);
            assert!(length(subtract(way, by)) < 1e-6, "{number} {way:?}");
        }
        assert_eq!(world.history.done().len(), steps + 1);
        world.run("history.undo", "{}");
        assert!(world.project.to_files() == files);
        world.run("history.redo", "{}");
    }
}

#[test]
fn a_new_point_comes_between_the_bends_that_are_before_and_after_it() {
    let bends = [[4.0, 0.0, 3.0], [9.0, 1.0, -2.0], [15.0, 0.0, 4.0]];
    let mut points = vec![(Some(0), [0.0; 3])];
    points.extend(bends.map(|p| (None, p)));
    points.push((Some(4 * SECOND), [20.0, 0.0, 0.0]));
    let mut world = World::new();
    world.path(BALL, &points);
    // When it comes by a bend, by going through all of the way.
    let times = (0..=4000).map(|i| Time::from_flicks(SECOND / 1000 * i));
    let way: Vec<_> = times.map(|t| (t, world.place(BALL, t))).collect();
    let passes = bends.map(|bend| {
        let far = |p: [f64; 3]| length(subtract(p, bend));
        way.iter()
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .unwrap()
            .0
    });
    for i in 1..=100 {
        let t = Time::from_flicks(4 * SECOND / 101 * i);
        let mut world = World::new();
        world.path(BALL, &points);
        let (p, id) = (world.place(BALL, t), world.id(BALL));
        let args = format!(
            r#"{{"placement":"{id}","t":{},"p":{p:?},"point":"pt_00000000000000000000009999"}}"#,
            t.flicks()
        );
        world.run("motion.setPointAt", &args);
        let after = world.points(BALL);
        let at = after.iter().position(|point| point.t == Some(t)).unwrap();
        let before = passes.iter().filter(|pass| **pass < t).count();
        assert_eq!((after.len(), at), (6, before + 1), "{i}");
    }
}

#[test]
fn what_cannot_be_done_leaves_every_byte_and_a_point_gets_a_name() {
    let mut world = World::new();
    let before = world.project.to_files();
    let (id, none, no_point) = (world.id(BOX), PlacementId::default(), PointId::default());
    // Nothing else is wrong with any of these.
    let ids = [
        "take\":\"tk",
        "layer\":\"ly",
        "point\":\"pt",
        "start\":\"pt",
    ];
    let ids = (6..).zip(ids).map(|(n, id)| format!("\"{id}_{n:026}\""));
    let ids = ids.collect::<Vec<_>>().join(",");
    let at = |id, when: &str| format!(r#"{{"placement":"{id}",{when}"p":[1,2,3],{ids}}}"#);
    let named = |id, point| format!(r#"{{"placement":"{id}","point":"{point}","name":"a"}}"#);
    let (set, set_name) = ("motion.setPointAt", "motion.setPointName");
    let (film, both) = (at(id, r#""T":0,"#), at(id, r#""T":0,"t":0,"#));
    world.refused(Some(1), set, &both, "badValue");
    world.refused(Some(1), set, &at(id, ""), "badValue");
    world.refused(Some(1), set, &at(none, r#""T":0,"#), "unknownId");
    world.refused(None, set, &film, "badValue");
    world.refused(None, set_name, &named(none, no_point), "unknownId");
    world.refused(None, set_name, &named(id, no_point), "unknownId");
    // The shot on screen is off, or its film has no frames.
    let off = |world: &mut World, is| world.project.shots.values_mut().nth(1).unwrap().1.off = is;
    off(&mut world, true);
    world.refused(Some(1), set, &film, "badValue");
    off(&mut world, false);
    let fps = |world: &mut World, is| world.project.films.values_mut().next().unwrap().fps = is;
    fps(&mut world, [0, 1]);
    world.refused(Some(1), set, &film, "badValue");
    world.refused(Some(1), set, &at(id, r#""t":0,"#), "badValue");
    fps(&mut world, [24, 1]);

    let point = world.points(BOX)[1].id;
    for (name, is) in [("교차로", r#""교차로""#), ("", "null")] {
        let named = named(id, point).replace(r#""a""#, &format!("\"{name}\""));
        world.run("motion.setPointName", &named);
        let paths = format!(r#"{{"placements":["{id}","{none}"]}}"#);
        let said = line(&world.ask("motion.path", &paths));
        assert!(
            said.contains(&format!(r#""{point}","name":{is},"#)),
            "{said}"
        );
        assert!(said.contains(r#"{"refused":{"code":"unknownId""#), "{said}");
        assert_eq!(
            world.points(BOX)[1].name.as_deref(),
            (!name.is_empty()).then_some(name)
        );
    }
    assert!(world.project.to_files() == before);
    assert_eq!(world.moves(), [false, true, false, false, false]);
    world.path(BOX, &[(None, [0.0; 3]), (None, [1.0; 3])]);
    assert_eq!(world.moves(), [false; 5], "nothing says when");
}

#[test]
fn a_drag_belongs_to_the_shot_it_began_in() {
    let times = |begin: usize, end: Option<usize>| {
        let mut world = World::new();
        // This is in the same second of the scene in both shots, and only where they begin is
        // different.
        let update = format!(r#"{{"args":{}}}"#, world.at(BALL, 12, [1.0; 3], 0));
        for (name, args, shot) in [
            ("drag.begin", r#"{"name":"motion.setPointAt"}"#, Some(begin)),
            ("drag.update", &update, end),
            ("drag.commit", "{}", end),
        ] {
            world.run_in(shot, name, args);
        }
        let points = world.points(BALL).into_iter();
        points
            .map(|point| point.t.unwrap().seconds())
            .collect::<Vec<_>>()
    };
    for end in [None, Some(0), Some(1)] {
        assert_eq!(
            (times(0, end), times(1, end)),
            (vec![0.0, 3.0], vec![2.5, 3.0])
        );
    }
}

#[test]
fn what_has_no_path_never_gets_one_by_being_dragged() {
    let (mut world, mut dice) = (World::new(), Dice(6));
    world.project.motions.clear();
    let placements = world.project.placements.values_mut();
    placements.for_each(|(_, placement)| placement.moves = false);
    for round in 1..=1000 {
        world.run("drag.begin", r#"{"name":"batch"}"#);
        let moves = world.moves();
        for _ in 0..3 {
            let k = dice.below(96) as i64 - 60;
            let all = together(&world, &moves, k, some_place(&mut dice));
            world.run("drag.update", &format!(r#"{{"args":{all}}}"#));
        }
        world.run("drag.commit", "{}");
        assert_eq!(
            (world.history.done().len(), world.project.motions.len()),
            (round, 0)
        );
    }
}

#[test]
fn a_material_is_seen_as_it_is_now_whatever_was_done() {
    let mut world = World::new();
    let (scene, box_) = &world.project.placements[&world.id(BOX)];
    let (scene, entity) = (*scene, box_.entity);
    let of = |project: &Project, _: &[_]| {
        let is = |project: &Project| {
            let is = evaluate_scene(project, scene, None, Time::default());
            let things = is.moment.all();
            things.map(|thing| thing.surface).collect::<Vec<_>>()
        };
        let now = is(project);
        // A copy has to work all of it out again.
        assert!(now == is(&project.clone()));
        now
    };
    // As it looks with what is being dragged, and as it is.
    let look = |world: &mut World| {
        let dragged = world.drag.look(&mut world.project, of);
        [dragged, of(&world.project, &[])]
    };
    let mut dice = Dice(6);
    let mut some = || {
        let name = ["coat_weight", "base_metalness", "specular_roughness"][dice.below(3)];
        let to = ["", &format!(r#","to":0.{}"#, dice.below(100))][dice.below(2)].to_string();
        format!(r#"{{"of":"{entity}","path":["materials","main","base","{name}"]{to}}}"#)
    };
    let ([mut last, _], mut changed) = (look(&mut world), [0; 3]);
    for round in 0..1000 {
        let mut expected = None;
        // Some of these have nothing to do.
        _ = match round % 4 {
            0 => world.run(["history.undo", "history.redo"][round / 4 % 3 / 2], "{}"),
            1 => world.run("value.set", &some()),
            kept => {
                world.run("drag.begin", r#"{"name":"value.set"}"#);
                let mut held = last.clone();
                for _ in 0..3 {
                    world.run("drag.update", &format!(r#"{{"args":{}}}"#, some()));
                    let [now, is] = look(&mut world);
                    assert!(is == last, "{round}");
                    changed[0] += usize::from(now != held);
                    held = now;
                }
                expected = Some(if kept == 2 { held } else { last.clone() });
                world.run(["drag.commit", "drag.cancel"][kept - 2], "{}")
            }
        };
        let [now, is] = look(&mut world);
        assert!(
            now == is && expected.is_none_or(|expected| now == expected),
            "{round}"
        );
        changed[1 + round % 4 / 2] += usize::from(now != last);
        last = now;
    }
    assert!(changed.iter().all(|count| *count > 100), "{changed:?}");

    // The file says what was set, and nothing of what was worked out.
    let all = r#"{"main":{"base":{"coat_weight":0.5}}}"#;
    world.run(
        "value.set",
        &format!(r#"{{"of":"{entity}","path":["materials"],"to":{all}}}"#),
    );
    look(&mut world);
    let file = world.project.to_files()[&format!("entities/{entity}.json")].clone();
    let file = line(&Json::read(&String::from_utf8(file).unwrap(), 1).unwrap());
    let body = r#"{"shape":"box","params":{"size":[2,1.4,4.2]}}"#;
    let parts = format!(r#"{{"main":{{"kind":"shape","body":{body}}}}}"#);
    let expected = format!(
        r#""name":"Box","order":"a1","category":"prop","materials":{all},"parts":{parts}}}"#
    );
    assert_eq!(
        file.trim_end()
            .split_once(&format!(r#""id":"{entity}","#))
            .unwrap()
            .1,
        expected
    );
}

/// `nice -n -20 cargo nextest run -p kino_engine --release --run-ignored only --no-capture a_hand_on`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_hand_on_a_path_of_a_hundred_points_hears_soon() {
    let mut world = World::new();
    let mut dice = Dice(33);
    let points: Vec<_> = (0..100)
        .map(|at| ((at != 98).then_some(at * SECOND / 4), some_place(&mut dice)))
        .collect();
    world.path(BOX, &points);
    let id = world.id(BOX);
    for (at, point) in points_of(&mut world.project).iter_mut().enumerate() {
        point.shape = ["auto", "corner", "free"][at % 3].into();
        if at % 3 == 2 {
            point.r#in = Some(some_place(&mut dice).map(|x| x / 3.0));
            point.out = Some(some_place(&mut dice).map(|x| x / 3.0));
        }
    }
    let point = world.points(BOX)[50].id;
    world.run("drag.begin", r#"{"name":"motion.movePoints"}"#);
    let t = 13 * SECOND;
    let took = (0..200)
        .map(|step| {
            let by = f64::from(step) / 100.0;
            let args = format!(r#"{{"placement":"{id}","points":["{point}"],"by":[{by},0,0]}}"#);
            let begun = std::time::Instant::now();
            let said = world.run("drag.update", &format!(r#"{{"args":{args}}}"#));
            // As it looks with what is being dragged, up to the text that the page gets.
            let [ways, is] = world.told([
                ("motion.path", format!(r#"{{"placements":["{id}"]}}"#)),
                ("where", format!(r#"{{"placements":["{id}"],"t":{t}}}"#)),
            ]);
            let all = begun.elapsed();
            assert!(said.get("changed").is_some() && is.contains(r#""speed":"#));
            assert!(ways.contains(r#""line":[["#));
            // What of that is about the path itself. Its last point but one only bends it.
            let begun = std::time::Instant::now();
            let way = way_of(&world.project, id, None);
            let moment = passes_at(&world.project.settings.calc, &way.points, 98);
            let place = whereabouts(&world.project, id, Time::from_flicks(t));
            assert!(way.line().len() == 99 * 16 + 1 && moment.is_some() && place.is_ok());
            [begun.elapsed(), all].map(|took| took.as_secs_f64() * 1000.0)
        })
        .collect::<Vec<_>>();
    for (at, most) in [1.0, 2.0].into_iter().enumerate() {
        // Of five rounds the fastest counts, because other programs only ever make it slower.
        let halves = took.chunks(40).map(|round| {
            let mut round: Vec<f64> = round.iter().map(|both| both[at]).collect();
            round.sort_by(f64::total_cmp);
            round[20]
        });
        let half = halves.fold(f64::MAX, f64::min);
        println!("{half:.3} ms");
        assert!(half < most);
    }
}
