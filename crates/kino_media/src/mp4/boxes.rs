use super::{Sample, SoundTrack, Stored, Tape, Track};

/// The version and the flags that some boxes begin with.
const PLAIN: [u8; 4] = [0, 0, 0, 0];
/// With 64 bits for every time.
const LONG: [u8; 4] = [1, 0, 0, 0];
/// `und`: no language.
const UNKNOWN: [u8; 2] = [0x55, 0xc4];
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

/// Everything about a film but its pieces.
pub fn moov(track: &Track, stored: &Stored, description: &[u8]) -> Result<Vec<u8>, String> {
    let (scale, step) = track.rate;
    let length = stored.pictures.len() as u64 * u64::from(step);
    let times = times(scale, length);
    let is_heard = u32::from(track.sound.is_some());
    let next = 2 + is_heard + u32::from(track.tape.is_some());
    let mvhd = [
        &LONG[..],
        &times,
        // Speed 1, volume 1.
        &[0, 1, 0, 0, 1, 0],
        &[0; 10],
        &MATRIX.map(u32::to_be_bytes).concat(),
        &[0; 24],
        // The number for the next track.
        &next.to_be_bytes(),
    ];
    let size = [track.width, track.height].map(|side| (side << 16).to_be_bytes());
    let pictures = [
        tkhd(1, length, [0, 0], &size.concat())?,
        mdia(
            &times,
            *b"vide",
            &boxed(*b"vmhd", &[&[0, 0, 0, 1], &[0; 8]])?,
            &stbl(track, stored, description)?,
        )?,
    ];
    let mut inside = boxed(*b"mvhd", &mvhd)?;
    inside.extend(boxed(*b"trak", &[&pictures.concat()])?);
    if let Some(sound) = &track.sound {
        inside.extend(trak_of_sound(sound, length, stored)?);
    }
    if let Some(tape) = &track.tape {
        inside.extend(trak_of_tape(
            tape,
            2 + is_heard,
            track.rate,
            length,
            stored.tape,
        )?);
    }
    if !track.title.is_empty() {
        inside.extend(named(&track.title)?);
    }
    boxed(*b"moov", &[&inside])
}

/// What the film is called, once for those who edit it and once for those who play it.
fn named(title: &str) -> Result<Vec<u8>, String> {
    let title = title.as_bytes();
    let first = boxed(*b"titl", &[&PLAIN, &UNKNOWN, title, &[0]])?;
    let kind = boxed(*b"hdlr", &[&PLAIN, &[0; 4], b"mdirappl", &[0; 9]])?;
    // A text in UTF-8, for every country.
    let data = boxed(*b"data", &[&be([1, 0]), title])?;
    let list = boxed(*b"ilst", &[&boxed(*b"\xa9nam", &[&data])?])?;
    let second = boxed(*b"meta", &[&PLAIN, &kind, &list])?;
    boxed(*b"udta", &[&first, &second])
}

/// What the pictures are called: a number for each part, `at` this place in the file.
fn trak_of_tape(
    tape: &Tape,
    number: u32,
    (scale, step): (u32, u32),
    length: u64,
    at: u64,
) -> Result<Vec<u8>, String> {
    let entry = [
        &[0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0][..],
        &be([tape.drop.into(), scale, step]),
        &[tape.names, 0],
    ];
    let count = tape.parts.len() as u32;
    let long = tape.parts.iter().map(|(frames, _)| be([1, frames * step]));
    let stbl = [
        table(*b"stsd", PLAIN, [boxed(*b"tmcd", &entry)?])?,
        table(*b"stts", PLAIN, long)?,
        table(*b"stsc", PLAIN, [be([1, count, 1])])?,
        boxed(*b"stsz", &[&PLAIN, &be([4, count])])?,
        table(*b"co64", PLAIN, [at.to_be_bytes()])?,
    ];
    let mdia = mdia(
        &times(scale, length),
        *b"tmcd",
        &boxed(*b"nmhd", &[&PLAIN])?,
        &boxed(*b"stbl", &[&stbl.concat()])?,
    )?;
    let head = tkhd(number, length, [0; 2], &[0; 8])?;
    boxed(*b"trak", &[&head, &mdia])
}

/// When it was made and changed, which nobody says, then the steps in a second and how many.
fn times(scale: u32, length: u64) -> Vec<u8> {
    [&[0; 16][..], &scale.to_be_bytes(), &length.to_be_bytes()].concat()
}

/// `length` is that of the film. `size` is 0 for something that is only heard.
fn tkhd(number: u32, length: u64, volume: [u8; 2], size: &[u8]) -> Result<Vec<u8>, String> {
    let inside = [
        // It is on, and a part of the film.
        &[1, 0, 0, 3][..],
        &[0; 16],
        &number.to_be_bytes(),
        &[0; 4],
        &length.to_be_bytes(),
        &[0; 12],
        &volume,
        &[0; 2],
        &MATRIX.map(u32::to_be_bytes).concat(),
        size,
    ];
    boxed(*b"tkhd", &inside)
}

fn mdia(times: &[u8], kind: [u8; 4], head: &[u8], stbl: &[u8]) -> Result<Vec<u8>, String> {
    let mdhd = [&LONG[..], times, &UNKNOWN, &[0; 2]];
    let hdlr = [&PLAIN[..], &[0; 4], &kind, &[0; 13]];
    // The pieces are in this very file.
    let url = boxed(*b"url ", &[&[0, 0, 0, 1]])?;
    let dref = boxed(*b"dref", &[&PLAIN, &1_u32.to_be_bytes(), &url])?;
    let dinf = boxed(*b"dinf", &[&dref])?;
    let inside = [
        boxed(*b"mdhd", &mdhd)?,
        boxed(*b"hdlr", &hdlr)?,
        boxed(*b"minf", &[head, &dinf, stbl])?,
    ];
    boxed(*b"mdia", &[&inside.concat()])
}

/// What is heard. `length` is that of the film, in its own steps.
fn trak_of_sound(sound: &SoundTrack, length: u64, stored: &Stored) -> Result<Vec<u8>, String> {
    let packets = stored.packets.len() as u32;
    let skipped = i64::from(sound.before);
    // It begins behind what is only there for the rest, and ends with the film.
    let cut = [
        &LONG[..],
        &1_u32.to_be_bytes(),
        &length.to_be_bytes(),
        &skipped.to_be_bytes(),
        &[0, 1, 0, 0],
    ];
    let bits: u64 = stored.packets.iter().map(|size| u64::from(*size) * 8).sum();
    let samples = sound.duration();
    let bits = (bits * u64::from(sound.rate) / samples) as u32;
    let entry = if sound.is_flac {
        flac_entry(sound)?
    } else {
        aac_entry(sound, bits)?
    };
    let mut runs: Vec<[u32; 3]> = Vec::new();
    for (n, (_, many)) in (1..).zip(&stored.sounds) {
        if runs.last().is_none_or(|run| run[1] != *many) {
            runs.push([n, *many, 1]);
        }
    }
    let sizes: Vec<_> = stored.packets.iter().map(|s| s.to_be_bytes()).collect();
    // The last one ends with the film.
    let whole = packets.saturating_sub(1);
    let rest = (samples - u64::from(whole) * u64::from(sound.packet)) as u32;
    let each = (packets > 0).then(|| [be([whole, sound.packet]), be([1, rest])]);
    let stbl = [
        table(*b"stsd", PLAIN, [entry])?,
        table(*b"stts", PLAIN, each.into_iter().flatten())?,
        table(*b"stsc", PLAIN, runs.into_iter().map(be))?,
        boxed(
            *b"stsz",
            &[&[0; 8], &packets.to_be_bytes(), &sizes.concat()],
        )?,
        table(
            *b"co64",
            PLAIN,
            stored.sounds.iter().map(|(at, _)| at.to_be_bytes()),
        )?,
    ];
    let mut stbl = stbl.concat();
    if sound.before > 0 {
        // Whoever begins in the middle has to read one packet more before that.
        let one = be([2, 1]);
        let back = [&LONG, b"roll", &one[..], &(-1_i16).to_be_bytes()];
        stbl.extend(boxed(*b"sgpd", &back)?);
        let all = [&PLAIN, b"roll", &be([1, packets, 1])[..]];
        stbl.extend(boxed(*b"sbgp", &all)?);
    }
    let edts = boxed(*b"edts", &[&boxed(*b"elst", &cut)?])?;
    let mdia = mdia(
        &times(sound.rate, samples),
        *b"soun",
        &boxed(*b"smhd", &[&[0; 8]])?,
        &boxed(*b"stbl", &[&stbl])?,
    )?;
    let head = tkhd(2, length, [1, 0], &[0; 8])?;
    boxed(*b"trak", &[&head, &edts, &mdia])
}

fn aac_entry(sound: &SoundTrack, bits: u32) -> Result<Vec<u8>, String> {
    // The kind of the description, how long it is, and what is in it, four times.
    let about = [&[5, 2][..], &sound.description].concat();
    let about = [
        // It is the sound of AAC, and nobody has to know how much of it has to wait.
        &[4, 13 + about.len() as u8, 0x40, 0x15, 0, 0, 0][..],
        &bits.to_be_bytes(),
        &bits.to_be_bytes(),
        &about,
    ];
    let about = [&about.concat()[..], &[6, 1, 2]].concat();
    let esds = [&PLAIN[..], &[3, 3 + about.len() as u8, 0, 0, 0], &about];
    // 16 bits, as everybody writes.
    sound_entry(*b"mp4a", sound, 16, &boxed(*b"esds", &esds)?)
}

/// As Xiph says it: <https://github.com/xiph/flac/blob/master/doc/isoflac.txt>.
fn flac_entry(sound: &SoundTrack) -> Result<Vec<u8>, String> {
    let info = &sound.description;
    // How many bits a sample has stands in there, less one.
    let bits = info.get(12..14).ok_or("nothing says what the FLAC is")?;
    let bits = (u16::from_be_bytes([bits[0], bits[1]]) >> 4 & 31) + 1;
    let head = [0x80, 0, 0, info.len() as u8];
    let inside = boxed(*b"dfLa", &[&PLAIN, &head, info])?;
    sound_entry(*b"fLaC", sound, bits, &inside)
}

fn sound_entry(
    name: [u8; 4],
    sound: &SoundTrack,
    bits: u16,
    inside: &[u8],
) -> Result<Vec<u8>, String> {
    let entry = [
        &[0, 0, 0, 0, 0, 0, 0, 1][..],
        &[0; 8],
        &sound.channels.to_be_bytes(),
        &bits.to_be_bytes(),
        &[0; 4],
        &(sound.rate << 16).to_be_bytes(),
        inside,
    ];
    boxed(name, &entry)
}

/// How long each piece is seen, which of them are key frames, how large they are and where.
fn stbl(track: &Track, stored: &Stored, description: &[u8]) -> Result<Vec<u8>, String> {
    let (samples, chunks) = (&stored.pictures, &stored.seconds);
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
