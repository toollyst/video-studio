//! When something is where on its path, and how fast it goes. The way itself stays as it is.

use kino_document::{Clock, LayerId, Pace, PlacementId, Point, PointId, range};
use kino_evaluate::{FilmFrames, Leg, handles_of, legs_of, passes_at, scene_time, time_in_shot};
use kino_math::{FLICKS_PER_SECOND, Time};

use super::early::keeps_looking;
use super::motion::{BRIEF, When, widen};
use super::points::{Line, soon};
use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Says when something comes to a point of its path. What comes later moves along just as
    /// much. A point that only bent the path has a moment from now on.
    Command "motion.setPointTime" => set_point_time, Edit, Quick,
        ["지점의 시각", "Say when it is at a point"] when ["placement", "moves"],
    SetPointTime {
        /// What moves along the path.
        placement: PlacementId,
        /// The point.
        point: PointId,
        /// The moment of the scene.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Instead of both the moment of its own time, as `motion.legs` has it.
        own: Option<Time>,
        /// Whether all other points keep their moments.
        keep_rest as "keepRest": Option<bool>,
        /// Whether it comes there as near to that moment as it can when another point is in the
        /// way, instead of not at all.
        nearest: Option<bool>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Takes the moment of a point away. It only bends the path from now on, and nothing else
    /// has another moment.
    Command "motion.clearPointTime" => clear_point_time, Edit, Quick,
        ["지점의 시각 빼기", "Take the time of a point away"] when ["placement", "moves"],
    ClearPointTime {
        /// What moves along the path.
        placement: PlacementId,
        /// The point: neither the first nor the last one with a moment.
        point: PointId,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says how fast something goes from a point to the next one with a moment. So it comes there
    /// at another moment, and what comes later moves along.
    Command "motion.setSpeed" => set_speed, Edit, Quick,
        ["구간의 빠르기", "Say how fast it goes from a point"] when ["placement", "moves"],
    SetSpeed {
        /// What moves along the path.
        placement: PlacementId,
        /// The point where that begins.
        from: PointId,
        /// How fast it is on average, in meters per second.
        speed: f64 => ["13.9"],
        /// Whether all points but the next one keep their moments.
        keep_rest as "keepRest": Option<bool>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Makes something equally fast on its whole path. It begins, ends and stays when it did.
    Command "motion.evenSpeed" => even_speed, Edit, Quick,
        ["고른 빠르기", "Make it equally fast everywhere"] when ["placement", "moves"],
    EvenSpeed {
        /// What moves along the path.
        placement: PlacementId,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says how fast something comes to a point.
    Command "motion.setArrive" => set_arrive, Edit, Quick,
        ["도착하는 빠르기", "Say how fast it comes to a point"] when ["placement", "moves"],
    SetArrive {
        /// What moves along the path.
        placement: PlacementId,
        /// The point.
        point: PointId,
        /// As it fits, as fast as on the way there, gently until it stands, or so many meters per
        /// second.
        to: Pace => ["\"slow\""],
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says how fast something leaves a point.
    Command "motion.setLeave" => set_leave, Edit, Quick,
        ["떠나는 빠르기", "Say how fast it leaves a point"] when ["placement", "moves"],
    SetLeave {
        /// What moves along the path.
        placement: PlacementId,
        /// The point.
        point: PointId,
        /// As it fits, as fast as on the way from there, gently from where it stands, or so many
        /// meters per second.
        to: Pace => ["\"slow\""],
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says how long something stands still at a point. It comes there when it did, and what
    /// comes later moves along.
    Command "motion.setStay" => set_stay, Edit, Quick,
        ["머무는 시간", "Say how long it stays at a point"] when ["placement", "moves"],
    SetStay {
        /// What moves along the path.
        placement: PlacementId,
        /// The point.
        point: PointId,
        /// How long.
        stay: Option<Time> => ["705600000"],
        /// Instead of `stay` the moment of the scene at which it leaves.
        t: Option<Time>,
        /// The same as a moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Whether all other points keep their moments.
        keep_rest as "keepRest": Option<bool>,
        /// Whether it stays as nearly so long as it can when another point is in the way, instead
        /// of as before.
        nearest: Option<bool>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

/// A millisecond. Two moments on a path are at least so far apart.
pub const MOMENT: i64 = BRIEF + 1;

/// Which points come after this one and have a moment.
fn later(points: &[Point], index: usize) -> impl Iterator<Item = usize> {
    (index + 1..points.len()).filter(|at| points[*at].t.is_some())
}

/// The last moment before this point.
fn left(points: &[Point], index: usize) -> Option<Time> {
    points[..index].iter().rev().find_map(Point::leaves)
}

/// Writes the points. Which ones have a moment decides where a path is divided. So those whose
/// handles would come out differently now get the ones they had, to the last digit.
fn done(work: &mut Work, mut line: Line, handles: &[[[f64; 3]; 2]]) -> Done {
    let now = handles_of(&line.points);
    let points = line.points.iter_mut().zip(handles.iter().zip(&now));
    for (point, (was, _)) in points.filter(|(_, (was, now))| was != now) {
        point.shape = "free".into();
        [point.r#in, point.out] = was.map(Some);
    }
    let (at, spot) = (line.at, line.spot);
    line.done(work, None)?;
    widen(work, at, spot)
}

fn seconds(t: i64, up: bool) -> String {
    let most = if up { MOMENT - 1 } else { 0 };
    let all = t.saturating_add(most).div_euclid(MOMENT);
    let sign = if all < 0 { "-" } else { "" };
    let all = all.unsigned_abs();
    format!("{sign}{}.{:03} s", all / 1000, all % 1000)
}

/// Says from when to when something can be.
fn between(what: &str, [low, high]: [Option<i64>; 2], fix: &str) -> Refusal {
    let say = |up: fn(i64) -> String, down: fn(i64) -> String| match (low.map(up), high.map(down)) {
        (Some(low), Some(high)) => format!("from {low} to {high}"),
        (Some(low), None) => format!("{low} or later"),
        (None, Some(high)) => format!("{high} or earlier"),
        (None, None) => "at any other moment".into(),
    };
    let exact = say(|t| t.to_string(), |t| t.to_string());
    let said = say(|t| seconds(t, true), |t| seconds(t, false));
    Refusal::range(format!("{what} {said}")).fix(format!("{fix}, {exact} in flicks"))
}

/// The moments of the film at which the shot on screen first and last shows the scene there.
fn in_film(work: &Work, [low, high]: [Option<i64>; 2]) -> Option<String> {
    let (film, shot) = work.project.shots.get(&work.seen?)?;
    let frames = FilmFrames::of(work.project, *film).ok()?;
    let its = frames
        .shots
        .iter()
        .find(|one| Some(one.shot) == work.seen)?;
    // Nobody waits for more than the first hours of a shot.
    let row = 0..its.frames.min(1 << 18);
    let fits = |k: &i64| {
        let t = scene_time(shot, time_in_shot(frames.rate, *k, 0.0)).flicks();
        low.is_none_or(|low| t >= low) && high.is_none_or(|high| t <= high)
    };
    let all = [row.clone().find(&fits)?, row.clone().rfind(&fits)?];
    let all = all.map(|k| frames.rate.start_of(its.first + k).flicks());
    let [from, to] = all.map(|t| format!("{} ({t})", seconds(t, false)));
    Some(format!(
        "In this shot, that is from {from} to {to} of the film"
    ))
}

pub fn endless<T>(_: T) -> Refusal {
    Refusal::range("a point of its path would be endlessly late or early")
}

/// From when to when something can come to a point: after the one before it, and when the others
/// keep their moments also before the next one.
fn room(points: &[Point], index: usize, keep: bool) -> [Option<i64>; 2] {
    let next = later(points, index).next().and_then(|at| points[at].t);
    let stay = points[index].stay.flicks().max(0);
    let low = left(points, index).map(|t| soon(t).flicks());
    let high = next.filter(|_| keep);
    let high = high.map(|t| t.flicks().saturating_sub(MOMENT).saturating_sub(stay));
    [low, high]
}

/// Makes it come to a point at another moment. What comes later moves by `rest`, or if there is
/// none, stays. `clock` is there when somebody asked with a moment of the scene, or if `film` of
/// the film, and wants to hear one.
fn go(
    work: &Work,
    points: &mut [Point],
    index: usize,
    to: i128,
    rest: Option<i128>,
    (clock, film): (Option<&Clock>, bool),
) -> Done {
    let stay = points[index].stay.flicks().max(0);
    let [low, high] = room(points, index, rest.is_none());
    if low.is_some_and(|low| to < low.into()) || high.is_some_and(|high| to > high.into()) {
        let [low, high] = clock.map_or([low, high], |clock| in_scene(clock, [low, high]));
        let mut why = between("it can be there", [low, high], "say a moment");
        why.say.extend(
            in_film(work, [low, high])
                .filter(|_| film)
                .map(|say| format!(". {say}")),
        );
        return Err(why);
    }
    let moment = |t: i128| {
        i64::try_from(t)
            .ok()
            .filter(|t| t.checked_add(stay).is_some())
    };
    points[index].t = Some(Time::from_flicks(moment(to).ok_or_else(|| endless(()))?));
    let Some(rest) = rest else { return Ok(()) };
    push(&mut points[index + 1..], rest)
}

/// From when to when in the scene its own time is from the first to the second of these.
fn in_scene(clock: &Clock, [low, high]: [Option<i64>; 2]) -> [Option<i64>; 2] {
    let clock = Clock {
        step: Vec::new(),
        ..clock.clone()
    };
    let high = high.map_or(i64::MAX, |high| high.saturating_add(1));
    let own = [low.unwrap_or(i64::MIN), high].map(Time::from_flicks);
    let [from, until] = clock.during(own);
    [
        Some(from).filter(|from| *from > i64::MIN),
        Some(until)
            .filter(|until| *until < i64::MAX)
            .map(|until| until - 1),
    ]
}

/// Makes everything come so much later.
fn push(points: &mut [Point], by: i128) -> Done {
    for t in points.iter_mut().filter_map(|point| point.t.as_mut()) {
        let later = i64::try_from(i128::from(t.flicks()) + by);
        *t = Time::from_flicks(later.map_err(endless)?);
    }
    Ok(())
}

fn set_point_time(work: &mut Work, args: SetPointTime) -> Done {
    keeps_looking(work, args.placement, |work| comes_at(work, args))
}

fn comes_at(work: &mut Work, args: SetPointTime) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let (index, handles) = (line.find(args.point)?, handles_of(&line.points));
    let when = When::said(work, args.placement, [args.t, args.film_t, args.own])?;
    when.placed()?;
    let clock = &work.placement(args.placement)?.1.clock;
    let clock = args.own.is_none().then_some(clock);
    // Between two frames it does not move, but comes to a point all the same.
    let to = when.in_between().t;
    let keep = args.keep_rest == Some(true);
    let mut to = i128::from(to.flicks());
    if args.nearest == Some(true) {
        let [low, high] = room(&line.points, index, keep).map(|is| is.map(i128::from));
        let (low, high) = (low.unwrap_or(i128::MIN), high.unwrap_or(i128::MAX));
        if low > high {
            return Ok(());
        }
        to = to.clamp(low, high);
    }
    let calc = &work.project.settings.calc;
    let point = &line.points[index];
    let rest = if let Some(t) = point.t {
        to - i128::from(t.flicks())
    } else {
        // What comes next is not later than before, or as early as it can be.
        let passed = passes_at(calc, &line.points, index);
        let by = passed.map_or(0, |t| to - i128::from(t.flicks()));
        let next = later(&line.points, index).next();
        let next = next.and_then(|at| line.points[at].t);
        let least = to + i128::from(point.stay.flicks().max(0)) + i128::from(MOMENT);
        next.map_or(by, |t| by.max(least - i128::from(t.flicks())))
    };
    let rest = (!keep).then_some(rest);
    go(
        work,
        &mut line.points,
        index,
        to,
        rest,
        (clock, args.film_t.is_some()),
    )?;
    done(work, line, &handles)
}

fn clear_point_time(work: &mut Work, args: ClearPointTime) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let (index, handles) = (line.find(args.point)?, handles_of(&line.points));
    if line.points[index].t.is_none() {
        return Ok(());
    }
    if left(&line.points, index).is_none() {
        let why = "a path begins at a moment, so its first point keeps its own";
        return Err(Refusal::bad(why).fix("delete the point, or give it another moment"));
    }
    if later(&line.points, index).next().is_none() {
        let why = "nothing would ever come to the last point without a moment";
        let fix = "delete the point, or give one behind it a moment first";
        return Err(Refusal::bad(why).fix(fix));
    }
    let usual = Point::default();
    let point = &mut line.points[index];
    (point.t, point.stay, point.anchor) = (None, usual.stay, None);
    (point.arrive, point.leave) = (usual.arrive, usual.leave);
    done(work, line, &handles)
}

fn set_speed(work: &mut Work, args: SetSpeed) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let (index, handles) = (line.find(args.from)?, handles_of(&line.points));
    if !(args.speed > 0.0 && args.speed.is_finite()) {
        return Err(Refusal::bad("\"speed\" is more than 0")
            .fix("motion.setStay says how long it stands still"));
    }
    let legs = legs_of(&work.project.settings.calc, &line.points).legs;
    let leg = legs.iter().find(|leg| leg.from == index).ok_or_else(|| {
        let why = "\"from\" is a point with a moment, and there is another one after it";
        Refusal::bad(why).fix("motion.setPointTime gives a point a moment")
    })?;
    if leg.meters <= 0.0 {
        let why = "it stands still from this point to the next, which is no way to be fast on";
        return Err(Refusal::bad(why).fix("motion.setPointTime says how long that takes"));
    }
    // Whatever takes longer than all there is comes too late anyway.
    let takes = leg.meters / args.speed * FLICKS_PER_SECOND as f64;
    let takes = takes.round().min(1e30) as i128;
    if takes < MOMENT.into() {
        let why = "it would be at the next point in less than a millisecond";
        // Rounded down, or that would be too fast as well.
        let most = (leg.meters * 1e6).floor() / 1e3;
        return Err(Refusal::range(why).fix(format!("write at most {most} meters per second")));
    }
    let left = line.points[index].leaves().unwrap_or_default();
    let to = i128::from(left.flicks()) + takes;
    let was = line.points[leg.to].t.unwrap_or_default();
    let rest = (args.keep_rest != Some(true)).then_some(to - i128::from(was.flicks()));
    go(work, &mut line.points, leg.to, to, rest, (None, false))?;
    done(work, line, &handles)
}

fn even_speed(work: &mut Work, args: EvenSpeed) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let handles = handles_of(&line.points);
    let legs = legs_of(&work.project.settings.calc, &line.points).legs;
    let wide = |t: Option<Time>| i128::from(t.unwrap_or_default().flicks());
    let long = legs.iter().map(|leg| {
        let [from, to] = [leg.from, leg.to].map(|at| &line.points[at]);
        wide(to.t) - wide(from.leaves())
    });
    let mut long: Vec<i128> = long.collect();
    let goes: Vec<usize> = (0..legs.len())
        .filter(|at| legs[*at].meters > 0.0)
        .collect();
    let all: i128 = goes.iter().map(|at| long[*at]).sum();
    let shares = shares(all, &goes.iter().map(|at| &legs[*at]).collect::<Vec<_>>());
    let shares = shares.ok_or_else(|| {
        Refusal::range("there is less than a millisecond for each part of the path")
            .fix("give the last point a later moment first")
    })?;
    for (at, share) in goes.into_iter().zip(shares) {
        long[at] = share;
    }
    for (leg, long) in legs.iter().zip(long) {
        let to = wide(line.points[leg.from].leaves()) + long;
        line.points[leg.to].t = Some(Time::from_flicks(i64::try_from(to).map_err(endless)?));
    }
    for point in line.points.iter_mut().filter(|point| point.t.is_some()) {
        [point.arrive, point.leave] = [(); 2].map(|()| Pace::Word("even".into()));
    }
    done(work, line, &handles)
}

/// Shares out a time by how far each goes, with at least a millisecond for each. `None` when
/// there is less than that.
fn shares(all: i128, legs: &[&Leg]) -> Option<Vec<i128>> {
    let moment = i128::from(MOMENT);
    let mut brief = vec![false; legs.len()];
    loop {
        let short = brief.iter().filter(|brief| **brief).count() as i128;
        let rest = all - short * moment;
        if rest < (legs.len() as i128 - short) * moment {
            return None;
        }
        let far = legs.iter().zip(&brief).filter(|(_, brief)| !**brief);
        let far: f64 = far.map(|(leg, _)| leg.meters).sum();
        let share = |meters: f64| rest as f64 * (meters / far);
        // One more, because rounding can take that away.
        let less = |at: &usize| !brief[*at] && share(legs[*at].meters) < (moment + 1) as f64;
        let less: Vec<usize> = (0..legs.len()).filter(less).collect();
        if !less.is_empty() {
            less.into_iter().for_each(|at| brief[at] = true);
            continue;
        }
        // Rounded as it adds up, so that it ends when it did.
        let (mut meters, mut spent, mut shares) = (0.0, 0, Vec::new());
        for (leg, brief) in legs.iter().zip(&brief) {
            let one = if *brief {
                moment
            } else {
                meters += leg.meters;
                let until = share(meters).round() as i128;
                until - std::mem::replace(&mut spent, until)
            };
            shares.push(one);
        }
        let over = all - shares.iter().sum::<i128>();
        if let Some(last) = brief
            .iter()
            .rposition(|brief| !brief)
            .or(legs.len().checked_sub(1))
        {
            shares[last] += over;
        }
        return Some(shares);
    }
}

/// A point with a moment, for what only such a one can have.
fn timed(
    work: &Work,
    placement: PlacementId,
    point: PointId,
    into: Option<LayerId>,
) -> Done<(Line, usize)> {
    let line = Line::of(work, placement, into)?;
    let index = line.find(point)?;
    let why = || {
        Refusal::bad("this point only bends the path, so nothing comes, stays or leaves there")
            .fix("motion.setPointTime gives it a moment first")
    };
    line.points[index].t.ok_or_else(why)?;
    Ok((line, index))
}

/// Less than nothing is nothing, and nobody goes endlessly fast.
fn known(to: Pace) -> Done<Pace> {
    match to {
        Pace::Speed(speed) if !speed.is_finite() => {
            Err(Refusal::bad("\"to\" is so many meters per second"))
        }
        Pace::Speed(speed) if speed < 0.0 => {
            let why = "\"to\" is 0 meters per second or more";
            Err(Refusal::range(why).fix("0 is as good as \"slow\", and it goes along its path"))
        }
        Pace::Word(word) if !["auto", "even", "slow"].contains(&&*word) => {
            Err(Refusal::bad(format!("nothing goes \"{word}\""))
                .fix("the words are auto, even and slow, and a number is meters per second"))
        }
        to => Ok(to),
    }
}

fn set_arrive(work: &mut Work, args: SetArrive) -> Done {
    let (mut line, index) = timed(work, args.placement, args.point, args.into)?;
    line.points[index].arrive = known(args.to)?;
    line.done(work, Some(index))
}

fn set_leave(work: &mut Work, args: SetLeave) -> Done {
    let (mut line, index) = timed(work, args.placement, args.point, args.into)?;
    line.points[index].leave = known(args.to)?;
    line.done(work, Some(index))
}

fn set_stay(work: &mut Work, args: SetStay) -> Done {
    let (mut line, index) = timed(work, args.placement, args.point, args.into)?;
    let (handles, keep) = (handles_of(&line.points), args.keep_rest == Some(true));
    let point = &line.points[index];
    let (t, was) = (point.t.unwrap_or_default(), point.stay.flicks().max(0));
    let next = later(&line.points, index).next();
    let next = next.and_then(|at| line.points[at].t).filter(|_| keep);
    let most = next.map(|next| next.flicks().saturating_sub(MOMENT));
    let mut stay = match args {
        SetStay {
            stay: Some(stay),
            t: None,
            film_t: None,
            ..
        } => stay.flicks(),
        SetStay { stay: Some(_), .. } => {
            let why = "either \"stay\" says how long, or \"t\" or \"T\" says until when";
            return Err(Refusal::bad(why));
        }
        SetStay {
            t: None,
            film_t: None,
            ..
        } => return Err(missing("stay")),
        SetStay {
            t: until, film_t, ..
        } => {
            let when = When::own(work, args.placement, until, film_t)?;
            when.placed()?;
            let until = when.in_between().t.flicks();
            until.saturating_sub(t.flicks())
        }
    };
    if args.nearest == Some(true) {
        let most = most.map_or(i64::MAX, |most| most.saturating_sub(t.flicks()));
        stay = stay.min(most).max(0);
    }
    let point = &mut line.points[index];
    point.stay = Time::from_flicks(stay);
    within(range::stay(point))?;
    let left = t.flicks().saturating_add(stay);
    if !keep {
        push(
            &mut line.points[index + 1..],
            i128::from(stay) - i128::from(was),
        )?;
    } else if let Some(most) = most.filter(|most| left > *most) {
        let most = Some(most.saturating_sub(t.flicks()));
        return Err(between("it can stay", [Some(0), most], "say how long"));
    }
    done(work, line, &handles)
}
