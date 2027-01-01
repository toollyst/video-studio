//! V-02: nothing needs itself. Not things need each other, but where a part of one is or how it
//! is turned: two that look at each other are fine.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{Broken, Index, Rule, Was, field, motion, moves, placed, stands, way};
use crate::change::{Place, Step};
use crate::files::Project;
use crate::id::PlacementId;
use crate::links::scene_of;
use crate::records::{Layer, Motion};
use crate::scene_records::{Home, Row, Target};

/// What can need something: a part of a placement, or all of it without one, and there either
/// where it is or how it is turned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Grain {
    pub at: Place,
    pub part: String,
    pub turn: bool,
}

impl Grain {
    pub fn of(at: Place) -> Self {
        let (part, turn) = (String::new(), false);
        Self { at, part, turn }
    }
}

/// What has to be known first.
pub struct Arrow {
    pub to: Grain,
    /// From when on and until when it is so.
    pub during: [i64; 2],
    /// Where that is written, and what to call it. `None` for a part and its whole.
    pub says: Option<(Place, Vec<Step>, &'static str)>,
}

pub const ALWAYS: [i64; 2] = [i64::MIN, i64::MAX];

type Graph = BTreeMap<Grain, Vec<Arrow>>;
/// What a group or a film has in it, and where that is written.
type Holds = BTreeMap<Place, Vec<(Place, Place, Vec<Step>, &'static str)>>;

/// What was changed, and what else can be different because of that.
pub type Since<'a> = Option<(&'a [Was], &'a BTreeSet<Place>)>;

pub fn look(project: &Project, since: Since, out: &mut Vec<Broken>) {
    let mut holds = None;
    let name = |grain: &Grain| {
        let name = project.name(grain.at);
        let part = Some(&grain.part).filter(|part| !part.is_empty());
        part.map_or_else(|| name.clone(), |part| format!("{name} {part}"))
    };
    let round = Round {
        rule: Rule::Cycle,
        fix: "take one of these out, or let one of them stop before the other begins",
        stops: true,
        grains: &|at, all, to| grains(project, at, all, to),
        arrows: &mut |grain| arrows(project, grain, &mut holds),
        name: &name,
    };
    round.look(project, since, out);
}

/// What a rule about what goes around needs to look for it.
pub struct Round<'a> {
    pub rule: Rule,
    pub fix: &'static str,
    pub stops: bool,
    /// Everything in a record that can need something. With `true` also what only others reach.
    pub grains: &'a dyn Fn(Place, bool, &mut BTreeSet<Grain>),
    pub arrows: &'a mut dyn FnMut(&Grain) -> Vec<Arrow>,
    pub name: &'a dyn Fn(&Grain) -> String,
}

impl Round<'_> {
    /// Follows the arrows from what changed on. An old knot that is touched is gone through as
    /// a whole, and taken out of `out`.
    pub fn look(self, project: &Project, since: Since, out: &mut Vec<Broken>) {
        let (mut start, mut near) = (BTreeSet::new(), BTreeSet::new());
        match since {
            None => {
                for at in project.pointing() {
                    (self.grains)(at, true, &mut start);
                }
            }
            Some((changed, all)) => {
                for (at, _) in changed {
                    (self.grains)(*at, false, &mut start);
                }
                near.extend(all.iter().flat_map(|at| [*at, owner(*at), home(*at)]));
            }
        }
        let old = |one: &Broken| one.rule == self.rule && one.goes_around();
        if start.is_empty() && !out.iter().any(old) {
            return;
        }
        let mut graph = Graph::new();
        loop {
            let mut open: Vec<Grain> = std::mem::take(&mut start).into_iter().collect();
            while let Some(grain) = open.pop() {
                if graph.contains_key(&grain) {
                    continue;
                }
                let all = (self.arrows)(&grain);
                open.extend(all.iter().map(|arrow| arrow.to.clone()));
                near.insert(grain.at);
                graph.insert(grain, all);
            }
            out.retain(|one| {
                let touched = old(one) && one.knot.iter().any(|at| near.contains(at));
                for at in one.knot.iter().filter(|_| touched) {
                    (self.grains)(*at, true, &mut start);
                }
                !touched
            });
            if start.is_empty() {
                break;
            }
        }
        for knot in knots(&graph) {
            let broken = knot.broken(self.rule, self.name, self.fix);
            out.extend(broken.map(|one| one.stops(self.stops)));
        }
    }
}

/// The record whose grain a record adds to.
fn owner(at: Place) -> Place {
    match at {
        Place::Within(group, _) => Place::Entity(group),
        Place::Shot(film, _) | Place::Row(Home::Film(film), _) => Place::Film(film),
        _ => stands(at),
    }
}

/// What holds this, when that can be in something else as a whole.
fn home(at: Place) -> Place {
    match at {
        Place::Placement(scene, _) => Place::Scene(scene),
        _ => owner(at),
    }
}

/// The entity of a placement that has scenes in it.
fn is_group(project: &Project, id: PlacementId) -> bool {
    let is = project.placements.get(&id);
    let entity = is.and_then(|(_, is)| project.entities.get(&is.entity));
    entity.is_some_and(|entity| entity.scenes().next().is_some())
}

fn grains(project: &Project, at: Place, all: bool, to: &mut BTreeSet<Grain>) {
    let shows = match at {
        Place::Shot(_, id) => project.shots.get(&id).is_some_and(|(_, shot)| {
            let layers = shot.layers.iter().any(|layer| layer.what.film.is_some());
            shot.content.film.is_some() || layers
        }),
        Place::Row(Home::Film(_), id) => project
            .rows
            .get(&id)
            .is_some_and(|(_, row)| matches!(row, Row::Title(row) if row.what.film.is_some())),
        Place::Within(..) | Place::Entity(_) | Place::Film(_) => true,
        _ => false,
    };
    // What a film shows is found from the film on.
    if shows && !(all && matches!(at, Place::Shot(..) | Place::Row(..))) {
        to.insert(Grain::of(owner(at)));
    }
    if let Place::Placement(scene, id) = at
        && is_group(project, id)
    {
        to.insert(Grain::of(Place::Scene(scene)));
    }
    let at = stands(at);
    if let Place::Placement(..) | Place::Within(..) = at {
        let parts = on(motion(project, moves(at))).flat_map(|(_, layer)| &layer.mask);
        for part in parts.cloned().chain([String::new()]) {
            to.extend([false, true].map(|turn| Grain {
                at,
                part: part.clone(),
                turn,
            }));
        }
    }
}

/// The layers of the take that counts, those that are on, each with the way to it.
fn on(motion: Option<&Motion>) -> impl Iterator<Item = (Vec<Step>, &Layer)> {
    let take = motion.and_then(|motion| motion.hand_layer().0);
    let all = motion.into_iter().flat_map(super::layers);
    let all = all.filter(move |(at, _, layer)| Some(*at) == take && layer.on);
    all.map(|(_, to, layer)| (to, layer))
}

fn arrows(project: &Project, from: &Grain, holds: &mut Option<Holds>) -> Vec<Arrow> {
    match from.at {
        at if !project.has(at) => Vec::new(),
        // Nobody has to look at everything for what has nothing in it.
        Place::Entity(id) if project.within.is_empty() && !project.is_group(id) => Vec::new(),
        Place::Placement(..) | Place::Within(..) => stand(project, from),
        Place::Entity(_) | Place::Scene(_) | Place::Film(_) => {
            let holds = holds.get_or_insert_with(|| what_holds(project));
            let all = holds.get(&from.at).map_or(&[][..], Vec::as_slice);
            let all = all.iter().map(|(to, at, path, how)| Arrow {
                to: Grain::of(*to),
                during: ALWAYS,
                says: Some((*at, path.clone(), how)),
            });
            all.collect()
        }
        _ => Vec::new(),
    }
}

/// What a placement needs.
fn stand(project: &Project, from: &Grain) -> Vec<Arrow> {
    let mut all = Vec::new();
    let Some(is) = placed(project, from.at) else {
        return all;
    };
    let beside = |id: PlacementId| match from.at {
        Place::Within(group, _) => Place::Within(group, id),
        Place::Placement(scene, _) => Place::Placement(scene, id),
        at => at,
    };
    let to = |at, part: &Option<String>, turn| Grain {
        at,
        part: part.clone().unwrap_or_default(),
        turn,
    };
    let during = ALWAYS;
    if from.part.is_empty()
        && let Some(parent) = &is.parent
    {
        // Where it is follows from how the other one is turned too.
        for turn in [false, true].into_iter().filter(|turn| *turn || !from.turn) {
            let path = way(&[], "parent.placement", &[]);
            all.push(Arrow {
                to: to(beside(parent.placement), &parent.part, turn),
                during,
                says: Some((from.at, path, "goes along with")),
            });
        }
    }
    if !from.part.is_empty() && !from.turn {
        let (to, says) = (Grain::of(from.at), None);
        all.push(Arrow { to, during, says });
    }
    let at = moves(from.at);
    type During = Option<[kino_math::Time; 2]>;
    let mut needs = |path: Vec<Step>, during: During, target: &Target, turn: bool| {
        let Some(id) = target.placement else { return };
        let during = during.map_or(ALWAYS, |range| is.clock.during(range));
        if during[0] >= during[1] {
            return;
        }
        let how = if from.turn { "looks at" } else { "follows" };
        let inner = target.inside.last();
        let inner = inner.and_then(|id| Some(Place::Within(project.within.get(id)?.0, *id)));
        let outer = (beside(id), inner.map_or(&target.part, |_| &None));
        for (is, part) in [Some(outer), inner.map(|at| (at, &target.part))]
            .into_iter()
            .flatten()
        {
            all.push(Arrow {
                to: to(is, part, turn),
                during,
                says: Some((at, path.clone(), how)),
            });
        }
    };
    for (to, layer) in on(motion(project, at)) {
        let mask = &layer.mask;
        if !mask.contains(&from.part) && !(mask.is_empty() && from.part.is_empty()) {
            continue;
        }
        if let Some(facing) = layer.facing.as_ref().filter(|_| from.turn) {
            if let Some(look) = &facing.at {
                needs(
                    way(&to, "facing.at.target.placement", &[]),
                    None,
                    &look.target,
                    false,
                );
            }
            for (i, span) in facing.spans.iter().enumerate() {
                if let Some(look) = &span.at {
                    let path = way(&to, "facing.spans.#.at.target.placement", &[i]);
                    needs(path, Some(span.range), &look.target, false);
                }
            }
        }
        let rig = layer
            .rig
            .as_ref()
            .filter(|rig| from.turn && rig.is_on("head"));
        for (i, part) in rig.iter().flat_map(|rig| &rig.head).enumerate() {
            if let Some(look) = &part.at {
                // What is calculated first does not change with the time.
                let path = way(&to, "rig.head.#.at.target.placement", &[i]);
                needs(path, None, &look.target, false);
            }
        }
        if let Some(position) = layer.position.as_ref().filter(|_| !from.turn) {
            // What is calculated first does not change with the time. One that comes late also
            // looks at moments before it begins.
            let mut all = Vec::new();
            if let Some(follow) = &position.follow {
                let path = way(&to, "position.follow.target.placement", &[]);
                all.push((path, follow));
            }
            for (i, span) in position.spans.iter().enumerate() {
                if let Some(follow) = &span.follow {
                    let path = way(&to, "position.spans.#.follow.target.placement", &[i]);
                    all.push((path, follow));
                }
            }
            for (path, follow) in all {
                // Behind something is somewhere else when that turns.
                for turn in [false, true] {
                    if !turn || !follow.side.is_empty() {
                        needs(path.clone(), None, &follow.target, turn);
                    }
                }
            }
        }
    }
    all
}

fn what_holds(project: &Project) -> Holds {
    let mut all = Holds::new();
    let mut add = |to: Place, at: Place, path: Vec<Step>, how| {
        all.entry(home(at)).or_default().push((to, at, path, how));
    };
    for (id, entity) in &project.entities {
        for (name, scene) in entity.scenes() {
            let (to, at) = (Place::Scene(scene), Place::Entity(*id));
            add(to, at, scene_of(name).to_vec(), "is made of");
        }
    }
    for (id, (scene, is)) in &project.placements {
        if is_group(project, *id) {
            let (to, at) = (Place::Entity(is.entity), Place::Placement(*scene, *id));
            add(to, at, vec![field("entity")], "has inside it");
        }
    }
    for (id, (group, is)) in &project.within {
        let (to, at) = (Place::Entity(is.entity), Place::Within(*group, *id));
        add(to, at, vec![field("entity")], "has inside it");
    }
    for (id, film) in &project.films {
        if let Some(is) = &film.based_on {
            let path = way(&[], "basedOn.film", &[]);
            add(Place::Film(is.film), Place::Film(*id), path, "is made of");
        }
    }
    for (id, (film, shot)) in &project.shots {
        let at = Place::Shot(*film, *id);
        if let Some(to) = shot.content.film {
            add(Place::Film(to), at, way(&[], "content.film", &[]), "shows");
        }
        for (i, layer) in shot.layers.iter().enumerate() {
            if let Some(to) = layer.what.film {
                let path = way(&[], "layers.#.what.film", &[i]);
                add(Place::Film(to), at, path, "shows");
            }
        }
    }
    for (id, (home, row)) in &project.rows {
        if let (Home::Film(_), Row::Title(title)) = (home, row)
            && let Some(to) = title.what.film
        {
            let at = Place::Row(*home, *id);
            add(Place::Film(to), at, way(&[], "what.film", &[]), "shows");
        }
    }
    all
}

/// A way around, and everything that is on any.
pub struct Knot<'a> {
    around: Vec<(&'a Grain, &'a Arrow)>,
    all: BTreeSet<Place>,
}

impl Knot<'_> {
    pub fn broken(self, rule: Rule, name: &dyn Fn(&Grain) -> String, fix: &str) -> Option<Broken> {
        let mut said = self.around.iter().filter_map(|(from, arrow)| {
            let (at, path, how) = arrow.says.as_ref()?;
            Some((*from, *at, path, how, &arrow.to))
        });
        let (from, at, path, how, to) = said.next()?;
        let mut names = format!("{} \u{2192} {}", name(from), name(to));
        let mut say = format!("{} {how} {}", name(from), name(to));
        for (_, _, _, how, to) in said {
            names += &format!(" \u{2192} {}", name(to));
            say += &format!(", which {how} {}", name(to));
        }
        let say = format!("{names} wait for each other: {say}");
        // Whoever follows something waits for it at every moment.
        let fix = if say.contains(" follows ") {
            "take one of these out"
        } else {
            fix
        };
        let mut with: Vec<Place> = self.around.iter().map(|(from, _)| from.at).collect();
        with.dedup();
        if with.len() > 1 && with.first() == with.last() {
            with.pop();
        }
        let knot = self.all.into_iter().collect();
        let broken = Broken::new(rule, at, path.clone(), say, fix);
        Some(Broken {
            with,
            knot,
            ..broken
        })
    }
}

/// Everything in the graph that needs itself at some moment. Of each knot the first moment
/// counts, and there the shortest way around from the first grain on.
pub fn knots(graph: &Graph) -> Vec<Knot<'_>> {
    let grains: Vec<&Grain> = graph.keys().collect();
    let numbers: BTreeMap<&Grain, usize> = kino_math::map(grains.iter().copied().zip(0..));
    let arrows: Vec<Vec<(usize, &Arrow)>> = graph
        .values()
        .map(|all| {
            let mut all: Vec<_> = all
                .iter()
                .map(|arrow| (numbers[&arrow.to], arrow))
                .collect();
            kino_math::sort_by(&mut all, |a, b| a.0.cmp(&b.0));
            all
        })
        .collect();
    let whole: Vec<Vec<usize>> = arrows
        .iter()
        .map(|all| all.iter().map(|(to, _)| *to).collect())
        .collect();
    let mut knots = Vec::new();
    for group in together(&whole) {
        let here: BTreeMap<usize, usize> = kino_math::map(group.iter().copied().zip(0..));
        let inside: Vec<Vec<(usize, &Arrow)>> = group
            .iter()
            .map(|from| {
                let all = arrows[*from].iter();
                all.filter_map(|(to, arrow)| Some((*here.get(to)?, *arrow)))
                    .collect()
            })
            .collect();
        let begins = inside.iter().flatten().map(|(_, arrow)| arrow.during[0]);
        let (mut all, mut around) = (BTreeSet::new(), None);
        // When there is a way around, all of it is still there when its last piece begins.
        for time in kino_math::set::<i64>(begins) {
            let is = |arrow: &Arrow| arrow.during[0] <= time && time < arrow.during[1];
            let now: Vec<Vec<usize>> = inside
                .iter()
                .map(|all| {
                    all.iter()
                        .filter(|(_, is_)| is(is_))
                        .map(|(to, _)| *to)
                        .collect()
                })
                .collect();
            for knot in together(&now) {
                around = around.or_else(|| {
                    let way = shortest(&inside, knot[0], &is)?;
                    let way = way
                        .into_iter()
                        .map(|(from, arrow)| (grains[group[from]], arrow));
                    Some(way.collect())
                });
                all.extend(knot.into_iter().map(|one| grains[group[one]].at));
            }
        }
        knots.extend(around.map(|around| Knot { around, all }));
    }
    // What goes along with something needs where that is and how it is turned: that is one way
    // around and not two.
    let with = Index::of(knots.iter().map(|knot| &knot.all));
    let same = |i: usize, other: usize| {
        let (own, all) = (&knots[i].all, &knots[other].all);
        let less = own.len() < all.len() || (own.len() == all.len() && other < i);
        less && own.is_subset(all)
    };
    let twice = knots.iter().enumerate().map(|(i, knot)| {
        let first = knot.all.first().into_iter();
        first
            .flat_map(|at| with.get(*at))
            .any(|other| same(i, other))
    });
    let twice: Vec<bool> = twice.collect();
    let mut twice = twice.into_iter();
    knots.retain(|_| !twice.next().unwrap_or_default());
    knots
}

/// The shortest way from one back to itself.
fn shortest<'a>(
    arrows: &[Vec<(usize, &'a Arrow)>],
    from: usize,
    is: &dyn Fn(&Arrow) -> bool,
) -> Option<Vec<(usize, &'a Arrow)>> {
    let mut before: Vec<Option<(usize, &Arrow)>> = vec![None; arrows.len()];
    let mut open = VecDeque::from([from]);
    while let Some(at) = open.pop_front() {
        for (to, arrow) in arrows[at].iter().filter(|(_, arrow)| is(arrow)) {
            if before[*to].is_none() {
                before[*to] = Some((at, arrow));
                open.push_back(*to);
            }
        }
        if before[from].is_some() {
            break;
        }
    }
    let mut way = Vec::new();
    let mut at = from;
    loop {
        let (one, arrow) = before[at]?;
        way.push((one, arrow));
        at = one;
        if at == from {
            way.reverse();
            return Some(way);
        }
    }
}

/// The groups in which everything leads to everything (Tarjan). It never calls itself, because
/// a file from somebody else can have a very long chain.
fn together(next: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const NEW: usize = usize::MAX;
    let (mut seen, mut low) = (vec![NEW; next.len()], vec![0; next.len()]);
    let (mut row, mut on) = (Vec::new(), vec![false; next.len()]);
    let (mut count, mut all) = (0, Vec::new());
    for first in 0..next.len() {
        let mut open = Vec::new();
        if seen[first] == NEW {
            open.push((first, 0));
        }
        while let Some((at, turn)) = open.pop() {
            if turn == 0 {
                (seen[at], low[at], on[at]) = (count, count, true);
                count += 1;
                row.push(at);
            } else {
                // It comes back from the one before.
                let to = next[at][turn - 1];
                if on[to] {
                    low[at] = low[at].min(low[to]);
                }
            }
            if let Some(to) = next[at].get(turn) {
                open.push((at, turn + 1));
                if seen[*to] == NEW {
                    open.push((*to, 0));
                }
                continue;
            }
            if low[at] == seen[at] {
                let from = row.iter().rposition(|one| *one == at).unwrap_or(0);
                let mut group = row.split_off(from);
                group.iter().for_each(|one| on[*one] = false);
                if group.len() > 1 || next[at].contains(&at) {
                    kino_math::sort_by(&mut group, Ord::cmp);
                    all.push(group);
                }
            }
        }
    }
    kino_math::sort_by(&mut all, Ord::cmp);
    all
}

/// What lies in itself inside one record. It stops nothing, because nothing reads it yet.
pub fn inside(project: &Project, at: Place, parts: bool, out: &mut Vec<Broken>) {
    nested(project, at, parts, &mut |all, path| {
        for i in around(all) {
            let say = format!("in {}, {} lies in itself", project.call(at), all[i].0);
            let fix = "let it lie in something else, or in nothing";
            let broken = Broken::new(Rule::Cycle, at, path(i), say, fix);
            let knot = vec![at];
            out.push(Broken { knot, ..broken });
        }
    });
}

/// What something is called in its list, and in what it lies there.
type Lies = (String, Option<String>);
/// The way to where one of them says so.
type Way<'a> = &'a dyn Fn(usize) -> Vec<Step>;

/// Every list of a record in which one can lie in another, the parts of an entity only with
/// `parts`.
pub fn nested(project: &Project, at: Place, parts: bool, look: &mut dyn FnMut(&[Lies], Way<'_>)) {
    fn lies(id: impl ToString, to: Option<impl ToString>) -> Lies {
        (id.to_string(), to.map(|to| to.to_string()))
    }
    let mut look = |all: Vec<Lies>, path: Way<'_>| {
        if all.iter().any(|(_, to)| to.is_some()) {
            look(&all, path);
        }
    };
    match at {
        Place::Entity(id) if let Some(entity) = project.entities.get(&id) => {
            // There can be thousands, so nothing is written down when none has a parent.
            if parts && entity.parts.values().any(|part| part.parent.is_some()) {
                let names: Vec<&String> = entity.parts.keys().collect();
                let parts = entity.parts.iter().map(|(name, part)| {
                    let parent = part.parent.as_ref().map(|name| format!("{name:?}"));
                    lies(format!("{name:?}"), parent)
                });
                look(parts.collect(), &|i| {
                    let name = Step::Name(names[i].as_str().into());
                    vec![field("parts"), name, field("parent")]
                });
            }
            for (slot, material) in entity.materials.iter() {
                let to = [field("materials"), Step::Name(slot.as_str().into())];
                let layers = material.layers.iter().map(|one| lies(one.id, one.r#in));
                look(layers.collect(), &|i| way(&to, "layers.#.in", &[i]));
                for (n, layer) in material.layers.iter().enumerate() {
                    let all = layer.mask.iter().map(|one| lies(one.id, one.r#in));
                    look(all.collect(), &|i| way(&to, "layers.#.mask.#.in", &[n, i]));
                }
            }
        }
        Place::Film(id) if let Some(film) = project.films.get(&id) => {
            let all = film.audio.buses.iter().map(|one| lies(one.id, one.to));
            look(all.collect(), &|i| way(&[], "audio.buses.#.to", &[i]));
        }
        Place::Shot(_, id) if let Some((_, shot)) = project.shots.get(&id) => {
            let all = shot.layers.iter().map(|one| lies(one.id, one.inside));
            look(all.collect(), &|i| way(&[], "layers.#.inside", &[i]));
        }
        _ => {}
    }
}

/// One of each round of those that lie in each other.
fn around(all: &[Lies]) -> Vec<usize> {
    let numbers: BTreeMap<&String, usize> =
        kino_math::map(all.iter().zip(0..).map(|((id, _), i)| (id, i)));
    let (mut seen, mut found) = (vec![usize::MAX; all.len()], Vec::new());
    for first in 0..all.len() {
        let mut next = Some(first);
        while let Some(at) = next {
            if seen[at] != usize::MAX {
                found.extend((seen[at] == first).then_some(at));
                break;
            }
            seen[at] = first;
            next = all[at].1.as_ref().and_then(|to| numbers.get(to).copied());
        }
    }
    found
}
