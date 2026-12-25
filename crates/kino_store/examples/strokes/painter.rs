//! Somebody who paints on a model with very many points. The tests use this too.

use std::ops::Range;

use kino_commands::{Envelope, History};
use kino_document::{Data, DataId, Field, Piece, Project, Swap};
use kino_store::{Disk, Parts, Store, cut};

pub type Done<T = ()> = Result<T, String>;

const NAMES: [&str; 2] = [
    "da_01kdvdna01e008000000000001",
    "da_01kdvdna01e008000000000002",
];

/// Mixes the bits of a number (SplitMix64).
pub fn mix(n: u64) -> u64 {
    let x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A hilly field with so many points: some of the bytes, beginning at a point.
pub fn points(from: usize, to: usize) -> Vec<u8> {
    let point = |i: usize| {
        let (x, z) = ((i % 1000) as f32 * 0.01, (i / 1000) as f32 * 0.01);
        let rough = mix(i as u64) as u16;
        [x, x * z * 0.3 % 0.7 + f32::from(rough) * 1e-7, z]
    };
    let all = (from..to).flat_map(point);
    all.flat_map(f32::to_le_bytes).collect()
}

/// The numbers of the three points of triangles.
pub fn triangles(from: usize, to: usize) -> Vec<u8> {
    let of = |i: usize| {
        let a = (i / 2) as u32;
        [a + (i % 2) as u32, a + 1000, a + 1 + 1000 * (i % 2) as u32]
    };
    (from..to).flat_map(of).flat_map(u32::to_le_bytes).collect()
}

/// Moves a hundredth of the points, those that stand around one of them, and says which bytes
/// that were. The same number always does the same.
pub fn stroke(points: &mut [u8], number: u64) -> Range<usize> {
    let count = points.len() / 12;
    let many = count.div_ceil(100);
    let from = mix(number) as usize % (count - many + 1);
    let far = (1 + mix(!number) % 1000) as f32 * 1e-5;
    let moved = from * 12..(from + many) * 12;
    let (all, _) = points[moved.clone()].as_chunks_mut::<4>();
    for x in all {
        *x = (f32::from_le_bytes(*x) + far).to_le_bytes();
    }
    moved
}

pub struct Painter<D: Disk> {
    pub store: Store<D>,
    pub project: Project,
    pub history: History,
    pub parts: Parts,
    /// All of them, as whoever paints has them.
    pub points: Vec<u8>,
}

/// Which bytes of all are in each of these.
pub fn ranges(parts: &[Piece]) -> impl Iterator<Item = Range<usize>> {
    parts.iter().scan(0, |at, piece| {
        let from = *at;
        *at += piece.full as usize;
        Some(from..*at)
    })
}

impl<D: Disk> Painter<D> {
    /// Opens what is there, and reads all points.
    pub fn open(disk: D) -> Done<Self> {
        let (store, found) = Store::open(disk, &Project::default()).map_err(|no| no.to_string())?;
        let mut new = Self {
            store,
            project: found.project,
            history: found.history,
            parts: Parts::default(),
            points: Vec::new(),
        };
        if !new.project.data.is_empty() {
            new.points = new.read_all(0)?;
        }
        Ok(new)
    }

    /// Makes the data of a model, a few pieces at a time.
    pub fn make(&mut self, point_count: usize, triangle_count: usize) -> Done {
        type Some = fn(usize, usize) -> Vec<u8>;
        let all = [
            (points as Some, point_count, 12),
            (triangles, triangle_count, 4),
        ];
        for (which, (some, count, word)) in all.into_iter().enumerate() {
            let cuts: Vec<_> = cut(count * 12, 12)?.collect();
            let mut parts: Vec<Piece> = Vec::new();
            for cut in cuts {
                let bytes = some(cut.start / 12, cut.end / 12);
                parts.extend(self.store.put_parts(12, word, &[&bytes])?);
            }
            if count > 0 {
                let (name, parts) = (NAMES[which], line(&parts));
                self.run(
                    "data.create",
                    &format!(
                        r#"{{"id":"{name}","name":"Part {which}","item":12,"word":{word},"parts":{parts}}}"#
                    ),
                )?;
            }
        }
        self.store.close(&self.project)
    }

    /// The points or the triangles.
    pub fn data(&self, which: usize) -> &Data {
        &self.project.data[&DataId::parse(NAMES[which]).unwrap()]
    }

    pub fn read_all(&mut self, which: usize) -> Done<Vec<u8>> {
        let mut all = Vec::new();
        for piece in self.data(which).parts.clone() {
            let bytes = self.parts.get(self.store.disk(), &piece);
            all.extend_from_slice(&bytes.map_err(|no| no.to_string())?);
        }
        Ok(all)
    }

    /// One stroke, which is saved when this comes back. Gives the pieces that it swapped.
    pub fn paint(&mut self) -> Done<Vec<Swap>> {
        let moved = stroke(&mut self.points, self.history.last());
        let data = self.data(0).clone();
        let touched = |cut: &Range<usize>| cut.start < moved.end && moved.start < cut.end;
        let cuts = ranges(&data.parts).enumerate();
        let cuts: Vec<_> = cuts.filter(|(_, cut)| touched(cut)).collect();
        let bytes: Vec<&[u8]> = cuts
            .iter()
            .map(|(_, cut)| &self.points[cut.clone()])
            .collect();
        let new = self.store.put_parts(data.item, data.word as u8, &bytes)?;
        let swaps = cuts.iter().zip(new).map(|((index, _), to)| Swap {
            index: *index as i64,
            from: Some(data.parts[*index].clone()),
            to: Some(to),
            ..Swap::default()
        });
        let swaps: Vec<Swap> = swaps.collect();
        let args = format!(r#"{{"data":"{}","swaps":{}}}"#, data.id, line(&swaps));
        self.run("data.swap", &args)?;
        Ok(swaps)
    }

    /// Goes back or forth, and reads only the pieces that are others now.
    pub fn go(&mut self, name: &str) -> Done {
        let before = self.data(0).parts.clone();
        self.run(name, "{}")?;
        let now = self.data(0).parts.clone();
        for ((was, is), at) in before.iter().zip(&now).zip(ranges(&now)) {
            if was != is {
                let bytes = self.parts.get(self.store.disk(), is);
                let bytes = bytes.map_err(|no| no.to_string())?;
                self.points[at].copy_from_slice(&bytes);
            }
        }
        Ok(())
    }

    pub fn run(&mut self, name: &str, args: &str) -> Done {
        let said = format!(r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#);
        let said = Envelope::read(&said).map_err(|no| no.say)?;
        let done = self.history.run(&mut self.project, said);
        done.map_err(|no| no.say)?;
        self.store.keep(&mut self.history)?;
        self.store.sync()
    }
}

fn line(field: &dyn Field) -> String {
    let mut line = String::new();
    field.write().write_line(&mut line);
    line
}
