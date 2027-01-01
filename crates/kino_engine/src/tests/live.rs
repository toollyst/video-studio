//! What is heard while a film plays is what a file of it has.

use kino_audio::Depth;
use kino_document::FilmId;
use kino_document::Project;

use super::here::Dice;
use super::sound::{RATE, noise, world};
use crate::live::LiveSounds;
use crate::sounds::{SoundFile, checked};

fn list_of(project: &Project, film: FilmId) -> SoundFile {
    SoundFile::made(project, film, None, (RATE, Depth::Float), true).unwrap()
}

/// The whole film at once, as numbers with a point.
fn whole(mut sound: SoundFile, file: &[u8]) -> Vec<[f32; 2]> {
    let mut bytes = Vec::new();
    loop {
        for hash in sound.needed() {
            sound.put(&hash, Ok(file.to_vec()));
        }
        if !sound.next(&mut bytes) {
            break;
        }
    }
    let number = |at: usize| f32::from_le_bytes(*bytes[at..].first_chunk().unwrap());
    let all = (0..bytes.len() / 8).map(|n| [number(n * 8), number(n * 8 + 4)]);
    all.collect()
}

/// Everything that it needs between these two is this file.
fn fill(live: &mut LiveSounds, from: f64, to: f64, file: &[u8]) {
    for hash in live.needed(from, to) {
        live.put(&hash, Ok(file.to_vec()));
    }
}

#[test]
fn what_plays_is_what_the_file_has() {
    let mut dice = Dice(7);
    let (project, film) = world(&mut dice, 30);
    // With another rate every sample of the file is made out of many.
    for rate in [RATE, 44_100] {
        let file = noise(25, rate);
        let all = whole(list_of(&project, film), &file);
        let list = list_of(&project, film).write();
        let mut live = LiveSounds::new(&list, usize::MAX).unwrap();
        for _ in 0..60 {
            let first = dice.below(all.len() - 6000);
            let mut piece = vec![[9.0; 2]; 1 + dice.below(6000)];
            fill(&mut live, first as f64, (first + piece.len()) as f64, &file);
            live.mix(first as f64, 1.0, &mut piece);
            assert!(piece == all[first..first + piece.len()], "{rate}, {first}");
        }
    }
}

#[test]
fn it_goes_faster_slower_and_back() {
    let mut dice = Dice(8);
    let (project, film) = world(&mut dice, 10);
    let file = noise(25, RATE);
    let all = whole(list_of(&project, film), &file);
    let mut live = LiveSounds::new(&list_of(&project, film).write(), usize::MAX).unwrap();
    fill(&mut live, 0.0, all.len() as f64, &file);
    let mut mix = |first: f64, step: f64| {
        let mut to = vec![[9.0; 2]; 500];
        live.mix(first, step, &mut to);
        to
    };
    let first = 5 * 48_000;
    let mean = |n: usize| [0, 1].map(|side| (all[n][side] + all[n + 1][side]) / 2.0);
    for (n, is) in mix(first as f64, 2.0).into_iter().enumerate() {
        assert_eq!(is, mean(first + n * 2));
    }
    for (n, is) in mix(first as f64, -2.0).into_iter().enumerate() {
        assert_eq!(is, mean(first - n * 2 - 2));
    }
    for (n, is) in mix(first as f64, 0.5).into_iter().enumerate() {
        let right = if n % 2 == 0 {
            all[first + n / 2]
        } else {
            mean(first + n / 2)
        };
        for side in 0..2 {
            assert!((is[side] - right[side]).abs() < 1e-6);
        }
    }
    for (n, is) in mix(first as f64, -1.0).into_iter().enumerate() {
        assert_eq!(is, all[first - n]);
    }
    // In which pieces somebody asks for it does not matter.
    let one = mix(1000.0, 3.0);
    let two = mix(1000.0 + 3.0 * 200.0, 3.0);
    assert!(one[200..] == two[..300]);
    // Before the film there is nothing, and nobody falls.
    assert!(mix(-9000.0, 1.7) == vec![[0.0; 2]; 500]);
    mix(all.len() as f64 - 100.0, -7.3);
    mix(all.len() as f64 + 1e6, 0.1);
}

/// Another list is the film as it is then, and files are only given once as long as there is room.
#[test]
fn another_list_counts_at_once() {
    let mut dice = Dice(9);
    let (mut project, film) = world(&mut dice, 10);
    let file = noise(25, RATE);
    let mut live = LiveSounds::new(&list_of(&project, film).write(), usize::MAX).unwrap();
    fill(&mut live, 0.0, 60.0 * 48_000.0, &file);
    let tracks = &mut project.films.get_mut(&film).unwrap().audio.tracks;
    tracks[0].on = false;
    let all = whole(list_of(&project, film), &file);
    assert!(live.set(&list_of(&project, film).write()));
    assert!(!live.set(b"something else"));
    assert!(live.needed(0.0, 60.0 * 48_000.0).is_empty());
    let mut piece = vec![[9.0; 2]; 48_000];
    live.mix(48_000.0, 1.0, &mut piece);
    assert!(piece == all[48_000..96_000]);
}

#[test]
fn files_that_nobody_needs_make_room() {
    let mut dice = Dice(10);
    let (project, film) = world(&mut dice, 0);
    let file = noise(1, RATE);
    let sound = list_of(&project, film);
    let hashes = sound.files();
    let mut live = LiveSounds::new(&sound.write(), file.len() + 100).unwrap();
    // One that has not come is asked for again, and one that is wrong or gone is not.
    let end = 60.0 * 48_000.0;
    let needed = live.needed(0.0, end);
    assert_eq!(needed, hashes);
    assert_eq!(live.needed(0.0, end), hashes);
    live.give(&hashes[0], None);
    live.give(&hashes[0], Some(b"wrong".to_vec()));
    assert_eq!(live.needed(0.0, end), hashes[1..]);
    assert!(checked(&hashes[0], Some(b"wrong".to_vec())).is_err());
    // What is needed now stays although it is too much, and goes when something else is.
    live.put("one", Ok(file.clone()));
    live.put(&hashes[0], Ok(file.clone()));
    assert!(live.has(&hashes[0]) && !live.has("one"));
}
