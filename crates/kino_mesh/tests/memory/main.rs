//! What a file that is broken can do to whoever reads it, and how much memory it can take.

#![allow(clippy::unwrap_used, unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use kino_mesh::{Bones, Colors, Column, Edge, Groups, Model, Moved, Unreadable, Uv, pieces};

include!("random.rs");

struct Counting;

static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: everything is done by the one of the system.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Relaxed) + layout.size();
        MOST.fetch_max(now, Relaxed);
        // SAFETY: the same promises as of whoever calls.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Relaxed);
        // SAFETY: the same promises as of whoever calls.
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALL: Counting = Counting;

/// Reads it, and gives whether it is fine and how many times the file was needed as memory.
fn read(file: &[u8]) -> (Result<Model, Unreadable>, f64) {
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    let is = Model::read(file);
    let most = MOST.load(Relaxed) - before;
    assert!(
        most < 20 * file.len() + (1 << 20),
        "{most} for {}",
        file.len()
    );
    (is, most as f64 / file.len() as f64)
}

#[test]
fn a_broken_file_does_no_harm() {
    let mut dice = Dice(8);
    let (mut fine, mut wrong) = (0, 0);
    for seed in 0..11_000 {
        let mut file = some_model(seed % 500).write().unwrap();
        let head = u32::from_le_bytes(*file[12..].first_chunk().unwrap());
        if seed >= 10_000 {
            // Something in the head is very long.
            let at = 3 + dice.below(u64::from(head) / 4 - 3) as usize;
            let long = [u32::MAX, 1 << 31, 1 << 24, u32::MAX / 4][dice.below(4) as usize];
            file[at * 4..at * 4 + 4].copy_from_slice(&long.to_le_bytes());
        }
        for _ in 0..if seed < 10_000 { 1 + dice.below(3) } else { 0 } {
            // Half of the time in the head, where it does more.
            let most = [u64::from(head), file.len() as u64][dice.below(2) as usize];
            let at = dice.below(most.min(file.len() as u64)) as usize;
            let byte = dice.next() as u8;
            match dice.below(8) {
                0 => file.truncate(at),
                1 => file.insert(at, byte),
                _ => _ = file.get_mut(at).map(|is| *is = byte),
            }
        }
        let cut = pieces(&file);
        match read(&file).0 {
            Ok(model) => {
                model.check().unwrap();
                assert_eq!(model.draw(0).mesh.triangles.len(), model.triangles());
                // What is not known any more comes at the end now.
                assert!(Model::read(&model.write().unwrap()).unwrap() == model);
                cut.unwrap();
                fine += 1;
            }
            Err(why) => {
                assert!(!why.to_string().is_empty());
                wrong += 1;
            }
        }
    }
    assert!(fine > 1000 && wrong > 5000, "{fine} {wrong}");

    // Whatever takes the most memory for each byte of a file.
    let many = Groups {
        names: vec![String::new(); 100_000],
        ..Groups::default()
    };
    let model = Model {
        groups: vec![many],
        moved: vec![Moved::default(); 50_000],
        others: vec![
            Column {
                sort: 1,
                wide: 1,
                ..Column::default()
            };
            100_000
        ],
        ..Model::default()
    };
    let file = model.write().unwrap();
    let (is, times) = read(&file);
    assert!(is.unwrap() == model);
    assert!(times < 20.0, "{times}");
    for bytes in [&b""[..], b"kinomesh", &file[..19], &[0; 100]] {
        assert!(read(bytes).0.is_err());
    }
}
