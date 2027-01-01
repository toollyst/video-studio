//! What never moves is calculated once, and again only when something that it needs changed.
//!
//! Most of a large scene stands still. Nothing here changes an answer: whatever is not certain
//! to stand still counts as moving, which is only slower.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use kino_document::{PlacementId, Project, SceneId};
use kino_frame::Thing;
use kino_math::Time;

use crate::all_in::Outer;
use crate::kept::Kept;
use crate::moves::moves_itself;
use crate::order::{Grain, Order};
use crate::scene::{Given, StillNeeds, shown};
use crate::stand::{Found, Standing, Turned};

/// What is known of a placement before the others are calculated.
#[derive(Clone)]
pub(crate) enum Slot {
    /// It is one of those, at this place among them.
    Here(usize),
    Still(Rc<StillOne>),
    /// Nothing, and nothing that is calculated needs it.
    Moves,
}

/// One that stands still.
pub(crate) struct StillOne {
    pub spot: Result<[f64; 3], String>,
    pub turned: Result<Turned, String>,
}

/// Those of an order that are calculated, and what is known of the others.
#[derive(Default)]
pub(crate) struct Part {
    /// By the numbers of the order.
    pub slots: Vec<Slot>,
    /// The numbers of those that are calculated.
    pub here: Vec<usize>,
    /// What of the order is about those, with their places among them instead of the numbers.
    pub row: Vec<(Grain, bool)>,
}

impl Part {
    /// Everything.
    pub fn all(order: &Order) -> Self {
        let count = order.needs.len();
        Self::of(order, vec![Slot::Moves; count], (0..count).collect())
    }

    #[inline(never)]
    fn of(order: &Order, mut slots: Vec<Slot>, here: Vec<usize>) -> Self {
        for (at, number) in here.iter().enumerate() {
            slots[*number] = Slot::Here(at);
        }
        let row = order.row.iter().filter_map(|(grain, around)| {
            let Slot::Here(number) = slots[grain.number] else {
                return None;
            };
            Some((Grain { number, ..*grain }, *around))
        });
        let row = row.collect();
        Self { slots, here, row }
    }
}

/// A scene without what moves in it.
pub(crate) struct Stills {
    pub order: Rc<Order>,
    /// Which of them move without anything else that does.
    by_itself: Vec<bool>,
    /// Those that move are to be calculated.
    pub part: Part,
    pub numbers: Arc<Vec<PlacementId>>,
    /// What really stands in the scene instead of those: the same, or what has them in it.
    pub outer: Outer,
    pub things: Arc<Vec<Thing>>,
    /// The same with the numbers of `outer`.
    pub seen_things: Arc<Vec<Thing>>,
    pub needs: Arc<StillNeeds>,
    /// All the rest that they give to a moment.
    pub seen: Given,
    /// No thing is further from the origin along any axis.
    pub far: f64,
}

impl Stills {
    /// What was known before stays, except of those that changed and of what needs them.
    pub fn new(
        kept: &mut Kept,
        project: &Project,
        scene: SceneId,
        order: Rc<Order>,
        was: Option<&(Rc<Self>, BTreeSet<PlacementId>)>,
    ) -> Self {
        let has_changed = |id| was.is_none_or(|(_, changed)| changed.contains(&id));
        let mut find = |number: usize| Found::of(project, scene, order.needs[number].0);
        // All of these are in the order of the ids.
        let mut old = was.iter().flat_map(|(was, _)| was.each()).peekable();
        let mut there = project.placements.iter().peekable();
        let (mut by_itself, mut slots) = (Vec::new(), Vec::new());
        let none = Part::default();
        let (of, now) = ((project, scene), Time::default());
        // A few at a time that need nothing of the others, right after they were looked at: to
        // come back to ten thousand of them takes as long as to calculate them.
        let mut alone = Standing::new(kept, of, (&order, &none), now, &mut find);
        let mut few: Vec<usize> = Vec::new();
        // Which ones are to be calculated again, and with them all that needs them.
        let mut again = Vec::new();
        let mut seen = Given::default();
        for (number, (id, needs)) in order.needs.iter().enumerate() {
            while old.next_if(|(one, ..)| one < id).is_some() {}
            let one = old.next_if(|(one, ..)| one == id);
            let (moves, slot, changed) = match one.filter(|_| !has_changed(*id)) {
                // What moved may stand still now.
                Some((_, moves, slot)) => {
                    let is_known = matches!(slot, Slot::Still(_));
                    (moves, slot, !is_known)
                }
                None => {
                    while there.next_if(|(one, _)| *one < id).is_some() {}
                    let is = there.next_if(|(one, _)| *one == id).map(|(_, is)| is);
                    let found = Found::with(project, scene, *id, is);
                    let moves = moves_itself(&found);
                    #[cfg(test)]
                    let moves = moves || kept.all_move;
                    if !moves && needs.ids().next().is_none() {
                        alone.add(found);
                        few.push(number);
                    }
                    (moves, Slot::Moves, true)
                }
            };
            again.push(changed);
            by_itself.push(moves);
            slots.push(slot);
            if few.len() == 64 || number + 1 == order.needs.len() {
                alone.find_added(kept);
                let known = keep(kept, &mut alone, &few, &mut seen);
                for (number, is) in few.drain(..).zip(known) {
                    slots[number] = is;
                }
            }
        }

        // What waits for something on a way around can count as being on one too, because of what
        // waits for it in turn. So all that is on one is always among them.
        for (grain, is_around) in &order.row {
            again[grain.number] |= is_around;
        }
        let mut after = vec![Vec::new(); slots.len()];
        for (number, (_, needs)) in order.needs.iter().enumerate() {
            for id in needs.ids() {
                match order.number(id) {
                    Some(first) => after[first].push(number),
                    // It may have been there before.
                    None => again[number] |= has_changed(id),
                }
            }
        }
        let moves = spread(&after, by_itself.clone());
        let again = spread(&after, again);
        for (number, slot) in slots.iter_mut().enumerate() {
            // What needs nothing is known by now.
            if again[number] && order.needs[number].1.ids().next().is_some() {
                *slot = Slot::Moves;
            }
        }

        let is_new = |number: &usize| !moves[*number] && matches!(slots[*number], Slot::Moves);
        let new = (0..slots.len()).filter(is_new).collect();
        let part = Part::of(&order, slots, new);
        let mut standing = Standing::new(kept, of, (&order, &part), now, &mut find);
        let known = keep(kept, &mut standing, &part.here, &mut seen);
        let Part {
            mut slots, here, ..
        } = part;
        for (number, is) in here.into_iter().zip(known) {
            slots[number] = is;
        }

        if let Some((was, _)) = was {
            let stays = |number: &usize| !again[*number] && !moves[*number];
            seen.take_over(was, |id| order.number(id).filter(stays));
        }
        let mut things = std::mem::take(&mut seen.things);
        if !things.is_sorted_by_key(|thing| thing.number) {
            kino_math::sort_by(&mut things, |a, b| a.number.cmp(&b.number));
        }
        let at = things.iter().flat_map(|thing| thing.place.at);
        let far = at.fold(0.0, |far: f64, x| far.max(x.abs()));
        let ids = order.needs.iter().map(|(id, _)| *id);
        let numbers = was.map(|(was, _)| Arc::clone(&was.numbers));
        let numbers = numbers.filter(|was| was.iter().copied().eq(ids.clone()));
        let numbers = numbers.unwrap_or_else(|| Arc::new(ids.collect()));
        let same = was.filter(|(was, _)| Arc::ptr_eq(&was.numbers, &numbers));
        let outer = same.map(|(was, _)| was.outer.clone());
        let outer = outer.unwrap_or_else(|| kept.outer(&numbers));
        let things = Arc::new(things);
        let here = (0..slots.len()).filter(|number| moves[*number]);
        Self {
            by_itself,
            part: Part::of(&order, slots, here.collect()),
            numbers,
            seen_things: outer.seen_kept(&things),
            outer,
            things,
            needs: Arc::new(std::mem::take(&mut seen.needs)),
            seen,
            far,
            order,
        }
    }

    /// Everything in it: its id, whether it moves by itself, and what is known of it.
    fn each(&self) -> impl Iterator<Item = (PlacementId, bool, Slot)> {
        let all = self.order.needs.iter().zip(&self.by_itself);
        let all = all.zip(&self.part.slots);
        all.map(|(((id, _), moves), slot)| match slot {
            Slot::Still(is) => (*id, *moves, Slot::Still(Rc::clone(is))),
            Slot::Here(_) | Slot::Moves => (*id, *moves, Slot::Moves),
        })
    }
}

/// All that is calculated there and has these numbers, and what there is to see of it.
fn keep(
    _kept: &mut Kept,
    standing: &mut Standing,
    numbers: &[usize],
    seen: &mut Given,
) -> Vec<Slot> {
    #[cfg(test)]
    (_kept.stills_made += numbers.len());
    for (at, number) in numbers.iter().enumerate() {
        let id = standing.id(*number);
        seen.add(*number, id, shown(standing, at));
    }
    let known = standing.known();
    let known = known.map(|(spot, turned)| Slot::Still(Rc::new(StillOne { spot, turned })));
    known.collect()
}

/// Those that this is so of, and all that need one of them. `after` says what needs each. It never
/// calls itself, because a chain can be very long.
fn spread(after: &[Vec<usize>], mut so: Vec<bool>) -> Vec<bool> {
    let mut open: Vec<usize> = (0..so.len()).filter(|number| so[*number]).collect();
    while let Some(number) = open.pop() {
        for next in &after[number] {
            if !std::mem::replace(&mut so[*next], true) {
                open.push(*next);
            }
        }
    }
    so
}
