//! Which levels of the pictures have a place on the card. What is needed for a picture of a moment
//! is known before it is drawn. When there is no room for all of that the largest ones get
//! coarser, one level after another.

use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::rc::Weak;

use kino_document::{Field, Json};
use kino_frame::{PictureKey, PictureShape};
use kino_render::{Levels, Needs};

use crate::outline::object;

/// So many bytes everything on the card can have. A browser says nothing about how large a card
/// is, and this is what most of them have to spare.
const LIMIT: u64 = 1_500_000_000;

/// Of every picture as much stays as has at most so many points on a side.
const TAIL: u32 = 64;

/// Somebody who needs pictures.
#[derive(Clone, Debug)]
pub(crate) enum Who {
    /// A film on its way into a file, for as long as it is there. It waits until everything is as
    /// fine as it has to be, and nobody takes that away before the frame is drawn.
    Export(Weak<()>),
    /// A picture that is made once.
    Away,
    /// All that is seen on screen. Nothing there waits.
    Screen,
}

impl Who {
    pub(super) fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Export(a), Self::Export(b)) => a.ptr_eq(b),
            (Self::Away, Self::Away) | (Self::Screen, Self::Screen) => true,
            _ => false,
        }
    }

    fn is_there(&self) -> bool {
        !matches!(self, Self::Export(one) if one.strong_count() == 0)
    }
}

/// A picture that can be used.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Known {
    pub shape: PictureShape,
    /// The first of its levels that this card can have.
    pub largest: u32,
}

impl Known {
    /// The level from which on it is always there.
    pub fn tail(&self) -> u32 {
        let small = |level: &u32| self.shape.level(*level).iter().all(|side| *side <= TAIL);
        let level = (self.largest..self.shape.levels()).find(small);
        level.unwrap_or(self.shape.levels() - 1)
    }

    /// What it takes to have it from this level on, more than what is there of it anyway.
    fn costs(&self, level: u32) -> u64 {
        self.shape.bytes_from(level)
            - self
                .shape
                .bytes_from(self.tail())
                .min(self.shape.bytes_from(level))
    }
}

pub(crate) type Album = BTreeMap<PictureKey, Known>;

struct Asked {
    who: Who,
    needs: Needs,
    /// What it gets. `None` as long as others who came first have too much.
    gets: Option<Levels>,
    /// Those that are coarser than they should be.
    coarser: Vec<PictureKey>,
}

/// How many bytes everything has on the card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// The points of shapes.
    pub shapes: u64,
    /// The pictures on surfaces.
    pub pictures: u64,
    /// The pictures that lights see.
    pub shadows: u64,
    /// What the views and other pictures are drawn into, and what they are drawn with.
    pub views: u64,
    /// So much there can be in all.
    pub limit: u64,
}

impl Ledger {
    /// All but the pictures.
    pub(super) fn others(&self) -> u64 {
        self.shapes + self.shadows + self.views
    }

    pub(super) fn write(&self) -> Json {
        let all = [
            ("shapes", self.shapes),
            ("pictures", self.pictures),
            ("shadows", self.shadows),
            ("views", self.views),
            ("limit", self.limit),
        ];
        object(all.map(|(name, bytes)| (name, (bytes as i64).write())))
    }
}

/// Who needs what, those who came first in front.
pub(crate) struct Room {
    limit: u64,
    /// What has a place there that is no picture.
    others: u64,
    asked: Vec<Asked>,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            limit: LIMIT,
            others: 0,
            asked: Vec::new(),
        }
    }
}

impl Room {
    pub fn limit(&self) -> u64 {
        self.limit
    }

    pub fn set_limit(&mut self, limit: u64) {
        self.limit = limit;
    }

    /// How many bytes all pictures can have. It is always the same as long as everything else has
    /// less than a quarter, so that no picture of a film depends on what else is open.
    pub fn for_pictures(&self) -> u64 {
        (self.limit / 4 * 3).min(self.limit.saturating_sub(self.others))
    }

    /// From now on this one needs that, and nothing of what it needed before.
    pub fn ask(&mut self, who: &Who, needs: Needs, others: u64) {
        self.others = others;
        match self.asked.iter_mut().find(|one| one.who.is(who)) {
            Some(one) => one.needs = needs,
            None => self.asked.push(Asked {
                who: who.clone(),
                needs,
                gets: None,
                coarser: Vec::new(),
            }),
        }
    }

    /// Only films on their way into files still need something.
    pub fn leave(&mut self) {
        (self.asked).retain(|one| matches!(one.who, Who::Export(_)));
    }

    /// Finds out what everybody gets.
    pub fn plan(&mut self, album: &Album) {
        self.asked.retain(|one| one.who.is_there());
        let tails = album.values().map(|one| one.shape.bytes_from(one.tail()));
        let room = self.for_pictures().saturating_sub(tails.sum());
        let mut taken = Levels::new();
        let order = |one: &Asked| match one.who {
            Who::Export(_) => 0,
            Who::Away => 1,
            Who::Screen => 2,
        };
        let count = self.asked.len();
        for n in 0..3 * count {
            let (turn, one) = (n / count, &mut self.asked[n % count]);
            if order(one) != turn {
                continue;
            }
            // What is in a file depends on nobody else.
            let alone = matches!(one.who, Who::Export(_));
            let none = Levels::new();
            let (gets, coarser) = fit(&one.needs, album, if alone { &none } else { &taken }, room);
            let mut both = taken.clone();
            for (key, level) in &gets {
                let there = both.entry(*key).or_insert(*level);
                *there = (*level).min(*there);
            }
            let costs = |(key, level): (&PictureKey, &u32)| {
                album.get(key).map_or(0, |known| known.costs(*level))
            };
            let fits = !alone || both.iter().map(costs).sum::<u64>() <= room;
            one.coarser = coarser;
            one.gets = fits.then_some(gets);
            if fits {
                taken = both;
            }
        }
    }

    /// What everybody together gets.
    pub fn taken(&self) -> Levels {
        let mut all = Levels::new();
        for (key, level) in self
            .asked
            .iter()
            .filter_map(|one| one.gets.as_ref())
            .flatten()
        {
            let there = all.entry(*key).or_insert(*level);
            *there = (*level).min(*there);
        }
        all
    }

    fn of(&self, who: &Who) -> Option<&Asked> {
        self.asked.iter().find(|one| one.who.is(who))
    }

    /// What this one gets, when it does not have to wait for others.
    pub fn gets(&self, who: &Who) -> Option<&Levels> {
        self.of(who)?.gets.as_ref()
    }

    /// The pictures of this one for which there is not enough room.
    pub fn coarser(&self, who: &Who) -> &[PictureKey] {
        self.of(who).map_or(&[], |one| &one.coarser)
    }
}

/// The levels that are needed, and those of them that are coarser so that all fit into `room`
/// beside what others have `taken`.
fn fit(needs: &Needs, album: &Album, taken: &Levels, room: u64) -> (Levels, Vec<PictureKey>) {
    let mut all = Levels::new();
    for key in needs.all() {
        let Some(known) = album.get(&key) else {
            continue;
        };
        if let Some(level) = needs.level(key, &known.shape) {
            all.insert(key, level.max(known.largest).min(known.tail()));
        }
    }
    let costs = |key: &PictureKey, level: u32| {
        let known = album[key];
        let there = taken.get(key).map_or(0, |level| known.costs(*level));
        known.costs(level).saturating_sub(there)
    };
    let others = taken
        .iter()
        .map(|(key, level)| album.get(key).map_or(0, |is| is.costs(*level)));
    let room = room.saturating_sub(others.sum());
    let mut largest: BinaryHeap<_> = all
        .iter()
        .map(|(key, level)| (costs(key, *level), *key))
        .collect();
    let mut sum: u64 = largest.iter().map(|(costs, _)| costs).sum();
    let mut coarser = BTreeSet::new();
    while sum > room
        && let Some((was, key)) = largest.pop()
    {
        let Some(level) = all
            .get_mut(&key)
            .filter(|level| **level < album[&key].tail())
        else {
            continue;
        };
        *level += 1;
        let is = costs(&key, *level);
        sum -= was - is;
        largest.push((is, key));
        coarser.insert(key);
    }
    (all, coarser.into_iter().collect())
}
