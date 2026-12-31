//! What is calculated before what.
//!
//! What can wait for something is not a placement but where it is, or how it is turned. So two
//! can look at each other: how each is turned waits for where the other one is.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

use kino_document::{Placement, PlacementId, Project, SceneId};

use crate::layers::motion_of;
use crate::layers::stack::{asks, on_top, tells, that_count};
use crate::way::facing::Looks;
use crate::way::follow::all_of;

/// What is done to get from a time to a picture. All up to the last two is done for one grain
/// after another, and those for everything once that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Which moment it is for this one, see [`kino_document::Clock::own`]. What it goes along with
    /// and what it looks at are where they are in the scene then.
    OwnTime,
    /// What never moves is not calculated again, see [`crate::still`]. Nothing is left to do here.
    Still,
    /// Its own place and direction, or its path and the way that goes.
    Stand,
    /// What a camera stands on: how that moves it.
    Rig,
    /// What it plays. Nothing yet.
    Act,
    /// What falls and bounces. Nothing yet.
    Physics,
    /// What it goes along with.
    Along,
    /// What it holds for a while. Nothing yet.
    Contact,
    /// What it looks at, and how the head of a camera is turned.
    Look,
    /// The hand that holds a camera, and what puts that right.
    Shake,
    /// What is different only in this shot. Whatever it is made of so far stays as it was, so it
    /// does not look elsewhere because it is in another place.
    InShot,
    /// Its shape and its surface.
    Shape,
    /// The camera and the lights.
    Camera,
}

/// Their order. It is what `evalOrder` 1 of a project stands for, so it never changes.
pub const STEPS: [Step; 13] = [
    Step::OwnTime,
    Step::Still,
    Step::Stand,
    Step::Rig,
    Step::Act,
    Step::Physics,
    Step::Along,
    Step::Contact,
    Step::Look,
    Step::Shake,
    Step::InShot,
    Step::Shape,
    Step::Camera,
];

/// What a placement waits for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Needs {
    along: Option<PlacementId>,
    /// What its layers follow at any moment, and whether it matters how that is turned.
    follows: Vec<(PlacementId, bool)>,
    /// What its layers look at, whether they count at a moment or not.
    looks: Vec<PlacementId>,
    /// On what it is sharp. That changes nothing about where it is, so it does not wait for them.
    sharp: Vec<PlacementId>,
}

impl Needs {
    /// A part counts as the whole of it, because that is how it is calculated.
    pub fn of(project: &Project, scene: SceneId, is: &Placement) -> Self {
        let layers = motion_of(project, (scene, is.id)).0;
        let layers = layers.into_iter().flat_map(that_count);
        let rigs = layers.clone().filter_map(|layer| layer.rig.as_ref());
        let heads = rigs
            .filter(|rig| rig.is_on("head"))
            .flat_map(|rig| &rig.head);
        let looks = layers.filter_map(|layer| match asks(layer) {
            Looks::At(at) => Some(at),
            _ => None,
        });
        let looks = looks.chain(heads.filter_map(|part| part.at.as_ref()));
        let looks = looks.filter_map(|at| at.target.placement.filter(|id| *id != is.id));
        let motion = motion_of(project, (scene, is.id)).0.into_iter();
        let layers = motion.flat_map(|motion| {
            let on_top = on_top(project, motion).map(|(_, layer)| layer);
            let on_top = on_top.filter(|layer| layer.on && layer.mask.is_empty());
            that_count(motion).chain(on_top)
        });
        let layers = layers.filter(|layer| layer.mode == "over" && tells(layer, "position"));
        let laid = motion_of(project, (scene, is.id)).0.into_iter();
        let laid = laid.flat_map(|motion| {
            let on_top = on_top(project, motion).map(|(_, layer)| layer);
            that_count(motion).chain(on_top.filter(|layer| layer.on))
        });
        let sharp = laid.flat_map(|layer| &layer.focus);
        let sharp = sharp.filter_map(|focus| focus.target.as_ref()?.placement);
        let sharp = sharp.filter(|id| *id != is.id).collect();
        let mut follows = Vec::new();
        for follow in layers
            .filter_map(|layer| layer.position.as_ref())
            .flat_map(all_of)
        {
            let id = follow.target.placement.filter(|id| *id != is.id);
            follows.extend(id.map(|id| (id, !follow.side.is_empty())));
        }
        Self {
            follows,
            along: is.parent.as_ref().map(|parent| parent.placement),
            looks: looks.collect(),
            sharp,
        }
    }

    /// All of them, some more than once.
    pub fn ids(&self) -> impl Iterator<Item = PlacementId> {
        let follows = self.follows.iter().map(|(id, _)| *id);
        let all = self.along.into_iter().chain(self.looks.iter().copied());
        all.chain(follows).chain(self.sharp.iter().copied())
    }

    /// Those it needs as they are at the same moment, to know where it is or with `turn` also how
    /// it is turned, and whether how they are turned matters.
    pub fn at_once(&self, turn: bool) -> impl Iterator<Item = (PlacementId, bool)> {
        let looks = self.looks.iter().filter(move |_| turn);
        let looks = looks.map(|id| (*id, false));
        self.along.map(|id| (id, true)).into_iter().chain(looks)
    }

    /// What one needs that may not stand in this scene.
    pub fn in_scene(project: &Project, scene: SceneId, id: PlacementId) -> Option<Self> {
        let (stands_in, is) = project.placements.get(&id)?;
        (*stands_in == scene).then(|| Self::of(project, scene, is))
    }
}

/// Where a placement is, or how it is turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Grain {
    /// The place of the placement in the row of all of them, by id.
    pub number: usize,
    pub turn: bool,
}

/// The order of some grains. It is the same however they came into the project.
#[derive(Debug, Default)]
pub struct Order {
    /// What every placement in it needs, by id.
    pub needs: Vec<(PlacementId, Needs)>,
    /// Each with whether it is on a way around, and so never known.
    pub row: Vec<(Grain, bool)>,
    /// Those that are on a way around.
    pub around: Vec<Grain>,
}

/// Why one of those is never known.
pub const AROUND: &str = "it and something else wait for each other";

impl Order {
    fn with(needs: Vec<(PlacementId, Needs)>, row: Vec<(Grain, bool)>) -> Self {
        let around = row.iter().filter(|(_, is_around)| *is_around);
        let around = around.map(|(grain, _)| *grain).collect();
        Self { needs, row, around }
    }

    /// All of a scene.
    pub fn of(project: &Project, scene: SceneId) -> Self {
        let all = project
            .placements
            .iter()
            .filter(|(_, (at, _))| *at == scene);
        let needs = all.map(|(id, (_, is))| (*id, Needs::of(project, scene, is)));
        let needs: Vec<_> = needs.collect();
        let grains =
            (0..needs.len()).flat_map(|number| [false, true].map(|turn| Grain { number, turn }));
        let row = row(&needs, &grains.collect::<Vec<_>>());
        Self::with(needs, row)
    }

    /// See the function of this name.
    pub fn moved_with(&self, these: impl Iterator<Item = PlacementId>) -> Vec<PlacementId> {
        let both = these.flat_map(|id| [(id, false), (id, true)]);
        let mut moved: BTreeSet<(PlacementId, bool)> = both.collect();
        let mut all = Vec::new();
        for (Grain { number, turn }, _) in &self.row {
            let (id, its) = &self.needs[*number];
            let is = (*id, *turn);
            if before(its, is).any(|one| moved.contains(&one)) && moved.insert(is) && !turn {
                all.push(*id);
            }
        }
        all
    }

    /// Only what one placement needs, and that as the last.
    pub fn up_to(project: &Project, scene: SceneId, id: PlacementId) -> Self {
        let mut all: BTreeSet<(PlacementId, bool)> = BTreeSet::new();
        let mut needs: Vec<(PlacementId, Needs)> = Vec::new();
        let mut open = vec![(id, true)];
        while let Some(grain) = open.pop() {
            let Some(own) = Needs::in_scene(project, scene, grain.0) else {
                continue;
            };
            if all.insert(grain) {
                open.extend(before(&own, grain));
                if grain == (id, true) {
                    open.extend(own.sharp.iter().map(|id| (*id, true)));
                }
                needs.push((grain.0, own));
            }
        }
        let needs: Vec<_> = kino_math::map(needs).into_iter().collect();
        let grains = all.into_iter().filter_map(|(id, turn)| {
            let number = number_of(&needs, id)?;
            Some(Grain { number, turn })
        });
        let row = row(&needs, &grains.collect::<Vec<_>>());
        Self::with(needs, row)
    }

    pub fn number(&self, id: PlacementId) -> Option<usize> {
        number_of(&self.needs, id)
    }

    /// What this one needs, when it is in it.
    pub fn need(&self, id: PlacementId) -> Option<&Needs> {
        Some(&self.needs[self.number(id)?].1)
    }
}

/// All of a scene, each after everything that has a say in where it is.
#[must_use]
pub fn in_order(project: &Project, scene: SceneId) -> Vec<PlacementId> {
    let Order { needs, row, .. } = Order::of(project, scene);
    let places = row.iter().filter(|(grain, _)| !grain.turn);
    places.map(|(grain, _)| needs[grain.number].0).collect()
}

/// Those of a scene that can be somewhere else as soon as one of these moves or turns otherwise,
/// without these themselves: what goes along with it, what follows it, and so on.
#[must_use]
pub fn moved_with(project: &Project, scene: SceneId, these: &[PlacementId]) -> Vec<PlacementId> {
    Order::of(project, scene).moved_with(these.iter().copied())
}

fn number_of(needs: &[(PlacementId, Needs)], id: PlacementId) -> Option<usize> {
    needs.binary_search_by_key(&id, |(id, _)| *id).ok()
}

/// What has to be known before this one.
fn before(
    Needs {
        along,
        follows,
        looks,
        sharp: _,
    }: &Needs,
    (id, turn): (PlacementId, bool),
) -> impl Iterator<Item = (PlacementId, bool)> {
    // What looks somewhere has to know from where.
    let own = if turn { Some(id) } else { *along };
    let looks = looks.iter().filter(move |_| turn);
    let all = own.into_iter().chain(looks.copied());
    let all = all.map(|id| (id, false));
    // Where it follows from what it follows, and is not asked for again to turn it.
    let follows = follows.iter().filter(move |_| !turn);
    let follows = follows.flat_map(|(id, turn)| [Some((*id, false)), turn.then_some((*id, true))]);
    let all = all.chain(follows.flatten());
    all.chain(along.map(|id| (id, true)))
}

/// Always the first of those that wait for nothing any more (Kahn). It never calls itself,
/// because a file from somebody else can have a very long chain.
fn row(needs: &[(PlacementId, Needs)], grains: &[Grain]) -> Vec<(Grain, bool)> {
    let first = |at: usize| {
        let Grain { number, turn } = grains[at];
        let (own, its) = &needs[number];
        // What is not there is not waited for.
        before(its, (*own, turn)).filter_map(move |(id, turn)| {
            let is_own = id == *own;
            let number = is_own.then_some(number).or_else(|| number_of(needs, id))?;
            let grain = Grain { number, turn };
            // Here it is when all of them are asked for.
            let at = number * 2 + usize::from(turn);
            let at = Some(at).filter(|at| grains.get(*at) == Some(&grain));
            at.or_else(|| grains.binary_search(&grain).ok())
        })
    };
    let (mut waits, mut after) = (vec![0; grains.len()], vec![Vec::new(); grains.len()]);
    for (at, waits) in waits.iter_mut().enumerate() {
        for one in first(at) {
            *waits += 1;
            after[one].push(at);
        }
    }
    let (mut row, mut done) = (Vec::new(), vec![false; grains.len()]);
    let free = (0..grains.len()).filter(|at| waits[*at] == 0).map(Reverse);
    let mut open: BinaryHeap<Reverse<usize>> = free.collect();
    loop {
        while let Some(Reverse(at)) = open.pop() {
            row.push((grains[at], false));
            done[at] = true;
            let_go(&[at], &after, &mut waits, |next| open.push(Reverse(next)));
        }
        if row.len() == grains.len() {
            return row;
        }
        // Whatever is left is on a way around or waits for one. From the other end on, those
        // that only wait are found in the same way.
        let mut last: Vec<usize> = (0..grains.len())
            .map(|at| after[at].iter().filter(|next| !done[**next]).count())
            .collect();
        let mut only = done.clone();
        let mut ends: Vec<usize> = (0..grains.len())
            .filter(|at| !done[*at] && last[*at] == 0)
            .collect();
        while let Some(at) = ends.pop() {
            only[at] = true;
            for one in first(at).filter(|one| !done[*one]) {
                last[one] -= 1;
                if last[one] == 0 {
                    ends.push(one);
                }
            }
        }
        let around: Vec<usize> = (0..grains.len()).filter(|at| !only[*at]).collect();
        for at in &around {
            row.push((grains[*at], true));
            done[*at] = true;
        }
        let_go(&around, &after, &mut waits, |next| {
            if !done[next] {
                open.push(Reverse(next));
            }
        });
    }
}

/// Nothing waits for these any more.
fn let_go(these: &[usize], after: &[Vec<usize>], waits: &mut [usize], mut free: impl FnMut(usize)) {
    for at in these {
        for next in &after[*at] {
            waits[*next] -= 1;
            if waits[*next] == 0 {
                free(*next);
            }
        }
    }
}
