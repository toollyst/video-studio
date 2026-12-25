//! Data in pieces: how they are written, what is written for a stroke, and what is left of them
//! when the power goes or somebody changes a file.

use kino_document::{Hash, Piece};

use super::painter::{Painter, points, ranges, stroke};
use super::*;
use crate::parts::{hash, open, press};

fn painter(count: usize) -> Painter<Memory> {
    let mut painter = Painter::open(Memory::default()).unwrap();
    painter.make(count, 0).unwrap();
    Painter::open(painter.store.disk().clone()).unwrap()
}

fn files(painter: &mut Painter<Memory>) -> Files {
    painter.store.disk().clone().into()
}

#[test]
fn a_piece_comes_back_as_it_was_and_nothing_is_torn_apart() {
    let mut dice = Dice(7);
    for item in [1, 12, 131_072, 300_000] {
        for count in [
            0,
            1,
            2,
            300_000 / item as usize + 1,
            900_000 / item as usize,
        ] {
            let len = count * item as usize;
            let cuts: Vec<_> = cut(len, item).unwrap().collect();
            assert_eq!(cuts.iter().map(ExactSizeIterator::len).sum::<usize>(), len);
            assert!(cuts.windows(2).all(|two| two[0].end == two[1].start));
            let size = cuts.first().map_or(0, ExactSizeIterator::len);
            assert!(size <= 256 << 10 || size == item as usize);
            for (at, cut) in cuts.iter().enumerate() {
                assert!(cut.len().is_multiple_of(item as usize));
                assert!(cut.len() == size || at + 1 == cuts.len() && cut.len() < size);
            }
        }
        assert_eq!(cut(item as usize + 1, item).is_err(), item > 1);
    }
    for word in [1, 2, 4, 8, 12, 255] {
        for len in [0, 1, 11, 12, 13, 254, 255, 256, 5000, 70_001] {
            let noise: Vec<u8> = (0..len).map(|_| dice.next() as u8).collect();
            let smooth: Vec<u8> = (0..len).map(|at| (at / 700) as u8).collect();
            for bytes in [noise, smooth] {
                let file = press(&bytes, word);
                assert!(file.len() <= len + 1);
                assert!(open(&file, len as u32).unwrap() == bytes, "{word} {len}");
                // Nobody gets fewer or more than there are.
                assert_eq!(open(&file, len as u32 + 1), Err(Why::Changed));
                assert!(len == 0 || open(&file, len as u32 - 1) == Err(Why::Changed));
            }
        }
    }
    // The same on every computer.
    let file = press(&points(0, 1000), 12);
    let is = "3aaa4683eb0fec7dfceac04da98f86110ab59baa22e54a2764c69908c5ee93b3";
    assert_eq!((hash(&file).to_string().as_str(), file[0]), (is, 1));
    assert!(sum(&file) == is && Hash::parse(is) == Some(hash(&file)));
}

#[test]
fn a_damaged_piece_never_takes_more_room_than_it_should() {
    let mut dice = Dice(3);
    let whole = press(&points(0, 300), 12);
    let mut opened = 0;
    for _ in 0..10_000 {
        let mut file: Vec<u8> = match dice.below(2) {
            0 => (0..dice.below(60)).map(|_| dice.next() as u8).collect(),
            _ => whole.clone(),
        };
        if let Some(kind) = file.first_mut() {
            *kind %= 3;
        }
        for _ in 0..dice.below(3) {
            let at = dice.below(file.len() + 1);
            file.get_mut(at)
                .into_iter()
                .for_each(|byte| *byte = dice.next() as u8);
        }
        let full = [0, 50, 3600, u32::MAX][dice.below(4)];
        if let Ok(bytes) = open(&file, full) {
            assert_eq!(bytes.len(), full as usize);
            opened += 1;
        }
    }
    assert!(opened > 500, "{opened}");
    assert_eq!(open(&[1, 0, 3, 0], 0), Err(Why::Changed));
    assert_eq!(open(&[2, 1, 3, 0], 0), Err(Why::Newer));
    // A megabyte of zeros is a few bytes.
    let bomb = press(&vec![0; 1 << 20], 1);
    assert!(bomb.len() < 9000 && open(&bomb, 10) == Err(Why::Changed));
}

#[test]
fn a_stroke_writes_only_the_pieces_it_touched() {
    let mut painter = painter(500_000);
    painter.store.disk().take_writes();
    for _ in 0..5 {
        let swaps = painter.paint().unwrap();
        let full: usize = swaps
            .iter()
            .map(|swap| swap.to.as_ref().unwrap().full as usize)
            .sum();
        let (mut wrote, mut names) = (0, Vec::new());
        for write in painter.store.disk().take_writes() {
            match write {
                Write::Append { bytes, .. } | Write::Write { bytes, .. } => wrote += bytes.len(),
                Write::Rename { to, .. } => names.push(to),
                _ => {}
            }
        }
        assert!(wrote * 10 <= full * 11, "{wrote} bytes for {full}");
        let new = swaps
            .iter()
            .map(|swap| swap.to.as_ref().unwrap().hash.path());
        assert_eq!(names, new.collect::<Vec<_>>());
    }
    // What is there already is not written again.
    let same = painter.points[..262_140].to_vec();
    painter.store.put_parts(12, 12, &[&same]).unwrap();
    let writes = painter.store.disk().take_writes();
    assert!(
        writes
            .iter()
            .all(|write| matches!(write, Write::Sync { .. })),
        "{writes:?}"
    );
}

#[test]
fn many_strokes_are_taken_back_to_the_last_bit() {
    let mut painter = painter(50_000);
    let mut states = vec![painter.points.clone()];
    for _ in 0..100 {
        painter.paint().unwrap();
        states.push(painter.points.clone());
    }
    for (name, state) in [("history.undo", 0), ("history.redo", 100)] {
        (0..100).for_each(|_| painter.go(name).unwrap());
        assert!(painter.points == states[state], "{name}");
        // What the disk has, without anything that was read before.
        let mut again = Painter::open(Memory::new(files(&mut painter))).unwrap();
        assert!(again.points == states[state] && again.read_all(0).unwrap() == states[state]);
    }
}

#[test]
fn no_stroke_that_was_saved_is_lost_when_the_power_goes() {
    let mut painter = painter(50_000);
    let begin = files(&mut painter);
    painter.store.disk().take_writes();
    let (mut writes, mut saved) = (Vec::new(), Vec::new());
    let mut states = vec![painter.points.clone()];
    for number in 0..3 {
        painter.paint().unwrap();
        states.push(painter.points.clone());
        writes.extend(painter.store.disk().take_writes());
        saved.push(writes.len());
        if number == 1 {
            // The record of the data too, and not only the journal.
            painter.store.close(&painter.project).unwrap();
            writes.extend(painter.store.disk().take_writes());
        }
    }
    let (mut computer, mut dice, mut more) = (Computer::new(&begin), Dice(4), 0);
    for (point, write) in writes.iter().enumerate() {
        for _ in 0..8 {
            let left = computer.clone().cut(write, &mut dice);
            // This reads every piece.
            let painter = Painter::open(Memory::new(left)).unwrap();
            let is = painter.history.last() as usize - 1;
            let saved = saved.partition_point(|writes| *writes <= point);
            assert!(
                (saved..=saved + 1).contains(&is),
                "write {point}: {is}, not {saved}"
            );
            assert!(painter.points == states[is], "write {point}");
            more += is - saved;
        }
        computer.write(write);
    }
    assert!(writes.len() > 30 && more > 0, "{} {more}", writes.len());
}

#[test]
fn a_damaged_piece_is_named_and_the_others_are_read() {
    let mut painter = painter(5 * 21_845);
    let parts = painter.data(0).parts.clone();
    let all = painter.points.clone();
    let mut files = files(&mut painter);
    files.get_mut(&parts[1].hash.path()).unwrap()[700] ^= 1;
    files.remove(&parts[3].hash.path());
    let mut newer = files[&parts[4].hash.path()].clone();
    newer[0] = 9;
    let newer = Piece {
        hash: hash(&newer),
        ..parts[4].clone()
    };
    let mut file = files[&parts[4].hash.path()].clone();
    file[0] = 9;
    files.insert(newer.hash.path(), file);

    let mut life = Life::new(Memory::new(files));
    assert_eq!((life.project.data.len(), parts.len()), (1, 5));
    let disk = life.store.disk().clone();
    let mut kept = Parts::default();
    // Also the second time it is not taken for a good one.
    for _ in 0..2 {
        for (at, (piece, range)) in parts.iter().zip(ranges(&parts)).enumerate() {
            let read = kept.get(&disk, piece);
            let why = match at {
                1 => Why::Changed,
                3 => Why::Missing,
                _ => {
                    assert!(read.unwrap()[..] == all[range], "{at}");
                    continue;
                }
            };
            let no = read.unwrap_err();
            assert!(no.to_string().contains(&piece.hash.to_string()));
            assert_eq!(
                no,
                NoPart {
                    hash: piece.hash,
                    why
                }
            );
        }
    }
    assert_eq!(kept.get(&disk, &newer).unwrap_err().why, Why::Newer);

    // Bringing the same once more makes all of it whole.
    let bytes: Vec<&[u8]> = ranges(&parts).map(|range| &all[range]).collect();
    assert_eq!(life.store.put_parts(12, 12, &bytes), Ok(parts.clone()));
    let disk = life.store.disk().clone();
    for (piece, range) in parts.iter().zip(ranges(&parts)) {
        assert!(kept.get(&disk, piece).unwrap()[..] == all[range]);
    }
}

#[test]
fn only_the_pieces_that_were_read_last_stay_in_memory() {
    let mut store = Life::new(Memory::default()).store;
    let mut kept = Parts::default();
    let pieces: Vec<Piece> = (0..70_u32)
        .map(|n| {
            let bytes = n.to_le_bytes().repeat(1 << 18);
            store.put_parts(4, 4, &[&bytes]).unwrap().remove(0)
        })
        .collect();
    let (full, empty) = (store.disk().clone(), Memory::default());
    kept.get(&full, &pieces[0]).unwrap();
    for piece in &pieces[1..] {
        kept.get(&full, piece).unwrap();
        // Always asked for again.
        kept.get(&empty, &pieces[0]).unwrap();
    }
    let there = |piece: &&Piece| kept.get(&empty, piece).is_ok();
    let there: Vec<&Piece> = pieces.iter().filter(there).collect();
    // 64 of a megabyte: the first one, and the last 63.
    assert_eq!(there.len(), 64);
    assert_eq!((there[0], there[1]), (&pieces[0], &pieces[7]));
}

#[test]
fn where_nothing_may_be_written_no_piece_is() {
    let mut files = two_shots();
    let project = String::from_utf8(files["project.json"].clone()).unwrap();
    let project = project.replace("project/2", "project/99");
    files.insert("project.json".into(), project.into_bytes());
    let mut life = Life::new(Memory::new(files));
    let why = life.store.put_parts(1, 1, &[b"abc"]).unwrap_err();
    assert!(why.contains("a newer version wrote project.json"), "{why}");
    assert!(life.store.disk().take_writes().is_empty());

    let mut life = Life::new(Memory::default());
    for wrong in [&b""[..], b"abcde"] {
        assert!(life.store.put_parts(3, 1, &[b"abc", wrong]).is_err());
    }
    // The project goes on.
    life.run("project.rename", r#"{"name":"A"}"#).unwrap();
}

/// The same as `Memory`, and at some moment it is full.
struct Full(Memory, usize);

impl Disk for Full {
    fn list(&self) -> Result<Listing> {
        self.0.list()
    }
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.0.read(path)
    }
    fn append(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.0.append(path, bytes)
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.1 = self.1.checked_sub(bytes.len()).ok_or("the disk is full")?;
        self.0.write(path, bytes)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        self.0.rename(from, to)
    }
    fn remove(&mut self, path: &str) -> Result<()> {
        self.0.remove(path)
    }
    fn sync(&mut self, path: &str) -> Result<()> {
        self.0.sync(path)
    }
}

#[test]
fn a_piece_that_the_disk_does_not_take_stops_nothing_else() {
    let files = files(&mut painter(50_000));
    let mut painter = Painter::open(Full(Memory::new(files), 1000)).unwrap();
    assert!(painter.paint().unwrap_err().contains("the disk is full"));
    assert_eq!(painter.history.last(), 1);
    painter
        .run("project.rename", r#"{"name":"Later"}"#)
        .unwrap();
    let again = Painter::open(painter.store.disk().0.clone()).unwrap();
    assert_eq!(again.project.settings.name, "Later");
}

#[test]
fn the_same_stroke_always_does_the_same() {
    let (mut one, mut other) = (points(0, 5000), points(0, 5000));
    assert_eq!(stroke(&mut one, 5), stroke(&mut other, 5));
    assert!(one == other && one != points(0, 5000));
}
