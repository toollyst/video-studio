//! Two layers as one: every picture stays as it was, or nothing changes and somebody hears why.

use std::collections::BTreeSet;

use kino_document::{
    Field, Json, Keyed, Layer, LayerId, PlacementId, Project, SceneId, SceneLength, Turn,
};
use kino_evaluate::{Kept, end_of, numbers_of, said};
use kino_math::{FLICKS_PER_SECOND, Time, atan2, dot, length, subtract};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::random::Dice;
use crate::*;

const COLOR: &str = "materials.main.base.base_color";
const SECOND: i64 = FLICKS_PER_SECOND;
const RED: &str = r#"{"space":"acescg","v":[1,0.2,0.3]}"#;
/// A color as only a newer version knows it.
const NEWER: &str = r#"{"space":"zz2030","v":[0.1,0.2,0.3]}"#;

pub(crate) fn part(dice: &mut Dice) -> f64 {
    dice.below(1 << 30) as f64 / f64::from(1 << 30)
}

pub(crate) fn layer_id(n: usize) -> LayerId {
    LayerId::new(n as u64 + 1, [3; 10])
}

pub(crate) fn read<T: Field + Default + 'static>(json: &str) -> T {
    Json::read(json, 1)
        .unwrap()
        .to()
        .unwrap_or_else(|_| panic!("{json}"))
}

/// Keys at some of these moments, in all their shapes.
fn keys(dice: &mut Dice, times: &[i64], v: &mut dyn FnMut(&mut Dice) -> String) -> String {
    let mut all = Vec::new();
    for t in times {
        let shape = ["auto", "line", "step", "jump", "free"][dice.below(5)];
        let mut handles = String::new();
        if shape == "free" && dice.below(2) == 0 {
            handles = format!(r#","out":{{"t":{},"v":{}}}"#, SECOND / 20, v(dice));
        }
        all.push(format!(
            r#"{{"t":{t},"v":{},"shape":"{shape}"{handles}}}"#,
            v(dice)
        ));
    }
    format!(r#""keys":[{}]"#, all.join(","))
}

fn number(dice: &mut Dice, far: f64) -> String {
    format!("{:?}", (part(dice) * 2.0 - 1.0) * far)
}

/// A layer with whatever one can say.
fn some_layer(dice: &mut Dice, n: usize) -> Layer {
    let mut t = 0;
    let times: Vec<i64> = (0..1 + dice.below(4))
        .map(|_| {
            t += (dice.below(9) + 1) as i64 * SECOND / 24 + dice.below(3) as i64 * 1_234_567;
            t - SECOND / 24
        })
        .collect();
    let mode = ["add", "over"][dice.below(2)];
    let weight = match dice.below(5) {
        0 | 1 => "1".into(),
        2 | 3 => format!("{:?}", part(dice) * 2.0 - 0.5),
        _ => {
            let mut weight = |dice: &mut Dice| format!("{:?}", part(dice) * 2.0 - 0.5);
            format!("{{{}}}", keys(dice, &times, &mut weight))
        }
    };
    let mut rest = String::new();
    let place = dice.below(6);
    if place == 0 {
        let each = ["x", "y", "z"].map(|axis| {
            let keys = keys(dice, &times, &mut |dice| number(dice, 10.0));
            (dice.below(3) > 0).then(|| format!(r#""{axis}":{{{keys}}}"#))
        });
        let each: Vec<_> = each.into_iter().flatten().collect();
        rest += &format!(r#","position":{{"axes":{{{}}}}}"#, each.join(","));
    } else if place > 2 {
        let points = times.iter().map(|t| {
            let (id, p) = (dice.id("pt"), dice.point());
            let shape = ["auto", "corner", "free"][dice.below(3)];
            let pace = ["\"auto\"", "\"even\"", "\"slow\"", "3.5"];
            let [a, b] = [0; 2].map(|_| pace[dice.below(4)]);
            let stay = if dice.below(5) == 0 { SECOND / 50 } else { 0 };
            let out = [0; 3].map(|_| part(dice) * 4.0 - 2.0);
            format!(
                r#"{{"id":{id},"p":{p},"t":{t},"shape":"{shape}","arrive":{a},"leave":{b},"stay":{stay},"out":{out:?}}}"#
            )
        });
        let points = points.collect::<Vec<_>>().join(",");
        rest += &format!(r#","position":{{"path":{{"points":[{points}]}}}}"#);
    }
    let far = if dice.below(3) == 0 { 400.0 } else { 80.0 };
    let order = ["YXZ", "YXZ", "XYZ", "ZXY"][dice.below(4)];
    let mut axes = Vec::new();
    for axis in ["x", "y", "z"] {
        if dice.below(2) == 0 {
            let keys = keys(dice, &times, &mut |dice| number(dice, far));
            axes.push(format!(r#""{axis}":{{{keys}}},"#));
        }
    }
    let axes = format!(r#""axes":{{{}"order":"{order}"}}"#, axes.concat());
    rest += &match (mode, dice.below(6)) {
        (_, 0..3) => format!(r#","facing":{{{axes}}}"#),
        ("over", 3) => r#","facing":{"along":{}}"#.into(),
        ("over", 4) => format!(
            r#","facing":{{"at":{{"target":{{"p":{}}}}}}}"#,
            dice.point()
        ),
        _ => String::new(),
    };
    let mut rows = Vec::new();
    for field in ["at.s", COLOR, "show.picture"] {
        if dice.below(3) > 0 {
            continue;
        }
        let nits = [r#","nits":300"#, "", "", ""][dice.below(4)];
        let keys = keys(dice, &times, &mut |dice| match field {
            "at.s" => format!("{:?}", [0; 3].map(|_| 0.5 + part(dice))),
            COLOR => {
                format!(
                    r#"{{"space":"acescg","v":{:?}{nits}}}"#,
                    [0; 3].map(|_| part(dice) * 0.4)
                )
            }
            _ => ["true", "false"][dice.below(2)].into(),
        });
        rows.push(format!(r#"{{"field":"{field}",{keys}}}"#));
    }
    let (id, rows, by) = (
        layer_id(n),
        rows.join(","),
        ["layer", "axes"][dice.below(2)],
    );
    read(&format!(
        r#"{{"id":"{id}","name":"Layer {n}","mode":"{mode}","addBy":"{by}","weight":{weight}{rest},"channels":[{rows}]}}"#
    ))
}

/// A box in the two shots, with these layers. It can be in something that is turned, and have a
/// time of its own.
pub(crate) fn world(
    layers: Vec<Layer>,
    parent: bool,
    clock: &str,
) -> (World, SceneId, PlacementId) {
    let mut world = World::new();
    let of = *world.project.motions.keys().next().unwrap();
    let ball = *world.project.placements.keys().nth(2).unwrap();
    let side = *world.project.placements.keys().nth(4).unwrap();
    let mut set = |id: PlacementId, name: &str, to: &str| {
        let is = &mut world.project.placements.get_mut(&id).unwrap().1;
        match name {
            "q" => is.at.q = kino_document::Value::Fixed(read::<Turn>(to)),
            "parent" => is.parent = Some(read(to)),
            _ => is.clock = read(to),
        }
    };
    if parent {
        set(ball, "q", r#"{"e":[30,70,-20],"order":"YXZ"}"#);
        set(of.1, "parent", &format!(r#"{{"placement":"{ball}"}}"#));
    }
    // One that goes along with it.
    set(side, "parent", &format!(r#"{{"placement":"{}"}}"#, of.1));
    if !clock.is_empty() {
        set(of.1, "clock", clock);
    }
    let motion = world.project.motions.get_mut(&of).unwrap();
    motion.takes[0].layers = layers;
    let project = Project::open(&world.project.to_files()).unwrap().0;
    world.project = project;
    (world, of.0, of.1)
}

pub(crate) fn some_world(dice: &mut Dice, count: usize) -> (World, SceneId, PlacementId) {
    let layers = (0..count).map(|n| some_layer(dice, n)).collect();
    let clock = match dice.below(8) {
        0 => r#"{"rate":[1,2]}"#,
        1 => r#"{"rate":[-1,1],"shift":2822400000}"#,
        2 => r#"{"hold":[{"at":352800000,"len":705600000}]}"#,
        3 => r#"{"step":[{"every":2}]}"#,
        _ => "",
    };
    let parent = dice.below(2) == 0;
    world(layers, parent, clock)
}

pub(crate) fn layers(project: &Project, id: PlacementId) -> &[Layer] {
    let all = project.motions.iter().find(|((_, one), _)| *one == id);
    all.map_or(&[], |(_, motion)| motion.layers())
}

fn run(
    world: &mut World,
    name: &str,
    id: PlacementId,
    layer: usize,
    more: &str,
) -> Result<Json, Refusal> {
    let layer = layer_id(layer);
    world.run(
        name,
        &format!(r#"{{"placement":"{id}","layer":"{layer}"{more}}}"#),
    )?;
    Ok(world.history.take_baked().pop().unwrap_or_default())
}

/// How far two of them are off, whatever the commands say: metres, degrees, and values.
#[derive(Debug, Default)]
pub(crate) struct Apart {
    pub far: f64,
    pub turn: f64,
    value: f64,
    /// Of a color or a switch.
    light: f64,
}

/// Every frame of any film with 24, 25, 30, 60 or 120 of them in a second. When it is slowed down
/// so much that there is no room for a key at two of them, those of the last ones.
fn seen_times(project: &Project, scene: SceneId, id: PlacementId) -> Vec<Time> {
    let end = end_of(project, scene).flicks();
    let clock = &project.placements[&id].1.clock;
    let own = |t: i64| clock.own(Time::from_flicks(t)).flicks();
    let every = |many: i64| (0..=end * many / SECOND).map(move |n| n * SECOND / many);
    let mut all: BTreeSet<i64> = every(120).collect();
    let first: BTreeSet<i64> = all.iter().map(|t| own(*t)).collect();
    all.extend(every(25).filter(|t| {
        let near = own(*t) - SECOND / 1000 + 1..own(*t) + SECOND / 1000;
        first.range(near).all(|other| *other == own(*t))
    }));
    all.into_iter().map(Time::from_flicks).collect()
}

pub(crate) fn apart(a: &Project, b: &Project, scene: SceneId, id: PlacementId) -> Apart {
    let mut all = Apart::default();
    let times = seen_times(a, scene, id);
    assert_eq!(end_of(a, scene), end_of(b, scene));
    let ids: Vec<_> = a
        .placements
        .iter()
        .filter(|(_, (at, _))| *at == scene)
        .map(|(id, _)| *id)
        .collect();
    let mut kept = [Kept::default(), Kept::default()];
    let angle = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| {
        let turned = |x: [f64; 3], y: [f64; 3]| {
            atan2(length(kino_math::cross(x, y)), dot(x, y)).to_degrees()
        };
        (0..3).map(|i| turned(a[i], b[i])).fold(0.0, f64::max)
    };
    let fields = [
        ("at.s", Keyed::Numbers(3)),
        (COLOR, Keyed::Color),
        ("show.picture", Keyed::Switch),
    ];
    let has = |field: &str| said(a, id, field, Time::default(), None, true).is_some();
    let fields = fields.into_iter().filter(|(field, _)| has(field));
    let fields: Vec<_> = fields.collect();
    let mut values = vec![Vec::<[Vec<f64>; 2]>::new(); 3];
    for t in times {
        for one in &ids {
            let [x, y] = [a, b]
                .into_iter()
                .zip(&mut kept)
                .map(|(is, kept)| kept.frame_at(is, *one, t))
                .collect::<Vec<_>>()
                .try_into()
                .unwrap();
            let (x, y) = match (x, y) {
                (Ok(x), Ok(y)) => (x, y),
                (Err(_), Err(_)) => continue,
                (x, y) => panic!("{x:?} {y:?}"),
            };
            all.far = all.far.max(length(subtract(x.p, y.p)));
            all.turn = all.turn.max(angle(x.turn, y.turn));
        }
        let own = a.placements[&id].1.clock.own(t);
        for ((field, keyed), values) in fields.iter().zip(&mut values) {
            let is = [a, b].map(|is| {
                let (_, is) = said(is, id, field, own, None, true).unwrap().value();
                match keyed {
                    Keyed::Switch => vec![f64::from(u8::from(is.to::<bool>().unwrap()))],
                    _ => numbers_of(*keyed, &is, false).unwrap(),
                }
            });
            values.push(is);
        }
    }
    for ((_, keyed), values) in fields.iter().zip(values) {
        let count = values.first().map_or(0, |is| is[0].len()).min(3);
        let width = (0..count).map(|i| {
            let each = || values.iter().map(|is| is[0][i]);
            each().fold(f64::MIN, f64::max) - each().fold(f64::MAX, f64::min)
        });
        let width = width.fold(0.0, f64::max).max(1e-2);
        for [x, y] in &values {
            for i in 0..count {
                let off = (x[i] - y[i]).abs();
                match keyed {
                    Keyed::Numbers(_) => all.value = all.value.max(off / width),
                    _ => all.light = all.light.max(off),
                }
            }
            if *keyed == Keyed::Color {
                assert!((x[3] - y[3]).abs() < 0.1, "{x:?} {y:?}");
            }
        }
    }
    all
}

impl Apart {
    pub fn is_near(&self) -> bool {
        self.far <= 1e-4
            && self.turn <= 0.1
            && self.value <= 1.0 / 5000.0
            && self.light <= 1.0 / 512.0
    }
}

/// Random layers on each other, of which any two become one, so many times. Either all looks as
/// it did, or it says why it does not do it and nothing has changed.
fn some_merges(seed: u64, many: usize) {
    let mut dice = Dice(seed);
    let (mut done, mut late, mut rounds) = (0, Vec::new(), 0);
    while done < many && rounds < many * 3 / 2 {
        rounds += 1;
        let count = 2 + dice.below(3);
        let (mut world, scene, id) = some_world(&mut dice, count);
        let n = 1 + dice.below(count - 1);
        let (was, files) = (world.project.clone(), world.project.to_files());
        let said = match run(&mut world, "layer.mergeDown", id, n, "") {
            Err(why) => {
                assert!(world.project.to_files() == files);
                let codes = [Code::BadValue, Code::OutOfRange];
                assert!(codes.contains(&why.code), "{rounds}: {why:?}");
                assert!(WHY.iter().any(|one| why.say.contains(one)), "{why:?}");
                if is_late(&why) {
                    late.push(format!("{rounds}: {}", why.say));
                }
                continue;
            }
            Ok(said) => said,
        };
        done += 1;
        let off = apart(&was, &world.project, scene, id);
        assert!(off.is_near(), "{rounds}: {off:?}");
        let (before, after) = (layers(&was, id), layers(&world.project, id));
        assert_eq!(after.len(), count - 1);
        let one = |layer: &Layer| (layer.id, layer.name.clone());
        assert_eq!(one(&after[n - 1]), one(&before[n - 1]));
        assert_eq!(is(&said, "layer"), after[n - 1].id.write());
        assert_eq!(is(&said, "keys"), keys_in(&after[n - 1..n]).write());
        let most = |name: &str| is(&is(&said, "most"), name).to::<f64>().unwrap();
        assert!(off.far <= most("m") + 1e-9, "{rounds}: {off:?} {said:?}");
        assert!(
            off.turn <= most("degrees") + 1e-6,
            "{rounds}: {off:?} {said:?}"
        );
        let now = world.project.to_files();
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == files);
        world.run("history.redo", "{}").unwrap();
        assert!(world.project.to_files() == now);
    }
    println!("{done} of {rounds}, {}: {late:#?}", late.len());
    assert!(
        done == many && late.len() * 20 <= many,
        "{done} {}",
        late.len()
    );
}

/// Why two of them may not become one.
pub(crate) const WHY: [&str; 6] = [
    "would be",
    "the scene would end at",
    "add in different ways",
    "in different orders",
    "goes from 0 to 1",
    "is how bright a color on the screen is",
];

/// Whether it is not near enough, though nothing else that there is explains it.
pub(crate) fn is_late(why: &Refusal) -> bool {
    let known = ["because a layer above", "when its scene is over"];
    why.say.contains("would be") && !known.iter().any(|one| why.say.contains(one))
}

#[test]
fn any_two_layers_become_one() {
    some_merges(1, 60);
}

#[test]
fn whoever_adds_can_cover_instead_and_back() {
    some_converts(1, 25);
}

macro_rules! many {
    ($($name:ident $of:ident $many:literal $seeds:expr;)*) => { $(
        #[test]
        #[ignore = "takes minutes: cargo test --release -p kino_commands many_ -- --ignored"]
        fn $name() {
            $seeds.for_each(|seed| $of(seed, $many));
        }
    )* };
}
// At the same time they are done sooner.
many! {
    many_layers_become_one_a some_merges 100 1..=3;
    many_layers_become_one_b some_merges 100 4..=6;
    many_layers_become_one_c some_merges 100 7..=10;
    many_layers_cover_instead_and_back some_converts 50 1..=4;
}

/// Layers with an id and a name each, from below. The rest is what they are.
pub(crate) fn these(all: &[&str]) -> Vec<Layer> {
    let layers = all.iter().enumerate().map(|(n, is)| {
        let id = layer_id(n);
        read(&format!(r#"{{"id":"{id}","name":"Layer {n}",{is}}}"#))
    });
    layers.collect()
}

/// A path from point to point, each at a second.
pub(crate) fn path(points: &[(f64, [f64; 3])]) -> String {
    let points = points.iter().enumerate().map(|(n, (t, p))| {
        let t = (t * SECOND as f64) as i64;
        format!(r#"{{"id":"pt_{n:026}","p":{p:?},"t":{t},"shape":"auto"}}"#)
    });
    let points = points.collect::<Vec<_>>().join(",");
    format!(r#""position":{{"path":{{"points":[{points}]}}}}"#)
}

fn row(field: &str, keys: &[(f64, &str)]) -> String {
    let keys = keys.iter().map(|(t, v)| {
        let t = (t * SECOND as f64) as i64;
        format!(r#"{{"t":{t},"v":{v}}}"#)
    });
    let keys = keys.collect::<Vec<_>>().join(",");
    format!(r#"{{"field":"{field}","keys":[{keys}]}}"#)
}

fn rows(all: &[String]) -> String {
    format!(r#""channels":[{}]"#, all.join(","))
}

/// The angles around one axis.
fn turned(axis: &str, keys: &[(f64, f64)]) -> String {
    let keys = keys.iter().map(|(t, v)| {
        let t = (t * SECOND as f64) as i64;
        format!(r#"{{"t":{t},"v":{v:?}}}"#)
    });
    let keys = keys.collect::<Vec<_>>().join(",");
    format!(r#""facing":{{"axes":{{"{axis}":{{"keys":[{keys}]}},"order":"YXZ"}}}}"#)
}

pub(crate) const COVERS: &str = r#""mode":"over","weight":1"#;
pub(crate) const ADDS: &str = r#""mode":"add","addBy":"layer","weight":1"#;

fn text<T: Field + Default + 'static>(is: &T) -> String {
    let mut text = String::new();
    is.write().write_line(&mut text);
    text
}

fn is(said: &Json, name: &str) -> Json {
    said.get(name).cloned().unwrap_or_default()
}

fn names(said: &Json, name: &str) -> Vec<String> {
    is(said, name).to().unwrap()
}

/// How many points and keys the files have.
fn keys_in(layers: &[Layer]) -> i64 {
    let count = |layer: &Layer| {
        let text = text(layer);
        (text.matches(r#""t":"#).count()
            - text.matches(r#"in":{"t""#).count()
            - text.matches(r#"out":{"t""#).count()) as i64
    };
    layers.iter().map(count).sum()
}

/// Merges the upper one of two, and says what was said, the one layer, and how far all is off.
fn merged(all: &[&str]) -> (Json, Layer, Apart) {
    let (mut world, scene, id) = world(these(all), true, "");
    let was = world.project.clone();
    let said = run(&mut world, "layer.mergeDown", id, 1, "").unwrap();
    let layer = layers(&world.project, id)[0].clone();
    (said, layer, apart(&was, &world.project, scene, id))
}

#[test]
fn what_can_go_over_as_it_is_stays_as_it_was_written() {
    let far = path(&[
        (0.0, [0.0; 3]),
        (1.0, [1.0, 0.5, 0.0]),
        (2.0, [3.0, 0.0, 1.0]),
    ]);
    let size = rows(&[row("at.s", &[(0.0, "[1,1,1]"), (1.5, "[2,1,3]")])]);
    let color = rows(&[row(
        COLOR,
        &[
            (0.2, r#"{"space":"p3","v":[0.1,0.2,0.3]}"#),
            (1.0, r#"{"space":"srgb","v":[1,0.2,0]}"#),
        ],
    )]);
    let add = r#""mode":"add","addBy":"layer""#;
    let half = r#""mode":"over","weight":0.5"#;
    let cases = [
        [
            format!("{COVERS},{far},{size}"),
            format!("{COVERS},{color}"),
        ],
        [
            format!("{COVERS},{far},{size}"),
            format!(r#""on":false,{COVERS},{color}"#),
        ],
        [
            format!(r#""mode":"over","weight":0,{color}"#),
            format!("{half},{far},{size}"),
        ],
        [format!("{half},{far},{size}"), format!("{half},{color}")],
        [
            format!(r#"{add},"weight":0.5,{size}"#),
            format!(r#"{add},"weight":1,{far}"#),
        ],
    ];
    for (n, [low, up]) in cases.iter().enumerate() {
        let (said, layer, off) = merged(&[low, up]);
        assert_eq!(is(&said, "exact"), true.write(), "{n}");
        assert_eq!(names(&said, "froze"), Vec::<String>::new(), "{n}");
        let before = these(&[low, up]);
        assert!(
            keys_in(std::slice::from_ref(&layer)) <= keys_in(&before),
            "{n}"
        );
        if n == 4 {
            assert!(
                off.far < 1e-9 && off.turn < 1e-9 && off.value < 1e-9,
                "{off:?}"
            );
            continue;
        }
        let all = [off.far, off.turn, off.value, off.light];
        assert_eq!(all, [0.0; 4], "{n}");
        assert_eq!(
            text(&layer.position),
            text(&before.iter().find_map(|is| is.position.clone()))
        );
        for row in &layer.channels {
            let mut all = before.iter().flat_map(|layer| &layer.channels);
            assert!(all.any(|one| text(one) == text(row)), "{n}");
        }
        let gone = [&[][..], &["Layer 1"], &["Layer 0"], &[]][n];
        assert_eq!(names(&said, "dropped"), gone, "{n}");
        assert_eq!(layer.channels.len(), [2, 1, 1, 2][n]);
        let weight = if n < 2 { 1.0 } else { 0.5 };
        assert_eq!(layer.weight.fixed(), Some(&weight));
    }
}

#[test]
fn what_somebody_can_work_out_comes_out() {
    let goes = path(&[(0.0, [0.0; 3]), (2.0, [2.0, 0.0, 0.0])]);
    let up = path(&[(0.0, [0.0, 1.0, 0.0])]);
    let add = |weight: f64, more: &str| {
        format!(r#""mode":"add","addBy":"layer","weight":{weight:?},{more}"#)
    };
    let (_, layer, _) = merged(&[&format!("{COVERS},{goes}"), &add(0.5, &up)]);
    let points = &layer.position.unwrap().path.unwrap().points;
    let p: Vec<_> = points.iter().map(|point| point.p).collect();
    assert_eq!(p, [[0.0, 0.5, 0.0], [2.0, 0.5, 0.0]]);

    let twice = rows(&[row("at.s", &[(0.0, "[2,2,2]")])]);
    let (_, layer, _) = merged(&[&add(1.0, &twice), &add(0.5, &twice)]);
    let s: [f64; 3] = layer.channels[0].keys[0].v.clone().to().unwrap();
    crate::tests::rig::near(s, [3.0; 3], 1e-9);

    let turns = [
        add(0.5, &turned("z", &[(0.0, 420.0)])),
        add(1.0, &turned("z", &[(0.0, 30.0)])),
    ];
    let (_, layer, _) = merged(&[&turns[0], &turns[1]]);
    let keys = &layer.turning().unwrap().z.keys;
    assert!(
        keys.len() == 1 && (keys[0].v - 240.0).abs() < 1e-9,
        "{keys:?}"
    );
    // What counts in part does so for every key and its handles, and nothing is found anew.
    let goes = turned("x", &[(0.0, 0.0), (1.0, 80.0), (2.0, -40.0)]);
    let goes = goes.replace(
        r#""v":80.0"#,
        r#""v":80.0,"shape":"free","out":{"t":9000000,"v":12}"#,
    );
    let (said, layer, _) = merged(&[&add(0.25, &turned("x", &[(0.0, 20.0)])), &add(0.5, &goes)]);
    let keys = &layer.turning().unwrap().x.keys;
    let v: Vec<f64> = keys.iter().map(|key| key.v).collect();
    assert_eq!(is(&said, "exact"), true.write());
    assert_eq!(
        (v, keys[1].out.as_ref().unwrap().v),
        (vec![5.0, 45.0, -15.0], 6.0)
    );
}

#[test]
fn whoever_looks_along_a_path_goes_on_looking_there() {
    let one = path(&[
        (0.0, [0.0; 3]),
        (1.0, [2.0, 1.0, 0.0]),
        (2.0, [3.0, 0.0, 2.0]),
    ]);
    let other = path(&[
        (0.0, [0.0; 3]),
        (0.7, [0.0, 1.0, 3.0]),
        (2.0, [-3.0, 0.0, 2.0]),
    ]);
    let along = r#""facing":{"along":{}}"#;
    let (said, layer, off) = merged(&[
        &format!("{COVERS},{one},{along}"),
        &format!("{COVERS},{other}"),
    ]);
    assert!(off.is_near(), "{off:?}");
    assert_eq!(names(&said, "froze"), ["facing"]);
    assert!(layer.turning().is_some());
    let (said, layer, off) = merged(&[&format!("{COVERS},{one}"), &format!("{COVERS},{along}")]);
    assert_eq!(off.far + off.turn, 0.0);
    assert_eq!(names(&said, "froze"), Vec::<String>::new());
    assert!(layer.facing.unwrap().along.is_some());
    // A third one looks where the path of the two goes. It is still that, or somebody hears it.
    for (more, stays) in [(path(&[(0.0, [1.0; 3])]), true), (other, false)] {
        let all = [
            format!("{COVERS},{one}"),
            format!("{ADDS},{more}"),
            format!("{COVERS},{along}"),
        ];
        let (mut world, scene, id) = world(these(&all.each_ref().map(|is| &**is)), false, "");
        let was = world.project.clone();
        let said = run(&mut world, "layer.mergeDown", id, 1, "");
        assert_eq!(said.is_ok(), stays, "{said:?}");
        let off = apart(&was, &world.project, scene, id);
        assert!(off.is_near(), "{off:?}");
        if let Err(why) = said {
            assert!(why.say.contains("looks where its path goes"), "{why:?}");
        }
    }
}

#[test]
fn a_look_at_a_ball_that_moves_is_written_down() {
    let (mut world, scene, id) = world(Vec::new(), true, "");
    let ball = world.number(2);
    let motions = &mut world.project.motions;
    let mut other = motions[&(scene, id)].clone();
    let goes = path(&[(0.0, [5.0, 1.0, -4.0]), (2.0, [-6.0, 3.0, -4.0])]);
    other.placement = ball;
    other.takes[0].layers = these(&[&format!("{COVERS},{goes}")]);
    motions.insert((scene, ball), other);
    let at = format!(r#""facing":{{"at":{{"target":{{"placement":"{ball}"}}}}}}"#);
    let goes = path(&[(0.0, [0.0; 3]), (2.0, [2.0, 1.0, 0.0])]);
    let shakes = [(0.0, 0.0), (0.4, 5.0), (0.9, -4.0), (1.6, 6.0), (2.0, 0.0)];
    let low = format!("{COVERS},{goes},{at}");
    let up = format!(
        r#""mode":"add","addBy":"layer","weight":0.7,{}"#,
        turned("x", &shakes)
    );
    let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
    motion.takes[0].layers = these(&[&low, &up]);
    let was = world.project.clone();
    let said = run(&mut world, "layer.mergeDown", id, 1, "").unwrap();
    assert_eq!(names(&said, "froze"), ["facing"]);
    let off = apart(&was, &world.project, scene, id);
    assert!(off.is_near() && off.turn > 0.0, "{off:?}");
}

#[test]
fn a_camera_keeps_what_it_stands_on_and_where_it_is_sharp() {
    for below in [true, false] {
        let mut world = crate::tests::rig::world(crate::tests::rig::RIDE);
        let id = world.wide();
        let scene = world.project.placements[&id].0;
        let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
        let camera = &mut motion.takes[0].layers[0];
        camera.focus = read(&format!(
            r#"[{{"range":[0,{SECOND}],"distance":12}},{{"range":[{SECOND},{}],"blend":{},"distance":4}}]"#,
            3 * SECOND,
            SECOND / 2
        ));
        let mut other = these(&[&format!(
            "{ADDS},{}",
            path(&[(0.0, [0.0; 3]), (3.0, [1.0, 0.5, 0.2])])
        )])
        .remove(0);
        if !below {
            // It says where it is, and the one with the rig lies on it.
            other.mode = "over".into();
            camera.position = None;
        }
        let (rig, focus, upper) = (text(&camera.rig), text(&camera.focus), camera.id);
        let layers = &mut motion.takes[0].layers;
        layers.insert(usize::from(below), other);
        let upper = if below { layer_id(0) } else { upper };
        let args = format!(r#"{{"placement":"{id}","layer":"{upper}"}}"#);
        let was = world.project.clone();
        world.run("layer.mergeDown", &args).unwrap();
        let now = self::layers(&world.project, id);
        assert_eq!(
            (now.len(), text(&now[0].rig), text(&now[0].focus)),
            (1, rig, focus)
        );
        let off = apart(&was, &world.project, scene, id);
        assert!(off.is_near(), "{off:?}");
        for time in seen_times(&was, scene, id) {
            let see = |is: &Project| {
                let seen = kino_evaluate::evaluate_scene(is, scene, Some(id), time)
                    .moment
                    .camera;
                (seen.focal_mm, seen.sensor_mm, seen.focus_m)
            };
            assert_eq!(see(&was), see(&world.project));
        }
        world.run("history.undo", "{}").unwrap();
        // One that counts only in part cannot be written down.
        let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
        motion.takes[0].layers[usize::from(!below)].weight = kino_document::Value::Fixed(0.5);
        let files = world.project.to_files();
        let why = world.run("layer.mergeDown", &args).unwrap_err();
        assert_eq!(
            (why.code, &*why.say),
            (Code::BadValue, "its camera parts count only in part")
        );
        assert!(world.project.to_files() == files);
    }
}

#[test]
fn what_jumps_still_does_and_the_scene_ends_as_before() {
    let short = path(&[(0.0, [0.0; 3]), (1.0, [1.0, 0.0, 0.0])]);
    let long = path(&[
        (0.0, [0.0; 3]),
        (3.0, [0.0, 1.0, 0.0]),
        (6.0, [4.0, 0.0, 0.0]),
    ]);
    let step =
        r#""mode":"over","weight":{"keys":[{"t":0,"v":0,"shape":"step"},{"t":352800000,"v":1}]}"#;
    let turns = turned("y", &[(0.0, 0.0), (6.0, 90.0)]);
    let flat = turned("y", &[(0.0, 10.0), (0.5, 20.0)]);
    // The film shows nothing after its end, where that goes on.
    let middle = path(&[(0.0, [0.0; 3]), (4.0, [1.0, 0.0, 0.0])]);
    let late = format!(
        r#""mode":"add","addBy":"layer","weight":{{"keys":[{{"t":0,"v":1}},{{"t":{},"v":0}}]}}"#,
        14 * SECOND
    );
    let all = [
        (format!("{COVERS},{long}"), format!("{step},{short}"), "", 6),
        (
            format!("{COVERS},{long}"),
            format!("{COVERS},{short}"),
            "",
            6,
        ),
        (
            format!("{COVERS},{turns}"),
            format!("{COVERS},{flat}"),
            "",
            6,
        ),
        (
            format!("{COVERS},{long}"),
            format!("{COVERS},{short}"),
            r#"{"rate":[-1,1],"shift":4233600000}"#,
            6,
        ),
        (
            format!("{COVERS},{middle}"),
            format!("{late},{short}"),
            "",
            4,
        ),
    ];
    for (n, (low, up, clock, end)) in all.iter().enumerate() {
        let (mut world, scene, id) = world(these(&[low, up]), false, clock);
        let was = world.project.clone();
        assert!(
            end_of(&was, scene) >= Time::from_flicks(end * SECOND),
            "{n}"
        );
        run(&mut world, "layer.mergeDown", id, 1, "").unwrap_or_else(|why| panic!("{n}: {why:?}"));
        let off = apart(&was, &world.project, scene, id);
        assert!(off.is_near(), "{n}: {off:?}");
    }
    let size = rows(&[row("at.s", &[(0.0, "[2,1,1]")])]);
    let all = [
        format!(r#""mode":"over","weight":0,{long}"#),
        format!("{COVERS},{size}"),
    ];
    let (mut world, _, id) = world(these(&[&all[0], &all[1]]), false, "");
    let files = world.project.to_files();
    let why = run(&mut world, "layer.mergeDown", id, 1, "").unwrap_err();
    assert!(why.say.starts_with("the scene would end at"), "{why:?}");
    assert!(world.project.to_files() == files);
}

#[test]
fn whoever_jumps_right_after_a_key_still_does() {
    let jumps = |keys: &str| keys.replace(r#""v":"#, r#""shape":"jump","v":"#);
    let size = |b: &str| {
        jumps(&rows(&[row(
            "at.s",
            &[(0.0, "[1,1,1]"), (0.5, b), (1.0, "[3,1,1]")],
        )]))
    };
    let color = jumps(&rows(&[row(
        COLOR,
        &[
            (0.0, RED),
            (0.5, RED),
            (1.0, r#"{"space":"acescg","v":[0,0,0]}"#),
        ],
    )]));
    let show = jumps(&rows(&[row(
        "show.picture",
        &[(0.0, "true"), (0.5, "false"), (1.0, "true")],
    )]));
    let turns = |axis| jumps(&turned(axis, &[(0.0, 0.0), (0.5, 40.0), (1.0, -30.0)]));
    let goes = path(&[(0.0, [0.0; 3]), (1.0, [1.0, 2.0, 0.0])]);
    let half = r#""mode":"over","weight":0.5"#;
    let weight = r#""mode":"over","weight":{"keys":[{"t":0,"v":0,"shape":"jump"},{"t":352800000,"v":1,"shape":"jump"},{"t":705600000,"v":0.5}]}"#;
    // Those of the first three go over as they are, and the others are written anew.
    let all = [
        (
            format!("{COVERS},{}", size("[2,2,2]")),
            format!("{COVERS},{color}"),
        ),
        (
            format!("{COVERS},{goes}"),
            format!("{half},{},{show}", turns("x")),
        ),
        (
            format!("{COVERS},{}", size("[2,2,2]")),
            format!("{ADDS},{}", rows(&[row("at.s", &[(0.0, "[2,2,2]")])])),
        ),
        (
            format!("{COVERS},{}", size("[2,2,2]")),
            format!("{half},{}", size("[4,1,2]")),
        ),
        (
            format!("{COVERS},{}", turns("x")),
            format!("{ADDS},{}", turns("y")),
        ),
        (
            format!("{COVERS},{show}"),
            format!("{weight},{goes},{}", turns("z")),
        ),
    ];
    for (n, (low, up)) in all.iter().enumerate() {
        for clock in [
            "",
            r#"{"rate":[-1,1],"shift":1411200000}"#,
            r#"{"rate":[1,2]}"#,
        ] {
            let (mut world, scene, id) = world(these(&[low, up]), true, clock);
            let was = world.project.clone();
            run(&mut world, "layer.mergeDown", id, 1, "")
                .unwrap_or_else(|why| panic!("{n}: {why:?}"));
            let off = apart(&was, &world.project, scene, id);
            assert!(off.is_near(), "{n} {clock}: {off:?}");
            let new = text(&layers(&world.project, id)[0]);
            assert!(n > 2 || new.contains("jump"), "{n}: {new}");
        }
    }
}

/// Something that follows a thing which goes on long after the last key of its own.
#[test]
fn what_follows_something_is_never_made_a_path() {
    let goes = path(&[(0.0, [0.0; 3]), (1.0, [1.0, 2.0, 0.0])]);
    let turns = turned("x", &[(0.0, 0.0), (1.0, 40.0)]);
    let ball = *World::new().project.placements.keys().nth(2).unwrap();
    let follows = format!(
        r#""position":{{"spans":[{{"range":[{SECOND},{}],"follow":{{"target":{{"placement":"{ball}"}},"offset":[0,2,0]}}}}]}}"#,
        3 * SECOND
    );
    let half = r#""mode":"over","weight":0.5"#;
    let low = format!("{COVERS},{follows}");
    let try_with = |middle: &str, up: &str| {
        let (mut world, scene, id) = world(these(&[&low, middle, up]), false, "");
        let (was, files) = (world.project.clone(), world.project.to_files());
        let said = run(&mut world, "layer.mergeDown", id, 2, "").map_err(|why| why.say);
        let off = apart(&was, &world.project, scene, id);
        assert!(off.is_near() && (said.is_ok() || world.project.to_files() == files));
        said
    };
    let why = try_with(&format!("{half},{goes}"), &format!("{ADDS},{goes}")).unwrap_err();
    assert!(
        why.contains(r#""Layer 0" below follows something"#),
        "{why}"
    );
    // It is only about where it is, and what covers it is all there is.
    try_with(&format!("{half},{turns}"), &format!("{ADDS},{turns}")).unwrap();
    try_with(&format!("{COVERS},{goes}"), &format!("{ADDS},{goes}")).unwrap();
}

/// Random layers, of which one adds and covers in turn, fifty times. Again it can say why not.
fn some_converts(seed: u64, many: usize) {
    let mut dice = Dice(seed);
    let (mut done, mut late) = (0, Vec::new());
    for round in 0..many {
        let count = 1 + dice.below(3);
        let n = dice.below(count);
        let (mut world, scene, id) = some_world(&mut dice, count);
        let of = (scene, id);
        let is_off = dice.below(6) == 0;
        // It is looked at as if it were on.
        let on = |world: &World| {
            let mut project = world.project.clone();
            project.motions.get_mut(&of).unwrap().takes[0].layers[n].on = true;
            project
        };
        world.project.motions.get_mut(&of).unwrap().takes[0].layers[n].on = !is_off;
        let was = on(&world);
        let first = layers(&was, id)[n].clone();
        let other = if first.mode == "add" { "over" } else { "add" };
        let by = ["", r#","addBy":"axes""#, r#","addBy":"layer""#][dice.below(3)];
        for (mode, by) in [(other, by), (&*first.mode, by)] {
            let by = if mode == "add" { by } else { "" };
            let more = format!(r#","mode":"{mode}"{by}"#);
            if let Err(why) = run(&mut world, "layer.convert", id, n, &more) {
                let codes = [Code::BadValue, Code::OutOfRange];
                assert!(codes.contains(&why.code), "{round}: {why:?}");
                late.extend(is_late(&why).then(|| format!("{round}: {}", why.say)));
                break;
            }
            done += 1;
            let off = apart(&was, &on(&world), scene, id);
            // Each time it can be off by as much.
            assert!(
                off.far <= 2e-4 && off.turn <= 0.2 && off.value <= 4e-4 && off.light <= 4e-3,
                "{round}: {off:?}"
            );
            let now = &layers(&world.project, id)[n];
            assert_eq!((&*now.mode, now.on), (mode, !is_off));
            assert_eq!(text(&now.weight), text(&first.weight));
        }
    }
    println!("{done} done, {}: {late:#?}", late.len());
    assert!(
        done * 5 >= many * 7 && late.len() * 5 <= many,
        "{done} {}",
        late.len()
    );
}

#[test]
fn whoever_goes_around_more_than_once_goes_on_doing_so() {
    let turns = turned("x", &[(0.0, 0.0), (2.0, 1080.0)]);
    for mode in ["add", "over"] {
        let is = format!(r#""mode":"{mode}","addBy":"axes","weight":1,{turns}"#);
        let (mut world, _, id) = world(these(&[&is]), false, "");
        let other = if mode == "add" { "over" } else { "add" };
        for to in [other, mode] {
            let more = format!(r#","mode":"{to}""#);
            run(&mut world, "layer.convert", id, 0, &more).unwrap();
            let keys = &layers(&world.project, id)[0].turning().unwrap().x.keys;
            let far = keys.last().unwrap().v - keys[0].v;
            assert!((far.abs() - 1080.0).abs() < 0.1, "{mode} {to}: {far}");
        }
    }
}

#[test]
fn what_cannot_be_one_layer_says_why() {
    let goes = path(&[(0.0, [0.0; 3]), (2.0, [2.0, 0.0, 0.0])]);
    let size = rows(&[row("at.s", &[(0.0, "[1,1,1]"), (1.0, "[2,2,2]")])]);
    let none = rows(&[row("at.s", &[(0.0, "[0,1,1]")])]);
    let turns = turned("x", &[(0.0, 0.0), (1.0, 50.0)]);
    let spins = turned("x", &[(0.0, 0.0), (1.0, 1e9)]);
    let covers = |more: &str| format!("{COVERS},{more}");
    let far = path(&[(0.0, [0.0; 3]), (7200.0, [2.0, 0.0, 0.0])]);
    let other = turns.replace("YXZ", "XYZ").replace("\"x\"", "\"y\"");
    let badly = goes.replace(&format!(r#""t":{}"#, 2 * SECOND), r#""t":0"#);
    let mouth = size.replace("at.s", "shape.mouth");
    let point = |more: &str| goes.replace(r#""shape""#, &format!(r#"{more},"shape""#));
    let anchor = point(r#""anchor":{"to":"beat","id":"be_1"}"#);
    let key = |keys: &str, more: &str| keys.replace(r#""v":"#, &format!(r#"{more},"v":"#));
    let fades = r#""mode":"over","weight":{"keys":[{"t":0,"v":0},{"t":705600000,"v":1}]}"#;
    let hue = |first: &str| rows(&[row(COLOR, &[(0.0, first), (1.0, RED)])]);
    let blink = rows(&[row("show.picture", &[(0.0, "true"), (1.0, r#""maybe""#)])]);
    let out = |keys: &str, v: &str| {
        let is = if keys.contains(COLOR) {
            r#""v":{"#
        } else {
            r#""v":["#
        };
        keys.replace(is, &format!(r#""out":{{"t":9000000,"v":{v}}},{is}"#))
    };
    // No number is within a millimeter of what comes of these, however many keys there are.
    let away = |z: f64| [-9.9e15, -15.7, z];
    let slow = path(&[(0.0, away(-1.3)), (1.0, away(2.6)), (47.0, away(-4.2))]);
    let much = r#""mode":"over","weight":{"keys":[{"t":0,"v":-9007199254740992},{"t":33163200000,"v":1}]}"#;
    let huge = format!("{much},{slow}");
    // Nor when it is what is between two of them, which are 64 meters from the next number.
    let there = path(&[(0.0, away(2.0)), (47.0, away(3.0))]);
    let words = [
        ("HUGE", &*huge),
        ("DISTANT", &slow),
        ("THERE", &there),
        ("HUENEW", &hue(NEWER)),
        ("HUENITS", &hue(&RED.replace('}', r#","nits":"high"}"#))),
        ("HUEMORE", &hue(&RED.replace('}', r#","newer":4}"#))),
        (
            "HUEOUTMORE",
            &out(&hue(RED), &RED.replace('}', r#","newer":4}"#)),
        ),
        ("HUEOUT", &out(&hue(RED), NEWER)),
        ("HUES", &hue(RED)),
        ("HUE", &rows(&[row(COLOR, &[(0.0, RED)])])),
        ("SIZEBAD", &size.replace("[1,1,1]", "3")),
        ("SIZEOUT", &out(&size, "[1,2]")),
        ("SIZEWAY", &key(&size, r#""shape":"bounce""#)),
        ("TURNWAY", &key(&turns, r#""shape":"bounce""#)),
        ("POINTWAY", &goes.replace(r#""auto""#, r#""knot""#)),
        ("POINTLEAVES", &point(r#""leave":"rush""#)),
        ("BLINK", &blink),
        ("HALF", r#""mode":"over","weight":0.5"#),
        (
            "WAYNEW",
            &*goes.replace(r#""points""#, r#""newer":5,"points""#),
        ),
        ("POINTNEW", &point(r#""newer":5"#)),
        ("POINTANCHOR", &anchor),
        ("TURNPOSE", &key(&turns, r#""pose":"contact""#)),
        ("TURNNEW", &key(&turns, r#""newer":5"#)),
        ("SIZENEW", &key(&size, r#""newer":5"#)),
        ("FOCUS", r#""focus":[{"range":[0,705600000],"distance":4}]"#),
        ("FADES", fades),
        ("GOES", goes.as_str()),
        ("SIZE", &size),
        ("NONE", &none),
        ("TURNS", &turns),
        ("OTHER", &other),
        ("SPINS", &spins),
        ("FAR", &far),
        ("BADLY", &badly),
        ("MOUTH", &mouth),
        ("OVER", COVERS),
        ("BY", r#""mode":"add","weight":1,"addBy""#),
    ];
    let (down, change) = ("layer.mergeDown", "layer.convert");
    let bad = Code::BadValue;
    let all = r#"
        OVER,GOES | "locked":true,OVER,SIZE | is locked
        "locked":true,OVER,GOES | OVER,SIZE | is locked
        OVER,GOES | "from":"clip",OVER,SIZE | not made by hand
        OVER,GOES | "mask":["arm"],OVER,SIZE | only about some parts
        OVER,GOES | "mode":"melt","weight":1,SIZE | the mode "melt"
        OVER,GOES | BY:"melt",TURNS | how the turns add
        OVER,GOES | "mode":"over","weight":{"f":"t"},SIZE | the weight
        OVER,GOES | OVER,MOUTH | "shape.mouth"
        OVER,GOES | "newer":5,OVER,SIZE | "newer"
        OVER,GOES | OVER,"position":{"follow":{"target":{"p":[0,0,0]}}} | follows something
        OVER,"position":{"spans":[{"range":[null,705600000],"follow":{"target":{"p":[0,0,0]}}}]} | BY:"layer",SIZE | follows something
        OVER,GOES | OVER,"position":{"raw":{"asset":"as_1"}} | "position"
        OVER,GOES | OVER,"facing":{"raw":{"asset":"as_1"}} | "facing"
        OVER,WAYNEW | BY:"layer",GOES | "newer"
        OVER,POINTNEW | BY:"layer",GOES | "newer"
        OVER,POINTANCHOR | BY:"layer",GOES | "anchor"
        OVER,TURNPOSE | BY:"layer",OTHER | "pose"
        OVER,TURNNEW | BY:"layer",OTHER | "newer"
        OVER,SIZENEW | BY:"layer",SIZE | "newer"
        OVER,HUENEW | HALF,HUES | a value of "materials.main.base.base_color" that cannot be read
        OVER,HUENEW | OVER,HUES | cannot be read
        OVER,HUENITS | BY:"layer",HUE | cannot be read
        OVER,HUEMORE | HALF,HUES | "newer"
        OVER,HUEMORE | BY:"layer",HUE | "newer"
        OVER,HUEOUT | BY:"layer",HUE | cannot be read
        OVER,HUEOUTMORE | BY:"layer",HUE | "newer"
        OVER,HUES | HALF,HUENEW | "Layer 1" has a value
        OVER,SIZEBAD | HALF,SIZE | a value of "at.s" that cannot be read
        OVER,SIZEOUT | HALF,SIZE | a value of "at.s" that cannot be read
        OVER,BLINK | HALF,BLINK | a value of "show.picture" that cannot be read
        OVER,SIZEWAY | HALF,SIZE | "bounce"
        OVER,TURNWAY | HALF,OTHER | "bounce"
        OVER,POINTWAY | HALF,GOES | "knot"
        OVER,POINTLEAVES | HALF,GOES | "rush"
        OVER,GOES,FOCUS | FADES,SIZE,FOCUS | does not count all the time
        BY:"layer",TURNS | BY:"axes",TURNS | add in different ways
        BY:"axes",TURNS | BY:"axes",OTHER | in different orders
        OVER,BADLY | OVER,SIZE | is at the one before
        OVER,FAR | BY:"layer",GOES | too long to be written anew
        BY:"layer",SPINS | BY:"layer",OTHER | too fast to be written anew
        OVER,GOES | HUGE | too far or too wildly | convert
        OVER,THERE | FADES,DISTANT | too far or too wildly | convert
        OVER,GOES | "locked":true,OVER,SIZE | is locked | convert
        OVER,NONE | OVER,SIZE | has no size | convert
        OVER,GOES | OVER,HUENEW | cannot be read | convert
        OVER,GOES | OVER,HUEMORE | "newer" | convert
        OVER,HUENEW | OVER,HUES | "Layer 0" has a value | convert"#;
    for line in all.trim().lines() {
        let line = words
            .iter()
            .fold(line.trim().to_string(), |line, (word, is)| {
                line.replace(word, is)
            });
        let parts: Vec<&str> = line.split(" | ").collect();
        let (name, more) = match parts.len() {
            3 => (down, ""),
            _ => (change, r#","mode":"add""#),
        };
        let (mut world, scene, id) = world(Vec::new(), false, "");
        let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
        motion.takes[0].layers = these(&parts[..2]);
        let files = world.project.to_files();
        let why = run(&mut world, name, id, 1, more).expect_err(&line);
        let code = match parts[2] {
            "is locked" => Code::Locked,
            "is at the one before" => Code::TimeOrder,
            _ => bad,
        };
        assert_eq!(why.code, code, "{line}: {why:?}");
        assert!(why.say.contains(parts[2]), "{line}: {why:?}");
        assert!(world.project.to_files() == files, "{line}");
    }
    let (mut world, _, id) = world(these(&[&covers(&goes), &covers(&size)]), false, "");
    let fails = |world: &mut World, name: &str, id: PlacementId, n: usize, more: &str| {
        let files = world.project.to_files();
        let why = run(world, name, id, n, more).unwrap_err();
        assert!(world.project.to_files() == files);
        (why.code, why.say)
    };
    let below = (bad, "there is no layer below it".to_string());
    assert_eq!(fails(&mut world, down, id, 0, ""), below);
    assert_eq!(fails(&mut world, down, id, 5, "").0, Code::UnknownId);
    assert_eq!(
        fails(&mut world, down, PlacementId::new(5, [1; 10]), 1, "").0,
        Code::UnknownId
    );
    // Whatever is so already stays so.
    let files = world.project.to_files();
    run(&mut world, change, id, 1, r#","mode":"over""#).unwrap();
    assert!(world.project.to_files() == files);
    assert_eq!(
        fails(
            &mut world,
            change,
            id,
            1,
            r#","mode":"over","addBy":"axes""#
        )
        .0,
        bad
    );
    world.project.placements.get_mut(&id).unwrap().1.pinned = true;
    for (name, more) in [(down, ""), (change, r#","mode":"add""#)] {
        assert_eq!(fails(&mut world, name, id, 1, more).0, Code::Pinned);
    }
}

/// What this version cannot read goes over with all that is around it, and is never a part of what
/// is written anew.
#[test]
fn what_cannot_be_read_stays_or_nothing_changes() {
    let hue = |v: &str| rows(&[row(COLOR, &[(0.0, v), (1.0, RED)])]);
    let goes = path(&[(0.0, [0.0; 3]), (1.0, [1.0; 3])]);
    let size = rows(&[row("at.s", &[(0.0, "[1,1,1]"), (1.0, "[2,2,2]")])]);
    let size = size.replacen(r#""v""#, r#""shape":"bounce","v""#, 1);
    let twice = rows(&[row("at.s", &[(0.0, "[2,2,2]")])]);
    let of = |how: &str, what: &str| format!("{how},{what}");
    let half = r#""mode":"over","weight":0.5"#;
    let (new, good) = (hue(NEWER), hue(RED));
    for (all, word) in [
        ([of(COVERS, &new), of(ADDS, &goes)], "zz2030"),
        ([of(half, &goes), of(half, &new)], "zz2030"),
        ([of(COVERS, &goes), of(COVERS, &new)], "zz2030"),
        ([of(COVERS, &size), of(ADDS, &twice)], "bounce"),
    ] {
        let (mut world, _, id) = world(these(&[&all[0], &all[1]]), false, "");
        let was = these(&[&all[0], &all[1]]);
        let mut rows = was.iter().flat_map(|layer| &layer.channels);
        let row = rows.find(|row| text(*row).contains(word)).unwrap();
        let said = run(&mut world, "layer.mergeDown", id, 1, "").unwrap();
        assert_eq!(is(&said, "exact"), true.write());
        let new = &layers(&world.project, id)[0].channels[0];
        let same = word != "zz2030" || text(new) == text(row);
        assert!(same && text(new).contains(word), "{new:?}");
    }
    // Neither when that is further below, unless something covers it, nor when it is what the
    // thing itself says.
    let dark = r#"{"space":"acescg","v":[0,0,0]}"#;
    let dark = of(ADDS, &rows(&[row(COLOR, &[(0.0, dark)])]));
    let below = |low: &str, middle: &str, own: Option<&str>| {
        let up = &dark;
        let (mut world, _, id) = world(these(&[low, middle, up]), false, "");
        if let Some(own) = own {
            let entity = world.project.placements[&id].1.entity;
            let entity = world.project.entities.get_mut(&entity).unwrap();
            let main = entity
                .materials
                .or_insert_with("main".into(), kino_document::Material::default);
            main.base.insert("base_color".into(), read(own));
        }
        let files = world.project.to_files();
        let said = run(&mut world, "layer.mergeDown", id, 2, "");
        assert!(said.is_ok() || world.project.to_files() == files);
        said.map_err(|why| why.say)
    };
    let (low, middle) = (of(COVERS, &new), of(half, &good));
    let why = below(&low, &middle, None).unwrap_err();
    assert!(why.contains(r#""Layer 0" has a value"#), "{why}");
    below(&low, &of(COVERS, &good), None).unwrap();
    let goes = of(COVERS, &goes);
    for own in [NEWER, r#"{"f":"t"}"#] {
        let why = below(&goes, &middle, Some(own)).unwrap_err();
        assert!(why.contains("without its layers"), "{why}");
        below(&goes, &of(COVERS, &good), Some(own)).unwrap();
    }
    below(&goes, &middle, Some(RED)).unwrap();
    // As much red again is more than anything can have, but not what is rounded.
    let (mut world, _, id) = self::world(these(&[&of(COVERS, &good), &of(ADDS, &good)]), false, "");
    let files = world.project.to_files();
    let why = run(&mut world, "layer.mergeDown", id, 1, "").unwrap_err();
    assert!(why.say.contains("goes from 0 to 1"), "{why:?}");
    assert!(world.project.to_files() == files);
    let white =
        hue(r#"{"space":"srgb","v":[1,1,1]}"#).replace(RED, r#"{"space":"p3","v":[1,1,1]}"#);
    for part in 1..20 {
        let part = format!(
            r#""mode":"over","weight":{}"#,
            f64::from(part) / 20.0 + 0.003
        );
        let all = [of(COVERS, &white), of(&part, &white), dark.clone()];
        for up in [1, 2] {
            let (mut world, _, id) = self::world(these(&all.each_ref().map(|is| &**is)), false, "");
            run(&mut world, "layer.mergeDown", id, up, "").unwrap();
        }
    }
}

/// Nobody could look whether that is as before, and it would be written down as 0.
#[test]
fn what_cannot_be_calculated_yet_is_not_written_anew() {
    let goes = path(&[(0.0, [0.0; 3]), (1.0, [1.0; 3])]);
    let turns = turned("x", &[(0.0, 0.0), (1.0, 50.0)]);
    let once = path(&[(0.0, [1.0; 3])]);
    let size = rows(&[row("at.s", &[(0.0, "[2,2,2]")])]);
    let half = r#""mode":"over","weight":0.5"#;
    let all = format!("{COVERS},{goes},{turns}");
    let (down, change) = ("layer.mergeDown", "layer.convert");
    // Whether it is done without a place, without a direction, and both once more when a layer
    // above says them. What only goes over needs neither.
    let cases = [
        (
            down,
            format!("{half},{goes}"),
            format!("{ADDS},{goes}"),
            [false; 4],
        ),
        (
            down,
            format!("{half},{turns}"),
            format!("{ADDS},{turns}"),
            [false, false, true, false],
        ),
        (
            down,
            format!("{COVERS},{turns}"),
            format!("{ADDS},{turns}"),
            [false, false, true, false],
        ),
        (
            change,
            format!("{half},{goes},{turns}"),
            all.clone(),
            [false; 4],
        ),
        (
            change,
            format!("{COVERS},{size}"),
            format!("{COVERS},{goes}"),
            [false, true, false, true],
        ),
        (
            down,
            format!("{ADDS},{goes}"),
            format!("{ADDS},{once}"),
            [true; 4],
        ),
        (
            down,
            format!("{COVERS},{goes}"),
            format!("{COVERS},{turns}"),
            [true; 4],
        ),
    ];
    let formula = r#"{"f":"t"}"#;
    for (n, (name, low, up, done)) in cases.iter().enumerate() {
        for (is_done, (place, top)) in
            done.iter()
                .zip([(true, ""), (false, ""), (true, &*all), (false, &all)])
        {
            let layers = [low, up, top];
            let layers = &layers[..2 + usize::from(!top.is_empty())];
            let (mut world, scene, id) = world(these(layers), false, "");
            let stand = |project: &mut Project, p: &str, q: &str| {
                let at = &mut project.placements.get_mut(&id).unwrap().1.at;
                match place {
                    true => at.p = read(p),
                    false => at.q = read(q),
                }
            };
            stand(&mut world.project, formula, formula);
            let was = world.project.clone();
            let more = if *name == change {
                r#","mode":"add""#
            } else {
                ""
            };
            let said = run(&mut world, name, id, 1, more);
            if let Err(why) = &said {
                let known = ["not done yet", "cannot be calculated"];
                assert!(known.iter().any(|is| why.say.contains(is)), "{why:?}");
                assert!(world.project.to_files() == was.to_files());
            }
            assert_eq!(said.is_ok(), *is_done, "{n} {place} {top} {said:?}");
            // It is right without that layer, and once somebody says where it stands.
            let freed = [&was, &world.project].map(|is| {
                let mut is = is.clone();
                stand(&mut is, "[0,0,0]", "[0,0,0,1]");
                let layers = &mut is.motions.get_mut(&(scene, id)).unwrap().takes[0].layers;
                layers.retain(|layer| layer.id != layer_id(2));
                is
            });
            let off = apart(&freed[0], &freed[1], scene, id);
            assert!(off.is_near(), "{n} {off:?}");
        }
    }
}

#[test]
fn what_is_said_of_a_new_layer_is_so() {
    let goes = path(&[(0.0, [0.0; 3]), (2.0, [2.0, 0.0, 0.0])]);
    let more = path(&[
        (0.0, [0.0; 3]),
        (0.7, [0.0, 1.0, 0.0]),
        (1.9, [0.0, 0.0, 1.0]),
    ]);
    let all = [
        format!("{COVERS},{goes}"),
        format!("{ADDS},{more}"),
        format!("{ADDS},{more}"),
    ];
    let (mut world, _, id) = world(these(&all.each_ref().map(|is| &**is)), false, "");
    let one = |n| {
        format!(
            r#"{{"name":"layer.mergeDown","args":{{"placement":"{id}","layer":"{}"}}}}"#,
            layer_id(n)
        )
    };
    let args = format!(r#"{{"name":"both","commands":[{},{}]}}"#, one(2), one(1));
    world.run("batch", &args).unwrap();
    let said = world.history.take_baked();
    let of: Vec<String> = said
        .iter()
        .map(|one| is(one, "layer").to().unwrap())
        .collect();
    assert_eq!(of, [layer_id(1).to_string(), layer_id(0).to_string()]);
    world.run("history.undo", "{}").unwrap();
    assert!(world.history.take_baked().is_empty());

    // Only what is said to be frozen does not come along any more.
    let mut dice = Dice(12);
    for round in 0..50 {
        let (mut world, scene, id) = some_world(&mut dice, 2);
        let was = world.project.clone();
        let Ok(said) = run(&mut world, "layer.mergeDown", id, 1, "") else {
            continue;
        };
        let froze = names(&said, "froze");
        let follows = |is: &Project| {
            // Where it looks can depend on where it is, so each is by itself.
            let [mut moved, mut turned] = [is.clone(), is.clone()];
            let at = &mut moved.placements.get_mut(&id).unwrap().1.at;
            (at.p, at.s) = (read("[50,50,50]"), read("[7,7,7]"));
            let q = read(r#"{"e":[9,50,20]}"#);
            turned.placements.get_mut(&id).unwrap().1.at.q = kino_document::Value::Fixed(q);
            let mut kept = [Kept::default(), Kept::default(), Kept::default()];
            // Along each axis, its size, and how it is turned.
            let mut most = [0.0_f64; 5];
            for t in seen_times(is, scene, id) {
                let size = [is, &moved].map(|is| said_at(is, id, t)[0]);
                let three = [is, &moved, &turned];
                let all = [0, 1, 2].map(|i| kept[i].frame_at(three[i], id, t).unwrap());
                let [x, y, z] = subtract(all[0].p, all[1].p);
                let turn = length(subtract(all[0].turn[0], all[2].turn[0]));
                let now = [x.abs(), y.abs(), z.abs(), (size[0] - size[1]).abs(), turn];
                most = [0, 1, 2, 3, 4].map(|i| most[i].max(now[i]));
            }
            most.map(|far| far > 1e-6)
        };
        let [before, after] = [&was, &world.project].map(follows);
        for (i, field) in [(3, "at.s"), (4, "facing")] {
            let is_frozen = froze.iter().any(|one| one == field);
            assert_eq!(
                after[i],
                before[i] && !is_frozen,
                "{round} {field} {froze:?}"
            );
        }
        // Along an axis without keys it still does.
        let [before, after] = [before, after].map(|is| is[..3].to_vec());
        let is_frozen = froze.iter().any(|one| one == "position");
        assert_eq!(before != after, is_frozen, "{round} {before:?} {after:?}");
    }
}

fn said_at(is: &Project, id: PlacementId, t: Time) -> Vec<f64> {
    let own = is.placements[&id].1.clock.own(t);
    let (_, is) = said(is, id, "at.s", own, None, true).unwrap().value();
    numbers_of(Keyed::Numbers(3), &is, false).unwrap()
}

/// How far something is from where it was at most, at some moments.
fn far_at([a, b]: [&Project; 2], id: PlacementId, times: impl Iterator<Item = Time>) -> f64 {
    let [mut k, mut l] = [Kept::default(), Kept::default()];
    let far = times.map(|t| {
        let both = [k.frame_at(a, id, t), l.frame_at(b, id, t)];
        let [a, b] = both.map(|is| is.unwrap().p);
        length(subtract(a, b))
    });
    far.fold(0.0, f64::max)
}

#[test]
fn how_long_a_scene_is_makes_no_difference() {
    let low = path(&[
        (3.0, [0.0; 3]),
        (7.0, [4.0, 1.0, 0.0]),
        (13.0, [4.0, 0.0, 9.0]),
    ]);
    let more = path(&[
        (4.0, [0.0; 3]),
        (6.0, [0.0, 3.0, 0.0]),
        (12.0, [1.0, 0.0, 0.0]),
    ]);
    let [moves, still] = [more, path(&[(0.0, [1.0, 2.0, 3.0])])].map(|is| format!("{ADDS},{is}"));
    let months = 147 * 24 * 60 * 60;
    for (seconds, up, exact) in [
        (2 * 60 * 60, &moves, false),
        (months, &moves, false),
        (months, &still, true),
    ] {
        let (mut world, scene, id) = world(these(&[&low, up]), false, "");
        let ends = SceneLength::Fixed(Time::from_flicks(seconds * SECOND));
        world.project.scenes.get_mut(&scene).unwrap().length = ends;
        let was = world.project.clone();
        let said = run(&mut world, "layer.mergeDown", id, 1, "").unwrap();
        assert_eq!(is(&said, "exact"), exact.write());
        let moving = (0..15 * 120).map(|n| n * SECOND / 120);
        let times = moving.chain((1..100).map(|n| n * seconds / 100 * SECOND));
        let times = times.map(Time::from_flicks);
        assert!(far_at([&was, &world.project], id, times) < 1e-4);
    }
}

/// In a scene that is too long to be looked at everywhere, only what is around the keys is. There
/// was nothing to look at when there are none, and that ended the program.
#[test]
fn what_has_no_keys_can_be_written_anew_in_a_long_scene() {
    let along = r#""facing":{"along":{"reach":17.0}}"#;
    for (name, more) in [
        ("layer.convert", r#","mode":"add","addBy":"layer""#),
        ("layer.convert", r#","mode":"add","addBy":"axes""#),
        ("layer.convert", r#","mode":"over""#),
        ("layer.mergeDown", ""),
    ] {
        for all in [
            vec![along.to_string()],
            vec![along.into(), format!("{ADDS},{along}")],
            vec![along.into(), r#""mode":"over""#.into()],
            vec![along.into(), ADDS.into()],
        ] {
            let all: Vec<_> = all.iter().map(String::as_str).collect();
            let (mut world, scene, id) = world(these(&all), false, "");
            let ends = SceneLength::Fixed(Time::from_flicks(3600 * SECOND));
            world.project.scenes.get_mut(&scene).unwrap().length = ends;
            let was = world.project.clone();
            for at in 0..all.len() {
                _ = run(&mut world, name, id, at, more);
            }
            let times = (0..100).map(|n| Time::from_flicks(n * SECOND));
            assert!(far_at([&was, &world.project], id, times) < 1e-4);
        }
    }
}

/// Another film of the same shots, with a few less frames in a second than 24.
fn with_another_film(project: &mut Project) {
    let mut film = project.films.values().next().unwrap().clone();
    let first = std::mem::replace(&mut film.id, kino_document::FilmId::new(9, [9; 10]));
    film.fps = [24000, 1001];
    let shots = project.shots.values().filter(|(of, _)| *of == first);
    let shots: Vec<_> = shots.map(|(_, shot)| shot.clone()).collect();
    for (n, mut shot) in shots.into_iter().enumerate() {
        shot.id = kino_document::ShotId::new(n as u64 + 9, [9; 10]);
        project.shots.insert(shot.id, (film.id, shot));
    }
    project.films.insert(film.id, film);
}

#[test]
fn two_films_of_a_scene_both_look_as_before() {
    let (mut dice, mut done) = (Dice(5), 0);
    for round in 0..40 {
        let (mut world, scene, id) = some_world(&mut dice, 2);
        with_another_film(&mut world.project);
        let was = world.project.clone();
        let Ok(said) = run(&mut world, "layer.mergeDown", id, 1, "") else {
            continue;
        };
        done += 1;
        let (mut times, mut kept) = (Vec::new(), Kept::default());
        for film in was.films.keys() {
            let frames = kino_evaluate::FilmFrames::of(&was, *film).unwrap();
            let all = (0..frames.frames).map(|n| kept.evaluate_film(&was, &frames, n, 0.0));
            let all = all.flatten().filter(|at| at.scene == Some(scene));
            times.extend(all.map(|at| at.t));
        }
        let far = far_at([&was, &world.project], id, times.into_iter());
        let most: f64 = is(&is(&said, "most"), "m").to().unwrap();
        assert!(far <= 1e-4 && far <= most + 1e-9, "{round}: {far} {most}");
    }
    assert!(done >= 26, "{done}");
}

#[test]
fn what_a_clock_or_the_end_of_a_scene_hides_is_still_there() {
    let far = path(&[(0.0, [0.0; 3]), (4.0, [4.0, 0.0, 0.0])]);
    let more = path(&[(0.0, [0.0; 3]), (1.0, [0.0, 1.0, 0.0]), (4.0, [0.0; 3])]);
    let low = format!("{COVERS},{far},{}", turned("y", &[(0.0, 0.0), (4.0, 90.0)]));
    let up = format!("{ADDS},{more},{}", turned("x", &[(0.0, 0.0), (3.0, 20.0)]));
    let clocks = [
        r#"{"rate":[0,1]}"#,
        r#"{"rate":[-1,1]}"#,
        r#"{"shift":-1764000000}"#,
        "",
    ];
    for clock in clocks {
        let (mut world, scene, id) = world(these(&[&low, &up]), true, clock);
        if clock.is_empty() {
            let ends = SceneLength::Fixed(Time::from_flicks(2 * SECOND));
            world.project.scenes.get_mut(&scene).unwrap().length = ends;
        }
        let was = world.project.clone();
        let said = run(&mut world, "layer.mergeDown", id, 1, "").unwrap();
        assert_eq!(names(&said, "dropped"), Vec::<String>::new());
        let freed = [&was, &world.project].map(|is| {
            let mut is = is.clone();
            is.placements.get_mut(&id).unwrap().1.clock = kino_document::Clock::default();
            is.scenes.get_mut(&scene).unwrap().length = SceneLength::Auto;
            is
        });
        let off = apart(&freed[0], &freed[1], scene, id);
        assert!(off.is_near(), "{clock}: {off:?}");
    }
    // A scene without a length of its own would be longer with it, so that is said.
    let late = format!(
        r#""mode":"add","weight":{{"keys":[{{"t":0,"v":1}},{{"t":{},"v":0}}]}},{}"#,
        14 * SECOND,
        path(&[(0.0, [0.0; 3]), (3.0, [0.0, 1.0, 3.0])])
    );
    let low = low.replacen(r#""p""#, r#""name":"Start","p""#, 1);
    let gone = names(&merged(&[&low, &late]).0, "dropped");
    assert_eq!(gone, [r#"the point "Start""#, "position after 4 s"]);
}

/// It takes half a second, and minutes when each of them is looked at: longer than a test may.
#[test]
fn a_thousand_things_that_go_along_cost_no_more() {
    let far = path(&[(0.0, [0.0; 3]), (40.0, [4.0, 0.0, 0.0])]);
    let more = path(&[(0.0, [0.0; 3]), (9.0, [0.0, 1.0, 0.0]), (30.0, [0.0; 3])]);
    let turns = turned("x", &[(0.0, 0.0), (20.0, 20.0), (40.0, -20.0)]);
    let all = [format!("{COVERS},{far}"), format!("{ADDS},{more},{turns}")];
    let (mut world, _, id) = world(these(&[&all[0], &all[1]]), true, "");
    let side = world.number(4);
    let mut one = world.project.placements[&side].clone();
    for n in 1..=1000_u64 {
        one.1.id = PlacementId::new(n, [8; 10]);
        one.1.at.p = read(&format!("[{},1,{}]", n % 40, n / 40));
        world.project.placements.insert(one.1.id, one.clone());
    }
    let was = world.project.clone();
    run(&mut world, "layer.mergeDown", id, 1, "").unwrap();
    for other in [id, side, one.1.id] {
        let times = (0..200).map(|n| Time::from_flicks(n * SECOND / 5));
        assert!(far_at([&was, &world.project], other, times) <= 1e-4);
    }
}
