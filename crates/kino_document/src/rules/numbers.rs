//! V-06: directions have length 1, nothing has the size 0 in two directions for good, and no
//! number is endless.

use super::{Broken, Rule, layers, motion, placed, rigged, way};
use crate::change::{Place, Step};
use crate::field::Field;
use crate::files::Project;
use crate::json::{Is, Json};
use crate::records::{Placement, Turn, TurnAxes};
use crate::scene_records::Axes;
use crate::value::Value;

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    let mut say = |path: Vec<Step>, (why, fix, stops): Wrong| {
        let say = format!("{why} of {}", project.call(at));
        out.push(Broken::new(Rule::Numbers, at, path, say, fix).stops(stops));
    };
    for (_, to, layer) in motion(project, at).into_iter().flat_map(layers) {
        for (i, key) in layer.facing.iter().flat_map(|is| &is.keys).enumerate() {
            if let Some(wrong) = turn(key.v) {
                say(way(&to, "facing.keys.#.v", &[i]), wrong);
            }
        }
        let axes = layer.turning().into_iter().flat_map(TurnAxes::all);
        for (axis, name) in axes.zip([
            "facing.axes.x.keys.#",
            "facing.axes.y.keys.#",
            "facing.axes.z.keys.#",
        ]) {
            for (i, key) in axis.keys.iter().enumerate() {
                if !TurnAxes::can_be_counted(key) {
                    say(way(&to, name, &[i]), beyond());
                }
            }
        }
        let axes = layer.position.iter().filter_map(|is| is.axes.as_ref());
        for (axis, name) in axes.flat_map(Axes::all).zip([
            "position.axes.x.keys.#",
            "position.axes.y.keys.#",
            "position.axes.z.keys.#",
        ]) {
            for (i, key) in axis.keys.iter().enumerate() {
                let handles = [&key.r#in, &key.out].into_iter().flatten();
                let mut ends = handles.map(|handle| key.v + handle.v).chain([key.v]);
                if ends.any(|x| !x.is_finite()) {
                    say(way(&to, name, &[i]), too_large());
                }
            }
        }
        let at = layer.facing.as_ref().and_then(|is| is.at.as_ref());
        if let Some(wrong) = at.and_then(|at| value("p", &at.target.p.write())) {
            say(way(&to, "facing.at.target.p", &[]), wrong);
        }
        for (level, n, part) in rigged(layer) {
            let to = way(&way(&to, "rig", &[]), level, &[]);
            let looks = part.at.as_ref().map(|at| at.target.p.write());
            for (name, is) in [
                ("#.p", Some(part.p.write())),
                ("#.at.target.p", looks),
                ("#.values", Some(part.values.write())),
            ] {
                if let Some(wrong) = is.and_then(|is| value("p", &is)) {
                    say(way(&to, name, &[n]), wrong);
                }
            }
        }
        for (n, channel) in layer.channels.iter().enumerate() {
            for (i, key) in channel.keys.iter().enumerate() {
                if let Some(wrong) = value(&channel.field, &key.v) {
                    say(way(&to, "channels.#.keys.#.v", &[n, i]), wrong);
                }
            }
        }
    }
    match at {
        Place::Placement(..) | Place::Within(..) => {
            if let Some(is) = placed(project, at) {
                stands(is, &mut say);
            }
        }
        Place::Shot(_, id) if let Some((_, shot)) = project.shots.get(&id) => {
            for (i, framing) in shot.framing.iter().enumerate() {
                if let Some((why, fix, _)) = framing.q.and_then(turn) {
                    // Only this picture of another shape cannot be made.
                    say(way(&[], "framing.#.q", &[i]), (why, fix, false));
                }
            }
        }
        _ => {}
    }
}

/// What it is, what to do, and whether nothing can be calculated with it.
type Wrong = (String, &'static str, bool);

const NO_SIZE: &str = "give it a size that is 0 in one direction at most";

fn stands(is: &Placement, say: &mut dyn FnMut(Vec<Step>, Wrong)) {
    let at = |name, i: Option<usize>| match i {
        None => way(&[], name, &[]),
        Some(i) => way(&way(&[], name, &[]), "keys.#.v", &[i]),
    };
    each(&is.at.q, &mut |i, q| {
        if let Some(wrong) = turn(*q) {
            say(at("at.q", i), wrong);
        }
    });
    // What grows or goes away has no size for a moment.
    if let Some(wrong) = is.at.s.fixed().and_then(|s| size(*s)) {
        say(at("at.s", None), wrong);
    }
}

/// The value, or every one that it has at some moment and the number of that.
fn each<T>(value: &Value<T>, look: &mut dyn FnMut(Option<usize>, &T)) {
    match value {
        Value::Fixed(value) => look(None, value),
        Value::Keys(keys) => {
            for (i, key) in keys.keys.iter().enumerate() {
                look(Some(i), &key.v);
            }
        }
        _ => {}
    }
}

fn beyond() -> Wrong {
    let say = "an angle is beyond a million degrees: that".into();
    (say, "write one from -1000000 to 1000000", true)
}

fn too_large() -> Wrong {
    let say = "a number is too large: that".into();
    (say, "write one below 1.8e308", true)
}

fn turn(is: Turn) -> Option<Wrong> {
    let q = match is {
        Turn::Quat(q) => q,
        Turn::Angles(e, _) => {
            let fits = e.iter().all(|x| x.abs() <= TurnAxes::FAR);
            return (!fits).then(beyond);
        }
    };
    let sum: f64 = q.iter().map(|x| x * x).sum();
    let length = sum.sqrt();
    let some = length > 0.0 && length.is_finite();
    if some && (length - 1.0).abs() <= 1e-6 {
        return None;
    }
    let say = format!("a direction has the length {length}, not 1: that");
    let fix = "divide its four numbers by its length, or turn it anew";
    Some((say, fix, !some))
}

fn size(s: [f64; 3]) -> Option<Wrong> {
    let none = s.iter().filter(|x| **x == 0.0).count();
    let say = || "a size is 0 in more than one direction: that".to_string();
    (none > 1).then(|| (say(), NO_SIZE, true))
}

fn value(name: &str, value: &Json) -> Option<Wrong> {
    fn endless(json: &Json) -> bool {
        match &json.is {
            Is::Number(text) => text.parse().is_ok_and(|x: f64| !x.is_finite()),
            Is::List(all) => all.iter().any(endless),
            Is::Object(all) => all.iter().any(|(_, one)| endless(one)),
            _ => false,
        }
    }
    if endless(value) {
        return Some(too_large());
    }
    match name {
        "at.q" => turn(value.clone().to().ok()?),
        _ => None,
    }
}
