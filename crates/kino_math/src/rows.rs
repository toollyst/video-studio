//! Bringing things into order. The standard library sorts with code of its own for every type,
//! about 5 KB each time, and collects into a map by sorting first. The engine is downloaded, so
//! it sorts numbers of places instead, which is one type.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// Like `collect`. Of two with the same key the later one counts.
pub fn map<K: Ord, V>(all: impl IntoIterator<Item = (K, V)>) -> BTreeMap<K, V> {
    let mut map = BTreeMap::new();
    map.extend(all);
    map
}

/// Like `collect`.
pub fn set<K: Ord>(all: impl IntoIterator<Item = K>) -> BTreeSet<K> {
    let mut set = BTreeSet::new();
    set.extend(all);
    set
}

/// Like the one of a slice: equal ones stay in the order they had.
pub fn sort_by<T>(all: &mut Vec<T>, compare: impl Fn(&T, &T) -> Ordering) {
    let order = sorted(all.len(), &mut |a, b| compare(&all[a], &all[b]));
    let mut from: Vec<Option<T>> = std::mem::take(all).into_iter().map(Some).collect();
    all.extend(order.into_iter().filter_map(|at| from[at].take()));
}

/// The places of so many things, in the order they should have.
#[inline(never)]
fn sorted(count: usize, compare: &mut dyn FnMut(usize, usize) -> Ordering) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by(|a, b| compare(*a, *b));
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_ends_up_where_the_standard_library_puts_it() {
        let mut dice = 1_u64;
        let mut below = |end: u64| {
            dice = dice.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            (dice >> 33) % end
        };
        for _ in 0..10_000 {
            // Few keys and many things, so that most of them are equal to another one.
            let row: Vec<(u64, usize)> = (0..below(60) as usize).map(|n| (below(9), n)).collect();
            let (mut ours, mut theirs) = (row.clone(), row.clone());
            sort_by(&mut ours, |a, b| a.0.cmp(&b.0));
            theirs.sort_by_key(|one| one.0);
            assert_eq!(ours, theirs);
            assert_eq!(map(row.clone()), row.iter().copied().collect());
            assert_eq!(set(row.clone()), row.into_iter().collect());
        }
    }
}
