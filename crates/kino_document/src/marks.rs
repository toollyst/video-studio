//! What changed in a project since somebody looked at it last.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::change::Place;
use crate::files::Project;
use crate::rules::Breaks;

/// No two changes in the whole program have the same number, also not of two copies of one
/// project. So whoever knows a number knows what the project was then.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// A hand that drags something changes and takes back much more often than anybody looks.
const MOST: usize = 16_384;

/// The last changes, each with its number. Without a record, it is what is broken that changed.
#[derive(Clone, Debug)]
pub(crate) struct Marks {
    /// What the project had before those.
    first: u64,
    all: VecDeque<(u64, Option<Place>)>,
}

impl Default for Marks {
    fn default() -> Self {
        let (first, all) = (NEXT.fetch_add(1, Ordering::Relaxed), VecDeque::new());
        Self { first, all }
    }
}

/// It is no part of what a project is.
impl PartialEq for Marks {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Marks {
    pub fn add(&mut self, what: Option<Place>) {
        if self.all.len() == MOST
            && let Some((number, _)) = self.all.pop_front()
        {
            self.first = number;
        }
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        self.all.push_back((number, what));
    }
}

impl Project {
    /// The number of what it is now. It is another one after every change that goes through
    /// [`Project::apply`], [`Project::change`] or the rules.
    #[must_use]
    pub fn number(&self) -> u64 {
        let last = self.marks.all.back();
        last.map_or(self.marks.first, |(number, _)| *number)
    }

    /// The records that changed since it had this number, or `None` in their place when it is
    /// what is broken. Nobody knows that any more, or it was never this project, when there is
    /// no answer.
    #[must_use]
    pub fn since(&self, number: u64) -> Option<impl Iterator<Item = Option<Place>>> {
        let all = &self.marks.all;
        let from = all.partition_point(|(is, _)| *is <= number);
        let known = match from.checked_sub(1) {
            Some(at) => all[at].0,
            None => self.marks.first,
        };
        (known == number).then(|| all.range(from..).map(|(_, what)| *what))
    }

    /// What is broken in it. Only [`Project::check`] and [`Project::check_changed`] find that.
    #[must_use]
    pub fn broken(&self) -> &Breaks {
        &self.broken
    }

    /// Puts back what was broken when the records were what they are again.
    pub fn set_broken(&mut self, broken: Breaks) {
        if self.broken != broken {
            self.broken = broken;
            self.marks.add(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{Change, Step};
    use crate::field::Field;

    #[test]
    fn it_knows_what_changed_since_a_number_and_only_its_own() {
        let mut project = Project::default();
        let set = |project: &mut Project, name: &str| {
            let (at, path) = (Place::Project, vec![Step::Field("name")]);
            let to = Some(name.to_string().write());
            project.apply(Change::Set { at, path, to }).unwrap();
        };
        let count = |project: &Project, number| project.since(number).map(Iterator::count);
        let begin = project.number();
        assert_eq!(count(&project, begin), Some(0));
        let mut other = project.clone();
        set(&mut project, "a");
        set(&mut other, "b");
        let (one, two) = (project.number(), other.number());
        assert_eq!(count(&project, begin), Some(1));
        assert_eq!((count(&project, two), count(&other, one)), (None, None));
        assert_eq!(count(&Project::default(), begin), None);
        for _ in 0..MOST {
            set(&mut project, "c");
        }
        assert_eq!(count(&project, begin), None);
        assert_eq!(count(&project, one), Some(MOST));
        let last = project.number();
        project.check();
        assert_eq!(project.number(), last);
    }
}
