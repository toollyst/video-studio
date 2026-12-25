//! Tables of records, by id or by name.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::collections::btree_map;
use std::fmt;
use std::ops::Index;

/// Like a `BTreeMap`, which has the values themselves in it and is therefore there again for
/// every type of them. This one only knows where they are. To the compiler all of these with the
/// same sort of key look the same, and it keeps one of them.
#[derive(Clone, PartialEq)]
pub struct Kept<K, V>(BTreeMap<K, Box<V>>);

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Kept<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[allow(missing_docs)]
impl<K: Ord, V> Kept<K, V> {
    #[must_use]
    pub fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.0.get(key).map(|one| &**one)
    }

    pub fn get_mut<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        self.0.get_mut(key).map(|one| &mut **one)
    }

    #[must_use]
    pub fn contains_key<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.0.contains_key(key)
    }

    /// In the place of one that is there.
    pub fn insert(&mut self, key: K, value: V) {
        self.0.insert(key, Box::new(value));
    }

    pub fn remove<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        self.0.remove(key).map(|one| *one)
    }

    pub fn entry(&mut self, key: K) -> Entry<'_, K, V> {
        Entry(self.0.entry(key))
    }

    pub fn retain(&mut self, mut stays: impl FnMut(&K, &mut V) -> bool) {
        self.0.retain(|key, one| stays(key, one));
    }
}

#[allow(missing_docs)]
impl<K, V> Kept<K, V> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    #[must_use]
    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter(self.0.iter())
    }

    pub fn keys(&self) -> btree_map::Keys<'_, K, Box<V>> {
        self.0.keys()
    }

    #[must_use]
    pub fn values(&self) -> Values<'_, K, V> {
        Values(self.0.values())
    }

    pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
        ValuesMut(self.0.values_mut())
    }
}

/// One that is there or not.
pub struct Entry<'a, K, V>(btree_map::Entry<'a, K, Box<V>>);

#[allow(missing_docs)]
impl<'a, K: Ord, V> Entry<'a, K, V> {
    pub fn or_default(self) -> &'a mut V
    where
        V: Default,
    {
        self.0.or_default()
    }

    pub fn or_insert_with(self, new: impl FnOnce() -> V) -> &'a mut V {
        self.0.or_insert_with(|| Box::new(new()))
    }
}

/// The ways through a table, in the order of the keys. They have names of their own because one
/// that has none counts as used until its end.
macro_rules! ways {
    ($($way:ident ($one:pat) -> $item:ty { $is:expr })*) => { $(
        #[allow(missing_docs, missing_debug_implementations)]
        pub struct $way<'a, K, V>(btree_map::$way<'a, K, Box<V>>);

        impl<'a, K, V> Iterator for $way<'a, K, V> {
            type Item = $item;
            fn next(&mut self) -> Option<Self::Item> {
                self.0.next().map(|$one| $is)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.0.size_hint()
            }
        }
        impl<K, V> DoubleEndedIterator for $way<'_, K, V> {
            fn next_back(&mut self) -> Option<Self::Item> {
                self.0.next_back().map(|$one| $is)
            }
        }
        impl<K, V> ExactSizeIterator for $way<'_, K, V> {}
    )* };
}
impl<K, V> Clone for Values<'_, K, V> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
ways! {
    Iter((key, one)) -> (&'a K, &'a V) { (key, &**one) }
    Values(one) -> &'a V { &**one }
    ValuesMut(one) -> &'a mut V { &mut **one }
}

impl<'a, K, V> IntoIterator for &'a Kept<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = Iter<'a, K, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for Kept<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(all: I) -> Self {
        let mut kept = Self::default();
        all.into_iter().for_each(|(key, one)| kept.insert(key, one));
        kept
    }
}

impl<K: Ord + Borrow<Q>, V, Q: Ord + ?Sized> Index<&Q> for Kept<K, V> {
    type Output = V;
    fn index(&self, key: &Q) -> &V {
        &self.0[key]
    }
}
