//! V-04: the moments on a path follow each other, at least a millisecond after it has left the
//! one before. So do those of keys.

use kino_math::Time;

use super::{Broken, MOMENT, Rule, field, layers, motion, placed, rigged, seconds, way};
use crate::change::{Place, Step};
use crate::field::During;
use crate::files::Project;
use crate::records::{Length, Motion, Point, TurnAxes};
use crate::scene_records::{Axes, Fog, Row, WorldSun};
use crate::value::{Key, Value};

/// Keys that come too early are left out, so nothing stops because of them.
fn keys<T>(all: &[Key<T>], project: &Project, at: Place, to: Vec<Step>, out: &mut Vec<Broken>) {
    for (i, two) in all.windows(2).enumerate() {
        let next = two[0].t.flicks().saturating_add(MOMENT);
        if two[1].t.flicks() < next {
            let (who, t, before) = (project.call(at), seconds(two[1].t), seconds(two[0].t));
            let say = format!("a key of {who} is at {t}, but the one before is at {before}");
            let next = seconds(kino_math::Time::from_flicks(next));
            let fix = format!("give it a time of {next} or later, or take it out");
            let path = [&to[..], &[Step::At(i + 1), field("t")]].concat();
            out.push(Broken::new(Rule::Times, at, path, say, fix));
        }
    }
}

/// The same for keys that stand in a field itself.
fn own<T>(value: &Value<T>, project: &Project, at: Place, to: Vec<Step>, out: &mut Vec<Broken>) {
    if let Value::Keys(is) = value {
        let to = [&to[..], &[field("keys")]].concat();
        keys(&is.keys, project, at, to, out);
    }
}

/// What is so for a while ends after it began, and takes no less than no time to change over.
fn span(
    range: Option<During>,
    blend: Time,
    (project, at): (&Project, Place),
    to: &[Step],
    out: &mut Vec<Broken>,
) {
    let mut say = |name, say: &str, fix| {
        let say = format!("{say} of what {} is on", project.call(at));
        let path = [to, &[field(name)]].concat();
        out.push(Broken::new(Rule::Times, at, path, say, fix));
    };
    if range.is_some_and(|is| is.end.is_some_and(|end| end <= is.from)) {
        say("range", "a part ends before it begins", "let it end later");
    }
    if blend < Time::default() {
        let why = "less than no time to change over to a part";
        say("blend", why, "write 0 or more");
    }
}

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    if let Place::Scene(id) = at
        && let Some(scene) = project.scenes.get(&id)
    {
        let sky = &scene.sky;
        let to = |name| vec![field("sky"), field(name)];
        own(&sky.time, project, at, to("time"), out);
        own(&sky.haze, project, at, to("haze"), out);
        if let Some(clouds) = &sky.clouds {
            let to = [&to("clouds")[..], &[field("cover")]].concat();
            own(&clouds.cover, project, at, to, out);
        }
        let suns = sky.world.iter().flat_map(|world| world.suns.iter());
        for (sun, is) in suns.flat_map(|(sun, is)| is.values().map(move |is| (sun, is))) {
            let to = [
                to("world"),
                vec![field("suns"), Step::Name(sun.as_str().into())],
            ];
            let to = [to.concat(), WorldSun::way_to(is.0)].concat();
            own(is.1, project, at, to, out);
        }
        for (name, is) in scene.corners.values() {
            own(is, project, at, vec![field("corners"), field(name)], out);
        }
        for (name, is) in scene.fog.iter().flat_map(Fog::values) {
            own(is, project, at, vec![field("fog"), field(name)], out);
        }
    }
    for (_, to, layer) in motion(project, at).into_iter().flat_map(layers) {
        for (level, n, part) in rigged(layer) {
            let to = way(&way(&to, "rig", &[]), level, &[]);
            let to = [&to[..], &[Step::At(n)]].concat();
            span(part.range, part.blend, (project, at), &to, out);
        }
        for (n, focus) in layer.focus.iter().enumerate() {
            let to = way(&to, "focus.#", &[n]);
            let [from, end] = focus.range;
            let end = Some(end);
            span(
                Some(During { from, end }),
                focus.blend,
                (project, at),
                &to,
                out,
            );
            if let Some(Value::Keys(is)) = &focus.distance {
                let to = way(&to, "distance.keys", &[]);
                keys(&is.keys, project, at, to, out);
            }
        }
        if let Value::Keys(is) = &layer.weight {
            keys(&is.keys, project, at, way(&to, "weight.keys", &[]), out);
        }
        let axes = layer.turning().into_iter().flat_map(TurnAxes::all);
        let names = [
            "facing.axes.x.keys",
            "facing.axes.y.keys",
            "facing.axes.z.keys",
        ];
        for (axis, name) in axes.zip(names) {
            keys(&axis.keys, project, at, way(&to, name, &[]), out);
        }
        let axes = layer.position.iter().filter_map(|is| is.axes.as_ref());
        let names = [
            "position.axes.x.keys",
            "position.axes.y.keys",
            "position.axes.z.keys",
        ];
        for (axis, name) in axes.flat_map(Axes::all).zip(names) {
            keys(&axis.keys, project, at, way(&to, name, &[]), out);
        }
        for (n, channel) in layer.channels.iter().enumerate() {
            let to = way(&to, "channels.#.keys", &[n]);
            keys(&channel.keys, project, at, to, out);
        }
    }
    for (_, to, layer) in motion(project, at).into_iter().flat_map(layers) {
        let spans = layer.position.iter().flat_map(|is| &is.spans).enumerate();
        let mut last: Option<Time> = None;
        for (n, span) in spans.filter(|(_, span)| span.follow.is_some()) {
            let from = span.range.from;
            let to = |name| {
                way(&to, "position.spans.#", &[n])
                    .into_iter()
                    .chain([field(name)])
            };
            let who = project.call(at);
            if let Some(last) = last.replace(from).filter(|last| from <= *last) {
                let [from, last] = [from, last].map(seconds);
                let say =
                    format!("{who} follows something from {from} on, but before that from {last}");
                let (fix, path) = ("let it begin after the one before", to("range").collect());
                out.push(Broken::new(Rule::Times, at, path, say, fix));
            }
            if span.range.end.is_some_and(|end| end <= from) {
                let say = format!("{who} stops to follow something before it begins");
                let path = to("range").collect();
                out.push(Broken::new(Rule::Times, at, path, say, "let it end later"));
            }
            if span.blend < Time::default() {
                let say = format!("{who} changes over to what it follows in less than no time");
                let path = to("blend").collect();
                out.push(Broken::new(Rule::Times, at, path, say, "write 0 or more"));
            }
        }
    }
    match at {
        Place::Placement(..) | Place::Within(..) if let Some(is) = placed(project, at) => {
            if let Place::Placement(..) = at {
                own(&is.at.s, project, at, way(&[], "at.s", &[]), out);
            }
            for (n, step) in is.clock.step.iter().enumerate() {
                if step.range.is_some_and(|[from, end]| end <= from) {
                    let say = format!(
                        "a part of the clock of {} ends before it begins",
                        project.call(at)
                    );
                    let path = way(&[], "clock.step.#.range", &[n]);
                    out.push(Broken::new(Rule::Times, at, path, say, "let it end later"));
                }
            }
        }
        Place::Row(_, id) if let Some((_, Row::Sound(is))) = project.rows.get(&id) => {
            own(&is.gain, project, at, vec![field("gain")], out);
        }
        Place::Entity(id) if let Some(entity) = project.entities.get(&id) => {
            for (name, part) in entity.parts.iter() {
                let its = [
                    field("parts"),
                    Step::Name(name.as_str().into()),
                    field("body"),
                ];
                for (path, is) in part.body.lengths().into_iter().flatten() {
                    let to = way(&its, path, &[]);
                    match is {
                        Length::One(is) => own(is, project, at, to, out),
                        Length::Two(is) => own(is, project, at, to, out),
                        Length::Three(is) => own(is, project, at, to, out),
                    }
                }
                if let Some(is) = part.body.tone() {
                    own(is, project, at, way(&its, "params.color", &[]), out);
                }
            }
            for (slot, material) in entity.materials.iter() {
                for value in material.base.values() {
                    if let Value::Keys(is) = value {
                        let mut to = vec![field("materials"), Step::Name(slot.as_str().into())];
                        // Further in there are names that anybody can choose.
                        to.push(field("base"));
                        let mut found = Vec::new();
                        keys(&is.keys, project, at, Vec::new(), &mut found);
                        out.extend(found.into_iter().map(|one| Broken {
                            path: to.clone(),
                            ..one
                        }));
                    }
                }
            }
        }
        _ => {}
    }
    for (path, points, _) in motion(project, at).map(paths).unwrap_or_default() {
        let mut last: Option<i64> = None;
        for (i, point) in points.iter().enumerate() {
            let (Some(t), Some(leaves)) = (point.t, point.leaves()) else {
                continue;
            };
            let Some(before) = last.replace(leaves.flicks()) else {
                continue;
            };
            let next = before.saturating_add(MOMENT);
            if t.flicks() >= next {
                continue;
            }
            let [before, next] = [before, next]
                .map(kino_math::Time::from_flicks)
                .map(seconds);
            let (point, who) = (called(point), project.name(at));
            let say = format!(
                "the point {point} of {who} is at {}, but it is at the one before until {before}",
                seconds(t)
            );
            let fix = format!("give it a time of {next} or later, or take its time away");
            let path = [&path[..], &[Step::At(i), field("t")]].concat();
            out.push(Broken::new(Rule::Times, at, path, say, fix).stops(true));
        }
    }
}

pub fn called(point: &Point) -> String {
    let name = point.name.as_ref().map(|name| format!("\"{name}\""));
    name.unwrap_or_else(|| point.id.to_string())
}

/// The points of every path of a motion, the way to them, and whether they say where it is at
/// which moment. Those of something that is done need not.
pub fn paths(motion: &Motion) -> Vec<(Vec<Step>, &[Point], bool)> {
    let mut all = Vec::new();
    for (_, to, layer) in layers(motion) {
        if let Some(position) = &layer.position {
            if let Some(path) = &position.path {
                let to = way(&to, "position.path.points", &[]);
                all.push((to, &path.points[..], true));
            }
            for (i, span) in position.spans.iter().enumerate() {
                if let Some(path) = &span.path {
                    let to = way(&to, "position.spans.#.path.points", &[i]);
                    all.push((to, &path.points[..], true));
                }
            }
        }
        for (i, act) in layer.acts.iter().enumerate() {
            all.push((way(&to, "acts.#.path", &[i]), &act.path[..], false));
        }
    }
    all
}
