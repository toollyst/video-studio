//! A whole way at once, place after place, as somebody presses them one after another.

use kino_document::{GoTo, LayerId, Place, PlacementId, Point, PointId, SceneId, SeedId, Shot};
use kino_evaluate::{
    FilmFrames, Now, first_film, handles_of, heard, laid_at, legs_of, scene_time, time_in_shot,
};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time, add, length, subtract, unit};

use super::early;
use super::motion::{self, SetPointAt, Spot, When, points, says, widen};
use super::pace::MOMENT;
use super::placement::not_fixed;
use super::points::Line;
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work, tidy};

define! {
    /// Lets something go to these places, one after another, as fast as it usually goes. It
    /// begins at this moment from where it stands. What has a path already goes on from the end
    /// of that, and nothing before changes. It comes to each place just when a frame begins.
    Command "motion.drawPath" => draw, Edit, Quick,
        ["여기로 가기", "Go there"] when ["placement", "here"],
    DrawPath {
        /// What goes there.
        placement: PlacementId,
        /// The places, each as seen from what it goes along with, which mostly is the world.
        points: Vec<GoTo> => [r#"[{"p":[2,0.5,0]},{"p":[2,0.5,4],"bend":[1,0,0]}]"#],
        /// The moment of the scene. One that has a path leaves the end of it then, or when it
        /// gets there if that is later. Without this it does at once.
        t: Option<Time> => ["0"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// What all new ids come from.
        seed: SeedId = new,
    }
}

/// How many frames a second has when no film says so.
const FILM: FrameRate = FrameRate::new(24, 1).unwrap();

/// The same way for time that runs back.
fn turned(points: &mut [Point]) {
    points.reverse();
    for point in points {
        point.t = point.leaves().map(back);
        std::mem::swap(&mut point.r#in, &mut point.out);
        std::mem::swap(&mut point.arrive, &mut point.leave);
    }
}

fn back(t: Time) -> Time {
    Time::from_flicks(t.flicks().saturating_neg())
}

/// When the frames of the shot on screen begin, or else those of the first film.
struct Frames<'a> {
    rate: FrameRate,
    shot: Option<&'a Shot>,
}

impl<'a> Frames<'a> {
    fn of(work: &'a Work, scene: SceneId) -> Self {
        let project = &*work.project;
        let shot = work.seen.and_then(|shot| project.shots.get(&shot));
        let film = shot.map(|(film, _)| *film);
        let film = film.or_else(|| first_film(project));
        let rate = film.and_then(|film| Some(FilmFrames::of(project, film).ok()?.rate));
        let shot = shot.map(|(_, shot)| shot);
        Self {
            rate: rate.unwrap_or(FILM),
            shot: shot.filter(|shot| shot.scene == Some(scene)),
        }
    }

    /// When this one begins in the scene. That can be before the shot, or after it.
    fn begins(&self, frame: i64) -> i64 {
        let of = |shot| scene_time(shot, time_in_shot(self.rate, frame, 0.0));
        let at = self.shot.map_or(self.rate.start_of(frame), of);
        at.flicks()
    }

    /// The beginning of a frame that is nearest to `t` and later than `last`. A shot in which the
    /// scene stands still by then, or runs back, does not count.
    fn near(&self, t: i64, last: i64) -> i64 {
        let later = |frame: &i64| self.begins(*frame) >= t;
        let mut end = 1;
        while !later(&end) && end < 1 << 40 {
            end *= 2;
        }
        let mut start = -end;
        while end - start > 1 {
            let middle = start.midpoint(end);
            if later(&middle) {
                end = middle;
            } else {
                start = middle;
            }
        }
        let [before, after] = [start, end].map(|frame| self.begins(frame));
        if before >= t || after < t {
            // Beyond all frames there are, any moment is as good as another.
            let Some(_) = self.shot else {
                return t.max(last.saturating_add(MOMENT));
            };
            let rate = self.rate;
            return Self { rate, shot: None }.near(t, last);
        }
        let mut frame = if t - before < after - t { start } else { end };
        while self.begins(frame).saturating_sub(last) < MOMENT {
            let next = self.begins(frame + 1);
            if next <= self.begins(frame) {
                return last.saturating_add(MOMENT);
            }
            frame += 1;
        }
        self.begins(frame)
    }
}

/// How far the middle of a curve is beside the straight way when both its handles are 1 there.
const MIDDLE: f64 = 0.75;

/// Gives those that come at the end of a way with a bend the handles for it. The way goes on from
/// there in the same direction.
fn bend(all: &mut [Point], bends: &[Option<[f64; 3]>]) {
    let Some(first) = all.len().checked_sub(bends.len() + 1) else {
        return;
    };
    if bends.iter().all(Option::is_none) {
        return;
    }
    let mut handles = handles_of(all);
    let mut bent = vec![[false; 2]; all.len()];
    for (at, by) in (first..).zip(bends) {
        let Some(by) = by else { continue };
        let third = subtract(all[at + 1].p, all[at].p).map(|x| x / 3.0);
        let aside = by.map(|x| x / MIDDLE);
        handles[at][1] = add(third, aside);
        handles[at + 1][0] = subtract(aside, third);
        (bent[at][1], bent[at + 1][0]) = (true, true);
    }
    for (at, point) in all.iter_mut().enumerate().skip(first) {
        let [came, goes] = handles[at];
        if bent[at] == [false; 2] {
            continue;
        }
        point.shape = "free".into();
        let mut both = [came, goes];
        if at > first && at < first + bends.len() {
            let ways = [came.map(|x| -x), goes].map(|way| unit(way).unwrap_or_default());
            let way = match bent[at] {
                [true, true] => unit(add(ways[0], ways[1])),
                [is, _] => unit(ways[usize::from(!is)]),
            };
            if let Some(way) = way {
                let [a, b] = [length(came), length(goes)];
                both = [way.map(|x| -x * a), way.map(|x| x * b)];
            }
        }
        [point.r#in, point.out] = both.map(|handle| Some(tidy(handle)));
    }
}

fn draw(work: &mut Work, args: DrawPath) -> Done {
    let (id, drawn) = (args.placement, args.points);
    let scene = work.placement(id)?.0;
    if drawn.is_empty() {
        return Err(Refusal::bad("\"points\" should not be empty"));
    }
    let mut unknown = drawn.iter().flat_map(|one| one.unknown.keys());
    if let Some(name) = unknown.next() {
        return Err(Refusal::bad(format!("\"{name}\" is not known here")).fix("p or bend"));
    }
    let motion = work.project.motions.get(&(scene, id));
    let spot = Spot::into(motion, args.into)?;
    let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
    let clock = work.placement(id)?.1.clock.clone();
    let runs_back = clock.runs_back();
    let end = layer.and_then(|layer| {
        let mut timed = points(layer).iter().filter(|point| point.t.is_some());
        match runs_back {
            true => timed.next()?.t,
            false => timed.next_back()?.leaves(),
        }
    });
    let has_keys = layer.is_some_and(|layer| layer.going().is_some());
    let is_said = args.t.is_some() || args.film_t.is_some();
    let now = match end {
        Some(end) if !is_said => When::at(clock.seen_at(end), end),
        _ => When::own(work, id, args.t, args.film_t)?,
    };
    now.placed()?;
    let follows = layer.filter(|layer| layer.mode == "over");
    let follows = follows.and_then(|layer| layer.position.as_ref());
    if follows.is_some_and(|position| !heard(position, now.t).is_empty()) {
        let why = "what it follows says where it is then";
        return Err(Refusal::bad(why).fix("say in \"into\" which layer has its path"));
    }
    let speed = {
        let entity = work.placement(id)?.1.entity;
        let entity = work.project.entities.get(&entity);
        entity.map_or(1.0, |entity| entity.speed())
    };

    let steps = Steps {
        id,
        now: now.now(),
        speed,
        bends: drawn.iter().map(|one| one.bend).collect(),
        places: drawn.iter().map(|one| one.p).collect(),
    };
    if has_keys {
        return steps.keys(work, (scene, args.into));
    }

    let new = |n: usize| args.seed.nth(3 + n as u64, "pt");
    let ids = (0..=drawn.len()).map(|n| PointId::parse(&new(n)));
    let ids: Option<Vec<PointId>> = ids.collect();
    let ids = ids.ok_or_else(|| Refusal::bad("nothing new can come from this \"seed\""))?;
    if end.is_none() {
        let p = steps.places[0];
        motion::begin_at(work, (scene, id), spot, (&now, p), args.seed)?;
    }
    let mut line = Line::of(work, id, args.into)?;
    if runs_back {
        turned(&mut line.points);
    }
    let mut begins = [now.now().scene, now.t];
    let last = line.points.iter().rposition(|point| point.t.is_some());
    if let (Some(end), Some(at)) = (end, last) {
        // It is there twice, before and after it stood there. So what comes now is a way of its
        // own, and changes nothing before that.
        let end = clock.seen_at(end).unwrap_or(end).flicks();
        let least = Time::from_flicks(Frames::of(work, scene).near(end, end));
        if !is_said || begins[0] < least {
            begins = [least, clock.own_between(least)];
        }
        let leaves = line.points[at].leaves().unwrap_or_default().flicks();
        let leaves = Time::from_flicks(leaves.saturating_add(MOMENT));
        begins[1] = if runs_back {
            back(begins[1])
        } else {
            begins[1]
        }
        .max(leaves);
        let point = Point {
            id: ids[0],
            p: line.points[at].p,
            t: Some(begins[1]),
            ..Point::default()
        };
        line.points.insert(at + 1, point);
    } else {
        // It only was there because a path has two of them.
        line.points.pop();
        begins[1] = if runs_back {
            back(begins[1])
        } else {
            begins[1]
        };
    }
    steps.go(work, &mut line, &ids[1..], begins)?;
    if runs_back {
        turned(&mut line.points);
    }
    let (at, spot) = (line.at, line.spot);
    line.done(work, None)?;
    widen(work, at, spot)?;
    if end.is_some() {
        return Ok(());
    }
    // From when on it looks along its path depends on when that leads somewhere.
    let motion = work.project.motions.get(&(scene, id));
    let layer = motion.and_then(|motion| spot.is(motion));
    let looks = layer.and_then(|layer| layer.facing.as_ref()?.along.as_ref());
    if looks.is_some() {
        let early = early::begins_here(work, id, layer.map_or(&[], points));
        early::say(work, at, spot, early.as_ref())?;
    }
    Ok(())
}

/// Where something goes, one place after another.
struct Steps {
    id: PlacementId,
    now: Now,
    /// So many meters in a second.
    speed: f64,
    places: Vec<[f64; 3]>,
    bends: Vec<Option<[f64; 3]>>,
}

impl Steps {
    /// When it comes to each of them: of the scene, and of its own time, below 0 when that runs
    /// back. `begins` is both for when it leaves.
    fn moments(&self, work: &Work, begins: [Time; 2], ways: &[f64]) -> Done<Vec<[Time; 2]>> {
        let (scene, placement) = work.placement(self.id)?;
        let (frames, clock) = (Frames::of(work, *scene), &placement.clock);
        let [start, mut own] = begins.map(Time::flicks);
        let (mut last, mut far) = (start, 0.0);
        let mut all = Vec::with_capacity(ways.len());
        for way in ways {
            far += way;
            let after = far / self.speed * FLICKS_PER_SECOND as f64;
            if after.is_nan() || after > (i64::MAX / 4) as f64 {
                let why = "it would take endlessly long to go there";
                return Err(Refusal::range(why).fix("let it go faster: entity.setCruise"));
            }
            let t = start.saturating_add(after as i64);
            let t = frames.near(t, last);
            let its = clock.own_between(Time::from_flicks(t)).flicks();
            let its = if clock.runs_back() {
                its.saturating_neg()
            } else {
                its
            };
            // While its own time stands still it would come nowhere.
            own = its.max(own.saturating_add(MOMENT));
            last = t;
            all.push([t, own].map(Time::from_flicks));
        }
        Ok(all)
    }

    /// Lets the line go on to all of them.
    fn go(&self, work: &Work, line: &mut Line, ids: &[PointId], begins: [Time; 2]) -> Done {
        let known = line.points.len();
        let motion = match line.at {
            Place::Motion(scene, id) => work.project.motions.get(&(scene, id)),
            _ => None,
        };
        let layer = motion.and_then(|motion| line.spot.is(motion));
        let runs_back = work.placement(self.id)?.1.clock.runs_back();
        let calc = &work.project.settings.calc;
        let mut moments = vec![begins; ids.len()];
        let mut before = Vec::new();
        // Other layers and an arm can say something else at another moment. Then it is a bit slower
        // or faster than usual.
        for _ in 0..2 {
            let places = self.places.iter().zip(&moments);
            let places = places.map(|(p, [scene, own])| {
                let now = Now {
                    scene: *scene,
                    own: if runs_back { back(*own) } else { *own },
                };
                says(work, self.id, layer, now, *p)
            });
            let places = places.collect::<Done<Vec<_>>>()?;
            if places == before {
                break;
            }
            line.points.truncate(known);
            for (n, (id, p)) in (1..).zip(ids.iter().zip(&places)) {
                let t = begins[1].flicks().saturating_add(n * MOMENT);
                line.points.push(Point {
                    id: *id,
                    p: *p,
                    t: Some(Time::from_flicks(t)),
                    ..Point::default()
                });
            }
            bend(&mut line.points, &self.bends);
            let legs = legs_of(calc, &line.points).legs;
            let ways: Vec<f64> = legs.iter().map(|leg| leg.meters).collect();
            moments = self.moments(work, begins, &ways[ways.len() - ids.len()..])?;
            for (point, [_, own]) in line.points[known..].iter_mut().zip(&moments) {
                point.t = Some(*own);
            }
            before = places;
        }
        Ok(())
    }

    /// What is moved by keys gets one for every place, and one where it stands now.
    fn keys(self, work: &mut Work, (scene, into): (SceneId, Option<LayerId>)) -> Done {
        let motion = work.project.motions.get(&(scene, self.id));
        let below = work.placement(self.id)?.1.at.p.fixed().copied();
        let from = motion.and_then(|is| laid_at(work.project, self.id, is, below, self.now));
        let mut from = from.or(below).ok_or_else(not_fixed)?;
        let ways = self.places.iter().map(|p| {
            let way = length(subtract(*p, from));
            from = *p;
            way
        });
        let ways: Vec<f64> = ways.collect();
        let own = self.now.own;
        let runs_back = work.placement(self.id)?.1.clock.runs_back();
        let begins = [self.now.scene, if runs_back { back(own) } else { own }];
        let moments = self.moments(work, begins, &ways)?;
        let start = motion.and_then(|is| laid_at(work.project, self.id, is, below, self.now));
        let start = start.or(below).ok_or_else(not_fixed)?;
        let all = [(start, self.now.scene)].into_iter();
        let there = self.places.iter().zip(&moments);
        for (p, t) in all.chain(there.map(|(p, [t, _])| (*p, *t))) {
            let one = SetPointAt {
                placement: self.id,
                p,
                t: Some(t),
                film_t: None,
                into,
                take: None,
                layer: None,
                point: None,
                start: None,
            };
            motion::set_point_at(work, one)?;
        }
        Ok(())
    }
}
