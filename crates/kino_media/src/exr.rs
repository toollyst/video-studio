//! Light as OpenEXR keeps it, block after block, so that nothing is there twice.

use std::io::Cursor;

use ::exr::block::BlockIndex;
use ::exr::block::lines::LineRef;
use ::exr::block::reader::{ChunksReader, Reader};
use ::exr::error::Error;
use ::exr::io::Data;
use ::exr::math::Vec2;
use ::exr::meta::attribute::SampleType;
use ::exr::meta::header::Header;
use ::exr::prelude::f16;

use crate::picture_file::{Done, NoPicture, bad};

type Open<'a> = Reader<Cursor<&'a [u8]>>;

/// What stands in front of the points of an `.exr`.
pub(crate) struct Head {
    pub size: [u32; 2],
    /// x and y of red, green, blue and white.
    pub primaries: Option<[f32; 8]>,
}

pub(crate) fn is_exr(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x76, 0x2f, 0x31, 0x01])
}

fn no(is: Error) -> NoPicture {
    match is {
        Error::NotSupported(why) => bad(format!("this sort of EXR cannot be read: {why}")),
        Error::Invalid(why) => bad(format!("it is damaged: {why}")),
        _ => bad("it ends before all points are there"),
    }
}

/// Which of its layers has colors, and where red, green and blue are among its numbers. With only
/// how bright it is, that is all three.
fn layer(headers: &[Header]) -> Option<(usize, [usize; 3])> {
    let named = |header: &Header, name: &str| {
        let mut all = header.channels.list.iter();
        // A layer can stand in front of the name.
        all.position(|one| {
            let is = one.name.to_string();
            let is = is.rsplit_once('.').map_or(&*is, |(_, last)| last);
            is.eq_ignore_ascii_case(name) && one.sampling == Vec2(1, 1)
        })
    };
    let colors = |names: [&str; 3]| {
        let of = |header: &Header| {
            let [r, g, b] = names.map(|name| named(header, name));
            Some([r?, g?, b?])
        };
        let mut all = headers.iter().enumerate().filter(|(_, one)| !one.deep);
        all.find_map(|(at, header)| Some((at, of(header)?)))
    };
    colors(["R", "G", "B"]).or_else(|| colors(["Y"; 3]))
}

fn open(bytes: &[u8]) -> Done<(Open<'_>, usize, [usize; 3])> {
    let open = ::exr::block::read(Cursor::new(bytes), false).map_err(no)?;
    let (at, colors) = layer(open.headers()).ok_or_else(|| bad("there are no colors in it"))?;
    Ok((open, at, colors))
}

pub(crate) fn head(bytes: &[u8]) -> Done<Head> {
    let (open, at, _) = open(bytes)?;
    let header = &open.headers()[at];
    let Vec2(width, height) = header.layer_size;
    let is = header.shared_attributes.chromaticities;
    Ok(Head {
        size: [width, height].map(|side| u32::try_from(side).unwrap_or(u32::MAX)),
        primaries: is.map(|is| {
            let [r, g, b, w] = [is.red, is.green, is.blue, is.white];
            [r.0, r.1, g.0, g.1, b.0, b.1, w.0, w.1]
        }),
    })
}

/// Its points, into as many that are all black.
pub(crate) fn points(bytes: &[u8], width: usize, points: &mut [[f32; 3]]) -> Done<()> {
    let (open, layer, colors) = open(bytes)?;
    let channels = open.headers()[layer].channels.clone();
    let is_wanted = |block: BlockIndex| block.layer == layer && block.level == Vec2(0, 0);
    let chunks = open.filter_chunks(false, |_, _, block| is_wanted(block));
    let mut blocks = chunks.map_err(no)?.sequential_decompressor(false);
    let mut left = points.len();
    while let Some(block) = blocks.decompress_next_block() {
        let block = block.map_err(no)?;
        let Vec2(across, down) = block.index.pixel_size;
        left = left.saturating_sub(across * down);
        for line in block.lines(&channels) {
            let at = line.location;
            let row = (at.position.1 * width + at.position.0)..;
            let to = points
                .get_mut(row)
                .filter(|_| at.position.0 + at.sample_count <= width);
            let to = to.and_then(|row| row.get_mut(..at.sample_count));
            let to = to.ok_or_else(|| bad("it is damaged: a block is outside of it"))?;
            for (i, _) in colors
                .iter()
                .enumerate()
                .filter(|(_, is)| **is == at.channel)
            {
                match channels.list[at.channel].sample_type {
                    SampleType::F16 => put(&line, to, i, f16::to_f32),
                    SampleType::F32 => put(&line, to, i, |x: f32| x),
                    SampleType::U32 => put(&line, to, i, |x: u32| x as f32),
                }?;
            }
        }
    }
    if left > 0 {
        return Err(bad("it ends before all points are there"));
    }
    Ok(())
}

fn put<T: Data>(
    from: &LineRef<'_>,
    to: &mut [[f32; 3]],
    i: usize,
    light: fn(T) -> f32,
) -> Done<()> {
    for (point, x) in to.iter_mut().zip(from.read_samples::<T>()) {
        point[i] = light(x.map_err(no)?);
    }
    Ok(())
}
