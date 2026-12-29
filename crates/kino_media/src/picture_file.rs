use std::io::Cursor;

use ::png::{BitDepth, ColorType, Decoder, Limits, Transformations};
use image_webp::WebPDecoder;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::exr::{self, is_exr};
use crate::hdr::{self, is_hdr};
use crate::orientation::{exif_of_jpeg, exif_of_png, marks as marks_of, orientation};

/// The longest side of a picture that is read.
pub const LONGEST_SIDE: u32 = 16384;
/// So many bytes can its points have, with 4 numbers each.
const MOST_BYTES: u64 = 1 << 30;
const MOST_LIGHT: u64 = 16384 * 8192 * 12;
/// Enough for the profile of a printer, which is the longest thing in front of the points.
const MOST_ABOUT: usize = 8 << 20;

/// What sort of file it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum PictureFormat {
    Png,
    Jpeg,
    Webp,
    /// Light with 8 bits and an exponent, as Radiance writes it.
    Hdr,
    /// Light in floats: OpenEXR.
    Exr,
}

impl PictureFormat {
    /// How its name ends.
    #[must_use]
    pub fn ending(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Hdr => "hdr",
            Self::Exr => "exr",
        }
    }
}

/// What a file says about its colors, as it stands there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// Primaries, curve, matrix and range as in ITU-T H.273.
    pub cicp: Option<[u8; 4]>,
    /// A color profile.
    pub icc: Option<Vec<u8>>,
    /// Whether it says that it is sRGB.
    pub srgb: bool,
    /// The exponent, times 100,000.
    pub gamma: Option<u32>,
    /// x and y of white, red, green and blue, times 100,000.
    pub primaries: Option<[u32; 8]>,
}

/// What stands in front of the points of a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutPicture {
    /// What sort of file it is.
    pub format: PictureFormat,
    /// Width and height, as its points stand in the file.
    pub size: [u32; 2],
    /// How it has to be turned to stand upright: 1 to 8 as in EXIF, where 1 is not at all.
    pub orientation: u8,
    /// How many bits each number is read with: 8 or 16, and 32 where it is light.
    pub bits: u32,
    /// What it says about its colors.
    pub marks: Marks,
}

impl AboutPicture {
    /// Width and height when it stands upright.
    #[must_use]
    pub fn upright_size(&self) -> [u32; 2] {
        let [width, height] = self.size;
        if self.orientation < 5 {
            [width, height]
        } else {
            [height, width]
        }
    }
}

/// The points of a picture from the top left on: red, green, blue and opacity.
#[derive(Clone, Debug, PartialEq)]
pub enum Points {
    /// With 8 bits.
    Eight(Vec<u8>),
    /// With 16 bits.
    Sixteen(Vec<u16>),
    /// Light without a limit: only red, green and blue.
    Light(Vec<[f32; 3]>),
}

/// Why a file cannot be used as a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoPicture {
    /// It is something else, damaged, or of a sort that cannot be read.
    Bad(String),
    /// It is larger than what is read.
    Large(String),
}

impl NoPicture {
    /// The same in words.
    #[must_use]
    pub fn why(&self) -> &str {
        let (Self::Bad(why) | Self::Large(why)) = self;
        why
    }
}

pub(crate) type Done<T> = Result<T, NoPicture>;

pub(crate) fn bad(why: impl ToString) -> NoPicture {
    NoPicture::Bad(why.to_string())
}

/// Reads what stands in front of the points, and refuses what is too large before anything is
/// as large as that.
///
/// # Errors
/// When it cannot be read, or is too large.
pub fn about_picture(bytes: &[u8]) -> Done<AboutPicture> {
    if bytes.starts_with(b"\x89PNG") {
        let (reader, size) = open_png(bytes)?;
        let info = reader.info();
        let is = info.coding_independent_code_points;
        let marks = Marks {
            cicp: is.map(|is| {
                let range = u8::from(is.is_video_full_range_image);
                let [curve, matrix] = [is.transfer_function, is.matrix_coefficients];
                [is.color_primaries, curve, matrix, range]
            }),
            icc: info.icc_profile.as_ref().map(|icc| icc.to_vec()),
            srgb: info.srgb.is_some(),
            gamma: info.gama_chunk.map(::png::ScaledFloat::into_scaled),
            primaries: info.chrm_chunk.map(|is| {
                let all = [is.white, is.red, is.green, is.blue];
                let all = all.map(|(x, y)| [x, y].map(::png::ScaledFloat::into_scaled));
                std::array::from_fn(|i| all[i / 2][i % 2])
            }),
        };
        let bits = if info.bit_depth == BitDepth::Sixteen {
            16
        } else {
            8
        };
        return Ok(AboutPicture {
            format: PictureFormat::Png,
            size,
            orientation: exif_of_png(bytes).map_or(1, orientation),
            bits,
            marks,
        });
    }
    if let Some((about, _)) = light(bytes)? {
        return Ok(about);
    }
    let (format, size, orientation, icc) = if bytes.starts_with(&[0xff, 0xd8]) {
        let (jpeg, size) = open_jpeg(bytes)?;
        let turned = exif_of_jpeg(bytes).map_or(1, orientation);
        (PictureFormat::Jpeg, size, turned, jpeg.icc_profile())
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        let (mut webp, size) = open_webp(bytes)?;
        // One that is too long says nothing that is known here.
        let icc = webp.icc_profile().unwrap_or_default();
        let exif = webp.exif_metadata().unwrap_or_default().unwrap_or_default();
        // Some programs leave what stands in front of it in a JPEG, even twice.
        let mut exif = &exif[..];
        while let Some(rest) = exif.strip_prefix(b"Exif\0\0") {
            exif = rest;
        }
        (PictureFormat::Webp, size, orientation(exif), icc)
    } else {
        return Err(bad("this is no PNG, JPEG, WebP, HDR or EXR"));
    };
    let marks = Marks {
        icc,
        ..Marks::default()
    };
    Ok(AboutPicture {
        format,
        size,
        orientation,
        bits: 8,
        marks,
    })
}

/// Reads all points of a picture, of a moving one those of its first.
///
/// # Errors
/// The same as [`about_picture`], and when something in it is damaged.
pub fn read_picture(bytes: &[u8]) -> Done<Points> {
    if bytes.starts_with(b"\x89PNG") {
        return points_of_png(bytes);
    }
    if let Some((about, read)) = light(bytes)? {
        let [width, height] = about.size.map(|side| side as usize);
        let mut points = Vec::new();
        // It is much, and a browser can have less than that.
        let room = points.try_reserve_exact(width * height);
        room.map_err(|_| NoPicture::Large("there is not enough memory for it".into()))?;
        points.resize(width * height, [0.0; 3]);
        read(bytes, width, &mut points)?;
        return Ok(Points::Light(points));
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        let (mut jpeg, [width, height]) = open_jpeg(bytes)?;
        let points = jpeg.decode().map_err(bad)?;
        if points.len() != 4 * width as usize * height as usize {
            return Err(bad("it has not as many points as it says"));
        }
        return Ok(Points::Eight(points));
    }
    let (mut webp, [width, height]) = open_webp(bytes)?;
    let count = width as usize * height as usize;
    let mut points = vec![255; 4 * count];
    let deep = if webp.has_alpha() { 4 } else { 3 };
    webp.read_image(&mut points[..deep * count]).map_err(bad)?;
    if deep == 3 {
        // From the end, so that nothing is written over before it was moved.
        for at in (0..count).rev() {
            points.copy_within(3 * at..3 * at + 3, 4 * at);
            points[4 * at + 3] = 255;
        }
    }
    Ok(Points::Eight(points))
}

/// Reads all points of a picture that is so wide, into as many as it has.
type ReadLight = fn(&[u8], usize, &mut [[f32; 3]]) -> Done<()>;

/// What there is to know of a file with light, and how it is read. `None` when it is none.
fn light(bytes: &[u8]) -> Done<Option<(AboutPicture, ReadLight)>> {
    let (format, size, orientation, primaries, read): (_, _, _, _, ReadLight) = if is_hdr(bytes) {
        let head = hdr::head(bytes)?;
        let (turned, primaries) = (head.orientation, head.primaries);
        (
            PictureFormat::Hdr,
            head.size,
            turned,
            primaries,
            hdr::points,
        )
    } else if is_exr(bytes) {
        let head = exr::head(bytes)?;
        (
            PictureFormat::Exr,
            head.size,
            1,
            head.primaries,
            exr::points,
        )
    } else {
        return Ok(None);
    };
    let marks = Marks {
        gamma: Some(100_000),
        primaries: primaries.map(|is| {
            let [rx, ry, gx, gy, bx, by, wx, wy] = is.map(|x| (x * 1e5).round() as u32);
            [wx, wy, rx, ry, gx, gy, bx, by]
        }),
        ..Marks::default()
    };
    let about = AboutPicture {
        format,
        size: fits(size, 32)?,
        orientation,
        bits: 32,
        marks,
    };
    Ok(Some((about, read)))
}

fn fits(size: [u32; 2], bits: u32) -> Done<[u32; 2]> {
    let [width, height] = size;
    if size.contains(&0) {
        return Err(bad("it has no points"));
    }
    if width.max(height) > LONGEST_SIDE {
        let most = format!("up to {LONGEST_SIDE} points on a side can be read");
        return Err(NoPicture::Large(format!(
            "it has {width} × {height} points, and {most}"
        )));
    }
    // Light has three floats for each point, and can have more: a sky is twice as wide as high.
    let (each, most) = match bits {
        32 => (12, MOST_LIGHT),
        _ => (bits / 2, MOST_BYTES),
    };
    let needs = u64::from(width) * u64::from(height) * u64::from(each);
    if needs > most {
        let why = format!("its {width} × {height} points with {bits} bits need {needs} bytes");
        return Err(NoPicture::Large(format!(
            "{why}, and up to {most} can be read"
        )));
    }
    Ok(size)
}

type Png<'a> = ::png::Reader<Cursor<&'a [u8]>>;

fn open_png(bytes: &[u8]) -> Done<(Png<'_>, [u32; 2])> {
    let limits = Limits { bytes: MOST_ABOUT };
    let mut png = Decoder::new_with_limits(Cursor::new(bytes), limits);
    let info = png.read_header_info().map_err(bad)?;
    let bits = if info.bit_depth == BitDepth::Sixteen {
        16
    } else {
        8
    };
    let size = fits([info.width, info.height], bits)?;
    // Whatever it has, colors come out, or greys, and always how opaque they are.
    png.set_transformations(Transformations::ALPHA);
    Ok((png.read_info().map_err(bad)?, size))
}

fn points_of_png(bytes: &[u8]) -> Done<Points> {
    let (mut png, [width, height]) = open_png(bytes)?;
    let count = width as usize * height as usize;
    let (color, depth) = png.output_color_type();
    let wide = if depth == BitDepth::Sixteen { 2 } else { 1 };
    let grey = color == ColorType::GrayscaleAlpha;
    let deep = if grey { 2 } else { 4 };
    if png.output_buffer_size() != Some(count * deep * wide) {
        return Err(bad("this sort of PNG cannot be read"));
    }
    let mut points = vec![0; count * deep * wide];
    png.next_frame(&mut points).map_err(bad)?;
    if wide == 2 {
        let points = points.as_chunks::<2>().0.iter();
        let points = points.map(|two| u16::from_be_bytes(*two));
        let points: Vec<u16> = points.collect();
        return Ok(Points::Sixteen(if grey {
            colored(&points)
        } else {
            points
        }));
    }
    Ok(Points::Eight(if grey { colored(&points) } else { points }))
}

fn colored<T: Copy>(greys: &[T]) -> Vec<T> {
    let greys = greys.as_chunks::<2>().0.iter();
    greys.flat_map(|[x, a]| [*x, *x, *x, *a]).collect()
}

type Jpeg<'a> = JpegDecoder<ZCursor<&'a [u8]>>;

fn open_jpeg(bytes: &[u8]) -> Done<(Jpeg<'_>, [u32; 2])> {
    // It only finds out about these while it reads the points.
    let (bits, size) = frame_of_jpeg(bytes).ok_or_else(|| bad("its size is missing"))?;
    if bits != 8 {
        return Err(bad(format!("a JPEG with {bits} bits cannot be read")));
    }
    let size = fits(size, 8)?;
    let options = DecoderOptions::default()
        .set_max_width(65535)
        .set_max_height(65535)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut jpeg = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    jpeg.decode_headers().map_err(bad)?;
    if jpeg.output_dimensions() != Some((size[0] as usize, size[1] as usize)) {
        return Err(bad("it says two different sizes"));
    }
    Ok((jpeg, size))
}

/// How many bits its numbers have, and its size.
fn frame_of_jpeg(bytes: &[u8]) -> Option<(u8, [u32; 2])> {
    // Three others are among them that say nothing about the frame.
    let is_frame = |kind| matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc);
    let (_, part) = marks_of(bytes).find(|(kind, _)| is_frame(*kind))?;
    let [_, _, bits, a, b, c, d] = *part.first_chunk()?;
    let [height, width] = [[a, b], [c, d]].map(|x| u32::from(u16::from_be_bytes(x)));
    Some((bits, [width, height]))
}

type Webp<'a> = WebPDecoder<Cursor<&'a [u8]>>;

fn open_webp(bytes: &[u8]) -> Done<(Webp<'_>, [u32; 2])> {
    // One that is too large is only called so there, and nobody hears how large.
    if bytes.get(12..16) == Some(b"VP8X")
        && let Some([a, b, c, d, e, f]) = bytes.get(24..).and_then(|rest| rest.first_chunk())
    {
        let side = |all: [&u8; 3]| all.iter().rev().fold(0, |x, y| x << 8 | u32::from(**y)) + 1;
        fits([side([a, b, c]), side([d, e, f])], 8)?;
    }
    let mut webp = WebPDecoder::new(Cursor::new(bytes)).map_err(bad)?;
    webp.set_memory_limit(MOST_ABOUT);
    let (width, height) = webp.dimensions();
    let size = fits([width, height], 8)?;
    Ok((webp, size))
}
