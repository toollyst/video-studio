//! `kino picture` with any size, transparent, with 16 bits, and as a JPG.

use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::process::Command;

use kino_media::{Points, read_picture, read_png};

use crate::pictures::{answer, has_card, kino, said};
use crate::{files, fresh, root};

/// A file that is made with these words.
fn made(folder: &Path, words: &str, name: &str) -> Vec<u8> {
    answer(folder, &format!("picture {{}} --frame 0 {words} -o {name}"));
    fs::read(folder.join(name)).unwrap()
}

/// What the file says itself: this is more than what is read as a picture.
fn size(file: &[u8]) -> [u32; 2] {
    if file.starts_with(b"\x89PNG") {
        return [16, 20].map(|at| u32::from_be_bytes(file[at..at + 4].try_into().unwrap()));
    }
    // A JPG has the height before the width.
    let frame = file.windows(4).position(|all| all == [0xff, 0xc0, 0, 17]);
    let at = frame.unwrap() + 5;
    [at + 2, at].map(|at| u16::from_be_bytes([file[at], file[at + 1]]).into())
}

fn bytes(file: &[u8]) -> Vec<u8> {
    match read_picture(file).unwrap() {
        Points::Eight(all) => all,
        _ => panic!("it has more than 8 bits"),
    }
}

#[test]
fn a_photo_can_be_larger_than_what_the_card_draws() {
    let folder = fresh("large-photo");
    if !has_card(&folder) {
        return;
    }
    for name in ["a.png", "a.jpg", "b.JPEG"] {
        let file = made(&folder, "--size 40000x48", name);
        assert_eq!(size(&file), [40_000, 48], "{name}");
    }

    // In parts of 64 points it is the same picture as in one.
    let own = folder.join("own");
    fs::create_dir_all(&own).unwrap();
    let work = fs::read_to_string(root().join("defaults/work.json")).unwrap();
    assert!(work.contains("\"tile\": 2048"));
    let work = work.replace("\"tile\": 2048", "\"tile\": 64");
    fs::write(own.join("work.json"), work).unwrap();
    let one = made(&folder, "--size 320x180", "one.png");
    let words = "--defaults own picture {} --frame 0 --size 320x180 -o many.png";
    answer(&folder, words);
    let many = fs::read(folder.join("many.png")).unwrap();
    let [one, many] = [one, many].map(|file| read_png(Cursor::new(file)).unwrap().2);
    let most = one.iter().zip(&many).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(most <= Some(1), "{most:?}");
}

#[test]
fn a_photo_is_transparent_and_finer_and_smaller_when_somebody_says_so() {
    let folder = fresh("kinds-of-photo");
    if !has_card(&folder) {
        return;
    }
    let make = |words: &str, name: &str| made(&folder, &format!("--size 320x180 {words}"), name);
    let usual = make("", "a.png");
    // In a PNG the byte 24 is how many bits a color has, and the next one is 2 for three colors
    // and 6 when there is an opacity too.
    assert_eq!(usual[24..26], [8, 2]);
    let open = make("--transparent", "b.png");
    assert_eq!(open[24..26], [8, 6]);
    let deep = make("--bits 16", "c.png");
    assert_eq!(deep[24..26], [16, 2]);
    assert_eq!(make("--bits 16 --transparent", "d.png")[24..26], [16, 6]);

    // Nothing is behind the box and the ball, and they are as they were.
    let [usual, open] = [usual, open].map(|file| bytes(&file));
    let [usual, open] = [&usual, &open].map(|all| all.as_chunks::<4>().0);
    let empty = open.iter().filter(|point| point[3] == 0).count();
    assert!(empty > 1000 && empty < open.len() - 1000, "{empty}");
    for (seen, alone) in usual.iter().zip(open).filter(|(_, alone)| alone[3] == 255) {
        let far = (0..3).map(|i| seen[i].abs_diff(alone[i])).max();
        assert!(far <= Some(1), "{seen:?} {alone:?}");
    }

    let jpg = |quality: &str| make(quality, "e.jpg").len();
    assert!(jpg("--quality 30") < jpg("") && jpg("") < jpg("--quality 100"));
    let near = bytes(&make("--quality 100", "f.jpg"));
    let far = usual.iter().flatten().zip(&near);
    let sum: u64 = far.map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
    assert!(sum < near.len() as u64 * 2, "{sum}");
}

/// A file is whole or not there, also when there is no room for it.
#[test]
#[cfg(target_os = "linux")]
fn without_room_there_is_no_photo() {
    let folder = fresh("no-room");
    if !has_card(&folder) {
        return;
    }
    let before = files(&folder);
    let kino = kino(
        &folder,
        "picture {} --frame 0 --size 640x360 --bits 16 -o big.png",
    );
    let mut words = vec![kino.get_program()];
    words.extend(kino.get_args());
    // What is written beside the file before it is whole goes to where there is never any room.
    let full = "ln -s /dev/full big.png.$$.new; exec \"$@\"";
    let mut shell = Command::new("bash");
    shell.args(["-c", full, "bash"]);
    shell.args(words).current_dir(&folder);
    let (number, answer, beside) = said(&mut shell);
    assert_eq!((number, answer.as_str()), (2, ""), "{beside}");
    assert!(
        beside.starts_with("big.png cannot be written\n"),
        "{beside}"
    );
    assert!(files(&folder) == before);
}
