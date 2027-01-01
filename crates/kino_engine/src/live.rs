//! What is heard while a film plays: small pieces of it from anywhere, at any speed, as it is now.

use std::collections::BTreeMap;
use std::ops::Range;

use kino_frame::Heard;

use crate::sounds::{Files, SoundFile, checked, near};

/// Mixes what is heard while a film plays. It has its own copy of all that matters for that, so
/// it goes on while the engine is busy, and gets another one whenever something of it changes.
pub struct LiveSounds {
    heard: Heard,
    files: Files,
    /// How many bytes the files may have together. Those that nobody needed for the longest time
    /// are forgotten first.
    room: usize,
    /// When each of them was needed last.
    needed: BTreeMap<String, u64>,
    count: u64,
    /// The mixed samples of the film out of which others are made.
    mixed: Vec<[f32; 2]>,
}

/// So close to a whole sample it is one.
const WHOLE: f64 = 1e-6;

impl LiveSounds {
    /// `list` is what [`SoundFile::write`] gave, and the files may have so much `room` in the
    /// memory. `None` when it is something else.
    #[must_use]
    pub fn new(list: &[u8], room: usize) -> Option<Self> {
        Some(Self {
            heard: SoundFile::read(list)?.heard,
            files: Files::default(),
            room,
            needed: BTreeMap::new(),
            count: 0,
            mixed: Vec::new(),
        })
    }

    /// The film as it is now. The files stay. `false` when it is no such list.
    pub fn set(&mut self, list: &[u8]) -> bool {
        let is = SoundFile::read(list);
        let is_one = is.is_some();
        if let Some(is) = is {
            self.heard = is.heard;
        }
        is_one
    }

    /// The hashes of the files without which the samples from `from` to `to` cannot be mixed.
    pub fn needed(&mut self, from: f64, to: f64) -> Vec<String> {
        let part = from.min(to).floor() as i64..from.max(to).ceil() as i64 + 1;
        self.count += 1;
        let mut left = Vec::new();
        for hash in near(&self.heard, &part) {
            self.needed.insert(hash.clone(), self.count);
            if !self.files.all.contains_key(&hash) {
                left.push(hash);
            }
        }
        left
    }

    /// The file with this hash, or `None` when there is none. One that is wrong is silent.
    pub fn give(&mut self, hash: &str, bytes: Option<Vec<u8>>) {
        self.put(hash, checked(hash, bytes));
    }

    #[cfg(test)]
    pub(crate) fn has(&self, hash: &str) -> bool {
        self.files.all.contains_key(hash)
    }

    /// The same without a look at what the file is called.
    pub(crate) fn put(&mut self, hash: &str, bytes: Result<Vec<u8>, String>) {
        self.files.put(hash, bytes, self.heard.rate);
        while self.room < self.bytes() {
            let all = self.files.all.keys();
            let since = |hash: &String| self.needed.get(hash).copied().unwrap_or_default();
            let Some(oldest) = all.min_by_key(|hash| since(hash)).cloned() else {
                return;
            };
            // What is needed right now stays, however large it is.
            if since(&oldest) == self.count {
                return;
            }
            self.files.all.remove(&oldest);
        }
    }

    fn bytes(&self) -> usize {
        let all = self.files.all.values();
        all.map(|one| one.as_ref().map_or(0, |(_, bytes)| bytes.len()))
            .sum()
    }

    /// What is heard from the sample `first` of the film on, when every sample is `step` further
    /// than the one before. With 1 it is what a file of the film has, to the last bit. With more
    /// than that the samples in between are not lost but in the mean, below 1 there are some in
    /// between, and below 0 it goes back.
    pub fn mix(&mut self, first: f64, step: f64, to: &mut [[f32; 2]]) {
        let whole = first.round();
        if step == 1.0 && (first - whole).abs() < WHOLE {
            return self.film(whole as i64, to);
        }
        let end = first + step * to.len() as f64;
        let part = self.part(first.min(end), first.max(end));
        let mut mixed = std::mem::take(&mut self.mixed);
        mixed.resize((part.end - part.start) as usize, [0.0; 2]);
        self.film(part.start, &mut mixed);
        for (n, to) in to.iter_mut().enumerate() {
            let at = first + step * n as f64 - part.start as f64;
            *to = if step.abs() > 1.0 {
                mean(&mixed, at.min(at + step), at.max(at + step))
            } else {
                between(&mixed, at)
            };
        }
        self.mixed = mixed;
    }

    /// The film as it is. Before its beginning and after its end it is silent, whatever its sounds do.
    fn film(&self, first: i64, to: &mut [[f32; 2]]) {
        let many = to.len() as i64;
        let [from, end] = [0, self.heard.length].map(|at| (at - first).clamp(0, many) as usize);
        to[..from].fill([0.0; 2]);
        to[end.max(from)..].fill([0.0; 2]);
        if from < end {
            self.files
                .mix(&self.heard, first + from as i64, &mut to[from..end]);
        }
    }

    /// All samples that are needed between these two.
    fn part(&self, from: f64, to: f64) -> Range<i64> {
        from.floor() as i64..to.ceil() as i64 + 2
    }
}

fn mean(all: &[[f32; 2]], from: f64, to: f64) -> [f32; 2] {
    let first = from.round() as usize;
    let these = &all[first..(to.round() as usize).clamp(first + 1, all.len())];
    let mut sum = [0.0; 2];
    for [left, right] in these {
        sum[0] += left;
        sum[1] += right;
    }
    sum.map(|sum| sum / these.len() as f32)
}

fn between(all: &[[f32; 2]], at: f64) -> [f32; 2] {
    let before = at.floor();
    let (far, before) = ((at - before) as f32, before as usize);
    let (a, b) = (all[before], all[before + 1]);
    [0, 1].map(|side| a[side] + (b[side] - a[side]) * far)
}
