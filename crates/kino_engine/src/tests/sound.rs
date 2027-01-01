//! One file out of all the sounds of a film, made one piece after another.

use kino_audio::{Depth, wav_head, write_samples};
use kino_document::{Files, FilmId, Project, Row, RowId, ShotId, SoundId, Value};
use kino_evaluate::{FilmFrames, Parts, ShotFrames, heard_of, sounds_of};
use kino_math::Time;

use crate::run_file;
use crate::sounds::SoundFile;
use crate::tests::here::Dice;

const COMMANDS: &str = concat!(
    include_str!("../../../../tests/commands/two-shots.txt"),
    include_str!("../../../../tests/commands/sounds.txt")
);
pub(super) const RATE: u32 = 48_000;

/// The two shots, each of them half a minute long, and `more` sounds besides the two.
pub(super) fn world(dice: &mut Dice, more: u64) -> (Project, FilmId) {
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
pub(super) fn noise(seconds: usize, rate: u32) -> Vec<u8> {
    let mut dice = Dice(1);
    let count = seconds * rate as usize;
    let all = (0..count * 2).map(|_| dice.below(1 << 20) as f32 / 4e6 - 0.125);
    let mut file = wav_head(count as u64, rate, Depth::TwentyFour);
    write_samples(&all.collect::<Vec<_>>(), Depth::TwentyFour, &mut file);
    file
}

/// Everything after the head of the file, and what is said about it.
pub(super) fn all_of(mut sound: SoundFile, file: Option<&[u8]>) -> (Vec<u8>, Vec<String>) {
    let mut bytes = Vec::new();
    loop {
        for hash in sound.needed() {
            match file {
                Some(file) => sound.put(&hash, Ok(file.to_vec())),
                None => sound.give(&hash, None),
            }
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
    let frames = FilmFrames::of(&project, film).unwrap();
    let make = |project: &Project, part: Option<&Parts>| {
        let sound = SoundFile::new(project, film, part, RATE, Depth::TwentyFour).unwrap();
        all_of(sound, Some(&file))
    };
    let (whole, said) = make(&project, None);
    assert_eq!((whole.len(), &said[..]), (60 * 48_000 * 6, &[][..]));
    for _ in 0..6 {
        let mut ends = [0; 2].map(|_| dice.below(60 * 24) as i64);
        ends.sort_unstable();
        let part = Parts::of(&frames, None, ends[0]..ends[1] + 1).unwrap();
        let [from, to] = [ends[0], ends[1] + 1].map(|frame| frame as usize * 2000 * 6);
        let (part, _) = make(&project, Some(&part));
        assert!(part == whole[from..to], "{ends:?}");
    }
    // Somebody with another memory makes the same.
    let part = Parts::of(&frames, None, 7 * 24..31 * 24).unwrap();
    let sound = SoundFile::new(&project, film, Some(&part), RATE, Depth::TwentyFour).unwrap();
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
    assert!(make(&turned, None).0 == whole);
}

/// A hundred parts of a film whose frames are no whole number of samples: each of them has the
/// samples of its own place in the film, and none comes later in the file than its pictures.
#[test]
fn many_parts_stay_with_their_pictures() {
    let mut dice = Dice(11);
    let (mut project, film) = world(&mut dice, 40);
    project.films.get_mut(&film).unwrap().fps = [24_000, 1001];
    let file = noise(25, RATE);
    let mut frames = FilmFrames::of(&project, film).unwrap();
    // As if it had that many shots.
    let shots = (0..200).map(|n| ShotFrames {
        shot: ShotId::new(n, [1; 10]),
        first: n as i64 * 7,
        frames: 7,
        ..frames.shots[0]
    });
    frames.shots = shots.collect();
    let every_other: Vec<_> = frames.shots.iter().step_by(2).map(|one| one.shot).collect();
    let parts = Parts::of(&frames, Some(&every_other), 0..frames.frames).unwrap();
    assert_eq!((parts.each().len(), parts.frames()), (100, 700));
    let make = |parts: Option<&Parts>| {
        let sound = SoundFile::new(&project, film, parts, RATE, Depth::TwentyFour).unwrap();
        assert_eq!(
            SoundFile::read(&sound.write()).unwrap().left(),
            sound.left()
        );
        all_of(sound, Some(&file)).0
    };
    let (whole, some) = (make(None), make(Some(&parts)));
    let sample = |frame: usize| (frame as f64 * 1001.0 / 24_000.0 * 48_000.0).round() as usize;
    assert_eq!(some.len(), sample(700) * 6);
    for n in 0..100 {
        let [from, to] = [n * 7, (n + 1) * 7].map(sample);
        let there = sample(n * 14);
        assert!(
            some[from * 6..to * 6] == whole[there * 6..][..(to - from) * 6],
            "{n}"
        );
    }
    // The end of a film is as long as its pictures too, wherever it begins.
    frames.shots[0].frames = frames.frames;
    frames.shots.truncate(1);
    for first in frames.frames - 20..frames.frames {
        let end = Parts::of(&frames, None, first..frames.frames).unwrap();
        let long = sample((frames.frames - first) as usize);
        assert_eq!(make(Some(&end)).len(), long * 6, "{first}");
    }
}

#[test]
fn what_cannot_be_heard_is_said_once() {
    let (project, film) = world(&mut Dice(4), 0);
    let make = |file: Option<&[u8]>| {
        let sound = SoundFile::new(&project, film, None, RATE, Depth::Sixteen).unwrap();
        all_of(sound, file)
    };
    for (file, why) in [
        (None, ".* is missing"),
        (Some(&b"RIFF no sound"[..]), "it is no sound"),
    ] {
        let (bytes, said) = make(file);
        assert!(bytes.iter().all(|byte| *byte == 0) && bytes.len() == 60 * 48_000 * 4);
        assert!(
            said.len() == 2 && said.iter().all(|say| say.contains(why)),
            "{said:?}"
        );
    }
}

/// A file with another number of samples in a second begins and ends when the others do, and what
/// is packed goes on from one piece to the next.
#[test]
fn every_kind_of_file_is_heard() {
    let (mut project, film) = world(&mut Dice(4), 0);
    let mut lines = project.rows.values_mut().filter_map(|(_, row)| match row {
        Row::Sound(sound) => Some(sound),
        _ => None,
    });
    // Alone, from right before the second piece on, and as long as its file is.
    let one = lines.next().unwrap();
    one.anchor.to = "film".into();
    one.anchor.offset = Time::from_flicks(705_600_000 * 99 / 10);
    (one.from, one.len, one.gain) = (Time::default(), None, Value::Fixed(0.0));
    (one.fade_in, one.fade_out) = (Time::default(), Time::default());
    lines.for_each(|other| other.len = Some(Time::default()));
    // Those in `tests/sounds` are silent for 3000 samples, and a third of a second long.
    for (file, first, long) in [
        (
            &include_bytes!("../../../../tests/sounds/two.flac")[..],
            3000 * 160 / 147,
            16_000,
        ),
        (
            include_bytes!("../../../../tests/sounds/steady.mp3"),
            3000 * 160 / 147,
            16_000,
        ),
        (
            include_bytes!("../../../../tests/sounds/slow.mp3"),
            3000 * 320 / 147,
            16_000,
        ),
        (
            include_bytes!("../../../../tests/sounds/phone.m4a"),
            3000 * 160 / 147,
            16_000,
        ),
        (
            include_bytes!("../../../../tests/sounds/two.ogg"),
            3000 * 160 / 147,
            16_000,
        ),
        (
            include_bytes!("../../../../tests/sounds/song.opus"),
            3000,
            16_000,
        ),
        (
            include_bytes!("../../../../tests/sounds/fine.flac"),
            1500,
            16_000,
        ),
        (&noise(1, 44_100), 0, 48_000),
    ] {
        let sound = SoundFile::new(&project, film, None, RATE, Depth::TwentyFour).unwrap();
        let (bytes, said) = all_of(sound, Some(file));
        assert!(said.is_empty(), "{said:?}");
        let all = bytes.as_chunks::<6>().0.iter();
        let is_below = |loud| move |all: &&[u8; 6]| all[2].cast_signed().unsigned_abs() < loud;
        let begins = all.clone().take_while(is_below(8)).count() as i64 - 475_200;
        let end = 60 * 48_000 - all.rev().take_while(is_below(2)).count() as i64 - 475_200;
        // What is packed is a little unsure right before something loud.
        assert!(
            (first - 25..=first + 1).contains(&begins),
            "{begins} {first}"
        );
        assert!((long - 3..=long).contains(&end), "{end} {long}");
    }
}

/// A shot can be cut anywhere without a difference in what is heard, also when the file is shorter
/// than the sound could be.
#[test]
fn nobody_hears_where_a_shot_was_cut() {
    const FRAME: i64 = 29_400_000;
    let mut dice = Dice(28);
    let file = noise(4, RATE);
    let make = |project: &Project, film| {
        let sound = SoundFile::new(project, film, None, RATE, Depth::TwentyFour).unwrap();
        all_of(sound, Some(&file)).0
    };
    for round in 0..20 {
        let (mut project, film) = world(&mut dice, 0);
        for (_, shot) in project.shots.values_mut() {
            shot.length = Time::from_flicks(240 * FRAME);
        }
        let mut below = |most: usize| Time::from_flicks(dice.below(most) as i64 * FRAME);
        let mut fades = false;
        for (_, row) in project.rows.values_mut() {
            let Row::Sound(sound) = row else { panic!() };
            let len = below(300);
            sound.len = (len.flicks() > 80 * FRAME).then_some(len);
            sound.anchor.offset = below(150);
            sound.from = below(40);
            (sound.fade_in, sound.fade_out) = (below(120), below(120));
            sound.on_shot_end = if fades { "goOn" } else { "cut" }.into();
            fades = true;
        }
        let was = make(&project, film);
        let cuts: String = (0..3)
            .map(|_| {
                let t = below(478).flicks() + FRAME;
                format!("shot.split {{\"film\":\"{film}\",\"t\":{t}}}\n")
            })
            .collect();
        let cut = run_file(&project.to_files(), &cuts).unwrap().files;
        let is = make(&Project::open(&cut).unwrap().0, film);
        let far = was.iter().zip(&is).position(|(a, b)| a != b);
        assert_eq!(far.map(|at| at / 12_000), None, "{round}: {cuts}");
        assert_eq!(was.len(), is.len());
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
    let sound = SoundFile::new(&project, film, None, RATE, Depth::TwentyFour).unwrap();
    let (bytes, _) = all_of(sound, Some(&file));
    println!(
        "{} s with 256 sounds at once: {:?}",
        bytes.len() / 288_000,
        start.elapsed()
    );
}

/// A sound that somebody put another one in the place of would be heard without a word.
#[test]
fn what_is_not_what_it_was_is_not_heard() {
    let (mut project, film) = world(&mut Dice(2), 0);
    let (file, other) = (noise(1, RATE), noise(2, RATE));
    for (_, row) in project.rows.values_mut() {
        if let Row::Sound(sound) = row {
            sound.asset = Some(kino_store::sum(&file));
        }
    }
    let make = |bytes: Option<&[u8]>| {
        let mut sound = SoundFile::new(&project, film, None, RATE, Depth::TwentyFour).unwrap();
        let mut to = Vec::new();
        loop {
            for hash in sound.needed() {
                sound.give(&hash, bytes.map(<[u8]>::to_vec));
            }
            if !sound.next(&mut to) {
                let is_heard = to.iter().any(|byte| *byte != 0);
                return (sound.sounds, is_heard, sound.remarks().collect::<Vec<_>>());
            }
        }
    };
    let (all, is_heard, said) = make(Some(&file));
    assert!(all > 0 && is_heard && said.is_empty(), "{said:?}");
    for (bytes, why) in [
        (None, "is missing"),
        (Some(&other[..]), "what is in its file is not what it was"),
        (
            Some(&file[..file.len() - 1]),
            "what is in its file is not what it was",
        ),
    ] {
        let (left, is_heard, said) = make(bytes);
        assert_eq!((left, is_heard), (0, false));
        assert!(said.len() == all && said[0].contains(why), "{said:?}");
    }
}

/// Whoever listens here hears only the tracks that are to be heard alone, and a file has all.
#[test]
fn a_track_is_heard_alone_only_here() {
    let (mut project, film) = world(&mut Dice(5), 0);
    let first = project.rows.values().find_map(|(_, row)| match row {
        Row::Sound(sound) => Some(sound.track),
        _ => None,
    });
    let audio = &mut project.films.get_mut(&film).unwrap().audio;
    let mut other = audio.tracks[0].clone();
    other.id = Default::default();
    audio.tracks.push(other);
    let count = |project: &Project, solo| {
        let how = (RATE, Depth::Sixteen);
        SoundFile::made(project, film, None, how, solo)
            .unwrap()
            .sounds
    };
    assert_eq!([false, true].map(|solo| count(&project, solo)), [2, 2]);
    let tracks = &mut project.films.get_mut(&film).unwrap().audio.tracks;
    tracks.last_mut().unwrap().solo = true;
    assert_eq!([false, true].map(|solo| count(&project, solo)), [2, 0]);
    let tracks = &mut project.films.get_mut(&film).unwrap().audio.tracks;
    tracks
        .iter_mut()
        .for_each(|is| is.solo = Some(is.id) == first);
    assert_eq!([false, true].map(|solo| count(&project, solo)), [2, 1]);
}

/// Two hundred shots, one of two scenes after the other, and a tone over all of the first scene:
/// it comes and goes a hundred times without a click. What goes along with each of the shots
/// sounds to its own end.
#[test]
fn a_cut_is_never_heard() {
    let (mut project, film) = world(&mut Dice(3), 0);
    let (_, usual) = project.shots.values().next().unwrap().clone();
    let one = project.scenes.values().next().unwrap().clone();
    let other = kino_document::SceneId::new(1, [4; 10]);
    let here = one.id;
    project
        .scenes
        .insert(other, kino_document::Scene { id: other, ..one });
    project.shots.clear();
    let mut order = None;
    for n in 0..200 {
        order = kino_document::Order::between(order.as_ref(), None);
        let id = ShotId::new(n, [0; 10]);
        let shot = kino_document::Shot {
            id,
            order: order.clone().unwrap(),
            scene: Some(if n % 2 == 0 { here } else { other }),
            length: Time::from_flicks((5 + n as i64 % 3) * 29_400_000),
            time: Vec::new(),
            ..usual.clone()
        };
        project.shots.insert(id, (film, shot));
    }
    let rows: Vec<_> = project.rows.values().cloned().collect();
    let (home, Row::Sound(like)) = rows[0].clone() else {
        panic!()
    };
    let like = kino_document::Sound {
        from: Time::default(),
        len: Some(Time::from_flicks(20 * 705_600_000)),
        gain: Value::Fixed(0.0),
        fade_in: Time::default(),
        fade_out: Time::default(),
        ..*like
    };
    let tone = |i: usize| (kino_math::sin(i as f64 * 0.013) * 0.1) as f32;
    let mut file = wav_head(60 * 48_000, RATE, Depth::Float);
    let samples: Vec<f32> = (0..60 * 48_000).flat_map(|i| [tone(i); 2]).collect();
    write_samples(&samples, Depth::Float, &mut file);
    let make = |project: &Project| -> Vec<f32> {
        let sound = SoundFile::new(project, film, None, RATE, Depth::Float).unwrap();
        let (bytes, said) = all_of(sound, Some(&file));
        assert!(said.is_empty(), "{said:?}");
        let sides = bytes.as_chunks::<8>().0.iter();
        sides
            .map(|both| f32::from_le_bytes([both[0], both[1], both[2], both[3]]))
            .collect()
    };
    let with = |project: &mut Project, all: Vec<kino_document::Sound>| {
        project.rows.clear();
        for one in all {
            let row = Row::Sound(Box::new(one.clone()));
            project.rows.insert(RowId::Sound(one.id), (home, row));
        }
    };
    let anchor = |to: &str, of: Option<String>, offset: i64| kino_document::Anchor {
        to: to.into(),
        of,
        offset: Time::from_flicks(offset),
        ..Default::default()
    };

    let mut over = like.clone();
    over.anchor = anchor("scene", Some(here.to_string()), -705_600_000);
    over.on_shot_end = "cut".into();
    with(&mut project, vec![over]);
    let all = make(&project);
    let step = all
        .windows(2)
        .map(|two| (two[1] - two[0]).abs())
        .fold(0.0, f32::max);
    // The tone itself takes steps of 0.0013, and coming takes 240 samples.
    assert!(step < 0.0021, "{step}");
    let frames = FilmFrames::of(&project, film).unwrap();
    let mut heard = [0, 0];
    for (n, is) in frames.shots.iter().enumerate() {
        let part = &all[is.first as usize * 2000..(is.first + is.frames) as usize * 2000];
        heard[n % 2] += usize::from(part.iter().any(|x| x.abs() > 0.01));
    }
    assert_eq!(heard, [100, 0]);

    // The same as if nobody had cut anything.
    let sounds = |to_film: bool| -> Vec<_> {
        let all = frames.shots.iter().enumerate();
        all.map(|(n, is)| {
            let mut one = like.clone();
            one.id = SoundId::new(n as u64, [3; 10]);
            one.len = Some(Time::from_flicks(705_600_000 / 2));
            let first = frames.rate.start_of(is.first).flicks();
            one.anchor = match to_film {
                true => anchor("film", None, first + 70_560_000),
                false => anchor("shot", Some(is.shot.to_string()), 70_560_000),
            };
            one
        })
        .collect()
    };
    with(&mut project, sounds(true));
    let film = make(&project);
    with(&mut project, sounds(false));
    assert!(make(&project) == film);
}
