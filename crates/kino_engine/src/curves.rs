//! How fast something goes and every value that changes, as lines in the time of a film.

use kino_commands::Refusal;
use kino_commands::others::TimelineCurves;
use kino_document::{
    ANGLES, Channel, Clock, Field, Handle, Is, Json, Keyed, LayerId, PLACES, PlacementId, PointId,
    Project, SceneId, Shot, ShotId,
};
use kino_evaluate::{
    Shows, Track, ValueLine, handles_as_now, layer_of, legs_of, numbers_of, said, scene_of,
    scene_time, speed, way_of,
};
use kino_math::{Time, color::Space};

use crate::clock::seen;
use crate::film::frames_of;
use crate::keys::unit;
use crate::markers::marker_of;
use crate::outline::{object, or_nothing, text};

/// In more steps than a screen has points nobody could see a line.
const COLUMNS: i64 = 32_768;

/// The part of a film in which one shot shows something, or a part of the time of a scene.
struct Part<'a> {
    id: PlacementId,
    /// The shot, and when it begins.
    shot: Option<(&'a Shot, i64)>,
    from: i64,
    to: i64,
}

impl Part<'_> {
    /// The moment of the scene that is seen then.
    fn scene(&self, at: i64) -> Time {
        let Some((shot, start)) = self.shot else {
            return Time::from_flicks(at);
        };
        scene_time(shot, Time::from_flicks(at.saturating_sub(start)))
    }

    /// How many times as long as its own time something takes that is seen then.
    fn slow(&self, clock: &Clock, at: i64) -> f64 {
        let mut fast = f64::from(clock.rate.0) / f64::from(clock.rate.1.max(1));
        if let Some((shot, start)) = self.shot {
            let rate = speed(shot, Time::from_flicks(at.saturating_sub(start)));
            fast *= rate.map_or(0.0, |rate| f64::from(rate.0) / f64::from(rate.1.max(1)));
        }
        if fast == 0.0 { 0.0 } else { 1.0 / fast }
    }

    fn name(&self) -> Option<ShotId> {
        self.shot.map(|(shot, _)| shot.id)
    }
}

/// Everything that is asked for, and where it is seen.
struct Wanted<'a> {
    project: &'a Project,
    from: i64,
    to: i64,
    columns: i64,
    parts: Vec<Part<'a>>,
    /// Where the moments of each scene are seen. Without one it is about a scene alone.
    shows: Vec<(SceneId, Shows<'a>)>,
    /// More keys than that in one line are none.
    most: usize,
}

/// One of all that somebody said.
struct Mark {
    own: Time,
    /// The how manieth of all it is.
    n: usize,
    v: Vec<f64>,
    shape: String,
    r#in: Option<Grip>,
    out: Option<Grip>,
    pace: Option<Paced>,
    /// The marker that it goes along with.
    marker: Json,
}
type Grip = (Time, Vec<f64>);

struct Paced {
    point: PointId,
    side: &'static str,
    said: Json,
    most: f64,
}

/// A line of one placement: what it is about, and what it is at a moment of its own time.
struct Line<'a> {
    id: PlacementId,
    /// `None` when it is how fast it goes.
    field: Option<String>,
    kind: &'static str,
    unit: String,
    each: usize,
    at: Box<dyn Fn(Time) -> [f64; 4] + 'a>,
    marks: Vec<Mark>,
    /// How many keys or points there are.
    among: usize,
}

impl Wanted<'_> {
    /// The numbers of a line for all moments that are seen.
    fn numbers(&self, line: &Line, part: &Part, clock: &Clock) -> Vec<f64> {
        let whole = i128::from(self.to - self.from).max(1);
        let long = i128::from(part.to - part.from);
        let steps = (long * i128::from(self.columns) + whole - 1) / whole;
        let steps = steps.max(1);
        let moments = (0..=steps).map(|i| {
            let by = i64::try_from(long * i / steps).unwrap_or_default();
            (line.at)(clock.own(part.scene(part.from + by)))
        });
        moments
            .flat_map(|is| is.into_iter().take(line.each))
            .collect()
    }

    /// Where a moment of the own time of something is seen, and in which part.
    fn seen(&self, id: PlacementId, clock: &Clock, own: Time) -> Vec<(i64, Time, &Part<'_>)> {
        let t = seen(clock, own);
        let its = || self.parts.iter().filter(|part| part.id == id);
        let Some((scene, _)) = self.project.placements.get(&id) else {
            return Vec::new();
        };
        let Some((_, shows)) = self.shows.iter().find(|(one, _)| one == scene) else {
            let all = its().filter(|part| (part.from..=part.to).contains(&t.flicks()));
            return all.map(|part| (t.flicks(), t, part)).collect();
        };
        let all = shows.at(t).into_iter().filter_map(|is| {
            let at = is.from.flicks();
            let part = its().find(|part| part.name() == Some(is.shot))?;
            (self.from..=self.to).contains(&at).then_some((at, t, part))
        });
        all.collect()
    }

    /// One below the other: the same value of several cameras is one lane.
    fn lanes(&self, lines: &[Line]) -> Json {
        let mut names: Vec<&Option<String>> = Vec::new();
        for line in lines {
            if !names.contains(&&line.field) {
                names.push(&line.field);
            }
        }
        let lanes = names.into_iter().filter_map(|field| {
            let its: Vec<_> = lines.iter().filter(|line| line.field == *field).collect();
            let (mut seen, mut keys, mut of) = (Vec::new(), Vec::new(), 0);
            for line in &its {
                let clock = &self.project.placements.get(&line.id)?.1.clock;
                for part in self.parts.iter().filter(|part| part.id == line.id) {
                    seen.push((line, part, self.numbers(line, part, clock)));
                }
                for mark in &line.marks {
                    for (at, t, part) in self.seen(line.id, clock, mark.own) {
                        of += 1;
                        if keys.len() <= self.most {
                            let slow = part.slow(clock, at);
                            keys.push(key((line.id, line.among), mark, (at, t), part, slow));
                        }
                    }
                }
            }
            if keys.len() > self.most {
                keys.clear();
            }
            let short = short(&mut seen.iter().flat_map(|(_, _, all)| all.iter().copied()));
            let lines = seen.into_iter().map(|(line, part, all)| {
                let all = all.into_iter().map(|x| short(x).write());
                object([
                    ("placement", text(part.id)),
                    ("shot", or_nothing(part.name())),
                    ("from", part.from.write()),
                    ("to", part.to.write()),
                    ("each", (line.each as i64).write()),
                    ("v", Is::List(all.collect()).into()),
                ])
            });
            Some(object([
                ("field", or_nothing(field.as_ref())),
                ("kind", text(its[0].kind)),
                ("unit", text(&its[0].unit)),
                ("lines", Is::List(lines.collect()).into()),
                ("keys", Is::List(keys).into()),
                ("of", i64::from(of).write()),
            ]))
        });
        object([("lanes", Is::List(lanes.collect()).into())])
    }
}

fn key(
    (id, among): (PlacementId, usize),
    mark: &Mark,
    (at, t): (i64, Time),
    part: &Part,
    slow: f64,
) -> Json {
    let grip = |grip: &Option<Grip>| match grip {
        Some((t, v)) => object([("t", t.write()), ("v", v.write())]),
        None => Is::Nothing.into(),
    };
    let pace = mark.pace.as_ref();
    let nothing = || Is::Nothing.into();
    object([
        ("placement", text(id)),
        ("shot", or_nothing(part.name())),
        ("at", at.write()),
        ("t", t.write()),
        ("own", mark.own.write()),
        ("n", (mark.n as i64).write()),
        ("among", (among as i64).write()),
        ("v", mark.v.write()),
        ("shape", text(&mark.shape)),
        ("in", grip(&mark.r#in)),
        ("out", grip(&mark.out)),
        ("slow", slow.write()),
        ("point", or_nothing(pace.map(|is| is.point))),
        ("side", or_nothing(pace.map(|is| is.side))),
        ("pace", pace.map_or_else(nothing, |is| is.said.clone())),
        ("most", pace.map_or_else(nothing, |is| is.most.write())),
        ("marker", mark.marker.clone()),
    ])
}

/// Leaves out the digits that nobody can see: those below a hundred thousandth of how far apart
/// all numbers are. That makes the answer half as long.
fn short(all: &mut dyn Iterator<Item = f64>) -> impl Fn(f64) -> f64 + use<> {
    let [low, high] = all.fold([f64::MAX, f64::MIN], |[low, high], x| {
        [low.min(x), high.max(x)]
    });
    let mut parts = 1.0;
    // As many as a number can hold.
    for _ in 0..15 {
        if (high - low) * parts < 1e5 {
            parts *= 10.0;
        }
    }
    move |x| {
        let near = (x * parts).round() / parts;
        if near.is_finite() { near + 0.0 } else { x }
    }
}

/// A color as a screen shows it.
fn on_screen([r, g, b, _]: [f64; 4]) -> [f64; 4] {
    let [r, g, b] = Space::Srgb
        .from_acescg([r, g, b])
        .map(|x| x.clamp(0.0, 1.0));
    [r, g, b, 1.0]
}

/// How fast it goes along its path, when it has one that takes some time.
fn speed_line(project: &Project, id: PlacementId, into: Option<LayerId>) -> Option<Line<'_>> {
    let calc = &project.settings.calc;
    let points = way_of(project, id, into).points;
    let legs = legs_of(calc, &points);
    if legs.legs.is_empty() {
        return None;
    }
    let mut marks = Vec::new();
    for leg in &legs.legs {
        // It never goes faster than that at an end, or it would have to come back.
        let most = 3.0 * leg.speed();
        let ends = [(leg.from, "leave"), (leg.to, "arrive")];
        for (at, side) in ends {
            let (point, is) = (&points[at], &legs.points[at]);
            let (own, v, said) = match side {
                "leave" => (point.leaves(), is.speeds[1], &point.leave),
                _ => (point.t, is.speeds[0], &point.arrive),
            };
            let pace = Paced {
                point: point.id,
                side,
                said: said.write(),
                most,
            };
            marks.push(Mark {
                own: own.unwrap_or_default(),
                n: at,
                v: vec![v],
                shape: String::new(),
                r#in: None,
                out: None,
                pace: Some(pace),
                marker: marker_of(point.anchor.as_ref()),
            });
        }
    }
    let (track, among) = (Track::of(&points), points.len());
    Some(Line {
        id,
        field: None,
        kind: "speed",
        unit: "m/s".into(),
        each: 1,
        at: Box::new(move |own| [track.speed(&points, calc, own), 0.0, 0.0, 0.0]),
        marks,
        among,
    })
}

/// All values that have keys in this layer: where it is, how it is turned, and then the others as
/// they stand in the file.
fn fields(project: &Project, id: PlacementId, into: Option<LayerId>) -> Vec<String> {
    let Some((scene, _)) = project.placements.get(&id) else {
        return Vec::new();
    };
    let motion = project.motions.get(&(*scene, id));
    let Some(layer) = motion.and_then(|motion| layer_of(motion, into)) else {
        return Vec::new();
    };
    let places = PLACES.into_iter().filter(|_| layer.going().is_some());
    let angles = ANGLES.into_iter().filter(|_| layer.turning().is_some());
    let its = layer.channels.iter().filter(|one| one.is_about(id));
    let its = its.map(|one| one.field.as_str());
    let mut all: Vec<String> = Vec::new();
    for field in places.chain(angles).chain(its) {
        if !all.iter().any(|is| is == field) {
            all.push(field.into());
        }
    }
    all
}

fn value_line(
    project: &Project,
    id: PlacementId,
    field: String,
    into: Option<LayerId>,
) -> Option<Line<'_>> {
    let said = said(project, id, &field, Time::default(), into, true)?;
    let (keyed, Channel { keys, .. }) = (said.keyed, said.channel?);
    let line = ValueLine::of(&keys, keyed)?;
    let is_color = keyed == Keyed::Color;
    let (kind, each) = match keyed {
        Keyed::Number => ("number", 1),
        Keyed::Numbers(count) => ("numbers", count),
        Keyed::Color => ("color", 3),
        Keyed::Switch => ("switch", 1),
    };
    let entity = project
        .entities
        .get(&project.placements.get(&id)?.1.entity)?;
    let at = move |own: Time| match is_color {
        true => on_screen(line.at(own)),
        false => line.at(own),
    };
    let ends: Vec<_> = (0..keys.len())
        .map(|at| handles_as_now(&keys, keyed, at).filter(|_| !is_color))
        .collect();
    let grip = |handle: &Handle<Json>| -> Option<Grip> {
        Some((handle.t, numbers_of(keyed, &handle.v, true)?))
    };
    let marks = keys.iter().enumerate().map(|(n, key)| {
        // Where it jumps there is nothing between two keys that could bend.
        let bends = |n: usize| !["step", "jump"].contains(&keys[n].shape.as_str());
        let before = n.checked_sub(1).filter(|n| bends(*n));
        Mark {
            own: key.t,
            n,
            v: at(key.t)[..each].to_vec(),
            shape: key.shape.clone(),
            r#in: before.and_then(|n| grip(&ends[n].as_ref()?[1])),
            out: ends[n]
                .as_ref()
                .filter(|_| bends(n))
                .and_then(|is| grip(&is[0])),
            pace: None,
            marker: marker_of(key.anchor.as_ref()),
        }
    });
    let marks = marks.collect();
    Some(Line {
        id,
        unit: unit(entity, &field).into(),
        field: Some(field),
        kind,
        each,
        at: Box::new(at),
        among: keys.len(),
        marks,
    })
}

/// The answer to `timeline.curves`, see `ask.rs`.
pub fn answer_curves(project: &Project, args: &TimelineCurves) -> Result<Json, Refusal> {
    let (_, frames) = frames_of(project, args.film)?;
    let [from, to] = [args.from, args.to].map(Time::flicks);
    let most = &project.usual.work().timeline;
    if to <= from || to.checked_sub(from).is_none() {
        return Err(Refusal::range("\"to\" is later than \"from\""));
    }
    if args.columns < 1 || args.columns > COLUMNS {
        let why = format!("\"columns\" goes from 1 to {COLUMNS}");
        return Err(Refusal::range(why));
    }
    let scene_with = |id: PlacementId| {
        let is = project.placements.get(&id).map(|(scene, _)| *scene);
        is.ok_or_else(|| Refusal::unknown(format!("there is no placement {id}")))
    };
    let mut parts = Vec::new();
    let mut shows: Vec<(SceneId, Shows)> = Vec::new();
    match (args.scene, args.placement) {
        (Some(scene), Some(id)) if scene_with(id)? == scene => parts.push(Part {
            id,
            shot: None,
            from,
            to,
        }),
        (Some(scene), Some(id)) => {
            return Err(Refusal::bad(format!("{id} does not stand in {scene}")));
        }
        (Some(_), None) => {
            let why = "in a scene alone every camera has lines of its own";
            return Err(Refusal::bad(why).fix("say which \"placement\""));
        }
        (None, one) => {
            let its = one.map(scene_with).transpose()?;
            for is in &frames.shots {
                let Some((_, shot)) = project.shots.get(&is.shot) else {
                    continue;
                };
                let scene = scene_of(project, shot);
                let Some((id, scene)) = one.or(shot.camera).zip(scene) else {
                    continue;
                };
                if its.is_some_and(|its| its != scene) || scene_with(id).ok() != Some(scene) {
                    continue;
                }
                let start = frames.rate.start_of(is.first).flicks();
                let end = frames.rate.start_of(is.first + is.frames).flicks() - 1;
                if end < start || end < from || start > to {
                    continue;
                }
                if !shows.iter().any(|(is, _)| *is == scene) {
                    shows.push((scene, Shows::of(project, &frames, scene)));
                }
                parts.push(Part {
                    id,
                    shot: Some((shot, start)),
                    from: start.max(from),
                    to: end.min(to),
                });
            }
        }
    }
    let mut ids: Vec<PlacementId> = Vec::new();
    for part in &parts {
        if !ids.contains(&part.id) {
            ids.push(part.id);
        }
    }
    let speeds = ids
        .iter()
        .filter_map(|id| speed_line(project, *id, args.into));
    let mut lines: Vec<Line> = speeds.collect();
    for id in &ids {
        let all = fields(project, *id, args.into).into_iter();
        lines.extend(all.filter_map(|field| value_line(project, *id, field, args.into)));
    }
    let wanted = Wanted {
        project,
        from,
        to,
        columns: args.columns,
        parts,
        shows,
        most: usize::try_from(most.marks).unwrap_or(usize::MAX),
    };
    Ok(wanted.lanes(&lines))
}
