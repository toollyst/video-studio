use std::collections::VecDeque;

/// So many of the last pieces count.
const LAST: usize = 10;
/// With fewer it only would be a guess.
const FIRST: usize = 3;

/// How long the rest of some work takes, going by the last pieces of it.
#[derive(Clone, Debug, Default)]
pub struct Pace(VecDeque<f64>);

impl Pace {
    /// One more piece is done. It took so many milliseconds.
    pub fn took(&mut self, ms: f64) {
        if self.0.len() == LAST {
            self.0.pop_front();
        }
        self.0.push_back(ms);
    }

    /// How many seconds so many more pieces take. `None` until a few are done.
    #[must_use]
    pub fn left(&self, pieces: f64) -> Option<f64> {
        let known = self.0.len();
        let each = || self.0.iter().sum::<f64>() / known as f64;
        (known >= FIRST).then(|| each() * pieces / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_by_what_happened_last() {
        let mut pace = Pace::default();
        for known in [None, None, Some(5.0)] {
            pace.took(100.0);
            assert_eq!(pace.left(50.0), known);
        }
        for _ in 0..10 {
            pace.took(200.0);
        }
        assert_eq!(pace.left(50.0), Some(10.0));
        assert_eq!(pace.left(0.0), Some(0.0));
    }
}
