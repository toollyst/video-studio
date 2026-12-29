//! Light as the programs of Radiance write it: three numbers with 8 bits and one exponent.

use crate::picture_file::{Done, bad};

/// What stands in front of the points of a `.hdr`.
pub(crate) struct Head {
    /// How many points follow each other, and how many such lines there are.
    pub size: [u32; 2],
    /// As in EXIF.
    pub orientation: u8,
    /// Whether the numbers are X, Y and Z.
    xyz: bool,
    /// What the numbers were multiplied with.
    exposure: f32,
    /// x and y of red, green, blue and white.
    pub primaries: Option<[f32; 8]>,
    /// Where the points begin.
    at: usize,
}

pub(crate) fn is_hdr(bytes: &[u8]) -> bool {
    bytes.starts_with(b"#?")
}

/// One line without its end, and where the next one begins. One whose letters nobody can read is
/// a question mark: somebody can have written a name in there.
fn line(bytes: &[u8], at: usize) -> Done<(&str, usize)> {
    let rest = bytes.get(at..).unwrap_or_default();
    // None is longer than that.
    let long = rest.iter().take(4096).position(|byte| *byte == b'\n');
    let long = long.ok_or_else(|| bad("it ends within what stands in front"))?;
    let line = str::from_utf8(&rest[..long]).unwrap_or("?");
    Ok((line.trim(), at + long + 1))
}

pub(crate) fn head(bytes: &[u8]) -> Done<Head> {
    let (_, mut at) = line(bytes, 0)?;
    let (mut xyz, mut exposure, mut primaries) = (false, 1.0, None);
    loop {
        let (is, next) = line(bytes, at)?;
        at = next;
        if is.is_empty() {
            break;
        }
        let Some((name, value)) = is.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match name.trim() {
            "FORMAT" => match value {
                "32-bit_rle_rgbe" => xyz = false,
                "32-bit_rle_xyze" => xyz = true,
                _ => return Err(bad(format!("its numbers are \"{value}\""))),
            },
            // Every program that changed it wrote its own.
            "EXPOSURE" => {
                let by: f32 = value.parse().unwrap_or(1.0);
                if by.is_finite() && by > 0.0 {
                    exposure *= by;
                }
            }
            "PRIMARIES" => {
                let all: Vec<f32> = value.split(' ').filter_map(|x| x.parse().ok()).collect();
                primaries = all.first_chunk().copied();
            }
            _ => {}
        }
    }
    let (size, at) = line(bytes, at)?;
    let all: Vec<_> = size.split(' ').filter(|one| !one.is_empty()).collect();
    let [first, rows, second, across] = all[..] else {
        return Err(bad("its size is missing"));
    };
    let orientation = match (first, second) {
        ("-Y", "+X") => 1,
        ("-Y", "-X") => 2,
        ("+Y", "-X") => 3,
        ("+Y", "+X") => 4,
        ("+X", "-Y") => 5,
        ("-X", "-Y") => 6,
        ("-X", "+Y") => 7,
        ("+X", "+Y") => 8,
        _ => return Err(bad("its size is missing")),
    };
    let [Ok(width), Ok(height)] = [across, rows].map(str::parse) else {
        return Err(bad("its size is missing"));
    };
    Ok(Head {
        size: [width, height],
        orientation,
        xyz,
        exposure,
        primaries,
        at,
    })
}

/// Its points, into as many that are all black.
pub(crate) fn points(bytes: &[u8], width: usize, points: &mut [[f32; 3]]) -> Done<()> {
    let head = head(bytes)?;
    let mut rest = &bytes[head.at..];
    let mut row = vec![[0; 4]; width];
    for to in points.chunks_mut(width) {
        rest = scan(rest, &mut row).ok_or_else(|| bad("it ends before all points are there"))?;
        for (to, point) in to.iter_mut().zip(&row) {
            *to = light(*point, &head);
        }
    }
    Ok(())
}

/// One line of points. Gives what comes after it.
fn scan<'a>(bytes: &'a [u8], row: &mut [[u8; 4]]) -> Option<&'a [u8]> {
    let width = row.len();
    let [a, b, high, low] = *bytes.first_chunk()?;
    let is_new = [a, b] == [2, 2] && usize::from(high) << 8 | usize::from(low) == width;
    if !is_new || !(8..32768).contains(&width) {
        return scan_old(bytes, row);
    }
    let mut rest = &bytes[4..];
    for part in 0..4 {
        let mut at = 0;
        while at < width {
            let (count, after) = rest.split_first()?;
            let count = usize::from(*count);
            // More than 128 are that many less, all the same.
            let (same, count) = (count > 128, if count > 128 { count - 128 } else { count });
            let to = row.get_mut(at..at + count).filter(|to| !to.is_empty())?;
            let from = after.get(..if same { 1 } else { count })?;
            for (point, x) in to.iter_mut().zip(from.iter().cycle()) {
                point[part] = *x;
            }
            rest = &after[from.len()..];
            at += count;
        }
    }
    Some(rest)
}

/// As the first programs wrote them: point after point, and sometimes how often the last one
/// comes again.
fn scan_old<'a>(bytes: &'a [u8], row: &mut [[u8; 4]]) -> Option<&'a [u8]> {
    let (mut rest, mut at, mut shift) = (bytes, 0, 0);
    while at < row.len() {
        let point: [u8; 4] = *rest.first_chunk()?;
        rest = &rest[4..];
        if point[..3] == [1; 3] {
            let count = usize::from(point[3]).checked_shl(shift)?;
            let last = *row.get(at.checked_sub(1)?)?;
            row.get_mut(at..at.checked_add(count)?)?.fill(last);
            (at, shift) = (at + count, shift + 8);
        } else {
            row[at] = point;
            (at, shift) = (at + 1, 0);
        }
    }
    Some(rest)
}

fn light([r, g, b, exponent]: [u8; 4], head: &Head) -> [f32; 3] {
    if exponent == 0 {
        return [0.0; 3];
    }
    // 2 to the power of that, less 136. In two steps, as the smallest are none that a float has.
    let two = |x: i32| f32::from_bits(((x + 127) as u32) << 23);
    let by = two(i32::from(exponent) - 128) * two(-8) / head.exposure;
    let [x, y, z] = [r, g, b].map(|x| f32::from(x) * by);
    if !head.xyz {
        return [x, y, z];
    }
    // Radiance has white where all three are the same.
    [
        2.565 * x - 1.167 * y - 0.398 * z,
        -1.022 * x + 1.978 * y + 0.044 * z,
        0.075 * x - 0.252 * y + 1.177 * z,
    ]
}
