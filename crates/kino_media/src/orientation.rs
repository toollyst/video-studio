//! Which way up a photo is. A phone that is held upright writes the points as its sensor lies, and
//! says next to them how they have to be turned.

use crate::picture_file::Points;

/// What stands in the EXIF of a JPEG. When there are two, browsers take the first as well.
pub(crate) fn exif_of_jpeg(bytes: &[u8]) -> Option<&[u8]> {
    let before = marks(bytes).take_while(|(kind, _)| *kind != 0xda);
    let mut all = before.filter(|(kind, _)| *kind == 0xe1);
    all.find_map(|(_, part)| {
        let long = usize::from(u16::from_be_bytes(*part.first_chunk()?));
        part.get(2..long)?.strip_prefix(b"Exif\0\0")
    })
}

/// The marks of a JPEG, each with all that comes after it.
pub(crate) fn marks(bytes: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut at = 2;
    std::iter::from_fn(move || {
        loop {
            let [mark, kind] = *bytes.get(at..)?.first_chunk()?;
            if mark != 0xff || matches!(kind, 0xff | 0 | 1 | 0xd0..=0xd7) {
                at += 1 + usize::from(mark == 0xff && kind != 0xff);
                continue;
            }
            let part = bytes.get(at + 2..)?;
            at += 2 + usize::from(u16::from_be_bytes(*part.first_chunk()?));
            return Some((kind, part));
        }
    })
}

/// The same of a PNG, wherever it stands.
pub(crate) fn exif_of_png(bytes: &[u8]) -> Option<&[u8]> {
    let mut rest = bytes.get(8..)?;
    loop {
        let long = usize::try_from(u32::from_be_bytes(*rest.first_chunk()?)).ok()?;
        let (name, part) = rest.get(4..)?.split_at_checked(4)?;
        if name == b"eXIf" {
            return part.get(..long);
        }
        rest = part.get(long..)?.get(4..)?;
    }
}

/// How a picture with this EXIF has to be turned, from 1 to 8. What cannot be read says 1, which
/// is not at all.
pub(crate) fn orientation(exif: &[u8]) -> u8 {
    said(exif).unwrap_or(1)
}

fn said(exif: &[u8]) -> Option<u8> {
    let big = match exif.first_chunk()? {
        b"II*\0" => false,
        b"MM\0*" => true,
        _ => return None,
    };
    let short = |bytes: &[u8]| {
        let two = *bytes.first_chunk()?;
        Some(if big {
            u16::from_be_bytes(two)
        } else {
            u16::from_le_bytes(two)
        })
    };
    let long = |bytes: &[u8]| {
        let four = *bytes.first_chunk()?;
        Some(if big {
            u32::from_be_bytes(four)
        } else {
            u32::from_le_bytes(four)
        })
    };
    let first = usize::try_from(long(exif.get(4..)?)?).ok()?;
    let list = exif.get(first..)?;
    // One that was cut off is not believed at all.
    let fields = list.get(2..)?.get(..12 * usize::from(short(list)?))?;
    fields.as_chunks::<12>().0.iter().find_map(|field| {
        // The orientation is one number of 16 bits.
        let is = (short(field)?, short(&field[2..])?, long(&field[4..])?);
        let value = u8::try_from(short(&field[8..])?).ok()?;
        (is == (0x0112, 3, 1) && (1..=8).contains(&value)).then_some(value)
    })
}

/// Moves the points of a picture of this size to where they are when it stands upright. From 5
/// on, its width is its height then.
#[must_use]
pub fn upright(points: Points, size: [u32; 2], orientation: u8) -> Points {
    match points {
        Points::Eight(points) => Points::Eight(in_fours(points, size, orientation)),
        Points::Sixteen(points) => Points::Sixteen(in_fours(points, size, orientation)),
        Points::Light(mut points) => {
            let new = turned(&mut points, size, orientation);
            Points::Light(new.unwrap_or(points))
        }
    }
}

fn in_fours<T: Copy + Default>(mut points: Vec<T>, size: [u32; 2], orientation: u8) -> Vec<T> {
    let new = turned(points.as_chunks_mut::<4>().0, size, orientation);
    new.map_or(points, Vec::into_flattened)
}

/// Turns them where they are, or gives new ones.
fn turned<P: Copy + Default>(from: &mut [P], size: [u32; 2], orientation: u8) -> Option<Vec<P>> {
    /// A large picture is moved in squares, because each step down in it is far in memory.
    const SQUARE: usize = 64;
    let [width, height] = size.map(|x| x as usize);
    match orientation {
        2 => from.chunks_mut(width).for_each(<[_]>::reverse),
        3 => from.reverse(),
        4 => {
            for y in 0..height / 2 {
                let (above, below) = from.split_at_mut((height - 1 - y) * width);
                above[y * width..][..width].swap_with_slice(&mut below[..width]);
            }
        }
        5..=8 => {
            let mut to = vec![P::default(); from.len()];
            let (from_right, from_below) = (orientation >= 7, matches!(orientation, 6 | 7));
            for top in (0..width).step_by(SQUARE) {
                for left in (0..height).step_by(SQUARE) {
                    for y in top..width.min(top + SQUARE) {
                        let was_x = if from_right { width - 1 - y } else { y };
                        for x in left..height.min(left + SQUARE) {
                            let was_y = if from_below { height - 1 - x } else { x };
                            to[y * height + x] = from[was_y * width + was_x];
                        }
                    }
                }
            }
            return Some(to);
        }
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{about_picture, read_picture};

    const JPEG: &[u8] = include_bytes!("../../../tests/pictures/small/progressive-444.jpg");
    const PNG: &[u8] = include_bytes!("../../../tests/pictures/turned/upright.png");
    const WEBP: &[u8] = include_bytes!("../../../tests/pictures/small/lossy-p3.webp");

    /// EXIF with these fields: a tag, a type, how many there are and the first of them.
    fn exif(big: bool, fields: &[(u16, u16, u32, u16)]) -> Vec<u8> {
        let two = |x: u16| {
            if big {
                x.to_be_bytes()
            } else {
                x.to_le_bytes()
            }
        };
        let four = |x: u32| {
            if big {
                x.to_be_bytes()
            } else {
                x.to_le_bytes()
            }
        };
        let mut all = if big { *b"MM\0*" } else { *b"II*\0" }.to_vec();
        all.extend([&four(8)[..], &two(fields.len() as u16)].concat());
        for (tag, kind, count, value) in fields {
            all.extend([two(*tag), two(*kind)].concat());
            all.extend([&four(*count)[..], &two(*value), &[0; 2]].concat());
        }
        all.extend([0; 4]);
        all
    }

    fn in_jpeg(parts: &[&[u8]]) -> Vec<u8> {
        let part = |part: &&[u8]| {
            let long = (part.len() as u16 + 2).to_be_bytes();
            [&[0xff, 0xe1], &long[..], part].concat()
        };
        let parts: Vec<u8> = parts.iter().flat_map(part).collect();
        [&JPEG[..2], &parts, &JPEG[2..]].concat()
    }

    fn in_png(exif: &[u8]) -> Vec<u8> {
        let whole = [b"eXIf", exif].concat();
        let crc = whole.iter().fold(u32::MAX, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
            })
        });
        let (long, crc) = ((exif.len() as u32).to_be_bytes(), (!crc).to_be_bytes());
        [&PNG[..33], &long, &whole, &crc, &PNG[33..]].concat()
    }

    fn in_webp(exif: &[u8]) -> Vec<u8> {
        let mut all = [WEBP, b"EXIF", &(exif.len() as u32).to_le_bytes(), exif].concat();
        all.resize(all.len().next_multiple_of(2), 0);
        let long = (all.len() as u32 - 8).to_le_bytes();
        all[4..8].copy_from_slice(&long);
        assert_eq!(&all[12..16], b"VP8X");
        all[20] |= 8;
        all
    }

    #[test]
    fn the_first_orientation_that_can_be_one_counts() {
        for big in [false, true] {
            for n in 1..=8 {
                assert_eq!(orientation(&exif(big, &[(0x0112, 3, 1, n)])), n as u8);
            }
            let fields = [(0x010f, 2, 1, 5), (0x0112, 4, 1, 5), (0x0112, 3, 1, 9)];
            let fields = [&fields[..], &[(0x0112, 3, 1, 6), (0x0112, 3, 1, 3)]].concat();
            assert_eq!(orientation(&exif(big, &fields)), 6);
        }
        let [six, three] = [6, 3].map(|n| {
            let exif = exif(true, &[(0x0112, 3, 1, n)]);
            [b"Exif\0\0", &exif[..]].concat()
        });
        let xmp = b"http://ns.adobe.com/xap/1.0/\0<x/>";
        for (parts, is) in [
            (vec![&six[..], &three], 6),
            (vec![&xmp[..], &three, &six], 3),
            (vec![&b"Exif\0\0"[..], &six], 1),
            (vec![], 1),
        ] {
            let about = about_picture(&in_jpeg(&parts)).unwrap();
            assert_eq!(about.orientation, is, "{parts:?}");
        }
    }

    /// Only what is in it is broken, and it is as long as the file says.
    #[test]
    fn broken_exif_changes_nothing() {
        let mut all = Vec::new();
        for big in [false, true] {
            let is = |tag, kind, count, value| {
                exif(big, &[(0x010f, 2, 1, 65), (tag, kind, count, value)])
            };
            let good = is(0x0112, 3, 1, 6);
            assert_eq!(orientation(&good), 6);
            all.extend((0..34).map(|end| good[..end].to_vec()));
            let other = if big { b"II*\0" } else { b"MM\0*" };
            let with = |at: usize, bytes: [u8; 4]| {
                let mut all = good.clone();
                all[at..at + 4].copy_from_slice(&bytes);
                all
            };
            all.extend([b"II+\0", b"JJ*\0", &[0; 4], other].map(|head| with(0, *head)));
            all.extend([[0xff; 4], [0; 4], [0x7f; 4], [0, 0, 1, 0]].map(|first| with(4, first)));
            all.push(with(8, [0xff, 0xff, 1, 0x0f]));
            all.extend([0, 9, 65535].map(|value| is(0x0112, 3, 1, value)));
            all.extend([is(0x0112, 4, 1, 6), is(0x0112, 1, 1, 6)]);
            all.extend([is(0x0112, 3, 2, 6), is(0x0132, 3, 1, 6)]);
        }
        assert_eq!(all.len(), 100);
        let plain = [JPEG, PNG, WEBP].map(|file| read_picture(file).unwrap());
        for (i, exif) in all.iter().enumerate() {
            let file = match i % 3 {
                0 => in_jpeg(&[&[b"Exif\0\0", &exif[..]].concat()]),
                1 => in_png(exif),
                _ => in_webp(exif),
            };
            let about = about_picture(&file).unwrap();
            assert_eq!((about.orientation, about.size), (1, [48, 37]), "{exif:?}");
            let points = upright(read_picture(&file).unwrap(), about.size, 1);
            assert!(points == plain[i % 3], "{exif:?}");
        }
    }

    #[test]
    fn whatever_stands_there_is_one_of_eight() {
        let mut dice = 7_u32;
        let mut roll = |below: usize| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 8) as usize % below
        };
        let good = [false, true].map(|big| exif(big, &[(0x0112, 3, 1, 6), (0x0132, 3, 1, 1)]));
        for round in 0..1000 {
            let mut bytes = good[round % 2].clone();
            for _ in 0..=roll(if round < 500 { 4 } else { 200 }) {
                let at = roll(bytes.len());
                bytes[at] = roll(256) as u8;
            }
            assert!((1..=8).contains(&orientation(&bytes)), "{bytes:?}");
        }
    }

    type Rows = Vec<Vec<usize>>;

    fn mirrored(rows: &Rows) -> Rows {
        let row = |row: &Vec<usize>| row.iter().rev().copied().collect();
        rows.iter().map(row).collect()
    }

    /// A quarter to the right: what was at the bottom left is at the top left.
    fn quarter(rows: &Rows) -> Rows {
        let column = |x: usize| rows.iter().rev().map(|row| row[x]).collect();
        (0..rows[0].len()).map(column).collect()
    }

    #[test]
    fn each_way_is_quarters_and_a_mirror() {
        let ways = [(0, false), (0, true), (2, false), (2, true)];
        let ways = [&ways[..], &[(1, true), (1, false), (3, true), (3, false)]].concat();
        for [width, height] in [[48, 37], [1, 5], [5, 1], [130, 67]] {
            let rows: Rows = (0..height)
                .map(|y| (y * width..(y + 1) * width).collect())
                .collect();
            let point = |i: usize| [i, i / 251, i * 7, 255 - i % 256];
            let size = [width as u32, height as u32];
            for (n, (quarters, is_mirrored)) in (1..).zip(&ways) {
                let mut wanted = (0..*quarters).fold(rows.clone(), |rows, _| quarter(&rows));
                if *is_mirrored {
                    wanted = mirrored(&wanted);
                }
                let all = |rows: &Rows| {
                    rows.concat()
                        .into_iter()
                        .flat_map(point)
                        .collect::<Vec<_>>()
                };
                let [from, to] = [&rows, &wanted].map(all);
                let eight = |all: &[usize]| Points::Eight(all.iter().map(|x| *x as u8).collect());
                let sixteen =
                    |all: &[usize]| Points::Sixteen(all.iter().map(|x| *x as u16).collect());
                assert!(upright(eight(&from), size, n) == eight(&to), "{size:?} {n}");
                assert!(
                    upright(sixteen(&from), size, n) == sixteen(&to),
                    "{size:?} {n}"
                );
            }
        }
    }
}
