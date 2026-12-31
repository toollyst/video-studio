//! Commands on all that moves something: what they do is what a clock, a mirror or another place
//! would do to it.

use kino_document::{
    ANGLES, Along, Channel, Field, Handle, Is, Json, Key, Keyed, Layer, LayerId, Motion, Pace,
    Placement, PlacementId, Point, PointId, Project, SceneId, Turn, TurnAxes, Value,
};
use kino_evaluate::{numbers_of, said, whereabouts};
use kino_math::{AxisOrder, FLICKS_PER_SECOND, Time, length, subtract};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::path::{part, some_path};
use crate::tests::random::Dice;
use crate::tests::rig::{RIDE, world};
use crate::tests::value::line;
use crate::*;

const SECOND: i64 = FLICKS_PER_SECOND;
const COLOR: &str = "materials.main.base.base_color";
const SHOWN: &str = "show.picture";
const SHAPES: [&str; 5] = ["auto", "line", "step", "jump", "free"];

fn whole(x: f64) -> f64 {
    (x * 1e6).round() / 1e6 + 0.0
}

/// Keys at some moments, of every shape and with every handle.
fn some_keys<T: Default>(
    dice: &mut Dice,
    shapes: &[&str],
    v: &dyn Fn(&mut Dice, f64) -> T,
) -> Vec<Key<T>> {
    let mut times: Vec<i64> = (0..=dice.below(4)).map(|_| dice.below(60) as i64).collect();
    times.sort_unstable();
    times.dedup();
    let t = |at: usize| times.get(at).map(|n| n * SECOND / 24);
    let handle = |dice: &mut Dice, long: i64| {
        let t = Time::from_flicks((long as f64 * part(dice)) as i64);
        let v = v(dice, 0.3);
        Some(Handle {
            t,
            v,
            ..Handle::default()
        })
    };
    let one = |at: usize| {
        let before = at.checked_sub(1).and_then(t).unwrap_or(t(at).unwrap());
        let after = t(at + 1).unwrap_or(t(at).unwrap());
        let free = shapes.contains(&"free") && dice.below(2) == 0;
        Key {
            t: Time::from_flicks(t(at).unwrap()),
            v: v(dice, 1.0),
            shape: shapes[dice.below(shapes.len())].into(),
            r#in: free
                .then(|| handle(dice, before - t(at).unwrap()))
                .flatten(),
            out: free.then(|| handle(dice, after - t(at).unwrap())).flatten(),
            ..Key::default()
        }
    };
    (0..times.len()).map(one).collect()
}

/// A layer that covers or adds, with a path, a direction, values and a weight, or not all of
/// these. The lowest covers and has a path. All numbers have six digits.
fn some_layer(dice: &mut Dice, n: usize) -> Layer {
    let mut layer = Layer {
        id: LayerId::new(n as u64 + 1, [3; 10]),
        name: format!("Layer {n}"),
        mode: ["over", "add"][if n == 0 { 0 } else { dice.below(2) }].into(),
        ..Layer::default()
    };
    if n == 0 || dice.below(4) > 0 {
        let mut points = some_path(dice);
        let mut next: Option<i64> = None;
        for (at, point) in points.iter_mut().enumerate().rev() {
            point.id = PointId::new((n * 100 + at) as u64, [5; 10]);
            point.p = point.p.map(whole);
            for handle in [&mut point.r#in, &mut point.out].into_iter().flatten() {
                *handle = handle.map(whole);
            }
            let Some(t) = point.t.map(Time::flicks) else {
                continue;
            };
            let free = next.map_or(SECOND, |next| next - t);
            if dice.below(3) == 0 && free > SECOND / 100 {
                point.stay = Time::from_flicks(dice.below(free as usize / 2) as i64);
            }
            for pace in [&mut point.arrive, &mut point.leave] {
                *pace = match dice.below(6) {
                    0 => Pace::Word("slow".into()),
                    1 => Pace::Word("even".into()),
                    2 => Pace::Speed(whole(part(dice) * 5.0)),
                    _ => Pace::default(),
                };
            }
            next = Some(t);
        }
        layer
            .position
            .get_or_insert_default()
            .path
            .get_or_insert_default()
            .points = points;
    }
    if n > 0 && dice.below(2) == 0 {
        let mut keys = some_keys(dice, &SHAPES[..4], &|dice, _| whole(0.1 + 0.9 * part(dice)));
        keys.iter_mut()
            .for_each(|key| (key.r#in, key.out) = (None, None));
        layer.weight = Value::Keys(kino_document::Keys {
            keys,
            ..Default::default()
        });
    }
    if layer.mode == "add" {
        layer.add_by = ["layer", "axes"][dice.below(2)].into();
    }
    let facing = layer.facing.get_or_insert_default();
    match dice.below(3) {
        0 => facing.along = Some(Along::default()),
        1 => layer.facing = None,
        _ => facing.axes = Some(some_axes(dice)),
    }
    let sizes = |dice: &mut Dice, far: f64| [0; 3].map(|_| whole(far * part(dice) + 0.1)).write();
    let light = |dice: &mut Dice, _: f64| {
        let v = [0; 3].map(|_| whole(part(dice)));
        Json::read(&format!(r#"{{"space":"acescg","v":{v:?}}}"#), 1).unwrap()
    };
    let shown = |dice: &mut Dice, _: f64| Json::from(Is::Bool(dice.below(2) == 0));
    let mut rows = vec![("at.s", some_keys(dice, &SHAPES, &sizes))];
    rows.push((COLOR, some_keys(dice, &SHAPES, &light)));
    rows.push((SHOWN, some_keys(dice, &["step", "jump"], &shown)));
    rows.retain(|_| dice.below(2) == 0);
    layer
        .channels
        .extend(rows.into_iter().map(|(field, keys)| Channel {
            field: field.into(),
            keys,
            ..Channel::default()
        }));
    layer
}

fn some_axes(dice: &mut Dice) -> TurnAxes {
    let order = AxisOrder::ALL[dice.below(6)].1;
    let mut axes = TurnAxes {
        order,
        ..TurnAxes::default()
    };
    let one = dice.below(3);
    for (n, axis) in axes.all_mut().into_iter().enumerate() {
        if n == one || dice.below(4) > 0 {
            axis.keys = some_keys(dice, &SHAPES, &|dice, far| {
                whole((part(dice) - 0.5) * 300.0 * far)
            });
        }
    }
    axes
}

/// The box of the two shots, moved by layers like these.
struct Life {
    world: World,
    scene: SceneId,
    id: PlacementId,
}

impl Life {
    fn new(dice: &mut Dice, most: usize) -> Self {
        let mut world = World::new();
        let (scene, id) = *world.project.motions.keys().next().unwrap();
        let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
        let count = 1 + dice.below(most);
        motion.takes[0].layers = (0..count).map(|n| some_layer(dice, n)).collect();
        world.project.check();
        assert_eq!(
            world.project.broken().len(),
            0,
            "{:?}",
            world.project.broken()
        );
        Self { world, scene, id }
    }

    /// The same with a layer that covers below all others, which is off or covered, and another one
    /// above them that is off. Sometimes one of the others is alone.
    fn with_hidden(dice: &mut Dice, most: usize) -> Self {
        let mut life = Self::new(dice, most);
        let mut hidden = |n: u64, on| {
            let mut layer = some_layer(dice, 0);
            (layer.id, layer.on) = (LayerId::new(n, [3; 10]), on);
            let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
            for (at, point) in path.points.iter_mut().enumerate() {
                point.id = PointId::new(n * 100 + at as u64, [5; 10]);
            }
            layer
        };
        let (below, above) = (hidden(50, false), hidden(51, false));
        let layers = &mut life.motion_mut().takes[0].layers;
        layers.insert(0, below);
        layers.push(above);
        layers[1].solo = dice.below(4) == 0;
        layers[0].on = dice.below(2) == 0;
        life.world.project.check();
        life
    }

    fn with(layer: Layer) -> Self {
        let mut life = Self::new(&mut Dice(1), 1);
        life.motion_mut().takes[0].layers = vec![layer];
        life.world.project.check();
        life
    }

    fn copy(&self) -> Self {
        let (project, history) = (self.world.project.clone(), History::default());
        let (scene, id) = (self.scene, self.id);
        Self {
            world: World { project, history },
            scene,
            id,
        }
    }

    /// Another box, which stands somewhere and is turned otherwise.
    fn other(&mut self, dice: &mut Dice) -> PlacementId {
        let (entity, id) = (self.stands().entity, dice.id("pl"));
        let args = format!(
            r#"{{"id":{id},"scene":"{}","entity":"{entity}","p":{},"q":[0.1,0.7,0.1,0.7]}}"#,
            self.scene,
            dice.point()
        );
        self.world.run("placement.drop", &args).unwrap();
        PlacementId::parse(id.trim_matches('"')).unwrap()
    }

    fn p(&self, t: i64) -> [f64; 3] {
        p(&self.world.project, self.id, t)
    }

    fn facing(&self, t: i64) -> [f64; 3] {
        let t = Time::from_flicks(t);
        whereabouts(&self.world.project, self.id, t).unwrap().facing
    }

    /// Puts something on it, which says where its top is.
    fn carries(&mut self) -> PlacementId {
        let on_it = self.other(&mut Dice(68));
        let args = format!(r#"{{"placement":"{on_it}","parent":"{}"}}"#, self.id);
        self.world.run("placement.setParent", &args).unwrap();
        on_it
    }

    /// Whether its front and its top point where they did in `was`, in the mirror.
    fn is_mirrored(&self, was: &Self, on_it: PlacementId, axis: usize, t: i64) -> bool {
        let top = |life: &Self| {
            let is = whereabouts(&life.world.project, on_it, Time::from_flicks(t)).unwrap();
            is.within.unwrap().turn[1]
        };
        // Nothing stands on its head in a mirror that lies flat.
        let sign = if axis == 1 { -1.0 } else { 1.0 };
        let mut wanted = [was.facing(t), top(was).map(|x| sign * x)];
        wanted.iter_mut().for_each(|is| is[axis] = -is[axis]);
        let is = [self.facing(t), top(self)];
        (0..2).all(|n| length(subtract(is[n], wanted[n])) < 1e-4)
    }

    /// Its front is where that of a camera is.
    fn looks_ahead(&mut self) {
        let entity = self.stands().entity;
        let entities = &mut self.world.project.entities;
        entities.get_mut(&entity).unwrap().forward = [0.0, 0.0, -1.0];
    }

    fn motion(&self) -> &Motion {
        &self.world.project.motions[&(self.scene, self.id)]
    }

    fn motion_mut(&mut self) -> &mut Motion {
        let all = &mut self.world.project.motions;
        all.get_mut(&(self.scene, self.id)).unwrap()
    }

    fn stands(&mut self) -> &mut Placement {
        &mut self.world.project.placements.get_mut(&self.id).unwrap().1
    }

    /// Runs a command on it, and says what that left as it was.
    fn did(&mut self, name: &str, more: &str) -> Vec<Left> {
        self.does(name, more)
            .unwrap_or_else(|why| panic!("{name} {more}: {why:?}"))
    }

    fn does(&mut self, name: &str, more: &str) -> Result<Vec<Left>, Refusal> {
        let args = format!(r#"{{"placement":"{}"{more}}}"#, self.id);
        self.world.run(name, &args)?;
        Ok(self.world.history.take_left())
    }

    fn files(&self) -> kino_document::Files {
        self.world.project.to_files()
    }

    /// The first and the last moment of its paths and keys.
    fn ends(&self) -> [i64; 2] {
        let mut all = Vec::new();
        for layer in self.motion().layers() {
            let path = layer.position.iter().filter_map(|is| is.path.as_ref());
            for point in path.flat_map(|path| &path.points) {
                all.extend(point.t.into_iter().chain(point.leaves()));
            }
            all.extend(
                layer
                    .channels
                    .iter()
                    .flat_map(|is| &is.keys)
                    .map(|key| key.t),
            );
            let axes = layer.facing.iter().filter_map(|is| is.axes.as_ref());
            all.extend(axes.flat_map(TurnAxes::moments));
            if let Value::Keys(weight) = &layer.weight {
                all.extend(weight.keys.iter().map(|key| key.t));
            }
        }
        [all.iter().min().unwrap(), all.iter().max().unwrap()].map(|t| t.flicks())
    }

    /// Moments around all that it does, some of them those of keys.
    fn times(&self, dice: &mut Dice, count: usize) -> Vec<i64> {
        let [a, b] = self.ends();
        let some = |n: usize| match n % 3 {
            0 => a + dice.below(1 + ((b - a) / (SECOND / 24)) as usize) as i64 * (SECOND / 24),
            _ => a - SECOND / 5 + dice.below((b - a + SECOND / 2) as usize) as i64,
        };
        (0..count).map(some).collect()
    }
}

fn p(project: &Project, id: PlacementId, t: i64) -> [f64; 3] {
    whereabouts(project, id, Time::from_flicks(t)).unwrap().p
}

fn near(a: [f64; 3], b: [f64; 3], far: f64, what: &str) {
    assert!(length(subtract(a, b)) <= far, "{what}: {a:?} {b:?}");
}

/// Every value and every angle of every layer at a moment.
fn values(life: &Life, t: i64) -> Vec<(String, Keyed, Json)> {
    let (project, t) = (&life.world.project, Time::from_flicks(t));
    let fields = ["at.s", COLOR, SHOWN].map(|field| (field, None));
    let layers = life.motion().layers().iter().map(|layer| layer.id);
    let angles = layers.flat_map(|id| ANGLES.map(|angle| (angle, Some(id))));
    let all = fields.into_iter().chain(angles);
    let all = all.map(|(field, into)| {
        let said = said(project, life.id, field, t, into, false).unwrap();
        (field.to_string(), said.keyed, said.value().1)
    });
    all.collect()
}

fn same_values(a: &Life, [t, u]: [i64; 2], b: &Life, off: f64) {
    for ((field, keyed, a), (_, _, b)) in values(a, t).into_iter().zip(values(b, u)) {
        let [x, y] = [&a, &b].map(|is| numbers_of(keyed, is, false));
        let same = x.zip(y).map_or(a == b, |(x, y)| {
            let near = |(x, y): (&f64, &f64)| (x - y).abs() <= off * x.abs().max(1.0);
            x.iter().zip(&y).all(near)
        });
        assert!(same, "{field} at {t}: {} {}", line(&a), line(&b));
    }
}

#[test]
fn back_is_what_a_clock_shows_that_goes_back_and_twice_is_as_before() {
    let mut dice = Dice(41);
    for round in 0..1000 {
        let mut life = Life::new(&mut dice, 4);
        let was = life.copy();
        let left = life.did("motion.reverse", "");
        assert!(left.is_empty(), "{left:?}");
        if round < 300 {
            let [a, b] = was.ends();
            for t in was.times(&mut dice, 20) {
                let u = a + b - t;
                near(life.p(t), was.p(u), 1e-4, &format!("{round} at {t}"));
                same_values(&life, [t, u], &was, 1e-6);
            }
        }
        life.did("motion.reverse", "");
        assert!(life.files() == was.files(), "{round}");
    }
}

/// Where it waits twice at one place, a point without a moment before that bends its path in only
/// one of both ways.
#[test]
fn a_path_that_is_another_one_backwards_is_named() {
    let rest = [1.0, 0.0, 0.0];
    let turned = |all: [(Option<i64>, [f64; 3]); 4]| {
        let mut layer = some_layer(&mut Dice(3), 0);
        let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
        let point = |(n, (t, p)): (usize, (Option<i64>, [f64; 3]))| Point {
            id: PointId::new(n as u64, [5; 10]),
            t: t.map(Time::from_flicks),
            p,
            ..Point::default()
        };
        path.points = all.into_iter().enumerate().map(point).collect();
        let left = Life::with(layer).does("motion.reverse", "");
        let left = left.map_err(|why| why.code)?;
        Ok(left.iter().map(|one| one.what).collect::<Vec<_>>())
    };
    let end = (Some(2 * SECOND), [4.0, 0.0, 3.0]);
    // Only a file can begin like the first one.
    for (first, wanted) in [(None, vec!["path"]), (Some(-SECOND), vec![])] {
        let all = [
            (first, [0.0; 3]),
            (Some(0), rest),
            (Some(SECOND), rest),
            end,
        ];
        assert_eq!(turned(all), Ok(wanted));
    }
    let all = [(Some(0), rest), (Some(SECOND), rest), end, (None, [0.0; 3])];
    assert_eq!(turned(all), Err(Code::NoFirstTime));
}

#[test]
fn a_switch_of_an_older_project_goes_back_and_comes_again_at_the_same_moments() {
    let row = r#"{"field":"show.picture","keys":[{"t":0,"v":true},{"t":705600000,"v":false},{"t":1411200000,"v":true}]}"#;
    let row = Json::read(row, 1).unwrap().to().unwrap();
    let mut life = Life::with(Layer {
        channels: vec![row],
        ..Layer::default()
    });
    let was = life.copy();
    life.did("motion.reverse", "");
    for (t, seen) in [(0, true), (1, false), (SECOND, false), (SECOND + 1, true)] {
        let now = said(
            &life.world.project,
            life.id,
            SHOWN,
            Time::from_flicks(t),
            None,
            false,
        );
        assert_eq!(now.unwrap().value().1.is, Is::Bool(seen), "{t}");
    }
    life.did("motion.reverse", "");
    for t in [
        -1,
        0,
        1,
        SECOND - 1,
        SECOND,
        SECOND + 1,
        2 * SECOND - 1,
        2 * SECOND,
    ] {
        same_values(&life, [t, t], &was, 0.0);
    }
}

#[test]
fn what_cannot_go_back_or_be_mirrored_is_said_and_stays() {
    let camera = r#"camera.addSpan {"placement":"$wide","level":"arm","t":0,"kind":"arm","values":{"length":2}}"#;
    let mut world = world(&format!("{RIDE}{camera}\n"));
    let (id, rig) = (world.wide(), line(&world.rig().write()));
    for (name, wanted) in [("motion.reverse", "camera"), ("motion.mirror", "camera")] {
        world
            .run(name, &format!(r#"{{"placement":"{id}"}}"#))
            .unwrap();
        let left: Vec<_> = world
            .history
            .take_left()
            .iter()
            .map(|one| one.what)
            .collect();
        assert_eq!(
            (left, line(&world.rig().write())),
            (vec![wanted], rig.clone())
        );
    }
    let args = format!(r#"{{"placement":"{id}","by":705600000}}"#);
    world.run("motion.shift", &args).unwrap();
    assert!(line(&world.rig().write()).contains(r#""range":[705600000,null]"#));
    assert!(world.history.take_left().is_empty());
}

/// Where a camera is sharp comes later and takes longer like all the rest, and stays when that goes
/// the other way around.
#[test]
fn where_it_is_sharp_comes_later_and_longer_and_not_back() {
    let mut world = world(RIDE);
    let id = world.wide();
    let ms = |ms: i64| ms * SECOND / 1000;
    let focus = |[a, blend, key, b, other, c]: [i64; 6]| {
        format!(
            r#"[{{"range":[{a},{b}],"blend":{blend},"distance":{{"keys":[{{"t":{key},"v":4}}]}}}},{{"range":[{b},{c}],"blend":{other},"distance":2}}]"#
        )
    };
    let was = focus([500, 100, 700, 1000, 250, 2000].map(ms));
    let path = r#"["takes",0,"layers",0,"focus"]"#;
    let args = format!(r#"{{"of":"{id}/motion","path":{path},"to":{was}}}"#);
    world.run("value.set", &args).unwrap();
    let is = |world: &World| {
        let (scene, _) = world.project.placements[&id];
        let layers = world.project.motions[&(scene, id)].layers();
        line(&layers[0].focus.write())
    };
    assert_eq!(is(&world), was);
    for (name, more, new) in [
        (
            "motion.shift",
            format!(r#","by":{SECOND}"#),
            [1500, 100, 1700, 2000, 250, 3000],
        ),
        (
            "motion.stretch",
            r#","rate":2"#.into(),
            [1000, 200, 1400, 2000, 500, 4000],
        ),
        (
            "motion.reverse",
            String::new(),
            [500, 100, 700, 1000, 250, 2000],
        ),
    ] {
        let args = format!(r#"{{"placement":"{id}"{more}}}"#);
        world.run(name, &args).unwrap();
        assert_eq!(is(&world), focus(new.map(ms)), "{name}");
        let left = world.history.take_left();
        let left: Vec<_> = left.iter().map(|one| one.what).collect();
        let wanted = if more.is_empty() {
            &["camera", "focus"][..]
        } else {
            &[]
        };
        assert_eq!(left, wanted, "{name}");
        world.run("history.undo", "{}").unwrap();
    }
}

/// A clock is that of the one that moves, and not of how it moves. It holds still where it did.
#[test]
fn a_clock_stays_and_holds_still_where_it_did() {
    let mut dice = Dice(61);
    for round in 0..100 {
        let mut life = Life::new(&mut dice, 3);
        let [a, b] = life.ends();
        let hold: Vec<_> = (0..2)
            .map(|_| a + dice.below((b - a) as usize + 1) as i64)
            .map(|at| format!(r#"{{"at":{at},"len":{}}}"#, SECOND / 3))
            .collect();
        let clock = format!(
            r#""shift":{},"rate":{},"hold":[{}]"#,
            dice.below(SECOND as usize),
            ["[-1,1]", "[1,2]", "[-2,3]"][round % 3],
            hold.join(",")
        );
        life.did("clock.set", &format!(",{clock}"));
        let was = life.copy();
        // Where it is while it holds still, for the scene.
        let held = |life: &Life| {
            let clock = &life.world.project.placements[&life.id].1.clock;
            let all = clock.hold.iter().map(|hold| {
                let t = clock.seen_at(hold.at).unwrap().flicks() + SECOND / 10;
                assert_eq!(clock.times_at(Time::from_flicks(t)), 0.0);
                (life.p(t), hold.len)
            });
            (all.collect::<Vec<_>>(), clock.rate, clock.shift)
        };
        let by = format!(r#","by":{}"#, -SECOND);
        for (name, more) in [
            ("motion.reverse", ""),
            ("motion.stretch", r#","rate":2"#),
            ("motion.shift", &by),
        ] {
            life.did(name, more);
            let ((new, ..), (old, ..)) = (held(&life), held(&was));
            for ((new, len), (old, before)) in new.into_iter().zip(old) {
                near(new, old, 1e-4, &format!("{round} {name}"));
                assert_eq!(len, before);
            }
            assert_eq!((held(&life).1, held(&life).2), (held(&was).1, held(&was).2));
            if name == "motion.reverse" {
                life.did(name, more);
            } else {
                life.world.run("history.undo", "{}").unwrap();
            }
            assert!(life.files() == was.files(), "{round} {name}");
        }
        // Another one goes by its own.
        let other = life.other(&mut dice);
        let args = format!(r#"{{"from":"{}","to":["{other}"],{SEED}}}"#, life.id);
        life.world.run("motion.paste", &args).unwrap();
        assert!(life.world.project.placements[&other].1.clock.is_usual());
        let stands = *life.world.project.placements[&other]
            .1
            .at
            .p
            .fixed()
            .unwrap();
        near(p(&life.world.project, other, a), stands, 1e-6, "begins");
    }
}

/// A layer that is off, or that another one covers, has no say in where something begins.
#[test]
fn it_begins_where_one_sees_it_begin() {
    for on in [true, false] {
        let layer = |n: u64, from: f64| {
            let point = |(at, x): (i64, f64)| Point {
                id: PointId::new(n * 10 + at as u64, [5; 10]),
                t: Some(Time::from_flicks(at * SECOND)),
                p: [x, 0.0, 0.0],
                ..Point::default()
            };
            let mut layer = some_layer(&mut Dice(3), 0);
            (layer.id, layer.facing) = (LayerId::new(n, [3; 10]), None);
            let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
            path.points = [(0, from), (1, from + 2.0)].map(point).into();
            layer
        };
        let mut life = Life::with(layer(1, 1.0));
        life.motion_mut().takes[0].layers[0].on = on;
        life.motion_mut().takes[0].layers.push(layer(2, 11.0));
        life.world.project.check();
        let other = life.other(&mut Dice(5));
        let args = format!(r#"{{"from":"{}","to":["{other}"],{SEED}}}"#, life.id);
        life.world.run("motion.paste", &args).unwrap();
        let (project, id) = (&life.world.project, life.id);
        for t in [0, SECOND / 2, SECOND] {
            let [new, old] = [other, id].map(|id| subtract(p(project, id, t), p(project, id, 0)));
            near(new, old, 1e-6, &format!("{on} at {t}"));
        }
        let stands = *project.placements[&other].1.at.p.fixed().unwrap();
        assert_eq!(p(project, other, 0), stands);

        life.did("motion.mirror", "");
        let at = [0, SECOND].map(|t| life.p(t)[0]);
        assert_eq!(at, [11.0, 9.0], "{on}");
    }
}

#[test]
fn a_mirror_shows_the_other_side_and_twice_is_as_before() {
    let mut dice = Dice(43);
    for round in 0..900 {
        let mut life = match round % 2 {
            0 => Life::new(&mut dice, 4),
            _ => Life::with_hidden(&mut dice, 4),
        };
        let (was, axis) = (life.copy(), round % 3);
        let more = format!(r#","axis":"{}""#, ["x", "y", "z"][axis]);
        life.did("motion.mirror", &more);
        // It begins where it did.
        let middle = was.p(was.ends()[0])[axis];
        for t in was.times(&mut dice, 20) {
            let mut wanted = was.p(t);
            wanted[axis] = 2.0 * middle - wanted[axis];
            near(life.p(t), wanted, 1e-6, &format!("{round} at {t}"));
        }
        life.did("motion.mirror", &more);
        for (path, new) in life.files() {
            let old = &was.files()[&path];
            let [new, old] = [&new, old].map(|is| String::from_utf8_lossy(is).into_owned());
            let lines = new.lines().zip(old.lines());
            let other: Vec<_> = lines.filter(|(new, old)| new != old).collect();
            // Half a turn around the angle in the middle can only be written as angles.
            let is_turned = path.ends_with("placements.jsonl")
                && other.iter().all(|(new, _)| {
                    new.contains(r#""order":"XYZ""#) || new.contains(r#""order":"ZYX""#)
                });
            assert!(
                new == old || axis == 2 && is_turned,
                "{round}: {path} {other:?}"
            );
        }
    }
}

#[test]
fn what_is_mirrored_looks_where_its_picture_in_the_mirror_does() {
    let mut dice = Dice(44);
    for round in 0..600 {
        let mut layer = some_layer(&mut dice, 0);
        let order = AxisOrder::ALL[round % 6].1;
        let mut axes = some_axes(&mut dice);
        axes.order = order;
        let facing = layer.facing.insert(kino_document::Facing::default());
        match round % 7 {
            0 => facing.along = Some(Along::default()),
            _ => facing.axes = Some(axes),
        }
        // Something that turns it further can lie on that.
        let adds = [None, Some("layer"), Some("axes")][round / 18 % 3];
        let order_above = AxisOrder::ALL[(round + round / 54) % 6].1;
        let above = adds.map(|by| {
            let mut above = some_layer(&mut dice, 1);
            (above.mode, above.add_by, above.position) = ("add".into(), by.into(), None);
            let mut axes = some_axes(&mut dice);
            axes.order = order_above;
            above.facing.insert(kino_document::Facing::default()).axes = Some(axes);
            above
        });
        let mut life = Life::with(layer);
        let layers = &mut life.motion_mut().takes[0].layers;
        layers.extend(above);
        // Nobody sees one below that turns it by other angles.
        if round % 5 == 0 {
            let mut hidden = some_layer(&mut dice, 2);
            hidden.on = false;
            hidden.facing.get_or_insert_default().axes = Some(some_axes(&mut dice));
            layers.insert(0, hidden);
        }
        life.world.project.check();
        life.looks_ahead();
        let q = some_turn(&mut dice);
        // What looks where it goes also leans as it stands.
        let q = if round % 7 == 0 { Turn::default() } else { q };
        life.stands().at.q = Value::Fixed(q);
        let (was, axis) = (life.copy(), round / 6 % 3);
        let more = format!(r#","axis":"{}""#, ["x", "y", "z"][axis]);
        let left = life.did("motion.mirror", &more);
        // Straight ahead, angles are read in another way when y is in the middle, and that is not
        // the same as soon as something is added to it.
        let above = life.motion().layers().last().unwrap().turning();
        let is_lost = axis == 2
            && order_above.name().find('Y') == Some(1)
            && above.is_some_and(|axes| !axes.y.keys.is_empty());
        let is_same = round % 7 > 0 && order == order_above;
        assert_eq!(
            !left.is_empty(),
            adds == Some("axes") && is_lost && !is_same
        );
        if !left.is_empty() {
            continue;
        }
        for t in was.times(&mut dice, 20) {
            let t = Time::from_flicks(t);
            let [is, mut wanted] = [&life, &was]
                .map(|life| whereabouts(&life.world.project, life.id, t).unwrap().facing);
            wanted[axis] = -wanted[axis];
            // What goes nowhere looks where it stands, and that is not mirrored.
            if round % 7 > 0 || whereabouts(&was.world.project, was.id, t).unwrap().speed > 1e-3 {
                near(
                    is,
                    wanted,
                    1e-6,
                    &format!("{round} {} {axis} at {t:?}", order.name()),
                );
            }
        }
    }
}

/// How something stands, as four numbers or as angles in any order, which can go around often.
fn some_turn(dice: &mut Dice) -> Turn {
    let order = AxisOrder::ALL[dice.below(6)].1;
    let far = [170.0, 500.0][dice.below(2)];
    let e = [0; 3].map(|_| whole((part(dice) - 0.5) * far));
    [Turn::Quat(order.turn(e).0), Turn::Angles(e, order)][dice.below(2)]
}

/// The same with all that can lie on each other, half of it seen, and some of it not at all. Where
/// it looks somewhere else, somebody says so, and only there.
#[test]
fn whatever_lies_on_what_is_mirrored_looks_there_too() {
    let mut dice = Dice(67);
    let mut told = 0;
    for round in 0..400 {
        let mut life = match round % 2 {
            0 => Life::new(&mut dice, 4),
            _ => Life::with_hidden(&mut dice, 4),
        };
        for layer in &mut life.motion_mut().takes[0].layers {
            match dice.below(6) {
                0 => layer.weight = Value::Fixed([0.0, 0.25, 0.5][dice.below(3)]),
                1 => layer.mode = "add".into(),
                _ => {}
            }
            if layer.mode == "add" && layer.add_by.is_empty() {
                layer.add_by = ["layer", "axes"][dice.below(2)].into();
            }
        }
        life.world.project.check();
        life.looks_ahead();
        life.stands().at.q = Value::Fixed(some_turn(&mut dice));
        let on_it = life.carries();
        let (was, axis) = (life.copy(), round / 2 % 3);
        let more = format!(r#","axis":"{}""#, ["x", "y", "z"][axis]);
        let left = life.did("motion.mirror", &more);
        // Something that no layer turns stays as it stands.
        let layers = life.motion().layers();
        let solo = layers.iter().any(|layer| layer.on && layer.solo);
        let looks = |layer: &Layer| {
            let covers = layer.mode == "over" && layer.weight != Value::Fixed(0.0);
            layer.facing.is_some() && covers && layer.on && layer.solo >= solo
        };
        let turns = layers.iter().any(|layer| layer.turning().is_some());
        if !turns && !layers.iter().any(looks) {
            assert!(left.is_empty(), "{round}");
            continue;
        }
        let count = if left.is_empty() { 40 } else { 400 };
        let is_there = was.times(&mut dice, count).into_iter().all(|t| {
            let [is, old] = [&life, &was].map(|life| life.facing(t));
            // How it stands is no motion, and neither is how it leans then.
            let mut wanted = old;
            wanted[axis] = -wanted[axis];
            let off = |from| length(subtract(from, is));
            let stays = !turns && (off(wanted) < 1e-4 || off(old) < 1e-4);
            stays || life.is_mirrored(&was, on_it, axis, t)
        });
        assert_eq!(is_there, left.is_empty(), "{round}");
        told += left.len();
    }
    assert!(told > 10, "{told}");
}

/// What lies on something that looks where its path goes adds to angles that nobody wrote. When
/// these are as they should be in the mirror, nobody says that they are not.
#[test]
fn what_adds_to_a_way_that_is_right_in_the_mirror_says_nothing() {
    let mut dice = Dice(71);
    let mut told = [0; 2];
    for _ in 0..60 {
        let mut layers = [0, 1].map(|n| some_layer(&mut dice, n));
        let mut axes = some_axes(&mut dice);
        axes.order = AxisOrder::ALL[[0, 5][dice.below(2)]].1;
        axes.y.keys = some_keys(&mut dice, &["line"], &|dice, _| whole(90.0 * part(dice)));
        layers[0]
            .facing
            .insert(kino_document::Facing::default())
            .along = Some(Along::default());
        (layers[1].mode, layers[1].add_by) = ("add".into(), "axes".into());
        (layers[1].position, layers[1].weight) = (None, Value::Fixed(1.0));
        layers[1]
            .facing
            .insert(kino_document::Facing::default())
            .axes = Some(axes);
        let mut life = Life::new(&mut Dice(1), 1);
        life.motion_mut().takes[0].layers = layers.into();
        life.world.project.check();
        life.looks_ahead();
        life.stands().at.q = Value::Fixed(some_turn(&mut dice));
        let on_it = life.carries();
        let was = life.copy();
        let left = life.did("motion.mirror", r#","axis":"z""#);
        let mut times = was.times(&mut dice, 200).into_iter();
        let is_right = times.all(|t| life.is_mirrored(&was, on_it, 2, t));
        assert_eq!(is_right, left.is_empty());
        told[left.len()] += 1;
    }
    assert!(told.iter().all(|count| *count > 1), "{told:?}");
}

/// Something walks for a minute and turns its head only for a moment. When that is somewhere else in
/// the mirror, somebody says so, and only then.
#[test]
fn what_looks_elsewhere_for_a_moment_of_a_long_walk_is_said() {
    let key = |t: i64, v| Key {
        t: Time::from_flicks(t * SECOND / 100),
        v,
        shape: "line".into(),
        ..Key::default()
    };
    let nods = |t, long| vec![key(t, 0.0), key(t + long / 2, 20.0), key(t + long, 0.0)];
    // More keys than anybody asks about, and nothing happens at most of them.
    let many = (0..3110).map(|n| key(n, if n > 3000 && n % 2 == 1 { 20.0 } else { 0.0 }));
    let all = [nods(3000, 60), nods(3000, 100), many.collect()];
    for ((name, order), keys) in AxisOrder::ALL
        .into_iter()
        .flat_map(|order| all.iter().map(move |keys| (order, keys)))
    {
        let mut walk = some_layer(&mut Dice(5), 0);
        let points = &mut walk
            .position
            .as_mut()
            .unwrap()
            .path
            .as_mut()
            .unwrap()
            .points;
        *points = [(0, [0.0; 3]), (60, [40.0, 0.0, -30.0])]
            .map(|(t, p)| Point {
                id: PointId::new(t, [7; 10]),
                t: Some(Time::from_flicks(t as i64 * SECOND)),
                p,
                ..Point::default()
            })
            .into();
        walk.facing.insert(kino_document::Facing::default()).along = Some(Along::default());
        walk.channels.clear();
        let mut nod = Layer {
            id: LayerId::new(2, [3; 10]),
            mode: "add".into(),
            add_by: "axes".into(),
            ..Layer::default()
        };
        let mut axes = TurnAxes {
            order,
            ..TurnAxes::default()
        };
        axes.y.keys.clone_from(keys);
        nod.facing.get_or_insert_default().axes = Some(axes);
        let mut life = Life::with(walk);
        life.motion_mut().takes[0].layers.push(nod);
        life.world.project.check();
        assert_eq!(life.world.project.broken().len(), 0);
        life.looks_ahead();
        life.stands().at.q = Value::Fixed(Turn::default());
        let was = life.copy();
        let left = life.did("motion.mirror", r#","axis":"z""#);
        let is_there = (2990..3110).all(|n| {
            let [is, [x, y, z]] = [&life, &was].map(|life| life.facing(n * SECOND / 100));
            length(subtract(is, [x, y, -z])) < 1e-6
        });
        let what: Vec<_> = left.iter().map(|left| left.what.to_string()).collect();
        // Only there is y in the middle, and so it is read in another way.
        assert_eq!(is_there, name != "XYZ" && name != "ZYX", "{name}");
        assert_eq!(
            what,
            vec!["path"; usize::from(!is_there)],
            "{name} {}",
            keys.len()
        );
    }
}

/// Something looks where its path goes, and its angles go far around to lean only a little. The
/// mirror writes these like before, also when one that is off would need them in another way.
#[test]
fn what_looks_ahead_does_not_look_back_for_one_that_is_off() {
    let mut dice = Dice(70);
    let mut ahead = some_layer(&mut dice, 0);
    ahead.facing.insert(kino_document::Facing::default()).along = Some(Along::default());
    let mut off = some_layer(&mut dice, 1);
    (off.on, off.mode, off.position) = (false, "over".into(), None);
    let mut axes = some_axes(&mut dice);
    (axes.order, axes.y.keys, axes.z.keys) = (AxisOrder::ALL[0].1, Vec::new(), Vec::new());
    axes.x.keys = some_keys(&mut dice, &["line"], &|dice, _| whole(part(dice)));
    assert_eq!(axes.order.name(), "XYZ");
    off.facing.insert(kino_document::Facing::default()).axes = Some(axes);
    let mut life = Life::with(ahead);
    life.motion_mut().takes[0].layers.push(off);
    life.world.project.check();
    life.looks_ahead();
    life.stands().at.q = Value::Fixed(Turn::Angles([130.0, 20.0, 170.0], AxisOrder::default()));
    let was = life.copy();
    assert!(life.did("motion.mirror", r#","axis":"z""#).is_empty());
    for t in was.times(&mut dice, 20) {
        let [x, y, z] = was.facing(t);
        near(life.facing(t), [x, y, -z], 1e-6, &format!("{t}"));
    }
}

/// Somebody types the angles of something, gives it the motion of another one, and mirrors that.
#[test]
fn what_was_typed_and_then_pasted_is_mirrored_too() {
    for (typed, order) in [
        (r#""e":[10,20,30]"#, "XYZ"),
        (r#""e":[10,20,30]"#, "ZYX"),
        (r#""e":[10,20,30]"#, "XZY"),
        (r#""e":[130,20,30],"order":"ZXY""#, "XYZ"),
        (r#""q":[0.1,0.3,0.2,0.92]"#, "XYZ"),
    ] {
        let mut dice = Dice(68);
        let mut life = Life::with(some_layer(&mut dice, 0));
        life.looks_ahead();
        let [a, b] = [0; 2].map(|_| life.other(&mut dice));
        let mut run = |name: &str, args: String| life.world.run(name, &args).unwrap();
        run(
            "placement.rotate",
            format!(r#"{{"placement":"{a}","e":[0,0,0],"order":"{order}"}}"#),
        );
        run(
            "placement.rotate",
            format!(r#"{{"placement":"{b}",{typed}}}"#),
        );
        let new = format!(r#","take":{},"layer":{}"#, dice.id("tk"), dice.id("ly"));
        for (t, v, new) in [(0, 0, new.as_str()), (SECOND, 40, "")] {
            let args = format!(r#"{{"of":"{a}","field":"turn.y","t":{t},"v":{v}{new}}}"#);
            run("motion.setValueKey", args);
        }
        run(
            "motion.paste",
            format!(r#"{{"from":"{a}","to":["{b}"],{SEED}}}"#),
        );
        life.id = b;
        assert_eq!(
            life.motion().layers()[0].turning().unwrap().order.name(),
            order
        );
        // Nor does one that nobody sees and that would need it otherwise change that.
        for hides in [false, true] {
            let mut life = life.copy();
            if hides {
                let mut hidden = life.motion().layers()[0].clone();
                (hidden.id, hidden.on) = (LayerId::new(9, [3; 10]), false);
                let other = AxisOrder::ALL
                    .iter()
                    .find(|(name, is)| (*name == "XYZ" || *name == "ZYX") && is.name() != order);
                let axes = hidden.facing.as_mut().unwrap().axes.as_mut();
                axes.unwrap().order = other.unwrap().1;
                life.motion_mut().takes[0].layers.insert(0, hidden);
                life.world.project.check();
            }
            let was = life.copy();
            assert!(life.did("motion.mirror", r#","axis":"z""#).is_empty());
            for t in [0, SECOND / 3, SECOND] {
                let [x, y, z] = was.facing(t);
                let what = format!("{typed} {order} {hides}");
                near(life.facing(t), [x, y, -z], 1e-9, &what);
            }
        }
    }
}

const SEED: &str = r#""seed":"sd_00000000000000000000000009""#;

/// All ids in it are the same one.
fn without_ids(text: &str) -> String {
    let mut parts = text.split("\"id\":\"");
    let first = parts.next().unwrap().to_string();
    parts.fold(first, |all, part| all + &part[29..])
}

#[test]
fn others_begin_where_they_stand_and_go_the_same_way() {
    let mut dice = Dice(45);
    for round in 0..200 {
        let mut life = match round % 3 {
            2 => Life::with_hidden(&mut dice, 4),
            one => Life::new(&mut dice, [1, 4][one]),
        };
        let others: Vec<_> = (0..5).map(|_| life.other(&mut dice)).collect();
        let (mut own, was) = (line(&life.motion().write()), life.copy());
        let to: Vec<_> = others.iter().map(ToString::to_string).collect();
        let args = format!(r#"{{"from":"{}","to":{to:?},{SEED}}}"#, life.id);
        life.world.run("motion.paste", &args).unwrap();
        assert!(life.world.history.take_left().is_empty());
        assert_eq!(line(&life.motion().write()), own);
        let mut again = was.copy();
        again.world.run("motion.paste", &args).unwrap();
        assert!(again.files() == life.files());

        let (project, begin) = (&life.world.project, was.ends()[0]);
        let single = life.motion().layers().len() == 1;
        for id in &others {
            let new = line(&project.motions[&(life.scene, *id)].write());
            for id in new.split("\"id\":\"").skip(1).map(|rest| &rest[..29]) {
                assert!(!own.contains(id), "{id}");
            }
            own += &new;
            let stands = *project.placements[id].1.at.p.fixed().unwrap();
            let off = if single { 0.0 } else { 1e-6 };
            near(p(project, *id, begin), stands, off, &format!("{round}"));
            for t in was.times(&mut dice, 10) {
                let by = |project, id| subtract(p(project, id, t), p(project, id, begin));
                near(
                    by(project, *id),
                    by(project, life.id),
                    1e-5,
                    &format!("{round} at {t}"),
                );
            }
        }
        life.world.run("history.undo", "{}").unwrap();
        assert!(life.files() == was.files());
    }
}

/// Somebody lays a new layer on what stands and moves that, and gives it to another one.
#[test]
fn a_layer_that_only_adds_begins_where_another_one_stands() {
    let mut dice = Dice(61);
    let mut world = World::new();
    let mut ids = vec![*world.project.motions.keys().next().unwrap()];
    let entity = world.project.placements[&ids[0].1].1.entity;
    for p in ["[1,2,3]", "[3.833,11.686,-2.192]"] {
        let (scene, id) = (ids[0].0, dice.id("pl"));
        let args = format!(r#"{{"id":{id},"scene":"{scene}","entity":"{entity}","p":{p}}}"#);
        world.run("placement.drop", &args).unwrap();
        ids.push((scene, PlacementId::parse(id.trim_matches('"')).unwrap()));
    }
    let [_, (_, from), (_, to)] = ids[..] else {
        panic!()
    };
    let args = format!(
        r#"{{"placement":"{from}","layer":{},"take":{}}}"#,
        dice.id("ly"),
        dice.id("tk")
    );
    world.run("layer.add", &args).unwrap();
    for (t, x) in [(0, 5), (SECOND, 9)] {
        let point = dice.id("pt");
        let args = format!(r#"{{"placement":"{from}","t":{t},"p":[{x},0,0],"point":{point}}}"#);
        world.run("motion.setPointAt", &args).unwrap();
    }
    let layers = |world: &World, id| world.project.motions[&(ids[0].0, id)].layers().to_vec();
    assert_eq!(layers(&world, from)[0].mode, "add");
    let goes = |world: &World| [0, SECOND].map(|t| p(&world.project, to, t));
    let paste = |world: &mut World, place: &str| {
        let args = format!(r#"{{"from":"{from}","to":["{to}"],"place":"{place}",{SEED}}}"#);
        world.run("motion.paste", &args).unwrap();
        let left = world.history.take_left();
        left.iter().map(|one| one.what).collect::<Vec<_>>()
    };
    assert_eq!(paste(&mut world, "start"), [""; 0]);
    assert_eq!(
        goes(&world),
        [[3.833, 11.686, -2.192], [7.833, 11.686, -2.192]]
    );
    // It is the same as before in there, and so it is not where the other one is.
    assert_eq!(paste(&mut world, "keep"), ["path"]);
    let [new, old] = [to, from].map(|id| without_ids(&line(&layers(&world, id).write())));
    assert_eq!(new, old);
}

/// The same with some layers of which none or not all of one covers what stands there.
#[test]
fn whatever_shows_where_it_stands_begins_there_too() {
    let mut dice = Dice(62);
    let mut told = 0;
    for round in 0..300 {
        let mut life = match round % 2 {
            0 => Life::new(&mut dice, 4),
            _ => Life::with_hidden(&mut dice, 4),
        };
        // It adds, or it comes in, or one sees half of it.
        for layer in &mut life.motion_mut().takes[0].layers {
            if (layer.mode.as_str(), &layer.weight) != ("over", &Value::Fixed(1.0)) {
                continue;
            }
            match dice.below(5) {
                0 => layer.weight = Value::Fixed(0.5),
                1 => {
                    let mut keys = some_keys(&mut dice, &["line"], &|dice, _| whole(part(dice)));
                    keys[0].v = [0.0, 0.5][dice.below(2)];
                    keys.iter_mut()
                        .for_each(|key| (key.r#in, key.out) = (None, None));
                    layer.weight = Value::Keys(kino_document::Keys {
                        keys,
                        ..Default::default()
                    });
                }
                _ => layer.mode = "add".into(),
            }
        }
        life.world.project.check();
        let (to, was) = (life.other(&mut dice), life.copy());
        let args = format!(r#"{{"from":"{}","to":["{to}"],{SEED}}}"#, life.id);
        life.world.run("motion.paste", &args).unwrap();
        let left = life.world.history.take_left();
        assert!(left.iter().all(|one| one.what == "path"), "{left:?}");
        told += left.len();

        let (project, begin) = (&life.world.project, was.ends()[0]);
        let stands = *project.placements[&to].1.at.p.fixed().unwrap();
        near(p(project, to, begin), stands, 1e-6, &format!("{round}"));
        // Only those that somebody sees.
        let layers = was.motion().layers();
        let solo = layers.iter().any(|layer| layer.on && layer.solo);
        let mut seen = layers.iter().filter(|one| one.on && (one.solo || !solo));
        if seen.clone().all(|layer| layer.weight.fixed().is_some())
            || seen.any(|one| {
                let path = one.position.as_ref().and_then(|is| is.path.as_ref());
                one.mode == "add" && one.weight.fixed().is_some() && path.is_some()
            })
        {
            assert!(left.is_empty(), "{round}: {left:?}");
        }
        let apart = was.times(&mut dice, 20).into_iter().map(|t| {
            let by = |id| subtract(p(project, id, t), p(project, id, begin));
            length(subtract(by(to), by(life.id)))
        });
        let apart = apart.fold(0.0, f64::max);
        assert!(!left.is_empty() || apart < 1e-3, "{round}: {apart}");
    }
    assert!((10..100).contains(&told), "{told}");
}

/// An arm takes a camera away from where it stands. A path makes up for that, also one that adds.
#[test]
fn a_camera_begins_where_another_one_stands_or_it_is_said() {
    let arm =
        r#"camera.setRig {"placement":"$wide","level":"arm","values":{"length":2,"raise":30}}"#;
    let path = r#"
motion.setPointAt {"placement":"$wide","t":0,"p":[1,2,3]}
motion.setPointAt {"placement":"$wide","t":705600000,"p":[4,2,3]}
camera.addSpan {"placement":"$wide","level":"base","t":1411200000,"blend":352800000,"kind":"stay","p":[9,3,1]}
"#;
    let off = r#"camera.setRig {"placement":"$wide","level":"base","on":false}"#;
    for (lines, adds, what) in [
        (format!("{path}{arm}\n"), false, &[][..]),
        (format!("{path}{arm}\n"), true, &[]),
        (format!("{path}{arm}\n{off}\n"), true, &["camera"]),
        (format!("{arm}\n"), false, &["camera"]),
    ] {
        let mut world = world(&lines);
        let wide = world.wide();
        let (scene, is) = world.project.placements[&wide].clone();
        let motion = world.project.motions.get_mut(&(scene, wide)).unwrap();
        if adds {
            motion.takes[0].layers[0].mode = "add".into();
        }
        world.project.check();
        let to = "pl_00000000000000000000000062";
        let args = format!(
            r#"{{"id":"{to}","scene":"{scene}","entity":"{}","p":[-3,1,7]}}"#,
            is.entity
        );
        world.run("placement.drop", &args).unwrap();
        let args = format!(r#"{{"from":"{wide}","to":["{to}"],{SEED}}}"#);
        world.run("motion.paste", &args).unwrap();
        let left = world.history.take_left();
        let left: Vec<_> = left.iter().map(|one| one.what).collect();
        assert_eq!(left, what, "{lines}");
        let to = PlacementId::parse(to).unwrap();
        let at = |id, t| p(&world.project, id, t);
        if what.is_empty() {
            near(at(to, 0), [-3.0, 1.0, 7.0], 1e-6, &lines);
            for t in [0, SECOND / 2, SECOND, 2 * SECOND, 3 * SECOND] {
                let by = |id| subtract(at(id, t), at(id, 0));
                near(by(to), by(wide), 1e-5, &format!("{t}: {lines}"));
            }
        }
    }
}

#[test]
fn others_go_where_it_goes_whatever_they_go_along_with() {
    let mut dice = Dice(46);
    for round in 0..100 {
        let mut life = Life::new(&mut dice, 1);
        let mut axes = some_axes(&mut dice);
        for axis in axes.all_mut() {
            axis.keys = some_keys(&mut dice, &["line"], &|dice, _| whole(part(dice) * 80.0));
        }
        let facing = life.motion_mut().takes[0].layers[0]
            .facing
            .get_or_insert_default();
        (facing.along, facing.axes) = (None, Some(axes));
        let (other, parent) = (life.other(&mut dice), life.other(&mut dice));
        let args = format!(
            r#"{{"from":"{}","to":["{other}"],"place":"keep",{SEED}}}"#,
            life.id
        );
        let was = life.copy();
        life.world.run("motion.paste", &args).unwrap();
        let [new, old] = [other, life.id].map(|id| {
            let layers = life.world.project.motions[&(life.scene, id)].layers();
            without_ids(&line(&layers.to_vec().write()))
        });
        assert_eq!(new, old);

        life = was;
        let more = format!(r#"{{"placement":"{other}","parent":"{parent}"}}"#);
        life.world.run("placement.setParent", &more).unwrap();
        life.world.run("motion.paste", &args).unwrap();
        assert!(life.world.history.take_left().is_empty());
        let (project, keys) = (
            &life.world.project,
            life.motion().layers()[0].turning().unwrap(),
        );
        let keys: Vec<_> = keys.moments().map(Time::flicks).collect();
        for t in life
            .times(&mut dice, 10)
            .into_iter()
            .chain(keys.iter().copied())
        {
            near(
                p(project, other, t),
                p(project, life.id, t),
                1e-5,
                &format!("{round} at {t}"),
            );
            let facing = |id| {
                whereabouts(project, id, Time::from_flicks(t))
                    .unwrap()
                    .facing
            };
            // Between its keys it is as near as wherever angles are fitted.
            let off = if keys.contains(&t) { 1e-8 } else { 2e-3 };
            near(
                facing(other),
                facing(life.id),
                off,
                &format!("{round} turned at {t}"),
            );
        }
    }
}

#[test]
fn what_another_one_cannot_have_is_left_out_and_said() {
    let keys = r#"
motion.setValueKey {"of":"$wide","field":"body.lens","t":0,"v":35}
motion.setValueKey {"of":"$wide","field":"body.lens","t":705600000,"v":50}
"#;
    let mut world = world(&format!("{RIDE}{keys}"));
    let [wide, moving, ball] = [world.wide(), world.number(1), world.number(2)];
    let scene = world.project.placements[&wide].0;
    // A camera that looks at the box, for the box itself and for one in another scene.
    let look = format!(r#"{{"placement":"{wide}","kind":"at","target":"{moving}"}}"#);
    world.run("motion.setFacing", &look).unwrap();
    let place = world.project.scenes[&scene].location;
    let other =
        format!(r#"{{"id":"sc_00000000000000000000000009","name":"B","location":"{place}"}}"#);
    world.run("scene.create", &other).unwrap();
    let entity = world.project.placements[&ball].1.entity;
    let far = "pl_00000000000000000000000009";
    let args = format!(
        r#"{{"id":"{far}","scene":"sc_00000000000000000000000009","entity":"{entity}","p":[1,2,3]}}"#
    );
    world.run("placement.drop", &args).unwrap();
    let there = whereabouts(&world.project, moving, Time::default())
        .unwrap()
        .p;
    let args = format!(r#"{{"from":"{wide}","to":["{moving}","{far}"],{SEED}}}"#);
    world.run("motion.paste", &args).unwrap();
    let left = world.history.take_left();
    assert_eq!(world.project.broken().len(), 0);
    let far = PlacementId::parse(far).unwrap();
    for id in [moving, far] {
        let mut all: Vec<_> = left.iter().filter(|one| one.placement == id).collect();
        all.sort_by_key(|one| one.what);
        let what: Vec<_> = all.iter().map(|one| one.what).collect();
        assert_eq!(what, ["camera", "target", "value"], "{all:?}");
        let t = Time::from_flicks(SECOND);
        let is = whereabouts(&world.project, id, t).unwrap();
        let way = subtract(there, is.p);
        near(is.facing, way.map(|x| x / length(way)), 1e-6, "looks");
    }
}

/// A box has three measures and a plane two, by the same name.
#[test]
fn a_value_of_another_sort_is_left_out_and_said() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let mut all = Vec::new();
    for (n, shape, v) in [
        (1, "box", "[1,2,3]"),
        (2, "plane", "[4,5]"),
        (3, "box", "[1,1,1]"),
    ] {
        let [entity, id] = ["en", "pl"].map(|kind| format!("{kind}_0000000000000000000000090{n}"));
        let args = format!(
            r#"{{"id":"{entity}","name":"{n}","kind":"shape","body":{{"shape":"{shape}"}}}}"#
        );
        world.run("entity.create", &args).unwrap();
        let args =
            format!(r#"{{"id":"{id}","scene":"{scene}","entity":"{entity}","p":[{n},0,0]}}"#);
        world.run("placement.drop", &args).unwrap();
        let [take, layer] = ["tk", "ly"].map(|kind| format!("{kind}_0000000000000000000000090{n}"));
        let args = format!(
            r#"{{"of":"{id}","field":"body.params.size","t":0,"v":{v},"take":"{take}","layer":"{layer}"}}"#
        );
        world.run("motion.setValueKey", &args).unwrap();
        all.push(PlacementId::parse(&id).unwrap());
    }
    for (from, to, wanted) in [(0, 1, &["value"][..]), (1, 0, &["value"]), (0, 2, &[])] {
        let args = format!(r#"{{"from":"{}","to":["{}"],{SEED}}}"#, all[from], all[to]);
        world.run("motion.paste", &args).unwrap();
        let left = world.history.take_left();
        let left: Vec<_> = left.iter().map(|one| one.what).collect();
        assert_eq!(left, wanted, "{from} {to}");
        let layers = world.project.motions[&(scene, all[to])].layers();
        assert_eq!(layers[0].channels.len(), 1 - wanted.len());
        world.run("history.undo", "{}").unwrap();
    }
}

#[test]
fn a_paste_that_cannot_be_is_none_at_all() {
    let mut life = Life::new(&mut Dice(47), 1);
    let (id, other) = (life.id, life.other(&mut Dice(48)));
    let before = life.files();
    for (from, to, code) in [
        (id, String::new(), Code::BadValue),
        (id, format!(r#""{other}","{other}""#), Code::BadValue),
        (id, format!(r#""{other}","{id}""#), Code::BadValue),
        (
            id,
            format!(r#""{other}","pl_00000000000000000000000099""#),
            Code::UnknownId,
        ),
        (other, format!(r#""{id}""#), Code::BadValue),
    ] {
        let args = format!(r#"{{"from":"{from}","to":[{to}],{SEED}}}"#);
        assert_eq!(
            life.world.run("motion.paste", &args).unwrap_err().code,
            code,
            "{args}"
        );
        assert!(life.files() == before);
    }
    // What somebody wrote by hand is not written once more.
    let row = r#"{"field":"materials.main.base.base_metalness","keys":[{"t":0,"v":2}]}"#;
    let row = Json::read(row, 1).unwrap().to().unwrap();
    life.motion_mut().takes[0].layers[0].channels = vec![row];
    life.world.project.check();
    let before = life.files();
    let args = format!(r#"{{"from":"{id}","to":["{other}"],{SEED}}}"#);
    let refusal = life.world.run("motion.paste", &args).unwrap_err();
    assert_eq!(refusal.code, Code::OutOfRange);
    assert!(refusal.say.contains("base_metalness") && life.files() == before);
}

#[test]
fn more_time_is_the_same_only_slower() {
    let mut dice = Dice(49);
    for round in 0..300 {
        let mut life = Life::new(&mut dice, 4);
        let (was, rate) = (life.copy(), [2.0, 1.37, 0.5][round % 3]);
        let more = format!(r#","rate":{rate}"#);
        let Ok(left) = life.does("motion.stretch", &more) else {
            // Two of its points were only two milliseconds apart.
            assert!(rate < 1.0 && life.files() == was.files());
            continue;
        };
        assert!(left.is_empty());
        let a = was.ends()[0];
        let then = |t: i64| a + ((t - a) as f64 * rate).round() as i64;
        assert_eq!(life.ends(), was.ends().map(then));
        for t in was.times(&mut dice, 20) {
            // A jump can come one flick earlier or later.
            near(life.p(then(t)), was.p(t), 1e-4, &format!("{round} at {t}"));
        }
        if rate == 2.0 {
            life.did("motion.stretch", r#","rate":0.5"#);
            assert!(life.files() == was.files(), "{round}");
        }
    }
}

#[test]
fn two_that_would_be_too_close_are_named() {
    let ms = SECOND / 1000;
    let mut layer = some_layer(&mut Dice(3), 0);
    layer.channels.clear();
    let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
    path.points.truncate(2);
    for (at, point) in path.points.iter_mut().enumerate() {
        (point.t, point.stay) = (
            Some(Time::from_flicks((90 + 10 * at as i64) * ms)),
            Time::default(),
        );
        point.name = Some(["Door", "Wall"][at].into());
    }
    layer.facing = None;
    let mut life = Life::with(layer);
    let keys = |t: i64| {
        let keys = format!(
            r#"[{{"t":{t},"v":[1,1,1]}},{{"t":{},"v":[2,2,2]}}]"#,
            t + 10 * ms
        );
        let row = format!(r#"{{"field":"at.s","keys":{keys}}}"#);
        vec![Json::read(&row, 1).unwrap().to::<Channel>().unwrap()]
    };
    for (t, wanted) in [(200, ["\"Door\"", "0.090s"]), (30, ["\"at.s\"", "0.030s"])] {
        life.motion_mut().takes[0].layers[0].channels = keys(t * ms);
        life.world.project.check();
        let before = life.files();
        let refusal = life.does("motion.stretch", r#","rate":0.05"#).unwrap_err();
        assert_eq!(refusal.code, Code::TimeOrder);
        assert!(
            wanted.iter().all(|word| refusal.say.contains(word)),
            "{}",
            refusal.say
        );
        assert!(life.files() == before);
    }
    for (name, more) in [
        ("motion.stretch", r#","rate":0"#),
        ("motion.stretch", r#","rate":1e300"#),
        ("motion.shift", r#","by":9223372036854775807"#),
    ] {
        assert_eq!(
            life.does(name, more).unwrap_err().code,
            Code::OutOfRange,
            "{more}"
        );
    }
}

#[test]
fn later_is_the_same_to_the_last_bit() {
    let mut dice = Dice(50);
    for round in 0..300 {
        let mut life = Life::new(&mut dice, 4);
        let (was, by) = (life.copy(), [SECOND, -SECOND][round % 2]);
        life.did("motion.shift", &format!(r#","by":{by}"#));
        for t in was.times(&mut dice, 20) {
            assert_eq!(life.p(t + by), was.p(t), "{round} at {t}");
            same_values(&life, [t + by, t], &was, 0.0);
        }
        life.did("motion.shift", &format!(r#","by":{}"#, -by));
        assert!(life.files() == was.files());
    }
}

#[test]
fn what_stands_still_again_is_where_it_was_placed() {
    let mut dice = Dice(51);
    for _ in 0..100 {
        let mut life = Life::new(&mut dice, 4);
        let at = life.stands().at.clone();
        let values: usize = life
            .motion()
            .layers()
            .iter()
            .map(|is| is.channels.len())
            .sum();
        life.did("motion.clear", r#","keep":"start""#);
        assert_eq!(life.stands().at, at);
        let [a, b] = [0, 9 * SECOND].map(|t| life.p(t));
        assert!(a == b && a == *at.p.fixed().unwrap());
        let motion = life.world.project.motions.get(&(life.scene, life.id));
        assert_eq!(motion.is_some(), values > 0);
        let layers = motion.map_or(&[][..], Motion::layers);
        assert_eq!(
            layers.iter().map(|is| is.channels.len()).sum::<usize>(),
            values
        );
        assert!(layers.iter().all(|is| (is.position.is_none() && is.facing.is_none())
            && !is.channels.is_empty()));
        life.world.run("history.undo", "{}").unwrap();
    }
    let mut life = Life::new(&mut dice, 1);
    let both = life.does("motion.clear", r#","keep":"start","p":[1,2,3]"#);
    let never = life.does("motion.clear", r#","keep":"now""#);
    assert_eq!(
        [both, never].map(|is| is.unwrap_err().code),
        [Code::BadValue; 2]
    );
}

/// Keys take what a fixed value does, only that what grows can begin with nothing. What a layer
/// adds can be anything.
#[test]
fn a_key_is_only_what_there_can_be() {
    for (n, field, v, is_wrong) in [
        (3, "body.lens", "0", true),
        (1, "body.params.size", "[-1,1,1]", true),
        (1, "materials.main.base.specular_roughness", "2", true),
        (1, "body.params.size", "[0,0,0]", false),
    ] {
        let mut world = World::new();
        let id = world.number(n);
        let before = world.project.to_files();
        let new =
            r#""take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#;
        let args = format!(r#"{{"of":"{id}","field":"{field}","t":0,"v":{v},{new}}}"#);
        let said = world.run("motion.setValueKey", &args);
        assert_eq!(
            said.is_err_and(|why| why.code == Code::OutOfRange),
            is_wrong,
            "{args}"
        );
        assert_eq!(world.project.to_files() == before, is_wrong);
        // In any other way it is the same.
        let row = format!(r#"[{{"field":"{field}","keys":[{{"t":0,"v":{v}}}]}}]"#);
        let layer = r#"{"id":"ly_00000000000000000000000001"}"#;
        let take =
            format!(r#"{{"id":"tk_00000000000000000000000001","range":[0,9],"layers":[{layer}]}}"#);
        let to = format!(r#"{{"placement":"{id}","takes":[{take}]}}"#);
        let scene = world.project.placements[&id].0;
        let motion: Motion = Json::read(&to, 1).unwrap().to().unwrap();
        world.project.motions.insert((scene, id), motion);
        world.project.check();
        let path = r#"["takes",0,"layers",0,"channels"]"#;
        let args = format!(r#"{{"of":"{id}/motion","path":{path},"to":{row}}}"#);
        let said = world.run("value.set", &args);
        assert_eq!(
            said.is_err_and(|why| why.code == Code::OutOfRange),
            is_wrong,
            "{args}"
        );
    }
    let mut world = World::new();
    let camera = world.number(3);
    let layer = "ly_00000000000000000000000009";
    let take = r#""take":"tk_00000000000000000000000009""#;
    let args = format!(r#"{{"placement":"{camera}","layer":"{layer}","mode":"add",{take}}}"#);
    world.run("layer.add", &args).unwrap();
    // It is 35 without that one.
    let key = format!(r#"{{"of":"{camera}","field":"body.lens","t":0,"v":25,"into":"{layer}"}}"#);
    world.run("motion.setValueKey", &key).unwrap();
    let motion = world
        .project
        .motions
        .values()
        .find(|is| is.placement == camera);
    let layers = motion.unwrap().layers();
    assert_eq!(layers[0].channels[0].keys[0].v, (-10.0).write());
}

/// What was put into a layer below another one is right for as much of it as is seen. It stays when
/// the other one loses its keys, and is only listed then.
#[test]
fn a_key_that_was_there_before_stops_nothing() {
    let below = r#"
motion.setValueKey {"of":"$wide","field":"body.lens","t":0,"v":35}
"#;
    for all in ["", r#","all":true"#] {
        let mut world = world(below);
        let camera = world.wide();
        let scene = world.project.placements[&camera].0;
        let under = world.project.motions[&(scene, camera)].layers()[0].id;
        let above = "ly_00000000000000000000000009";
        for (name, args) in [
            (
                "layer.add",
                format!(r#""placement":"{camera}","layer":"{above}""#),
            ),
            (
                "layer.set",
                format!(r#""placement":"{camera}","layer":"{above}","weight":0.5"#),
            ),
            (
                "motion.setValueKey",
                format!(r#""of":"{camera}","field":"body.lens","t":0,"v":100,"into":"{above}""#),
            ),
            (
                "motion.setValueKey",
                format!(r#""of":"{camera}","field":"body.lens","t":0,"v":20,"into":"{under}""#),
            ),
        ] {
            world
                .run(name, &format!("{{{args}}}"))
                .unwrap_or_else(|why| panic!("{name}: {why:?}"));
        }
        // What is off hides nothing.
        for (on, listed) in [(false, 1), (true, 0)] {
            let args = format!(r#"{{"placement":"{camera}","layer":"{above}","on":{on}}}"#);
            world.run("layer.set", &args).unwrap();
            assert_eq!(world.project.broken().len(), listed);
        }
        let args =
            format!(r#"{{"of":"{camera}","field":"body.lens","into":"{above}","t":0{all}}}"#);
        world.run("motion.deleteKeys", &args).unwrap();
        assert_eq!(world.project.broken().len(), 1);
        // What is written anew is still refused.
        let args = format!(
            r#"{{"of":"{camera}","field":"body.lens","t":{SECOND},"v":-60,"into":"{under}"}}"#
        );
        let refusal = world.run("motion.setValueKey", &args).unwrap_err();
        assert_eq!(refusal.code, Code::OutOfRange);
    }
}

/// What each thing of the scene looks like in a picture of this moment.
fn seen(life: &Life, t: i64) -> kino_evaluate::SceneMoment {
    kino_evaluate::evaluate_scene(&life.world.project, life.scene, None, Time::from_flicks(t))
}

#[test]
fn what_stays_here_is_seen_as_it_was() {
    let mut dice = Dice(52);
    for round in 0..300 {
        let mut life = Life::new(&mut dice, 4);
        for layer in &mut life.motion_mut().takes[0].layers {
            layer.solo = dice.below(5) == 0;
        }
        let q = life.stands().at.q.clone();
        life.stands().at.q = match round % 2 {
            0 => Value::Fixed(Turn::Angles(
                [10.0, -70.0, 20.0],
                AxisOrder::ALL[round % 6].1,
            )),
            _ => q,
        };
        if round % 3 > 0 {
            let parent = life.other(&mut dice);
            if round % 3 == 2 {
                let args = format!(r#"{{"from":"{}","to":["{parent}"],{SEED}}}"#, life.id);
                life.world.run("motion.paste", &args).unwrap();
            }
            life.stands().parent = Some(kino_document::Parent {
                placement: parent,
                ..Default::default()
            });
        }
        life.stands().clock = match round % 5 {
            0 => clock(r#"{"rate":[-1,2],"shift":705600000,"hold":[{"at":0,"len":352800000}]}"#),
            _ => kino_document::Clock::default(),
        };
        life.world.project.check();
        let was = life.copy();
        let t = (was.times(&mut dice, 1)[0] / (SECOND / 24)) * (SECOND / 24);
        life.did("motion.clear", &format!(r#","keep":"now","t":{t}"#));

        let [new, mut old] = [&life, &was].map(|life| seen(life, t));
        let number = old.numbers.iter().position(|id| *id == life.id).unwrap() as u32;
        let is = |seen: &kino_evaluate::SceneMoment| {
            seen.moment.all().find(|one| one.number == number).cloned()
        };
        if let (Some(new), Some(was)) = (is(&new), is(&old)) {
            near(new.place.at, was.place.at, 1e-9, &format!("{round} at {t}"));
            let [a, b] = [new.place.turn, was.place.turn].map(|turn| turn.columns());
            for (a, b) in a.into_iter().flatten().zip(b.into_iter().flatten()) {
                assert!(
                    (a - b).abs() <= 1e-7 * b.abs().max(1.0),
                    "{round} at {t}: {a} {b}"
                );
            }
        }
        // Everything else is the same.
        let things = old.moment.things.iter_mut().zip(&new.moment.things);
        for (was, new) in things.filter(|(was, _)| was.number == number) {
            was.place = new.place;
        }
        let without = |seen: &kino_evaluate::SceneMoment| {
            let all = seen.moment.all().filter(|one| one.number != number);
            all.cloned().collect::<Vec<_>>()
        };
        assert_eq!(without(&new), without(&old), "{round}");
        assert_eq!(is(&new).is_some(), is(&old).is_some());

        let motion = life.world.project.motions.get(&(life.scene, life.id));
        let layers = motion.map_or(&[][..], Motion::layers);
        assert!(
            layers
                .iter()
                .all(|is| is.position.is_none() && is.facing.is_none())
        );
        let rows = |layers: &[Layer]| {
            let all = layers.iter().flat_map(|layer| layer.channels.clone());
            all.collect::<Vec<_>>()
        };
        assert_eq!(rows(layers), rows(was.motion().layers()));
        life.world.run("history.undo", "{}").unwrap();
        assert!(life.files() == was.files());
    }
}

fn clock(json: &str) -> kino_document::Clock {
    Json::read(json, 1).unwrap().to().unwrap()
}

/// Its head turns away from where it goes, and the hand shakes. Both do so once more afterwards.
const TURNED: &str = r#"
motion.setPointAt {"placement":"$wide","t":0,"p":[0,2.2,14]}
motion.setPointAt {"placement":"$wide","t":1411200000,"p":[2,2,12]}
motion.setPointAt {"placement":"$wide","t":2822400000,"p":[3,2.5,9]}
motion.setFacing {"placement":"$wide","kind":"along"}
camera.addSpan {"placement":"$wide","level":"arm","t":705600000,"blend":705600000,"kind":"arm","values":{"length":2,"raise":30,"swing":20}}
camera.setRig {"placement":"$wide","level":"head","values":{"pan":25,"tilt":10}}
camera.setShake {"placement":"$wide","seed":3}
"#;

#[test]
fn a_camera_on_an_arm_stays_where_it_is_seen_from() {
    let slow = r#"clock.set {"placement":"$wide","rate":[1,2],"shift":-352800000}"#;
    let all = [RIDE.into(), TURNED.into(), format!("{TURNED}{slow}\n")];
    let times = [0, SECOND, 2 * SECOND + SECOND / 24];
    for (lines, t) in all.iter().flat_map(|lines| times.map(|t| (lines, t))) {
        let mut world = world(lines);
        let id = world.wide();
        let was = world.eye(t);
        let args = format!(r#"{{"placement":"{id}","keep":"now","t":{t}}}"#);
        world.run("motion.clear", &args).unwrap();
        for (new, was) in world.eye(t).into_iter().zip(was) {
            near(new, was, 1e-7, &format!("at {t}: {lines}"));
        }
        let (scene, _) = world.project.placements[&id];
        let layers = world.project.motions[&(scene, id)].layers();
        assert!(
            layers
                .iter()
                .all(|is| is.position.is_none() && is.facing.is_none())
        );
        assert!(layers.iter().any(|is| is.rig.is_some()));
    }
}

/// A camera that walks, then goes behind the box, a little late, and stays where it is from 2 s on.
fn follower() -> World {
    let mut world = world(
        r#"
motion.setPointAt {"placement":"$wide","t":0,"p":[0,2.2,14]}
motion.setPointAt {"placement":"$wide","t":2822400000,"p":[3,2.5,9]}
"#,
    );
    let (id, moving) = (world.wide(), world.number(1));
    for args in [
        format!(r#""target":"{moving}","side":"back","distance":6,"soft":1"#),
        format!(
            r#""kind":"world","fromHere":true,"t":{},"blend":{}"#,
            2 * SECOND,
            SECOND / 2
        ),
    ] {
        let args = format!(r#"{{"placement":"{id}",{args}}}"#);
        world.run("camera.follow", &args).unwrap();
    }
    world
}

fn followed(world: &World, id: PlacementId) -> kino_document::Position {
    let (scene, _) = world.project.placements[&id];
    let layers = world.project.motions[&(scene, id)].layers();
    layers[0].position.clone().unwrap()
}

/// What each command on a whole motion makes of something that follows something else.
#[test]
fn what_is_followed_goes_along_or_it_is_said() {
    let mut world = follower();
    let id = world.wide();
    let was = followed(&world, id);
    for (name, more, [from, blend], wanted) in [
        (
            "motion.shift",
            format!(r#","by":{SECOND}"#),
            [6, 1],
            &[][..],
        ),
        ("motion.stretch", r#","rate":2"#.into(), [8, 2], &[]),
        ("motion.reverse", String::new(), [4, 1], &["path"]),
        ("motion.mirror", String::new(), [4, 1], &["path"]),
    ] {
        let args = format!(r#"{{"placement":"{id}"{more}}}"#);
        world.run(name, &args).unwrap();
        let left = world.history.take_left();
        let left: Vec<_> = left.iter().map(|one| one.what).collect();
        assert_eq!(left, wanted, "{name}");
        let is = followed(&world, id);
        let half = |t: Time| t.flicks() * 2 / SECOND;
        let span = &is.spans[0];
        assert_eq!([span.range.from, span.blend].map(half), [from, blend]);
        assert_eq!(span.range.end, None);
        assert_eq!(
            (&is.follow, &span.follow),
            (&was.follow, &was.spans[0].follow)
        );
        world.run("history.undo", "{}").unwrap();
    }
}

/// It is where it was seen at that moment, late as it came, and follows nothing any more.
#[test]
fn what_follows_stays_here_when_that_is_gone() {
    for t in [0, SECOND, 2 * SECOND + SECOND / 24, 3 * SECOND] {
        let mut world = follower();
        let id = world.wide();
        let t = Time::from_flicks(t);
        let was = whereabouts(&world.project, id, t).unwrap().p;
        let args = format!(r#"{{"placement":"{id}","keep":"now","t":{}}}"#, t.flicks());
        world.run("motion.clear", &args).unwrap();
        let (scene, _) = world.project.placements[&id];
        assert!(!world.project.motions.contains_key(&(scene, id)));
        for t in [Time::default(), t] {
            let is = whereabouts(&world.project, id, t).unwrap().p;
            near(is, was, 1e-6, &format!("{t:?}"));
        }
    }
}

/// Another one follows the same. What that is itself, and what stands in another scene, follows
/// nothing and stays.
#[test]
fn another_one_follows_the_same_or_stays_and_says_so() {
    let mut world = follower();
    let [wide, moving, ball] = [world.wide(), world.number(1), world.number(2)];
    let (scene, _) = world.project.placements[&wide];
    let place = world.project.scenes[&scene].location;
    let other =
        format!(r#"{{"id":"sc_00000000000000000000000009","name":"B","location":"{place}"}}"#);
    world.run("scene.create", &other).unwrap();
    let entity = world.project.placements[&ball].1.entity;
    let far = "pl_00000000000000000000000009";
    let args = format!(
        r#"{{"id":"{far}","scene":"sc_00000000000000000000000009","entity":"{entity}","p":[1,2,3]}}"#
    );
    world.run("placement.drop", &args).unwrap();
    let far = PlacementId::parse(far).unwrap();
    let at = |world: &World, id, t| p(&world.project, id, t);
    let was = [0, SECOND, 3 * SECOND].map(|t| at(&world, wide, t));
    let args =
        format!(r#"{{"from":"{wide}","to":["{ball}","{moving}","{far}"],"place":"keep",{SEED}}}"#);
    world.run("motion.paste", &args).unwrap();
    let left = world.history.take_left();
    assert_eq!(world.project.broken().len(), 0);
    let of = |id| left.iter().filter(move |one| one.placement == id);
    assert_eq!(of(ball).count(), 0, "{left:?}");
    for id in [moving, far] {
        assert!(
            of(id).all(|one| one.what == "path") && of(id).count() == 1,
            "{left:?}"
        );
        assert_eq!(followed(&world, id).follow.unwrap().target.placement, None);
        near(at(&world, id, 0), was[0], 1e-5, "stays there");
        near(at(&world, id, SECOND), was[0], 1e-5, "stays there later");
    }
    // It follows the box, which stands still now.
    let is = followed(&world, ball);
    assert_eq!(is.follow, followed(&world, wide).follow);
    world.run("history.undo", "{}").unwrap();
    let args = format!(r#"{{"from":"{wide}","to":["{ball}"],{SEED}}}"#);
    world
        .run("motion.paste", &args.replace("}", r#","place":"keep"}"#))
        .unwrap();
    for (t, was) in [0, SECOND, 3 * SECOND].into_iter().zip(was) {
        near(at(&world, ball, t), was, 1e-5, "follows the same");
    }
    world.run("history.undo", "{}").unwrap();
    world.run("motion.paste", &args).unwrap();
    let left = world.history.take_left();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].what == "path" && left[0].why.contains("begins here"));
}

/// What goes on without a beginning still does so later, longer and the other way around.
#[test]
fn what_never_begins_still_never_does() {
    let camera = r#"camera.addSpan {"placement":"$wide","level":"arm","t":0,"kind":"arm","values":{"length":2}}"#;
    let mut world = world(&format!("{RIDE}{camera}\n"));
    let id = world.wide();
    let args = format!(
        r#"{{"of":"{id}/motion","path":["takes",0,"layers",0,"rig","arm",0,"range"],"to":[null,{}]}}"#,
        2 * SECOND
    );
    world.run("value.set", &args).unwrap();
    for (name, more, end) in [
        ("motion.shift", format!(r#","by":{SECOND}"#), 3),
        ("motion.stretch", r#","rate":2"#.into(), 4),
        ("motion.reverse", String::new(), 2),
        ("motion.mirror", String::new(), 2),
    ] {
        let args = format!(r#"{{"placement":"{id}"{more}}}"#);
        world.run(name, &args).unwrap();
        let wanted = format!(r#""range":[null,{}]"#, end * SECOND);
        let is = line(&world.rig().write());
        assert!(is.contains(&wanted), "{name}: {is}");
        world.run("history.undo", "{}").unwrap();
    }
    let ball = world.number(2);
    let args = format!(r#"{{"from":"{id}","to":["{ball}"],{SEED}}}"#);
    world.run("motion.paste", &args).unwrap();
    let args = format!(r#"{{"placement":"{id}","keep":"now","t":{SECOND}}}"#);
    let was = world.eye(SECOND);
    world.run("motion.clear", &args).unwrap();
    for (new, was) in world.eye(SECOND).into_iter().zip(was) {
        near(new, was, 1e-7, "stays");
    }
}
