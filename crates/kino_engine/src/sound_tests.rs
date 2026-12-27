//! One file out of all the sounds of a film, made one piece after another.

use kino_audio::{Depth, wav_head, write_samples};
use kino_document::{Files, FilmId, Project, Row, RowId, SoundId, Value};
use kino_evaluate::{heard_of, sample_at, sounds_of};
use kino_math::Time;

use crate::here_tests::Dice;
use crate::run_file;
use crate::sounds::SoundFile;

const COMMANDS: &str = concat!(
    include_str!("../../../tests/commands/two-shots.txt"),
    include_str!("../../../tests/commands/sounds.txt")
);
const RATE: u32 = 48_000;

/// The two shots, each of them half a minute long, and `more` sounds besides the two.
fn world(dice: &mut Dice, more: u64) -> (Project, FilmId) {
    let files = run_file(&Files::new(), COMMANDS).unwrap().files;
    let mut project = Project::open(&files).unwrap().0;
    for (_, shot) in project.shots.values_mut() {
        shot.length = Time::from_flicks(30 * 705_600_000);
    }
    let rows: Vec<_> = project.rows.values().cloned().collect();
    for n in 0..more {
        let (home, mut row) = rows[n as usize % 2].clone();
        let Row::Sound(sound) = &mut row else {
            panic!()
        };
        let id = SoundId::new(n, [3; 10]);
        sound.id = id;
        sound.anchor.offset = Time::from_flicks(dice.below(60 * 705_600_000) as i64);
        sound.len = Some(Time::from_flicks(dice.below(20 * 705_600_000) as i64));
        project.rows.insert(RowId::Sound(id), (home, row));
    }
    let film = *project.films.keys().next().unwrap();
    (project, film)
}

/// Noise, so that every sample is another one.
fn noise(seconds: usize, rate: u32) -> Vec<u8> {
    let mut dice = Dice(1);
    let count = seconds * rate as usize;
    let all = (0..count * 2).map(|_| dice.below(1 << 20) as f32 / 4e6 - 0.125);
    let mut file = wav_head(count as u64, rate, Depth::TwentyFour);
    write_samples(&all.collect::<Vec<_>>(), Depth::TwentyFour, &mut file);
    file
}

/// Everything after the head of the file, and what is said about it.
fn all_of(mut sound: SoundFile, file: Option<&[u8]>) -> (Vec<u8>, Vec<String>) {
    let mut bytes = Vec::new();
    loop {
        for hash in sound.needed() {
            sound.give(&hash, file.map(<[u8]>::to_vec));
        }
        if !sound.next(&mut bytes) {
            return (bytes, sound.remarks().collect());
        }
    }
}

#[test]
fn a_part_of_a_film_sounds_like_all_of_it() {
    let mut dice = Dice(4);
    let (project, film) = world(&mut dice, 40);
    let file = noise(25, RATE);
    let make = |project: &Project, part| {
        let sound = SoundFile::new(project, film, part, RATE, Depth::TwentyFour).unwrap();
        all_of(sound, Some(&file))
    };
    let (whole, said) = make(&project, [None; 2]);
    assert_eq!((whole.len(), &said[..]), (60 * 48_000 * 6, &[][..]));
    for _ in 0..6 {
        let mut ends = [0; 2].map(|_| Time::from_flicks(dice.below(60 * 705_600_000) as i64));
        ends.sort_unstable();
        let [from, to] = ends.map(|end| sample_at(end, RATE) as usize * 6);
        let (part, _) = make(&project, ends.map(Some));
        assert!(part == whole[from..to], "{ends:?}");
    }
    // Somebody with another memory makes the same.
    let [from, to] = [7, 31].map(|second| Some(Time::from_flicks(second * 705_600_000)));
    let sound = SoundFile::new(&project, film, [from, to], RATE, Depth::TwentyFour).unwrap();
    let list = sound.write();
    let there = SoundFile::read(&list).unwrap();
    assert_eq!((there.pieces(), there.head()), (3, sound.head()));
    assert_eq!(there.files(), sound.files());
    assert!(all_of(there, Some(&file)) == all_of(sound, Some(&file)));
    for end in (0..list.len()).step_by(7) {
        assert!(SoundFile::read(&list[..end]).is_none());
    }

    // In which order the lines of a file stand does not matter.
    let mut files = project.to_files();
    let sounds = files
        .iter_mut()
        .find(|(name, _)| name.ends_with("audio.jsonl"));
    let text = sounds.unwrap().1;
    let mut lines: Vec<_> = str::from_utf8(text).unwrap().lines().collect();
    lines[1..].reverse();
    *text = lines.join("\n").into_bytes();
    let turned = Project::open(&files).unwrap().0;
    assert!(make(&turned, [None; 2]).0 == whole);
}

#[test]
fn what_cannot_be_heard_is_said_once() {
    let (project, film) = world(&mut Dice(4), 0);
    let make = |file: Option<&[u8]>| {
        let sound = SoundFile::new(&project, film, [None; 2], RATE, Depth::Sixteen).unwrap();
        all_of(sound, file)
    };
    let slow = noise(1, 44_100);
    for (file, why) in [
        (None, ".wav is missing"),
        (Some(&b"RIFF no sound"[..]), "it"),
        (Some(&slow[..]), "44100 samples in a second"),
    ] {
        let (bytes, said) = make(file);
        assert!(bytes.iter().all(|byte| *byte == 0) && bytes.len() == 60 * 48_000 * 4);
        assert!(
            said.len() == 2 && said.iter().all(|say| say.contains(why)),
            "{said:?}"
        );
    }
}

/// `cargo nextest run -p kino_engine --release --run-ignored only --no-capture many_sounds`
#[test]
#[ignore = "takes time, and only says something without debug checks"]
#[allow(clippy::disallowed_methods)]
fn many_sounds() {
    use std::time::Instant;

    let mut dice = Dice(9);
    let (mut project, film) = world(&mut dice, 20_000);
    for how in ["half of them change", "all stay the same"] {
        let start = Instant::now();
        let all = sounds_of(&project, film, false).unwrap();
        let listed = start.elapsed();
        let count = heard_of(&project, film, RATE, &all).unwrap().sounds.len();
        println!(
            "{count} sounds, {how}: {listed:?}, to mix them {:?}",
            start.elapsed()
        );
        for (_, row) in project.rows.values_mut() {
            let Row::Sound(sound) = row else { panic!() };
            sound.gain = Value::Fixed(-1.0);
        }
    }

    let (mut project, film) = world(&mut dice, 254);
    for (_, row) in project.rows.values_mut() {
        let Row::Sound(sound) = row else { panic!() };
        sound.anchor.offset = Time::default();
        sound.len = None;
    }
    let file = noise(61, RATE);
    let start = Instant::now();
    let sound = SoundFile::new(&project, film, [None; 2], RATE, Depth::TwentyFour).unwrap();
    let (bytes, _) = all_of(sound, Some(&file));
    println!(
        "{} s with 256 sounds at once: {:?}",
        bytes.len() / 288_000,
        start.elapsed()
    );
}
