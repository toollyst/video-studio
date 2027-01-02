//! Time that is put into a scene, or taken out of it. All that moves in it comes later then, or
//! earlier, and so do the shots that show it.

use kino_document::{
    Axes, Channel, Clock, During, Early, Field, FilmId, Hold, Json, Key, Keys, Layer, Path, Place,
    Placement, PlacementId, PointId, Project, Row, Scene, SceneId, SceneLength, SeedId, ShotId,
    Step, Stepped, Take, TurnAxes, Value,
};
use kino_evaluate::{
    BRIEF, FilmFrames, Gap, InGap, Kept, Looks, looks_from, scene_of, seen_at, seen_by,
};
use kino_math::{FrameRate, Time, atan2, cross, dot, length};

use super::audio::apart;
use super::cut::add;
use super::motion::When;
use crate::about::define;
use crate::args::missing;
use crate::envelope::Refusal;
use crate::others::TimeEffect;
use crate::questions::object;
use crate::work::{Done, Work, there};

define! {
    /// Lets a scene take longer from a moment on. Up to there nothing changes, and all that comes
    /// after that comes later: points, keys, markers, sounds and shots. What was on its way takes
    /// longer to where it goes next. The shot that shows this moment gets longer. What belongs to
    /// the film itself stays, and so do other scenes. A marker or a sound that goes along with
    /// another marker stays as far from that as it is.
    Command "scene.insertTime" => insert, Edit, Quick,
        ["씬에 시간 넣기", "Add time to a scene"],
    Insert {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene after which there is more time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// How much longer it takes.
        d: Time => ["1411200000"],
        /// The ids of new points come from this.
        seed: SeedId = new,
    }

    /// Takes a part out of a scene. Up to where that begins everything is where it was, and what
    /// comes after it comes earlier. Points and keys in it go away. Shots get shorter by what they
    /// show of it. Only what looks where it goes can turn otherwise before that already and after
    /// it, because it looks along its new way: then the answer says how much. A marker or a sound that goes
    /// along with another marker stays as far from that as it is.
    Command "scene.removeTime" => remove, Edit, Quick,
        ["씬에서 시간 빼기", "Take time out of a scene"],
    Remove {
        /// The scene.
        scene: SceneId,
        /// The moment of the scene at which it begins.
        from: Option<Time> => ["705600000"],
        /// The first moment of the scene that stays.
        to: Option<Time> => ["1411200000"],
        /// Instead of both a part of a film that shows nothing but this scene: when its first
        /// frame begins, and when its last one ends.
        part: Option<[Time; 2]> => ["[705600000,1411200000]"],
        /// The film of which that is a part. Without it the first one.
        film: Option<FilmId>,
        /// Whether shots that show nothing else go away too. Without it nothing happens when there
        /// are some.
        shots: Option<String> where ["delete"],
        /// The ids of new points come from this.
        seed: SeedId = new,
    }
}

/// What a command is about, before anything is done.
pub struct About {
    /// Which part comes or goes away.
    pub gap: Gap,
    /// The shots that get different by that, in the order of their films.
    pub shots: Vec<(FilmId, ShotId, InGap)>,
}

fn rate_of(project: &Project, film: FilmId) -> Option<FrameRate> {
    let [frames, seconds] = project.films.get(&film)?.fps;
    FrameRate::new(frames, seconds)
}

impl About {
    /// Looks at every shot of the scene.
    pub fn of(project: &Project, scene: SceneId, gap: Gap) -> Self {
        let all = project.shots.iter().filter_map(|(id, (film, shot))| {
            let rate = rate_of(project, *film);
            let rate = rate.filter(|_| scene_of(project, shot) == Some(scene))?;
            Some(((film, &shot.order), (*film, *id, gap.shot(shot, rate)?)))
        });
        let mut all: Vec<_> = all.collect();
        kino_math::sort_by(&mut all, |(a, _), (b, _)| a.cmp(b));
        let shots = all.into_iter().map(|(_, one)| one).collect();
        Self { gap, shots }
    }
}

/// So much more time from `t` on.
///
/// # Errors
/// When it is no time at all, or too much.
pub fn more(project: &Project, scene: SceneId, t: Time, long: Time) -> Done<Gap> {
    there(project.scenes.get(&scene), "scene", scene)?;
    if long.flicks() <= BRIEF {
        let why = "\"d\" is at least a millisecond";
        return Err(Refusal::range(why).fix("scene.removeTime takes time out"));
    }
    // Nothing in it comes so late that a moment after that could not be written down.
    if long.flicks() > i64::MAX / 4 || t.flicks().saturating_abs() > i64::MAX / 4 {
        return Err(Refusal::range("that is too long for any film").fix("use a smaller number"));
    }
    Ok(Gap::In { t, long })
}

/// From the one moment to the other of a scene, or as long as a part of a film shows it.
///
/// # Errors
/// When nobody says that, there is nothing between, or the part shows something else too.
pub fn less(
    project: &Project,
    scene: SceneId,
    [from, to]: [Option<Time>; 2],
    part: Option<([Time; 2], Option<FilmId>)>,
) -> Done<Gap> {
    there(project.scenes.get(&scene), "scene", scene)?;
    let [from, to] = match (from, to, part) {
        (Some(from), Some(to), None) => [from, to],
        (None, None, Some((part, film))) => in_film(project, scene, part, film)?,
        (None, None, None) | (None, Some(_), None) => return Err(missing("from")),
        (Some(_), None, None) => return Err(missing("to")),
        _ => {
            let why = "either \"from\" and \"to\" say what goes away, or \"part\", not both";
            return Err(Refusal::bad(why));
        }
    };
    if to.flicks().saturating_sub(from.flicks()) <= BRIEF {
        let why = "what is taken out begins at least a millisecond before it ends";
        return Err(Refusal::range(why));
    }
    Ok(Gap::out(from, to))
}

/// The moments of the scene that a part of a film shows.
fn in_film(
    project: &Project,
    scene: SceneId,
    [begins, ends]: [Time; 2],
    film: Option<FilmId>,
) -> Done<[Time; 2]> {
    let film = film.or_else(|| kino_evaluate::first_film(project));
    let film = film.ok_or_else(|| Refusal::unknown("there is no film"))?;
    let frames = FilmFrames::of(project, film).map_err(Refusal::bad)?;
    let rate = frames.rate;
    let [first, end] = [begins, ends].map(|t| rate.nearest_frame(t));
    if first >= end {
        return Err(Refusal::range("there is no frame in this part of the film"));
    }
    let all = frames.shots.iter();
    let all = all.filter(|is| is.frames > 0 && is.first < end && is.first + is.frames > first);
    let mut goes_on = None;
    for is in all {
        let shot = project.shots.get(&is.shot).map(|(_, shot)| shot);
        if shot.and_then(|shot| scene_of(project, shot)) != Some(scene) {
            let why = "this part of the film shows something else too";
            let fix = "choose a part that shows nothing but this scene";
            return Err(Refusal::bad(why).fix(fix));
        }
        let at = |frame: i64| seen_by(project, &frames, is.shot, rate.start_of(frame));
        let (begins, ends) = (at(is.first), at(is.first + is.frames));
        let same =
            |a: Time, b: Time| apart(a, b).flicks().saturating_abs() <= rate.share(1.0).flicks();
        if begins.zip(goes_on).is_some_and(|(a, b)| !same(a, b)) {
            let why = "the shots in this part of the film do not go on with each other";
            let fix = "choose a part in which they do, or say \"from\" and \"to\" of the scene";
            return Err(Refusal::bad(why).fix(fix));
        }
        goes_on = ends;
    }
    let seen = |frame: i64| seen_at(project, &frames, rate.start_of(frame));
    let nobody = || Refusal::range("the film is not as long as that");
    let (_, _, from) = seen(first).ok_or_else(nobody)?;
    let (shot, ..) = seen(end - 1).ok_or_else(nobody)?;
    let to = seen_by(project, &frames, shot, rate.start_of(end)).ok_or_else(nobody)?;
    Ok([from.min(to), from.max(to)])
}

/// What a command would do to the films, before anybody runs it.
///
/// # Errors
/// When the command could not do it either.
pub fn time_effect(project: &Project, args: TimeEffect) -> Done<Json> {
    let gap = match args.d {
        Some(d) => more(project, args.scene, args.t.ok_or_else(|| missing("t"))?, d)?,
        None => {
            let part = args.part.map(|part| (part, args.film));
            less(project, args.scene, [args.from, args.to], part)?
        }
    };
    let about = About::of(project, args.scene, gap);
    let (mut frames, mut gone) = (0, Vec::new());
    for (film, id, is) in &about.shots {
        let shot = project.shots.get(id).map(|(_, shot)| shot);
        let old = shot.map_or(Time::default(), |shot| shot.length);
        // One that is not in its film gets other times too, but the film does not.
        let is_seen = shot.is_some_and(|shot| !shot.off);
        if let Some(rate) = rate_of(project, *film).filter(|_| is_seen) {
            let new = if is.gone { Time::default() } else { is.length };
            frames += rate.nearest_frame(new) - rate.nearest_frame(old);
        }
        if is.gone {
            gone.push(*id);
        }
    }
    let shots = about.shots.len() as i64;
    Ok(object([
        ("shots", shots.write()),
        ("frames", frames.write()),
        ("gone", gone.write()),
    ]))
}

fn insert(work: &mut Work, args: Insert) -> Done {
    let t = When::of(work, args.t, args.film_t)?.t;
    let gap = more(work.project, args.scene, t, args.d)?;
    let about = About::of(work.project, args.scene, gap);
    apply(work, args.scene, about, args.seed)
}

fn remove(work: &mut Work, args: Remove) -> Done {
    let scene = args.scene;
    let part = args.part.map(|part| (part, args.film));
    let gap = less(work.project, scene, [args.from, args.to], part)?;
    let mut about = About::of(work.project, scene, gap);
    let gone: Vec<_> = about.shots.iter().filter(|(.., is)| is.gone).collect();
    if args.shots.is_none() && !gone.is_empty() {
        let number = |(_, id, _): &&(FilmId, ShotId, InGap)| {
            let shot = work.project.shots.get(id);
            shot.map_or_else(String::new, |(_, shot)| shot.number.clone())
        };
        let numbers: Vec<_> = gone.iter().map(number).collect();
        let why = match &numbers[..] {
            [one] => format!("shot {one} shows nothing else, so nothing would be left of it"),
            all => format!(
                "shots {} show nothing else, so nothing would be left of them",
                all.join(", ")
            ),
        };
        return Err(Refusal::bad(why).fix("say \"shots\":\"delete\" when they can go away too"));
    }
    let gone: Vec<_> = gone.into_iter().map(|(_, id, _)| *id).collect();
    about.shots.retain(|(.., is)| !is.gone);
    for shot in gone {
        super::shot::take_away(work, shot)?;
    }
    apply(work, scene, about, args.seed)
}

/// Whoever adds something that has a moment in a scene adds it here.
fn apply(work: &mut Work, scene: SceneId, about: About, seed: SeedId) -> Done {
    let gap = about.gap;
    let mut count = 0;
    let mut new = || {
        count += 1;
        PointId::parse(&seed.nth(count, "pt")).unwrap_or_default()
    };
    let here = work.project.placements.iter();
    let here = here.filter(|(_, (at, _))| *at == scene);
    let here: Vec<PlacementId> = here.map(|(id, _)| *id).collect();
    for id in &here {
        let (_, placement) = work.placement(*id)?;
        let placement = placement.clone();
        let (clock, own) = clock_in(&placement.clock, gap);
        put_clock(work, scene, &placement, &clock)?;
        if own.is_none() && matches!(gap, Gap::Out { .. }) && placement.clock.runs_back() {
            let why = "its own time runs back, so nothing of that was taken out";
            work.left(*id, "clock", why);
        }
        let motion = work.project.motions.get(&(scene, *id));
        let (Some(motion), Some(own)) = (motion, own) else {
            continue;
        };
        let (was, mut takes) = (&motion.takes, motion.takes.clone());
        let along = look_along(was);
        let mut walk = Walk::new(work.project, own, along, &mut new);
        for take in &mut takes {
            take.layers.iter_mut().for_each(|layer| walk.layer(layer));
            take.range = take.range.map(|t| own.at(t));
        }
        let (changed, jumps) = (*was != takes, walk.jumps);
        if changed {
            let sides = Sides::of(gap, &placement.clock, was).filter(|_| along);
            let was = sides.as_ref().map(|sides| {
                let all = [&sides.before, &sides.after];
                all.map(|times| turned(work.project, *id, times))
            });
            work.set(Place::Motion(scene, *id), &[Step::Field("takes")], &takes)?;
            if let Some((was, sides)) = was.zip(sides) {
                tell_turn(work, *id, &was, &sides);
            }
        }
        if jumps {
            tell_jump(work, *id);
        }
    }
    let mut is: Scene = work.scene(scene)?.clone();
    for (name, value) in is.each_keys(|keys| changed_keys(gap, keys).0) {
        work.set(Place::Scene(scene), &[Step::Field(name)], &value)?;
    }
    if let SceneLength::Fixed(long) = is.length {
        let long = SceneLength::Fixed(gap.at(long));
        work.set(Place::Scene(scene), &[Step::Field("length")], &long)?;
    }
    in_shots(work, scene, gap, &mut new)?;
    for (film, id, is) in about.shots {
        let (_, shot) = work.shot(id)?;
        let (camera, skip) = (shot.camera, shot.skip);
        let at = Place::Shot(film, id);
        work.set(at, &[Step::Field("time")], &is.time)?;
        work.set(at, &[Step::Field("length")], &is.length)?;
        super::audio::carry(work, id, |t| Ok(apart(is.at(add(t, skip)), skip)))?;
        if let Some(camera) = camera.filter(|_| is.stands) {
            let why = "its shot stands still there, so that is as long as before";
            work.left(camera, "shot", why);
        }
    }
    anchored(work, scene, gap)
}

/// Some moments before a part that is taken out, and some after it up to the end of its way, more
/// of them the nearer they are to it. Those after it come `later`, when the part is gone.
struct Sides {
    before: [Time; 12],
    after: [Time; 12],
    later: [Time; 12],
}

impl Sides {
    fn of(gap: Gap, clock: &Clock, takes: &[Take]) -> Option<Self> {
        let Gap::Out { from, to, .. } = gap else {
            return None;
        };
        let layers = takes.iter().flat_map(|take| &take.layers);
        let paths = layers.filter_map(|layer| layer.position.as_ref()?.path.as_ref());
        let points = paths.flat_map(|path| &path.points);
        let ends = points.filter_map(|point| clock.seen_at(add(point.t?, point.stay)));
        let end = ends.max().unwrap_or(to).max(to);
        let some = |begins: Time, far: i64| {
            let mut n = 0.0;
            [(); 12].map(|()| {
                n += 1.0;
                let by = n * n / 144.0 * far as f64;
                Time::from_flicks(begins.flicks().saturating_add(by as i64))
            })
        };
        let after = some(to, end.flicks().saturating_sub(to.flicks()));
        Some(Self {
            before: some(from, from.flicks().saturating_neg().min(0)),
            after,
            later: after.map(|t| gap.at(t)),
        })
    }
}

fn turned(project: &Project, id: PlacementId, times: &[Time]) -> Vec<Option<[f64; 3]>> {
    let mut kept = Kept::default();
    let at = |t: &Time| Some(kept.frame_at(project, id, *t).ok()?.turn[2]);
    times.iter().map(at).collect()
}

/// What looks where it goes sees ahead where its way leads from now on, before it is there, and
/// it goes on looking where the last of its way leads.
fn tell_turn(work: &mut Work, id: PlacementId, was: &[Vec<Option<[f64; 3]>>; 2], sides: &Sides) {
    let off = |was: &[Option<[f64; 3]>], times: &[Time]| -> Vec<f64> {
        let now = turned(work.project, id, times);
        let all = was.iter().zip(&now).map(|two| {
            let (Some(a), Some(b)) = two else { return 0.0 };
            atan2(length(cross(*a, *b)), dot(*a, *b)).to_degrees()
        });
        all.collect()
    };
    let before = off(&was[0], &sides.before);
    let after = off(&was[1], &sides.later);
    let most = |all: &[f64]| all.iter().fold(0.0, |most: f64, is| most.max(*is));
    let (least, later) = (1.0, most(&after));
    let mut first = before.iter().zip(&sides.before);
    let since = first.rfind(|(is, _)| **is >= least).map(|(_, since)| since);
    let mut all = Vec::new();
    if let Some(since) = since {
        let since = (since.seconds() * 10.0).round() / 10.0;
        let most = most(&before).round();
        all.push(format!(
            "up to {most}° otherwise before that too, from {since} s on"
        ));
    }
    if later >= least {
        let later = later.round();
        all.push(format!("up to {later}° otherwise after that"));
    }
    if !all.is_empty() {
        let why = format!(
            "it looks where it goes, and its way is another one now, so it turns {}",
            all.join(", and ")
        );
        work.left(id, "turn", why);
    }
}

fn tell_jump(work: &mut Work, id: PlacementId) {
    let why = "it jumps there, because there is no time left between two places or values";
    work.left(id, "motion", why);
}

/// What one thing alone has in a shot of its own.
fn in_shots(work: &mut Work, scene: SceneId, gap: Gap, new: &mut dyn FnMut() -> PointId) -> Done {
    let all = work.project.shots.iter();
    let shots = all.filter(|(_, (_, shot))| {
        shot.layers_of_its_own().next().is_some() && scene_of(work.project, shot) == Some(scene)
    });
    for (id, film, mut changes) in shots
        .map(|(id, (film, shot))| (*id, *film, shot.changes.clone()))
        .collect::<Vec<_>>()
    {
        let was = changes.clone();
        for one in changes.iter_mut().filter(|one| one.is_layer()) {
            let on = one.on.as_ref().and_then(|on| on.placement);
            let clock = on.and_then(|on| Some(&work.project.placements.get(&on)?.1.clock));
            let own = clock.and_then(|clock| clock_in(clock, gap).1);
            let layer = one.value.clone().map(|value| value.to::<Layer>());
            // One that this version cannot read does nothing either.
            let (Some(own), Some(Ok(mut layer))) = (own, layer) else {
                continue;
            };
            let motion = on.and_then(|on| work.project.motions.get(&(scene, on)));
            let along = motion.is_some_and(|motion| look_along(&motion.takes))
                || matches!(Looks::of(&layer), Looks::Along(_));
            Walk::new(work.project, own, along, new).layer(&mut layer);
            one.value = Some(layer.write());
        }
        if changes != was {
            work.set(Place::Shot(film, id), &[Step::Field("changes")], &changes)?;
        }
    }
    Ok(())
}

/// Markers, sounds and whatever else goes along with the scene itself. What goes along with one of
/// these, or with a shot, does so anyway.
fn anchored(work: &mut Work, scene: SceneId, gap: Gap) -> Done {
    let of = scene.to_string();
    let rows = work.project.rows.iter();
    let all = rows.filter_map(|(id, (home, row))| {
        let anchor = match row {
            Row::Marker(is) => &is.anchor,
            Row::Sound(is) => &is.anchor,
            Row::Title(is) => &is.anchor,
            Row::Score(is) => &is.anchor,
            Row::Note(is) => &is.anchor,
            _ => return None,
        };
        let its = anchor.to == "scene" && anchor.of.as_ref() == Some(&of);
        let new = gap.at(anchor.offset);
        (its && new != anchor.offset).then_some((Place::Row(*home, *id), new))
    });
    for (at, new) in all.collect::<Vec<_>>() {
        let path = [Step::Field("anchor"), Step::Field("offset")];
        work.set(at, &path, &new)?;
    }
    Ok(())
}

/// What a clock is then, and what happens to the own time of whatever has it. `None` when that
/// stays as it is.
fn clock_in(clock: &Clock, gap: Gap) -> (Clock, Option<Gap>) {
    let mut new = clock.clone();
    new.step.retain_mut(|one| during_in(gap, one));
    let own = match gap {
        _ if clock.stands_still() => None,
        Gap::In { t, long } => more_of(&mut new, clock, t, long),
        Gap::Out { .. } if clock.runs_back() => None,
        Gap::Out { from, to, .. } => less_of(&mut new, clock, [from, to]),
    };
    (new, own)
}

fn during_in(gap: Gap, one: &mut Stepped) -> bool {
    let Some(range) = one.range else {
        return true;
    };
    one.range = gap.during(range);
    one.range.is_some()
}

/// From when until when of the scene its time holds still here.
fn held(clock: &Clock, one: &Hold) -> Option<[Time; 2]> {
    let same = clock.hold.iter().filter(|is| is.at == one.at);
    let begins = clock.seen_at(one.at)?;
    Some([begins, same.fold(begins, |t, one| add(t, one.len))])
}

fn more_of(new: &mut Clock, clock: &Clock, t: Time, long: Time) -> Option<Gap> {
    let own = clock.own_between(t);
    let holds = |one: &Hold| held(clock, one).is_some_and(|[from, until]| from <= t && t < until);
    if let Some(at) = clock.hold.iter().position(holds) {
        new.hold[at].len = add(new.hold[at].len, long);
        return None;
    }
    if clock.runs_back() {
        // It waits there, and goes on as before.
        let at = clock.hold.partition_point(|one| one.at < own);
        new.hold.insert(
            at,
            Hold {
                at: own,
                len: long,
                ..Hold::default()
            },
        );
        return None;
    }
    let long = (long.flicks() as f64 * clock.times()).round() as i64;
    let gap = Gap::In {
        t: own,
        long: Time::from_flicks(long),
    };
    new.hold.iter_mut().for_each(|one| one.at = gap.at(one.at));
    (long > 0).then_some(gap)
}

fn less_of(new: &mut Clock, clock: &Clock, [from, to]: [Time; 2]) -> Option<Gap> {
    let [a, b] = [from, to].map(|t| clock.own_between(t));
    let gap = Gap::out(a, b);
    let mut left = Vec::new();
    for one in &clock.hold {
        let since = held(clock, one).map_or(to, |[since, _]| since);
        let until = add(since, one.len);
        let out = until
            .min(to)
            .flicks()
            .saturating_sub(since.max(from).flicks());
        let len = one.len.flicks().saturating_sub(out.max(0));
        if len > 0 {
            left.push(Hold {
                at: gap.at(one.at),
                len: Time::from_flicks(len),
                ..one.clone()
            });
        }
    }
    new.hold = left;
    (a < b).then_some(gap)
}

fn put_clock(work: &mut Work, scene: SceneId, was: &Placement, new: &Clock) -> Done {
    let at = Place::Placement(scene, was.id);
    if new.hold != was.clock.hold {
        work.set(at, &[Step::Field("clock"), Step::Field("hold")], &new.hold)?;
    }
    if new.step != was.clock.step {
        work.set(at, &[Step::Field("clock"), Step::Field("step")], &new.step)?;
    }
    Ok(())
}

/// Whether some of these keys are different then, and whether the value jumps.
fn changed_keys(gap: Gap, keys: &mut Vec<Key<Json>>) -> (bool, bool) {
    let was = keys.clone();
    if was.iter().all(|key| key.t <= gap.begins()) {
        return (false, false);
    }
    let jumps = gap.keys(keys);
    (*keys != was, jumps)
}

/// Goes to every moment that there is in a layer. Whoever adds one adds it here.
struct Walk<'a> {
    project: &'a Project,
    gap: Gap,
    /// Whether anything looks along its paths.
    along: bool,
    new: &'a mut dyn FnMut() -> PointId,
    jumps: bool,
}

pub(super) fn look_along(takes: &[Take]) -> bool {
    let mut all = takes.iter().flat_map(|take| &take.layers);
    all.any(|layer| matches!(Looks::of(layer), Looks::Along(_)))
}

/// Whether something else says where it looks: its path, or what it looks at.
pub(super) fn look_somewhere(takes: &[Take]) -> bool {
    let mut all = takes.iter().flat_map(|take| &take.layers);
    all.any(|layer| matches!(Looks::of(layer), Looks::Along(_) | Looks::At(_)))
}

impl<'a> Walk<'a> {
    fn new(
        project: &'a Project,
        gap: Gap,
        along: bool,
        new: &'a mut dyn FnMut() -> PointId,
    ) -> Self {
        Self {
            project,
            gap,
            along,
            new,
            jumps: false,
        }
    }

    fn layer(&mut self, layer: &mut Layer) {
        if let Some(position) = &mut layer.position {
            if let Some(path) = &mut position.path {
                self.path(path);
            }
            for axis in position.axes.iter_mut().flat_map(Axes::all_mut) {
                self.numbers(axis);
            }
            let gap = self.gap;
            position
                .spans
                .retain_mut(|span| during(gap, &mut span.range, &mut span.blend));
        }
        if let Some(facing) = &mut layer.facing {
            for axis in facing.axes.iter_mut().flat_map(TurnAxes::all_mut) {
                self.numbers(axis);
            }
            for key in &mut facing.keys {
                key.t = self.gap.at(key.t);
            }
            facing.spans.retain_mut(|span| {
                let range = self.gap.during(span.range);
                range.is_some_and(|range| {
                    span.range = range;
                    true
                })
            });
        }
        for Channel { keys, .. } in &mut layer.channels {
            self.jumps |= changed_keys(self.gap, keys).1;
        }
        for Keys { keys, .. } in layer.body.values_mut().chain(layer.face.values_mut()) {
            self.jumps |= changed_keys(self.gap, keys).1;
        }
        if let Value::Keys(weight) = &mut layer.weight {
            self.numbers(weight);
        }
        let gap = self.gap;
        if let Some(rig) = &mut layer.rig {
            let all = [&mut rig.base, &mut rig.arm, &mut rig.head];
            for level in all.into_iter().chain([&mut rig.hand, &mut rig.fix]) {
                level.retain_mut(|part| {
                    let blend = &mut part.blend;
                    part.range.as_mut().is_none_or(|is| during(gap, is, blend))
                });
            }
        }
        layer
            .focus
            .retain_mut(|focus| during(gap, &mut focus.range, &mut focus.blend));
        for focus in &mut layer.focus {
            if let Some(Value::Keys(distance)) = &mut focus.distance {
                self.numbers(distance);
            }
        }
        for act in &mut layer.acts {
            act.start.at = act.start.at.map(|t| gap.at(t));
        }
        for clip in &mut layer.clips {
            clip.start = gap.at(clip.start);
        }
    }

    fn numbers(&mut self, all: &mut Keys<f64>) {
        let Ok(mut keys) = all.keys.write().to::<Vec<Key<Json>>>() else {
            return;
        };
        let (changed, jumps) = changed_keys(self.gap, &mut keys);
        self.jumps |= jumps;
        if let Some(Ok(new)) = changed.then(|| keys.write().to()) {
            all.keys = new;
        }
    }

    /// Whatever looks along a path before that begins does so from the same picture on.
    fn path(&mut self, path: &mut Path) {
        let last = path
            .points
            .iter()
            .filter_map(kino_document::Point::leaves)
            .max();
        if last.is_none_or(|last| last < self.gap.begins()) {
            return;
        }
        let calc = &self.project.settings.calc;
        let was = looks_from(calc, path).map(|[looks, ..]| looks);
        self.jumps |= self.gap.points(calc, &mut path.points, self.new);
        let usual = path.early.is_none() && !self.along;
        if usual || matches!(&path.early, Some(Early::Word(_))) {
            return;
        }
        let Some((was, [_, usual, starts])) = was.zip(looks_from(calc, path)) else {
            return;
        };
        let always = was == During::NO_BEGINNING;
        let looks = if always { was } else { self.gap.at(was) };
        path.early = match looks {
            _ if looks.flicks().abs_diff(usual.flicks()) <= BRIEF.unsigned_abs() => None,
            _ if always => Some(Early::Word(Early::ALWAYS.into())),
            _ if looks >= starts => None,
            _ => Some(Early::At(looks)),
        };
    }
}

/// Gives something that lasts for a while another beginning and end, and says whether anything of
/// it is left. What has no beginning, or no end, still has none.
fn during(gap: Gap, is: &mut During, blend: &mut Time) -> bool {
    let was = *is;
    if let Some(end) = was.end.filter(|_| !was.never_begins()) {
        // It changes over in no more time than there is, and it has to go on as it began.
        *blend = (*blend).min(apart(end, was.from).max(Time::default()));
    }
    if !is.never_begins() {
        is.from = gap.at(is.from);
    }
    is.end = is.end.map(|end| gap.at(end));
    let empty = |is: &During| {
        is.end
            .is_some_and(|end| !is.never_begins() && end <= is.from)
    };
    !empty(is) || empty(&was)
}
