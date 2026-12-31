//! Whether all is seen as it was after something about the layers of one thing has changed.

use std::collections::BTreeSet;

use kino_document::{Clock, Keyed, Placement, PlacementId, Project, SceneId, SceneLength, Value};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::differs::{Differs, Where, end_of};
use crate::film::time_map::scene_time;
use crate::film::{FilmFrames, scene_of, time_in_shot};
use crate::kept::Kept;
use crate::layers::bake::{About, Sight, Which, limits};
use crate::layers::fit::{CLOSE, LOOK};
use crate::layers::stack::that_count;
use crate::way::follow::all_of;

/// More moments than this are too many, which is 69 minutes with 120 in every second.
const MOST: i64 = 500_000;
/// When a scene has no more than this it is always looked at in all of them.
const FEW: i64 = 5_000;

/// When somebody can look at a thing: at every frame that a film has of it, and 120 and 50 times
/// in every second from the first to the last of its keys, whether its clock shows them now or
/// not. Of what goes over as it is it can be only some moments around every key.
pub struct Times {
    of: (SceneId, PlacementId),
    /// Those of the scene, in turn.
    all: Vec<Time>,
    /// Those of its own time, in turn. Only frames of films can be closer to each other than two
    /// keys can be.
    pub own: Vec<i64>,
    /// Outside of these a point or an angle makes the scene longer.
    pub can: [i64; 2],
    /// The same with what a film shows after its end.
    shown: [i64; 2],
    /// Whether it looks at something, which can move at any time of the scene.
    looks: bool,
    /// Whether these are all moments, so that something new can go through them.
    pub are_all: bool,
}

/// So many in every second, from one moment to another.
fn every(many: i64, [from, to]: [i64; 2]) -> impl Iterator<Item = i64> {
    let step = FLICKS_PER_SECOND / many;
    let all = from.div_euclid(step)..=to.div_euclid(step);
    let all = all.map(move |n| n * step);
    all.filter(move |t| (from..=to).contains(t))
}

/// How many that are.
fn count([from, to]: [i64; 2]) -> i64 {
    to.saturating_sub(from) / LOOK
}

/// Every key, a little before and after it, and some moments up to the next one.
fn around(keys: &BTreeSet<i64>) -> impl Iterator<Item = i64> {
    let near = keys
        .iter()
        .flat_map(|t| [-LOOK, 0, LOOK].map(|by| t.saturating_add(by)));
    let pairs = keys.iter().zip(keys.iter().skip(1));
    near.chain(pairs.flat_map(|(a, b)| (1..8).map(move |n| a + b.saturating_sub(*a) / 8 * n)))
}

/// When the frames of the films are that show this part of a scene. `None` when they are too many.
fn frames_of(project: &Project, scene: SceneId, [from, to]: [i64; 2]) -> Option<BTreeSet<i64>> {
    let mut all = BTreeSet::new();
    for film in project.films.keys() {
        let Ok(film) = FilmFrames::of(project, *film) else {
            continue;
        };
        for is in film.shots.iter().filter(|is| is.frames > 0) {
            let shot = &project.shots[&is.shot].1;
            if scene_of(project, shot) != Some(scene) {
                continue;
            }
            let time = |k: i64| scene_time(shot, time_in_shot(film.rate, k, 0.0)).flicks();
            let mut some = 0..is.frames;
            if shot.time.is_empty() {
                // Its time only goes on.
                let before = |t: i64| {
                    let (mut a, mut b) = (0, is.frames);
                    while a < b {
                        let m = a + (b - a) / 2;
                        (a, b) = if time(m) < t { (m + 1, b) } else { (a, m) };
                    }
                    a
                };
                some = before(from)..before(to.saturating_add(1));
            }
            if some.end - some.start > MOST {
                return None;
            }
            all.extend(some.map(time).filter(|t| (from..=to).contains(t)));
            all.extend([0, is.frames - 1].map(time));
        }
    }
    (all.len() as i64 <= MOST).then_some(all)
}

impl Times {
    /// `keys` are moments of its own time at which something is written in its layers, and `looks`
    /// is whether it looks at something. `None` when `all` are too many.
    #[must_use]
    pub fn of(
        project: &Project,
        id: PlacementId,
        keys: &BTreeSet<i64>,
        looks: bool,
        all: bool,
    ) -> Option<Self> {
        let (scene, placement) = project.placements.get(&id)?;
        let (clock, end) = (&placement.clock, end_of(project, *scene).flicks().max(0));
        let written = [keys.first(), keys.last()].map(|t| t.copied().unwrap_or_default());
        let last = clock.own_between(Time::from_flicks(end)).flicks();
        let can = match project.scenes[scene].length {
            SceneLength::Fixed(_) => [i64::MIN, i64::MAX],
            _ if clock.stands_still() => [i64::MIN, i64::MAX],
            _ if clock.runs_back() => [last, i64::MAX],
            _ => [i64::MIN, last],
        };
        let are_all = all || count([0, end]).max(count(written)) <= FEW;
        let (mut all, mut seen, mut shown) = (BTreeSet::new(), BTreeSet::new(), can);
        if are_all {
            // When something moves it.
            let mut part = [i64::MIN, i64::MAX];
            if !looks {
                let after = [written[0], written[1].saturating_add(1)].map(Time::from_flicks);
                let [from, to] = clock.during(after);
                part = [from.saturating_sub(LOOK), to.saturating_add(LOOK)];
                if clock.stands_still() {
                    part = [0, 0];
                }
            }
            let there = [part[0].max(0), part[1].min(end)];
            if count(there).max(count(written)) > MOST {
                return None;
            }
            all = frames_of(project, *scene, part)?;
            let own = |t: &i64| clock.own(Time::from_flicks(*t)).flicks();
            seen = all.iter().map(own).collect();
            for t in &seen {
                shown = [shown[0].min(*t), shown[1].max(*t)];
            }
            // The frames of a film count more than when somebody else could look.
            for t in every(120, there).chain(every(50, there)) {
                if add(&mut seen, own(&t)) {
                    all.insert(t);
                }
            }
            // What its clock does not show now can be shown later.
            for t in keys.iter().copied().chain(every(120, written)) {
                add(&mut seen, t);
            }
        } else {
            // Without any it is the same everywhere, and looked at in the beginning.
            let begin = BTreeSet::from([0]);
            for t in around(if keys.is_empty() { &begin } else { keys }) {
                add(&mut seen, t);
            }
            let there = seen
                .iter()
                .filter_map(|t| clock.seen_at(Time::from_flicks(*t)));
            all.extend(there.map(Time::flicks));
        }
        Some(Self {
            of: (*scene, id),
            all: all.into_iter().map(Time::from_flicks).collect(),
            own: seen.into_iter().collect(),
            can,
            shown,
            looks,
            are_all,
        })
    }
}

/// Adds a moment, unless another one is too close for a key at both. Whether it is there now.
fn add(all: &mut BTreeSet<i64>, t: i64) -> bool {
    let mut near = all.range(t.saturating_sub(CLOSE - 1)..t.saturating_add(CLOSE));
    let is = near.all(|other| *other == t);
    if is {
        all.insert(t);
    }
    is
}

/// How far from something all is at most that goes along with it or follows it, in metres, as far as that is
/// seen at some moments: how it is, and when it is of its usual size. It is off by more the
/// further away it is.
#[must_use]
pub fn reach(project: &Project, id: PlacementId) -> [f64; 2] {
    let mut far = [0.0_f64; 2];
    let Some((scene, _)) = project.placements.get(&id) else {
        return far;
    };
    let (mut who, mut count) = (BTreeSet::from([id]), 0);
    while count < who.len() {
        count = who.len();
        let on = |is: &Placement| {
            is.parent
                .as_ref()
                .is_some_and(|on| who.contains(&on.placement))
        };
        let after = |id: PlacementId| {
            let layers = project.motions.get(&(*scene, id)).into_iter();
            let mut all = layers
                .flat_map(that_count)
                .filter_map(|is| is.position.as_ref());
            all.any(|is| {
                all_of(is)
                    .iter()
                    .any(|is| is.target.placement.is_some_and(|is| who.contains(&is)))
            })
        };
        let there = project.placements.iter().filter(|(_, (at, _))| at == scene);
        let more = there.filter(|(id, (_, is))| on(is) || after(**id));
        let more: Vec<_> = more.map(|(id, _)| *id).collect();
        who.extend(more);
    }
    who.remove(&id);
    if who.is_empty() {
        return far;
    }
    let mut usual = project.clone();
    if let Some(motion) = usual.motions.get_mut(&(*scene, id)) {
        let layers = motion.takes.iter_mut().flat_map(|take| &mut take.layers);
        layers.for_each(|layer| layer.on = false);
    }
    if let Some((_, is)) = usual.placements.get_mut(&id) {
        is.at.s = Value::Fixed([1.0; 3]);
    }
    let many = (20_000 / count as i64).clamp(2, 60);
    let step = end_of(project, *scene).flicks() / (many - 1);
    for (far, project) in far.iter_mut().zip([project, &usual]) {
        let kept = &mut Kept::default();
        for time in (0..many).map(|n| Time::from_flicks(step * n)) {
            let Ok(is) = kept.frame_at(project, id, time) else {
                continue;
            };
            for other in &who {
                let there = kept.frame_at(project, *other, time);
                *far = far.max(there.map_or(0.0, |there| length(subtract(there.p, is.p))));
            }
        }
    }
    far
}

/// How much something is off at most, and whether that is too much.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Off {
    /// In metres, also what goes along with it.
    pub far: f64,
    /// In degrees.
    pub turn: f64,
    /// Of a value, as a part of how much it changes.
    pub value: f64,
    /// How many times as much as it can be off that is.
    pub much: f64,
    /// What is off the most, when that is too much.
    pub say: String,
    /// Whether that is after the scene.
    pub after: bool,
    /// Why nobody can say at some moment where it was, so that nobody can compare it.
    pub unseen: Option<String>,
    /// What moved only after the scene and does not any more.
    pub gone: Vec<&'static str>,
}

/// How much is too much, in metres and degrees.
pub(crate) const FAR: f64 = 1e-4;
pub(crate) const TURN: f64 = 0.01;

impl Off {
    /// How much one of them differs from the other. `fields` are those whose values are looked at,
    /// and `reach` is what [`reach`] says.
    #[must_use]
    pub fn of(
        both: [&Project; 2],
        times: &Times,
        fields: &[(String, Keyed)],
        reach: [f64; 2],
    ) -> Option<Self> {
        let (scene, id) = times.of;
        let mut off = Self {
            much: 1.0,
            ..Self::default()
        };
        // How much its size is off.
        let (mut size, mut worst) = (0.0_f64, Time::default());
        let mut look = |off: &mut Self, much: f64, what: &str, how: String, t: Time| {
            if much > off.much {
                worst = t;
                let t = (t.flicks() as f64 / FLICKS_PER_SECOND as f64 * 1000.0).round() / 1000.0;
                (off.much, off.say) = (much, format!("{what} would be {how} at {t} s"));
            }
        };
        let sights = [Sight::of(both[0], id)?, Sight::of(both[1], id)?];
        for (field, keyed) in fields {
            let [was, is] = sights.each_ref().map(|sight| {
                let all = times.own.iter();
                let all =
                    all.map(|t| sight.says(Which::ALL, About::Field(field, *keyed), *t, None));
                all.collect::<Vec<_>>()
            });
            let (width, limit) = limits(*keyed, &mut was.iter().copied().flatten());
            for ((was, is), t) in was.iter().zip(is).zip(&times.own) {
                if *was == is {
                    continue;
                }
                let [was, is] = [*was, is].map(|v| v.unwrap_or([f64::INFINITY; 4]));
                for i in 0..4 {
                    let far = (was[i] - is[i]).abs();
                    if far == 0.0 {
                        continue;
                    }
                    if width > 0.0 && i < 3 {
                        off.value = off.value.max(far / width);
                    }
                    if field == "at.s" {
                        size = size.max(far);
                    }
                    let much = match keyed {
                        Keyed::Switch => f64::INFINITY,
                        _ => far / (2.0 * limit[i]),
                    };
                    let what = format!("\"{field}\"");
                    look(
                        &mut off,
                        much,
                        &what,
                        "another value".into(),
                        Time::from_flicks(*t),
                    );
                }
            }
        }

        // Its own time is that of the scene there, whatever its clock says.
        let plain = both.map(|project| {
            let mut project = project.clone();
            if let Some((_, is)) = project.placements.get_mut(&id) {
                is.clock = Clock::default();
            }
            project
        });
        let compare = |both: [&Project; 2], times: &[Time]| {
            let (mut all, mut kept) = (Differs::default(), [Kept::default(), Kept::default()]);
            kept.iter_mut().for_each(|kept| kept.no_speeds = true);
            all.compare(both, &mut kept, id, scene, times);
            let why = |t| kept[0].frame_at(both[0], id, t).err();
            (all, all.unseen.and_then(why))
        };
        let [from, to] = times.shown;
        let (shown, after): (Vec<Time>, Vec<Time>) = {
            let own = times.own.iter().map(|t| Time::from_flicks(*t));
            own.partition(|t| (from..=to).contains(&t.flicks()))
        };
        let (mut all, unseen) = compare(plain.each_ref(), &shown);
        let (late, not_late) = compare(plain.each_ref(), &after);
        off.unseen = unseen.or(not_late);
        if times.looks {
            // Where that is depends on the moment of the scene.
            let place = all;
            let unseen;
            (all, unseen) = compare(both, &times.all);
            off.unseen = off.unseen.or(unseen);
            if place.far > all.far {
                (all.far, all.at) = (place.far, place.at);
            }
        }
        let more = reach[0] * all.turn.to_radians() + reach[1] * size;
        (off.far, off.turn) = (all.far + more, all.turn);
        let when = |at: Option<Where>| at.map_or(Time::default(), |at| at.time);
        let much = if all.lost {
            f64::INFINITY
        } else {
            off.far / FAR
        };
        let (what, at) = if more > all.far {
            ("what goes along with it", all.turn_at)
        } else {
            ("its place", all.at)
        };
        let how = format!("{} mm off", (off.far * 1e5).round() / 100.0);
        look(&mut off, much, what, how, when(at));
        let how = format!("{}° off", (all.turn * 1000.0).round() / 1000.0);
        look(
            &mut off,
            all.turn / TURN,
            "its direction",
            how,
            when(all.turn_at),
        );
        if late.far > FAR {
            off.gone.push("position");
        }
        if late.turn > TURN {
            off.gone.push("facing");
        }
        let [from, to] = times.can;
        off.after = !(from..=to).contains(&worst.flicks());
        Some(off)
    }
}
