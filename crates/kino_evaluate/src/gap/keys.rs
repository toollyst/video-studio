//! Time put between keys, or taken out between them.

use kino_document::{Field, Is, Json, Key, Keyed};
use kino_math::Time;

use super::{BRIEF, Comes, Gap, far, later};
use crate::layers::keys::{as_they_go, cut, in_turn, is_read};

/// What sort of value one is that stands in a file, when nobody says it.
fn sort_of(json: &Json) -> Option<Keyed> {
    match &json.is {
        Is::Number(_) => Some(Keyed::Number),
        Is::Bool(_) => Some(Keyed::Switch),
        Is::List(all) => Some(Keyed::Numbers(all.len())),
        Is::Object(_) => Some(Keyed::Color),
        _ => None,
    }
}

impl Gap {
    /// Gives keys other moments. Up to the gap the value is what it was at every moment. Says
    /// whether it jumps there, because there is no time left between two values.
    pub fn keys(&self, keys: &mut Vec<Key<Json>>) -> bool {
        let was = keys.clone();
        let jumps = self.try_keys(keys);
        if jumps {
            *keys = was;
            self.that_jumps().try_keys(keys);
        }
        jumps
    }

    fn try_keys(&self, keys: &mut Vec<Key<Json>>) -> bool {
        *keys = in_turn(keys).into_iter().cloned().collect();
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
            return false;
        };
        let begins = self.begins();
        let amidst = far(first.t, begins) > BRIEF && far(begins, last.t) > BRIEF;
        // What nobody can read still gets another moment.
        let keyed = sort_of(&first.v).filter(|keyed| keys.iter().all(|key| is_read(*keyed, key)));
        let count = keys.len();
        let cut = keyed
            .filter(|_| amidst)
            .map(|keyed| cut(keys, keyed, begins, BRIEF.unsigned_abs()));
        let made = cut.filter(|_| keys.len() > count);
        if let Some(keyed) = keyed {
            // The next one that stays gets another one before it, and goes on as it did.
            let to = match self {
                Self::In { t, .. } => later(*t, 2 * BRIEF),
                Self::Out { to, .. } => *to,
            };
            let next = keys.iter().position(|key| far(to, key.t) >= -BRIEF);
            if let Some(next) = next {
                as_they_go(keys, keyed, next.saturating_sub(1)..=next);
            }
        }
        let all: Vec<_> = keys.iter().map(|key| [key.t; 2]).collect();
        let (all, mut jumps) = (self.of_all(&all), false);
        let mut new: Vec<Key<Json>> = Vec::with_capacity(keys.len());
        let mut is_made = false;
        for ((at, mut key), comes) in keys.drain(..).enumerate().zip(all) {
            let Comes::There([t, _]) = comes else {
                continue;
            };
            key.t = t;
            let waits = new.len() > 1 && new[new.len() - 2].shape == "step";
            let close = new.last_mut().filter(|last| far(last.t, t) <= BRIEF);
            if let Some(last) = close.filter(|_| matches!(self, Self::Out { .. })) {
                if last.v.write() == key.v.write() {
                    (last.shape, last.out) = (key.shape, key.out);
                    continue;
                }
                if is_made && waits {
                    // Up to here it waited for its next value, and that comes now.
                    new.pop();
                } else {
                    (last.shape, last.out) = ("step".into(), None);
                    key.t = later(last.t, BRIEF + 1);
                    jumps = true;
                }
            }
            is_made = made == Some(at);
            new.push(key);
        }
        *keys = new;
        jumps
    }

    /// From when until when something is that lasts for a while. `None` when nothing is left.
    #[must_use]
    pub fn during(&self, [from, to]: [Time; 2]) -> Option<[Time; 2]> {
        let is = [self.at(from), self.at(to)];
        (is[0] < is[1] || from >= to).then_some(is)
    }
}

#[cfg(test)]
mod tests {
    use kino_math::FLICKS_PER_SECOND;

    use super::*;
    use crate::layers::keys::keys_at;
    use crate::tests::Dice;

    const MS: i64 = FLICKS_PER_SECOND / 1000;

    fn time(ms: i64) -> Time {
        Time::from_flicks(ms * MS)
    }

    fn any_keys(dice: &mut Dice) -> Vec<Key<Json>> {
        let mut t = dice.below(1000) as i64;
        let count = 1 + dice.below(6);
        let all = (0..count).map(|_| {
            t += 100 + dice.below(1500) as i64;
            let shape = ["auto", "auto", "line", "step", "jump"][dice.below(5) as usize];
            Key {
                t: time(t),
                v: (dice.below(100) as f64 / 10.0).write(),
                shape: shape.into(),
                ..Key::default()
            }
        });
        all.collect()
    }

    fn at(keys: &[Key<Json>], t: i64) -> f64 {
        let is = keys_at(keys, Keyed::Number, time(t), true).unwrap();
        is.to().unwrap()
    }

    fn more(t: i64, long: i64) -> Gap {
        Gap::In {
            t: time(t),
            long: time(long),
        }
    }

    fn less(from: i64, to: i64) -> Gap {
        Gap::out(time(from), time(to))
    }

    #[test]
    fn what_goes_on_later_is_as_it_was_and_taken_out_again_all_is() {
        let mut dice = Dice(51);
        for number in 0..3000 {
            let was = any_keys(&mut dice);
            let ends = [0, was.len() - 1].map(|at| was[at].t.flicks() / MS);
            let mut t = ends[0] - 200 + dice.below((ends[1] - ends[0] + 400) as u64) as i64;
            if number % 3 == 0 {
                t = was[dice.below(was.len() as u64) as usize].t.flicks() / MS;
            }
            let long = 1 + dice.below(3000) as i64;
            let mut longer = was.clone();
            assert!(!more(t, long).keys(&mut longer));
            let next = was.iter().map(|key| key.t.flicks() / MS).find(|is| *is > t);
            let mut again = longer.clone();
            assert!(!less(t, t + long).keys(&mut again), "{number}: {was:?}");
            for m in (ends[0] - 300..ends[1] + 300).step_by(7).chain([t]) {
                let is = at(&was, m);
                let off = |keys: &[Key<Json>], m| (at(keys, m) - is).abs();
                assert!(
                    off(&again, m) < 1e-5,
                    "{number} at {m}: {was:?}\n{longer:?}\n{again:?}"
                );
                if m <= t {
                    assert!(
                        off(&longer, m) < 1e-5,
                        "{number} at {m}, {t}: {was:?}\n{longer:?}"
                    );
                } else if next.is_none_or(|next| m >= next) {
                    assert!(
                        off(&longer, m + long) < 1e-5,
                        "{number} at {m}, {t}: {was:?}\n{longer:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn up_to_what_is_taken_out_and_behind_the_next_key_all_is_as_it_was() {
        let mut dice = Dice(52);
        let mut jumped = 0;
        for number in 0..3000 {
            let was = any_keys(&mut dice);
            let ends = [0, was.len() - 1].map(|at| was[at].t.flicks() / MS);
            let mut any = || match dice.below(3) {
                0 => was[dice.below(was.len() as u64) as usize].t.flicks() / MS,
                _ => ends[0] - 200 + dice.below((ends[1] - ends[0] + 400) as u64) as i64,
            };
            let (a, b) = (any(), any());
            let (from, to) = (a.min(b), a.max(b) + i64::from(a == b));
            let mut is = was.clone();
            let jumps = less(from, to).keys(&mut is);
            jumped += usize::from(jumps);
            // It takes a millisecond to jump.
            let from_then = if jumps { from - 1 } else { from };
            assert!(
                is.windows(2).all(|two| far(two[0].t, two[1].t) > 0),
                "{is:?}"
            );
            let next = was
                .iter()
                .map(|key| key.t.flicks() / MS)
                .find(|is| *is >= to);
            for m in (ends[0] - 300..ends[1] + 300).step_by(7) {
                let comes = match next {
                    _ if m < from_then => m,
                    Some(next) if m < next => continue,
                    None if m < to => continue,
                    _ => m - (to - from),
                };
                let off = (at(&is, comes) - at(&was, m)).abs();
                assert!(off < 1e-5, "{number} at {m}, {from} {to}: {was:?}\n{is:?}");
            }
        }
        assert!(jumped > 100, "{jumped}");
    }
}
