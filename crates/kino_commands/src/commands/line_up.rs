use kino_document::{PlacementId, Project, SceneId, ShotId};
use kino_evaluate::{Kept, Through, apply, boxes, that_count, undone};
use kino_math::{Time, add};

use super::parent::moment;
use super::placement::{Move, go_to, not_fixed};
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Lines these up along one axis of the world, each with all that goes along with it: where
    /// they begin, their middles or where they end. How far they reach is as they are turned at
    /// that moment. A path comes along as a whole.
    Command "placement.align" => align, Edit, Quick,
        ["정렬", "Line up"] when ["placement", "here"],
    Align {
        /// What is lined up, all in one scene.
        placements: Vec<PlacementId>,
        /// Along which axis they go: `x`, `y`, which is up and down, or `z`.
        axis: String where ["x", "y", "z"],
        /// What of them is in one line then. `start` is their lowest number.
        to: String where ["start", "middle", "end"],
        /// With what: the `first` of the list, which stays where it is, or how far `all` of them
        /// together reach, which is usual.
        with: Option<String> where ["first", "all"],
        /// Instead of `with` a place on that axis, in meters. 0 with `y` is the floor.
        at: Option<f64>,
        /// The moment of the scene at which it is so. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }

    /// Gives these the same room between them along one axis of the world. They stay in their
    /// order, and the first and the last stay where they are. A path comes along as a whole.
    Command "placement.distribute" => distribute, Edit, Quick,
        ["나누기", "Space evenly"] when ["placement", "here"],
    Distribute {
        /// What gets the same room, all in one scene. At least three, or two with `far`.
        placements: Vec<PlacementId>,
        /// Along which axis: `x`, `y`, which is up and down, or `z`.
        axis: String where ["x", "y", "z"],
        /// What is the same: the `gaps` from where one ends to where the next begins, which is
        /// usual, or how far it is from middle to middle.
        what: Option<String> where ["gaps", "middles"],
        /// So many meters. Then the last one also moves.
        far: Option<f64>,
        /// The moment of the scene at which it is so. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

/// A scene at a moment, as the shot on screen shows it.
pub struct Here {
    pub scene: SceneId,
    pub t: Time,
    pub shot: Option<ShotId>,
}

impl Here {
    /// Where all of these stand. Nothing when there are none.
    pub fn of(
        work: &Work,
        these: &[PlacementId],
        t: Option<Time>,
        film_t: Option<Time>,
    ) -> Done<Option<Self>> {
        let mut scene = None;
        for id in these {
            let here = work.placement(*id)?.0;
            if *scene.get_or_insert(here) != here {
                return Err(Refusal::bad("these stand in different scenes"));
            }
        }
        let Some(scene) = scene else {
            return Ok(None);
        };
        let t = moment(work, t, film_t)?;
        let shot = work.seen.and_then(|shot| work.project.shots.get(&shot));
        let shot = shot.filter(|(_, shot)| shot.scene == Some(scene));
        let shot = shot.map(|(_, shot)| shot.id);
        Ok(Some(Self { scene, t, shot }))
    }

    /// How far each of them reaches, and what has no shape is only where it is. Those that go
    /// along with another one are a part of that. Why it is not known, when it is not.
    pub fn boxes(&self, project: &Project, these: &[PlacementId]) -> Vec<(PlacementId, Reach)> {
        let mut kept = Kept::default();
        let at = (self.scene, self.t);
        let is =
            kept.unlit(|kept| kept.evaluate_in_shot(project, self.shot, at, Through::Camera(None)));
        let all = boxes(&mut Kept::default(), project, (self.scene, &is), these);
        let (kept, seen) = kept.in_shot(project, self.shot);
        let known = all.into_iter().map(|(id, is)| {
            let there = || kept.whereabouts(seen, id, self.t).map(|is| [is.p, is.p]);
            (id, is.map_or_else(there, Ok))
        });
        known.collect()
    }

    /// Where something has to stand to be so much further away in the world then.
    ///
    /// # Errors
    /// When it cannot go there. The text says why.
    pub fn further(
        &self,
        (kept, seen): (&mut Kept, &Project),
        project: &Project,
        id: PlacementId,
        way: [f64; 3],
    ) -> Result<[f64; 3], String> {
        let (_, one) = &project.placements[&id];
        let p = *one.at.p.fixed().ok_or_else(|| not_fixed().say)?;
        if one.parent.is_none() {
            return Ok(add(p, way));
        }
        let within = kept.whereabouts(seen, id, self.t)?.within;
        let way = match within.map(|frame| undone(&frame.axes())) {
            Some(None) => return Err("what it goes along with has no size then".into()),
            Some(Some(back)) => apply(&back, way),
            None => way,
        };
        Ok(add(p, way))
    }

    /// Whether something says where it is then that it follows, so that it cannot be moved.
    ///
    /// # Errors
    /// When it does. The text says so.
    pub fn free(&self, (kept, seen): (&mut Kept, &Project), id: PlacementId) -> Result<(), String> {
        let motion = seen.motions.get(&(self.scene, id)).into_iter();
        for layer in motion.flat_map(that_count) {
            if kept.follow_now(seen, id, layer, self.t)?.is_some() {
                return Err("what it follows says where it is".into());
            }
        }
        Ok(())
    }

    /// Moves these so much along one axis, with their paths. What cannot be moved stays, and the
    /// answer says why.
    fn shift(&self, work: &mut Work, all: Vec<(PlacementId, f64)>, axis: usize) -> Done {
        let mut goes = Vec::new();
        let mut kept = Kept::default();
        let project = &*work.project;
        let (kept, seen) = kept.in_shot(project, self.shot);
        for (id, far) in all {
            // Less is what was rounded off.
            if far.abs() <= 5e-7 {
                continue;
            }
            let mut way = [0.0; 3];
            way[axis] = far;
            let to = self.free((kept, seen), id);
            goes.push((
                id,
                to.and_then(|()| self.further((kept, seen), project, id, way)),
            ));
        }
        for (placement, to) in goes {
            match to {
                Ok(p) => go_to(work, Move { placement, p })?,
                Err(why) => work.left(placement, "path", why),
            }
        }
        Ok(())
    }
}

/// The least and the most along each axis, or why nobody knows that.
type Reach = Result<[[f64; 3]; 2], String>;

fn number(axis: &str) -> usize {
    match axis {
        "x" => 0,
        "y" => 1,
        _ => 2,
    }
}

/// How far they reach along one axis, those of which it is known. The others are left.
fn along(
    work: &mut Work,
    all: Vec<(PlacementId, Reach)>,
    axis: usize,
) -> Vec<(PlacementId, [f64; 2])> {
    let mut known = Vec::new();
    for (id, is) in all {
        match is {
            Ok([least, most]) => known.push((id, [least[axis], most[axis]])),
            Err(why) => work.left(id, "path", why),
        }
    }
    known
}

fn align(work: &mut Work, args: Align) -> Done {
    if args.with.is_some() && args.at.is_some() {
        return Err(Refusal::bad("\"with\" and \"at\" say two different things").fix("take one"));
    }
    let Some(here) = Here::of(work, &args.placements, args.t, args.film_t)? else {
        return Ok(());
    };
    let axis = number(&args.axis);
    let all = here.boxes(work.project, &args.placements);
    let all = along(work, all, axis);
    let spot = |[from, to]: [f64; 2]| match &*args.to {
        "start" => from,
        "end" => to,
        _ => (from + to) / 2.0,
    };
    let of_first = || {
        let mut these = args.placements.iter();
        these.find_map(|id| all.iter().find(|(one, _)| one == id).map(|(_, is)| *is))
    };
    let of_all = || {
        all.iter()
            .map(|(_, is)| *is)
            .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
    };
    let to = match (args.at, args.with.as_deref()) {
        (Some(at), _) => Some(at),
        (None, Some("first")) => of_first().map(spot),
        _ => of_all().map(spot),
    };
    let Some(to) = to else {
        return Ok(());
    };
    let goes = all.iter().map(|(id, is)| (*id, to - spot(*is))).collect();
    here.shift(work, goes, axis)
}

fn distribute(work: &mut Work, args: Distribute) -> Done {
    let Some(here) = Here::of(work, &args.placements, args.t, args.film_t)? else {
        return Ok(());
    };
    let axis = number(&args.axis);
    let all = here.boxes(work.project, &args.placements);
    let mut all = along(work, all, axis);
    let middle = |[from, to]: [f64; 2]| (from + to) / 2.0;
    // Those that are at the same place stay in the order in which they were given.
    let given = |id| args.placements.iter().position(|one| *one == id);
    kino_math::sort_by(&mut all, |a, b| given(a.0).cmp(&given(b.0)));
    kino_math::sort_by(&mut all, |a, b| middle(a.1).total_cmp(&middle(b.1)));
    // Whoever is named twice is there once.
    all.dedup_by_key(|one| one.0);
    let least = if args.far.is_some() { 2 } else { 3 };
    if all.len() < least {
        let why = format!("there is only room between {least} or more that stand by themselves");
        return Err(Refusal::bad(why).fix("choose more of them"));
    }
    // From middle to middle is the same as gaps between points.
    let row: Vec<[f64; 2]> = match args.what.as_deref() {
        Some("middles") => all.iter().map(|(_, is)| [middle(*is); 2]).collect(),
        _ => all.iter().map(|(_, is)| *is).collect(),
    };
    let last = row.len() - 1;
    let far = args.far.unwrap_or_else(|| {
        let inner: f64 = row[1..last].iter().map(|[from, to]| to - from).sum();
        (row[last][0] - row[0][1] - inner) / last as f64
    });
    let moves = if args.far.is_some() { last } else { last - 1 };
    let mut next = row[0][1] + far;
    let goes = (1..=moves).map(|at| {
        let [from, to] = row[at];
        let by = next - from;
        next += to - from + far;
        (all[at].0, by)
    });
    here.shift(work, goes.collect(), axis)
}
