//! A table with names that lies in one piece.

use std::collections::BTreeMap;

/// What each name stands for, by the order of the names. Does what a [`BTreeMap`] does, but takes
/// only as much memory as there is in it: that one has room for eleven from the first on, and most
/// things have one part and one material, which are large. To put one between thousands of others
/// moves those, and one at the end or many at once do not.
#[derive(Clone, Debug, PartialEq)]
pub struct ByName<T>(Vec<(String, T)>);

impl<T> Default for ByName<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> ByName<T> {
    /// Where it is, or where it would be.
    fn at(&self, name: &str) -> Result<usize, usize> {
        // Whoever reads or makes many goes on at the end.
        match self.0.last() {
            Some((last, _)) if last.as_str() < name => Err(self.0.len()),
            _ => self.0.binary_search_by(|(is, _)| is.as_str().cmp(name)),
        }
    }

    /// How many there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether there is one with this name.
    #[must_use]
    pub fn contains_key(&self, name: &str) -> bool {
        self.at(name).is_ok()
    }

    /// The one with this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&T> {
        self.get_key_value(name).map(|(_, one)| one)
    }

    /// The same with its name.
    #[must_use]
    pub fn get_key_value(&self, name: &str) -> Option<(&String, &T)> {
        let (name, one) = &self.0[self.at(name).ok()?];
        Some((name, one))
    }

    /// The one with this name, to change it.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut T> {
        let at = self.at(name).ok()?;
        Some(&mut self.0[at].1)
    }

    /// The one with this name, which `make` makes when there is none.
    pub fn or_insert_with(&mut self, name: String, make: impl FnOnce() -> T) -> &mut T {
        let at = self
            .at(&name)
            .unwrap_or_else(|at| self.put(at, name, make()));
        &mut self.0[at].1
    }

    /// Puts a new one where [`Self::at`] says that it would be.
    fn put(&mut self, at: usize, name: String, one: T) -> usize {
        // Room for one is enough for most.
        if self.0.is_empty() {
            self.0.reserve_exact(1);
        }
        self.0.insert(at, (name, one));
        at
    }

    /// Puts it there, and gives what had this name before.
    pub fn insert(&mut self, name: String, one: T) -> Option<T> {
        match self.at(&name) {
            Ok(at) => Some(std::mem::replace(&mut self.0[at].1, one)),
            Err(at) => {
                self.put(at, name, one);
                None
            }
        }
    }

    /// Takes it out.
    pub fn remove(&mut self, name: &str) -> Option<T> {
        Some(self.0.remove(self.at(name).ok()?).1)
    }

    /// Takes out all for which `stays` is false.
    pub fn retain(&mut self, mut stays: impl FnMut(&String, &mut T) -> bool) {
        self.0.retain_mut(|(name, one)| stays(name, one));
    }

    /// Takes out all.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// All of them, by the order of their names.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&String, &T)> + DoubleEndedIterator {
        self.0.iter().map(|(name, one)| (name, one))
    }

    /// All of them, to change them.
    pub fn iter_mut(&mut self) -> impl ExactSizeIterator<Item = (&String, &mut T)> {
        self.0.iter_mut().map(|(name, one)| (&*name, one))
    }

    /// Their names.
    pub fn keys(&self) -> impl ExactSizeIterator<Item = &String> + DoubleEndedIterator {
        self.0.iter().map(|(name, _)| name)
    }

    /// All of them without their names.
    pub fn values(&self) -> impl ExactSizeIterator<Item = &T> + DoubleEndedIterator {
        self.0.iter().map(|(_, one)| one)
    }

    /// The same, to change them.
    pub fn values_mut(&mut self) -> impl ExactSizeIterator<Item = &mut T> {
        self.0.iter_mut().map(|(_, one)| one)
    }
}

impl<T> From<BTreeMap<String, T>> for ByName<T> {
    fn from(all: BTreeMap<String, T>) -> Self {
        Self(all.into_iter().collect())
    }
}

impl<T> std::ops::Index<&str> for ByName<T> {
    type Output = T;
    /// Stops the program when there is none, as every index does.
    fn index(&self, name: &str) -> &T {
        &self.0[self.at(name).unwrap_or(usize::MAX)].1
    }
}

impl<'a, T> IntoIterator for &'a ByName<T> {
    type Item = (&'a String, &'a T);
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, (String, T)>,
        fn(&'a (String, T)) -> (&'a String, &'a T),
    >;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().map(|(name, one)| (name, one))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that is done to one of these is done to a table that is known to be right.
    #[test]
    fn it_does_what_the_table_of_the_language_does() {
        let (mut is, mut known) = (ByName::default(), BTreeMap::new());
        let mut n = 7_u64;
        for time in 0..4000 {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let name = format!("n{}", (n >> 40) % 40);
            match (n >> 33) % 5 {
                0 | 1 => assert_eq!(is.insert(name.clone(), time), known.insert(name, time)),
                2 => assert_eq!(is.remove(&name), known.remove(&name)),
                3 => {
                    let one = is.or_insert_with(name.clone(), || time);
                    assert_eq!(one, known.entry(name).or_insert(time));
                }
                _ if time % 50 == 0 => {
                    is.retain(|_, one| *one % 3 != 0);
                    known.retain(|_, one| *one % 3 != 0);
                }
                _ => assert_eq!(is.get_mut(&name), known.get_mut(&name)),
            }
            assert!(is.iter().eq(known.iter()) && is.len() == known.len());
            assert!(is.keys().rev().eq(known.keys().rev()) && is.values().eq(known.values()));
        }
        assert!(known.len() > 10 && is == known.into());
        let mut one = ByName::default();
        one.insert("main".into(), [0.0; 90]);
        assert_eq!(one.0.capacity(), 1);
    }
}
