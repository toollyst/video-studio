//! The formulas a project was made with, each by its number.

use std::collections::BTreeMap;

use crate::field::{Field, Notes, Plain, Read, object};
use crate::json::{Is, Json, Problem};

/// Something that is calculated, and could be in another way.
#[derive(Debug)]
pub struct Way {
    /// What it is called in a file.
    pub name: &'static str,
    /// In Korean and in English.
    pub title: [&'static str; 2],
    /// The one that a new project gets.
    pub new: i64,
    /// All that can be calculated here, from the oldest to the newest.
    pub knows: &'static [i64],
}

const fn first(name: &'static str, title: [&'static str; 2]) -> Way {
    let (new, knows) = (1, &[1]);
    Way {
        name,
        title,
        new,
        knows,
    }
}

/// All of them, in the order of the file. One that is new here needs a new number of `project`.
pub const WAYS: [Way; 7] = [
    first("path", ["길의 모양", "The shape of a path"]),
    Way {
        // A second one that nobody gets, to test how one is changed.
        knows: if cfg!(feature = "trial") {
            &[1, 2]
        } else {
            &[1]
        },
        ..first(
            "progress",
            ["길 위의 빠르기", "How fast it goes along a path"],
        )
    },
    Way {
        // 2 turns around over some metres where a path comes back on itself. 1 does it at once.
        // 3 also shows how something leans that looks where its path goes. With 4 a camera or a
        // light does so too in something that is stretched or mirrored. With 5 what waits for its
        // own time to begin already looks where its path goes then. One whose first point comes
        // before or after that is turned as it stands up to that point.
        new: 5,
        knows: &[1, 2, 3, 4, 5],
        ..first("facing", ["보는 방향", "Where it looks"])
    },
    first("layers", ["층을 더하는 법", "How layers add up"]),
    first("evalOrder", ["계산하는 차례", "The order of calculating"]),
    first("expr", ["식", "Expressions"]),
    Way {
        // 2 cuts the picture out of the middle of the sensor, whatever the ratio of both is. 1
        // always sees all of the width.
        new: 2,
        knows: &[1, 2],
        ..first("lens", ["렌즈와 센서", "Lenses and sensors"])
    },
];

/// Which number of each formula a project is made with. All of them are always written, because
/// a missing one would mean something else in another version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calc(BTreeMap<String, i64>);

impl Default for Calc {
    fn default() -> Self {
        Self(kino_math::map(
            WAYS.iter().map(|way| (way.name.into(), way.new)),
        ))
    }
}

impl Way {
    /// `None` when there is nothing with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        WAYS.iter().find(|way| way.name == name)
    }

    /// The greatest number that can be calculated.
    #[must_use]
    pub fn newest(&self) -> i64 {
        self.knows.last().copied().unwrap_or(self.new)
    }
}

impl Calc {
    /// The number as it is written.
    #[must_use]
    pub fn is(&self, name: &str) -> i64 {
        self.0.get(name).copied().unwrap_or(1)
    }

    /// The number to calculate with: the newest one when that in the file is not known here.
    #[must_use]
    pub fn way(&self, name: &str) -> i64 {
        let is = self.is(name);
        Way::named(name).map_or(is, |way| {
            Some(is)
                .filter(|is| way.knows.contains(is))
                .unwrap_or(way.newest())
        })
    }

    /// The same with another number for one of them.
    #[must_use]
    pub fn with(&self, name: &str, to: i64) -> Self {
        let mut calc = self.clone();
        calc.0.insert(name.into(), to);
        calc
    }

    /// All that a project can have been made with, first what is new.
    #[must_use]
    pub fn every() -> Vec<Self> {
        let mut all = vec![Self::default()];
        for way in &WAYS {
            for at in 0..all.len() {
                for is in way.knows.iter().rev().filter(|is| **is != way.new) {
                    all.push(all[at].with(way.name, *is));
                }
            }
        }
        all
    }

    /// The names of those that have another number in the other one.
    #[must_use]
    pub fn differs(&self, other: &Self) -> Vec<&'static str> {
        let names = WAYS.iter().map(|way| way.name);
        names
            .filter(|name| self.is(name) != other.is(name))
            .collect()
    }

    /// The first one whose number is not known here.
    pub(crate) fn strange(&self) -> Option<(&'static str, i64)> {
        let all = WAYS.iter().map(|way| (way.name, self.is(way.name)));
        all.into_iter().find(|(name, is)| self.way(name) != *is)
    }
}

impl Field for Calc {
    fn read(&mut self, json: Json, _: &mut Notes) -> Read {
        let mut all: BTreeMap<_, _> = WAYS.iter().map(|way| (way.name.to_string(), 1)).collect();
        for (name, json) in object(json)? {
            let is = i64::of(&json.is).filter(|is| *is > 0).ok_or_else(|| {
                let why = "should be a whole number from 1";
                Problem::new(json.line, why).named(&format!("calc.{name}"))
            })?;
            all.insert(name, is);
        }
        self.0 = all;
        Ok(())
    }

    fn write(&self) -> Json {
        let known = WAYS.iter().map(|way| (way.name.into(), self.is(way.name)));
        let others = self.0.iter().filter(|(name, _)| Way::named(name).is_none());
        let all = known.chain(others.map(|(name, is)| (name.clone(), *is)));
        Is::Object(all.map(|(name, is)| (name, is.to().into())).collect()).into()
    }

    #[cfg(test)]
    fn shape(to: &mut crate::shape::Shapes) -> String {
        let names: Vec<_> = WAYS.iter().map(|way| way.name).collect();
        to.by_hand("Calc", &names.join(" "))
    }

    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        for name in WAYS.iter().map(|way| way.name).chain(["another"]) {
            self.0.insert(name.into(), 1 + random.below(9) as i64);
        }
    }
}
