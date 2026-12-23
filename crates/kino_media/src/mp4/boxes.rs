use super::{Sample, Track};

/// The version and the flags that some boxes begin with.
const PLAIN: [u8; 4] = [0, 0, 0, 0];
/// With 64 bits for every time.
const LONG: [u8; 4] = [1, 0, 0, 0];
/// Not turned and not stretched.
const MATRIX: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];

/// A box: how long it is, its name, and what is in it.
pub fn boxed(name: [u8; 4], inside: &[&[u8]]) -> Result<Vec<u8>, String> {
    let inside = inside.concat();
    let length = u32::try_from(8 + inside.len()).map_err(|_| "the film has too many pictures")?;
    Ok([&length.to_be_bytes()[..], &name, &inside].concat())
}

pub fn ftyp(track: &Track) -> Result<Vec<u8>, String> {
    let version = 512_u32.to_be_bytes();
    let inside = [
        &b"isom"[..],
        &version,
        b"isomiso2",
        &track.codec[0],
        b"mp41",
    ];
    boxed(*b"ftyp", &inside)
}

/// Everything about a film but its pieces. `chunks` says where in the file each second begins.
pub fn moov(
    track: &Track,
    samples: &[Sample],
    chunks: &[u64],
    description: &[u8],
) -> Result<Vec<u8>, String> {
    let (scale, step) = track.rate;
    let length = samples.len() as u64 * u64::from(step);
    let times = [&[0; 16][..], &scale.to_be_bytes(), &length.to_be_bytes()].concat();
    let matrix = MATRIX.map(u32::to_be_bytes).concat();
    let mvhd = [
        &LONG[..],
        &times,
        // Speed 1, volume 1.
        &[0, 1, 0, 0, 1, 0],
        &[0; 10],
        &matrix,
        &[0; 24],
        // The number for the next track.
        &2_u32.to_be_bytes(),
    ];
    let size = [track.width, track.height].map(|side| (side << 16).to_be_bytes());
    let tkhd = [
        // It is on, and a part of the film.
        &[1, 0, 0, 3][..],
        &[0; 16],
        &1_u32.to_be_bytes(),
        &[0; 4],
        &length.to_be_bytes(),
        &[0; 16],
        &matrix,
        &size.concat(),
    ];
    // `und`: no language.
    let mdhd = [&LONG[..], &times, &[0x55, 0xc4, 0, 0]];
    let hdlr = [&PLAIN[..], &[0; 4], b"vide", &[0; 13]];
    // The pieces are in this very file.
    let url = boxed(*b"url ", &[&[0, 0, 0, 1]])?;
    let dref = boxed(*b"dref", &[&PLAIN, &1_u32.to_be_bytes(), &url])?;
    let minf = [
        boxed(*b"vmhd", &[&[0, 0, 0, 1], &[0; 8]])?,
        boxed(*b"dinf", &[&dref])?,
        stbl(track, samples, chunks, description)?,
    ];
    let mdia = [
        boxed(*b"mdhd", &mdhd)?,
        boxed(*b"hdlr", &hdlr)?,
        boxed(*b"minf", &[&minf.concat()])?,
    ];
    let trak = [boxed(*b"tkhd", &tkhd)?, boxed(*b"mdia", &[&mdia.concat()])?];
    let trak = boxed(*b"trak", &[&trak.concat()])?;
    boxed(*b"moov", &[&boxed(*b"mvhd", &mvhd)?, &trak])
}

/// How long each piece is seen, which of them are key frames, how large they are and where.
fn stbl(
    track: &Track,
    samples: &[Sample],
    chunks: &[u64],
    description: &[u8],
) -> Result<Vec<u8>, String> {
    let step = track.rate.1;
    let count = samples.len() as u32;
    let stts = (count > 0).then(|| be([count, step]));
    // From which chunk on there are how many in each. The last one can have fewer.
    let per = per_chunk(track);
    let (full, rest) = (count / per, count % per);
    let stsc = [
        (full > 0).then(|| be([1, per, 1])),
        (rest > 0).then(|| be([full + 1, rest, 1])),
    ];
    let keys = (1_u32..).zip(samples).filter(|(_, sample)| sample.key);
    let mut boxes = vec![stsd(track, description)?, table(*b"stts", PLAIN, stts)?];
    if samples.iter().any(|sample| sample.later != 0) {
        let later = |sample: &Sample| {
            let later = i32::try_from(sample.later * i64::from(step));
            later.map(|later| be([1, later.cast_unsigned()]))
        };
        let rows: Result<Vec<_>, _> = samples.iter().map(later).collect();
        let rows = rows.map_err(|_| "a picture is seen too long after it is stored")?;
        boxes.push(table(*b"ctts", LONG, rows)?);
    }
    let sizes: Vec<_> = samples.iter().map(|s| s.size.to_be_bytes()).collect();
    boxes.extend([
        table(*b"stss", PLAIN, keys.map(|(n, _)| n.to_be_bytes()))?,
        table(*b"stsc", PLAIN, stsc.into_iter().flatten())?,
        // The four bytes more say that they are not all of one size.
        boxed(*b"stsz", &[&[0; 8], &count.to_be_bytes(), &sizes.concat()])?,
        table(*b"co64", PLAIN, chunks.iter().map(|at| at.to_be_bytes()))?,
    ]);
    boxed(*b"stbl", &[&boxes.concat()])
}

/// How many pictures are stored in one go: a second of them.
pub fn per_chunk(track: &Track) -> u32 {
    track.rate.0.div_ceil(track.rate.1).max(1)
}

fn stsd(track: &Track, description: &[u8]) -> Result<Vec<u8>, String> {
    let [entry, inside] = track.codec;
    let side = |side: u32| {
        let side = u16::try_from(side).map_err(|_| "a film can have 65535 points on a side");
        side.map(u16::to_be_bytes)
    };
    let color = track.color;
    let numbers = [color.primaries, color.transfer, color.matrix].map(u16::to_be_bytes);
    let range = [u8::from(color.full_range) << 7];
    let entry = boxed(
        entry,
        &[
            &[0, 0, 0, 0, 0, 0, 0, 1],
            &[0; 16],
            &side(track.width)?,
            &side(track.height)?,
            // 72 points in an inch, as everybody writes.
            &[0, 0x48, 0, 0, 0, 0x48, 0, 0],
            &[0; 4],
            // One picture in a sample, by a program without a name, 24 bits, no table of colours.
            &[0, 1],
            &[0; 32],
            &[0, 0x18, 0xff, 0xff],
            &boxed(inside, &[description])?,
            &boxed(*b"colr", &[b"nclx", &numbers.concat(), &range])?,
        ],
    )?;
    table(*b"stsd", PLAIN, [entry])
}

fn table<R: AsRef<[u8]>>(
    name: [u8; 4],
    version: [u8; 4],
    rows: impl IntoIterator<Item = R>,
) -> Result<Vec<u8>, String> {
    let (mut count, mut all) = (0_u32, Vec::new());
    for row in rows {
        count += 1;
        all.extend_from_slice(row.as_ref());
    }
    boxed(name, &[&version, &count.to_be_bytes(), &all])
}

fn be<const N: usize>(row: [u32; N]) -> Vec<u8> {
    row.map(u32::to_be_bytes).concat()
}
