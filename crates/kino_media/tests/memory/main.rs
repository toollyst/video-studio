//! How much memory a file can make somebody take who only reads its first bytes.

#![allow(clippy::unwrap_used, unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use kino_media::{NoPicture, about_picture, read_picture};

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

const JPEG: &[u8] = include_bytes!("../../../../tests/pictures/small/progressive-444.jpg");
const WEBP: &[u8] = include_bytes!("../../../../tests/pictures/small/lossy-p3.webp");
const PNG: &[u8] = include_bytes!("../../../../tests/pictures/small/deep.png");

/// Each says that it is as large as its format can say, or 100,000 points wide and high.
#[test]
fn a_file_that_says_it_is_huge_takes_no_memory() {
    let mut png = PNG.to_vec();
    png[16..24].copy_from_slice([100_000_u32.to_be_bytes(); 2].as_flattened());
    let crc = png[12..29].iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
        })
    });
    png[29..33].copy_from_slice(&(!crc).to_be_bytes());
    let mut jpeg = JPEG.to_vec();
    let frame = jpeg.windows(2).position(|two| two == [0xff, 0xc2]).unwrap();
    jpeg[frame + 5..frame + 9].fill(0xff);
    let mut webp = WEBP.to_vec();
    assert_eq!(&webp[12..16], b"VP8X");
    webp[24..30].copy_from_slice(&[0x9f, 0x86, 1, 0x9f, 0x86, 1]);
    // Every side is fine here, and all together are too much.
    let mut deep = PNG.to_vec();
    deep[16..24].copy_from_slice([16_384_u32.to_be_bytes(); 2].as_flattened());
    let crc = deep[12..29].iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
        })
    });
    deep[29..33].copy_from_slice(&(!crc).to_be_bytes());
    for (file, says) in [
        (png, "100000 × 100000"),
        (jpeg, "65535 × 65535"),
        (webp, "100000 × 100000"),
        (deep, "16384 × 16384"),
    ] {
        MOST.store(0, Relaxed);
        let before = NOW.load(Relaxed);
        let (about, read) = (about_picture(&file), read_picture(&file));
        let took = MOST.load(Relaxed) - before;
        for no in [about.unwrap_err(), read.unwrap_err()] {
            assert!(
                matches!(&no, NoPicture::Large(why) if why.contains(says)),
                "{no:?}"
            );
        }
        assert!(took < 1 << 20, "{took} bytes for {says}");
    }
}

/// Whatever is broken in it, a file is a picture or it is refused.
#[test]
fn a_damaged_file_is_refused_or_read() {
    let mut dice = 0x9e37_79b9_u32;
    let mut roll = |below: usize| {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (dice >> 8) as usize % below
    };
    let files = std::fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/pictures/small"
    ));
    let mut files: Vec<_> = files.unwrap().map(|file| file.unwrap().path()).collect();
    files.sort_unstable();
    let files: Vec<_> = files
        .iter()
        .map(|path| std::fs::read(path).unwrap())
        .collect();
    let mut refused = 0;
    for file in &files {
        assert_eq!(about_picture(file).unwrap().size, [48, 37]);
        read_picture(file).unwrap();
        for _ in 0..100 {
            let mut broken = file.clone();
            for _ in 0..=roll(8) {
                let at = roll(broken.len());
                broken[at] = roll(256) as u8;
            }
            if roll(4) == 0 {
                broken.truncate(roll(file.len()));
            }
            _ = about_picture(&broken);
            refused += u32::from(read_picture(&broken).is_err());
        }
    }
    assert!((100..500).contains(&refused), "{refused}");
    // The same with 12 bits.
    let mut twelve = JPEG.to_vec();
    let frame = twelve
        .windows(2)
        .position(|two| two == [0xff, 0xc2])
        .unwrap();
    twelve[frame + 4] = 12;
    let no = about_picture(&twelve).unwrap_err();
    assert!(
        matches!(&no, NoPicture::Bad(why) if why.contains("12 bits")),
        "{no:?}"
    );
}
