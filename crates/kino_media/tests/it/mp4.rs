use std::fs;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

use kino_media::{Mp4Writer, Piece, SoundTrack, Tape, look_again, read_mp4_head};

use crate::ffmpeg::ask;
use crate::{film, track};

/// The name and the inside of every box, one after another.
fn boxes(mut bytes: &[u8]) -> Vec<(&str, &[u8])> {
    let mut boxes = Vec::new();
    while let Some((length, rest)) = bytes.split_first_chunk() {
        let (name, rest) = rest.split_at(4);
        // The box with the pieces says its length after its name, and is the last one.
        let length = match u32::from_be_bytes(*length) as usize {
            1 => rest.len(),
            length => length - 8,
        };
        let (inside, rest) = rest.split_at(length);
        boxes.push((std::str::from_utf8(name).unwrap(), inside));
        bytes = rest;
    }
    boxes
}

fn inside<'a>(bytes: &'a [u8], path: &str) -> Option<&'a [u8]> {
    path.split('/').try_fold(bytes, |bytes, name| {
        let found = boxes(bytes).into_iter().find(|(is, _)| *is == name);
        found.map(|(_, inside)| inside)
    })
}

const STBL: &str = "moov/trak/mdia/minf/stbl";

#[test]
fn the_boxes_are_in_their_places() {
    let film = film("boxes.mp4", [64, 64], (24, 1), 50, |n, x, y| {
        [n as u8, x as u8, y as u8]
    });
    let file = fs::read(film).unwrap();
    let names: Vec<_> = boxes(&file).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["ftyp", "moov", "free", "mdat"]);
    let stbl = inside(&file, STBL).unwrap();
    let names: Vec<_> = boxes(stbl).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["stsd", "stts", "stss", "stsc", "stsz", "co64"]);

    let entry = &inside(stbl, "stsd").unwrap()[8..];
    assert_eq!(&entry[4..8], b"av01");
    let entry = &entry[8 + 78..];
    let colr = b"nclx\0\x01\0\x0d\0\x01\0";
    assert_eq!(inside(entry, "colr").unwrap(), colr);
    // Four bytes, then one sequence header and nothing else. The first picture begins with it.
    let (four, header) = inside(entry, "av1C").unwrap().split_at(4);
    assert_eq!((four[0], header[0]), (0x81, 0x0a));
    assert_eq!(header.len(), 2 + usize::from(header[1]));

    let head = read_mp4_head(Cursor::new(&file)).unwrap();
    for (n, (at, size)) in (1..).zip(&head.samples) {
        let piece = &file[*at as usize..][..*size as usize];
        assert!(!piece.starts_with(&[0x12, 0]));
        assert_eq!(piece.starts_with(header), head.keys.contains(&n));
    }
    let (at, size) = head.samples[49];
    assert_eq!(at + u64::from(size), file.len() as u64);

    let moov = file.windows(4).position(|name| name == b"moov").unwrap();
    let end = moov + 4 + inside(&file, "moov").unwrap().len();
    for cut in 0..end {
        assert!(read_mp4_head(Cursor::new(&file[..cut])).is_err(), "{cut}");
    }
    // Whatever is damaged, it answers.
    let mut damaged = file.clone();
    for at in 0..end {
        for wrong in [0, 1, 0x7f, 0xff] {
            damaged[at] = wrong;
            let _ = read_mp4_head(Cursor::new(&damaged));
        }
        damaged[at] = file[at];
    }
}

fn piece(number: u64, bytes: usize) -> Piece {
    Piece {
        number,
        key: number == 0,
        data: vec![number as u8; bytes],
    }
}

/// A film in the memory whose pieces may be in another order than they are seen.
fn start(rate: (u32, u32), frames: u64) -> Result<Mp4Writer<Cursor<Vec<u8>>>, String> {
    let mut track = track([64, 64], rate);
    track.codec = [*b"avc1", *b"avcC"];
    Mp4Writer::new(Cursor::new(Vec::new()), track.clone(), frames)
}

#[test]
fn pictures_can_be_stored_in_another_order_than_they_are_seen() {
    let mut mp4 = start((30_000, 1001), 4).unwrap();
    for number in [0, 2, 1, 3] {
        mp4.piece(&piece(number, 5)).unwrap();
    }
    let file = mp4.finish(&[1]).unwrap().into_inner();
    let ctts = inside(&file, STBL).and_then(|stbl| inside(stbl, "ctts"));
    let numbers = ctts.unwrap().as_chunks().0;
    let numbers: Vec<_> = numbers.iter().map(|n| i32::from_be_bytes(*n)).collect();
    // Its version, how many rows, and in every row: how many pictures, how much later.
    let version = 0x0100_0000;
    assert_eq!(numbers, [version, 4, 1, 0, 1, 1001, 1, -1001, 1, 0]);
}

#[test]
fn it_has_as_many_pictures_as_were_said() {
    let mut mp4 = start((24, 1), 1).unwrap();
    mp4.piece(&piece(0, 1)).unwrap();
    assert!(mp4.piece(&piece(1, 1)).is_err());
    assert!(start((24, 1), 1).unwrap().finish(&[]).is_err());
    assert!(start((24, 1), 0).unwrap().finish(&[0; 257]).is_err());
    assert!(start((24, 1), u64::MAX).is_err() && start((0, 1), 1).is_err());
    assert!(Mp4Writer::new(Cursor::new(Vec::new()), track([65_536, 64], (24, 1)), 1).is_err());

    // Nothing in it, and as much as the room at the front was made for.
    for (frames, scale, step) in [(0, 24, 1), (1, 24, 1), (25, 24, 1), (48, 24, 1), (7, 1, 9)] {
        let mut mp4 = start((scale, step), frames).unwrap();
        for n in 0..frames {
            let mut piece = piece((n ^ 1).min(frames - 1), n as usize);
            piece.key = true;
            mp4.piece(&piece).unwrap();
        }
        let file = mp4.finish(&[7; 256]).unwrap().into_inner();
        let head = read_mp4_head(Cursor::new(&file)).unwrap();
        assert_eq!((head.frames, head.keys.len() as u64), (frames, frames));
        assert_eq!(head.duration, frames * u64::from(step));
        for (n, (at, size)) in (0..frames).zip(head.samples) {
            let number = (n ^ 1).min(frames - 1);
            assert!(file[at as usize..][..size as usize] == piece(number, n as usize).data);
        }
    }
}

/// How large each packet of sound is here.
fn packet(n: u64) -> Vec<u8> {
    vec![0x80 | n as u8; 5 + n as usize % 7]
}

/// Films of many lengths with a sound that is as long, a little shorter or longer.
#[test]
fn what_is_heard_lies_in_front_of_the_pictures_of_its_second() {
    for (frames, (scale, step), more) in [
        (1, (24, 1), 0),
        (24, (24, 1), 0),
        (25, (24, 1), 1),
        (240, (24, 1), -1),
        (100, (30_000, 1001), 0),
        (7, (1, 9), 0),
        (500, (60, 1), 0),
        (3, (24, 1), -1000),
    ] {
        let mut track = track([64, 64], (scale, step));
        let samples = (frames * i64::from(step) * 48_000 / i64::from(scale) + more) as u64;
        let sound = SoundTrack {
            rate: 48_000,
            channels: 2,
            packet: 1024,
            before: 1024,
            samples,
            is_flac: false,
            description: vec![0x11, 0x90],
        };
        let all = sound.packets();
        track.sound = Some(sound);
        assert_eq!(all, samples.div_ceil(1024) + 1);
        let frames = frames as u64;
        let mut mp4 = Mp4Writer::new(Cursor::new(Vec::new()), track.clone(), frames).unwrap();
        let mut given = 0;
        for n in 0..frames {
            // It never needs more than what is heard until a second later.
            while mp4.needs_sound(n) {
                mp4.sound([packet(given)]).unwrap();
                given += 1;
            }
            mp4.piece(&piece(n, 9)).unwrap();
        }
        while given < all {
            mp4.sound([packet(given)]).unwrap();
            given += 1;
        }
        assert!(!mp4.needs_sound(frames - 1));
        assert!(mp4.sound([packet(0)]).is_err());

        let mut mp4 = Mp4Writer::new(Cursor::new(Vec::new()), track.clone(), frames).unwrap();
        mp4.sound((0..all).map(packet)).unwrap();
        for n in 0..frames {
            mp4.piece(&piece(n, 9)).unwrap();
        }
        let file = mp4.finish(&[7; 256]).unwrap().into_inner();
        let head = look_again(Cursor::new(&file), &track, frames).unwrap();
        let heard = head.sound.unwrap();
        assert_eq!((heard.rate, heard.skipped), (48_000, 1024));
        assert_eq!(heard.duration, samples + 1024);
        assert_eq!(heard.length, frames * u64::from(step));
        for (n, (at, size)) in (0..).zip(&heard.packets) {
            assert!(file[*at as usize..][..*size as usize] == packet(n), "{n}");
        }
        let per = u64::from(scale.div_ceil(step));
        for (n, (at, _)) in (0..).zip(&head.samples) {
            // Until the end of this second all of it is there, and after it not much more.
            let end = (n / per + 1) * per * u64::from(step) * 48_000 / u64::from(scale);
            let before = heard
                .packets
                .iter()
                .take_while(|(sound, _)| sound < at)
                .count() as u64;
            assert!(before * 1024 >= (end + 1024).min(samples), "{n}: {before}");
            assert!((before - 1) * 1024 <= end + 1024, "{n}: {before}");
        }
        // The files of others and ours are the same thing for whoever looks for damages.
        let end = 32 + inside(&file, "moov").unwrap().len();
        let mut damaged = file.clone();
        for at in (0..end).step_by(1 + end / 700) {
            for wrong in [0, 1, 0x7f, 0xff] {
                damaged[at] = wrong;
                let _ = read_mp4_head(Cursor::new(&damaged));
            }
            damaged[at] = file[at];
        }
    }
}

/// Others read the name of the first picture, and what the film is called. Those that can only be
/// counted on a tape do not get lost with the sound.
#[test]
fn a_film_says_what_it_and_its_pictures_are_called() {
    let hour = |names: i32| 3600 * names;
    for (rate, names, drop, first, is) in [
        ((24, 1), 24, false, hour(24), "01:00:00:00"),
        ((24_000, 1001), 24, false, hour(24) + 36, "01:00:01:12"),
        // An hour of 30 names in a second leaves 108 of them out.
        ((30_000, 1001), 30, true, hour(30) - 108, "01:00:00;00"),
        (
            (60_000, 1001),
            60,
            true,
            hour(60) * 10 - 2160 + 59,
            "10:00:00;59",
        ),
        ((25, 1), 25, false, 0, "00:00:00:00"),
    ] {
        for is_heard in [false, true] {
            let mut track = track([64, 64], rate);
            // Nobody looks at these pictures or hears this sound.
            track.codec = [*b"none"; 2];
            track.title = "Zwei Häuser \u{1f3e0}".into();
            track.tape = Tape::read(&[names, i32::from(drop), 3, first, 5, first + 1000]);
            let sound = SoundTrack {
                rate: 48_000,
                channels: 2,
                packet: 1024,
                before: 1024,
                samples: 4000,
                is_flac: false,
                description: vec![0x11, 0x90],
            };
            track.sound = is_heard.then_some(sound);
            let mut mp4 = Mp4Writer::new(Cursor::new(Vec::new()), track.clone(), 8).unwrap();
            let packets = track.sound.as_ref().map_or(0, SoundTrack::packets);
            mp4.sound((0..packets).map(packet)).unwrap();
            for n in 0..8 {
                mp4.piece(&piece(n, 9)).unwrap();
            }
            let file = mp4.finish(&[7; 256]).unwrap().into_inner();
            let head = look_again(Cursor::new(&file), &track, 8).unwrap();
            assert_eq!(head.sound.is_some(), is_heard);
            let (at, _) = head.samples[0];
            let at = head.sound.map_or(at, |sound| at.min(sound.packets[0].0));
            let numbers = [first, first + 1000].map(i32::to_be_bytes);
            assert!(file[..at as usize].ends_with(numbers.as_flattened()));
            let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("named.mp4");
            fs::write(&path, &file).unwrap();
            let what = "-v fatal -show_entries stream_tags=timecode:format_tags=title -of csv=p=0";
            let Some(said) = ask("ffprobe", &path, what) else {
                return;
            };
            let said = String::from_utf8(said).unwrap();
            assert!(
                said.contains(is) && said.contains("Zwei Häuser \u{1f3e0}"),
                "{said}"
            );
        }
    }
    assert!(Tape::read(&[]).is_none() && Tape::read(&[300, 0]).is_none());
}

#[test]
fn a_film_does_not_end_without_its_sound() {
    let mut track = track([64, 64], (24, 1));
    track.sound = Some(SoundTrack {
        rate: 48_000,
        channels: 2,
        packet: 1024,
        before: 1024,
        samples: 4000,
        is_flac: false,
        description: vec![0x11, 0x90],
    });
    let new = || Mp4Writer::new(Cursor::new(Vec::new()), track.clone(), 2).unwrap();
    assert!(new().piece(&piece(0, 1)).is_err());
    let mut mp4 = new();
    mp4.sound((0..4).map(packet)).unwrap();
    assert!(mp4.piece(&piece(0, 1)).is_err());
    let mut mp4 = new();
    mp4.sound((0..5).map(packet)).unwrap();
    mp4.piece(&piece(0, 1)).unwrap();
    mp4.piece(&piece(1, 1)).unwrap();
    let file = mp4.finish(&[1]).unwrap().into_inner();
    let mut other = track.clone();
    other.sound = None;
    assert!(look_again(Cursor::new(&file), &other, 2).is_err());
    other.sound = track.sound.clone().map(|sound| SoundTrack {
        samples: 4001,
        ..sound
    });
    assert!(look_again(Cursor::new(&file), &other, 2).is_err());
    look_again(Cursor::new(&file), &track, 2).unwrap();
}

/// A file that forgets what is in large pieces and only knows how long it is.
#[derive(Default)]
struct Hollow {
    file: Cursor<Vec<u8>>,
    length: u64,
}

impl Write for Hollow {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() < 1 << 20 {
            self.file.write_all(bytes)?;
        } else {
            self.file.seek_relative(bytes.len() as i64)?;
        }
        self.length = self.length.max(self.file.position());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for Hollow {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(match to {
            SeekFrom::End(0) => SeekFrom::Start(self.length),
            to => to,
        })
    }
}

impl Read for Hollow {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        self.file.read(to)
    }
}

#[test]
fn a_film_can_be_larger_than_four_gigabytes() {
    let mut mp4 = Mp4Writer::new(Hollow::default(), track([64, 64], (24, 1)), 2200).unwrap();
    for number in 0..2200 {
        mp4.piece(&piece(number, 2 << 20)).unwrap();
    }
    let mut file = mp4.finish(&[0; 4]).unwrap();
    let head = read_mp4_head(&mut file).unwrap();
    assert_eq!((head.frames, head.samples.len()), (2200, 2200));
    let (at, size) = head.samples[2199];
    assert!(at > 1 << 32);
    assert_eq!(at + u64::from(size), file.length);
}
