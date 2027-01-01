//! Layers that lie on top of each other.

use std::fmt::Write;

use kino_document::{Json, Keyed, Layer, LayerId, Parent, Project, Turn, Value};
use kino_math::{Quat, atan2, dot, length, subtract, unit};

use crate::layers::stack::Laid;
use crate::tests::{BALL, BOX, CAMERA, Dice, World, at};
use crate::{SceneMoment, evaluate_scene, layers_now, numbers_of, said};

/// A layer as a file has it, with a path, somewhere to look and values that change, or not all
/// of that.
pub fn some_layer(dice: &mut Dice, world: &World, number: usize) -> Layer {
    let mut json = String::from(r#"{"id":"ly_00000000000000000000000001""#);
    if dice.below(4) > 0 {
        let mut t = dice.part();
        let points = (0..2 + dice.below(4)).map(|i| {
            t += 0.2 + dice.part();
            let time = match dice.below(4) {
                0 if i > 0 => String::new(),
                _ => format!(r#","t":{}"#, at(t).flicks()),
            };
            format!(r#"{{"id":"pt_{i:026}","p":{:?}{time}}}"#, dice.place(5.0))
        });
        let points = points.collect::<Vec<_>>().join(",");
        _ = write!(json, r#","position":{{"path":{{"points":[{points}]}}}}"#);
    }
    // Nothing looks at the box that goes along with it, so nothing goes around.
    match dice.below(4) {
        0 => {}
        1 if number != BOX => {
            let to = world.id(0);
            let look = format!(r#","facing":{{"at":{{"target":{{"placement":"{to}"}}}}}}"#);
            json += &look;
        }
        _ => json += r#","facing":{"along":{}}"#,
    }
    let mut rows = Vec::new();
    let mut row = |field: &str, v: &mut dyn FnMut(&mut Dice) -> String| {
        if dice.below(2) == 0 {
            return;
        }
        let mut t = 0.0;
        let keys = (0..1 + dice.below(4)).map(|_| {
            t += 0.1 + dice.part();
            let shape = ["auto", "line", "step", "free"][dice.below(4) as usize];
            let v = v(dice);
            format!(r#"{{"t":{},"v":{v},"shape":"{shape}"}}"#, at(t).flicks())
        });
        let keys = keys.collect::<Vec<_>>().join(",");
        rows.push(format!(r#"{{"field":"{field}","keys":[{keys}]}}"#));
    };
    if number == CAMERA {
        row("body.lens", &mut |dice| {
            format!("{:?}", 20.0 + dice.part() * 60.0)
        });
    } else {
        row("at.s", &mut |dice| {
            format!("{:?}", dice.place(1.0).map(|x| x + 1.5))
        });
        row("show.picture", &mut |dice| (dice.below(2) == 0).to_string());
        row("materials.main.base.base_color", &mut |dice| {
            let v = dice.place(0.5).map(|x| x + 0.5);
            format!(
                r#"{{"space":"{}","v":{v:?}}}"#,
                ["srgb", "acescg"][dice.below(2) as usize]
            )
        });
    }
    _ = write!(json, r#","channels":[{}]}}"#, rows.join(","));
    Json::read(&json, 1).unwrap().to().unwrap()
}

/// Two shots in which three things have a layer, and one of them may go along with another.
pub fn some_world(dice: &mut Dice) -> World {
    let mut world = World::new();
    for number in [BOX, BALL, CAMERA] {
        world.moves(number, &[], None);
        let key = (world.scene(), world.id(number));
        let layer = some_layer(dice, &world, number);
        world.0.motions.get_mut(&key).unwrap().takes[0].layers = vec![layer];
        let place = dice.place(3.0);
        world.placement(number).at.p = Value::Fixed(place);
    }
    if dice.below(2) == 0 {
        let placement = world.id(BOX);
        world.placement(BALL).parent = Some(Parent {
            placement,
            ..Parent::default()
        });
    }
    world
}

fn seen(world: &World, project: &Project, seconds: f64) -> SceneMoment {
    evaluate_scene(project, world.scene(), Some(world.id(CAMERA)), at(seconds))
}

/// Whoever changes how one layer is calculated finds it out here.
#[test]
fn one_layer_is_what_it_always_was() {
    let (mut dice, mut sum) = (Dice(42), 0xcbf2_9ce4_8422_2325_u64);
    for _ in 0..200 {
        let world = some_world(&mut dice);
        for _ in 0..5 {
            // This has every digit of every number.
            let is = format!("{:?}", seen(&world, &world.0, dice.part() * 4.0));
            let is = [
                ", focus_m: None",
                ", shift: [0.0, 0.0], blurs: 1.0",
                ", opened: None",
                ", motion_blur: 0.0, opens: -0.5",
                ", daylight: None",
                ", plain: None",
                ", middle: 0.18",
                ", hour: None",
                ", photo: None",
                ", moon: false",
                ", fog: None",
                ", corners: Corners { reach: 0.5, amount: 1.0 }",
                ", exposure: Exposure { aperture: 2.8, shutter: 180.0, iso: 800.0, \
                 filter: 9.44418384493836, brighter: 0.0, keep: true }, ev: 15.0",
                ", exposure: Exposure { aperture: 2.8, shutter: 180.0, iso: 800.0, \
                 filter: 0.0, brighter: 0.0, keep: true }, ev: 15.0",
                ", ev: 15.0",
                ", flat: None",
                ", stripes: false",
                ", ways: Ways { color: 1, light: 1, shadow: 1, sky: 1 }",
                ", all_across: false",
                ", across: None, cut: None, brighter: 0.0",
            ]
            .iter()
            .fold(is, |is, new| is.replace(new, ""))
            // These three threw one when the number was made.
            .replace(", shadow: false", ", shadow: true");
            // How a shape is written down is nothing to a layer.
            let (first, rest) = is.split_once("shapes: {").unwrap();
            let rest = &rest[rest.find("pictures: ").unwrap()..];
            for part in [first, rest].concat().split("MeshKey(") {
                let digits = part.find(|x: char| !x.is_ascii_digit());
                for byte in part[digits.unwrap()..].bytes() {
                    sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
    }
    assert_eq!(sum, 3_889_648_029_795_965_315);
}

/// Some more layers for all three, that cover or add, and weigh whatever they like.
pub fn many_layers(dice: &mut Dice, world: &mut World) {
    for number in [BOX, BALL, CAMERA] {
        let mut all = Vec::new();
        for at in 0..2 + dice.below(3) {
            let mut layer = some_layer(dice, world, number);
            layer.id = LayerId::new(at + 1, [2; 10]);
            layer.mode = ["add", "over"][dice.below(2) as usize].into();
            layer.weight = match dice.below(3) {
                0 => Value::Fixed(1.0),
                1 => Value::Fixed(dice.part() * 1.5),
                _ => keys(&[(0.5, dice.part()), (3.0, dice.part())]),
            };
            all.push(layer);
        }
        layers(world, number, all);
    }
}

pub fn layers(world: &mut World, number: usize, all: Vec<Layer>) {
    let key = (world.scene(), world.id(number));
    if !world.0.motions.contains_key(&key) {
        world.moves(number, &[], None);
    }
    world.0.motions.get_mut(&key).unwrap().takes[0].layers = all;
}

fn keys(all: &[(f64, f64)]) -> Value<f64> {
    let all = all.iter().map(|(t, v)| {
        let t = at(*t).flicks();
        format!(r#"{{"t":{t},"v":{v:?},"shape":"line"}}"#)
    });
    let all = all.collect::<Vec<_>>().join(",");
    let json = Json::read(&format!(r#"{{"keys":[{all}]}}"#), 1);
    json.unwrap().to().unwrap()
}

/// What is off or weighs nothing is as if it was not there, to the last bit.
#[test]
fn a_layer_that_is_off_leaves_nothing_behind() {
    let (mut dice, mut different) = (Dice(7), 0);
    for _ in 0..200 {
        let mut world = some_world(&mut dice);
        many_layers(&mut dice, &mut world);
        let of = (
            world.scene(),
            world.id([BOX, BALL, CAMERA][dice.below(3) as usize]),
        );
        let count = world.0.motions[&of].takes[0].layers.len();
        let one = dice.below(count as u64) as usize;
        let with = |change: &dyn Fn(&mut Vec<Layer>)| {
            let mut other = world.0.clone();
            change(&mut other.motions.get_mut(&of).unwrap().takes[0].layers);
            other
        };
        let gone = with(&|all| drop(all.remove(one)));
        let others = [
            with(&|all| all[one].on = false),
            with(&|all| all[one].weight = Value::Fixed(0.0)),
            with(&|all| all[one].weight = keys(&[(0.0, 0.0), (9.0, 0.0)])),
        ];
        for _ in 0..5 {
            let seconds = dice.part() * 4.0;
            let look = |project| format!("{:?}", seen(&world, project, seconds));
            let without = look(&gone);
            for other in &others {
                assert!(look(other) == without);
            }
            different += usize::from(look(&world.0) != without);
        }
    }
    assert!(different > 700, "{different}");
}

/// A layer as it is written, with a point at the beginning if it has a place.
pub fn layer(mode: &str, weight: &str, place: Option<[f64; 3]>, rest: &str) -> Layer {
    let place = place.map(|p| {
        let point = format!(r#"{{"id":"pt_{:026}","p":{p:?},"t":0}}"#, 1);
        format!(r#","position":{{"path":{{"points":[{point}]}}}}"#)
    });
    let place = place.unwrap_or_default();
    let id = format!("ly_{:026}", 1);
    let json = format!(r#"{{"id":"{id}","mode":"{mode}","weight":{weight}{place}{rest}}}"#);
    Json::read(&json, 1).unwrap().to().unwrap()
}

fn row(field: &str, v: &str) -> String {
    format!(r#","channels":[{{"field":"{field}","keys":[{{"t":0,"v":{v}}}]}}]"#)
}

fn same(is: &[f64], should: &[f64]) {
    let near = is.iter().zip(should).all(|(a, b)| (a - b).abs() < 1e-12);
    assert!(near && is.len() == should.len(), "{is:?}, not {should:?}");
}

/// The numbers here were calculated by hand.
#[test]
fn layers_lie_on_each_other_as_it_was_calculated_by_hand() {
    let mut world = World::new();
    let place = |world: &mut World, all: Vec<Layer>, below: [f64; 3], should: [f64; 3]| {
        world.placement(BOX).at.p = Value::Fixed(below);
        layers(world, BOX, all);
        same(&world.ask(BOX, 0.5).p, &should);
    };
    let add = |w, p| layer("add", w, Some(p), "");
    let over = |w, p| layer("over", w, Some(p), "");
    let below = [1.0, 2.0, 3.0];
    let half = r#"{"keys":[{"t":0,"v":0,"shape":"line"},{"t":705600000,"v":1}]}"#;
    for (one, should) in [
        (add("0.5", [2.0, -4.0, 6.0]), [2.0, 0.0, 6.0]),
        (over("0.5", [3.0, 0.0, 1.0]), [2.0, 1.0, 2.0]),
        // Half a second into a weight that comes within one.
        (add(half, [2.0, -4.0, 6.0]), [2.0, 0.0, 6.0]),
        (over("1", [3.0, 0.0, 1.0]), [3.0, 0.0, 1.0]),
    ] {
        place(&mut world, vec![one], below, should);
    }
    // 0 and half the way to 3 is 2, one more is 3, and a quarter of the way to 7 is 4.
    let three = || {
        let x = |x| [x, 0.0, 0.0];
        vec![over("0.5", x(3.0)), add("1", x(1.0)), over("0.25", x(7.0))]
    };
    place(&mut world, three(), [1.0, 0.0, 0.0], [4.0, 0.0, 0.0]);
    let mut alone = three();
    alone[1].solo = true;
    place(&mut world, alone, [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
    let mut not_that = three();
    not_that[1].fields = vec!["at.s".into()];
    place(&mut world, not_that, [1.0, 0.0, 0.0], [3.25, 0.0, 0.0]);

    let now = |world: &mut World, all: Vec<Layer>, field: &str| {
        layers(world, BOX, all);
        let said = said(&world.0, world.id(BOX), field, at(0.5), None, true).unwrap();
        said.value().1
    };
    let rows = |mode, w, field: &str, v: &str| layer(mode, w, None, &row(field, v));
    let numbers = |is: &Json, keyed| numbers_of(keyed, is, false).unwrap();
    world.placement(BOX).at.s = Value::Fixed([2.0; 3]);
    let larger = rows("add", "0.5", "at.s", "[1.5,1,0.5]");
    let is = now(&mut world, vec![larger], "at.s");
    same(&numbers(&is, Keyed::Numbers(3)), &[2.5, 2.0, 1.5]);
    let color = "materials.main.base.base_color";
    let light = |v: &str| format!(r#"{{"space":"acescg","v":{v}}}"#);
    let below = rows("over", "1", color, &light("[0.2,0.2,0.2]"));
    let more = rows("add", "0.5", color, &light("[0.2,0,-0.1]"));
    let is = now(&mut world, vec![below, more], color);
    same(&numbers(&is, Keyed::Color)[..3], &[0.3, 0.2, 0.15]);
    for (w, should) in [("0.49", true), ("0.5", false)] {
        let is = now(
            &mut world,
            vec![rows("add", w, "show.picture", "false")],
            "show.picture",
        );
        assert_eq!(is, Json::read(&should.to_string(), 1).unwrap(), "{w}");
    }

    // What is added to something that goes along with another one turns with that.
    let turn = Quat::about([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_2).unwrap();
    layers(&mut world, BOX, Vec::new());
    let at_ = &mut world.placement(BOX).at;
    (at_.p, at_.s) = (Value::Fixed([1.0, 2.0, 3.0]), Value::Fixed([1.0; 3]));
    at_.q = Value::Fixed(Turn::Quat(turn.0));
    let placement = world.id(BOX);
    let ball = world.placement(BALL);
    ball.at.p = Value::Fixed([0.0, 1.0, 0.0]);
    ball.parent = Some(Parent {
        placement,
        ..Parent::default()
    });
    layers(&mut world, BALL, vec![add("0.5", [2.0, 0.0, 0.0])]);
    // A quarter around y takes x to minus z.
    same(&world.ask(BALL, 0.5).p, &[1.0, 3.0, 2.0]);
}

/// How far it is from one direction to another, in radians. A sine is exact where a cosine is not.
pub fn between(a: Quat, b: Quat) -> f64 {
    let Quat([x, y, z, w]) = a.back() * b;
    2.0 * atan2(length([x, y, z]), w.abs())
}

#[test]
fn a_layer_turns_so_much_of_the_way() {
    let axes = |q: Quat| q.to_axes().unwrap();
    let back = |is| Quat::from_axes(is).unwrap();
    let layer = Layer::default();
    let laid = |w| Laid {
        at: 0,
        layer: &layer,
        w,
    };
    let mut dice = Dice(5);
    let mut some = || loop {
        let ([x, y, z], [w, ..]) = (dice.place(1.0), dice.place(1.0));
        if let Some(q) = Quat([x, y, z, w]).unit() {
            return q;
        }
    };
    for _ in 0..10_000 {
        let (b, x) = (some(), some());
        assert!(between(back(laid(0.0).turn(axes(b), axes(x))), b) < 1e-9);
        assert_eq!(laid(1.0).turn(axes(b), axes(x)), axes(x));
        let half = back(laid(0.5).turn(axes(b), axes(x)));
        let ways = [between(b, half), between(half, x)];
        assert!((ways[0] - ways[1]).abs() < 1e-9, "{ways:?}");
        assert!((ways[0] + ways[1] - between(b, x)).abs() < 1e-9);
    }
    // Half of the way from a quarter around y to a quarter around x. Written down by hand: whoever
    // multiplies the other way round ends somewhere else.
    let r = 0.5_f64.sqrt();
    let is = laid(0.5).turn(axes(Quat([0.0, r, 0.0, r])), axes(Quat([r, 0.0, 0.0, r])));
    let sixth = 1.0 / 6.0_f64.sqrt();
    let should = Quat([sixth, sixth, 0.0, 2.0 * sixth]);
    for (is, should) in axes(back(is)).iter().zip(axes(should)) {
        same(is, &should);
    }
}

/// One layer goes along its path and one on top looks at something, both within something that is
/// turned itself.
#[test]
fn half_a_look_is_in_the_middle_between_both() {
    let mut world = World::new();
    let turn = Quat::about([0.3, 1.0, 0.2], 1.1).unwrap();
    world.placement(BOX).at.q = Value::Fixed(Turn::Quat(turn.0));
    let placement = world.id(BOX);
    world.placement(BALL).parent = Some(Parent {
        placement,
        ..Parent::default()
    });
    let points = [([0.0; 3], Some(0.0)), ([3.0, 1.0, -2.0], Some(2.0))];
    world.moves(BALL, &points, Some(kino_document::Along::default()));
    let key = (world.scene(), world.id(BALL));
    let below = world.0.motions[&key].takes[0].layers[0].clone();
    let target = world.id(CAMERA);
    let looks = format!(r#","facing":{{"at":{{"target":{{"placement":"{target}"}}}}}}"#);
    let mut ask = |w: &str| {
        let above = layer("over", w, None, &looks);
        layers(&mut world, BALL, vec![below.clone(), above]);
        let is = world.ask(BALL, 1.0);
        let seen = evaluate_scene(&world.0, world.scene(), None, at(1.0));
        let its = |number: u32| seen.numbers[number as usize] == world.id(BALL);
        let mut things = seen.moment.all();
        let ball = things.find(|thing| its(thing.number)).unwrap();
        let turn = Quat::from_axes(ball.place.turn.columns()).unwrap();
        (is.facing, is.p, turn)
    };
    let [(along, p, a), (_, _, half), (at_it, _, b)] = ["0", "0.5", "1"].map(&mut ask);
    let camera = world.ask(CAMERA, 1.0).p;
    let way = unit(subtract(camera, p)).unwrap();
    assert!(dot(way, at_it) > 1.0 - 1e-9, "{way:?} {at_it:?}");
    assert!(dot(along, at_it) < 0.99);
    let own = &world.0.placements[&world.id(BALL)].1;
    assert!(own.parent.is_some());
    // What is drawn has as many digits as this needs.
    let ways = [between(a, half), between(half, b)];
    assert!((ways[0] - ways[1]).abs() < 1e-6, "{ways:?}");
    assert!((ways[0] + ways[1] - between(a, b)).abs() < 1e-6, "{ways:?}");
}

#[test]
fn every_layer_says_whether_it_counts_and_why_not() {
    let mut world = World::new();
    let p = Some([1.0; 3]);
    let turns = |by: &str, more: &str| {
        let axes = r#""axes":{"x":{"keys":[{"t":0,"v":9}]}}"#;
        format!(r#","addBy":"{by}","facing":{{{more}{axes}}}"#)
    };
    let mut all = vec![
        layer("over", "1", p, ""),
        layer("add", "0", p, ""),
        layer("later", "1", p, ""),
        layer("add", "1", p, r#","fields":["at.s"]"#),
        layer("add", "1", p, r#","on":false"#),
        layer("add", "1", p, r#","mask":["arm"]"#),
        layer("add", "1", p, r#","from":"rule""#),
        layer("add", "0.5", None, r#","facing":{"along":{}}"#),
        layer("add", "0.5", None, &turns("", "")),
        layer("add", "0.5", None, &turns("later", "")),
        layer("add", "0.5", None, &turns("axes", "")),
        layer("add", "0.5", None, &turns("axes", r#""along":{},"#)),
    ];
    let mut look = |all: &[Layer]| {
        layers(&mut world, BOX, all.to_vec());
        let now = layers_now(&world.0, world.id(BOX), at(0.0));
        let now = now
            .into_iter()
            .map(|now| (now.counts, now.why.unwrap_or_default()));
        now.collect::<Vec<_>>()
    };
    let is = look(&all);
    let should = [
        (true, ""),
        (false, "no weight"),
        (false, "not known here"),
        (true, "not one of its fields"),
        (false, "off"),
        (false, "some parts"),
        (false, "by hand"),
        (true, "facing does nothing: only what covers"),
        (true, "nobody said how its turns add"),
        (true, "its turns add as \"later\", which is not known here"),
        (true, ""),
        (true, "only what covers"),
    ];
    for ((counts, why), (should, says)) in is.iter().zip(should) {
        assert_eq!(*counts, should, "{why}");
        assert!(
            why.contains(says) && why.is_empty() == says.is_empty(),
            "{why}, not {says}"
        );
    }
    all[7].solo = true;
    let counts = look(&all).into_iter().map(|(counts, _)| counts);
    assert_eq!(counts.filter(|counts| *counts).count(), 1);
}
